//! Fingering charts from `content/fingerings.toml` (T4.3).

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::{Instrument, InstrumentError, Pitch};

const BUILT_IN: &str = include_str!("../../../content/fingerings.toml");

/// How to play one note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fingering {
    /// Woodwind keys for the left and the right hand, as in the content file.
    Keys {
        /// Left hand.
        left: Vec<String>,
        /// Right hand.
        right: Vec<String>,
    },
    /// Valves or slide position, like "1 2".
    Brass(String),
    /// Every place on the strings, nearest to the open string first.
    Strings(Vec<Spot>),
}

/// A place on a string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spot {
    /// String number; 1 is the last in the instrument's tuning notes.
    pub string: usize,
    /// The open string.
    pub open: Pitch,
    /// Half steps above the open string (the fret on a guitar).
    pub half_steps: u8,
    /// First-position finger, if it is there and the instrument has no frets.
    pub finger: Option<String>,
}

/// All fingerings of an instrument.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chart {
    /// What the signs mean.
    pub legend: String,
    /// What to be careful about, if anything.
    pub caution: Option<String>,
    /// Whether places on strings are frets.
    pub frets: bool,
    /// Sounding MIDI number and fingering, low to high, for the whole range.
    pub notes: Vec<(i32, Fingering)>,
}

