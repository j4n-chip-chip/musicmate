//! The output mixer: every sound the app makes, summed in one callback.

use mm_synth::Sine;

/// Loudness of the reference tone and the drone (0.0..=1.0 peak).
const TONE_LEVEL: f32 = 0.3;
const DRONE_LEVEL: f32 = 0.2;

/// A change to what the speaker plays, sent from the app to the audio thread.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    /// Reference tone at this frequency in Hz, or `None` to stop it.
    Tone(Option<f64>),
    /// Drone (a held note to play along with) at this frequency, or `None` to stop it.
    Drone(Option<f64>),
}

/// Sums all sounds into one sample stream. Lives on the audio thread:
/// nothing here allocates.
// shortcut: metronome and score playback slots come with T1.6 (clock) and T1.7 (synth).
#[derive(Debug, Clone)]
pub struct Mixer {
    rate: f64,
    tone: Option<Sine>,
    drone: Option<Sine>,
}

impl Mixer {
    /// A silent mixer for output at `rate` samples per second.
    pub fn new(rate: u32) -> Mixer {
        Mixer {
            rate: f64::from(rate),
            tone: None,
            drone: None,
        }
    }

    /// Apply one command.
    pub fn apply(&mut self, command: Command) {
        // shortcut: sounds start and stop at once (may click); add a short fade if the owner hears clicks.
        match command {
            Command::Tone(hz) => self.tone = hz.map(|f| Sine::new(f, self.rate, TONE_LEVEL)),
            Command::Drone(hz) => self.drone = hz.map(|f| Sine::new(f, self.rate, DRONE_LEVEL)),
        }
    }

    /// The next output sample (mono).
    pub fn next_sample(&mut self) -> f32 {
        self.tone.as_mut().map_or(0.0, Sine::next_sample)
            + self.drone.as_mut().map_or(0.0, Sine::next_sample)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peak(mixer: &mut Mixer) -> f32 {
        (0..48_000)
            .map(|_| mixer.next_sample().abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn sounds_add_up_and_stop() {
        let mut mixer = Mixer::new(48_000);
        assert_eq!(peak(&mut mixer), 0.0);
        mixer.apply(Command::Tone(Some(440.0)));
        assert!((peak(&mut mixer) - TONE_LEVEL).abs() < 1e-3);
        mixer.apply(Command::Drone(Some(440.0)));
        // Same frequency, different start phase: peak below the plain sum.
        let both = peak(&mut mixer);
        assert!(both > TONE_LEVEL && both <= TONE_LEVEL + DRONE_LEVEL + 1e-3);
        mixer.apply(Command::Tone(None));
        assert!((peak(&mut mixer) - DRONE_LEVEL).abs() < 1e-3);
        mixer.apply(Command::Drone(None));
        assert_eq!(peak(&mut mixer), 0.0);
    }
}
