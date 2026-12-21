//! All 15 major and 15 minor key signatures (T1.1).
#![allow(clippy::unwrap_used)] // test code: failing loudly is the point (AGENTS.md rule 9)

use Step::*;
use mm_theory::{Key, Mode, Step};

/// (tonic, alter, sharps(+)/flats(-)) for every major key, then every minor key.
const MAJOR: [(Step, i8, i8); 15] = [
    (C, -1, -7),
    (G, -1, -6),
    (D, -1, -5),
    (A, -1, -4),
    (E, -1, -3),
    (B, -1, -2),
    (F, 0, -1),
    (C, 0, 0),
    (G, 0, 1),
    (D, 0, 2),
    (A, 0, 3),
    (E, 0, 4),
    (B, 0, 5),
    (F, 1, 6),
    (C, 1, 7),
];
const MINOR: [(Step, i8, i8); 15] = [
    (A, -1, -7),
    (E, -1, -6),
    (B, -1, -5),
    (F, 0, -4),
    (C, 0, -3),
    (G, 0, -2),
    (D, 0, -1),
    (A, 0, 0),
    (E, 0, 1),
    (B, 0, 2),
    (F, 1, 3),
    (C, 1, 4),
    (G, 1, 5),
    (D, 1, 6),
    (A, 1, 7),
];

const SHARPS: [Step; 7] = [F, C, G, D, A, E, B];
const FLATS: [Step; 7] = [B, E, A, D, G, C, F];

fn check(table: &[(Step, i8, i8)], mode: Mode) {
    for &(tonic, alter, fifths) in table {
        let key = Key::new(tonic, alter, mode).unwrap();
        assert_eq!(key.fifths(), fifths, "{tonic:?} {alter} {mode:?}");
        let n = usize::from(fifths.unsigned_abs());
        let expected: Vec<(Step, i8)> = if fifths >= 0 {
            SHARPS[..n].iter().map(|s| (*s, 1)).collect()
        } else {
            FLATS[..n].iter().map(|s| (*s, -1)).collect()
        };
        assert_eq!(key.signature(), expected, "{tonic:?} {alter} {mode:?}");
        // The key's own scale uses exactly the signature's sharps or flats.
        let scale = key.scale(4).unwrap();
        for note in &scale {
            let want = expected
                .iter()
                .find(|(s, _)| *s == note.step())
                .map_or(0, |(_, a)| *a);
            assert_eq!(note.alter(), want, "{note} in {tonic:?} {alter} {mode:?}");
        }
    }
}

#[test]
fn all_major_keys() {
    check(&MAJOR, Mode::Major);
}

#[test]
fn all_minor_keys() {
    check(&MINOR, Mode::Minor);
}

#[test]
fn keys_past_seven_sharps_or_flats_do_not_exist() {
    for (tonic, alter, mode) in [
        (G, 1, Mode::Major),
        (F, -1, Mode::Major),
        (D, -1, Mode::Minor),
        (E, 1, Mode::Minor),
    ] {
        assert_eq!(Key::new(tonic, alter, mode), None, "{tonic:?} {alter}");
    }
}
