//! T3.6: chord names on a page.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_score::{BeatChord, Hints, Item, Score, bar_problems, write_chord_names};

fn chord(root: u8, steps: &[u8], kind: &str) -> Option<BeatChord> {
    Some(BeatChord {
        root,
        steps: steps.to_vec(),
        kind: kind.into(),
    })
}

fn hints(beats: u8) -> Hints {
    Hints {
        title: "T".into(),
        bpm: None,
        beats,
    }
}

#[test]
fn names_stand_on_the_beat_where_the_chord_starts() {
    let (d, a7) = (chord(2, &[0, 4, 7], ""), chord(9, &[0, 4, 7, 10], "7"));
    let fsm = chord(6, &[0, 3, 7], "m");
    let beats = [&d, &d, &a7, &None, &fsm, &a7, &d, &d, &d].map(Clone::clone);
    let score = write_chord_names(&beats, &hints(4)).unwrap();
    assert_eq!(bar_problems(&score), []);
    assert_eq!(score.start(0).fifths, 2);
    let bars = &score.parts[0].measures;
    let count = |i: usize| {
        let chord = |x: &&Item| matches!(x, Item::Harmony { .. });
        bars[i].items.iter().filter(chord).count()
    };
    assert_eq!([count(0), count(1), count(2)], [2, 3, 1]);
    let xml = score.to_musicxml();
    assert!(xml.contains("<root-step>F</root-step>") && xml.contains("<root-alter>1</root-alter>"));
    // The second name comes after the first chord's three notes.
    let second = xml.match_indices("<harmony").nth(1).unwrap().0;
    assert_eq!(xml[..second].matches("<note").count(), 3);
    assert_eq!(Score::from_musicxml(&xml).unwrap(), score);
}

#[test]
fn no_chords_is_an_error_and_three_beats_fit_a_waltz() {
    assert!(write_chord_names(&[], &hints(4)).is_err());
    assert!(write_chord_names(&[None, None], &hints(4)).is_err());
    let c = chord(0, &[0, 4, 7], "");
    let score = write_chord_names(&vec![c; 6], &hints(3)).unwrap();
    assert_eq!(score.parts[0].measures.len(), 2);
    assert_eq!(bar_problems(&score), []);
}
