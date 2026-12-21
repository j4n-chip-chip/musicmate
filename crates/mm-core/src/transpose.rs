//! Transposing a library score (T2.7) and marking notes that are too low
//! or too high for the instrument a part is named after.

use crate::journal::Time;
use crate::library::{self, Entry, LibraryError};
use mm_score::{Error, Score};
use mm_store::Store;
use mm_theory::{Instrument, Interval, Quality, instruments};
use mm_transpose::Change;
use std::path::Path;

/// Key signatures from 7 flats to 7 sharps, as major and minor.
const KEYS: [&str; 15] = [
    "Cb major / Ab minor",
    "Gb major / Eb minor",
    "Db major / Bb minor",
    "Ab major / F minor",
    "Eb major / C minor",
    "Bb major / G minor",
    "F major / D minor",
    "C major / A minor",
    "G major / E minor",
    "D major / B minor",
    "A major / F# minor",
    "E major / C# minor",
    "B major / G# minor",
    "F# major / D# minor",
    "C# major / A# minor",
];
/// Intervals to choose from.
const INTERVALS: [(&str, Quality, u8); 12] = [
    ("Minor 2nd", Quality::Minor, 2),
    ("Major 2nd", Quality::Major, 2),
    ("Minor 3rd", Quality::Minor, 3),
    ("Major 3rd", Quality::Major, 3),
    ("Perfect 4th", Quality::Perfect, 4),
    ("Augmented 4th", Quality::Augmented, 4),
    ("Perfect 5th", Quality::Perfect, 5),
    ("Minor 6th", Quality::Minor, 6),
    ("Major 6th", Quality::Major, 6),
    ("Minor 7th", Quality::Minor, 7),
    ("Major 7th", Quality::Major, 7),
    ("Octave", Quality::Perfect, 8),
];

/// What to do. Numbers are places in the menus below.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    /// Write for an instrument from [`instrument_names`].
    Instrument(usize),
    /// Move to a key from [`key_names`].
    Key(usize),
    /// Move by half steps, for a singer.
    HalfSteps(i32),
    /// Move by an interval from [`interval_names`], up or down.
    Interval(usize, bool),
    /// Write every part as it sounds.
    Concert,
}

/// Names for the instrument menu.
///
/// ```
/// assert!(mm_core::transpose::instrument_names().contains(&"Horn in F".to_string()));
/// ```
pub fn instrument_names() -> Vec<String> {
    let all = instruments().unwrap_or_default();
    all.into_iter().map(|i| i.name).collect()
}

/// Names for the key menu.
///
/// ```
/// assert_eq!(mm_core::transpose::key_names()[7], "C major / A minor");
/// ```
pub fn key_names() -> &'static [&'static str] {
    &KEYS
}

/// Names for the interval menu.
///
/// ```
/// assert_eq!(mm_core::transpose::interval_names()[1], "Major 2nd");
/// ```
pub fn interval_names() -> Vec<&'static str> {
    INTERVALS.iter().map(|i| i.0).collect()
}

/// Names of the parts in a score.
///
/// ```
/// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/multi-part.musicxml")).unwrap();
/// assert_eq!(mm_core::transpose::part_names(&xml), ["Flute", "Bassoon"]);
/// ```
pub fn part_names(xml: &str) -> Vec<String> {
    let parts = Score::from_musicxml(xml).map(|s| s.parts);
    parts
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.name)
        .collect()
}

