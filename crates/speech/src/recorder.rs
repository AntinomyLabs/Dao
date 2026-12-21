use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use rtrb::{Consumer, Producer, RingBuffer};

use crate::level::meter_level;
use crate::{Audio, devices, resample};

/// How often the level meter is updated: about 30 times a second.
const LEVEL_INTERVAL: Duration = Duration::from_millis(33);
/// How often the recording thread empties the ring buffer.
const DRAIN_INTERVAL: Duration = Duration::from_millis(10);
/// Ring buffer length in seconds at the device rate: far more than one drain interval.
const RING_SECONDS: usize = 2;
/// Room reserved up front so a normal dictation never reallocates.
const RESERVED_SECONDS: usize = 30;

#[derive(Debug, thiserror::Error)]
pub enum RecordError {
    #[error("no microphone found")]
    NoDevice,
    #[error("the microphone could not be opened: {0}")]
    Device(String),
}

/// A recording in progress.
///
/// The device runs on a thread of its own. The audio callback only mixes to mono and copies
/// into a lock-free ring buffer; that thread drains the buffer, keeps the recording and reports
/// the level. Dropping a `Recorder` without [`finish`](Self::finish) cancels it.
pub struct Recorder {
    stop: mpsc::Sender<Stop>,
    thread: JoinHandle<Captured>,
}

enum Stop {
    Finish,
    Cancel,
}

#[derive(Default)]
struct Captured {
    samples: Vec<f32>,
    rate: u32,
}

impl Recorder {
    /// Opens the named microphone (`None`: the system default) and starts recording at once.
    /// `on_level` gets the loudness, 0..=1, about 30 times a second.
    pub fn start(device: Option<&str>, on_level: impl FnMut(f32) + Send + 'static) -> Result<Self, RecordError> {
        let device = device.map(str::to_owned);
        let (stop, stop_rx) = mpsc::channel();
        let (ready, ready_rx) = mpsc::sync_channel(1);
        let thread = thread::Builder::new()
            .name("recorder".into())
            .spawn(move || record(device.as_deref(), &ready, &stop_rx, on_level))
            .map_err(|error| RecordError::Device(error.to_string()))?;
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self { stop, thread }),
            Ok(Err(error)) => Err(error),
            Err(_) => Err(RecordError::Device("the recording thread stopped".into())),
        }
    }

    /// Stops and returns the recording at the recognition rate.
    pub fn finish(self) -> Audio {
        let _ = self.stop.send(Stop::Finish);
        let captured = self.thread.join().unwrap_or_default();
        Audio::new(resample::to_recognition_rate(captured.samples, captured.rate))
    }

    /// Stops and throws the recording away. Does not wait for the device to close.
    pub fn cancel(self) {
        let _ = self.stop.send(Stop::Cancel);
    }
}

/// The recording thread: opens the device, then drains and meters until told to stop.
fn record(
    device: Option<&str>,
    ready: &SyncSender<Result<(), RecordError>>,
    stop: &Receiver<Stop>,
    mut on_level: impl FnMut(f32),
) -> Captured {
    let (stream, mut consumer, rate) = match open(device) {
        Ok(opened) => {
            let _ = ready.send(Ok(()));
            opened
        }
        Err(error) => {
            let _ = ready.send(Err(error));
            return Captured::default();
        }
    };
    let mut samples = Vec::with_capacity(rate as usize * RESERVED_SECONDS);
    let mut metered = 0;
    let mut last_level = Instant::now();
    loop {
        match stop.recv_timeout(DRAIN_INTERVAL) {
            Ok(Stop::Finish) => {
                drop(stream);
                drain(&mut consumer, &mut samples);
                return Captured { samples, rate };
            }
            // A dropped Recorder disconnects the channel: treat it as a cancel.
            Ok(Stop::Cancel) | Err(RecvTimeoutError::Disconnected) => return Captured::default(),
            Err(RecvTimeoutError::Timeout) => {}
        }
        drain(&mut consumer, &mut samples);
        if last_level.elapsed() >= LEVEL_INTERVAL {
            on_level(meter_level(&samples[metered..]));
            metered = samples.len();
            last_level = Instant::now();
        }
    }
}

fn drain(consumer: &mut Consumer<f32>, samples: &mut Vec<f32>) {
    let Ok(chunk) = consumer.read_chunk(consumer.slots()) else {
        return;
    };
    let (first, second) = chunk.as_slices();
    samples.extend_from_slice(first);
    samples.extend_from_slice(second);
    chunk.commit_all();
}

fn open(device: Option<&str>) -> Result<(cpal::Stream, Consumer<f32>, u32), RecordError> {
    let device = devices::find_input(device).ok_or(RecordError::NoDevice)?;
    let supported = device.default_input_config().map_err(device_error)?;
    let rate = supported.sample_rate();
    let channels = supported.channels() as usize;
    let config = supported.config();
    let (producer, consumer) = RingBuffer::new(rate as usize * RING_SECONDS);
    let stream = match supported.sample_format() {
        SampleFormat::F32 => build::<f32>(&device, &config, channels, producer),
        SampleFormat::I16 => build::<i16>(&device, &config, channels, producer),
        SampleFormat::I32 => build::<i32>(&device, &config, channels, producer),
        SampleFormat::U16 => build::<u16>(&device, &config, channels, producer),
        other => {
            return Err(RecordError::Device(format!("unsupported sample format {other}")));
        }
    }?;
    stream.play().map_err(device_error)?;
    Ok((stream, consumer, rate))
}

/// Builds the input stream. The callback runs on the system's audio thread: it mixes each
/// frame to mono and pushes it, nothing else (no locks, no allocation).
fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    channels: usize,
    mut producer: Producer<f32>,
) -> Result<cpal::Stream, RecordError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let scale = 1.0 / channels as f32;
    device
        .build_input_stream(
            *config,
            move |data: &[T], _: &_| {
                for frame in data.chunks_exact(channels) {
                    let mono = frame.iter().map(|&s| f32::from_sample_(s)).sum::<f32>() * scale;
                    // Full only if the drain thread stalled; dropping a sample beats blocking audio.
                    let _ = producer.push(mono);
                }
            },
            |error| log::warn!("microphone: {error}"),
            None,
        )
        .map_err(device_error)
}

fn device_error(error: impl std::fmt::Display) -> RecordError {
    RecordError::Device(error.to_string())
}
