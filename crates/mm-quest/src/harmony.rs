//! Questions of worlds 3 to 5 and 7: minor keys, intervals, chords, time,
//! cadences and modes (T4.2).

use mm_theory::{
    ChordQuality, Interval, Key, Mode, Pitch, Quality, Scale, ScaleKind, Step, tempo_names,
};

use crate::prompt::Prompt;
use crate::question::{Rng, note_name};
use crate::{Topic, major_key};

type Made = (Prompt, String, Vec<String>);

/// The intervals asked for, smallest first.
const INTERVALS: [(Quality, u8); 13] = [
    (Quality::Minor, 2),
    (Quality::Major, 2),
    (Quality::Minor, 3),
    (Quality::Major, 3),
    (Quality::Perfect, 4),
    (Quality::Augmented, 4),
    (Quality::Diminished, 5),
    (Quality::Perfect, 5),
    (Quality::Minor, 6),
    (Quality::Major, 6),
    (Quality::Minor, 7),
    (Quality::Major, 7),
    (Quality::Perfect, 8),
];
pub(crate) const TRIADS: [(ChordQuality, &str); 4] = [
    (ChordQuality::Major, "major"),
    (ChordQuality::Minor, "minor"),
    (ChordQuality::Diminished, "diminished"),
    (ChordQuality::Augmented, "augmented"),
];
const SEVENTHS: [(ChordQuality, &str); 5] = [
    (ChordQuality::Dominant7, "7"),
    (ChordQuality::Major7, "maj7"),
    (ChordQuality::Minor7, "m7"),
    (ChordQuality::HalfDiminished7, "m7b5"),
    (ChordQuality::Diminished7, "dim7"),
];
/// The chords of a major key.
const DEGREES: [(&str, ChordQuality); 7] = [
    ("I", ChordQuality::Major),
    ("ii", ChordQuality::Minor),
    ("iii", ChordQuality::Minor),
    ("IV", ChordQuality::Major),
    ("V", ChordQuality::Major),
    ("vi", ChordQuality::Minor),
    ("vii°", ChordQuality::Diminished),
];
/// (first chord, second chord, name), as places in [`DEGREES`].
const CADENCES: [(usize, usize, &str); 6] = [
    (4, 0, "Authentic"),
    (3, 0, "Plagal"),
    (0, 4, "Half"),
    (1, 4, "Half"),
    (3, 4, "Half"),
    (4, 5, "Deceptive"),
];
/// The scale from each note of a major scale.
const MODES: [&str; 7] = [
    "Ionian (major)",
    "Dorian",
    "Phrygian",
    "Lydian",
    "Mixolydian",
    "Aeolian (natural minor)",
    "Locrian",
];
/// (top, bottom, beats felt at a normal speed).
const METERS: [(u8, u8, u8); 7] = [
    (2, 4, 2),
    (3, 4, 3),
    (4, 4, 4),
    (2, 2, 2),
    (6, 8, 2),
    (9, 8, 3),
    (12, 8, 4),
];

