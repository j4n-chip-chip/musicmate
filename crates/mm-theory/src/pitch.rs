//! Spelled pitches and intervals.

use std::fmt;

/// A note letter, C to B.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Step {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl Step {
    /// All seven letters from C up.
    pub const ALL: [Step; 7] = [
        Step::C,
        Step::D,
        Step::E,
        Step::F,
        Step::G,
        Step::A,
        Step::B,
    ];

    /// The letter `i` steps above C (wraps around every 7).
    pub(crate) fn from_index(i: i32) -> Step {
        match i.rem_euclid(7) {
            0 => Step::C,
            1 => Step::D,
            2 => Step::E,
            3 => Step::F,
            4 => Step::G,
            5 => Step::A,
            _ => Step::B,
        }
    }

    /// Semitones above C, without any sharp or flat.
    pub fn semitones(self) -> i32 {
        match self {
            Step::C => 0,
            Step::D => 2,
            Step::E => 4,
            Step::F => 5,
            Step::G => 7,
            Step::A => 9,
            Step::B => 11,
        }
    }

    /// The letter: `'C'` to `'B'`.
    pub fn letter(self) -> char {
        match self {
            Step::C => 'C',
            Step::D => 'D',
            Step::E => 'E',
            Step::F => 'F',
            Step::G => 'G',
            Step::A => 'A',
            Step::B => 'B',
        }
    }

    /// Fixed-do solfège syllable: Do Re Mi Fa Sol La Ti (owner chose Ti).
    pub fn solfege(self) -> &'static str {
        match self {
            Step::C => "Do",
            Step::D => "Re",
            Step::E => "Mi",
            Step::F => "Fa",
            Step::G => "Sol",
            Step::A => "La",
            Step::B => "Ti",
        }
    }
}

/// Sharp or flat sign as plain text: `bb`, `b`, ``, `#`, `x` (double sharp).
pub(crate) fn accidental(alter: i8) -> &'static str {
    match alter {
        -2 => "bb",
        -1 => "b",
        1 => "#",
        2 => "x",
        _ => "",
    }
}

/// A written note: letter, sharps/flats (`alter`, -2 to +2) and octave.
/// Middle C is `C4`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pitch {
    step: Step,
    alter: i8,
    octave: i8,
}

impl Pitch {
    /// A pitch, or `None` when `alter` is outside -2..=2.
    ///
    /// ```
    /// use mm_theory::{Pitch, Step};
    /// let c_sharp = Pitch::new(Step::C, 1, 4).unwrap();
    /// assert_eq!(c_sharp.to_string(), "C#4");
    /// assert_eq!(c_sharp.midi(), 61);
    /// ```
    pub fn new(step: Step, alter: i8, octave: i8) -> Option<Pitch> {
        (-2..=2).contains(&alter).then_some(Pitch {
            step,
            alter,
            octave,
        })
    }

    /// A pitch with no sharp or flat.
    pub fn natural(step: Step, octave: i8) -> Pitch {
        Pitch {
            step,
            alter: 0,
            octave,
        }
    }

    pub fn step(self) -> Step {
        self.step
    }

    pub fn alter(self) -> i8 {
        self.alter
    }

    pub fn octave(self) -> i8 {
        self.octave
    }

    /// Letter steps above C-1 (C4 is 35); counts lines and spaces, not semitones.
    fn position(self) -> i32 {
        i32::from(self.octave) * 7 + self.step as i32
    }

    fn from_position(position: i32, alter: i32) -> Option<Pitch> {
        let octave = i8::try_from(position.div_euclid(7)).ok()?;
        Pitch::new(
            Step::from_index(position),
            i8::try_from(alter).ok()?,
            octave,
        )
    }

    /// MIDI number (middle C = 60). Can be outside 0..=127 for very low or high pitches.
    pub fn midi(self) -> i32 {
        (i32::from(self.octave) + 1) * 12 + self.step.semitones() + i32::from(self.alter)
    }

