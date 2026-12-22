//! Sight-reading exercises (T4.4) and checking what was played against a
//! score (T4.5).

use mm_quest::{SightLevel, sight_reading};
use mm_score::{Heard, Item, NoteRef, Playback, PlayedNote, Score, compare, playback};
pub use mm_score::{Report, Verdict};
use mm_theory::{Instrument, Pitch, midi_to_hz_with};

use crate::Player;
use crate::playback::{PlayOptions, prepare};

/// Why playing could not be checked.
#[derive(Debug, thiserror::Error)]
pub enum PracticeError {
    /// The score could not be read.
    #[error(transparent)]
    Score(#[from] mm_score::Error),
    /// The part has no notes.
    #[error("there are no notes to play in this part")]
    NoNotes,
    /// Silence, or only noise.
    #[error("I heard no clear notes. Play closer to the microphone.")]
    Silence,
    /// The pitch finder can't work with this microphone.
    #[error(transparent)]
    Pitch(#[from] mm_dsp::PitchError),
    /// No exercise fits this instrument.
    #[error("there are no exercises for this instrument")]
    NoExercise,
}

/// One note of the score and how it was played.
#[derive(Debug, Clone, PartialEq)]
pub struct Checked {
    /// Its place in the score.
    pub at: NoteRef,
    /// Bar number as printed.
    pub bar: String,
    /// The written note, like "F#4".
    pub name: String,
    /// How it was played.
    pub verdict: Verdict,
    /// For a wrong note: the written name of what was heard.
    pub heard: Option<String>,
}

/// A new exercise as MusicXML, written for the instrument.
///
/// ```
/// let flute = mm_theory::instruments().unwrap().into_iter().find(|i| i.name == "Flute").unwrap();
/// let level = &mm_quest::sight_levels().unwrap()[0];
/// let xml = mm_core::practice::exercise(level, &flute, 7).unwrap();
/// assert!(xml.contains("Flute"));
/// ```
pub fn exercise(
    level: &SightLevel,
    instrument: &Instrument,
    seed: u64,
) -> Result<String, PracticeError> {
    let made = sight_reading(level, instrument, seed).ok_or(PracticeError::NoExercise)?;
    let score = Score::from_musicxml(&made.to_musicxml())?;
    let sounds = mm_transpose::sounds(instrument);
    let score = score.set_instrument(0, Some(&instrument.name), sounds, None)?;
    Ok(score.to_musicxml())
}

/// The single line of a part: the highest note where some start together.
fn line(all: &Playback, part: usize) -> Vec<PlayedNote> {
    let mut out: Vec<PlayedNote> = Vec::new();
    for n in all.notes.iter().filter(|n| n.part == part) {
        match out.last_mut() {
            Some(last) if n.start - last.start < 0.001 => {
                if n.key > last.key {
                    *last = n.clone();
                }
            }
            _ => out.push(n.clone()),
        }
    }
    out
}

/// What to do before recording: a count-in of one bar without the music, how
/// long it takes, and how long the whole part takes, in seconds.
///
/// ```
/// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/repeats.musicxml")).unwrap();
/// let (_, count_in, length) = mm_core::practice::count_in(&xml, 48_000).unwrap();
/// assert_eq!((count_in, length), (2.0, 10.0)); // four quarters, five whole notes at 120
/// ```
pub fn count_in(xml: &str, rate: u32) -> Result<(Player, f64, f64), PracticeError> {
    let score = Score::from_musicxml(xml)?;
    let all = playback(&score, 1.0);
    let beats = score
        .parts
        .first()
        .and_then(|p| p.measures.first())
        .and_then(|m| {
            m.items.iter().find_map(|i| match i {
                Item::Time { beats, beat_type } => {
                    Some(beats.parse::<u32>().ok()? * 4 / beat_type.parse::<u32>().ok()?.max(1))
                }
                _ => None,
            })
        })
        .filter(|b| (2..=8).contains(b))
        .unwrap_or(4);
    let options = PlayOptions {
        count_in: beats,
        muted: (0..score.parts.len()).collect(),
        ..Default::default()
    };
    let (player, _) = prepare(&all, &options, rate);
    Ok((player, f64::from(beats) * all.quarter, all.length))
}

/// Compare a mono recording with one part of a score. Any start, speed and
/// tuning of the player is fine.
///
/// ```
/// let violin = mm_theory::instruments().unwrap().into_iter().find(|i| i.name == "Violin").unwrap();
/// let level = &mm_quest::sight_levels().unwrap()[0];
/// let xml = mm_core::practice::exercise(level, &violin, 7).unwrap();
/// assert!(mm_core::practice::check(&xml, 0, &[0.0; 48_000], 48_000).is_err()); // silence
/// ```
pub fn check(
    xml: &str,
    part: usize,
    samples: &[f32],
    rate: u32,
) -> Result<(Vec<Checked>, Report), PracticeError> {
    let score = Score::from_musicxml(xml)?;
    let notes = line(&playback(&score, 1.0), part);
    let (Some(low), Some(high)) = (
        notes.iter().map(|n| n.key).min(),
        notes.iter().map(|n| n.key).max(),
    ) else {
        return Err(PracticeError::NoNotes);
    };
    // Room for wrong notes.
    let hz = |key: f64| midi_to_hz_with(key, 440.0);
    let heard = mm_dsp::heard_notes(
        samples,
        rate,
        hz(f64::from(low) - 7.0),
        hz(f64::from(high) + 7.0).min(crate::listen::MAX_HZ),
    )?;
    if heard.is_empty() {
        return Err(PracticeError::Silence);
    }
    let heard: Vec<Heard> = heard
        .iter()
        .map(|h| Heard {
            start: h.start,
            midi: h.midi,
            cents: h.cents,
        })
        .collect();
    let report = compare(&notes, &heard);
    let checked = notes
        .iter()
        .zip(&report.verdicts)
        .filter_map(|(n, v)| checked(&score, n, *v))
        .collect();
    Ok((checked, report))
}

fn checked(score: &Score, played: &PlayedNote, verdict: Verdict) -> Option<Checked> {
    let at = played.at;
    let measure = score.parts.get(at.part)?.measures.get(at.measure)?;
    let note = measure
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Note(n) => Some(n),
            _ => None,
        })
        .nth(at.note)?;
    let p = note.pitch.as_ref()?;
    let sign = match p.alter.round() as i32 {
        2 => "x",
        1 => "#",
        -1 => "b",
        -2 => "bb",
        _ => "",
    };
    let name = format!("{}{sign}{}", p.step, p.octave);
    let heard = match verdict {
        Verdict::Wrong(midi) => {
            // The same distance from sounding to written as the right note.
            let written = name.parse::<Pitch>().ok()?.midi();
            let shift = written - i32::from(played.key);
            let other = u8::try_from(i32::from(midi) + shift).ok()?;
            Some(Pitch::from_midi(other, p.alter < 0.0).to_string())
        }
        _ => None,
    };
    Some(Checked {
        at,
        bar: measure.number.clone(),
        name,
        verdict,
        heard,
    })
}
