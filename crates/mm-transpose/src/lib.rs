//! `mm-transpose` (T2.7): move music to another key, by an interval, for a
//! singer or for an instrument, with readable spelling, a fitting clef and
//! a check for notes the instrument can't play.
#![forbid(unsafe_code)]

use mm_score::{Error, Item, NoteRef, Score, Section, Shift};
use mm_theory::{Clef, Instrument, Interval};

const OCTAVE: Shift = Shift {
    steps: 7,
    semitones: 12,
};

/// How to move the music.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// So that the first key signature has this many sharps (flats if
    /// below 0), by the shortest way (at most 6 half steps).
    ToKey(i32),
    /// By exactly this interval.
    By(Shift),
    /// By half steps, spelled with the fewest sharps or flats (for a singer).
    HalfSteps(i32),
}

/// An interval up or down as a [`Shift`].
///
/// ```
/// use mm_theory::{Interval, Quality};
/// let up = mm_transpose::interval(Interval::new(Quality::Major, 2).unwrap(), true);
/// assert_eq!((up.steps, up.semitones), (1, 2));
/// ```
pub fn interval(i: Interval, up: bool) -> Shift {
    let s = Shift {
        steps: i32::from(i.number()) - 1,
        semitones: i.semitones(),
    };
    if up { s } else { -s }
}

/// From written to sounding pitch for an instrument.
///
/// ```
/// let all = mm_theory::instruments().unwrap();
/// let horn = all.iter().find(|i| i.name == "Horn in F").unwrap();
/// assert_eq!(mm_transpose::sounds(horn).semitones, -7);
/// ```
pub fn sounds(i: &Instrument) -> Shift {
    interval(i.transposition.interval, i.transposition.up)
}

/// The spelling of `by` that gives a key signature nearest to none. Any
/// other spelling with the same sound is 12 sharps or flats away.
fn readable(by: Shift, fifths: i32) -> Shift {
    let score = |s: &Shift| ((fifths + s.fifths()).abs(), s.fifths().abs());
    let mut best = by;
    for d in -2..=2 {
        let other = Shift {
            steps: by.steps + d,
            ..by
        };
        if score(&other) < score(&best) {
            best = other;
        }
    }
    best
}

/// `by` as asked, unless its key would need more than 7 sharps or flats.
fn possible(by: Shift, fifths: i32) -> Shift {
    if (fifths + by.fifths()).abs() > 7 {
        readable(by, fifths)
    } else {
        by
    }
}

/// Letter steps don't matter yet: [`readable`] picks them.
fn half_steps(n: i32) -> Shift {
    Shift {
        steps: (f64::from(n) * 7.0 / 12.0).round() as i32,
        semitones: n,
    }
}

/// Parts with notes that have a pitch: drums don't transpose.
fn pitched(score: &Score, part: usize) -> bool {
    score.parts.get(part).is_some_and(|p| {
        p.measures
            .iter()
            .flat_map(|m| &m.items)
            .any(|i| matches!(i, Item::Note(n) if n.pitch.is_some()))
    })
}

/// Move the music in `parts`, then by whole `octaves`. Drum parts stay.
/// The key of [`Change::ToKey`] is the key that sounds, so a clarinet
/// part ends up in the matching written key.
///
/// ```
/// use mm_transpose::{Change, transpose};
/// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/repeats.musicxml")).unwrap();
/// let score = mm_score::Score::from_musicxml(&xml).unwrap();
/// let in_g = transpose(&score, &[0], Change::ToKey(1), 0).unwrap();
/// assert_eq!(in_g.start(0).fifths, 1);
/// assert_eq!(mm_score::playback(&in_g, 1.0).notes[0].key, 67); // C5 to G4, the nearer way
/// ```
pub fn transpose(
    score: &Score,
    parts: &[usize],
    change: Change,
    octaves: i32,
) -> Result<Score, Error> {
    let up = Shift {
        steps: OCTAVE.steps * octaves,
        semitones: OCTAVE.semitones * octaves,
    };
    let mut out = score.clone();
    // One distance for every part, from the first part that has a key.
    let first = parts.iter().copied().find(|&p| pitched(score, p));
    let Some(first) = first else {
        return Ok(out);
    };
    let start = score.start(first);
    let by = match change {
        Change::By(s) => s,
        Change::HalfSteps(n) => half_steps(n),
        Change::ToKey(fifths) => {
            let sharps = fifths - (start.fifths + start.sounds.fifths());
            let half = (7 * sharps + 5).rem_euclid(12) - 5; // -5..=6
            Shift {
                steps: (7 * half - sharps) / 12,
                semitones: half,
            }
        }
    };
    for &p in parts.iter().filter(|&&p| pitched(score, p)) {
        out = out.shift_part(p, |s: Section| {
            up + match change {
                Change::HalfSteps(_) => readable(by, s.fifths),
                _ => possible(by, s.fifths),
            }
        })?;
    }
    Ok(out)
}

