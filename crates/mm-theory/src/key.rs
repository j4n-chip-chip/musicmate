//! Keys, scales, chords and clefs.

use crate::pitch::{Interval, Pitch, Quality, Step};

/// Shorthand for the fixed intervals below; every pair here is a real interval.
const fn iv(quality: Quality, number: u8) -> Interval {
    Interval::fixed(quality, number)
}

const P1: Interval = iv(Quality::Perfect, 1);
const M2: Interval = iv(Quality::Major, 2);
const M3_MINOR: Interval = iv(Quality::Minor, 3);
const M3: Interval = iv(Quality::Major, 3);
const P4: Interval = iv(Quality::Perfect, 4);
const D5: Interval = iv(Quality::Diminished, 5);
const P5: Interval = iv(Quality::Perfect, 5);
const A5: Interval = iv(Quality::Augmented, 5);
const MIN6: Interval = iv(Quality::Minor, 6);
const M6: Interval = iv(Quality::Major, 6);
const D7: Interval = iv(Quality::Diminished, 7);
const MIN7: Interval = iv(Quality::Minor, 7);
const M7: Interval = iv(Quality::Major, 7);
const P8: Interval = iv(Quality::Perfect, 8);

/// Major or minor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Major,
    Minor,
}

/// A key such as G major or F♯ minor (one of the 15 major and 15 minor keys).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    tonic: Step,
    alter: i8,
    mode: Mode,
}

/// Sharps are added in this order; flats in the reverse order.
const SHARP_ORDER: [Step; 7] = [
    Step::F,
    Step::C,
    Step::G,
    Step::D,
    Step::A,
    Step::E,
    Step::B,
];

impl Key {
    /// A key, or `None` if it would need more than 7 sharps or flats (like G♯ major).
    ///
    /// ```
    /// use mm_theory::{Key, Mode, Step};
    /// assert_eq!(Key::new(Step::E, -1, Mode::Major).unwrap().fifths(), -3);
    /// assert!(Key::new(Step::G, 1, Mode::Major).is_none());
    /// ```
    pub fn new(tonic: Step, alter: i8, mode: Mode) -> Option<Key> {
        let key = Key { tonic, alter, mode };
        (-7..=7).contains(&key.fifths_wide()).then_some(key)
    }

    pub fn tonic(self) -> Step {
        self.tonic
    }

    pub fn alter(self) -> i8 {
        self.alter
    }

    pub fn mode(self) -> Mode {
        self.mode
    }

    fn fifths_wide(self) -> i32 {
        // F is one flat, C none, G one sharp, ... B five sharps.
        let natural = (self.tonic as i32 * 2 + 1).rem_euclid(7) - 1;
        let minor = if self.mode == Mode::Minor { 3 } else { 0 };
        natural + 7 * i32::from(self.alter) - minor
    }

    /// Sharps (positive) or flats (negative) in the key signature.
    pub fn fifths(self) -> i8 {
        // `new` keeps this within -7..=7.
        self.fifths_wide() as i8
    }

    /// The sharps or flats of the key signature, in the order they are written.
    ///
    /// ```
    /// use mm_theory::{Key, Mode, Step};
    /// let d = Key::new(Step::D, 0, Mode::Major).unwrap();
    /// assert_eq!(d.signature(), vec![(Step::F, 1), (Step::C, 1)]);
    /// ```
    pub fn signature(self) -> Vec<(Step, i8)> {
        let n = usize::from(self.fifths().unsigned_abs());
        if self.fifths() >= 0 {
            SHARP_ORDER.iter().take(n).map(|s| (*s, 1)).collect()
        } else {
            SHARP_ORDER.iter().rev().take(n).map(|s| (*s, -1)).collect()
        }
    }

