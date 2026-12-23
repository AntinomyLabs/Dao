/// Makes one channel of what a device gives. Runs on the system's audio thread: it neither
/// allocates nor locks after [`new`](Self::new).
pub(crate) struct Mixer {
    /// How loud each channel has been lately; the last sample counts most.
    energy: Vec<f32>,
    loudest: usize,
}

/// Per sample: about a tenth of a second at 48 kHz.
const FADE: f32 = 0.9998;
/// Another channel has to be this many times louder to take over (6 dB), so that two microphones
/// that hear the same do not take turns.
const CLEARLY: f32 = 4.0;

impl Mixer {
    pub fn new(channels: usize) -> Self {
        Self { energy: vec![0.0; channels], loudest: 0 }
    }

    /// Up to two channels are averaged. An interface with more has its microphone on one of them,
    /// and an average would drown it in the noise of the others.
    pub fn mono(&mut self, frame: impl ExactSizeIterator<Item = f32>) -> f32 {
        let channels = frame.len();
        if channels <= 2 {
            return frame.sum::<f32>() / channels.max(1) as f32;
        }
        let mut mono = 0.0;
        let mut top = (0, 0.0, 0.0);
        for (channel, (sample, energy)) in frame.zip(&mut self.energy).enumerate() {
            *energy = *energy * FADE + sample * sample;
            if channel == self.loudest {
                mono = sample;
            }
            if *energy > top.1 {
                top = (channel, *energy, sample);
            }
        }
        if top.1 > self.energy[self.loudest] * CLEARLY {
            self.loudest = top.0;
            mono = top.2;
        }
        mono
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_and_two_channels_are_averaged() {
        assert_eq!(Mixer::new(1).mono([0.5].into_iter()), 0.5);
        assert_eq!(Mixer::new(2).mono([0.5, 0.1].into_iter()), 0.3);
    }

    #[test]
    fn of_many_channels_the_one_with_the_voice_is_taken() {
        let mut mixer = Mixer::new(8);
        let mut heard = 0.0_f32;
        for at in 0..4800 {
            let voice = (at as f32 * 0.05).sin() * 0.2;
            let mut frame = [0.001; 8];
            frame[5] = voice;
            let mono = mixer.mono(frame.into_iter());
            if at > 480 {
                assert_eq!(mono, voice);
            }
            heard = heard.max(mono.abs());
        }
        assert!(heard > 0.19);
    }

    #[test]
    fn channels_that_hear_the_same_do_not_take_turns() {
        let mut mixer = Mixer::new(4);
        for at in 0..4800 {
            let voice = (at as f32 * 0.05).sin() * 0.2;
            mixer.mono([voice, voice * 1.1, voice * 0.9, voice].into_iter());
        }
        assert_eq!(mixer.loudest, 0);
    }
}
