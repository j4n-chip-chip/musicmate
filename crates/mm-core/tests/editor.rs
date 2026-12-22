//! T3.2: hearing one changed note.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_core::editor::{
    Command, DYNAMICS, History, Score, bar_signs, dynamic, hear, note, time_command,
};

#[test]
fn a_changed_note_can_be_heard_and_rests_are_silent() {
    let xml = std::fs::read_to_string(format!(
        "{}/../../fixtures/musicxml/repeats.musicxml",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let mut h = History::new(Score::from_musicxml(&xml).unwrap());
    let at = "mm-0-0-0".parse().unwrap();
    for mark in DYNAMICS {
        h.apply(&Command::Dynamic(at, mark.into())).unwrap();
        assert_eq!(dynamic(h.score(), at), mark);
    }
    h.apply(&Command::Move(at, 2)).unwrap();
    assert_eq!(
        note(h.score(), at).unwrap().pitch.as_ref().unwrap().step,
        'E'
    );
    let mut player = hear(h.score(), at, 48_000).unwrap();
    assert!((0..24_000).any(|_| player.next_sample().abs() > 0.01));
    while !player.is_done() {
        player.next_sample();
    }
    assert!(player.position() < 5 * 48_000, "it stops by itself");
    h.apply(&Command::ToRest(at)).unwrap();
    assert!(hear(h.score(), at, 48_000).is_none());
}

#[test]
fn the_signs_of_a_bar_follow_the_changes() {
    let xml = std::fs::read_to_string(format!(
        "{}/../../fixtures/musicxml/repeats.musicxml",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let mut h = History::new(Score::from_musicxml(&xml).unwrap());
    let before = bar_signs(h.score(), 0);
    assert!(!h.can_undo() && !h.can_redo());
    h.apply(&time_command(1, "3/4").unwrap()).unwrap();
    h.apply(&Command::Tempo {
        measure: 1,
        bpm: 90,
    })
    .unwrap();
    h.apply(&Command::Key {
        measure: 1,
        fifths: -3,
    })
    .unwrap();
    let after = bar_signs(h.score(), 2);
    assert_eq!(
        (after.fifths, after.time.as_str(), after.tempo),
        (-3, "3/4", Some(90.0))
    );
    assert_eq!(bar_signs(h.score(), 0), before);
    assert!(h.undo() && h.can_undo() && h.can_redo());
    assert!(h.apply(&time_command(0, "3/7").unwrap()).is_err());
}
