//! T4.4: every exercise fits the instrument, the key and the level's rules.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_quest::{SightLevel, major_key, rhythm_reading, sight_levels, sight_reading};
use mm_theory::{Pitch, instruments};
use proptest::prelude::*;

fn place(p: Pitch) -> i32 {
    i32::from(p.octave()) * 7 + p.step() as i32
}

fn check(level: &SightLevel, instrument: usize, seed: u64) {
    let i = &instruments().unwrap()[instrument];
    let e = sight_reading(level, i, seed).unwrap_or_else(|| panic!("{} {}", i.name, level.name));
    assert_eq!(e, sight_reading(level, i, seed).unwrap());
    let about = format!("{} {} {e:?}", i.name, level.name);

    // Rhythm: full bars, only lengths of this level.
    assert_eq!(e.bars.len(), level.bars, "{about}");
    assert!(level.beats.contains(&e.beats), "{about}");
    let lengths: Vec<i8> = level.rhythms.iter().flatten().copied().collect();
    for bar in &e.bars {
        assert_eq!(bar.iter().map(|n| n.1).sum::<u8>(), e.beats * 2, "{about}");
        for (p, l) in bar {
            let l = *l as i8;
            assert!(
                lengths.contains(&if p.is_some() { l } else { -l }),
                "{about}"
            );
        }
    }

    assert!(e.bars.last().unwrap().last().unwrap().1 >= 2, "{about}");

    // Key: only its notes; starts and ends on the key note.
    assert!(e.fifths.abs() <= level.signs, "{about}");
    let key = major_key(e.fifths).unwrap();
    let signs = key.signature();
    let all: Vec<Option<Pitch>> = e.bars.iter().flatten().map(|n| n.0).collect();
    let notes: Vec<Pitch> = all.iter().flatten().copied().collect();
    for p in &notes {
        let want = signs.iter().find(|s| s.0 == p.step()).map_or(0, |s| s.1);
        assert_eq!(p.alter(), want, "{about}");
    }
    for end in [all.first(), all.last()] {
        assert_eq!(end.unwrap().unwrap().step(), key.tonic(), "{about}");
    }

    // Range: the instrument's, one ledger line, and the level's span and leap.
    let bottom = place(e.clef.bottom_line());
    for p in &notes {
        let sounding = i.sounding(*p).unwrap().midi();
        assert!(
            (i.lowest.midi()..=i.highest.midi()).contains(&sounding),
            "{about}"
        );
        assert!((-2..=10).contains(&(place(*p) - bottom)), "{about}");
    }
    let places: Vec<i32> = notes.iter().map(|p| place(*p)).collect();
    let wide = places.iter().max().unwrap() - places.iter().min().unwrap();
    assert!((wide as usize) < level.span, "{about}");
    assert!(
        places
            .windows(2)
            .all(|w| w[0].abs_diff(w[1]) as usize <= level.leap),
        "{about}"
    );
}

#[test]
fn every_instrument_gets_an_exercise_at_every_level() {
    for level in sight_levels().unwrap() {
        for i in 0..instruments().unwrap().len() {
            for seed in 0..5 {
                check(&level, i, seed);
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    #[test]
    fn exercises_fit_range_key_and_level(level in 0_usize..5, i in 0_usize..41, seed in any::<u64>()) {
        check(&sight_levels().unwrap()[level], i, seed);
    }
}

#[test]
fn rhythms_have_full_bars_and_right_starts() {
    for level in sight_levels().unwrap() {
        for seed in 0..50 {
            let e = rhythm_reading(&level, seed).unwrap();
            assert_eq!(e.bars.len(), level.bars);
            let beat = 60_000.0 / f64::from(e.bpm);
            let mut starts = e.starts_ms().into_iter();
            for (b, bar) in e.bars.iter().enumerate() {
                let mut at = 0_u8;
                for (n, (pitch, length)) in bar.iter().enumerate() {
                    if pitch.is_some() {
                        let ms = beat * (b as f64 * f64::from(e.beats) + f64::from(at) / 2.0);
                        let (bar, note, start) = starts.next().unwrap();
                        assert_eq!((bar, note), (b, n));
                        assert!((start - ms).abs() < 0.01, "{start} {ms}");
                    }
                    at += length;
                }
                assert_eq!(at, e.beats * 2, "{} {seed}", level.name);
            }
            assert_eq!(starts.next(), None);
        }
    }
}
