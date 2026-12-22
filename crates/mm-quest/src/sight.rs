//! Sight-reading exercises (T4.4): a new tune each time that fits the
//! instrument, the key and the rules of a level in `content/sight_reading.toml`.

use std::fmt::Write;

use mm_theory::{Clef, Instrument, Pitch, Step};
use serde::Deserialize;

use crate::QuestError;
use crate::question::{Rng, major_key};

/// The rules of a level.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SightLevel {
    /// Name in the menu.
    pub name: String,
    /// Bars.
    pub bars: usize,
    /// Beats in a bar to choose from (quarter notes).
    pub beats: Vec<u8>,
    /// Quarter notes a minute.
    pub bpm: u16,
    /// Most sharps or flats.
    pub signs: i8,
    /// Different notes, next to each other in the scale.
    pub span: usize,
    /// Biggest jump, in steps of the scale.
    pub leap: usize,
    /// Groups of lengths in eighths that start on a beat; below 0 are rests.
    pub rhythms: Vec<Vec<i8>>,
}

/// A generated exercise.
#[derive(Debug, Clone, PartialEq)]
pub struct Exercise {
    /// Sharps (+) or flats (-) of the major key.
    pub fifths: i8,
    /// Beats in a bar.
    pub beats: u8,
    /// Quarter notes a minute.
    pub bpm: u16,
    /// Clef.
    pub clef: Clef,
    /// Bars of written notes (`None` = rest) and their length in eighths.
    pub bars: Vec<Vec<(Option<Pitch>, u8)>>,
}

/// The built-in levels, easiest first.
///
/// ```
/// let levels = mm_quest::sight_levels().unwrap();
/// assert_eq!(levels[0].leap, 1);
/// ```
pub fn sight_levels() -> Result<Vec<SightLevel>, QuestError> {
    parse(include_str!("../../../content/sight_reading.toml"))
}

fn parse(text: &str) -> Result<Vec<SightLevel>, QuestError> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct File {
        level: Vec<SightLevel>,
    }
    let levels = toml::from_str::<File>(text)?.level;
    for l in &levels {
        // A quarter note can fill any beat, so a bar always comes out right.
        let ok = l.bars > 0
            && l.leap > 0
            && l.bpm > 0
            && !l.beats.is_empty()
            && l.beats.iter().all(|b| (1..=8).contains(b))
            && l.rhythms.contains(&vec![2])
            && l.rhythms.iter().flatten().all(|n| *n != 0)
            && l.rhythms.iter().all(|g| size(g).is_multiple_of(2));
        if !ok {
            return Err(QuestError::Bad(format!("sight-reading level {:?}", l.name)));
        }
    }
    Ok(levels)
}

/// Eighths that a group takes.
fn size(group: &[i8]) -> usize {
    group.iter().map(|n| usize::from(n.unsigned_abs())).sum()
}

/// A new exercise for an instrument; the same seed gives the same one.
/// `None` if the instrument can't play a scale on its staff.
///
/// ```
/// let violin = &mm_theory::instruments().unwrap()[0];
/// let level = &mm_quest::sight_levels().unwrap()[0];
/// let exercise = mm_quest::sight_reading(level, violin, 1).unwrap();
/// assert_eq!(exercise.bars.len(), 4);
/// ```
pub fn sight_reading(level: &SightLevel, instrument: &Instrument, seed: u64) -> Option<Exercise> {
    let mut rng = Rng::new(seed);
    let clef = *instrument.clefs.first()?;
    let signs = i64::from(level.signs);
    let fifths = i8::try_from(rng.range(-signs, signs)).ok()?;
    let beats = rng.pick(&level.beats)?;

    let scale = scale(fifths, clef, instrument)?;
    let tonic = major_key(fifths)?.tonic();
    let tonics: Vec<usize> = (0..scale.len())
        .filter(|i| scale[*i].step() == tonic)
        .collect();
    // `span` notes next to each other, with the key note among them.
    let span = level.span.min(scale.len());
    let home = rng.pick(&tonics)?;
    let first = home.saturating_sub(span - 1);
    let last = home.min(scale.len() - span);
    let low = usize::try_from(rng.range(first as i64, last as i64)).ok()?;
    let notes = &scale[low..low + span];
    let homes: Vec<usize> = tonics
        .iter()
        .filter_map(|t| t.checked_sub(low).filter(|t| *t < span))
        .collect();

    let rhythm = rhythm(level, usize::from(beats) * 2, &mut rng)?;
    let mut left = rhythm.iter().flatten().filter(|n| **n > 0).count();
    let mut at = rng.pick(&homes)?;
    let mut bars = Vec::new();
    let mut started = false;
    for lengths in &rhythm {
        let mut bar = Vec::new();
        for n in lengths {
            if *n < 0 {
                bar.push((None, n.unsigned_abs()));
                continue;
            }
            left -= 1;
            if started {
                at = step(at, level.leap, span, &homes, left, &mut rng)?;
            }
            started = true;
            bar.push((Some(notes[at]), n.unsigned_abs()));
        }
        bars.push(bar);
    }
    Some(Exercise {
        fifths,
        beats,
        bpm: level.bpm,
        clef,
        bars,
    })
}

