//! Chord and scale dictionary (T4.7), from `content/dictionary.toml`.

use serde::Deserialize;

use crate::{Interval, Pitch, Quality};

const BUILT_IN: &str = include_str!("../../../content/dictionary.toml");

/// A kind of scale or chord.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// Like "Dorian" or "Minor seventh (m7)".
    pub name: String,
    /// Its notes compared with the major scale, like "1 b3 5 b7".
    pub steps: String,
}

/// All scales and chords.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dictionary {
    /// Scales, going up from the root to the root.
    #[serde(rename = "scale")]
    pub scales: Vec<Entry>,
    /// Chords, from the root up.
    #[serde(rename = "chord")]
    pub chords: Vec<Entry>,
}

/// "b7" is a minor seventh, "#4" an augmented fourth.
fn interval(step: &str) -> Option<Interval> {
    let digits = step.trim_start_matches(['b', '#']);
    let number: u8 = digits.parse().ok()?;
    let signs = &step[..step.len() - digits.len()];
    let perfect = Interval::new(Quality::Perfect, number).is_some();
    let quality = match (signs, perfect) {
        ("", true) => Quality::Perfect,
        ("", false) => Quality::Major,
        ("b", false) => Quality::Minor,
        ("b", true) | ("bb", false) => Quality::Diminished,
        ("#", _) => Quality::Augmented,
        _ => return None,
    };
    Interval::new(quality, number)
}

impl Entry {
    /// The notes from `root` up, correctly spelled. `None` if a note would
    /// need a triple sharp or flat.
    ///
    /// ```
    /// let blues = mm_theory::Entry { name: "Blues".into(), steps: "1 b3 4 b5 5 b7 8".into() };
    /// let names: Vec<String> = blues.notes("A4".parse().unwrap()).unwrap().iter().map(|p| p.to_string()).collect();
    /// assert_eq!(names, ["A4", "C5", "D5", "Eb5", "E5", "G5", "A5"]);
    /// ```
    pub fn notes(&self, root: Pitch) -> Option<Vec<Pitch>> {
        self.steps
            .split_whitespace()
            .map(|s| root.up(interval(s)?))
            .collect()
    }
}

/// The built-in dictionary. Empty if the file is broken (a test makes sure
/// it is not).
///
/// ```
/// assert_eq!(mm_theory::dictionary().chords[0].steps, "1 3 5");
/// ```
pub fn dictionary() -> Dictionary {
    toml::from_str(BUILT_IN).unwrap_or_default()
}
