#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_score::{Fraction, Item, Score};
use proptest::prelude::*;
use std::path::PathBuf;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/musicxml")
}

fn fixtures() -> Vec<(String, String)> {
    let mut all: Vec<_> = std::fs::read_dir(dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "musicxml"))
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read_to_string(&p).unwrap(),
            )
        })
        .collect();
    all.sort();
    all
}

fn load(name: &str) -> Score {
    Score::from_musicxml(&std::fs::read_to_string(dir().join(name)).unwrap()).unwrap()
}

fn notes(s: &Score, part: usize) -> Vec<&mm_score::Note> {
    s.parts[part]
        .measures
        .iter()
        .flat_map(|m| &m.items)
        .filter_map(|i| if let Item::Note(n) = i { Some(n) } else { None })
        .collect()
}

#[test]
fn every_fixture_round_trips() {
    let all = fixtures();
    assert!(all.len() >= 20, "only {} fixtures", all.len());
    for (name, text) in all {
        let a = Score::from_musicxml(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        let written = a.to_musicxml();
        let b = Score::from_musicxml(&written).unwrap_or_else(|e| panic!("{name} rewritten: {e}"));
        assert_eq!(a, b, "{name}");
        assert_eq!(b.to_musicxml(), written, "{name}: writing is stable");
        assert!(
            !a.parts.is_empty() && a.parts.iter().all(|p| !p.measures.is_empty()),
            "{name}"
        );
        let zipped = Score::from_mxl(&a.to_mxl().unwrap()).unwrap();
        assert_eq!(zipped, a, "{name} as .mxl");
    }
}

#[test]
fn durations_are_exact_fractions() {
    let t = load("tuplets.musicxml");
    let d: Vec<Fraction> = notes(&t, 0).iter().map(|n| n.duration).collect();
    assert_eq!(d[..3], [Fraction::new(1, 12); 3], "triplet eighths");
    assert_eq!(d[3], Fraction::new(1, 4));
    assert_eq!(d[4], Fraction::new(1, 2));
    let dots = load("dotted-rhythms.musicxml");
    let n = notes(&dots, 0);
    assert_eq!((n[0].duration, n[0].dots), (Fraction::new(3, 8), 1));
    assert_eq!((n[2].duration, n[2].dots), (Fraction::new(7, 16), 2));
    assert_eq!(n[3].duration, Fraction::new(1, 16));
    let g = load("grace-notes.musicxml");
    assert!(
        notes(&g, 0)
            .iter()
            .filter(|n| n.grace)
            .all(|n| n.duration == Fraction::new(0, 1))
    );
    assert_eq!(notes(&g, 0).iter().filter(|n| n.grace).count(), 3);
}

#[test]
fn ties_slurs_chords_voices_and_staves() {
    let t = notes(&load("ties.musicxml"), 0)
        .into_iter()
        .map(|n| (n.tie_start, n.tie_stop))
        .collect::<Vec<_>>();
    assert_eq!(
        t,
        [
            (false, false),
            (false, false),
            (false, false),
            (true, false),
            (false, true),
            (false, false),
            (true, false),
            (false, true)
        ]
    );
    let s = load("slurs.musicxml");
    let n = notes(&s, 0);
    assert_eq!(n[0].slurs, [("start".to_string(), "1".to_string())]);
    assert_eq!(n[3].slurs.len(), 2);
    let c = notes(&load("chords.musicxml"), 0)
        .iter()
        .map(|n| n.chord)
        .collect::<Vec<_>>();
    assert_eq!(c, [false, true, true, false, true, true]);
    let v = load("two-voices.musicxml");
    assert!(
        v.parts[0].measures[0]
            .items
            .contains(&Item::Backup(Fraction::new(1, 1)))
    );
    assert!(
        v.parts[0].measures[1]
            .items
            .iter()
            .any(|i| matches!(i, Item::Forward { voice, .. } if voice == "2"))
    );
    assert_eq!(notes(&v, 0).iter().filter(|n| n.voice == "2").count(), 4);
    let p = load("piano-two-staves.musicxml");
    assert_eq!(
        notes(&p, 0).iter().map(|n| n.staff).collect::<Vec<_>>(),
        [1, 2]
    );
    assert!(p.parts[0].measures[0].items.contains(&Item::Staves(2)));
    let rests = load("pickup-and-rests.musicxml");
    assert!(rests.parts[0].measures[0].implicit);
    assert_eq!(rests.parts[0].measures[0].number, "0");
    assert_eq!(
        notes(&rests, 0)
            .iter()
            .filter(|n| n.pitch.is_none())
            .count(),
        2
    );
}

#[test]
fn directions_harmony_lyrics_and_changes() {
    let d = load("dynamics.musicxml");
    let items: Vec<&Item> = d.parts[0].measures.iter().flat_map(|m| &m.items).collect();
    assert!(items.contains(&&Item::Dynamics("p".into())));
    assert!(items.contains(&&Item::Dynamics("ff".into())));
    assert!(items.contains(&&Item::Wedge("crescendo".into())));
    let t = load("tempo.musicxml");
    let tempos: Vec<f64> = t.parts[0]
        .measures
        .iter()
        .flat_map(|m| &m.items)
        .filter_map(|i| {
            if let Item::Tempo(b) = i {
                Some(*b)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(tempos, [132.0, 60.5]);
    assert!(
        t.parts[0].measures[1]
            .items
            .contains(&Item::Words("Adagio".into()))
    );
    let l = notes(&load("lyrics.musicxml"), 0)
        .iter()
        .map(|n| n.lyrics.clone())
        .collect::<Vec<_>>();
    assert_eq!(
        l[0],
        [
            ("1".to_string(), "Twin".to_string()),
            ("2".to_string(), "Up".to_string())
        ]
    );
    assert_eq!(l[3], [("1".to_string(), "kle".to_string())]);
    let h = load("chord-symbols.musicxml");
    let chords: Vec<String> = h.parts[0]
        .measures
        .iter()
        .flat_map(|m| &m.items)
        .filter_map(|i| {
            if let Item::Harmony { root, alter, kind } = i {
                Some(format!("{root}{alter}{kind}"))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(chords, ["C0major", "G0dominant", "A0minor", "B-1major"]);
    let c = load("key-time-clef-changes.musicxml");
    let m2 = &c.parts[0].measures[1].items;
    assert!(m2.contains(&Item::Key {
        fifths: -3,
        mode: Some("minor".into())
    }));
    assert!(m2.contains(&Item::Time {
        beats: "3".into(),
        beat_type: "4".into()
    }));
    assert!(c.parts[0].measures[2].items.contains(&Item::Clef {
        staff: 1,
        sign: "C".into(),
        line: Some(4)
    }));
    let r = load("repeats.musicxml");
    let bars: Vec<&Item> = r.parts[0]
        .measures
        .iter()
        .flat_map(|m| &m.items)
        .filter(|i| matches!(i, Item::Barline { .. }))
        .collect();
    assert_eq!(bars.len(), 6);
    assert!(bars.contains(&&Item::Barline {
        location: "right".into(),
        style: Some("light-heavy".into()),
        repeat: Some("backward".into()),
        ending: Some(("1".into(), "stop".into()))
    }));
}

#[test]
fn transposing_instruments_and_parts() {
    let h = load("horn-in-f.musicxml");
    assert!(h.parts[0].measures[0].items.contains(&Item::Transpose {
        diatonic: -4,
        chromatic: -7,
        octave_change: 0
    }));
    let p = load("piccolo-octave-transposition.musicxml");
    assert!(p.parts[0].measures[0].items.contains(&Item::Transpose {
        diatonic: 0,
        chromatic: 0,
        octave_change: 1
    }));
    let m = load("multi-part.musicxml");
    assert_eq!(
        m.parts
            .iter()
            .map(|p| (p.id.as_str(), p.name.as_str()))
            .collect::<Vec<_>>(),
        [("P1", "Flute"), ("P2", "Bassoon")]
    );
}

#[test]
fn timewise_is_turned_into_partwise() {
    let s = load("timewise.musicxml");
    assert_eq!(s.parts.len(), 2);
    assert_eq!(s.parts[1].name, "Cello");
    assert_eq!(s.parts[1].measures.len(), 2);
    assert_eq!(
        notes(&s, 1)[1].pitch.as_ref().map(|p| (p.step, p.octave)),
        Some(('F', 2))
    );
    assert!(s.to_musicxml().contains("<score-partwise"));
}

#[test]
fn unknown_elements_text_and_symbols_are_kept() {
    let u = load("unknown-elements.musicxml");
    let out = u.to_musicxml();
    for kept in [
        "<my-app-data xmlns:x=\"urn:example\" x:mood=\"calm\">keep me</my-app-data>",
        "<future-element some-attribute=\"1\">",
        "<child/>",
        "<up-bow/>",
        "<fingering>1</fingering>",
        "<staccato/>",
        "<print new-system=\"yes\">",
        "<!-- a comment -->",
    ] {
        assert!(out.contains(kept), "lost {kept}");
    }
    let e = load("unicode-and-escapes.musicxml");
    assert_eq!(e.title, "Tom & Jerry <étude> “quotes” ♭♯ 日本");
    assert_eq!(notes(&e, 0)[0].lyrics[0].1, "ça & ü — 歌");
    assert!(e.to_musicxml().contains("Tom &amp; Jerry &lt;étude&gt;"));
}

#[test]
fn bad_files_give_errors_not_crashes() {
    for bad in [
        "",
        "not xml",
        "<score-partwise>",
        "<html/>",
        "<score-partwise><part id=\"P1\"><measure number=\"1\"><attributes><divisions>0</divisions></attributes><note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note></measure></part></score-partwise>",
        "<score-partwise><part id=\"P1\"><measure><note><pitch><step>H</step><octave>4</octave></pitch><duration>1</duration></note></measure></part></score-partwise>",
    ] {
        assert!(Score::from_musicxml(bad).is_err(), "{bad:?}");
    }
    let deep = "<a>".repeat(100_000);
    assert!(Score::from_musicxml(&deep).is_err());
    assert!(Score::from_mxl(b"PK\x03\x04 broken zip").is_err());
    assert!(Score::from_mxl(b"").is_err());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]
    #[test]
    fn damaged_fixtures_never_panic(cut in 0usize..4000, pos in 0usize..4000, byte in any::<u8>(), which in 0usize..25) {
        let all = fixtures();
        let (_, text) = &all[which % all.len()];
        let mut bytes = text.as_bytes().to_vec();
        let p = pos % bytes.len();
        bytes[p] = byte;
        bytes.truncate(cut.max(1).min(bytes.len()));
        let text = String::from_utf8_lossy(&bytes);
        if let Ok(s) = Score::from_musicxml(&text) {
            prop_assert_eq!(Score::from_musicxml(&s.to_musicxml()).ok(), Some(s));
        }
    }
}

#[test]
fn timewise_text_around_a_measure_round_trips() {
    // Found by the fuzzer: text on both sides of a measure became two pieces.
    let x = "<score-timewise>a<measure number=\"1\"><part id=\"P1\"/></measure>b</score-timewise>";
    let s = Score::from_musicxml(x).unwrap();
    assert_eq!(Score::from_musicxml(&s.to_musicxml()).unwrap(), s);
}

#[test]
fn nameless_tags_are_refused() {
    // Found by the fuzzer: `</>` was read as an element with no name and written back broken.
    assert!(Score::from_musicxml("<score-partwise><work></></work></score-partwise>").is_err());
    assert!(Score::from_musicxml("<score-partwise><work 1a=\"x\"/></score-partwise>").is_err());
}