    /// The key's scale from its tonic in `octave` (natural minor for minor keys).
    pub fn scale(self, octave: i8) -> Option<Vec<Pitch>> {
        let kind = match self.mode {
            Mode::Major => ScaleKind::Major,
            Mode::Minor => ScaleKind::NaturalMinor,
        };
        Scale {
            tonic: Pitch::new(self.tonic, self.alter, octave)?,
            kind,
        }
        .notes()
    }
}

/// Kinds of scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScaleKind {
    Major,
    NaturalMinor,
    HarmonicMinor,
    /// Going up; going down it is the same as natural minor.
    MelodicMinor,
}

impl ScaleKind {
    fn intervals(self) -> [Interval; 8] {
        match self {
            ScaleKind::Major => [P1, M2, M3, P4, P5, M6, M7, P8],
            ScaleKind::NaturalMinor => [P1, M2, M3_MINOR, P4, P5, MIN6, MIN7, P8],
            ScaleKind::HarmonicMinor => [P1, M2, M3_MINOR, P4, P5, MIN6, M7, P8],
            ScaleKind::MelodicMinor => [P1, M2, M3_MINOR, P4, P5, M6, M7, P8],
        }
    }
}

/// A scale starting on `tonic`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Scale {
    pub tonic: Pitch,
    pub kind: ScaleKind,
}

impl Scale {
    /// The 8 notes going up, tonic to tonic, correctly spelled
    /// (`None` if a note would need a triple sharp or flat).
    ///
    /// ```
    /// use mm_theory::{Pitch, Scale, ScaleKind, Step};
    /// let f_sharp = Pitch::new(Step::F, 1, 4).unwrap();
    /// let notes = Scale { tonic: f_sharp, kind: ScaleKind::Major }.notes().unwrap();
    /// let names: Vec<String> = notes.iter().map(|p| p.to_string()).collect();
    /// assert_eq!(names, ["F#4", "G#4", "A#4", "B4", "C#5", "D#5", "E#5", "F#5"]);
    /// ```
    pub fn notes(self) -> Option<Vec<Pitch>> {
        self.kind
            .intervals()
            .iter()
            .map(|i| self.tonic.up(*i))
            .collect()
    }
}

/// Kinds of chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Dominant7,
    Major7,
    Minor7,
    HalfDiminished7,
    Diminished7,
}

impl ChordQuality {
    /// The chord's notes from `root` up, correctly spelled.
    ///
    /// ```
    /// use mm_theory::{ChordQuality, Pitch, Step};
    /// let g = Pitch::new(Step::G, 0, 3).unwrap();
    /// let notes = ChordQuality::Dominant7.notes(g).unwrap();
    /// let names: Vec<String> = notes.iter().map(|p| p.to_string()).collect();
    /// assert_eq!(names, ["G3", "B3", "D4", "F4"]);
    /// ```
    pub fn notes(self, root: Pitch) -> Option<Vec<Pitch>> {
        let intervals: &[Interval] = match self {
            ChordQuality::Major => &[P1, M3, P5],
            ChordQuality::Minor => &[P1, M3_MINOR, P5],
            ChordQuality::Diminished => &[P1, M3_MINOR, D5],
            ChordQuality::Augmented => &[P1, M3, A5],
            ChordQuality::Dominant7 => &[P1, M3, P5, MIN7],
            ChordQuality::Major7 => &[P1, M3, P5, M7],
            ChordQuality::Minor7 => &[P1, M3_MINOR, P5, MIN7],
            ChordQuality::HalfDiminished7 => &[P1, M3_MINOR, D5, MIN7],
            ChordQuality::Diminished7 => &[P1, M3_MINOR, D5, D7],
        };
        intervals.iter().map(|i| root.up(*i)).collect()
    }
}

/// Clefs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Clef {
    Treble,
    Bass,
    Alto,
    Tenor,
}

