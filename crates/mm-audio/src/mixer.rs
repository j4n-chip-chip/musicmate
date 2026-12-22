//! The output mixer: every sound the app makes, summed in one callback.

use mm_clock::{Accent, Hit, Metronome, Setup};
use mm_dsp::Track;
use mm_synth::{Percussion, Player, Sound, Timbre, Voice};

/// Loudness of the reference tone, and of the drone at full volume (0.0..=1.0 peak).
const TONE_LEVEL: f32 = 0.3;
const DRONE_LEVEL: f32 = 0.4;

/// A change to what the speaker plays, sent from the app to the audio thread.
#[derive(Debug, Clone)]
pub enum Command {
    /// Reference tone at this frequency in Hz, or `None` to stop it.
    Tone(Option<f64>),
    /// Drone (a held note to play along with): frequency in Hz, tone colour
    /// and volume (0.0..=1.0), or `None` to stop it.
    Drone(Option<(f64, Timbre, f32)>),
    /// Start the metronome, change it while it plays, or `None` to stop it.
    Metronome(Option<(Setup, Sound)>),
    /// Play a score from its start (made with [`Player::new`]), or `None` to stop.
    Score(Option<Box<Player>>),
    /// Move the playing score to this sample.
    ScoreSeek(u64),
    /// Loop the playing score between these samples, or `None` to stop looping.
    ScoreLoop(Option<(u64, u64)>),
    /// Play a recording, or stop it.
    Track(Option<Box<Track>>),
    /// Go to a sample of the recording.
    TrackSeek(u64),
    /// Repeat between two samples of the recording.
    TrackLoop(Option<(u64, u64)>),
    /// Speed (1 = as recorded) and semitones up or down.
    TrackChange(f64, i32),
}

/// Sums all sounds into one sample stream. Lives on the audio thread:
/// nothing here allocates.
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
    score: Option<Box<Player>>,
    track: Option<Box<Track>>,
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
            score: None,
            track: None,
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
            // shortcut: the old score is freed here on the audio thread (once per
            // Play/Stop, not per buffer); add a return queue if that ever glitches.
            Command::Score(player) => self.score = player,
            Command::ScoreSeek(pos) => self.score.iter_mut().for_each(|p| p.seek(pos)),
            Command::ScoreLoop(range) => self.score.iter_mut().for_each(|p| p.set_loop(range)),
            Command::Track(track) => self.track = track,
            Command::TrackSeek(pos) => self.track.iter_mut().for_each(|t| t.seek(pos)),
            Command::TrackLoop(range) => self.track.iter_mut().for_each(|t| t.set_loop(range)),
            Command::TrackChange(speed, up) => {
                self.track.iter_mut().for_each(|t| t.change(speed, up));
            }
        }
    }

    /// Where the playing score is, in samples from its start (`None` when
    /// no score is loaded).
    pub fn score_position(&self) -> Option<u64> {
        self.score.as_ref().map(|p| p.position())
    }

    /// Which sample of the recording plays (`None` without one).
    pub fn track_position(&self) -> Option<u64> {
        self.track.as_ref().map(|t| t.position())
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
            + self.score.as_mut().map_or(0.0, |p| p.next_sample())
            + self.track.as_mut().map_or(0.0, |t| t.next_sample())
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
    fn a_recording_plays_changes_and_stops() {
        let mut mixer = Mixer::new(48_000);
        assert_eq!(mixer.track_position(), None);
        let sound = std::sync::Arc::new(vec![8_192_i16; 96_000]);
        let track = Track::new(sound, 48_000, 48_000);
        mixer.apply(Command::Track(Some(Box::new(track))));
        assert!((peak(&mut mixer) - 0.25).abs() < 0.02);
        assert_eq!(mixer.track_position(), Some(48_000));
        mixer.apply(Command::TrackChange(0.5, 0));
        peak(&mut mixer);
        assert_eq!(mixer.track_position(), Some(72_000));
        mixer.apply(Command::TrackLoop(Some((0, 24_000))));
        mixer.apply(Command::TrackSeek(0));
        peak(&mut mixer);
        assert_eq!(mixer.track_position(), Some(0));
        mixer.apply(Command::Track(None));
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
