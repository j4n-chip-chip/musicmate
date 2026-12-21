//! `mm-synth`: turns notes into samples. T0.2 adds a plain sine tone,
//! T1.7 the metronome sounds, T1.8 the drone voice, T2.5 the score player.
#![forbid(unsafe_code)]

mod percussion;
mod player;
mod voice;

pub use percussion::{Percussion, Sound};
pub use player::{Event, Player};
pub use voice::{Timbre, Voice};

/// A sine wave oscillator. Allocation-free, so it is safe on the audio thread.
///
/// ```
/// let mut tone = mm_synth::Sine::new(440.0, 48_000.0, 0.5);
/// assert_eq!(tone.next_sample(), 0.0); // starts at zero: no click
/// ```
#[derive(Debug, Clone)]
pub struct Sine {
    phase: f64,
    step: f64,
    amplitude: f32,
}

impl Sine {
    /// A tone of `frequency_hz` at `sample_rate_hz`, peak loudness `amplitude` (0.0..=1.0).
    pub fn new(frequency_hz: f64, sample_rate_hz: f64, amplitude: f32) -> Self {
        Self {
            phase: 0.0,
            step: frequency_hz / sample_rate_hz,
            amplitude,
        }
    }

    /// The next sample.
    pub fn next_sample(&mut self) -> f32 {
        let value = (self.phase * std::f64::consts::TAU).sin() as f32 * self.amplitude;
        self.phase = (self.phase + self.step).fract();
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_second_of_440_hz_has_440_rising_zero_crossings() {
        let rate = 48_000;
        let mut tone = Sine::new(440.0, f64::from(rate), 1.0);
        let samples: Vec<f32> = (0..rate).map(|_| tone.next_sample()).collect();
        let rising = samples
            .windows(2)
            .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
            .count();
        assert!((439..=440).contains(&rising), "got {rising}");
    }

    #[test]
    fn peak_matches_amplitude() {
        let mut tone = Sine::new(440.0, 44_100.0, 0.25);
        let peak = (0..44_100)
            .map(|_| tone.next_sample().abs())
            .fold(0.0, f32::max);
        assert!((peak - 0.25).abs() < 1e-3, "got {peak}");
    }
}
