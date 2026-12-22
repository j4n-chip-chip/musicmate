//! T4.2: in worlds 3 to 8 the stated right answer is really right. The
//! answers are worked out here in another way (counting semitones and letters).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_quest::*;
use mm_theory::{Pitch, ScaleKind, Step};
use proptest::prelude::*;

/// "F#" as (letter 0-6 from C, semitones above C).
fn parse(name: &str) -> (i32, i32) {
    let step = Step::ALL.into_iter().find(|s| name.starts_with(s.letter()));
    let step = step.unwrap_or_else(|| panic!("{name}"));
    let sign = match &name[1..] {
        "" => 0,
        "#" => 1,
        "b" => -1,
        "x" => 2,
        "bb" => -2,
        other => panic!("{other}"),
    };
    (step as i32, (step.semitones() + sign).rem_euclid(12))
}

fn of(p: Pitch) -> (i32, i32) {
    (p.step() as i32, p.midi().rem_euclid(12))
}

/// (letters, semitones) from the first note up to each note.
fn shape(notes: &[(i32, i32)]) -> Vec<(i32, i32)> {
    let up = |n: &(i32, i32)| {
        (
            (n.0 - notes[0].0).rem_euclid(7),
            (n.1 - notes[0].1).rem_euclid(12),
        )
    };
    notes.iter().map(up).collect()
}

fn ask(topic: Topic, seed: u64) -> (Prompt, String, Vec<String>) {
    let q = generate(topic, seed);
    assert_eq!(q, generate(topic, seed));
    let mut sorted = q.choices.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), q.choices.len(), "{q:?}");
    assert!(
        q.choices.len() >= 2 && !q.choices.contains(&String::new()),
        "{q:?}"
    );
    let mut wrong = q.choices.clone();
    let right = wrong.remove(q.answer);
    (q.prompt, right, wrong)
}

/// Sharps (+) or flats (-) of a minor key, counted from its natural minor scale.
fn minor_signature(tonic: &str) -> i32 {
    let (letter, sound) = parse(tonic);
    let steps = [0, 2, 3, 5, 7, 8, 10];
    (0..7)
        .map(|i| {
            let natural = Step::ALL[((letter + i) % 7) as usize].semitones();
            let off = (sound + steps[i as usize] - natural).rem_euclid(12);
            if off > 6 { off - 12 } else { off }
        })
        .sum()
}

const TRIADS: [(&str, [i32; 3]); 4] = [
    ("major", [0, 4, 7]),
    ("minor", [0, 3, 7]),
    ("diminished", [0, 3, 6]),
    ("augmented", [0, 4, 8]),
];
/// Steps of a major scale, and the triad on each.
const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
const ON: [&str; 7] = [
    "major",
    "minor",
    "minor",
    "major",
    "major",
    "minor",
    "diminished",
];
const ROMAN: [&str; 7] = ["I", "ii", "iii", "IV", "V", "vi", "vii°"];

fn key_tonic(fifths: i8) -> i32 {
    (i32::from(fifths) * 7).rem_euclid(12)
}

