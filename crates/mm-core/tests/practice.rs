//! T4.4, T4.5: a made-up player with known mistakes; the right bars are flagged.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_core::instruments;
use mm_core::practice::{Checked, check, exercise};
use mm_core::quest::sight_levels;
use mm_score::{Playback, Score, Verdict, playback};

const RATE: u32 = 48_000;

fn made(instrument: &str, level: usize, seed: u64) -> (String, Playback) {
    let all = instruments().unwrap();
    let i = all.iter().find(|i| i.name == instrument).unwrap();
    let xml = exercise(&sight_levels().unwrap()[level], i, seed).unwrap();
    let p = playback(&Score::from_musicxml(&xml).unwrap(), 1.0);
    (xml, p)
}

/// Play it: `change` gives (cents, seconds late, silent) for each note.
fn sound(p: &Playback, speed: f64, change: impl Fn(usize) -> (f64, f64, bool)) -> Vec<f32> {
    let mut out = vec![0.0_f32; ((p.length / speed + 2.0) * f64::from(RATE)) as usize];
    for (i, n) in p.notes.iter().enumerate() {
        let (cents, late, silent) = change(i);
        if silent {
            continue;
        }
        let hz = 440.0 * 2_f64.powf((f64::from(n.key) - 69.0 + cents / 100.0) / 12.0);
        let from = ((0.7 + n.start / speed + late) * f64::from(RATE)) as usize;
        let len = (n.length / speed * 0.9 * f64::from(RATE)) as usize;
        for k in 0..len {
            let t = k as f64 / f64::from(RATE);
            let fade = (k.min(len - k) as f64 / 480.0).min(1.0);
            let wave: f64 = (1..6)
                .map(|h| (t * hz * f64::from(h) * std::f64::consts::TAU).sin() / f64::from(h))
                .sum();
            out[from + k] += (wave * fade * 0.2) as f32;
        }
    }
    out
}

fn bad_bars(notes: &[Checked]) -> Vec<&str> {
    let mut bars: Vec<&str> = notes
        .iter()
        .filter(|n| !n.verdict.good())
        .map(|n| n.bar.as_str())
        .collect();
    bars.dedup();
    bars
}

#[test]
fn good_playing_is_all_right_on_different_instruments() {
    for (name, level) in [
        ("Violin", 2),
        ("Clarinet in Bb", 1),
        ("Cello", 3),
        ("Flute", 2),
        ("Trumpet in Bb", 0),
    ] {
        for seed in 0..3 {
            let (xml, p) = made(name, level, seed);
            let (notes, report) =
                check(&xml, 0, &sound(&p, 0.9, |_| (-12.0, 0.0, false)), RATE).unwrap();
            assert_eq!(notes.len(), p.notes.len());
            assert_eq!(
                bad_bars(&notes),
                Vec::<&str>::new(),
                "{name} {seed} {report:?}"
            );
            assert!((report.tuning + 12.0).abs() < 4.0, "{}", report.tuning);
            assert!((report.speed - 0.9).abs() < 0.02, "{}", report.speed);
        }
    }
}

#[test]
fn an_out_of_tune_bar_a_late_note_and_a_gap_are_flagged() {
    let (xml, p) = made("Violin", 2, 4);
    let bar = |i: usize| p.notes[i].at.measure;
    let late = p.notes.iter().position(|n| n.at.measure == 5).unwrap();
    let gap = p.notes.iter().position(|n| n.at.measure == 7).unwrap();
    let playing = sound(&p, 1.0, |i| {
        let cents = if bar(i) == 2 { 35.0 } else { 0.0 };
        (cents, if i == late { 0.25 } else { 0.0 }, i == gap)
    });
    let (notes, _) = check(&xml, 0, &playing, RATE).unwrap();
    assert_eq!(bad_bars(&notes), ["3", "6", "8"], "{notes:#?}");
    for n in notes.iter().filter(|n| n.bar == "3") {
        assert!(n.verdict.out_of_tune(), "{n:?}");
        assert!(matches!(n.verdict, Verdict::Right { cents, .. } if (cents - 35.0).abs() < 5.0));
    }
    assert!(notes[late].verdict.out_of_time());
    assert_eq!(notes[gap].verdict, Verdict::Missed);
}

#[test]
fn a_wrong_note_is_named_as_written() {
    let (xml, p) = made("Clarinet in Bb", 0, 1);
    let playing = sound(&p, 1.0, |i| (if i == 3 { 400.0 } else { 0.0 }, 0.0, false));
    let (notes, _) = check(&xml, 0, &playing, RATE).unwrap();
    assert_eq!(bad_bars(&notes).len(), 1);
    let want: mm_core::Pitch = notes[3].name.parse().unwrap();
    let got: mm_core::Pitch = notes[3].heard.as_ref().unwrap().parse().unwrap();
    assert_eq!(got.midi() - want.midi(), 4);
    // The clarinet reads a whole step above what sounds.
    assert_eq!(want.midi() - i32::from(p.notes[3].key), 2);
}

#[test]
fn problems_have_clear_messages() {
    let (xml, _) = made("Violin", 0, 1);
    let quiet = check(&xml, 0, &vec![0.0; 48_000], RATE).unwrap_err();
    assert!(quiet.to_string().contains("microphone"));
    assert!(
        check(&xml, 1, &[0.0; 10], RATE)
            .unwrap_err()
            .to_string()
            .contains("no notes")
    );
    assert!(check("<x/>", 0, &[0.0; 10], RATE).is_err());
}
