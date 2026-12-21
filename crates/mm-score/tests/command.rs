//! T3.1: every change can be undone and redone, and does what it says.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_score::{Command, Edit, History, Item, Note, NoteRef, Score, bar_problems, playback};
use proptest::prelude::*;

fn folder() -> String {
    format!("{}/../../fixtures/musicxml", env!("CARGO_MANIFEST_DIR"))
}

fn fixtures() -> Vec<Score> {
    let mut paths: Vec<_> = std::fs::read_dir(folder())
        .unwrap()
        .map(|f| f.unwrap().path())
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|p| Score::from_musicxml(&std::fs::read_to_string(p).unwrap()).unwrap())
        .collect()
}

/// Four quarter notes C D E F in each of `bars` bars of 4/4 in C.
fn plain(bars: usize) -> Score {
    let notes: String = ["C", "D", "E", "F"]
        .iter()
        .map(|s| format!("<note><pitch><step>{s}</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type></note>"))
        .collect();
    let measures: String = (1..=bars)
        .map(|n| {
            let start = if n == 1 {
                "<attributes><divisions>1</divisions><key><fifths>0</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time></attributes>"
            } else {
                ""
            };
            format!(r#"<measure number="{n}">{start}{notes}</measure>"#)
        })
        .collect();
    Score::from_musicxml(&format!(
        r#"<score-partwise version="4.0"><part-list><score-part id="P1"><part-name>V</part-name></score-part></part-list><part id="P1">{measures}</part></score-partwise>"#
    ))
    .unwrap()
}

fn at(measure: usize, note: usize) -> NoteRef {
    NoteRef {
        part: 0,
        measure,
        note,
    }
}

fn run(s: &Score, c: Command) -> Score {
    let out = s.apply(&c).unwrap();
    assert_eq!(
        Score::from_musicxml(&out.to_musicxml()).unwrap(),
        out,
        "{c:?}"
    );
    out
}

fn notes(s: &Score, measure: usize) -> Vec<Note> {
    s.parts[0].measures[measure]
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Note(n) => Some(n.clone()),
            _ => None,
        })
        .collect()
}

fn items(s: &Score, measure: usize) -> &[Item] {
    &s.parts[0].measures[measure].items
}

fn keys(s: &Score) -> Vec<u8> {
    playback(s, 1.0).notes.iter().map(|n| n.key).collect()
}

#[test]
fn title_and_composer() {
    let s = run(&plain(1), Command::Title("Ode & <joy>".into()));
    let s = run(&s, Command::Composer("Ana".into()));
    assert_eq!(
        (s.title.as_str(), s.composer.as_str()),
        ("Ode & <joy>", "Ana")
    );
    let s = run(&s, Command::Composer(String::new()));
    assert_eq!(s.composer, "");
    assert!(s.apply(&Command::Title("a\u{0}b".into())).is_err());
}

#[test]
fn a_dragged_note_follows_the_key() {
    let d = run(
        &plain(1),
        Command::Key {
            measure: 0,
            fifths: 2,
        },
    );
    let s = run(&d, Command::Move(at(0, 0), 3)); // C#5 to F#5
    assert_eq!(mm_score::sounding_key(&s, at(0, 0)), Some(78));
    assert_eq!(
        run(&s, Command::Move(at(0, 0), -3)),
        run(&d, Command::Move(at(0, 0), 0))
    );
    assert!(s.apply(&Command::Move(at(0, 0), 60)).is_err());
}

#[test]
fn the_sounding_key_matches_playback() {
    for s in fixtures() {
        let heard = playback(&s, 1.0);
        for (part, p) in s.parts.iter().enumerate() {
            for (measure, m) in p.measures.iter().enumerate() {
                let notes = m.items.iter().filter_map(|i| match i {
                    Item::Note(n) => Some(n),
                    _ => None,
                });
                for (note, n) in notes.enumerate() {
                    let at = NoteRef {
                        part,
                        measure,
                        note,
                    };
                    let Some(key) = mm_score::sounding_key(&s, at) else {
                        continue;
                    };
                    let played = heard.notes.iter().any(|h| h.part == part && h.key == key);
                    assert!(n.grace || played, "{at}");
                }
            }
        }
    }
}

