use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, SampleFormat, SizedSample};
use rtrb::{Consumer, Producer, RingBuffer};

use crate::level::meter_level;
use crate::mix::Mixer;
use crate::{Audio, devices, resample};

/// How often the level meter is updated: about 30 times a second.
const LEVEL_INTERVAL: Duration = Duration::from_millis(33);
/// How often the recording thread empties the ring buffer: once per level. Stopping does not wait
/// for it.
const DRAIN_INTERVAL: Duration = Duration::from_millis(33);
/// Ring buffer length in seconds at the device rate: far more than one drain interval.
const RING_SECONDS: usize = 2;
/// Room reserved up front so a normal dictation never reallocates.
const RESERVED_SECONDS: usize = 30;
/// After the microphone went away: how often to try for another.
const REOPEN_EVERY: Duration = Duration::from_millis(300);
/// A microphone that has not opened by then will not: some Bluetooth ones take two or three seconds.
const OPEN_WAIT: Duration = Duration::from_secs(10);
/// Without one for longer than this, words are missing and the user should know.
const NOTICEABLE_GAP: Duration = Duration::from_secs(1);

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
/// the level. When the microphone goes away meanwhile (headphones put in their case), it goes on
/// with the one there is then. Dropping a `Recorder` without [`finish`](Self::finish) cancels it.
pub struct Recorder {
    stop: mpsc::Sender<Stop>,
    thread: JoinHandle<Captured>,
}

enum Stop {
    Finish,
    Cancel,
}

/// What a finished recording holds.
pub struct Recorded {
    pub audio: Audio,
    /// There was no microphone for a while, so something may be missing.
    pub has_gap: bool,
}

/// Each stretch from one microphone, at that microphone's rate.
#[derive(Default)]
struct Captured {
    stretches: Vec<(Vec<f32>, u32)>,
    has_gap: bool,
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
        // Without a limit, a sound system that hangs would take the hotkey with it. The thread left
        // behind ends as soon as it finds that nobody is there to stop it.
        match ready_rx.recv_timeout(OPEN_WAIT) {
            Ok(Ok(())) => Ok(Self { stop, thread }),
            Ok(Err(error)) => Err(error),
            Err(RecvTimeoutError::Timeout) => Err(RecordError::Device("it did not answer".into())),
            Err(RecvTimeoutError::Disconnected) => Err(RecordError::Device("the recording thread stopped".into())),
        }
    }

    /// Stops and returns the recording at the recognition rate.
    pub fn finish(self) -> Recorded {
        let _ = self.stop.send(Stop::Finish);
        let Captured { stretches, has_gap } = self.thread.join().unwrap_or_default();
        let mut stretches = stretches.into_iter().map(|(samples, rate)| resample::to_recognition_rate(samples, rate));
        let mut samples = stretches.next().unwrap_or_default();
        stretches.for_each(|more| samples.extend(more));
        Recorded { audio: Audio::new(samples), has_gap }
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
    let mut microphone = match Microphone::open(device) {
        Ok(opened) => {
            let _ = ready.send(Ok(()));
            Some(opened)
        }
        Err(error) => {
            let _ = ready.send(Err(error));
            return Captured::default();
        }
    };
    let mut captured = Captured::default();
    let mut lost_at = Instant::now();
    let mut tried_at = lost_at;
    let mut last_level = Instant::now();
    loop {
        match stop.recv_timeout(DRAIN_INTERVAL) {
            Ok(Stop::Finish) => {
                match microphone {
                    Some(microphone) => captured.stretches.push(microphone.finish()),
                    None => captured.has_gap |= lost_at.elapsed() > NOTICEABLE_GAP,
                }
                return captured;
            }
            // A dropped Recorder disconnects the channel: treat it as a cancel.
            Ok(Stop::Cancel) | Err(RecvTimeoutError::Disconnected) => return Captured::default(),
            Err(RecvTimeoutError::Timeout) => {}
        }
        if let Some(gone) = microphone.take_if(|microphone| microphone.is_gone()) {
            log::warn!("the microphone went away while recording");
            captured.stretches.push(gone.finish());
            lost_at = Instant::now();
            tried_at = lost_at - REOPEN_EVERY;
        }
        let Some(microphone) = &mut microphone else {
            if tried_at.elapsed() >= REOPEN_EVERY {
                tried_at = Instant::now();
                microphone = Microphone::open(device).ok();
                if microphone.is_some() {
                    log::info!("recording goes on after {} ms", lost_at.elapsed().as_millis());
                    captured.has_gap |= lost_at.elapsed() > NOTICEABLE_GAP;
                }
            }
            continue;
        };
        microphone.drain();
        microphone.report_trouble();
        if last_level.elapsed() >= LEVEL_INTERVAL {
            on_level(microphone.level());
            last_level = Instant::now();
        }
    }
}

