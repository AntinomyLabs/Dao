/// The sample rate every recognizer here takes.
pub const SAMPLE_RATE: u32 = 16_000;
/// Bytes before the samples in a WAV file.
const HEADER: usize = 44;

/// A finished recording: mono samples at [`SAMPLE_RATE`], in -1.0..=1.0.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Audio {
    samples: Vec<f32>,
}

impl Audio {
    pub fn new(samples: Vec<f32>) -> Self {
        Self { samples }
    }

    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    pub fn seconds(&self) -> f32 {
        self.samples.len() as f32 / SAMPLE_RATE as f32
    }

    /// No sound at all: the microphone is muted, or the system gives none. Even a whisper, or
    /// the noise of a quiet room through a working microphone, has peaks above this.
    pub fn is_silent(&self) -> bool {
        const PEAK: f32 = 0.001; // -60 dB
        self.samples.iter().all(|sample| sample.abs() < PEAK)
    }

    /// 16-bit FLAC: the same sound as [`to_wav`](Self::to_wav) in about half the bytes, so it
    /// uploads sooner. `None` if it could not be encoded.
    pub fn to_flac(&self) -> Option<Vec<u8>> {
        use flacenc::component::BitRepr;
        use flacenc::error::Verify;
        const SHORTEST_BLOCK: usize = 16;

        let config = flacenc::config::Encoder::default().into_verified().ok()?;
        let mut samples: Vec<i32> = self.pcm().map(i32::from).collect();
        // FLAC allows no block under 16 samples, but the encoder writes one, and names it in the
        // header, when so few are left at the end: a moment of silence fills it up.
        if (1..SHORTEST_BLOCK).contains(&(samples.len() % config.block_size)) {
            samples.resize(samples.len().next_multiple_of(SHORTEST_BLOCK), 0);
        }
        let source = flacenc::source::MemSource::from_samples(&samples, 1, 16, SAMPLE_RATE as usize);
        let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size).ok()?;
        let mut out = flacenc::bitsink::ByteSink::new();
        stream.write(&mut out).ok()?;
        Some(out.into_inner())
    }

    /// 16-bit PCM WAV, the format online services accept everywhere.
    pub fn to_wav(&self) -> Vec<u8> {
        let data_len = self.samples.len() * 2;
        let mut out = Vec::with_capacity(HEADER + data_len);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
        out.extend_from_slice(&1u16.to_le_bytes()); // PCM
        out.extend_from_slice(&1u16.to_le_bytes()); // mono
        out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
        out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes()); // bytes per second
        out.extend_from_slice(&2u16.to_le_bytes()); // bytes per frame
        out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(data_len as u32).to_le_bytes());
        for value in self.pcm() {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out
    }

    /// Reads back what [`to_wav`](Self::to_wav) wrote; `None` for any other file.
    pub fn from_wav(wav: &[u8]) -> Option<Self> {
        let (header, data) = wav.split_at_checked(HEADER)?;
        // the same header as an empty recording's, but for the two lengths
        let ours = Self::default().to_wav();
        if header[..4] != ours[..4] || header[8..40] != ours[8..40] {
            return None;
        }
        let samples = data.as_chunks().0.iter().map(|&bytes| f32::from(i16::from_le_bytes(bytes)) / i16::MAX as f32);
        Some(Self::new(samples.collect()))
    }

    fn pcm(&self) -> impl Iterator<Item = i16> {
        self.samples.iter().map(|sample| (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;

    #[test]
    fn wav_has_a_header_and_two_bytes_per_sample() {
        let wav = Audio::new(vec![0.0, 1.0, -1.0, 2.0]).to_wav();
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(wav.len(), 44 + 8);
        assert_eq!(i16::from_le_bytes([wav[46], wav[47]]), i16::MAX);
        assert_eq!(i16::from_le_bytes([wav[50], wav[51]]), i16::MAX, "out-of-range samples are clamped");
    }

    /// A second of something like a voice: a few tones that come and go.
    fn hum() -> Audio {
        let tone = |t: f32| (t * 220.0 * TAU).sin() * 0.3 + (t * 700.0 * TAU).sin() * 0.1 * (t * 9.0).sin();
        Audio::new((0..SAMPLE_RATE).map(|n| tone(n as f32 / SAMPLE_RATE as f32)).collect())
    }

    #[test]
    fn flac_is_smaller_and_holds_the_same_samples() {
        let audio = hum();
        let flac = audio.to_flac().unwrap();
        assert!(flac.len() < audio.to_wav().len() * 3 / 4, "{} bytes", flac.len());

        let mut reader = claxon::FlacReader::new(&flac[..]).unwrap();
        assert_eq!(reader.streaminfo().sample_rate, SAMPLE_RATE);
        assert_eq!(reader.streaminfo().channels, 1);
        let samples: Vec<i32> = reader.samples().map(Result::unwrap).collect();
        assert_eq!(samples, audio.pcm().map(i32::from).collect::<Vec<_>>());
    }

    #[test]
    fn flac_is_valid_at_every_length() {
        for extra in [0, 1, 7, 15, 16, 17] {
            let audio = Audio::new(vec![0.1; 4_096 * 2 + extra]);
            let flac = audio.to_flac().unwrap();
            let mut reader = claxon::FlacReader::new(&flac[..]).unwrap();
            assert!(reader.samples().map(Result::unwrap).count() >= audio.samples().len(), "{extra} samples more");
        }
    }

    #[test]
    fn a_saved_wav_reads_back_the_same() {
        let wav = hum().to_wav();
        assert_eq!(Audio::from_wav(&wav).unwrap().to_wav(), wav);
        assert_eq!(Audio::from_wav(b"RIFF"), None);
        assert_eq!(Audio::from_wav(&[0; 200]), None);
    }

    #[test]
    fn only_a_dead_microphone_is_silent() {
        assert!(Audio::new(vec![0.0; 1_600]).is_silent());
        assert!(Audio::new(vec![0.0004; 1_600]).is_silent());
        assert!(!hum().is_silent());
        let click: Vec<f32> = (0..1_600).map(|n| if n == 800 { 0.01 } else { 0.0 }).collect();
        assert!(!Audio::new(click).is_silent());
    }
}
