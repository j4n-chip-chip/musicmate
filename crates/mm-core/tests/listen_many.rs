//! T3.5: many notes at once, on made-up piano and guitar sound.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_core::instruments;
use mm_core::listen::write_down_many;
use mm_score::{Hints, Item, Score, TimedNote, bar_problems, playback, write_chords};
use mm_test_support::{fade, silence};
use mm_theory::{Instrument, midi_to_hz};

const RATE: u32 = 44_100;

fn instrument(name: &str) -> Instrument {
    let all = instruments().unwrap();
    all.into_iter().find(|i| i.name == name).unwrap()
}

/// Struck strings: a few overtones that die away. (start, seconds, midi)
fn play(notes: &[(f64, f64, u8)]) -> Vec<f32> {
    let end = notes.iter().map(|n| n.0 + n.1).fold(0.0, f64::max);
    let mut sound = silence(RATE, end + 0.5);
    for &(start, seconds, midi) in notes {
        let from = (start * f64::from(RATE)) as usize;
        let mut tone: Vec<f32> = (0..(seconds * f64::from(RATE)) as usize)
            .map(|i| {
                let t = i as f64 / f64::from(RATE);
                let wave: f64 = [(1.0, 1.0), (2.0, 0.35), (3.0, 0.12)]
                    .iter()
                    .map(|(n, a)| a * (std::f64::consts::TAU * midi_to_hz(midi) * n * t).sin())
                    .sum();
                (0.18 * wave * (-2.0 * t).exp()) as f32
            })
            .collect();
        fade(&mut tone, RATE, 0.005, 0.02);
        sound
            .iter_mut()
            .skip(from)
            .zip(&tone)
            .for_each(|(s, t)| *s += t);
    }
    sound
}

/// (beat of the start, midi) of every note that sounds.
fn heard(score: &Score) -> Vec<(i64, u8)> {
    let p = playback(score, 1.0);
    let tempo = p.tempos.first().map_or(120.0, |t| t.1);
    let mut out: Vec<(i64, u8)> = p
        .notes
        .iter()
        .map(|n| ((n.start * tempo / 60.0 * 2.0).round() as i64, n.key))
        .collect();
    out.sort_unstable();
    out
}

#[test]
fn a_simple_piano_piece_is_at_least_80_percent_right() {
    // Right hand a tune, left hand chords and bass notes, in C, 4/4 at 90.
    let beat = 60.0 / 90.0;
    let tune: [u8; 16] = [
        72, 74, 76, 77, 79, 76, 72, 76, 77, 74, 71, 74, 76, 72, 67, 72,
    ];
    let left: [&[u8]; 8] = [
        &[48, 55],
        &[52, 55],
        &[48, 55],
        &[52, 55],
        &[50, 57],
        &[43, 55],
        &[48, 55],
        &[48, 52],
    ];
    let mut notes = Vec::new();
    for (i, m) in tune.iter().enumerate() {
        notes.push((i as f64 * beat, beat * 0.95, *m));
    }
    for (i, chord) in left.iter().enumerate() {
        for m in *chord {
            notes.push((i as f64 * 2.0 * beat, 2.0 * beat * 0.95, *m));
        }
    }
    let got = write_down_many(
        &play(&notes),
        RATE,
        &instrument("Piano"),
        Some(90.0),
        4,
        "P",
    );
    let got = Score::from_musicxml(&got.unwrap().xml).unwrap();
    assert_eq!(bar_problems(&got), []);
    assert_eq!(got.parts[0].name, "Piano");
    let mut want: Vec<(i64, u8)> = notes
        .iter()
        .map(|n| ((n.0 / beat * 2.0).round() as i64, n.2))
        .collect();
    want.sort_unstable();
    let found = heard(&got);
    let right = want.iter().filter(|w| found.contains(w)).count();
    let extra = found.iter().filter(|f| !want.contains(f)).count();
    println!("piano: {right} of {} right, {extra} extra", want.len());
    assert!(
        right * 100 >= want.len() * 80 && extra * 100 <= want.len() * 20,
        "{found:?}"
    );
}

#[test]
fn guitar_chords_are_written_an_octave_up_on_one_staff() {
    let chords: [&[u8]; 4] = [&[48, 52, 55], &[53, 57, 60], &[55, 59, 62], &[48, 52, 55]];
    let notes: Vec<(f64, f64, u8)> = chords
        .iter()
        .enumerate()
        .flat_map(|(i, c)| c.iter().map(move |m| (i as f64, 0.95, *m)))
        .collect();
    let got = write_down_many(
        &play(&notes),
        RATE,
        &instrument("Guitar"),
        Some(60.0),
        4,
        "G",
    );
    let got = got.unwrap();
    assert!(!got.xml.contains("<staves>"));
    let score = Score::from_musicxml(&got.xml).unwrap();
    let sounding = heard(&score);
    let want: Vec<(i64, u8)> = notes.iter().map(|n| ((n.0 * 2.0) as i64, n.2)).collect();
    let right = want.iter().filter(|w| sounding.contains(w)).count();
    println!("guitar: {right} of {} right", want.len());
    assert!(right * 100 >= want.len() * 80, "{sounding:?}");
    // Written an octave above the sound.
    let first = score.parts[0].measures[0]
        .items
        .iter()
        .find_map(|i| match i {
            Item::Note(n) => n.pitch.as_ref().map(|p| p.octave),
            _ => None,
        });
    assert_eq!(first, Some(4));
}

#[test]
fn hands_stay_apart_rests_fill_gaps_and_unsure_notes_are_coloured() {
    let note = |start: f64, midi, unsure| TimedNote {
        start,
        end: start + 0.95,
        midi,
        unsure,
    };
    let hints = Hints {
        title: "T".into(),
        bpm: Some(60.0),
        beats: 4,
    };
    // The left hand comes in on beat 3 only.
    let notes = [
        note(0.0, 72, false),
        note(1.0, 74, true),
        note(2.0, 76, false),
        note(2.0, 40, false),
        note(2.0, 47, false),
        note(2.0, 76, false),
    ];
    let (score, _) = write_chords(&notes, &hints, true).unwrap();
    assert_eq!(bar_problems(&score), []);
    let xml = score.to_musicxml();
    assert_eq!(xml.matches("color=\"#B38600\"").count(), 1);
    assert_eq!(xml.matches("<staff>2</staff>").count(), 4); // rest, two notes, rest
    assert_eq!(heard(&score).len(), 5);
    // Changing the unsure note makes it a normal one.
    let fixed = score.apply(&mm_score::Command::Move("mm-0-0-1".parse().unwrap(), 1));
    assert!(!fixed.unwrap().to_musicxml().contains("color="));
    assert!(write_chords(&[], &hints, true).is_err());
    let (one, _) = write_chords(&notes, &hints, false).unwrap();
    assert!(!one.to_musicxml().contains("<staff>"));
}
