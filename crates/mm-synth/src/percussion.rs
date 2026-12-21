//! Metronome sounds (T1.7), made from two decaying sine waves each.
//! Synthesised here, so there are no sample files and no licences to track.

use serde::{Deserialize, Serialize};

use crate::Sine;

/// Loudest a metronome sound gets (peak, 0.0..=1.0).
const PEAK: f32 = 0.8;

/// Which metronome sound to play.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sound {
    /// Short, bright tick.
    #[default]
    Click,
    /// Hollow wooden knock.
    Woodblock,
    /// Ringing metal bell.
    Cowbell,
}

impl Sound {
    /// Every sound, in menu order.
    pub const ALL: [Sound; 3] = [Sound::Click, Sound::Woodblock, Sound::Cowbell];

    /// (first partial Hz, second partial Hz, decay ms, length ms)
    fn shape(self) -> (f64, f64, f32, f32) {
        match self {
            Sound::Click => (1_000.0, 2_500.0, 6.0, 40.0),
            Sound::Woodblock => (880.0, 1_420.0, 25.0, 120.0),
            Sound::Cowbell => (560.0, 845.0, 110.0, 400.0),
        }
    }
}

/// One metronome hit. Allocation-free, so it is safe on the audio thread.
///
/// ```
/// use mm_synth::{Percussion, Sound};
/// let mut hit = Percussion::new(Sound::Woodblock, 48_000.0, 1.0, false);
/// let loudest = (0..1_000).map(|_| hit.next_sample().abs()).fold(0.0, f32::max);
/// assert!(loudest > 0.3);
/// ```
#[derive(Debug, Clone)]
pub struct Percussion {
    low: Sine,
    high: Sine,
    envelope: f32,
    fade: f32,
    left: u32,
}

impl Percussion {
    /// A hit of `sound` at loudness `gain` (0.0..=1.0). `accent` plays it a
    /// fifth higher, for the first beat of the bar.
    pub fn new(sound: Sound, rate: f64, gain: f32, accent: bool) -> Percussion {
        let (f1, f2, decay_ms, length_ms) = sound.shape();
        let pitch = if accent { 1.5 } else { 1.0 };
        let rate32 = rate as f32;
        Percussion {
            low: Sine::new(f1 * pitch, rate, 0.6),
            high: Sine::new(f2 * pitch, rate, 0.4),
            envelope: gain.clamp(0.0, 1.0) * PEAK,
            fade: (-1.0 / (decay_ms / 1000.0 * rate32)).exp(),
            left: (length_ms / 1000.0 * rate32) as u32,
        }
    }

    /// The next sample; 0.0 once the hit has died away.
    pub fn next_sample(&mut self) -> f32 {
        if self.left == 0 {
            return 0.0;
        }
        self.left -= 1;
        let value = (self.low.next_sample() + self.high.next_sample()) * self.envelope;
        self.envelope *= self.fade;
        value
    }

    /// Whether the hit has finished.
    ///
    /// ```
    /// let mut hit = mm_synth::Percussion::new(mm_synth::Sound::Click, 48_000.0, 1.0, false);
    /// (0..48_000).for_each(|_| { hit.next_sample(); });
    /// assert!(hit.is_done());
    /// ```
    pub fn is_done(&self) -> bool {
        self.left == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(sound: Sound, gain: f32, accent: bool) -> Vec<f32> {
        let mut hit = Percussion::new(sound, 48_000.0, gain, accent);
        (0..24_000).map(|_| hit.next_sample()).collect()
    }

    fn rising(samples: &[f32]) -> usize {
        samples[..1_000]
            .windows(2)
            .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
            .count()
    }

    #[test]
    fn every_sound_is_short_quiet_at_the_end_and_never_too_loud() {
        for sound in Sound::ALL {
            let s = render(sound, 1.0, true);
            let peak = s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(peak > 0.3 && peak <= PEAK, "{sound:?} peak {peak}");
            let end = s.len() - 1;
            assert_eq!(s[end], 0.0, "{sound:?} still sounding after 0.5 s");
        }
    }

    #[test]
    fn gain_scales_and_accent_is_higher() {
        let loud = render(Sound::Cowbell, 1.0, false);
        let soft = render(Sound::Cowbell, 0.5, false);
        assert!((soft[100] * 2.0 - loud[100]).abs() < 1e-5);
        assert!(render(Sound::Click, 0.0, false).iter().all(|v| *v == 0.0));
        let plain = rising(&render(Sound::Woodblock, 1.0, false));
        let accent = rising(&render(Sound::Woodblock, 1.0, true));
        assert!(accent > plain, "{accent} vs {plain}");
    }
}
