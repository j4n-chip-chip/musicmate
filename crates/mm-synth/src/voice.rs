//! Drone and reference-tone voice (T1.8): a held note with a few tone
//! colours, smooth fades and pitch changes, so it never clicks.

use std::f64::consts::TAU;

use serde::{Deserialize, Serialize};

/// Fade in and out time, in seconds.
const FADE_SECONDS: f32 = 0.03;

/// The tone colour of a held note.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Timbre {
    /// Pure tone (best for hearing beats while tuning).
    #[default]
    Sine,
    /// Soft organ: octave partials like 8', 4' and 2' pipes.
    Organ,
    /// Bowed-string-like: many strong overtones.
    Cello,
}

impl Timbre {
    /// Every timbre, in menu order.
    pub const ALL: [Timbre; 3] = [Timbre::Sine, Timbre::Organ, Timbre::Cello];

    /// Loudness of harmonics 1, 2, 3...
    // shortcut: additive approximations, not soundfont samples; add a soundfont if the owner wants real instruments.
    fn harmonics(self) -> &'static [f64] {
        match self {
            Timbre::Sine => &[1.0],
            Timbre::Organ => &[1.0, 0.5, 0.0, 0.25, 0.0, 0.0, 0.0, 0.12],
            Timbre::Cello => &[1.0, 0.8, 0.6, 0.5, 0.35, 0.3, 0.2, 0.15],
        }
    }
}

/// A held note. Allocation-free, so it is safe on the audio thread.
///
/// ```
/// use mm_synth::{Timbre, Voice};
/// let mut v = Voice::new(48_000.0);
/// v.play(440.0, Timbre::Organ, 0.5);
/// assert!(v.is_playing());
/// v.stop();
/// (0..4_800).for_each(|_| { v.next_sample(); });
/// assert!(!v.is_playing());
/// ```
#[derive(Debug, Clone)]
pub struct Voice {
    rate: f64,
    phase: f64,
    step: f64,
    timbre: Timbre,
    gain: f32,
    target: f32,
    ramp: f32,
}

impl Voice {
    /// A silent voice at `rate` samples per second.
    pub fn new(rate: f64) -> Voice {
        Voice {
            rate,
            phase: 0.0,
            step: 0.0,
            timbre: Timbre::Sine,
            gain: 0.0,
            target: 0.0,
            ramp: 1.0 / (FADE_SECONDS * rate as f32).max(1.0),
        }
    }

    /// Play (or glide to) `hz` with peak loudness `level` (0.0..=1.0).
    /// From silence it fades in; while sounding, the wave carries on
    /// smoothly at the new pitch and loudness.
    pub fn play(&mut self, hz: f64, timbre: Timbre, level: f32) {
        if !self.is_playing() {
            self.phase = 0.0;
        }
        self.step = hz / self.rate;
        self.timbre = timbre;
        self.target = level.clamp(0.0, 1.0);
    }

    /// Fade out.
    pub fn stop(&mut self) {
        self.target = 0.0;
    }

    /// Whether anything can still be heard.
    pub fn is_playing(&self) -> bool {
        self.gain > 0.0 || self.target > 0.0
    }

    /// The next sample.
    pub fn next_sample(&mut self) -> f32 {
        self.gain = if self.gain < self.target {
            (self.gain + self.ramp).min(self.target)
        } else {
            (self.gain - self.ramp).max(self.target)
        };
        if self.gain <= 0.0 {
            return 0.0;
        }
        let partials = self.timbre.harmonics();
        let total: f64 = partials.iter().sum();
        let mut value = 0.0;
        for (h, amp) in (1..).zip(partials) {
            let h = f64::from(h);
            if h * self.step >= 0.5 {
                break; // above half the sample rate it would alias
            }
            value += amp * (TAU * self.phase * h).sin();
        }
        self.phase = (self.phase + self.step).fract();
        (value / total) as f32 * self.gain
    }
}
