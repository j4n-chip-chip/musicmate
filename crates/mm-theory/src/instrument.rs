//! Instrument presets from `content/instruments.toml`.

use serde::Deserialize;

use crate::key::Clef;
use crate::pitch::{Interval, Pitch, Quality};

/// The built-in presets file, checked by the owner.
const BUILT_IN: &str = include_str!("../../../content/instruments.toml");

/// A problem in an instruments file.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum InstrumentError {
    #[error("instruments file is not valid TOML: {0}")]
    Toml(String),
    #[error("{instrument}: {problem}")]
    Entry { instrument: String, problem: String },
}

/// How the sound differs from the written note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transposition {
    /// `true` if the instrument sounds higher than written.
    pub up: bool,
    pub interval: Interval,
}

/// One timpani drum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drum {
    pub inches: u8,
    pub lowest: Pitch,
    pub highest: Pitch,
}

/// An instrument preset. All pitches are concert (sounding) pitch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instrument {
    pub name: String,
    pub transposition: Transposition,
    pub clefs: Vec<Clef>,
    pub lowest: Pitch,
    pub highest: Pitch,
    pub tuning_notes: Vec<Pitch>,
    pub timpani: Vec<Drum>,
}

impl Instrument {
    /// The written note for a sounding (concert) note.
    ///
    /// ```
    /// use mm_theory::{instruments, Pitch, Step};
    /// let all = instruments().unwrap();
    /// let clarinet = all.iter().find(|i| i.name == "Clarinet in Bb").unwrap();
    /// let concert_b_flat = Pitch::new(Step::B, -1, 3).unwrap();
    /// assert_eq!(clarinet.written(concert_b_flat).unwrap().to_string(), "C4");
    /// ```
    pub fn written(&self, sounding: Pitch) -> Option<Pitch> {
        let t = self.transposition;
        if t.up {
            sounding.down(t.interval)
        } else {
            sounding.up(t.interval)
        }
    }

    /// The sounding (concert) note for a written note.
    pub fn sounding(&self, written: Pitch) -> Option<Pitch> {
        let t = self.transposition;
        if t.up {
            written.up(t.interval)
        } else {
            written.down(t.interval)
        }
    }

    /// Lowest and highest written note.
    pub fn written_range(&self) -> Option<(Pitch, Pitch)> {
        Some((self.written(self.lowest)?, self.written(self.highest)?))
    }
}