/// The transposed score, and a short name for what was done. `part` is one
/// part, or `None` for all. Drum parts stay as they are.
///
/// ```
/// use mm_core::transpose::{Goal, apply};
/// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/repeats.musicxml")).unwrap();
/// let (moved, name) = apply(&xml, None, Goal::HalfSteps(2), 0).unwrap();
/// assert!(moved.contains("<fifths>2</fifths>"));
/// assert_eq!(name, "+2 half steps");
/// ```
pub fn apply(
    xml: &str,
    part: Option<usize>,
    goal: Goal,
    octaves: i32,
) -> Result<(String, String), Error> {
    let score = Score::from_musicxml(xml)?;
    let parts: Vec<usize> = part.map_or_else(|| (0..score.parts.len()).collect(), |p| vec![p]);
    let unknown = || Error::Bad("not in the menu".into());
    let by = |change| mm_transpose::transpose(&score, &parts, change, octaves);
    let (done, name) = match goal {
        Goal::Instrument(i) => {
            let all = instruments().map_err(|e| Error::Bad(e.to_string()))?;
            let instrument = all.get(i).ok_or_else(unknown)?;
            let mut out = score.clone();
            for &p in &parts {
                out = mm_transpose::for_instrument(&out, p, instrument, octaves)?;
            }
            (out, instrument.name.clone())
        }
        Goal::Key(i) => {
            let name = *KEYS.get(i).ok_or_else(unknown)?;
            (by(Change::ToKey(i as i32 - 7))?, name.to_string())
        }
        Goal::HalfSteps(n) => (by(Change::HalfSteps(n))?, format!("{n:+} half steps")),
        Goal::Interval(i, up) => {
            let (name, quality, number) = INTERVALS.get(i).copied().ok_or_else(unknown)?;
            let interval = Interval::new(quality, number).ok_or_else(unknown)?;
            let way = if up { "up" } else { "down" };
            (
                by(Change::By(mm_transpose::interval(interval, up)))?,
                format!("{name} {way}"),
            )
        }
        Goal::Concert => (
            mm_transpose::concert_pitch(&score)?,
            "concert pitch".to_string(),
        ),
    };
    Ok((done.to_musicxml(), name))
}

/// Add a transposed score to the library next to the original, in the
/// same folder. Gives its new title.
///
/// ```
/// use mm_core::{library, transpose};
/// # let dir = std::env::temp_dir().join(format!("mm-transpose-doc-{}", std::process::id()));
/// let store = mm_store::Store::open(&dir.join("doc.db")).unwrap();
/// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/repeats.musicxml")).unwrap();
/// let (_, e) = library::import(&store, &dir, "a.musicxml", xml.as_bytes()).unwrap();
/// let title = transpose::save_copy(&store, &dir, &e, &xml, "+2 half steps").unwrap();
/// assert_eq!(title, "Repeats and endings (+2 half steps)");
/// assert_eq!(library::load_entries(&store).unwrap().len(), 2);
/// # drop(store);
/// # std::fs::remove_dir_all(dir).unwrap();
/// ```
pub fn save_copy(
    store: &Store,
    dir: &Path,
    original: &Entry,
    xml: &str,
    name: &str,
) -> Result<String, LibraryError> {
    let (id, new) = library::import(store, dir, "copy.musicxml", xml.as_bytes())?;
    let entry = Entry {
        title: format!("{} ({name})", original.title),
        composer: original.composer.clone(),
        folder: original.folder.clone(),
        tags: original.tags.clone(),
        kept: original.kept.clone(),
        added: Time::now(),
        ..new
    };
    library::save_entry(store, &id, &entry)?;
    Ok(entry.title)
}

/// Notes that are too low or too high, for one part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unplayable {
    /// The instrument.
    pub instrument: String,
    /// Note ids, as in the drawn score.
    pub notes: Vec<String>,
}

/// Check every part whose name is a known instrument.
///
/// ```
/// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/repeats.musicxml")).unwrap();
/// assert!(mm_core::transpose::unplayable(&xml).is_empty()); // a violin can play it
/// let low = mm_core::transpose::apply(&xml, None, mm_core::transpose::Goal::HalfSteps(0), -2).unwrap().0;
/// assert_eq!(mm_core::transpose::unplayable(&low)[0].notes.len(), 4);
/// ```
pub fn unplayable(xml: &str) -> Vec<Unplayable> {
    let (Ok(score), Ok(all)) = (Score::from_musicxml(xml), instruments()) else {
        return Vec::new();
    };
    let known = |name: &str| -> Option<&Instrument> {
        all.iter()
            .find(|i| i.name.eq_ignore_ascii_case(name.trim()))
    };
    score
        .parts
        .iter()
        .enumerate()
        .filter_map(|(p, part)| {
            let i = known(&part.name)?;
            let notes = mm_transpose::out_of_range(&score, p, i);
            (!notes.is_empty()).then(|| Unplayable {
                instrument: i.name.clone(),
                notes: notes.iter().map(ToString::to_string).collect(),
            })
        })
        .collect()
}
