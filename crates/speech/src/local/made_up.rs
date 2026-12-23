//! Models built on a language model (Qwen3-ASR, MOSS) always have something to say. Given only the
//! noise of a room, MOSS makes up a sentence and Qwen3-ASR reads out the hint words it was given.
//! Neither may be typed for the user.

use crate::SAMPLE_RATE;

const FRAME: usize = SAMPLE_RATE as usize / 50; // 20 ms

/// Whether something stands out from the rest, as speech does from the room it is spoken in.
/// Steady noise does not, however loud it is, nor does a single click.
pub fn has_speech(samples: &[f32]) -> bool {
    const SHORTEST: usize = 5; // frames, about one short syllable
    loud_frames(samples) >= SHORTEST
}

/// How many frames are clearly louder than the room.
fn loud_frames(samples: &[f32]) -> usize {
    const ABOVE_ROOM: f32 = 8.0; // dB
    let (frames, _) = samples.as_chunks::<FRAME>();
    let mut loudness: Vec<f32> = (after_waking_up(frames).iter())
        .map(|frame| 10.0 * (frame.iter().map(|s| s * s).sum::<f32>() / FRAME as f32).max(1e-14).log10())
        .collect();
    loudness.sort_unstable_by(f32::total_cmp);
    // The quietest tenth is the room; the floor is for microphones that cut out what is no speech.
    let Some(room) = loudness.get(loudness.len() / 10).map(|room| room.max(-70.0)) else { return 0 };
    loudness.iter().rev().take_while(|loud| **loud > room + ABOVE_ROOM).count()
}

/// Some microphones, mostly Bluetooth ones, give nothing at all at first. Taken for the room, that
/// would make speech of the noise that follows. A microphone that also ends like this cuts out
/// what is no speech, and there it does tell the room.
fn after_waking_up(frames: &[[f32; FRAME]]) -> &[[f32; FRAME]] {
    let sounds = |frame: &[f32; FRAME]| frame.iter().any(|sample| sample.abs() > 1e-5);
    let woke = frames.iter().position(sounds).unwrap_or(0);
    if frames.last().is_some_and(sounds) { &frames[woke..] } else { frames }
}

/// Whether the text is only the hints read out: three or more whole ones, in their order, nothing
/// else, and more than anyone could have said in the time something was heard. Without that last
/// part, a user who lists words of their dictionary would get nothing.
pub fn is_hints_read_out(text: &str, hints: &[String], samples: &[f32]) -> bool {
    const FEWEST: usize = 3;
    let letters =
        |text: &str| -> String { text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() };
    let text = letters(text);
    let hints: Vec<String> = hints.iter().map(|hint| letters(hint)).filter(|hint| !hint.is_empty()).collect();
    let is_a_run_from = |start: usize| {
        let mut rest = text.as_str();
        for (count, hint) in hints[start..].iter().enumerate() {
            if rest.is_empty() {
                return count >= FEWEST;
            }
            let Some(after) = rest.strip_prefix(hint.as_str()) else { return false };
            rest = after;
        }
        rest.is_empty() && hints.len() - start >= FEWEST
    };
    (0..hints.len()).any(is_a_run_from) && loud_frames(samples) < fewest_frames_to_say(&text)
}

/// Faster than anyone speaks: 25 letters a second, or 10 Chinese characters.
fn fewest_frames_to_say(letters: &str) -> usize {
    letters.chars().map(|c| if c.is_ascii() { 2 } else { 5 }).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speech_stands_out_from_the_room() {
        // noise that is the same on every run
        let mut state = 1_u32;
        let mut noise = |seconds: f32, level: f32| -> Vec<f32> {
            (0..(seconds * SAMPLE_RATE as f32) as usize)
                .map(|_| {
                    state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (state as f32 / u32::MAX as f32 * 2.0 - 1.0) * level
                })
                .collect()
        };
        assert!(!has_speech(&[]));
        assert!(!has_speech(&[0.0; 32_000]));
        assert!(!has_speech(&noise(2.0, 0.001)));
        assert!(!has_speech(&noise(2.0, 0.2)));
        let click = [noise(1.0, 0.001), noise(0.03, 0.3), noise(1.0, 0.001)].concat();
        assert!(!has_speech(&click));
        let word = [noise(1.0, 0.001), noise(0.3, 0.01), noise(1.0, 0.001)].concat();
        assert!(has_speech(&word));
        // a microphone that takes a moment to wake up, and one that cuts out the room
        assert!(!has_speech(&[vec![0.0; 16_000], noise(2.0, 0.005)].concat()));
        assert!(has_speech(&[vec![0.0; 16_000], noise(0.3, 0.01), vec![0.0; 16_000]].concat()));
    }

    fn words(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| (*word).to_owned()).collect()
    }

    /// A quiet room with something loud in it for `seconds`.
    fn heard(seconds: f32) -> Vec<f32> {
        let loud = (seconds * SAMPLE_RATE as f32) as usize;
        [vec![0.001; 32_000], vec![0.1; loud], vec![0.001; 32_000]].concat()
    }

    #[test]
    fn hints_read_out_are_not_a_dictation() {
        let hints = words(&["Redis", "Qdrant", "useEffect", "GitHub"]);
        let clicks = heard(0.2);
        assert!(is_hints_read_out("Redis Qdrant useEffect GitHub", &hints, &clicks));
        assert!(is_hints_read_out("Qdrant, useEffect, GitHub.", &hints, &clicks));
        assert!(!is_hints_read_out("Redis, Qdrant.", &hints, &clicks));
        assert!(!is_hints_read_out("把 Redis、Qdrant 和 GitHub 都更新一下", &hints, &clicks));
        assert!(!is_hints_read_out("", &hints, &clicks));
        assert!(!is_hints_read_out("hello", &[], &clicks));
    }

    #[test]
    fn hints_that_were_said_are_kept() {
        let names = words(&["张三", "李四", "王五"]);
        assert!(!is_hints_read_out("张三、李四、王五。", &names, &heard(1.2)));
        let tools = words(&["Redis", "Qdrant", "GitHub"]);
        assert!(!is_hints_read_out("Redis, Qdrant, GitHub", &tools, &heard(1.5)));
    }

    #[test]
    fn one_word_is_not_several_hints() {
        let short = heard(0.2);
        assert!(!is_hints_read_out("OpenAI", &words(&["AI", "OpenAI", "Open"]), &short));
        assert!(!is_hints_read_out("GPT-5.5", &words(&["GPT", "GPT-5", "GPT-5.5"]), &short));
        assert!(!is_hints_read_out("JavaScript", &words(&["Java", "Script", "JavaScript"]), &short));
    }
}