impl Clef {
    /// The note on the bottom line of the staff.
    pub fn bottom_line(self) -> Pitch {
        let (step, octave) = match self {
            Clef::Treble => (Step::E, 4),
            Clef::Bass => (Step::G, 2),
            Clef::Alto => (Step::F, 3),
            Clef::Tenor => (Step::D, 3),
        };
        Pitch::natural(step, octave)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(notes: Option<Vec<Pitch>>) -> Vec<String> {
        notes.unwrap().iter().map(|p| p.to_string()).collect()
    }

    fn p(step: Step, alter: i8, octave: i8) -> Pitch {
        Pitch::new(step, alter, octave).unwrap()
    }

    #[test]
    fn hard_scales_are_spelled_right() {
        let g_sharp = Scale {
            tonic: p(Step::G, 1, 3),
            kind: ScaleKind::HarmonicMinor,
        };
        assert_eq!(
            names(g_sharp.notes()),
            ["G#3", "A#3", "B3", "C#4", "D#4", "E4", "Fx4", "G#4"]
        );
        let c_melodic = Scale {
            tonic: p(Step::C, 0, 4),
            kind: ScaleKind::MelodicMinor,
        };
        assert_eq!(
            names(c_melodic.notes()),
            ["C4", "D4", "Eb4", "F4", "G4", "A4", "B4", "C5"]
        );
        let c_flat = Key::new(Step::C, -1, Mode::Major).unwrap();
        assert_eq!(
            names(c_flat.scale(4)),
            ["Cb4", "Db4", "Eb4", "Fb4", "Gb4", "Ab4", "Bb4", "Cb5"]
        );
        let d_sharp_minor = Key::new(Step::D, 1, Mode::Minor).unwrap();
        assert_eq!(
            names(d_sharp_minor.scale(4)),
            ["D#4", "E#4", "F#4", "G#4", "A#4", "B4", "C#5", "D#5"]
        );
        // A double-sharp tonic's harmonic minor would need a triple sharp.
        let too_sharp = Scale {
            tonic: p(Step::A, 2, 4),
            kind: ScaleKind::HarmonicMinor,
        };
        assert_eq!(too_sharp.notes(), None);
    }

    #[test]
    fn chords_are_spelled_right() {
        let c = p(Step::C, 0, 4);
        assert_eq!(names(ChordQuality::Major.notes(c)), ["C4", "E4", "G4"]);
        assert_eq!(names(ChordQuality::Minor.notes(c)), ["C4", "Eb4", "G4"]);
        assert_eq!(
            names(ChordQuality::Diminished.notes(c)),
            ["C4", "Eb4", "Gb4"]
        );
        assert_eq!(names(ChordQuality::Augmented.notes(c)), ["C4", "E4", "G#4"]);
        assert_eq!(
            names(ChordQuality::Major7.notes(c)),
            ["C4", "E4", "G4", "B4"]
        );
        assert_eq!(
            names(ChordQuality::Minor7.notes(c)),
            ["C4", "Eb4", "G4", "Bb4"]
        );
        let b = p(Step::B, 0, 3);
        assert_eq!(
            names(ChordQuality::HalfDiminished7.notes(b)),
            ["B3", "D4", "F4", "A4"]
        );
        let g_sharp = p(Step::G, 1, 3);
        assert_eq!(
            names(ChordQuality::Diminished7.notes(g_sharp)),
            ["G#3", "B3", "D4", "F4"]
        );
    }

    #[test]
    fn clef_bottom_lines() {
        assert_eq!(Clef::Treble.bottom_line().to_string(), "E4");
        assert_eq!(Clef::Bass.bottom_line().to_string(), "G2");
        assert_eq!(Clef::Alto.bottom_line().to_string(), "F3");
        assert_eq!(Clef::Tenor.bottom_line().to_string(), "D3");
    }

    #[test]
    fn key_parts() {
        let key = Key::new(Step::B, -1, Mode::Minor).unwrap();
        assert_eq!(
            (key.tonic(), key.alter(), key.mode()),
            (Step::B, -1, Mode::Minor)
        );
        assert_eq!(key.fifths(), -5);
    }
}