impl Chart {
    /// How to play a sounding MIDI note, if it is in the instrument's range.
    ///
    /// ```
    /// use mm_theory::{Fingering, fingering_chart, instruments};
    /// let all = instruments().unwrap();
    /// let trumpet = all.iter().find(|i| i.name == "Trumpet in Bb").unwrap();
    /// let chart = fingering_chart(trumpet).unwrap().unwrap();
    /// // Written D4 sounds C4 (60).
    /// assert_eq!(chart.at(60), Some(&Fingering::Brass("1 3".into())));
    /// assert_eq!(chart.at(20), None);
    /// ```
    pub fn at(&self, sounding: i32) -> Option<&Fingering> {
        self.notes
            .iter()
            .find(|(n, _)| *n == sounding)
            .map(|(_, f)| f)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    woodwind: Vec<Woodwind>,
    brass: Vec<Brass>,
    strings: Vec<Strings>,
    caution: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Woodwind {
    instruments: Vec<String>,
    legend: String,
    notes: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Brass {
    instruments: Vec<String>,
    legend: String,
    open: Vec<String>,
    steps: Vec<String>,
    #[serde(default)]
    thumb_open: Vec<String>,
    thumb_from: Option<String>,
    #[serde(default)]
    other: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Strings {
    instruments: Vec<String>,
    legend: String,
    #[serde(default)]
    fingers: Vec<String>,
    frets: Option<u8>,
}

/// The built-in chart for an instrument. `None` for instruments that have no
/// fingering to show (piano, harp, percussion, voices).
///
/// ```
/// let all = mm_theory::instruments().unwrap();
/// let piano = all.iter().find(|i| i.name == "Piano").unwrap();
/// assert_eq!(mm_theory::fingering_chart(piano).unwrap(), None);
/// ```
pub fn fingering_chart(instrument: &Instrument) -> Result<Option<Chart>, InstrumentError> {
    chart(BUILT_IN, instrument)
}

fn chart(text: &str, instrument: &Instrument) -> Result<Option<Chart>, InstrumentError> {
    let file: File = toml::from_str(text).map_err(|e| InstrumentError::Toml(e.to_string()))?;
    let mine = |names: &[String]| names.contains(&instrument.name);
    let bad = |problem: String| InstrumentError::Entry {
        instrument: instrument.name.clone(),
        problem,
    };
    // Written minus sounding, in half steps.
    let shift = instrument
        .written(instrument.lowest)
        .map_or(0, |w| w.midi() - instrument.lowest.midi());
    let fill = |find: &dyn Fn(i32) -> Option<Fingering>| {
        (instrument.lowest.midi()..=instrument.highest.midi())
            .map(|n| {
                let f = find(n).ok_or_else(|| bad(format!("no fingering for MIDI note {n}")))?;
                Ok((n, f))
            })
            .collect::<Result<Vec<_>, InstrumentError>>()
    };
    let (legend, frets, notes) =
        if let Some(w) = file.woodwind.iter().find(|w| mine(&w.instruments)) {
            let table = entries(&w.notes).map_err(bad)?;
            let find = |n: i32| {
                let (left, right) = table.get(&(n + shift))?.split_once('|')?;
                let words = |s: &str| s.split_whitespace().map(String::from).collect();
                Some(Fingering::Keys {
                    left: words(left),
                    right: words(right),
                })
            };
            (&w.legend, false, fill(&find)?)
        } else if let Some(b) = file.brass.iter().find(|b| mine(&b.instruments)) {
            let open = keys(&b.open).map_err(bad)?;
            let thumb = keys(&b.thumb_open).map_err(bad)?;
            let from = match &b.thumb_from {
                Some(n) => key(n).map_err(bad)?,
                None => i32::MAX,
            };
            let other = entries(&b.other).map_err(bad)?;
            let find = |n: i32| {
                let written = n + shift;
                if let Some(o) = other.get(&written) {
                    return Some(Fingering::Brass(o.clone()));
                }
                let with_thumb = written >= from;
                let list = if with_thumb { &thumb } else { &open };
                let down = list.iter().map(|o| o - written).filter(|d| *d >= 0).min()?;
                let step = b.steps.get(usize::try_from(down).ok()?)?;
                Some(Fingering::Brass(if with_thumb {
                    format!("T {step}")
                } else {
                    step.clone()
                }))
            };
            (&b.legend, false, fill(&find)?)
        } else if let Some(s) = file.strings.iter().find(|s| mine(&s.instruments)) {
            let find = |n: i32| {
                let spots = spots(instrument, s, n);
                (!spots.is_empty()).then_some(Fingering::Strings(spots))
            };
            (&s.legend, s.frets.is_some(), fill(&find)?)
        } else {
            return Ok(None);
        };
    Ok(Some(Chart {
        legend: legend.clone(),
        caution: file.caution.get(&instrument.name).cloned(),
        frets,
        notes,
    }))
}

fn spots(instrument: &Instrument, s: &Strings, sounding: i32) -> Vec<Spot> {
    let strings = instrument.tuning_notes.len();
    let mut spots: Vec<Spot> = instrument
        .tuning_notes
        .iter()
        .enumerate()
        .filter_map(|(i, open)| {
            let half_steps = u8::try_from(sounding - open.midi()).ok()?;
            let finger = s.fingers.get(usize::from(half_steps)).cloned();
            // Without frets: first position, or the highest string going up.
            let there = match s.frets {
                Some(frets) => half_steps <= frets,
                None => finger.is_some() || i + 1 == strings,
            };
            there.then_some(Spot {
                string: strings - i,
                open: *open,
                half_steps,
                finger,
            })
        })
        .collect();
    spots.sort_by_key(|s| s.half_steps);
    spots
}

fn key(name: &str) -> Result<i32, String> {
    name.parse::<Pitch>()
        .map(Pitch::midi)
        .map_err(|_| format!("bad note {name:?}"))
}

fn keys(names: &[String]) -> Result<Vec<i32>, String> {
    names.iter().map(|n| key(n)).collect()
}

/// "C4 = 1 2" lines by MIDI number; the same note twice is a mistake.
fn entries(lines: &[String]) -> Result<BTreeMap<i32, String>, String> {
    let mut map = BTreeMap::new();
    for line in lines {
        let (note, how) = line
            .split_once('=')
            .ok_or_else(|| format!("no \"=\" in {line:?}"))?;
        if map
            .insert(key(note.trim())?, how.trim().to_string())
            .is_some()
        {
            return Err(format!("{} is there twice", note.trim()));
        }
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mistakes_in_the_file_are_reported() {
        let all = crate::instruments().unwrap();
        let flute = all.iter().find(|i| i.name == "Flute").unwrap();
        let try_with = |from: &str, to: &str| chart(&BUILT_IN.replace(from, to), flute);
        assert!(try_with("\"A6 = T 2 | 1 Eb\", ", "").is_err(), "a hole");
        assert!(try_with("\"A6 = T 2", "\"Bb6 = T 2").is_err(), "twice");
        assert!(try_with("\"A6 = T 2", "\"H6 = T 2").is_err(), "bad note");
        assert!(try_with("\"A6 = T 2", "\"A6 T 2").is_err(), "no =");
        assert!(try_with("[[brass]]", "[[brasss]]").is_err(), "bad table");
    }
}