/// The place in the major key of a chord named like "A minor".
fn place(fifths: i8, chord: &str) -> usize {
    let (root, kind) = chord.split_once(' ').unwrap();
    let up = (parse(root).1 - key_tonic(fifths)).rem_euclid(12);
    let at = MAJOR.iter().position(|s| *s == up).unwrap();
    assert_eq!(ON[at], kind, "{chord}");
    at
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    #[test]
    fn minor_keys(seed in any::<u64>()) {
        let (p, right, wrong) = ask(Topic::MinorKeys, seed);
        let Prompt::MinorSignature { fifths } = p else { panic!() };
        let count = |k: &str| minor_signature(k.trim_end_matches(" minor"));
        prop_assert_eq!(count(&right), i32::from(fifths));
        prop_assert!(wrong.iter().all(|w| count(w) != i32::from(fifths)));
        let (p, right, wrong) = ask(Topic::RelativeKeys, seed);
        let Prompt::RelativeMinor { fifths } = p else { panic!() };
        prop_assert_eq!(count(&right), i32::from(fifths));
        // Three half steps below the major key note.
        let down = (key_tonic(fifths) - parse(right.trim_end_matches(" minor")).1).rem_euclid(12);
        prop_assert_eq!(down, 3);
        // Even a "wrong" key with an impossible signature is really wrong.
        prop_assert!(wrong.iter().all(|w| count(w) != i32::from(fifths)));
    }

    #[test]
    fn minor_scales(seed in any::<u64>()) {
        let (p, right, wrong) = ask(Topic::MinorScales, seed);
        let Prompt::MinorScaleOf { tonic, kind } = p else { panic!() };
        let want = match kind {
            ScaleKind::NaturalMinor => [0, 2, 3, 5, 7, 8, 10],
            ScaleKind::HarmonicMinor => [0, 2, 3, 5, 7, 8, 11],
            ScaleKind::MelodicMinor => [0, 2, 3, 5, 7, 9, 11],
            ScaleKind::Major => panic!("not minor"),
        };
        let fits = |text: &str| {
            let notes: Vec<_> = text.split(' ').map(parse).collect();
            let s = shape(&notes);
            notes[0] == of(tonic) && (0..7).all(|i| s[i] == (i as i32, want[i]))
        };
        prop_assert!(fits(&right));
        prop_assert!(!wrong.iter().any(|w| fits(w)));
    }

    #[test]
    fn intervals(seed in any::<u64>()) {
        let (p, right, wrong) = ask(Topic::Intervals, seed);
        let Prompt::Interval { low, high } = p else { panic!() };
        let letters = high.step() as i32 - low.step() as i32 + 7 * i32::from(high.octave() - low.octave());
        let half_steps = high.midi() - low.midi();
        let name = match (letters + 1, half_steps) {
            (2, 1) => "Minor 2nd", (2, 2) => "Major 2nd", (3, 3) => "Minor 3rd", (3, 4) => "Major 3rd",
            (4, 5) => "Perfect 4th", (4, 6) => "Augmented 4th", (5, 6) => "Diminished 5th", (5, 7) => "Perfect 5th",
            (6, 8) => "Minor 6th", (6, 9) => "Major 6th", (7, 10) => "Minor 7th", (7, 11) => "Major 7th",
            (8, 12) => "Octave", other => panic!("{other:?}"),
        };
        prop_assert_eq!(&right, name);
        prop_assert_eq!(wrong.len(), 3);
    }

    #[test]
    fn chords(seed in any::<u64>()) {
        let (p, right, wrong) = ask(Topic::Triads, seed);
        let Prompt::Chord { notes } = p else { panic!() };
        let sound: Vec<_> = notes.iter().map(|p| of(*p)).collect();
        let fits = |name: &str| {
            let (root, kind) = name.split_once(' ').unwrap();
            let steps = TRIADS.iter().find(|t| t.0 == kind).unwrap().1;
            parse(root) == sound[0] && shape(&sound) == [(0, 0), (2, steps[1]), (4, steps[2])]
        };
        prop_assert!(fits(&right));
        prop_assert!(!wrong.iter().any(|w| fits(w)));

        let (p, right, wrong) = ask(Topic::Sevenths, seed);
        let Prompt::Chord { notes } = p else { panic!() };
        let sound: Vec<_> = notes.iter().map(|p| of(*p)).collect();
        let fits = |name: &str| {
            let cut = if name[1..].starts_with(['#', 'b']) { 2 } else { 1 };
            let steps = match &name[cut..] {
                "7" => [4, 7, 10], "maj7" => [4, 7, 11], "m7" => [3, 7, 10],
                "m7b5" => [3, 6, 10], "dim7" => [3, 6, 9], other => panic!("{other}"),
            };
            parse(&name[..cut]) == sound[0]
                && shape(&sound) == [(0, 0), (2, steps[0]), (4, steps[1]), (6, steps[2])]
        };
        prop_assert!(fits(&right));
        prop_assert!(!wrong.iter().any(|w| fits(w)));
    }

    #[test]
    fn inversions(seed in any::<u64>()) {
        let (p, right, wrong) = ask(Topic::Inversions, seed);
        let Prompt::Inversion { notes } = p else { panic!() };
        prop_assert!(notes.windows(2).all(|w| w[0].midi() < w[1].midi()));
        // The gaps in letters: thirds only, or a fourth above the 5th.
        let s: Vec<i32> = notes.windows(2).map(|w| (w[1].step() as i32 - w[0].step() as i32).rem_euclid(7)).collect();
        let name = match s[..] {
            [2, 2] => "Root position", [2, 3] => "First inversion", [3, 2] => "Second inversion", _ => panic!("{s:?}"),
        };
        prop_assert_eq!(&right, name);
        prop_assert_eq!(wrong.len(), 2);
    }

    #[test]
    fn degrees_cadences_and_dominants(seed in any::<u64>()) {
        let (p, right, wrong) = ask(Topic::ChordDegrees, seed);
        let Prompt::Degree { fifths, degree } = p else { panic!() };
        prop_assert_eq!(ROMAN[place(fifths, &right)], degree);
        prop_assert!(wrong.iter().all(|w| ROMAN[place(fifths, w)] != degree));

        let (p, right, wrong) = ask(Topic::Cadences, seed);
        let Prompt::Cadence { fifths, chords } = p else { panic!() };
        let name = match (ROMAN[place(fifths, &chords[0])], ROMAN[place(fifths, &chords[1])]) {
            ("V", "I") => "Authentic", ("IV", "I") => "Plagal", (_, "V") => "Half", ("V", "vi") => "Deceptive", other => panic!("{other:?}"),
        };
        prop_assert_eq!(&right, name);
        prop_assert_eq!(wrong.len(), 3);

        let (p, right, wrong) = ask(Topic::SecondaryDominants, seed);
        let Prompt::DominantOf { fifths, degree } = p else { panic!() };
        let at = ROMAN.iter().position(|r| *r == degree).unwrap();
        let root = parse(right.trim_end_matches('7')).1;
        prop_assert_eq!((root - key_tonic(fifths) - MAJOR[at]).rem_euclid(12), 7);
        prop_assert!(right.ends_with('7') && !right.ends_with("m7") && !right.ends_with("maj7"));
        prop_assert!(!wrong.contains(&right));
    }

    #[test]
    fn modes(seed in any::<u64>()) {
        let (p, right, wrong) = ask(Topic::Modes, seed);
        let Prompt::ModeOf { notes } = p else { panic!() };
        let sound: Vec<_> = notes.iter().map(|p| of(*p)).collect();
        let steps: Vec<i32> = shape(&sound).iter().map(|s| s.1).collect();
        let name = match steps[..] {
            [0, 2, 4, 5, 7, 9, 11] => "Ionian (major)",
            [0, 2, 3, 5, 7, 9, 10] => "Dorian",
            [0, 1, 3, 5, 7, 8, 10] => "Phrygian",
            [0, 2, 4, 6, 7, 9, 11] => "Lydian",
            [0, 2, 4, 5, 7, 9, 10] => "Mixolydian",
            [0, 2, 3, 5, 7, 8, 10] => "Aeolian (natural minor)",
            [0, 1, 3, 5, 6, 8, 10] => "Locrian",
            _ => panic!("{steps:?}"),
        };
        prop_assert_eq!(&right, name);
        prop_assert_eq!(wrong.len(), 3);
    }

    #[test]
    fn time_and_tempo(seed in any::<u64>()) {
        let (p, right, _) = ask(Topic::Meters, seed);
        let Prompt::Meter { top, bottom } = p else { panic!() };
        let beats = if bottom == 8 { top / 3 } else { top };
        prop_assert_eq!(right, beats.to_string());

        let (p, right, wrong) = ask(Topic::TempoWords, seed);
        let Prompt::Tempo { fastest } = p else { panic!() };
        let names = mm_theory::tempo_names();
        let bpm = |n: &str| names.iter().find(|x| x.0 == n).unwrap().1;
        prop_assert_eq!(wrong.len(), 3);
        prop_assert!(wrong.iter().all(|w| (bpm(w) < bpm(&right)) == fastest));
    }

    #[test]
    fn what_you_hear_is_the_answer(seed in any::<u64>()) {
        let sound = |p: Prompt| {
            let Prompt::Listen { what, tones } = p else { panic!() };
            assert!(tones.iter().all(|t| t.length > 0.0 && !t.keys.is_empty()));
            assert!(tones.iter().flat_map(|t| &t.keys).all(|k| (48..=84).contains(k)));
            (what, tones)
        };
        let (p, right, wrong) = ask(Topic::EarIntervals, seed);
        let (_, t) = sound(p);
        let names = ["Minor 2nd", "Major 2nd", "Minor 3rd", "Major 3rd", "Perfect 4th", "Tritone",
            "Perfect 5th", "Minor 6th", "Major 6th", "Minor 7th", "Major 7th", "Octave"];
        prop_assert_eq!(&right, names[usize::from(t[1].keys[0] - t[0].keys[0]) - 1]);
        prop_assert_eq!(&t[2].keys, &vec![t[0].keys[0], t[1].keys[0]]);
        prop_assert_eq!(wrong.len(), 3);

        let (p, right, _) = ask(Topic::EarChords, seed);
        let (_, t) = sound(p);
        let gaps: Vec<u8> = t[0].keys.iter().map(|k| k - t[0].keys[0]).collect();
        let name = match gaps[..] {
            [0, 4, 7] => "major", [0, 3, 7] => "minor", [0, 3, 6] => "diminished",
            [0, 4, 8] => "augmented", [0, 4, 7, 10] => "dominant 7th", _ => panic!("{gaps:?}"),
        };
        prop_assert_eq!(&right, name);

        let (p, right, _) = ask(Topic::EarScales, seed);
        let (_, t) = sound(p);
        let gaps: Vec<u8> = t.iter().map(|x| x.keys[0] - t[0].keys[0]).collect();
        let name = match gaps[..] {
            [0, 2, 4, 5, 7, 9, 11, 12] => "Major", [0, 2, 3, 5, 7, 8, 10, 12] => "Natural minor",
            [0, 2, 3, 5, 7, 8, 11, 12] => "Harmonic minor", _ => panic!("{gaps:?}"),
        };
        prop_assert_eq!(&right, name);

        let (p, right, wrong) = ask(Topic::EarMelody, seed);
        let (what, t) = sound(p);
        let Hear::Melody(first) = what else { panic!() };
        prop_assert_eq!(first.midi(), i32::from(t[0].keys[0]));
        let played: Vec<i32> = t.iter().map(|x| i32::from(x.keys[0]) % 12).collect();
        let written: Vec<i32> = right.split(' ').map(|n| parse(n).1).collect();
        prop_assert_eq!(&played, &written);
        prop_assert!(wrong.iter().all(|w| w.starts_with(&right[..1])));

        let (p, right, wrong) = ask(Topic::EarRhythm, seed);
        let (_, t) = sound(p);
        let eighths = |name: &str| match name {
            "eighth" => 1, "quarter" => 2, "dotted quarter" => 3, "half" => 4, "dotted half" => 6, "whole" => 8, _ => panic!("{name}"),
        };
        let starts = |text: &str| {
            let mut at = 0;
            text.split(", ").map(|n| { let s = at; at += eighths(n); s }).collect::<Vec<i32>>()
        };
        let heard: Vec<i32> = t.iter().map(|x| (x.start * 80.0 / 30.0).round() as i32).collect();
        prop_assert_eq!(&heard, &starts(&right));
        prop_assert!(wrong.iter().all(|w| starts(w) != heard));
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(60))]

    #[test]
    fn workshop_mistakes_are_really_there(seed in any::<u64>()) {
        for topic in [Topic::VoiceParallels, Topic::VoiceRanges, Topic::LeadingTones] {
            let (p, right, wrong) = ask(topic, seed);
            let Prompt::Voices { key, chords: [a, b] } = p else { panic!() };
            prop_assert_eq!(wrong.len(), 2);
            let mut seen = Vec::new();
            for hi in 0..4 {
                for lo in hi + 1..4 {
                    let gap = |c: &Chord4| (c[hi].midi() - c[lo].midi()).rem_euclid(12);
                    let (x, y) = (b[hi].midi() - a[hi].midi(), b[lo].midi() - a[lo].midi());
                    if x * y > 0 && gap(&a) == gap(&b) {
                        // (No diminished sixths and the like in plain triads.)
                        if gap(&a) == 7 { seen.push("Parallel fifths"); }
                        if gap(&a) == 0 { seen.push("Parallel octaves"); }
                    }
                }
            }
            for c in [&a, &b] {
                if !(60..=79).contains(&c[0].midi()) || !(55..=74).contains(&c[1].midi())
                    || !(48..=67).contains(&c[2].midi()) || !(40..=60).contains(&c[3].midi()) {
                    seen.push("A voice sings too high or too low");
                }
                if c.windows(2).any(|w| w[0].midi() < w[1].midi()) {
                    seen.push("Two voices are crossed");
                }
            }
            let up = |p: Pitch| (p.midi() - key_tonic(key.fifths())).rem_euclid(12);
            if up(a[3]) == 7 && up(b[3]) == 0 && (0..4).any(|v| up(a[v]) == 11 && b[v].midi() != a[v].midi() + 1) {
                seen.push("The leading tone does not step up to the key note");
            }
            seen.sort_unstable();
            seen.dedup();
            let want = if right == "Nothing is wrong" { vec![] } else { vec![right.as_str()] };
            prop_assert_eq!(seen, want, "{:?} {:?}", a, b);
        }
    }
}

