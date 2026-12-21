//! T2.7: the plan's tests (C major to a B-flat clarinet and back, every key
//! and instrument, C7 to D7, exact range check).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_score::{Item, Note, NoteRef, Score, Shift, playback};
use mm_theory::{Instrument, Interval, Quality, instruments};
use mm_transpose::{Change, concert_pitch, for_instrument, interval, out_of_range, transpose};
use proptest::prelude::*;

fn whole_step() -> Shift {
    interval(Interval::new(Quality::Major, 2).unwrap(), true)
}

fn load(name: &str) -> Score {
    let path = format!(
        "{}/../../fixtures/musicxml/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    Score::from_musicxml(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn instrument(name: &str) -> Instrument {
    instruments()
        .unwrap()
        .into_iter()
        .find(|i| i.name == name)
        .unwrap()
}

/// A one-part score: key, and notes as (step, sharps, octave).
fn tune(fifths: i32, notes: &[(char, i32, i32)]) -> Score {
    let notes: String = notes
        .iter()
        .map(|(s, a, o)| format!("<note><pitch><step>{s}</step><alter>{a}</alter><octave>{o}</octave></pitch><duration>1</duration><type>quarter</type></note>"))
        .collect();
    Score::from_musicxml(&format!(
        r#"<score-partwise version="4.0"><part-list><score-part id="P1"><part-name>Violin</part-name></score-part></part-list>
<part id="P1"><measure number="1"><attributes><divisions>1</divisions><key><fifths>{fifths}</fifths></key>
<clef><sign>G</sign><line>2</line></clef></attributes>{notes}</measure></part></score-partwise>"#
    ))
    .unwrap()
}

/// The seven notes of a key signature, from C4 up.
fn key_notes(fifths: i32) -> Vec<(char, i32, i32)> {
    let sharps = ['F', 'C', 'G', 'D', 'A', 'E', 'B'];
    ['C', 'D', 'E', 'F', 'G', 'A', 'B']
        .into_iter()
        .map(|s| {
            let i = sharps.iter().position(|x| *x == s).unwrap() as i32;
            let alter = i32::from(fifths > i) - i32::from(-fifths > 6 - i);
            (s, alter, 4)
        })
        .collect()
}

fn notes(s: &Score) -> Vec<Note> {
    s.parts[0]
        .measures
        .iter()
        .flat_map(|m| &m.items)
        .filter_map(|i| match i {
            Item::Note(n) => Some(n.clone()),
            _ => None,
        })
        .collect()
}

fn names(s: &Score) -> Vec<String> {
    notes(s)
        .iter()
        .filter_map(|n| n.pitch.clone())
        .map(|p| {
            format!(
                "{}{}{}",
                p.step,
                ["bb", "b", "", "#", "x"][(p.alter + 2.0) as usize],
                p.octave
            )
        })
        .collect()
}

fn keys(s: &Score) -> Vec<(u8, f64, f64)> {
    playback(s, 1.0)
        .notes
        .iter()
        .map(|n| (n.key, n.start, n.length))
        .collect()
}

#[test]
fn c_major_for_clarinet_is_d_major_and_back() {
    let c = tune(0, &key_notes(0));
    let clarinet = for_instrument(&c, 0, &instrument("Clarinet in Bb"), 0).unwrap();
    assert_eq!(clarinet.start(0).fifths, 2);
    assert_eq!(
        names(&clarinet),
        ["D4", "E4", "F#4", "G4", "A4", "B4", "C#5"]
    );
    assert_eq!(clarinet.parts[0].name, "Clarinet in Bb");
    assert_eq!(keys(&clarinet), keys(&c)); // it sounds the same
    let back = for_instrument(&clarinet, 0, &instrument("Violin"), 0).unwrap();
    assert_eq!(back.parts, c.parts);
}

#[test]
fn chord_symbols_move_too() {
    let s = load("chord-symbols.musicxml");
    let up = whole_step();
    let moved = transpose(&s, &[0], Change::By(up), 0).unwrap();
    let chords: Vec<_> = moved.parts[0]
        .measures
        .iter()
        .flat_map(|m| &m.items)
        .filter_map(|i| match i {
            Item::Harmony { root, alter, kind } => Some((*root, *alter as i32, kind.as_str())),
            _ => None,
        })
        .collect();
    // C, G7, Am, B-flat
    assert_eq!(
        chords,
        [
            ('D', 0, "major"),
            ('A', 0, "dominant"),
            ('B', 0, "minor"),
            ('C', 0, "major")
        ]
    );
}

#[test]
fn spelling_prefers_fewer_sharps_and_flats() {
    // C major up a half step: D-flat (5 flats), not C-sharp (7 sharps)...
    let c = tune(0, &key_notes(0));
    let up = transpose(&c, &[0], Change::HalfSteps(1), 0).unwrap();
    assert_eq!(up.start(0).fifths, -5);
    assert_eq!(names(&up)[0], "Db4");
    // ...unless asked.
    let asked = transpose(&c, &[0], Change::ToKey(7), 0).unwrap();
    assert_eq!(asked.start(0).fifths, 7);
    assert_eq!(names(&asked)[0], "C#4");
}

#[test]
fn a_transposing_part_reaches_the_key_that_sounds() {
    let s = load("clarinet-bb.musicxml"); // sounds in C, written in D
    let in_f = transpose(&s, &[0], Change::ToKey(-1), 0).unwrap();
    assert_eq!(in_f.start(0).fifths, 1);
}

#[test]
fn a_part_without_a_key_gets_one() {
    let xml = tune(0, &key_notes(0)).to_musicxml();
    let i = xml.find("<key>").unwrap();
    let j = xml.find("</key>").unwrap() + "</key>".len();
    let s = Score::from_musicxml(&format!("{}{}", &xml[..i], &xml[j..])).unwrap();
    let up = transpose(&s, &[0], Change::HalfSteps(2), 0).unwrap();
    assert_eq!(up.start(0).fifths, 2);
}

#[test]
fn shown_accidentals_keep_matching_the_notes() {
    // F natural in G major becomes G natural in A major; B-flat in C becomes C natural in D.
    let note = |s, a: i32, o, sign| {
        format!(
            "<note><pitch><step>{s}</step><alter>{a}</alter><octave>{o}</octave></pitch><duration>1</duration><type>quarter</type><accidental>{sign}</accidental></note>"
        )
    };
    for (fifths, n) in [
        (1, note('F', 0, 4, "natural")),
        (0, note('B', -1, 4, "flat")),
    ] {
        let xml = tune(fifths, &[])
            .to_musicxml()
            .replace("</attributes>", &format!("</attributes>{n}"));
        let up = whole_step();
        let s = transpose(
            &Score::from_musicxml(&xml).unwrap(),
            &[0],
            Change::By(up),
            0,
        )
        .unwrap();
        assert!(s.to_musicxml().contains("<accidental>natural</accidental>"));
    }
}

#[test]
fn clef_follows_the_instrument() {
    let clef = |s: &Score| {
        s.parts[0].measures[0].items.iter().find_map(|i| match i {
            Item::Clef { sign, line, .. } => Some((sign.clone(), line.unwrap())),
            _ => None,
        })
    };
    let low = tune(0, &[('C', 0, 3), ('G', 0, 2), ('E', 0, 3)]);
    let cello = for_instrument(&low, 0, &instrument("Cello"), 0).unwrap();
    assert_eq!(clef(&cello), Some(("F".into(), 4)));
    let high = for_instrument(
        &tune(0, &[('A', 0, 5), ('G', 0, 5)]),
        0,
        &instrument("Cello"),
        0,
    )
    .unwrap();
    assert_eq!(clef(&high), Some(("G".into(), 2)));
    let viola = for_instrument(&tune(0, &key_notes(0)), 0, &instrument("Viola"), 0).unwrap();
    assert_eq!(clef(&viola), Some(("C".into(), 3)));
}

#[test]
fn range_check_is_exact() {
    let violin = instrument("Violin"); // G3 to A7
    let s = tune(0, &[('G', 0, 3), ('G', -1, 3), ('A', 0, 7), ('A', 1, 7)]);
    let at = |note| NoteRef {
        part: 0,
        measure: 0,
        note,
    };
    assert_eq!(out_of_range(&s, 0, &violin), [at(1), at(3)]);
    // The sound counts, not the written note.
    let sounds = Shift {
        steps: -1,
        semitones: -2,
    };
    let down = s.set_instrument(0, None, sounds, None).unwrap();
    assert_eq!(out_of_range(&down, 0, &violin), [at(0), at(1)]);
}

#[test]
fn concert_pitch_sounds_the_same() {
    for f in [
        "clarinet-bb.musicxml",
        "horn-in-f.musicxml",
        "piccolo-octave-transposition.musicxml",
        "multi-part.musicxml",
    ] {
        let s = load(f);
        let c = concert_pitch(&s).unwrap();
        assert_eq!(keys(&c), keys(&s), "{f}");
        assert_eq!(c.start(0).sounds.semitones % 12, 0, "{f}");
    }
}

#[test]
fn every_fixture_moves_by_exactly_the_interval() {
    let dir = format!("{}/../../fixtures/musicxml", env!("CARGO_MANIFEST_DIR"));
    for file in std::fs::read_dir(dir).unwrap() {
        let path = file.unwrap().path();
        let s = Score::from_musicxml(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let all: Vec<usize> = (0..s.parts.len()).collect();
        for n in -7..=7 {
            let moved = transpose(&s, &all, Change::HalfSteps(n), 0).unwrap();
            let want: Vec<_> = playback(&s, 1.0)
                .notes
                .iter()
                .map(|x| (i32::from(x.key) + n, x.start, x.length))
                .collect();
            let got: Vec<_> = playback(&moved, 1.0)
                .notes
                .iter()
                .map(|x| (i32::from(x.key), x.start, x.length))
                .collect();
            assert_eq!(got, want, "{path:?} by {n}");
        }
    }
}

proptest! {
    /// Any key, any instrument, there and back: the same score. Keys with 6
    /// or 7 sharps or flats may come back under their other name (C-sharp
    /// as D-flat), but always sound the same.
    #[test]
    fn there_and_back(fifths in -7..=7i32, which in 0usize..200, extra in proptest::collection::vec((0usize..7, -1..=1i32), 0..6)) {
        let all = instruments().unwrap();
        let i = &all[which % all.len()];
        let mut tune_notes = key_notes(fifths);
        for (n, a) in extra {
            let (s, alter, o) = tune_notes[n];
            tune_notes.push((s, (alter + a).clamp(-1, 1), o));
        }
        let s = tune(fifths, &tune_notes);
        let there = for_instrument(&s, 0, i, 0).unwrap();
        prop_assert!(there.start(0).fifths.abs() <= 6);
        prop_assert_eq!(keys(&there), keys(&s));
        let back = for_instrument(&there, 0, &instrument("Violin"), 0).unwrap();
        prop_assert_eq!(keys(&back), keys(&s));
        if fifths.abs() <= 5 {
            prop_assert_eq!(&back.parts, &s.parts);
        }
    }

    #[test]
    fn any_interval_there_and_back(fifths in -7..=7i32, half in -12..=12i32, octaves in -1..=1i32) {
        let s = tune(fifths, &key_notes(fifths));
        let there = transpose(&s, &[0], Change::HalfSteps(half), octaves).unwrap();
        let back = transpose(&there, &[0], Change::ToKey(fifths), 0).unwrap();
        prop_assert_eq!(back.start(0).fifths, fifths);
        let up = |x: &Score| notes(x).iter().map(|n| n.pitch.clone().unwrap().step).collect::<Vec<_>>();
        prop_assert_eq!(up(&back), up(&s));
    }
}
