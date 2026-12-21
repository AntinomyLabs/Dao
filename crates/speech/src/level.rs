/// Loudness of a stretch of samples as 0..=1 for the level meter: -60 dB and below is 0,
/// full scale is 1, linear in decibels in between, which is how loudness is heard.
pub(crate) fn meter_level(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mean_square = samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32;
    let decibels = 10.0 * mean_square.max(1e-12).log10();
    ((decibels + 60.0) / 60.0).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_is_zero_and_full_scale_is_one() {
        assert_eq!(meter_level(&[]), 0.0);
        assert_eq!(meter_level(&[0.0; 64]), 0.0);
        assert!((meter_level(&[1.0, -1.0, 1.0, -1.0]) - 1.0).abs() < 1e-6);
        // -20 dB RMS sits two thirds of the way up.
        assert!((meter_level(&[0.1, -0.1]) - 2.0 / 3.0).abs() < 1e-4);
    }
}