#[test]
fn every_kind_of_workshop_answer_comes_up() {
    for topic in [
        Topic::VoiceParallels,
        Topic::VoiceRanges,
        Topic::LeadingTones,
    ] {
        let mut answers: Vec<String> = (0..40).map(|s| ask(topic, s).1).collect();
        answers.sort();
        answers.dedup();
        assert_eq!(answers.len(), 3, "{topic:?}: {answers:?}");
    }
}

#[test]
fn the_quest_has_eight_worlds_and_each_level_can_be_played() {
    let quest = Quest::builtin().unwrap();
    assert_eq!(quest.worlds.len(), 8);
    for level in quest.levels() {
        assert_eq!(round(level, 3).len(), ROUND_LEN, "{}", level.id);
    }
    assert_eq!(Topic::EarChords.game(), Game::EarGym);
    assert_eq!(Topic::VoiceRanges.game(), Game::Workshop);
    assert_eq!(Topic::MinorKeys.game(), Game::KeyBuilder);
    assert_eq!(Topic::Modes.game(), Game::Quiz);
}

#[test]
fn the_placement_test_stops_after_the_first_world_with_a_mistake() {
    let quest = Quest::builtin().unwrap();
    let test = placement_questions(&quest, 1);
    let first = quest.worlds[0].levels.len() * PLACEMENT_PER_LEVEL;
    let second = first + quest.worlds[1].levels.len() * PLACEMENT_PER_LEVEL;
    let answers: Vec<(String, bool)> = test
        .iter()
        .enumerate()
        .map(|(i, (id, _))| (id.clone(), i != first))
        .collect();
    let stop = (0..answers.len()).find(|n| Progress::placement_over(&quest, &answers[..*n]));
    assert_eq!(stop, Some(second));
}
