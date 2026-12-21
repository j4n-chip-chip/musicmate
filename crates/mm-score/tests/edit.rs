//! T2.6: fixing one note changes that note and nothing else.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_score::{Edit, Fraction, Item, Note, NoteRef, Score, bar_problems, playback};

const ALL: [Edit; 9] = [
    Edit::Up,
    Edit::Down,
    Edit::Sharper,
    Edit::Flatter,
    Edit::Longer,
    Edit::Shorter,
    Edit::Dot,
    Edit::Repeat,
    Edit::Remove,
];

fn folder() -> String {
    format!("{}/../../fixtures/musicxml", env!("CARGO_MANIFEST_DIR"))
}

fn load(name: &str) -> Score {
    let text = std::fs::read_to_string(format!("{}/{name}", folder())).unwrap();
    Score::from_musicxml(&text).unwrap()
}

/// One 4/4 bar in the given key: notes are (step, alter, octave, quarters).
fn bar(fifths: i8, notes: &str) -> Score {
    Score::from_musicxml(&format!(
        r#"<score-partwise version="4.0"><part-list><score-part id="P1"><part-name>V</part-name></score-part></part-list>
<part id="P1"><measure number="1"><attributes><divisions>1</divisions><key><fifths>{fifths}</fifths></key>
<time><beats>4</beats><beat-type>4</beat-type></time></attributes>{notes}</measure></part></score-partwise>"#
    ))
    .unwrap()
}

fn quarter(step: &str, octave: u8, extra: &str) -> String {
    format!(
        "<note>{extra}<pitch><step>{step}</step><octave>{octave}</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type></note>"
    )
}

fn notes(s: &Score, part: usize, measure: usize) -> Vec<Note> {
    s.parts[part].measures[measure]
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Note(n) => Some(n.clone()),
            _ => None,
        })
        .collect()
}

fn at(note: usize) -> NoteRef {
    NoteRef {
        part: 0,
        measure: 0,
        note,
    }
}

fn pitch(s: &Score, note: usize) -> (char, i32, i8) {
    let p = notes(s, 0, 0)[note].pitch.clone().unwrap();
    (p.step, p.alter as i32, p.octave)
}

#[test]
fn up_and_down_follow_the_key_signature() {
    let d_major = bar(2, &quarter("E", 5, ""));
    assert_eq!(
        pitch(&d_major.edit(at(0), Edit::Up).unwrap(), 0),
        ('F', 1, 5)
    );
    let f_major = bar(-1, &quarter("C", 5, ""));
    assert_eq!(
        pitch(&f_major.edit(at(0), Edit::Down).unwrap(), 0),
        ('B', -1, 4)
    );
    let c_major = bar(0, &quarter("B", 4, ""));
    assert_eq!(
        pitch(&c_major.edit(at(0), Edit::Up).unwrap(), 0),
        ('C', 0, 5)
    );
}

#[test]
fn sharper_and_flatter_show_an_accidental() {
    let s = bar(0, &quarter("F", 5, ""))
        .edit(at(0), Edit::Sharper)
        .unwrap();
    assert_eq!(pitch(&s, 0), ('F', 1, 5));
    // MusicXML wants the accidental after the note type.
    assert!(
        s.to_musicxml()
            .contains("<type>quarter</type>\n        <accidental>sharp</accidental>")
    );
    let back = s.edit(at(0), Edit::Flatter).unwrap();
    assert_eq!(pitch(&back, 0), ('F', 0, 5));
    assert!(
        back.to_musicxml()
            .contains("<accidental>natural</accidental>")
    );
    let twice = s.edit(at(0), Edit::Sharper).unwrap();
    assert!(twice.edit(at(0), Edit::Sharper).is_err());
}

#[test]
fn lengths_change_for_the_whole_chord() {
    let chord = quarter("C", 4, "") + &quarter("E", 4, "<chord/>") + &quarter("G", 4, "");
    let s = bar(0, &chord).edit(at(1), Edit::Shorter).unwrap();
    let got: Vec<_> = notes(&s, 0, 0)
        .iter()
        .map(|n| (n.duration, n.kind.clone().unwrap()))
        .collect();
    assert_eq!(
        got,
        [
            (Fraction::new(1, 8), "eighth".to_string()),
            (Fraction::new(1, 8), "eighth".to_string()),
            (Fraction::new(1, 4), "quarter".to_string()) // the next note is untouched
        ]
    );
}

