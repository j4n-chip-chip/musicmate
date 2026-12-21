//! T2.5 golden tests: playing order and note timing for the fixtures.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_score::{Item, Jump, Score, bar_order, playback};

fn load(name: &str) -> Score {
    let path = format!(
        "{}/../../fixtures/musicxml/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    Score::from_musicxml(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn repeat_with_first_and_second_ending() {
    assert_eq!(bar_order(&load("repeats.musicxml")), [0, 1, 0, 2, 3]);
}

#[test]
fn da_capo_al_fine() {
    let s = load("dc-al-fine.musicxml");
    assert!(
        s.parts[0].measures[1]
            .items
            .contains(&Item::Jump(Jump::Fine))
    );
    assert_eq!(bar_order(&s), [0, 1, 2, 3, 0, 1]);
}

#[test]
fn dal_segno_al_coda() {
    assert_eq!(
        bar_order(&load("ds-al-coda.musicxml")),
        [0, 1, 2, 3, 1, 2, 4]
    );
}

#[test]
fn plain_score_plays_in_order() {
    assert_eq!(bar_order(&load("ties.musicxml")), [0, 1, 2]);
}

#[test]
fn ties_join_notes() {
    let p = playback(&load("ties.musicxml"), 1.0);
    let got: Vec<(u8, f64, f64)> = p.notes.iter().map(|n| (n.key, n.start, n.length)).collect();
    assert_eq!(
        got,
        [
            (72, 0.0, 0.5),
            (74, 0.5, 0.5),
            (76, 1.0, 0.5),
            (79, 1.5, 1.0),
            (77, 2.5, 0.5),
            (76, 3.0, 3.0)
        ]
    );
    assert!(close(p.length, 6.0));
}

#[test]
fn tempo_changes_and_speed() {
    let s = load("tempo.musicxml");
    let p = playback(&s, 1.0);
    let quarter = 60.0 / 132.0;
    assert!(close(p.notes[1].start, quarter));
    assert!(close(p.notes[4].start, 4.0 * quarter));
    assert!(close(p.notes[4].length, 4.0 * 60.0 / 60.5));
    let half = playback(&s, 0.5);
    assert!(close(half.notes[4].start, 8.0 * quarter));
    assert!(close(half.length, 2.0 * p.length));
}

#[test]
fn transposing_part_sounds_at_concert_pitch() {
    let p = playback(&load("clarinet-bb.musicxml"), 1.0);
    assert_eq!(p.notes[0].key, 60); // written D4 on a B-flat clarinet sounds C4
}

#[test]
fn bars_carry_their_start_times() {
    let p = playback(&load("repeats.musicxml"), 1.0);
    let bars: Vec<(usize, f64)> = p.bars.iter().map(|b| (b.measure, b.start)).collect();
    assert_eq!(bars, [(0, 0.0), (1, 2.0), (0, 4.0), (2, 6.0), (3, 8.0)]);
    assert_eq!(
        p.notes.iter().map(|n| n.bar).collect::<Vec<_>>(),
        [0, 1, 2, 3, 4]
    );
}

#[test]
fn empty_score_is_empty() {
    let s = Score::from_musicxml(r#"<score-partwise version="4.0"><part-list/></score-partwise>"#)
        .unwrap();
    assert_eq!(playback(&s, 1.0).notes.len(), 0);
}
