//! The output mixer: every sound the app makes, summed in one callback.

use mm_clock::{Accent, Hit, Metronome, Setup};
use mm_synth::{Percussion, Sound, Timbre, Voice};

/// Loudness of the reference tone, and of the drone at full volume (0.0..=1.0 peak).
const TONE_LEVEL: f32 = 0.3;
const DRONE_LEVEL: f32 = 0.4;

/// A change to what the speaker plays, sent from the app to the audio thread.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    /// Reference tone at this frequency in Hz, or `None` to stop it.
    Tone(Option<f64>),
    /// Drone (a held note to play along with): frequency in Hz, tone colour
    /// and volume (0.0..=1.0), or `None` to stop it.
    Drone(Option<(f64, Timbre, f32)>),
    /// Start the metronome, change it while it plays, or `None` to stop it.
    Metronome(Option<(Setup, Sound)>),
}

/// Sums all sounds into one sample stream. Lives on the audio thread:
/// nothing here allocates.
// shortcut: score playback slot comes with score playback (Phase 2).
#[derive(Debug, Clone)]
pub struct Mixer {
    rate: f64,
    rate_hz: u32,
    tone: Voice,
    drone: Voice,
    metronome: Option<Metronome>,
    sound: Sound,
    hit: Option<Percussion>,
    played: Option<Hit>,
    position: u64,
}

impl Mixer {
    /// A silent mixer for output at `rate` samples per second.
    pub fn new(rate: u32) -> Mixer {
        Mixer {
            rate: f64::from(rate),
            rate_hz: rate,
            tone: Voice::new(f64::from(rate)),
            drone: Voice::new(f64::from(rate)),
            metronome: None,
            sound: Sound::Click,
            hit: None,
            played: None,
            position: 0,
        }
    }

    /// Apply one command.
    pub fn apply(&mut self, command: Command) {
        match command {
            Command::Tone(Some(hz)) => self.tone.play(hz, Timbre::Sine, TONE_LEVEL),
            Command::Tone(None) => self.tone.stop(),
            Command::Drone(Some((hz, timbre, volume))) => {
                self.drone
                    .play(hz, timbre, volume.clamp(0.0, 1.0) * DRONE_LEVEL);
            }
            Command::Drone(None) => self.drone.stop(),
            Command::Metronome(None) => self.metronome = None,
            Command::Metronome(Some((setup, sound))) => {
                self.sound = sound;
                match self.metronome.as_mut() {
                    Some(m) => m.change(setup),
                    None => {
                        self.metronome = Some(Metronome::new(self.rate_hz, setup, self.position));
                    }
                }
            }
        }
    }

    /// The next output sample (mono).
    pub fn next_sample(&mut self) -> f32 {
        if let Some(m) = self.metronome.as_mut()
            && m.peek().sample <= self.position
        {
            let hit = m.advance();
            if hit.gain > 0.0 {
                let accent = hit.accent == Accent::Bar;
                self.hit = Some(Percussion::new(self.sound, self.rate, hit.gain, accent));
            }
            self.played = Some(hit);
        }
        self.position += 1;
        self.tone.next_sample()
            + self.drone.next_sample()
            + self.hit.as_mut().map_or(0.0, Percussion::next_sample)
    }

    /// The metronome hit that started in the last sample, if any.
    pub fn take_hit(&mut self) -> Option<Hit> {
        self.played.take()
    }

    /// Samples played since the mixer was made.
    pub fn position(&self) -> u64 {
        self.position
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
        mixer.apply(Command::Drone(Some((440.0, Timbre::Sine, 0.5))));
        // Same frequency, different start phase: peak below the plain sum.
        let both = peak(&mut mixer);
        assert!(both > TONE_LEVEL && both <= TONE_LEVEL + DRONE_LEVEL * 0.5 + 1e-3);
        mixer.apply(Command::Tone(None));
        peak(&mut mixer); // the tone fades out
        assert!((peak(&mut mixer) - DRONE_LEVEL * 0.5).abs() < 1e-3);
        mixer.apply(Command::Drone(None));
        peak(&mut mixer);
        assert_eq!(peak(&mut mixer), 0.0);
    }

    #[test]
    fn metronome_hits_land_on_their_samples() {
        let mut mixer = Mixer::new(48_000);
        mixer.next_sample();
        mixer.apply(Command::Metronome(Some((
            Setup::default(),
            Sound::Woodblock,
        ))));
        let mut hits = Vec::new();
        let mut loud_at = Vec::new();
        for _ in 0..48_000 {
            let at = mixer.position();
            let v = mixer.next_sample();
            if let Some(h) = mixer.take_hit() {
                hits.push((at, h.sample, h.pulse));
                loud_at.push(v);
            }
        }
        // Starts where it was asked (sample 1), then every 24 000 samples.
        assert_eq!(hits, [(1, 1, 0), (24_001, 24_001, 1)]);
        // A sine starts at 0, so the very first sample is silent; the next is not.
        assert_eq!(loud_at, [0.0, 0.0]);
        assert_eq!(mixer.position(), 48_001);
        // Changing tempo keeps playing; stopping lets the last hit ring out.
        mixer.apply(Command::Metronome(Some((
            Setup {
                bpm: 60.0,
                ..Setup::default()
            },
            Sound::Click,
        ))));
        mixer.apply(Command::Metronome(None));
        assert!(mixer.next_sample().abs() < 1.0);
        assert!(mixer.take_hit().is_none());
    }
}