#[test]
fn dot_goes_on_and_off() {
    let s = bar(0, &quarter("C", 4, "")).edit(at(0), Edit::Dot).unwrap();
    assert_eq!(notes(&s, 0, 0)[0].duration, Fraction::new(3, 8));
    assert_eq!(notes(&s, 0, 0)[0].dots, 1);
    let off = s.edit(at(0), Edit::Dot).unwrap();
    assert_eq!(notes(&off, 0, 0)[0].duration, Fraction::new(1, 4));
    assert_eq!(notes(&off, 0, 0)[0].dots, 0);
}

#[test]
fn a_short_and_a_long_bar_can_be_fixed() {
    let short = bar(0, &quarter("C", 4, "").repeat(3));
    assert_eq!(bar_problems(&short).len(), 1);
    assert!(bar_problems(&short.edit(at(2), Edit::Repeat).unwrap()).is_empty());
    assert!(bar_problems(&short.edit(at(2), Edit::Longer).unwrap()).is_empty());
    let long = bar(0, &quarter("C", 4, "").repeat(5));
    assert!(bar_problems(&long.edit(at(4), Edit::Remove).unwrap()).is_empty());
}

#[test]
fn removing_the_first_note_of_a_chord_keeps_the_rest_in_time() {
    let notes_xml = quarter("C", 4, "") + &quarter("E", 4, "<chord/>") + &quarter("G", 4, "");
    let s = bar(0, &notes_xml).edit(at(0), Edit::Remove).unwrap();
    let got: Vec<_> = playback(&s, 1.0)
        .notes
        .iter()
        .map(|n| (n.key, n.start))
        .collect();
    assert_eq!(got, [(64, 0.0), (67, 0.5)]);
}

#[test]
fn a_second_voice_stays_at_the_start_of_the_bar() {
    let two = quarter("C", 5, "")
        + "<backup><duration>1</duration></backup>"
        + &quarter("C", 4, "").replace("<voice>1", "<voice>2");
    for edit in [
        Edit::Longer,
        Edit::Shorter,
        Edit::Dot,
        Edit::Repeat,
        Edit::Remove,
    ] {
        let s = bar(0, &two).edit(at(0), edit).unwrap();
        let low = playback(&s, 1.0)
            .notes
            .iter()
            .find(|n| n.key == 60)
            .unwrap()
            .clone();
        assert_eq!((low.start, low.length), (0.0, 0.5), "{edit:?}");
    }
}

#[test]
fn impossible_edits_are_refused() {
    let s = bar(
        0,
        r#"<note><rest measure="yes"/><duration>4</duration><voice>1</voice></note>"#,
    );
    for edit in [Edit::Up, Edit::Sharper, Edit::Shorter, Edit::Dot] {
        assert!(s.edit(at(0), edit).is_err(), "{edit:?}");
    }
    assert!(s.edit(at(1), Edit::Remove).is_err());
    for id in ["", "mm-", "mm-1-2", "mm-1-2-3-4", "mm-a-b-c", "x-1-2-3"] {
        assert!(id.parse::<NoteRef>().is_err(), "{id}");
    }
}

/// Every edit on every note of every fixture: other bars keep their notes,
/// and the result can be written and read back.
#[test]
fn edits_never_touch_other_bars_or_break_the_file() {
    let mut tried = 0;
    for file in std::fs::read_dir(folder()).unwrap() {
        let path = file.unwrap().path();
        let s = Score::from_musicxml(&std::fs::read_to_string(&path).unwrap()).unwrap();
        for (part, p) in s.parts.iter().enumerate() {
            for measure in 0..p.measures.len() {
                for note in 0..notes(&s, part, measure).len() {
                    let at = NoteRef {
                        part,
                        measure,
                        note,
                    };
                    for edit in ALL {
                        let Ok(e) = s.edit(at, edit) else { continue };
                        tried += 1;
                        for (q, other) in s.parts.iter().enumerate() {
                            for m in
                                (0..other.measures.len()).filter(|&m| (q, m) != (part, measure))
                            {
                                assert_eq!(
                                    notes(&e, q, m),
                                    notes(&s, q, m),
                                    "{path:?} {at} {edit:?}"
                                );
                            }
                        }
                        assert_eq!(Score::from_musicxml(&e.to_musicxml()).unwrap(), e);
                    }
                }
            }
        }
    }
    assert!(tried > 1000, "only {tried} edits worked");
}

#[test]
fn ids_name_every_note() {
    let s = load("two-voices.musicxml");
    let xml = s.to_musicxml_with_ids();
    let count: usize = s
        .parts
        .iter()
        .enumerate()
        .map(|(p, part)| {
            (0..part.measures.len())
                .map(|m| notes(&s, p, m).len())
                .sum::<usize>()
        })
        .sum();
    assert_eq!(xml.matches("<note id=\"mm-").count(), count);
}