/// A new rhythm of a level, all on one note (T4.7).
///
/// ```
/// let level = &mm_quest::sight_levels().unwrap()[2];
/// let rhythm = mm_quest::rhythm_reading(level, 1).unwrap();
/// assert_eq!(rhythm.bars.len(), 8);
/// ```
pub fn rhythm_reading(level: &SightLevel, seed: u64) -> Option<Exercise> {
    let mut rng = Rng::new(seed);
    let beats = rng.pick(&level.beats)?;
    let note = Pitch::new(Step::B, 0, 4)?;
    let bars = rhythm(level, usize::from(beats) * 2, &mut rng)?
        .into_iter()
        .map(|bar| {
            bar.into_iter()
                .map(|n| ((n > 0).then_some(note), n.unsigned_abs()))
                .collect()
        })
        .collect();
    Some(Exercise {
        fifths: 0,
        beats,
        bpm: level.bpm,
        clef: Clef::Treble,
        bars,
    })
}

/// The next note: not too far, and always near enough to get home in time.
fn step(
    at: usize,
    leap: usize,
    span: usize,
    homes: &[usize],
    left: usize,
    rng: &mut Rng,
) -> Option<usize> {
    let mut list = Vec::new();
    for to in at.saturating_sub(leap)..=(at + leap).min(span - 1) {
        if homes.iter().any(|h| h.abs_diff(to) <= leap * left) {
            // Small steps are more common than jumps; the same note is rare.
            let often = match at.abs_diff(to) {
                0 => 1,
                1 => 4,
                2 => 2,
                _ => 1,
            };
            list.extend(std::iter::repeat_n(to, often));
        }
    }
    rng.pick(&list)
}

/// Lengths for every bar. It starts with a note and ends with one that fills
/// its beat.
fn rhythm(level: &SightLevel, bar: usize, rng: &mut Rng) -> Option<Vec<Vec<i8>>> {
    let mut bars = Vec::new();
    for b in 0..level.bars {
        let mut out: Vec<i8> = Vec::new();
        while size(&out) < bar {
            let room = bar - size(&out);
            let begins = b == 0 && out.is_empty();
            let ends = |g: &[i8]| b + 1 == level.bars && size(g) == room;
            let fits: Vec<&[i8]> = level
                .rhythms
                .iter()
                .map(Vec::as_slice)
                .filter(|g| size(g) <= room)
                .filter(|g| !begins || g.first().is_some_and(|n| *n > 0))
                .filter(|g| !ends(g) || matches!(g, [n] if *n > 0))
                .collect();
            out.extend_from_slice(rng.pick(&fits)?);
        }
        bars.push(out);
    }
    Some(bars)
}

/// The notes of the key from low to high that the instrument has and that
/// need at most one ledger line.
fn scale(fifths: i8, clef: Clef, instrument: &Instrument) -> Option<Vec<Pitch>> {
    let signature = major_key(fifths)?.signature();
    let (lowest, highest) = instrument.written_range()?;
    let bottom = clef.bottom_line();
    let place = |p: Pitch| p.octave() * 7 + p.step() as i8;
    let mut out = Vec::new();
    for octave in 0..9 {
        for s in Step::ALL {
            let alter = signature.iter().find(|x| x.0 == s).map_or(0, |x| x.1);
            let p = Pitch::new(s, alter, octave)?;
            if (-2..=10).contains(&(place(p) - place(bottom)))
                && (lowest.midi()..=highest.midi()).contains(&p.midi())
            {
                out.push(p);
            }
        }
    }
    Some(out)
}