    /// The pitch for a MIDI number, spelled with sharps or with flats.
    ///
    /// ```
    /// use mm_theory::Pitch;
    /// assert_eq!(Pitch::from_midi(61, false).to_string(), "C#4");
    /// assert_eq!(Pitch::from_midi(61, true).to_string(), "Db4");
    /// ```
    pub fn from_midi(midi: u8, flats: bool) -> Pitch {
        let (step, alter) = match (midi % 12, flats) {
            (0, _) => (Step::C, 0),
            (1, false) => (Step::C, 1),
            (1, true) => (Step::D, -1),
            (2, _) => (Step::D, 0),
            (3, false) => (Step::D, 1),
            (3, true) => (Step::E, -1),
            (4, _) => (Step::E, 0),
            (5, _) => (Step::F, 0),
            (6, false) => (Step::F, 1),
            (6, true) => (Step::G, -1),
            (7, _) => (Step::G, 0),
            (8, false) => (Step::G, 1),
            (8, true) => (Step::A, -1),
            (9, _) => (Step::A, 0),
            (10, false) => (Step::A, 1),
            (10, true) => (Step::B, -1),
            _ => (Step::B, 0),
        };
        // midi / 12 is at most 10, so the octave always fits.
        let octave = (midi / 12) as i8 - 1;
        Pitch {
            step,
            alter,
            octave,
        }
    }

    /// Frequency in Hz with the given A4 (for example 440 or 415 Hz).
    pub fn hz(self, a4_hz: f64) -> f64 {
        midi_to_hz_with(f64::from(self.midi()), a4_hz)
    }

    /// Fixed-do name without octave, for example `"Fa#"`.
    ///
    /// ```
    /// use mm_theory::{Pitch, Step};
    /// assert_eq!(Pitch::new(Step::F, 1, 4).unwrap().solfege(), "Fa#");
    /// ```
    pub fn solfege(self) -> String {
        format!("{}{}", self.step.solfege(), accidental(self.alter))
    }

    /// This pitch moved up by `interval`, spelled correctly
    /// (`None` if it would need more than two sharps or flats).
    ///
    /// ```
    /// use mm_theory::{Interval, Pitch, Quality, Step};
    /// let e = Pitch::new(Step::E, 0, 4).unwrap();
    /// let major_third = Interval::new(Quality::Major, 3).unwrap();
    /// assert_eq!(e.up(major_third).unwrap().to_string(), "G#4");
    /// ```
    pub fn up(self, interval: Interval) -> Option<Pitch> {
        let position = self.position() + interval.steps();
        let target = self.midi() + interval.semitones();
        Pitch::from_position(position, target - Pitch::from_position(position, 0)?.midi())
    }

    /// This pitch moved down by `interval`, spelled correctly.
    pub fn down(self, interval: Interval) -> Option<Pitch> {
        let position = self.position() - interval.steps();
        let target = self.midi() - interval.semitones();
        Pitch::from_position(position, target - Pitch::from_position(position, 0)?.midi())
    }
}

/// A note name that could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("not a note name: {0:?}")]
pub struct BadNoteName(pub String);

/// Reads names written like [`Pitch`]'s `Display`: `C4`, `F#3`, `Bb2`, `Fx5`, `Ebb2`, `C-1`.
///
/// ```
/// use mm_theory::Pitch;
/// let p: Pitch = "Bb3".parse().unwrap();
/// assert_eq!(p.midi(), 58);
/// ```
impl std::str::FromStr for Pitch {
    type Err = BadNoteName;

    fn from_str(name: &str) -> Result<Pitch, BadNoteName> {
        let bad = || BadNoteName(name.to_string());
        let mut chars = name.chars();
        let step = match chars.next() {
            Some('C') => Step::C,
            Some('D') => Step::D,
            Some('E') => Step::E,
            Some('F') => Step::F,
            Some('G') => Step::G,
            Some('A') => Step::A,
            Some('B') => Step::B,
            _ => return Err(bad()),
        };
        let rest = chars.as_str();
        let (alter, octave) = [("bb", -2), ("b", -1), ("#", 1), ("x", 2)]
            .iter()
            .find_map(|(sign, a)| rest.strip_prefix(sign).map(|o| (*a, o)))
            .unwrap_or((0, rest));
        let octave: i8 = octave.parse().map_err(|_| bad())?;
        Pitch::new(step, alter, octave).ok_or_else(bad)
    }
}

