//! T1.2: every built-in instrument preset loads and transposes correctly.
#![allow(clippy::unwrap_used)] // test code: failing loudly is the point (AGENTS.md rule 9)

use mm_theory::{Instrument, Pitch, instruments};

fn find(name: &str) -> Instrument {
    instruments()
        .unwrap()
        .into_iter()
        .find(|i| i.name == name)
        .unwrap()
}

fn p(name: &str) -> Pitch {
    name.parse().unwrap()
}

#[test]
fn build_plan_examples() {
    assert_eq!(find("Clarinet in Bb").written(p("Bb3")), Some(p("C4")));
    assert_eq!(find("Horn in F").sounding(p("C4")), Some(p("F3")));
    assert_eq!(find("Double bass").sounding(p("E2")), Some(p("E1")));
    assert_eq!(find("Piccolo").sounding(p("C5")), Some(p("C6")));
}

#[test]
fn more_transpositions() {
    let cases = [
        ("Alto saxophone in Eb", "C4", "Eb3"),
        ("Tenor saxophone in Bb", "C4", "Bb2"),
        ("Baritone saxophone in Eb", "C4", "Eb2"),
        ("Clarinet in A", "C4", "A3"),
        ("Bass clarinet in Bb", "C4", "Bb2"),
        ("English horn", "C4", "F3"),
        ("Trumpet in Bb", "D4", "C4"),
        ("Glockenspiel", "C4", "C6"),
        ("Guitar", "E3", "E2"),
        ("Tenor voice", "C4", "C3"),
        ("Violin", "A4", "A4"),
    ];
    for (name, written, sounding) in cases {
        assert_eq!(find(name).sounding(p(written)), Some(p(sounding)), "{name}");
    }
}

#[test]
fn every_entry_is_complete() {
    let all = instruments().unwrap();
    assert!(all.len() >= 40, "{} instruments", all.len());
    let mut names: Vec<&str> = all.iter().map(|i| i.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), all.len(), "names must be unique");
    for inst in &all {
        assert!(!inst.clefs.is_empty(), "{}", inst.name);
        let (low, high) = inst.written_range().unwrap();
        // Written and sounding ranges are the same size, and convert back exactly.
        assert_eq!(
            high.midi() - low.midi(),
            inst.highest.midi() - inst.lowest.midi()
        );
        assert_eq!(inst.sounding(low), Some(inst.lowest), "{}", inst.name);
        assert_eq!(inst.sounding(high), Some(inst.highest), "{}", inst.name);
        for note in &inst.tuning_notes {
            assert_eq!(inst.sounding(inst.written(*note).unwrap()), Some(*note));
        }
    }
}

#[test]
fn timpani_drums_cover_the_range() {
    let timpani = find("Timpani");
    assert_eq!(timpani.timpani.len(), 5);
    assert!(
        timpani
            .timpani
            .iter()
            .all(|d| d.lowest.midi() < d.highest.midi())
    );
    assert!(timpani.timpani.iter().any(|d| d.lowest == timpani.lowest));
    assert!(timpani.timpani.iter().any(|d| d.highest == timpani.highest));
}
