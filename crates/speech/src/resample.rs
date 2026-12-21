use audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};

use crate::SAMPLE_RATE;

/// Converts a whole recording to [`SAMPLE_RATE`] in one pass, after recording stops.
/// The FFT resampler filters out what 16 kHz cannot hold instead of letting it alias.
pub(crate) fn to_recognition_rate(samples: Vec<f32>, rate: u32) -> Vec<f32> {
    if rate == SAMPLE_RATE || samples.is_empty() {
        return samples;
    }
    resample(&samples, rate).unwrap_or_else(|error| {
        log::warn!("resampling failed ({error}); using a plain decimation");
        decimate(&samples, rate)
    })
}

fn resample(samples: &[f32], rate: u32) -> Result<Vec<f32>, Box<dyn std::error::Error>> {
    let mut resampler = Fft::<f32>::new(rate as usize, SAMPLE_RATE as usize, 1024, 1, FixedSync::Input)?;
    let input = InterleavedSlice::new(samples, 1, samples.len())?;
    let mut out = vec![0.0; resampler.process_all_needed_output_len(samples.len())];
    let out_len = out.len();
    let mut output = InterleavedSlice::new_mut(&mut out, 1, out_len)?;
    let (_, written) = resampler.process_all_into_buffer(&input, &mut output, samples.len(), None)?;
    out.truncate(written);
    Ok(out)
}

/// Last resort: nearest sample. Good enough for speech if the resampler ever refuses a rate.
fn decimate(samples: &[f32], rate: u32) -> Vec<f32> {
    let step = rate as f64 / SAMPLE_RATE as f64;
    let len = (samples.len() as f64 / step) as usize;
    (0..len).map(|i| samples[(i as f64 * step) as usize]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_second_keeps_its_length_and_its_tone() {
        let tone: Vec<f32> =
            (0..48_000).map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin() * 0.5).collect();
        let out = to_recognition_rate(tone, 48_000);
        assert!((out.len() as i64 - 16_000).abs() <= 16, "{} samples", out.len());
        // Peak stays about the same: the 440 Hz tone is well inside the passband.
        let peak = out[1_000..15_000].iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!((peak - 0.5).abs() < 0.05, "peak {peak}");
    }

    #[test]
    fn sixteen_kilohertz_passes_through() {
        assert_eq!(to_recognition_rate(vec![0.1, 0.2], SAMPLE_RATE), vec![0.1, 0.2]);
    }
}