pub(crate) fn make(topic: Topic, rng: &mut Rng) -> Option<Made> {
    match topic {
        Topic::MinorKeys => {
            let fifths = small(rng, -7, 7);
            let wrong = [fifths + 1, fifths - 1, -fifths, fifths + 3];
            let wrong = wrong.iter().filter_map(|f| minor_name(*f)).collect();
            Some((
                Prompt::MinorSignature { fifths },
                minor_name(fifths)?,
                wrong,
            ))
        }
        Topic::RelativeKeys => {
            let fifths = small(rng, -7, 7);
            // The trap: the minor key that starts on the same note.
            let parallel = major_key(fifths)?;
            let mut wrong = vec![format!("{} minor", tonic_name(parallel))];
            let near = [fifths + 1, fifths - 1, fifths + 2];
            wrong.extend(near.iter().filter_map(|f| minor_name(*f)));
            Some((Prompt::RelativeMinor { fifths }, minor_name(fifths)?, wrong))
        }
        Topic::MinorScales => minor_scale(rng),
        Topic::Intervals => {
            let (quality, number) = rng.pick(&INTERVALS)?;
            let low = Pitch::new(rng.pick(&Step::ALL)?, small(rng, -1, 1), 4)?;
            let high = low.up(Interval::new(quality, number)?)?;
            let right = interval_name(quality, number);
            let wrong = others(rng, &INTERVALS)
                .into_iter()
                .map(|(q, n)| interval_name(q, n))
                .collect();
            // Notes with two sharps or flats are for later.
            if high.alter().abs() > 1 {
                return None;
            }
            Some((Prompt::Interval { low, high }, right, wrong))
        }
        Topic::Triads => {
            let (root, (quality, name)) = (root(rng)?, rng.pick(&TRIADS)?);
            let notes = quality.notes(root)?;
            let mut wrong: Vec<String> = TRIADS
                .iter()
                .map(|(_, n)| format!("{} {n}", note_name(root)))
                .collect();
            wrong.push(format!("{} {name}", note_name(*notes.get(2)?)));
            let right = format!("{} {name}", note_name(root));
            Some((Prompt::Chord { notes }, right, wrong))
        }
        Topic::Sevenths => {
            let (root, (quality, name)) = (root(rng)?, rng.pick(&SEVENTHS)?);
            let wrong = others(rng, &SEVENTHS);
            let named = |n: &str| format!("{}{n}", note_name(root));
            let wrong = wrong.iter().map(|(_, n)| named(n)).collect();
            Some((
                Prompt::Chord {
                    notes: quality.notes(root)?,
                },
                named(name),
                wrong,
            ))
        }
        Topic::Inversions => {
            let (root, (quality, _)) = (root(rng)?, rng.pick(&TRIADS[..2])?);
            let mut notes = quality.notes(root)?;
            let turns = usize::try_from(rng.range(0, 2)).ok()?;
            for p in notes.iter_mut().take(turns) {
                *p = Pitch::new(p.step(), p.alter(), p.octave() + 1)?;
            }
            notes.rotate_left(turns);
            let names = ["Root position", "First inversion", "Second inversion"];
            let all = names.map(String::from).to_vec();
            Some((Prompt::Inversion { notes }, all.get(turns)?.clone(), all))
        }
        Topic::ChordDegrees => {
            let fifths = small(rng, -4, 4);
            let degree = usize::try_from(rng.range(0, 6)).ok()?;
            let all: Vec<usize> = (0..7).collect();
            let wrong = others(rng, &all);
            let wrong = wrong.iter().filter_map(|d| degree_name(fifths, *d));
            Some((
                Prompt::Degree {
                    fifths,
                    degree: DEGREES[degree].0,
                },
                degree_name(fifths, degree)?,
                wrong.collect(),
            ))
        }
        Topic::Meters => {
            let (top, bottom, beats) = rng.pick(&METERS)?;
            let wrong = [2, 3, 4, 6].map(|n: u8| n.to_string()).to_vec();
            Some((Prompt::Meter { top, bottom }, beats.to_string(), wrong))
        }
        Topic::TempoWords => {
            let names = tempo_names();
            let mut picked: Vec<usize> = Vec::new();
            while picked.len() < names.len().min(4) {
                let i = usize::try_from(rng.range(0, names.len() as i64 - 1)).ok()?;
                if !picked.contains(&i) {
                    picked.push(i);
                }
            }
            picked.sort_unstable();
            let fastest = rng.range(0, 1) == 1;
            let words: Vec<String> = picked.iter().map(|i| names[*i].0.clone()).collect();
            let right = if fastest { words.last() } else { words.first() };
            Some((Prompt::Tempo { fastest }, right?.clone(), words))
        }
        Topic::Cadences => {
            let fifths = small(rng, -4, 4);
            let (from, to, name) = rng.pick(&CADENCES)?;
            let chords = [degree_name(fifths, from)?, degree_name(fifths, to)?];
            let wrong = CADENCES.iter().map(|c| c.2.to_string()).collect();
            Some((Prompt::Cadence { fifths, chords }, name.to_string(), wrong))
        }
        Topic::Modes => {
            let degree = usize::try_from(rng.range(0, 6)).ok()?;
            let mut notes = major_key(small(rng, -4, 4))?.scale(4)?;
            notes.truncate(7);
            notes.rotate_left(degree);
            let wrong = others(rng, &MODES);
            Some((
                Prompt::ModeOf { notes },
                MODES[degree].to_string(),
                wrong.iter().map(ToString::to_string).collect(),
            ))
        }
        Topic::SecondaryDominants => {
            let fifths = small(rng, -3, 3);
            let degree = usize::try_from(rng.range(1, 5)).ok()?;
            let target = *major_key(fifths)?.scale(4)?.get(degree)?;
            let root = target.up(Interval::new(Quality::Perfect, 5)?)?;
            let wrong = vec![
                format!("{}7", note_name(target)),
                format!("{}m7", note_name(root)),
                format!("{}7", note_name(*major_key(fifths)?.scale(4)?.get(4)?)),
                format!("{}maj7", note_name(root)),
            ];
            Some((
                Prompt::DominantOf {
                    fifths,
                    degree: DEGREES[degree].0,
                },
                format!("{}7", note_name(root)),
                wrong,
            ))
        }
        _ => None,
    }
}

