//! T4.3: every note in each instrument's range has a fingering, and the
//! charts agree with how the instruments work.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_theory::{Chart, Fingering, Instrument, Pitch, fingering_chart, instruments};

fn get(name: &str) -> (Instrument, Chart) {
    let i = instruments()
        .unwrap()
        .into_iter()
        .find(|i| i.name == name)
        .unwrap_or_else(|| panic!("{name}"));
    let c = fingering_chart(&i).unwrap().unwrap();
    (i, c)
}

/// The fingering of a written note.
fn written(name: &str, note: &str) -> Fingering {
    let (i, c) = get(name);
    let note: Pitch = note.parse().unwrap();
    let sounding = i.sounding(note).unwrap().midi();
    c.at(sounding)
        .unwrap_or_else(|| panic!("{name} {note}"))
        .clone()
}

fn brass(name: &str, note: &str) -> String {
    match written(name, note) {
        Fingering::Brass(s) => s,
        other => panic!("{other:?}"),
    }
}

/// Left and right hand, without the named octave keys.
fn keys(name: &str, note: &str, without: &[&str]) -> (Vec<String>, Vec<String>) {
    match written(name, note) {
        Fingering::Keys { mut left, right } => {
            left.retain(|k| !without.contains(&k.as_str()));
            (left, right)
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn every_note_of_every_instrument_has_a_fingering() {
    let mut without = Vec::new();
    for i in instruments().unwrap() {
        let Some(chart) = fingering_chart(&i).unwrap() else {
            without.push(i.name);
            continue;
        };
        assert!(!chart.legend.is_empty());
        let notes: Vec<i32> = chart.notes.iter().map(|n| n.0).collect();
        let range: Vec<i32> = (i.lowest.midi()..=i.highest.midi()).collect();
        assert_eq!(notes, range, "{}", i.name);
    }
    // Nothing to finger here.
    without.retain(|n| !n.ends_with("voice"));
    let names = ["Harp", "Piano", "Timpani", "Glockenspiel", "Xylophone"];
    assert_eq!(without, names);
}

#[test]
fn woodwind_keys_are_all_explained() {
    for name in [
        "Flute",
        "Clarinet in Bb",
        "Alto saxophone in Eb",
        "Oboe",
        "Bassoon",
    ] {
        let (_, c) = get(name);
        for (n, f) in &c.notes {
            let Fingering::Keys { left, right } = f else {
                panic!()
            };
            for k in left.iter().chain(right) {
                let finger = k.trim_start_matches(|c: char| c.is_ascii_lowercase() || c == '-');
                let known = ["1", "2", "3"].contains(&finger) || c.legend.contains(k.as_str());
                assert!(known, "{name} {n}: {k}");
            }
        }
    }
}

#[test]
fn an_octave_higher_is_the_same_fingering_with_the_octave_key() {
    for note in ["D", "Eb", "E", "F", "F#", "G", "G#", "A", "Bb", "B"] {
        let low = keys("Alto saxophone in Eb", &format!("{note}4"), &[]);
        let high = keys("Alto saxophone in Eb", &format!("{note}5"), &["O"]);
        assert_eq!(low, high, "saxophone {note}");
        if !["D", "Eb"].contains(&note) {
            let low = keys("Flute", &format!("{note}4"), &[]);
            assert_eq!(low, keys("Flute", &format!("{note}5"), &[]), "flute {note}");
            let low = keys("Oboe", &format!("{note}4"), &[]);
            let high = keys("Oboe", &format!("{note}5"), &["I", "II"]);
            assert_eq!(low, high, "oboe {note}");
        }
    }
}

#[test]
fn the_clarinet_register_key_raises_a_twelfth() {
    let (_, c) = get("Clarinet in Bb");
    // Written E3 (sounding D3 = 50) to F4 (sounding 63).
    for low in 50..=63 {
        let Some(Fingering::Keys { left, right }) = c.at(low) else {
            panic!()
        };
        let Some(Fingering::Keys {
            left: l2,
            right: r2,
        }) = c.at(low + 19)
        else {
            panic!()
        };
        assert_eq!(l2[0], "R");
        assert_eq!((&left[..], right), (&l2[1..], r2), "{low}");
    }
}

#[test]
fn brass_follows_the_usual_charts() {
    let scale = ["C4", "D4", "E4", "F4", "G4", "A4", "B4", "C5"];
    let trumpet: Vec<String> = scale.iter().map(|n| brass("Trumpet in Bb", n)).collect();
    assert_eq!(
        trumpet,
        ["open", "1 3", "1 2", "1", "open", "1 2", "2", "open"]
    );
    assert_eq!(brass("Trumpet in C", "F#3"), "1 2 3");
    let slide = [
        "E2", "F2", "Bb2", "C3", "B3", "F#4", "Ab4", "C5", "D5", "Eb5",
    ];
    let slide: Vec<String> = slide
        .iter()
        .map(|n| brass("Trombone", n)[..1].into())
        .collect();
    assert_eq!(slide, ["7", "6", "1", "6", "4", "3", "3", "3", "1", "3"]);
    let horn = [
        "D3", "F4", "G4", "Ab4", "A4", "Bb4", "C5", "D5", "F#5", "A5", "C6",
    ];
    let horn: Vec<String> = horn.iter().map(|n| brass("Horn in F", n)).collect();
    assert_eq!(
        horn,
        [
            "1 3", "1", "open", "T 2 3", "T 1 2", "T 1", "T open", "T 1 2", "T 2", "T 1 2",
            "T open"
        ]
    );
    assert_eq!(brass("Tuba", "Eb1"), "1 2 4");
    assert_eq!(brass("Tuba", "Eb2"), "1");
    assert_eq!(brass("Euphonium", "C4"), "1");
}

#[test]
fn places_on_strings_sound_the_right_note() {
    for name in [
        "Violin",
        "Cello",
        "Double bass",
        "Guitar",
        "Guitar (Open G)",
        "Ukulele",
    ] {
        for (n, f) in get(name).1.notes {
            let Fingering::Strings(spots) = f else {
                panic!()
            };
            for s in spots {
                assert_eq!(s.open.midi() + i32::from(s.half_steps), n, "{name}");
            }
        }
    }
    let Fingering::Strings(a) = written("Violin", "B4") else {
        panic!()
    };
    assert_eq!((a[0].string, a[0].finger.as_deref()), (2, Some("1")));
    let Fingering::Strings(c) = written("Guitar", "C5") else {
        panic!()
    };
    assert_eq!(
        (c[0].string, c[0].half_steps),
        (2, 1),
        "middle C is string 2, fret 1"
    );
    // High on the E string there is no first-position finger.
    let Fingering::Strings(high) = written("Violin", "A6") else {
        panic!()
    };
    assert_eq!(
        (high.len(), high[0].half_steps, &high[0].finger),
        (1, 17, &None)
    );
}
