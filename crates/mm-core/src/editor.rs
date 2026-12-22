//! The score editor (T3.2): changes with undo, and hearing one note.

pub use mm_score::{Command, History, Item, Note, NoteRef, Score, sounding_key};

use crate::{Event, Player};
use mm_synth::Timbre;

/// How long a changed note sounds, in seconds.
const NOTE_SECONDS: f64 = 0.5;

/// Dynamic marks to choose from.
pub const DYNAMICS: [&str; 8] = ["pp", "p", "mp", "mf", "f", "ff", "sf", "fp"];

/// One note of the score, if it is there.
///
/// ```
/// use mm_core::editor::{Score, note};
/// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/repeats.musicxml")).unwrap();
/// let score = Score::from_musicxml(&xml).unwrap();
/// assert_eq!(note(&score, "mm-0-0-0".parse().unwrap()).unwrap().pitch.as_ref().unwrap().step, 'C');
/// ```
pub fn note(score: &Score, at: NoteRef) -> Option<&Note> {
    score
        .parts
        .get(at.part)?
        .measures
        .get(at.measure)?
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Note(n) => Some(n),
            _ => None,
        })
        .nth(at.note)
}

/// The dynamic mark written right at a note, or "".
///
/// ```
/// use mm_core::editor::{Command, Score, dynamic};
/// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/repeats.musicxml")).unwrap();
/// let at = "mm-0-1-0".parse().unwrap();
/// let score = Score::from_musicxml(&xml).unwrap().apply(&Command::Dynamic(at, "mf".into())).unwrap();
/// assert_eq!(dynamic(&score, at), "mf");
/// ```
pub fn dynamic(score: &Score, at: NoteRef) -> &str {
    let measure = score
        .parts
        .get(at.part)
        .and_then(|p| p.measures.get(at.measure));
    let (mut mark, mut seen) = ("", 0);
    for item in measure.iter().flat_map(|m| &m.items) {
        match item {
            Item::Dynamics(d) => mark = d,
            Item::Note(_) if seen == at.note => return mark,
            Item::Note(_) => {
                seen += 1;
                mark = "";
            }
            _ => {}
        }
    }
    ""
}

/// What is in force in a bar of the first part.
#[derive(Debug, Clone, PartialEq)]
pub struct BarSigns {
    /// Sharps (+) or flats (-).
    pub fifths: i8,
    /// Time signature like "3/4", or "" if there is none.
    pub time: String,
    /// Quarter notes a minute, if written.
    pub tempo: Option<f64>,
}

/// Key, time and tempo in force in a measure (from 0) of the first part.
///
/// ```
/// use mm_core::editor::{Command, Score, bar_signs};
/// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/repeats.musicxml")).unwrap();
/// let score = Score::from_musicxml(&xml).unwrap();
/// let score = score.apply(&Command::Key { measure: 1, fifths: 2 }).unwrap();
/// assert_eq!((bar_signs(&score, 0).fifths, bar_signs(&score, 1).fifths), (0, 2));
/// ```
pub fn bar_signs(score: &Score, measure: usize) -> BarSigns {
    let mut signs = BarSigns {
        fifths: 0,
        time: String::new(),
        tempo: None,
    };
    let measures = score.parts.first().map_or(&[][..], |p| &p.measures);
    for item in measures.iter().take(measure + 1).flat_map(|m| &m.items) {
        match item {
            Item::Key { fifths, .. } => signs.fifths = *fifths,
            Item::Time { beats, beat_type } => signs.time = format!("{beats}/{beat_type}"),
            Item::Tempo(bpm) => signs.tempo = Some(*bpm),
            _ => {}
        }
    }
    signs
}

/// The command for a time signature typed like "3/4", if it can be read.
///
/// ```
/// use mm_core::editor::{Command, time_command};
/// assert_eq!(time_command(2, "6 / 8"), Some(Command::Time { measure: 2, beats: 6, beat_type: 8 }));
/// assert_eq!(time_command(2, "waltz"), None);
/// ```
pub fn time_command(measure: usize, text: &str) -> Option<Command> {
    let (beats, beat_type) = text.split_once('/')?;
    Some(Command::Time {
        measure,
        beats: beats.trim().parse().ok()?,
        beat_type: beat_type.trim().parse().ok()?,
    })
}

/// A player for just this note, so a change can be heard.
///
/// ```
/// use mm_core::editor::{Score, hear};
/// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/repeats.musicxml")).unwrap();
/// let score = Score::from_musicxml(&xml).unwrap();
/// assert!(hear(&score, "mm-0-0-0".parse().unwrap(), 48_000).is_some());
/// assert!(hear(&score, "mm-0-0-9".parse().unwrap(), 48_000).is_none());
/// ```
pub fn hear(score: &Score, at: NoteRef, rate: u32) -> Option<Player> {
    let event = Event {
        key: mm_score::sounding_key(score, at)?,
        start: 0,
        end: (NOTE_SECONDS * f64::from(rate)) as u64,
    };
    Some(Player::new(f64::from(rate), vec![event], Timbre::Organ, 1))
}