fn small(rng: &mut Rng, lo: i64, hi: i64) -> i8 {
    i8::try_from(rng.range(lo, hi)).unwrap_or(0)
}

/// Every item once, in random order. (Equal ones are dropped later.)
pub(crate) fn others<T: Copy>(rng: &mut Rng, items: &[T]) -> Vec<T> {
    let mut all = items.to_vec();
    for i in (1..all.len()).rev() {
        let j = usize::try_from(rng.range(0, i as i64)).unwrap_or(0);
        all.swap(i, j);
    }
    all
}

/// A chord root that needs no double sharps or flats: Eb to E on the circle.
fn root(rng: &mut Rng) -> Option<Pitch> {
    let key = major_key(small(rng, -3, 4))?;
    Pitch::new(key.tonic(), key.alter(), 4)
}

fn tonic_name(key: Key) -> String {
    Pitch::new(key.tonic(), key.alter(), 4).map_or_else(String::new, note_name)
}

/// The minor key with this many sharps or flats, like "F# minor".
fn minor_name(fifths: i8) -> Option<String> {
    minor_key(fifths).map(|k| format!("{} minor", tonic_name(k)))
}

pub(crate) fn minor_key(fifths: i8) -> Option<Key> {
    // Three places further on the circle, the same signature.
    Step::ALL
        .iter()
        .flat_map(|&s| (-1..=1).map(move |a| (s, a)))
        .filter_map(|(s, a)| Key::new(s, a, Mode::Minor))
        .find(|k| k.fifths() == fifths)
}

fn interval_name(quality: Quality, number: u8) -> String {
    if number == 8 {
        return "Octave".into();
    }
    let ending = match number {
        2 => "nd",
        3 => "rd",
        _ => "th",
    };
    format!("{quality:?} {number}{ending}")
}

/// A chord of a major key by its place, like "A minor".
fn degree_name(fifths: i8, degree: usize) -> Option<String> {
    let root = *major_key(fifths)?.scale(4)?.get(degree)?;
    let quality = DEGREES.get(degree)?.1;
    let name = TRIADS.iter().find(|t| t.0 == quality)?.1;
    Some(format!("{} {name}", note_name(root)))
}

fn minor_scale(rng: &mut Rng) -> Option<Made> {
    let key = minor_key(small(rng, -4, 4))?;
    let tonic = Pitch::new(key.tonic(), key.alter(), 4)?;
    let kinds = [
        ScaleKind::NaturalMinor,
        ScaleKind::HarmonicMinor,
        ScaleKind::MelodicMinor,
        ScaleKind::Major,
    ];
    let kind = rng.pick(&kinds[..3])?;
    let text = |kind: ScaleKind| {
        let notes = Scale { tonic, kind }.notes()?;
        let names: Vec<String> = notes.into_iter().take(7).map(note_name).collect();
        Some(names.join(" "))
    };
    let wrong = kinds.iter().filter_map(|k| text(*k)).collect();
    Some((Prompt::MinorScaleOf { tonic, kind }, text(kind)?, wrong))
}