/// The built-in instrument presets.
pub fn instruments() -> Result<Vec<Instrument>, InstrumentError> {
    parse_instruments(BUILT_IN)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    instrument: Vec<RawInstrument>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawInstrument {
    name: String,
    sounds: String,
    clefs: Vec<String>,
    lowest: String,
    highest: String,
    tuning_notes: Vec<String>,
    #[serde(default)]
    timpani: Vec<RawDrum>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDrum {
    inches: u8,
    lowest: String,
    highest: String,
}

/// Read instrument presets from TOML text, checking every entry.
pub fn parse_instruments(text: &str) -> Result<Vec<Instrument>, InstrumentError> {
    let file: File = toml::from_str(text).map_err(|e| InstrumentError::Toml(e.to_string()))?;
    file.instrument.into_iter().map(check).collect()
}

fn check(raw: RawInstrument) -> Result<Instrument, InstrumentError> {
    let bad = |problem: String| InstrumentError::Entry {
        instrument: raw.name.clone(),
        problem,
    };
    let note = |s: &str| {
        s.parse::<Pitch>()
            .map_err(|_| bad(format!("bad note {s:?}")))
    };
    let transposition =
        transposition(&raw.sounds).ok_or_else(|| bad(format!("bad sounds {:?}", raw.sounds)))?;
    let clefs = raw
        .clefs
        .iter()
        .map(|c| clef(c).ok_or_else(|| bad(format!("bad clef {c:?}"))))
        .collect::<Result<Vec<_>, _>>()?;
    let lowest = note(&raw.lowest)?;
    let highest = note(&raw.highest)?;
    let in_range = |p: Pitch| (lowest.midi()..=highest.midi()).contains(&p.midi());
    if clefs.is_empty() || !in_range(highest) {
        return Err(bad(
            "needs a clef, and lowest must not be above highest".into()
        ));
    }
    let tuning_notes = raw
        .tuning_notes
        .iter()
        .map(|s| note(s))
        .collect::<Result<Vec<_>, _>>()?;
    let mut timpani = Vec::new();
    for d in &raw.timpani {
        timpani.push(Drum {
            inches: d.inches,
            lowest: note(&d.lowest)?,
            highest: note(&d.highest)?,
        });
    }
    let outside = tuning_notes
        .iter()
        .chain(timpani.iter().flat_map(|d| [&d.lowest, &d.highest]))
        .find(|p| !in_range(**p));
    if let Some(p) = outside {
        return Err(bad(format!("{p} is outside {lowest}..{highest}")));
    }
    let instrument = Instrument {
        name: raw.name.clone(),
        transposition,
        clefs,
        lowest,
        highest,
        tuning_notes,
        timpani,
    };
    if instrument.written_range().is_none() {
        return Err(bad("written range needs a triple sharp or flat".into()));
    }
    Ok(instrument)
}

/// `"as written"`, or `"down"`/`"up"` plus an interval like `M2`, `m3`, `P15`.
fn transposition(text: &str) -> Option<Transposition> {
    if text == "as written" {
        return Some(Transposition {
            up: false,
            interval: Interval::new(Quality::Perfect, 1)?,
        });
    }
    let (direction, interval) = text.split_once(' ')?;
    let up = match direction {
        "up" => true,
        "down" => false,
        _ => return None,
    };
    let mut chars = interval.chars();
    let quality = match chars.next()? {
        'P' => Quality::Perfect,
        'M' => Quality::Major,
        'm' => Quality::Minor,
        'A' => Quality::Augmented,
        'd' => Quality::Diminished,
        _ => return None,
    };
    let number: u8 = chars.as_str().parse().ok()?;
    Some(Transposition {
        up,
        interval: Interval::new(quality, number)?,
    })
}

fn clef(text: &str) -> Option<Clef> {
    match text {
        "treble" => Some(Clef::Treble),
        "bass" => Some(Clef::Bass),
        "alto" => Some(Clef::Alto),
        "tenor" => Some(Clef::Tenor),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(entry: &str) -> Result<Vec<Instrument>, InstrumentError> {
        parse_instruments(&format!("[[instrument]]\n{entry}"))
    }

    const GOOD: &str = "name = \"X\"\nclefs = [\"treble\"]\nlowest = \"C4\"\nhighest = \"C5\"\ntuning_notes = [\"A4\"]\n";

    #[test]
    fn transposition_texts() {
        assert_eq!(transposition("up P15").unwrap().interval.semitones(), 24);
        assert!(!transposition("down m3").unwrap().up);
        assert_eq!(transposition("as written").unwrap().interval.semitones(), 0);
        for bad in ["sideways P5", "up X5", "up M5", "up M", "M2"] {
            assert_eq!(transposition(bad), None, "{bad}");
        }
    }

    #[test]
    fn bad_entries_say_what_is_wrong() {
        assert!(one(&format!("sounds = \"as written\"\n{GOOD}")).is_ok());
        let cases = [
            (format!("sounds = \"up Q2\"\n{GOOD}"), "bad sounds"),
            (
                format!(
                    "sounds = \"as written\"\n{}",
                    GOOD.replace("treble", "soprano")
                ),
                "bad clef",
            ),
            (
                format!("sounds = \"as written\"\n{}", GOOD.replace("C5", "H5")),
                "bad note",
            ),
            (
                format!("sounds = \"as written\"\n{}", GOOD.replace("C5", "B3")),
                "lowest must not",
            ),
            (
                format!("sounds = \"as written\"\n{}", GOOD.replace("A4", "A5")),
                "outside",
            ),
            (
                format!(
                    "sounds = \"as written\"\n{}",
                    GOOD.replace("[\"treble\"]", "[]")
                ),
                "needs a clef",
            ),
            (
                format!("sounds = \"down A2\"\n{}", GOOD.replace("C4", "Bx3")),
                "triple",
            ),
        ];
        for (entry, want) in cases {
            let err = one(&entry).unwrap_err().to_string();
            assert!(err.contains(want), "{err} should contain {want}");
        }
        assert!(matches!(
            parse_instruments("nonsense ="),
            Err(InstrumentError::Toml(_))
        ));
        assert!(matches!(
            one(&format!("sounds = \"as written\"\nextra = 1\n{GOOD}")),
            Err(InstrumentError::Toml(_))
        ));
    }
}
