//! Drone settings (T1.8): which note, which sound, how loud. Saved between runs.

use mm_synth::Timbre;
use mm_theory::Pitch;
use serde::{Deserialize, Serialize};

/// Lowest and highest drone note, as MIDI numbers (C2 to C6).
pub const DRONE_RANGE: (u8, u8) = (36, 84);

/// Everything the drone screen remembers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DroneSettings {
    /// The note, as a MIDI number (60 = middle C).
    pub midi: u8,
    /// Tone colour.
    pub timbre: Timbre,
    /// Volume, 0.0..=1.0.
    pub volume: f32,
}

impl Default for DroneSettings {
    fn default() -> DroneSettings {
        DroneSettings {
            midi: 57,
            timbre: Timbre::Sine,
            volume: 0.7,
        } // A3
    }
}

/// One change from the drone screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DroneAction {
    /// New note (kept within [`DRONE_RANGE`]).
    Note(u8),
    /// New tone colour.
    Timbre(Timbre),
    /// New volume (kept within 0.0..=1.0).
    Volume(f32),
}

impl DroneSettings {
    /// Apply one change.
    ///
    /// ```
    /// use mm_core::{DroneAction, DroneSettings};
    /// let mut s = DroneSettings::default();
    /// s.apply(DroneAction::Note(200));
    /// assert_eq!(s.midi, 84);
    /// ```
    pub fn apply(&mut self, action: DroneAction) {
        match action {
            DroneAction::Note(m) => self.midi = m.clamp(DRONE_RANGE.0, DRONE_RANGE.1),
            DroneAction::Timbre(t) => self.timbre = t,
            DroneAction::Volume(v) => {
                self.volume = if v.is_finite() {
                    v.clamp(0.0, 1.0)
                } else {
                    0.0
                }
            }
        }
    }

    /// The note's frequency with A4 = `a4_hz`.
    ///
    /// ```
    /// let s = mm_core::DroneSettings { midi: 69, ..Default::default() };
    /// assert_eq!(s.hz(442.0), 442.0);
    /// ```
    pub fn hz(&self, a4_hz: f64) -> f64 {
        Pitch::from_midi(self.midi, false).hz(a4_hz)
    }

    /// Settings as TOML text, for saving.
    pub fn to_toml(&self) -> String {
        toml::to_string(self).unwrap_or_default()
    }

    /// Saved settings, or the defaults if the text is missing or broken.
    pub fn from_toml(text: &str) -> DroneSettings {
        toml::from_str(text).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_are_kept_in_range_and_saved() {
        let mut s = DroneSettings::default();
        s.apply(DroneAction::Note(0));
        assert_eq!(s.midi, 36);
        s.apply(DroneAction::Volume(f32::NAN));
        assert_eq!(s.volume, 0.0);
        s.apply(DroneAction::Volume(0.3));
        s.apply(DroneAction::Timbre(Timbre::Cello));
        assert_eq!(DroneSettings::from_toml(&s.to_toml()), s);
        assert_eq!(
            DroneSettings::from_toml("midi = 'x'"),
            DroneSettings::default()
        );
    }

    #[test]
    fn follows_the_a4_reference() {
        let a3 = DroneSettings::default();
        assert!((a3.hz(442.0) - 221.0).abs() < 1e-9);
        assert!((a3.hz(415.0) - 207.5).abs() < 1e-9);
    }
}
