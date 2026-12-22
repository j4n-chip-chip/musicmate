//! Ear gym (T4.2): hear it, then say what it was.

use mm_theory::{ChordQuality, Pitch, Scale, ScaleKind, Step};

use crate::harmony::{TRIADS, others};
use crate::prompt::Prompt;
use crate::question::{Rng, bar, note_name};
use crate::{Topic, onsets_ms};

/// Speed of the ear gym in beats a minute.
const BPM: f64 = 80.0;

/// Notes that start together.
#[derive(Debug, Clone, PartialEq)]
pub struct Tone {
    /// MIDI numbers.
    pub keys: Vec<u8>,
    /// Start in seconds.
    pub start: f64,
    /// Length in seconds.
    pub length: f64,
}

/// What to listen for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hear {
    /// The interval between two notes.
    Interval,
    /// The kind of chord.
    Chord,
    /// Major or minor scale.
    Scale,
    /// The notes of a short tune; the first one is given.
    Melody(Pitch),
    /// The rhythm of a bar.
    Rhythm,
}

/// Interval names by semitones, from 1.
const BY_EAR: [&str; 12] = [
    "Minor 2nd",
    "Major 2nd",
    "Minor 3rd",
    "Major 3rd",
    "Perfect 4th",
    "Tritone",
    "Perfect 5th",
    "Minor 6th",
    "Major 6th",
    "Minor 7th",
    "Major 7th",
    "Octave",
];
const SCALES: [(ScaleKind, &str); 3] = [
    (ScaleKind::Major, "Major"),
    (ScaleKind::NaturalMinor, "Natural minor"),
    (ScaleKind::HarmonicMinor, "Harmonic minor"),
];

pub(crate) fn make(topic: Topic, rng: &mut Rng) -> Option<(Prompt, String, Vec<String>)> {
    match topic {
        Topic::EarIntervals => {
            let low = key(rng, 55, 67)?;
            let size = usize::try_from(rng.range(1, 12)).ok()?;
            let high = low + u8::try_from(size).ok()?;
            let tones = vec![
                tone(&[low], 0.0, 0.9),
                tone(&[high], 1.0, 0.9),
                tone(&[low, high], 2.2, 1.4),
            ];
            let wrong = others(rng, &BY_EAR);
            let what = Hear::Interval;
            Some(listen(what, tones, BY_EAR[size - 1], &wrong))
        }
        Topic::EarChords => {
            let kinds: Vec<(ChordQuality, &str)> = TRIADS
                .into_iter()
                .chain([(ChordQuality::Dominant7, "dominant 7th")])
                .collect();
            let (quality, name) = rng.pick(&kinds)?;
            let root = Pitch::from_midi(key(rng, 55, 65)?, false);
            // Built on C, then moved: only the sizes count for the ear.
            let shape = quality.notes(Pitch::natural(Step::C, 4))?;
            let up = root.midi() - 60;
            let keys: Vec<u8> = shape
                .iter()
                .filter_map(|p| u8::try_from(p.midi() + up).ok())
                .collect();
            let mut tones = vec![tone(&keys, 0.0, 1.4)];
            for (i, k) in keys.iter().enumerate() {
                tones.push(tone(&[*k], 1.7 + i as f64 * 0.45, 0.42));
            }
            let names = others(rng, &kinds);
            let wrong: Vec<&str> = names.iter().map(|k| k.1).collect();
            Some(listen(Hear::Chord, tones, name, &wrong))
        }
        Topic::EarScales => {
            let (kind, name) = rng.pick(&SCALES)?;
            let tonic = Pitch::natural(Step::C, 4);
            let up = i32::from(key(rng, 57, 66)?) - 60;
            let notes = Scale { tonic, kind }.notes()?;
            let tones = notes.iter().enumerate().filter_map(|(i, p)| {
                let k = u8::try_from(p.midi() + up).ok()?;
                Some(tone(&[k], i as f64 * 0.4, 0.38))
            });
            let tones = tones.collect();
            Some(listen(Hear::Scale, tones, name, &SCALES.map(|s| s.1)))
        }
        Topic::EarMelody => melody(rng),
        Topic::EarRhythm => {
            let (_, lengths) = bar(rng);
            let mut wrong = Vec::new();
            // Bars of the same length that start their notes at other times.
            for _ in 0..200 {
                let (_, other) = bar(rng);
                if other.iter().sum::<u8>() == lengths.iter().sum::<u8>() {
                    wrong.push(rhythm_name(&other));
                }
            }
            let starts = onsets_ms(&lengths, BPM);
            let tones = starts.iter().zip(&lengths).map(|(ms, l)| {
                let long = f64::from(*l) * 30.0 / BPM;
                tone(&[72], ms / 1000.0, long * 0.9)
            });
            let tones = tones.collect();
            let wrong: Vec<&str> = wrong.iter().map(String::as_str).collect();
            let right = rhythm_name(&lengths);
            Some(listen(Hear::Rhythm, tones, &right, &wrong))
        }
        _ => None,
    }
}

fn key(rng: &mut Rng, lo: i64, hi: i64) -> Option<u8> {
    u8::try_from(rng.range(lo, hi)).ok()
}

fn tone(keys: &[u8], start: f64, length: f64) -> Tone {
    Tone {
        keys: keys.to_vec(),
        start,
        length,
    }
}

fn listen(
    what: Hear,
    tones: Vec<Tone>,
    right: &str,
    wrong: &[&str],
) -> (Prompt, String, Vec<String>) {
    let wrong = wrong.iter().map(ToString::to_string).collect();
    (Prompt::Listen { what, tones }, right.to_string(), wrong)
}

/// Four notes of C major in small steps; the wrong tunes start the same.
fn melody(rng: &mut Rng) -> Option<(Prompt, String, Vec<String>)> {
    let scale: Vec<Pitch> = (0..8)
        .map(|i| Pitch::natural(Step::ALL[i % 7], if i < 7 { 4 } else { 5 }))
        .collect();
    let first = rng.range(0, 7);
    let tune = |rng: &mut Rng| {
        let mut at = first;
        let mut notes = vec![first];
        while notes.len() < 4 {
            let next = at + rng.range(-3, 3);
            if next != at && (0..8).contains(&next) {
                at = next;
                notes.push(at);
            }
        }
        let pitches = notes.iter().filter_map(|n| usize::try_from(*n).ok());
        pitches
            .filter_map(|n| scale.get(n).copied())
            .collect::<Vec<Pitch>>()
    };
    let text = |notes: &[Pitch]| {
        let names: Vec<String> = notes.iter().map(|p| note_name(*p)).collect();
        names.join(" ")
    };
    let right = tune(rng);
    let wrong: Vec<String> = (0..12).map(|_| text(&tune(rng))).collect();
    let tones = right.iter().enumerate().filter_map(|(i, p)| {
        let k = u8::try_from(p.midi()).ok()?;
        Some(tone(&[k], i as f64 * 0.75, 0.7))
    });
    let what = Hear::Melody(*right.first()?);
    let tones = tones.collect();
    Some((Prompt::Listen { what, tones }, text(&right), wrong))
}

/// A bar in words, like "quarter, eighth, eighth, half".
fn rhythm_name(lengths: &[u8]) -> String {
    let names = lengths.iter().map(|l| match l {
        1 => "eighth",
        2 => "quarter",
        3 => "dotted quarter",
        4 => "half",
        6 => "dotted half",
        _ => "whole",
    });
    names.collect::<Vec<_>>().join(", ")
}