/// Write a part for an instrument: it sounds the same (plus `octaves`),
/// with the right key, clef and name.
///
/// ```
/// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/chord-symbols.musicxml")).unwrap();
/// let score = mm_score::Score::from_musicxml(&xml).unwrap();
/// let all = mm_theory::instruments().unwrap();
/// let clarinet = all.iter().find(|i| i.name == "Clarinet in Bb").unwrap();
/// let part = mm_transpose::for_instrument(&score, 0, clarinet, 0).unwrap();
/// assert_eq!(part.start(0).fifths, 2); // C major is written in D major
/// ```
pub fn for_instrument(
    score: &Score,
    part: usize,
    instrument: &Instrument,
    octaves: i32,
) -> Result<Score, Error> {
    if !pitched(score, part) {
        return Err(Error::Bad("a drum part can't be transposed".into()));
    }
    let new = sounds(instrument);
    let up = Shift {
        steps: OCTAVE.steps * octaves,
        semitones: OCTAVE.semitones * octaves,
    };
    let moved = score.shift_part(part, |s| up + readable(s.sounds + -new, s.fifths))?;
    let clef = best_clef(&moved, part, &instrument.clefs).map(sign);
    moved.set_instrument(part, Some(&instrument.name), new, clef)
}

/// Write every transposing part as it sounds. Parts that only sound whole
/// octaves away (piccolo, double bass) stay, as is usual in such scores.
///
/// ```
/// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/clarinet-bb.musicxml")).unwrap();
/// let score = mm_score::Score::from_musicxml(&xml).unwrap();
/// let concert = mm_transpose::concert_pitch(&score).unwrap();
/// assert_eq!(concert.start(0).fifths, 0);
/// assert_eq!(mm_score::playback(&concert, 1.0), mm_score::playback(&score, 1.0));
/// ```
pub fn concert_pitch(score: &Score) -> Result<Score, Error> {
    let mut out = score.clone();
    for p in 0..score.parts.len() {
        if score.start(p).sounds.semitones % 12 != 0 {
            out = out
                .shift_part(p, |s| possible(s.sounds, s.fifths))?
                .set_instrument(p, None, Shift::default(), None)?;
        }
    }
    Ok(out)
}

/// Every note of a part: where it is, its written line (C0 = 0) and its
/// sounding MIDI number.
fn notes(score: &Score, part: usize) -> Vec<(NoteRef, i32, f64)> {
    let mut out = Vec::new();
    let mut sounds = 0;
    let measures = score.parts.get(part).map_or(&[][..], |p| &p.measures);
    for (measure, m) in measures.iter().enumerate() {
        let mut note = 0;
        for item in &m.items {
            match item {
                Item::Transpose {
                    chromatic,
                    octave_change,
                    ..
                } => sounds = i32::from(*chromatic) + 12 * i32::from(*octave_change),
                Item::Note(n) => {
                    if let Some(p) = &n.pitch
                        && let Some(step) = mm_theory::Step::ALL
                            .iter()
                            .position(|s| s.letter() == p.step)
                    {
                        let octave = i32::from(p.octave);
                        let half = mm_theory::Step::ALL[step].semitones();
                        let at = NoteRef {
                            part,
                            measure,
                            note,
                        };
                        let midi = 12 * (octave + 1) + half + sounds;
                        out.push((at, 7 * octave + step as i32, f64::from(midi) + p.alter));
                    }
                    note += 1;
                }
                _ => {}
            }
        }
    }
    out
}

/// The notes this instrument can't play.
///
/// ```
/// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/repeats.musicxml")).unwrap();
/// let score = mm_score::Score::from_musicxml(&xml).unwrap();
/// let all = mm_theory::instruments().unwrap();
/// let violin = all.iter().find(|i| i.name == "Violin").unwrap();
/// assert!(mm_transpose::out_of_range(&score, 0, violin).is_empty());
/// ```
pub fn out_of_range(score: &Score, part: usize, i: &Instrument) -> Vec<NoteRef> {
    let (low, high) = (f64::from(i.lowest.midi()), f64::from(i.highest.midi()));
    notes(score, part)
        .into_iter()
        .filter(|(_, _, midi)| *midi < low || *midi > high)
        .map(|(at, ..)| at)
        .collect()
}

/// The clef that keeps the notes nearest to the middle line; the
/// instrument's first (usual) clef wins unless another is clearly better.
fn best_clef(score: &Score, part: usize, clefs: &[Clef]) -> Option<Clef> {
    let lines: Vec<i32> = notes(score, part).iter().map(|n| n.1).collect();
    // How far notes lie outside the staff, in lines and spaces.
    let outside = |c: Clef| -> i32 {
        let bottom = c.bottom_line();
        let place = mm_theory::Step::ALL
            .iter()
            .position(|s| *s == bottom.step())
            .unwrap_or(0) as i32;
        let low = 7 * i32::from(bottom.octave()) + place;
        lines
            .iter()
            .map(|l| (low - l).max(l - (low + 8)).max(0))
            .sum()
    };
    let usual = *clefs.first()?;
    let best = clefs.iter().copied().min_by_key(|c| outside(*c))?;
    // "Clearly": more than one ledger line per note on average.
    let better = outside(usual) - outside(best) > 2 * lines.len() as i32;
    Some(if better { best } else { usual })
}

fn sign(c: Clef) -> (&'static str, u8) {
    match c {
        Clef::Treble => ("G", 2),
        Clef::Bass => ("F", 4),
        Clef::Alto => ("C", 3),
        Clef::Tenor => ("C", 4),
    }
}
