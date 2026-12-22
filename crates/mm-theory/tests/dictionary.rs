//! T4.7: every scale and chord of the dictionary, spelled out by hand on C
//! and then checked on every usual root.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_theory::{ChordQuality, Entry, Pitch, Scale, ScaleKind, dictionary};

const SCALES: [(&str, &str); 13] = [
    ("Major (Ionian)", "C D E F G A B C"),
    ("Natural minor (Aeolian)", "C D Eb F G Ab Bb C"),
    ("Harmonic minor", "C D Eb F G Ab B C"),
    ("Melodic minor, going up", "C D Eb F G A B C"),
    ("Dorian", "C D Eb F G A Bb C"),
    ("Phrygian", "C Db Eb F G Ab Bb C"),
    ("Lydian", "C D E F# G A B C"),
    ("Mixolydian", "C D E F G A Bb C"),
    ("Locrian", "C Db Eb F Gb Ab Bb C"),
    ("Major pentatonic", "C D E G A C"),
    ("Minor pentatonic", "C Eb F G Bb C"),
    ("Blues", "C Eb F Gb G Bb C"),
    ("Whole tone", "C D E F# G# Bb C"),
];
const CHORDS: [(&str, &str); 19] = [
    ("Major", "C E G"),
    ("Minor (m)", "C Eb G"),
    ("Diminished (dim)", "C Eb Gb"),
    ("Augmented (aug)", "C E G#"),
    ("Suspended second (sus2)", "C D G"),
    ("Suspended fourth (sus4)", "C F G"),
    ("Sixth (6)", "C E G A"),
    ("Minor sixth (m6)", "C Eb G A"),
    ("Dominant seventh (7)", "C E G Bb"),
    ("Major seventh (maj7)", "C E G B"),
    ("Minor seventh (m7)", "C Eb G Bb"),
    ("Minor with major seventh (mMaj7)", "C Eb G B"),
    ("Half-diminished seventh (m7b5)", "C Eb Gb Bb"),
    ("Diminished seventh (dim7)", "C Eb Gb Bbb"),
    ("Seventh, suspended fourth (7sus4)", "C F G Bb"),
    ("Added ninth (add9)", "C E G D"),
    ("Ninth (9)", "C E G Bb D"),
    ("Major ninth (maj9)", "C E G B D"),
    ("Minor ninth (m9)", "C Eb G Bb D"),
];
const ROOTS: [&str; 17] = [
    "C4", "C#4", "Db4", "D4", "D#4", "Eb4", "E4", "F4", "F#4", "Gb4", "G4", "G#4", "Ab4", "A4",
    "A#4", "Bb4", "B4",
];

fn root(name: &str) -> Pitch {
    name.parse().unwrap()
}

/// Sizes in half steps above the root.
fn sizes(notes: &[Pitch]) -> Vec<i32> {
    notes.iter().map(|n| n.midi() - notes[0].midi()).collect()
}

fn check(entries: &[Entry], by_hand: &[(&str, &str)]) {
    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    let expected: Vec<&str> = by_hand.iter().map(|x| x.0).collect();
    assert_eq!(names, expected, "add new entries to this test, by hand");
    for (entry, (name, spelled)) in entries.iter().zip(by_hand) {
        let on_c = entry.notes(root("C4")).expect(name);
        let got: Vec<String> = on_c
            .iter()
            .map(|p| p.to_string().trim_end_matches(char::is_numeric).to_string())
            .collect();
        assert_eq!(got.join(" "), *spelled, "{name}");
        assert!(on_c.windows(2).all(|w| w[0].midi() < w[1].midi()), "{name}");
        for r in ROOTS {
            let notes = entry.notes(root(r)).unwrap_or_else(|| panic!("{r} {name}"));
            assert_eq!(notes[0], root(r));
            assert_eq!(sizes(&notes), sizes(&on_c), "{r} {name}");
        }
    }
}

#[test]
fn every_scale_and_chord_is_right() {
    let all = dictionary();
    check(&all.scales, &SCALES);
    check(&all.chords, &CHORDS);
}

#[test]
fn it_agrees_with_the_rest_of_the_app() {
    let all = dictionary();
    let find = |list: &[Entry], name: &str| list.iter().find(|e| e.name == name).unwrap().clone();
    for r in ROOTS.map(root) {
        for (name, kind) in [
            ("Major (Ionian)", ScaleKind::Major),
            ("Natural minor (Aeolian)", ScaleKind::NaturalMinor),
            ("Harmonic minor", ScaleKind::HarmonicMinor),
            ("Melodic minor, going up", ScaleKind::MelodicMinor),
        ] {
            let scale = Scale { tonic: r, kind };
            assert_eq!(
                find(&all.scales, name).notes(r),
                scale.notes(),
                "{r} {name}"
            );
        }
        for (name, kind) in [
            ("Major", ChordQuality::Major),
            ("Minor (m)", ChordQuality::Minor),
            ("Diminished (dim)", ChordQuality::Diminished),
            ("Augmented (aug)", ChordQuality::Augmented),
            ("Dominant seventh (7)", ChordQuality::Dominant7),
            ("Major seventh (maj7)", ChordQuality::Major7),
            ("Minor seventh (m7)", ChordQuality::Minor7),
            (
                "Half-diminished seventh (m7b5)",
                ChordQuality::HalfDiminished7,
            ),
            ("Diminished seventh (dim7)", ChordQuality::Diminished7),
        ] {
            assert_eq!(
                find(&all.chords, name).notes(r),
                kind.notes(r),
                "{r} {name}"
            );
        }
    }
}

#[test]
fn broken_steps_are_refused() {
    for steps in ["x", "0", "bb5", "##4", "b", "1 3 q"] {
        let entry = Entry {
            name: String::new(),
            steps: steps.into(),
        };
        assert_eq!(entry.notes(root("C4")), None, "{steps}");
    }
}