/// Letters plus octave, for example `C#4`, `Bb3`, `Fx5` (double sharp), `Ebb2`.
impl fmt::Display for Pitch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}{}{}",
            self.step.letter(),
            accidental(self.alter),
            self.octave
        )
    }
}

/// Interval quality.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Quality {
    DoublyDiminished,
    Diminished,
    Minor,
    Perfect,
    Major,
    Augmented,
    DoublyAugmented,
}

/// An interval such as a major third or a perfect fifth. Number 1 is a unison,
/// 8 an octave, 9 a ninth, and so on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Interval {
    quality: Quality,
    number: u8,
}

/// Unisons, fourths, fifths and their octaves are "perfect" intervals.
fn perfect_kind(steps: i32) -> bool {
    matches!(steps.rem_euclid(7), 0 | 3 | 4)
}

impl Interval {
    /// An interval, or `None` for one that does not exist (a "major fifth", a 0th).
    pub fn new(quality: Quality, number: u8) -> Option<Interval> {
        let interval = Interval { quality, number };
        (number >= 1 && interval.offset().is_some()).then_some(interval)
    }

    /// For crate tables of intervals known to exist.
    pub(crate) const fn fixed(quality: Quality, number: u8) -> Interval {
        Interval { quality, number }
    }

    pub fn quality(self) -> Quality {
        self.quality
    }

    pub fn number(self) -> u8 {
        self.number
    }

    fn steps(self) -> i32 {
        i32::from(self.number) - 1
    }

    /// Semitones away from the major or perfect interval of the same number.
    fn offset(self) -> Option<i32> {
        use Quality::*;
        match (perfect_kind(self.steps()), self.quality) {
            (true, DoublyDiminished) => Some(-2),
            (true, Diminished) => Some(-1),
            (true, Perfect) => Some(0),
            (false, DoublyDiminished) => Some(-3),
            (false, Diminished) => Some(-2),
            (false, Minor) => Some(-1),
            (false, Major) => Some(0),
            (_, Augmented) => Some(1),
            (_, DoublyAugmented) => Some(2),
            _ => None,
        }
    }

    /// Size in semitones (a major third is 4).
    pub fn semitones(self) -> i32 {
        let steps = self.steps();
        let natural = 12 * steps.div_euclid(7) + Step::from_index(steps).semitones();
        natural + self.offset().unwrap_or(0)
    }

    /// The interval from `low` up to `high`, or `None` if `high` is written lower
    /// or the quality is beyond doubly augmented/diminished.
    ///
    /// ```
    /// use mm_theory::{Interval, Pitch, Quality, Step};
    /// let b = Pitch::new(Step::B, 0, 3).unwrap();
    /// let f = Pitch::new(Step::F, 0, 4).unwrap();
    /// assert_eq!(Interval::between(b, f), Interval::new(Quality::Diminished, 5));
    /// ```
    pub fn between(low: Pitch, high: Pitch) -> Option<Interval> {
        use Quality::*;
        let steps = high.position() - low.position();
        let number = u8::try_from(steps + 1).ok().filter(|n| *n >= 1)?;
        let major_or_perfect = Interval {
            quality: if perfect_kind(steps) { Perfect } else { Major },
            number,
        };
        let diff = high.midi() - low.midi() - major_or_perfect.semitones();
        let quality = match (perfect_kind(steps), diff) {
            (true, -2) | (false, -3) => DoublyDiminished,
            (true, -1) | (false, -2) => Diminished,
            (false, -1) => Minor,
            (true, 0) => Perfect,
            (false, 0) => Major,
            (_, 1) => Augmented,
            (_, 2) => DoublyAugmented,
            _ => return None,
        };
        Some(Interval { quality, number })
    }
}

/// Frequency of a (possibly fractional) MIDI number with the given A4 in Hz.
pub fn midi_to_hz_with(midi: f64, a4_hz: f64) -> f64 {
    a4_hz * 2_f64.powf((midi - 69.0) / 12.0)
}

/// Fractional MIDI number of a frequency with the given A4 in Hz.
///
/// ```
/// assert!((mm_theory::hz_to_midi(415.0, 415.0) - 69.0).abs() < 1e-12);
/// ```
pub fn hz_to_midi(hz: f64, a4_hz: f64) -> f64 {
    69.0 + 12.0 * (hz / a4_hz).log2()
}