#[test]
fn a_rest_and_a_note_swap() {
    let s = run(&plain(1), Command::ToRest(at(0, 1)));
    assert!(notes(&s, 0)[1].pitch.is_none());
    assert!(bar_problems(&s).is_empty());
    let back = run(&s, Command::ToNote(at(0, 1)));
    assert_eq!(notes(&back, 0)[1].pitch.as_ref().unwrap().step, 'C');
    // A whole-bar rest without a written type gets one.
    let empty = Score::from_musicxml(
        r#"<score-partwise version="4.0"><part id="P1"><measure number="1"><attributes><divisions>2</divisions></attributes><note><rest measure="yes"/><duration>6</duration></note></measure></part></score-partwise>"#,
    )
    .unwrap();
    let filled = run(&empty, Command::ToNote(at(0, 0)));
    assert_eq!(notes(&filled, 0)[0].kind.as_deref(), Some("half"));
    assert_eq!(notes(&filled, 0)[0].dots, 1);
}

#[test]
fn ties_join_the_same_pitch_and_can_go_again() {
    // Make the second note of bar 1 a C too.
    let s = run(&plain(2), Command::Note(at(0, 1), Edit::Down));
    let tied = run(&s, Command::Tie(at(0, 0)));
    assert!(notes(&tied, 0)[0].tie_start && notes(&tied, 0)[1].tie_stop);
    assert_eq!(playback(&tied, 1.0).notes.len(), 7);
    assert_eq!(run(&tied, Command::Tie(at(0, 0))), s);
    assert!(s.apply(&Command::Tie(at(0, 1))).is_err(), "D to E");
}

#[test]
fn slurs_toggle() {
    let s = plain(2);
    let one = run(&s, Command::Slur(at(0, 0), at(1, 1)));
    assert_eq!(notes(&one, 0)[0].slurs, [("start".into(), "1".into())]);
    assert_eq!(notes(&one, 1)[1].slurs, [("stop".into(), "1".into())]);
    let two = run(&one, Command::Slur(at(0, 1), at(0, 2)));
    assert_eq!(notes(&two, 0)[1].slurs, [("start".into(), "2".into())]);
    assert_eq!(run(&two, Command::Slur(at(0, 1), at(0, 2))), one);
    assert!(s.apply(&Command::Slur(at(0, 2), at(0, 0))).is_err());
}

