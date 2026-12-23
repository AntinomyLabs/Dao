//! Cuts a recording that is too long for a model where it is quietest, so that no word is cut in two.

use crate::SAMPLE_RATE;

/// Pieces of at most `seconds`, in order; one piece if it is short enough.
pub fn pieces(samples: &[f32], seconds: usize) -> Vec<&[f32]> {
    const FRAME: usize = SAMPLE_RATE as usize / 50; // 20 ms
    /// A pause this long is between words, not inside one.
    const PAUSE: usize = 10; // frames
    let longest = seconds * SAMPLE_RATE as usize;
    let mut pieces = Vec::new();
    let mut rest = samples;
    while rest.len() > longest {
        // Not too early either: short pieces lose the context that helps to tell words apart.
        let from = longest / 2;
        let loudness: Vec<f32> =
            rest[from..longest].chunks(FRAME).map(|frame| frame.iter().map(|s| s * s).sum::<f32>()).collect();
        let quietest = (loudness.windows(PAUSE).enumerate())
            .map(|(at, window)| (at, window.iter().sum::<f32>()))
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
            .map_or(longest, |(at, _)| from + (at + PAUSE / 2) * FRAME);
        let (piece, after) = rest.split_at(quietest);
        pieces.push(piece);
        rest = after;
    }
    pieces.push(rest);
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: usize = SAMPLE_RATE as usize;

    #[test]
    fn a_short_recording_stays_whole() {
        let samples = vec![0.1; 30 * SECOND];
        assert_eq!(pieces(&samples, 30).len(), 1);
        assert_eq!(pieces(&[], 30), [&[] as &[f32]]);
    }

    #[test]
    fn a_long_one_is_cut_in_its_pauses_and_nothing_is_lost() {
        // speech with a pause of half a second at 22 s and at 47 s
        let mut samples = vec![0.1; 70 * SECOND];
        for pause in [22, 47] {
            samples[pause * SECOND..pause * SECOND + SECOND / 2].fill(0.001);
        }
        let cut = pieces(&samples, 30);
        assert_eq!(cut.iter().map(|piece| piece.len()).sum::<usize>(), samples.len());
        assert!(cut.iter().all(|piece| piece.len() <= 30 * SECOND));
        let first = cut[0].len();
        assert!((22 * SECOND..22 * SECOND + SECOND / 2).contains(&first), "cut at {first}");
        let second = first + cut[1].len();
        assert!((47 * SECOND..47 * SECOND + SECOND / 2).contains(&second), "cut at {second}");
    }

    #[test]
    fn speech_without_a_pause_is_cut_all_the_same() {
        let samples = vec![0.1; 100 * SECOND];
        let cut = pieces(&samples, 30);
        assert_eq!(cut.iter().map(|piece| piece.len()).sum::<usize>(), samples.len());
        assert!(cut.iter().all(|piece| piece.len() <= 30 * SECOND));
    }
}
