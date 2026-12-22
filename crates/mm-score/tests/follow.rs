//! T4.4 and T4.5: playing is compared with the score.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_score::{Heard, NoteRef, PlayedNote, Verdict, compare};
use proptest::prelude::*;

/// Eighth, quarter, quarter, half ... at 120.
fn score(keys: &[u8]) -> Vec<PlayedNote> {
    let mut start = 0.0;
    let note = |(i, key): (usize, &u8)| {
        let length = [0.25, 0.5, 0.5, 1.0][i % 4];
        let n = PlayedNote {
            part: 0,
            key: *key,
            start,
            length,
            bar: i / 4,
            at: NoteRef {
                part: 0,
                measure: i / 4,
                note: i % 4,
            },
        };
        start += length;
        n
    };
    keys.iter().enumerate().map(note).collect()
}

/// Played from second 3, at a speed, in a tuning.
fn play(score: &[PlayedNote], speed: f64, cents: f64) -> Vec<Heard> {
    let hear = |n: &PlayedNote| Heard {
        start: 3.0 + n.start / speed,
        midi: n.key,
        cents,
    };
    score.iter().map(hear).collect()
}

const TUNE: [u8; 12] = [60, 62, 64, 65, 67, 65, 64, 62, 60, 64, 67, 72];

#[test]
fn own_speed_and_tuning_are_fine() {
    let s = score(&TUNE);
    let r = compare(&s, &play(&s, 0.8, -30.0));
    assert!(r.verdicts.iter().all(|v| v.good()), "{r:?}");
    assert!((r.speed - 0.8).abs() < 1e-6 && (r.tuning + 30.0).abs() < 1e-6);
    assert_eq!(r.extra, 0);
}

#[test]
fn each_mistake_is_found_where_it_is() {
    let s = score(&TUNE);
    let mut h = play(&s, 1.0, 0.0);
    h[2].midi = 63; // wrong
    h[5].cents = 35.0; // sharp
    h[7].start += 0.2; // late
    h[9].start -= 0.2; // early
    h.remove(4); // left out
    h.insert(
        3,
        Heard {
            start: 4.2,
            midi: 80,
            cents: 0.0,
        },
    ); // too many
    let r = compare(&s, &h);
    assert_eq!(r.extra, 1);
    for (i, v) in r.verdicts.iter().enumerate() {
        match i {
            2 => assert_eq!(*v, Verdict::Wrong(63)),
            4 => assert_eq!(*v, Verdict::Missed),
            5 => assert!(v.out_of_tune() && !v.out_of_time()),
            7 | 9 => assert!(v.out_of_time() && !v.out_of_tune(), "{i} {v:?}"),
            _ => assert!(v.good(), "{i} {v:?}"),
        }
    }
}

#[test]
fn slowing_down_is_not_late() {
    let s = score(&[TUNE, TUNE, TUNE].concat());
    let mut h = play(&s, 1.0, 0.0);
    let mut extra = 0.0;
    for (i, n) in h.iter_mut().enumerate().skip(12) {
        extra += 0.02 * (i - 11).min(10) as f64 / 10.0;
        n.start += extra;
    }
    let r = compare(&s, &h);
    assert!(r.verdicts.iter().all(|v| v.good()), "{r:?}");
}

#[test]
fn silence_and_an_empty_score() {
    let s = score(&TUNE);
    let r = compare(&s, &[]);
    assert!(r.verdicts.iter().all(|v| *v == Verdict::Missed));
    let r = compare(&[], &play(&s, 1.0, 0.0));
    assert_eq!((r.verdicts.len(), r.extra), (0, 12));
}

proptest! {
    #[test]
    fn a_perfect_player_is_always_perfect(
        keys in prop::collection::vec(40_u8..90, 3..40),
        speed in 0.6_f64..1.6,
        cents in -45.0_f64..45.0,
    ) {
        let s = score(&keys);
        let r = compare(&s, &play(&s, speed, cents));
        let good = r.verdicts.iter().all(|v| v.good());
        prop_assert!(good, "{:?}", r);
        prop_assert!((r.speed - speed).abs() < 1e-6);
    }
}
