//! `mm-theory`: notes and other music facts (no I/O).
#![forbid(unsafe_code)]

mod dictionary;
mod fingering;
mod instrument;
mod key;
mod pitch;
mod tempo;

pub use dictionary::{Dictionary, Entry, dictionary};
pub use fingering::{Chart, Fingering, Spot, fingering_chart};
pub use instrument::{
    Drum, Instrument, InstrumentError, Transposition, instruments, parse_instruments,
};
pub use key::{ChordQuality, Clef, Key, Mode, Scale, ScaleKind};
pub use pitch::{BadNoteName, Interval, Pitch, Quality, Step, hz_to_midi, midi_to_hz_with};
pub use tempo::{tempo_name, tempo_names};

/// MIDI note number for a scientific pitch name like `"A4"`, `"Bb0"` or `"F#3"`.
/// Middle C (`"C4"`) is 60. Returns `None` for anything else.
///
/// ```
/// assert_eq!(mm_theory::note_to_midi("A4"), Some(69));
/// assert_eq!(mm_theory::note_to_midi("Bb0"), Some(22));
/// ```
pub fn note_to_midi(name: &str) -> Option<u8> {
    let mut chars = name.chars();
    let step = match chars.next()? {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    let (alter, octave) = if let Some(o) = rest.strip_prefix('#') {
        (1, o)
    } else if let Some(o) = rest.strip_prefix('b') {
        (-1, o)
    } else {
        (0, rest)
    };
    let octave: i32 = octave.parse().ok()?;
    u8::try_from((octave + 1) * 12 + step + alter)
        .ok()
        .filter(|m| *m <= 127)
}

/// Frequency in Hz of a MIDI note in equal temperament with A4 = 440 Hz.
///
/// ```
/// assert_eq!(mm_theory::midi_to_hz(69), 440.0);
/// ```
pub fn midi_to_hz(midi: u8) -> f64 {
    midi_to_hz_with(f64::from(midi), 440.0)
}

/// How far `hz` is from `reference_hz`, in cents (100 cents = 1 semitone).
///
/// ```
/// assert!((mm_theory::cents(880.0, 440.0) - 1200.0).abs() < 1e-9);
/// ```
pub fn cents(hz: f64, reference_hz: f64) -> f64 {
    1200.0 * (hz / reference_hz).log2()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_names_map_to_midi() {
        assert_eq!(note_to_midi("C4"), Some(60));
        assert_eq!(note_to_midi("C-1"), Some(0));
        assert_eq!(note_to_midi("F#3"), Some(54));
        assert_eq!(note_to_midi("E1"), Some(28));
        assert_eq!(note_to_midi("C8"), Some(108));
        assert_eq!(note_to_midi("G9"), Some(127));
    }

    #[test]
    fn bad_names_are_rejected() {
        for bad in ["", "H4", "C", "Cx4", "A#", "G#9", "Cb-1"] {
            assert_eq!(note_to_midi(bad), None, "{bad}");
        }
    }

    #[test]
    fn low_notes_have_known_frequencies() {
        assert!((midi_to_hz(28) - 41.2034).abs() < 1e-3); // E1, double bass
        assert!((midi_to_hz(21) - 27.5).abs() < 1e-9); // A0, piano
        assert!(cents(440.0, 440.0).abs() < 1e-12);
    }
}