impl Exercise {
    /// Every note (not rests): its bar, its place in the bar with rests
    /// counted, both from 0, and its start in ms.
    ///
    /// ```
    /// let level = &mm_quest::sight_levels().unwrap()[0]; // 60 beats a minute
    /// let starts = mm_quest::rhythm_reading(level, 1).unwrap().starts_ms();
    /// assert_eq!(starts[0], (0, 0, 0.0));
    /// assert_eq!(starts[1].2 % 1000.0, 0.0);
    /// ```
    pub fn starts_ms(&self) -> Vec<(usize, usize, f64)> {
        let lengths: Vec<u8> = self.bars.iter().flatten().map(|n| n.1).collect();
        let places = self
            .bars
            .iter()
            .enumerate()
            .flat_map(|(b, bar)| bar.iter().enumerate().map(move |(n, note)| (b, n, note.0)));
        places
            .zip(crate::onsets_ms(&lengths, f64::from(self.bpm)))
            .filter(|((_, _, pitch), _)| pitch.is_some())
            .map(|((b, n, _), ms)| (b, n, ms))
            .collect()
    }

    /// The exercise as MusicXML, with written notes; the caller adds the
    /// instrument.
    ///
    /// ```
    /// let violin = &mm_theory::instruments().unwrap()[0];
    /// let level = &mm_quest::sight_levels().unwrap()[0];
    /// let exercise = mm_quest::sight_reading(level, violin, 1).unwrap();
    /// assert!(exercise.to_musicxml().contains("<sign>G</sign><line>2</line>"));
    /// ```
    pub fn to_musicxml(&self) -> String {
        let (sign, line) = match self.clef {
            Clef::Treble => ("G", 2),
            Clef::Bass => ("F", 4),
            Clef::Alto => ("C", 3),
            Clef::Tenor => ("C", 4),
        };
        let mut out = String::from(
            "<score-partwise version=\"4.0\"><part-list><score-part id=\"P1\">\
             <part-name>Exercise</part-name></score-part></part-list><part id=\"P1\">",
        );
        // Writing to a String can't fail.
        for (i, bar) in self.bars.iter().enumerate() {
            let _ = write!(out, "<measure number=\"{}\">", i + 1);
            if i == 0 {
                let _ = write!(
                    out,
                    "<attributes><divisions>2</divisions><key><fifths>{}</fifths></key>\
                     <time><beats>{}</beats><beat-type>4</beat-type></time>\
                     <clef><sign>{sign}</sign><line>{line}</line></clef></attributes>\
                     <direction placement=\"above\"><direction-type><metronome>\
                     <beat-unit>quarter</beat-unit><per-minute>{bpm}</per-minute></metronome>\
                     </direction-type><sound tempo=\"{bpm}\"/></direction>",
                    self.fifths,
                    self.beats,
                    bpm = self.bpm
                );
            }
            let mut at = 0;
            for (n, (pitch, length)) in bar.iter().enumerate() {
                write_note(&mut out, *pitch, *length);
                // Two eighth notes in one beat share a beam.
                let eighth = |k: usize| matches!(bar.get(k), Some((Some(_), 1)));
                if pitch.is_some() && *length == 1 {
                    if at % 2 == 0 && eighth(n + 1) {
                        out.push_str("<beam number=\"1\">begin</beam>");
                    } else if at % 2 == 1 && n > 0 && eighth(n - 1) {
                        out.push_str("<beam number=\"1\">end</beam>");
                    }
                }
                out.push_str("</note>");
                at += length;
            }
            if i + 1 == self.bars.len() {
                out.push_str(
                    "<barline location=\"right\"><bar-style>light-heavy</bar-style></barline>",
                );
            }
            out.push_str("</measure>");
        }
        out.push_str("</part></score-partwise>");
        out
    }
}

/// A note or rest without its end tag.
fn write_note(out: &mut String, pitch: Option<Pitch>, length: u8) {
    out.push_str("<note>");
    match pitch {
        Some(p) => {
            let _ = write!(
                out,
                "<pitch><step>{}</step><alter>{}</alter><octave>{}</octave></pitch>",
                p.step().letter(),
                p.alter(),
                p.octave()
            );
        }
        None => out.push_str("<rest/>"),
    }
    let (kind, dot) = match length {
        1 => ("eighth", ""),
        2 => ("quarter", ""),
        3 => ("quarter", "<dot/>"),
        4 => ("half", ""),
        6 => ("half", "<dot/>"),
        _ => ("whole", ""),
    };
    let _ = write!(
        out,
        "<duration>{length}</duration><voice>1</voice><type>{kind}</type>{dot}"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn impossible_levels_are_refused() {
        let good = include_str!("../../../content/sight_reading.toml");
        assert!(parse(good).is_ok());
        assert!(parse(&good.replace("leap = 1", "leap = 0")).is_err());
        assert!(parse(&good.replace("[[2], [2], [2], [4]]", "[[4]]")).is_err());
        assert!(parse(&good.replace("[3, 1]", "[3, 2]")).is_err());
        assert!(parse("x").is_err());
    }
}