#[test]
fn dynamics_words_and_chords_replace_and_go() {
    let s = plain(1);
    let loud = run(&s, Command::Dynamic(at(0, 2), "f".into()));
    let soft = run(&loud, Command::Dynamic(at(0, 2), "p".into()));
    let marks: Vec<_> = items(&soft, 0)
        .iter()
        .filter_map(|i| match i {
            Item::Dynamics(d) => Some(d.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(marks, ["p"]);
    assert_eq!(run(&soft, Command::Dynamic(at(0, 2), String::new())), s);
    assert!(s.apply(&Command::Dynamic(at(0, 0), "loud".into())).is_err());

    let sung = run(&s, Command::Lyric(at(0, 0), "la".into()));
    assert_eq!(notes(&sung, 0)[0].lyrics, [("1".into(), "la".into())]);
    assert_eq!(run(&sung, Command::Lyric(at(0, 0), String::new())), s);

    let chorded = run(&s, Command::ChordSymbol(at(0, 0), "F#m7".into()));
    let chorded = run(&chorded, Command::ChordSymbol(at(0, 0), "Bbmaj7".into()));
    let symbols: Vec<_> = items(&chorded, 0)
        .iter()
        .filter_map(|i| match i {
            Item::Harmony { root, alter, kind } => Some((*root, *alter, kind.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(symbols, [('B', -1.0, "major-seventh")]);
    assert!(
        s.apply(&Command::ChordSymbol(at(0, 0), "H7".into()))
            .is_err()
    );
}

#[test]
fn tempo_changes_how_fast_it_plays() {
    let s = run(
        &plain(2),
        Command::Tempo {
            measure: 0,
            bpm: 60,
        },
    );
    assert_eq!(playback(&s, 1.0).length, 8.0);
    let again = run(
        &s,
        Command::Tempo {
            measure: 0,
            bpm: 120,
        },
    );
    assert_eq!(playback(&again, 1.0).length, 4.0);
    assert!(s.apply(&Command::Tempo { measure: 0, bpm: 5 }).is_err());
    assert!(
        s.apply(&Command::Tempo {
            measure: 9,
            bpm: 60
        })
        .is_err()
    );
}

#[test]
fn a_new_key_moves_the_notes_without_their_own_sign() {
    // D major: F and C become sharp; the sharp added by hand on D stays.
    let marked = run(&plain(2), Command::Note(at(0, 1), Edit::Sharper));
    let d = run(
        &marked,
        Command::Key {
            measure: 0,
            fifths: 2,
        },
    );
    assert_eq!(keys(&d), [73, 75, 76, 78, 73, 74, 76, 78]);
    assert_eq!(
        run(
            &d,
            Command::Key {
                measure: 0,
                fifths: 0
            }
        ),
        marked
    );
    // From bar 2 only.
    let later = run(
        &plain(2),
        Command::Key {
            measure: 1,
            fifths: 2,
        },
    );
    assert_eq!(keys(&later), [72, 74, 76, 77, 73, 74, 76, 78]);
    assert!(
        later
            .apply(&Command::Key {
                measure: 0,
                fifths: 8
            })
            .is_err()
    );
}

#[test]
fn a_new_time_signature_warns_about_bars_that_do_not_fit() {
    let s = run(
        &plain(2),
        Command::Time {
            measure: 1,
            beats: 3,
            beat_type: 4,
        },
    );
    let bad: Vec<_> = bar_problems(&s).iter().map(|p| p.measure).collect();
    assert_eq!(bad, [1]);
    let odd = Command::Time {
        measure: 0,
        beats: 4,
        beat_type: 3,
    };
    assert!(s.apply(&odd).is_err());
}

#[test]
fn a_change_that_fails_is_not_remembered() {
    let mut h = History::new(plain(1));
    assert!(h.apply(&Command::Tie(at(0, 0))).is_err());
    assert!(
        h.apply(&Command::ToNote(at(0, 0))).is_ok(),
        "already a note"
    );
    assert!(!h.undo() && !h.redo());
}

fn place() -> impl Strategy<Value = (usize, usize, usize)> {
    (0..3usize, 0..6usize, 0..6usize)
}

fn command() -> impl Strategy<Value = Command> {
    let note = || {
        place().prop_map(|(part, measure, note)| NoteRef {
            part,
            measure,
            note,
        })
    };
    let edit = prop::sample::select(vec![
        Edit::Up,
        Edit::Down,
        Edit::Sharper,
        Edit::Flatter,
        Edit::Longer,
        Edit::Shorter,
        Edit::Dot,
        Edit::Repeat,
        Edit::Remove,
    ]);
    let text = "[a-zA-Z <&\"]{0,6}";
    prop_oneof![
        (note(), edit).prop_map(|(n, e)| Command::Note(n, e)),
        (note(), -9..=9i8).prop_map(|(n, s)| Command::Move(n, s)),
        note().prop_map(Command::ToRest),
        note().prop_map(Command::ToNote),
        note().prop_map(Command::Tie),
        (note(), 1..5usize).prop_map(|(a, n)| {
            let b = NoteRef {
                note: a.note + n,
                ..a
            };
            Command::Slur(a, b)
        }),
        (note(), prop::sample::select(vec!["", "p", "mf", "f"]))
            .prop_map(|(n, d)| Command::Dynamic(n, d.into())),
        (note(), text).prop_map(|(n, t)| Command::Lyric(n, t)),
        (note(), prop::sample::select(vec!["", "C", "F#m", "Bb7"]))
            .prop_map(|(n, c)| Command::ChordSymbol(n, c.into())),
        text.prop_map(Command::Title),
        text.prop_map(Command::Composer),
        (0..6usize, 30..300u32).prop_map(|(measure, bpm)| Command::Tempo { measure, bpm }),
        (0..6usize, -7..=7i8).prop_map(|(measure, fifths)| Command::Key { measure, fifths }),
        (0..6usize, 1..9u8, prop::sample::select(vec![2u8, 4, 8])).prop_map(
            |(measure, beats, beat_type)| Command::Time {
                measure,
                beats,
                beat_type
            }
        ),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    /// The "done when" of T3.1.
    #[test]
    fn undo_all_gives_the_start_and_redo_all_the_end(
        which in 0..28usize,
        commands in prop::collection::vec(command(), 1..25),
    ) {
        let all = fixtures();
        let start = all[which % all.len()].clone();
        let mut h = History::new(start.clone());
        for c in &commands {
            // Impossible changes are refused and change nothing.
            let _ = h.apply(c);
        }
        let end = h.score().clone();
        let read_back = Score::from_musicxml(&end.to_musicxml()).unwrap();
        prop_assert!(read_back == end, "the file did not read back the same");
        while h.undo() {}
        prop_assert!(h.score() == &start);
        while h.redo() {}
        prop_assert!(h.score() == &end);
    }
}

#[test]
fn a_replaced_score_can_be_undone() {
    let (a, b) = (plain(1), plain(2));
    let mut h = History::new(a.clone());
    h.put(a.clone());
    assert!(!h.can_undo());
    h.put(b.clone());
    assert_eq!(h.score(), &b);
    assert!(h.undo() && h.score() == &a);
}
