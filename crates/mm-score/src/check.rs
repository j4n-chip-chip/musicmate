//! Checks on a scanned score (T2.3): bars whose notes don't add up to the
//! time signature, so the review screen can mark them as likely wrong.

use std::collections::BTreeMap;

use crate::Score;
use crate::model::{Fraction, Item};

/// A bar whose notes don't fill it exactly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarProblem {
    /// Part, from 0.
    pub part: usize,
    /// Measure, from 0 (its place in the part, not its printed number).
    pub measure: usize,
    /// The voice that does not add up.
    pub voice: String,
    /// Its notes' total length, as a fraction of a whole note.
    pub found: Fraction,
    /// What the time signature asks for.
    pub expected: Fraction,
}

fn add(a: Fraction, b: Fraction) -> Fraction {
    Fraction::new(a.num * b.den + b.num * a.den, a.den * b.den)
}

fn less(a: Fraction, b: Fraction) -> bool {
    u128::from(a.num) * u128::from(b.den) < u128::from(b.num) * u128::from(a.den)
}

/// Length of a bar in this time signature, e.g. "2+3" over "8" is 5/8.
fn bar_length(beats: &str, beat_type: &str) -> Option<Fraction> {
    let top: u64 = beats
        .split('+')
        .map(|b| b.trim().parse::<u64>().ok())
        .sum::<Option<u64>>()?;
    let bottom: u64 = beat_type.trim().parse().ok()?;
    (top > 0 && bottom > 0).then(|| Fraction::new(top, bottom))
}

/// Every bar where some voice's notes and rests don't add up to the time
/// signature. Grace notes and the extra notes of a chord don't count. A pickup
/// (`implicit`) bar may be shorter, never longer. Bars before any time
/// signature, or with a time signature we can't read, are not checked.
///
/// ```
/// let xml = r#"<score-partwise><part-list><score-part id="P1"/></part-list>
///   <part id="P1"><measure number="1"><attributes><divisions>1</divisions>
///   <time><beats>4</beats><beat-type>4</beat-type></time></attributes>
///   <note><pitch><step>C</step><octave>4</octave></pitch><duration>3</duration></note>
///   </measure></part></score-partwise>"#;
/// let score = mm_score::Score::from_musicxml(xml).unwrap();
/// let problems = mm_score::bar_problems(&score);
/// assert_eq!(problems.len(), 1);
/// assert_eq!(problems[0].found, mm_score::Fraction::new(3, 4));
/// ```
pub fn bar_problems(score: &Score) -> Vec<BarProblem> {
    let mut out = Vec::new();
    for (p, part) in score.parts.iter().enumerate() {
        let mut expected = None;
        for (m, measure) in part.measures.iter().enumerate() {
            let mut voices: BTreeMap<String, Fraction> = BTreeMap::new();
            for item in &measure.items {
                match item {
                    Item::Time { beats, beat_type } => expected = bar_length(beats, beat_type),
                    Item::Note(n) if !n.grace && !n.chord => {
                        let total = voices.entry(n.voice.clone()).or_insert(Fraction::new(0, 1));
                        *total = add(*total, n.duration);
                    }
                    Item::Forward { duration, voice } => {
                        let total = voices.entry(voice.clone()).or_insert(Fraction::new(0, 1));
                        *total = add(*total, *duration);
                    }
                    _ => {}
                }
            }
            let Some(want) = expected else { continue };
            for (voice, found) in voices {
                let short_pickup = measure.implicit && less(found, want);
                if found != want && !short_pickup {
                    out.push(BarProblem {
                        part: p,
                        measure: m,
                        voice,
                        found,
                        expected: want,
                    });
                }
            }
        }
    }
    out
}
