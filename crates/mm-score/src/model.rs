//! The score model: what the app understands of a MusicXML file.

/// A length as an exact fraction of a whole note (a quarter is 1/4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fraction {
    /// Top number.
    pub num: u64,
    /// Bottom number (never 0).
    pub den: u64,
}

impl Fraction {
    /// A reduced fraction; a zero bottom gives 0.
    ///
    /// ```
    /// assert_eq!(mm_score::Fraction::new(2, 8), mm_score::Fraction::new(1, 4));
    /// ```
    pub fn new(num: u64, den: u64) -> Fraction {
        if den == 0 || num == 0 {
            return Fraction { num: 0, den: 1 };
        }
        let g = gcd(num, den);
        Fraction {
            num: num / g,
            den: den / g,
        }
    }
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// A written pitch.
#[derive(Debug, Clone, PartialEq)]
pub struct Pitch {
    /// Letter A to G.
    pub step: char,
    /// Semitones up (1 = sharp, -1 = flat; may be fractional).
    pub alter: f64,
    /// Octave number (middle C is in octave 4).
    pub octave: i8,
}

/// A note, chord tone or rest.
#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    /// `None` for a rest.
    pub pitch: Option<Pitch>,
    /// Length; 0 for grace notes.
    pub duration: Fraction,
    /// A small ornamental note without its own time.
    pub grace: bool,
    /// Sounds together with the note before.
    pub chord: bool,
    /// Voice name, usually "1".
    pub voice: String,
    /// Staff number, 1 at the top.
    pub staff: u8,
    /// Number of dots.
    pub dots: u8,
    /// Written type like "quarter", if given.
    pub kind: Option<String>,
    /// A tie starts here.
    pub tie_start: bool,
    /// A tie ends here.
    pub tie_stop: bool,
    /// Slurs as (type, number), like ("start", "1").
    pub slurs: Vec<(String, String)>,
    /// Lyrics as (verse number, text).
    pub lyrics: Vec<(String, String)>,
}

/// Something in a measure, in file order.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// A note or rest.
    Note(Note),
    /// Go back in time (to write another voice).
    Backup(Fraction),
    /// Skip ahead in a voice.
    Forward {
        /// How far.
        duration: Fraction,
        /// Which voice.
        voice: String,
    },
    /// Number of staves in the part from here on.
    Staves(u8),
    /// Key signature: sharps (+) or flats (-).
    Key {
        /// Sharps if above 0, flats if below.
        fifths: i8,
        /// "major", "minor", … if given.
        mode: Option<String>,
    },
    /// Time signature.
    Time {
        /// Top, like "3" or "2+3".
        beats: String,
        /// Bottom, like "4".
        beat_type: String,
    },
    /// Clef.
    Clef {
        /// Staff it is for.
        staff: u8,
        /// "G", "F", "C", "percussion", …
        sign: String,
        /// Staff line, if given.
        line: Option<i8>,
    },
    /// Transposing instrument: written pitch to sounding pitch.
    Transpose {
        /// Letter steps.
        diatonic: i8,
        /// Semitones.
        chromatic: i8,
        /// Extra octaves.
        octave_change: i8,
    },
    /// Tempo in quarter notes per minute.
    Tempo(f64),
    /// Text like "Allegro".
    Words(String),
    /// Dynamic mark like "p" or "ff".
    Dynamics(String),
    /// Hairpin: "crescendo", "diminuendo" or "stop".
    Wedge(String),
    /// Chord symbol.
    Harmony {
        /// Root letter.
        root: char,
        /// Root sharps (+) or flats (-).
        alter: f64,
        /// Kind like "major" or "dominant".
        kind: String,
    },
    /// Bar line with repeats and endings.
    Barline {
        /// "left", "right" or "middle".
        location: String,
        /// Bar style like "light-heavy".
        style: Option<String>,
        /// Repeat direction: "forward" or "backward".
        repeat: Option<String>,
        /// Ending (number, type).
        ending: Option<(String, String)>,
    },
    /// A road sign for playback: segno, coda, D.C., D.S., To Coda, Fine.
    Jump(Jump),
}

/// Playback road signs, from MusicXML `<sound>` attributes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Jump {
    /// A segno sign is here (with its name).
    Segno(String),
    /// A coda sign is here (with its name).
    Coda(String),
    /// Da capo: go back to the start.
    DaCapo,
    /// Dal segno: go back to the named segno.
    DalSegno(String),
    /// To coda: after a jump back, go to the named coda.
    ToCoda(String),
    /// Fine: after a jump back, stop at the end of this bar.
    Fine,
}

/// One measure of one part.
#[derive(Debug, Clone, PartialEq)]
pub struct Measure {
    /// Its number as written ("0" for a pickup, can be "12a").
    pub number: String,
    /// A pickup or other measure that is not counted.
    pub implicit: bool,
    /// Everything in it, in order.
    pub items: Vec<Item>,
}

/// One instrument's part.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// Id like "P1".
    pub id: String,
    /// Name like "Violin".
    pub name: String,
    /// Its measures.
    pub measures: Vec<Measure>,
}
