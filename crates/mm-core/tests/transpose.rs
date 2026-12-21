//! T2.7 and T2.6: the transpose panel's goals, saved copies, unplayable
//! notes, and the review screen's list of bars.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_core::library::{self, FileKind};
use mm_core::review::{self, Edit};
use mm_core::transpose::{Goal, apply, instrument_names, interval_names, save_copy, unplayable};
use mm_score::Score;

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/../../fixtures/musicxml/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(path).unwrap()
}

fn first_keys(xml: &str) -> Vec<u8> {
    let p = mm_score::playback(&Score::from_musicxml(xml).unwrap(), 1.0);
    (0..Score::from_musicxml(xml).unwrap().parts.len())
        .map(|part| p.notes.iter().find(|n| n.part == part).unwrap().key)
        .collect()
}

#[test]
fn each_goal_does_what_its_name_says() {
    let violin = fixture("repeats.musicxml"); // starts on C5 = 72
    let place = |n: &str| instrument_names().iter().position(|x| x == n).unwrap();
    let fourth = interval_names()
        .iter()
        .position(|n| *n == "Perfect 4th")
        .unwrap();
    for (goal, octaves, key, name) in [
        (Goal::Instrument(place("Horn in F")), 0, 72, "Horn in F"),
        (Goal::Instrument(place("Cello")), -1, 60, "Cello"),
        (Goal::Key(9), 0, 74, "D major / B minor"),
        (Goal::HalfSteps(-3), 0, 69, "-3 half steps"),
        (Goal::Interval(fourth, true), 0, 77, "Perfect 4th up"),
        (Goal::Interval(fourth, false), 1, 79, "Perfect 4th down"),
        (Goal::Concert, 0, 72, "concert pitch"),
    ] {
        let (xml, got) = apply(&violin, None, goal, octaves).unwrap();
        assert_eq!(
            (first_keys(&xml), got.as_str()),
            (vec![key], name),
            "{goal:?}"
        );
    }
    for goal in [
        Goal::Instrument(999),
        Goal::Key(99),
        Goal::Interval(99, true),
    ] {
        assert!(apply(&violin, None, goal, 0).is_err());
    }
}

#[test]
fn every_interval_in_the_menu_works() {
    let violin = fixture("repeats.musicxml");
    let got: Vec<u8> = (0..interval_names().len())
        .map(|i| first_keys(&apply(&violin, None, Goal::Interval(i, true), 0).unwrap().0)[0] - 72)
        .collect();
    assert_eq!(got, (1..=12).collect::<Vec<u8>>());
}

#[test]
fn one_part_moves_and_the_other_stays() {
    let duet = fixture("multi-part.musicxml");
    let before = first_keys(&duet);
    let (xml, _) = apply(&duet, Some(1), Goal::HalfSteps(5), 0).unwrap();
    assert_eq!(first_keys(&xml), [before[0], before[1] + 5]);
}

#[test]
fn a_copy_keeps_the_details_and_leaves_the_original_alone() {
    let dir = std::env::temp_dir().join(format!("mm-transpose-{}", std::process::id()));
    let store = mm_core::Store::open(&dir.join("t.db")).unwrap();
    let xml = fixture("repeats.musicxml");
    let (id, mut e) = library::import(&store, &dir, "a.musicxml", xml.as_bytes()).unwrap();
    e.folder = "Exam".into();
    e.tags = vec!["duo".into()];
    library::save_entry(&store, &id, &e).unwrap();
    let (moved, name) = apply(&xml, None, Goal::HalfSteps(2), 0).unwrap();
    save_copy(&store, &dir, &e, &moved, &name).unwrap();

    let all = library::load_entries(&store).unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(library::read_file(&dir, &all[0].1).unwrap(), xml.as_bytes());
    let copy = &all[1].1;
    assert_eq!(copy.kind, FileKind::MusicXml);
    assert_eq!((copy.folder.as_str(), &copy.tags), ("Exam", &e.tags));
    assert_eq!(
        first_keys(&library::musicxml_text(&dir, copy).unwrap()),
        [74]
    );
    drop(store);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn only_known_instruments_are_range_checked() {
    let xml = fixture("repeats.musicxml");
    let low = apply(&xml, None, Goal::HalfSteps(0), -2).unwrap().0;
    let found = unplayable(&low);
    assert_eq!(found[0].instrument, "Violin");
    assert_eq!(found[0].notes[0], "mm-0-0-0");
    assert!(unplayable(&low.replace("Violin", "Kazoo")).is_empty());
    assert!(unplayable("not music").is_empty());
}

#[test]
fn review_lists_wrong_bars_until_they_are_fixed_or_kept() {
    let xml =
        fixture("repeats.musicxml").replacen("<duration>4</duration>", "<duration>8</duration>", 1);
    let spots = review::spots(&xml, &[]).unwrap();
    assert_eq!(spots.len(), 1);
    assert!(spots[0].too_long);
    assert_eq!(
        (spots[0].part_name.as_str(), spots[0].number.as_str()),
        ("Violin", "1")
    );
    assert!(review::spots(&xml, &[(0, 0)]).unwrap().is_empty());
    let fixed = review::fix(&xml, "mm-0-0-0".parse().unwrap(), Edit::Shorter).unwrap();
    assert!(review::spots(&fixed, &[]).unwrap().is_empty());
    assert!(review::to_draw(&fixed).unwrap().contains("id=\"mm-0-0-0\""));
}
