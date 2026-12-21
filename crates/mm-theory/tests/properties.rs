//! Property tests (T1.1): intervals undo, enharmonic MIDI, frequency round-trip.
#![allow(clippy::unwrap_used)] // test code: failing loudly is the point (AGENTS.md rule 9)

use mm_theory::{Interval, Pitch, Quality, Step, hz_to_midi, midi_to_hz_with};
use proptest::prelude::*;

fn pitch() -> impl Strategy<Value = Pitch> {
    (0..7usize, -2..=2i8, 0..=8i8).prop_map(|(s, a, o)| Pitch::new(Step::ALL[s], a, o).unwrap())
}

fn interval() -> impl Strategy<Value = Interval> {
    use Quality::*;
    let qualities = [
        DoublyDiminished,
        Diminished,
        Minor,
        Perfect,
        Major,
        Augmented,
        DoublyAugmented,
    ];
    (0..7usize, 1..=15u8).prop_filter_map("no such interval", move |(q, n)| {
        Interval::new(qualities[q], n)
    })
}

proptest! {
    #[test]
    fn up_then_down_gives_back_the_pitch(p in pitch(), i in interval()) {
        if let Some(q) = p.up(i) {
            prop_assert_eq!(q.down(i), Some(p));
            prop_assert_eq!(Interval::between(p, q), Some(i));
            prop_assert_eq!(q.midi() - p.midi(), i.semitones());
        }
    }

    #[test]
    fn enharmonic_spellings_share_a_midi_number(m in 0..=127u8) {
        let sharp = Pitch::from_midi(m, false);
        let flat = Pitch::from_midi(m, true);
        prop_assert_eq!(sharp.midi(), i32::from(m));
        prop_assert_eq!(flat.midi(), i32::from(m));
        // A diminished 2nd (like B#3 to C4) is the same piano key.
        if let Some(other) = sharp.up(Interval::new(Quality::Diminished, 2).unwrap()) {
            prop_assert_eq!(other.midi(), sharp.midi());
        }
    }

    #[test]
    fn names_read_back(p in pitch()) {
        prop_assert_eq!(p.to_string().parse::<Pitch>(), Ok(p));
    }

    #[test]
    fn frequency_round_trip_within_a_thousandth_of_a_cent(
        m in 0.0..127.0f64,
        a4 in 415.0..=466.0f64,
    ) {
        let back = hz_to_midi(midi_to_hz_with(m, a4), a4);
        prop_assert!((back - m).abs() * 100.0 < 0.001);
    }
}