/// An open device and what it has recorded so far.
struct Microphone {
    stream: cpal::Stream,
    consumer: Consumer<f32>,
    rate: u32,
    samples: Vec<f32>,
    /// How many of them the level was read from already.
    metered: usize,
    signs: Arc<Signs>,
}

/// What the system's audio thread has to say. It only leaves a sign: writing the log there would
/// hold up the sound.
#[derive(Default)]
struct Signs {
    /// The device was unplugged or changed its format.
    gone: AtomicBool,
    /// How often something else went wrong, mostly the system being late with the sound.
    troubles: AtomicUsize,
}

impl Microphone {
    fn open(device: Option<&str>) -> Result<Self, RecordError> {
        let signs = Arc::new(Signs::default());
        let (stream, consumer, rate) = open(device, &signs)?;
        let samples = Vec::with_capacity(rate as usize * RESERVED_SECONDS);
        Ok(Self { stream, consumer, rate, samples, metered: 0, signs })
    }

    fn is_gone(&self) -> bool {
        self.signs.gone.load(Ordering::Relaxed)
    }

    fn report_trouble(&self) {
        let troubles = self.signs.troubles.swap(0, Ordering::Relaxed);
        if troubles > 0 {
            log::warn!("the microphone reported {troubles} problems");
        }
    }

    fn drain(&mut self) {
        drain(&mut self.consumer, &mut self.samples);
    }

    /// The loudness since it was last asked for.
    fn level(&mut self) -> f32 {
        let level = meter_level(&self.samples[self.metered..]);
        self.metered = self.samples.len();
        level
    }

    /// Closes the device; its samples and their rate.
    fn finish(self) -> (Vec<f32>, u32) {
        let Self { stream, mut consumer, rate, mut samples, .. } = self;
        drop(stream);
        drain(&mut consumer, &mut samples);
        (samples, rate)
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

fn open(device: Option<&str>, signs: &Arc<Signs>) -> Result<(cpal::Stream, Consumer<f32>, u32), RecordError> {
    let device = devices::find_input(device).ok_or(RecordError::NoDevice)?;
    let supported = device.default_input_config().map_err(device_error)?;
    let rate = supported.sample_rate();
    let channels = supported.channels() as usize;
    let config = supported.config();
    let (producer, consumer) = RingBuffer::new(rate as usize * RING_SECONDS);
    let stream = match supported.sample_format() {
        SampleFormat::F32 => build::<f32>(&device, &config, channels, producer, signs),
        SampleFormat::I16 => build::<i16>(&device, &config, channels, producer, signs),
        SampleFormat::I32 => build::<i32>(&device, &config, channels, producer, signs),
        SampleFormat::U16 => build::<u16>(&device, &config, channels, producer, signs),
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
    signs: &Arc<Signs>,
) -> Result<cpal::Stream, RecordError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let mut mixer = Mixer::new(channels);
    let signs = Arc::clone(signs);
    device
        .build_input_stream(
            *config,
            move |data: &[T], _: &_| {
                for frame in data.chunks_exact(channels) {
                    let mono = mixer.mono(frame.iter().map(|&s| f32::from_sample_(s)));
                    // Full only if the drain thread stalled; dropping a sample beats blocking audio.
                    let _ = producer.push(mono);
                }
            },
            move |error| {
                if matches!(error.kind(), ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated) {
                    signs.gone.store(true, Ordering::Relaxed);
                } else {
                    signs.troubles.fetch_add(1, Ordering::Relaxed);
                }
            },
            None,
        )
        .map_err(device_error)
}

fn device_error(error: impl std::fmt::Display) -> RecordError {
    RecordError::Device(error.to_string())
}