#[cfg(test)]
mod tests {
    use super::*;
    use Quality::*;
    use Step::*;

    fn p(step: Step, alter: i8, octave: i8) -> Pitch {
        Pitch::new(step, alter, octave).unwrap()
    }

    fn iv(q: Quality, n: u8) -> Interval {
        Interval::new(q, n).unwrap()
    }

    #[test]
    fn names_and_midi() {
        assert_eq!(p(C, 0, 4).midi(), 60);
        assert_eq!(p(B, 1, 3).midi(), 60);
        assert_eq!(p(D, -2, 4).midi(), 60);
        assert_eq!(p(F, 2, 5).to_string(), "Fx5");
        assert_eq!(p(E, -2, 2).to_string(), "Ebb2");
        assert_eq!(p(B, -1, 3).solfege(), "Tib");
        assert_eq!(Pitch::new(C, 3, 4), None);
        assert_eq!(Pitch::from_midi(0, false).to_string(), "C-1");
        assert_eq!(Pitch::from_midi(127, true).to_string(), "G9");
        for bad in ["", "H4", "C", "C#", "Cy4", "c4", "C##4"] {
            assert!(bad.parse::<Pitch>().is_err(), "{bad}");
        }
        assert_eq!("Ebb2".parse::<Pitch>(), Ok(p(E, -2, 2)));
    }

    #[test]
    fn intervals_between_pitches() {
        let c4 = p(C, 0, 4);
        let cases = [
            (c4, Major, 3, E, 0, 4),
            (c4, Minor, 3, E, -1, 4),
            (c4, Augmented, 4, F, 1, 4),
            (c4, Diminished, 5, G, -1, 4),
            (c4, Perfect, 8, C, 0, 5),
            (c4, Major, 9, D, 0, 5),
            (c4, Augmented, 7, B, 1, 4),
            (c4, Perfect, 1, C, 0, 4),
            (c4, Augmented, 1, C, 1, 4),
            (p(E, 0, 4), Minor, 2, F, 0, 4),
            (p(A, -1, 3), DoublyAugmented, 4, D, 1, 4),
            (p(G, 1, 4), DoublyDiminished, 4, C, -1, 5),
        ];
        for (low, q, n, step, alter, octave) in cases {
            let high = p(step, alter, octave);
            assert_eq!(Interval::between(low, high), Some(iv(q, n)), "{low} {high}");
            assert_eq!(low.up(iv(q, n)), Some(high), "{low} up");
            assert_eq!(high.down(iv(q, n)), Some(low), "{high} down");
        }
    }

    #[test]
    fn semitone_sizes() {
        assert_eq!(iv(Perfect, 5).semitones(), 7);
        assert_eq!(iv(Minor, 7).semitones(), 10);
        assert_eq!(iv(Major, 10).semitones(), 16);
        assert_eq!(iv(DoublyDiminished, 3).semitones(), 1);
        assert_eq!(iv(Diminished, 8).semitones(), 11);
    }

    #[test]
    fn impossible_intervals_and_spellings() {
        assert_eq!(Interval::new(Major, 5), None);
        assert_eq!(Interval::new(Perfect, 3), None);
        assert_eq!(Interval::new(Minor, 4), None);
        assert_eq!(Interval::new(Perfect, 0), None);
        // Written lower, or more than doubly augmented.
        assert_eq!(Interval::between(p(D, 0, 4), p(C, 0, 4)), None);
        assert_eq!(Interval::between(p(C, -2, 4), p(E, 2, 4)), None);
        // Fx + augmented 3rd would need a triple sharp.
        assert_eq!(p(F, 2, 4).up(iv(Augmented, 3)), None);
    }

    #[test]
    fn frequencies_with_other_a4() {
        assert!((p(A, 0, 4).hz(415.0) - 415.0).abs() < 1e-9);
        assert!((p(A, 0, 5).hz(442.0) - 884.0).abs() < 1e-9);
        assert!((hz_to_midi(261.625_565, 440.0) - 60.0).abs() < 1e-6);
    }
}
