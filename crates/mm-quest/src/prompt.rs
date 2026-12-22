//! What a question asks, as data; the app draws it.

use mm_theory::{Clef, Key, Pitch, ScaleKind};

use crate::ear::{Hear, Tone};
use crate::voices::Chord4;

/// What the question shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Prompt {
    /// A note on a staff. `position` 0 is the bottom line, 1 the space above it;
    /// below 0 and above 8 are ledger lines.
    NoteOnStaff {
        /// Clef.
        clef: Clef,
        /// Line or space.
        position: i8,
        /// The note there.
        pitch: Pitch,
    },
    /// A bar of note lengths, in eighth notes (2 = quarter, 3 = dotted quarter…).
    Bar {
        /// Beats (quarter notes) in the bar.
        beats: u8,
        /// Note lengths in eighths.
        lengths: Vec<u8>,
    },
    /// "What is a half step up (down) from this note?"
    HalfStep {
        /// Start note.
        from: Pitch,
        /// Up (sharp) or down (flat).
        up: bool,
    },
    /// "From the first note to the second: half or whole step?"
    TwoNotes {
        /// Lower note.
        low: Pitch,
        /// Higher note.
        high: Pitch,
    },
    /// "Which is the major scale starting on this note?"
    ScaleOf {
        /// The major key, by its sharps (+) or flats (-).
        fifths: i8,
    },
    /// A key signature: sharps if above 0, flats if below.
    Signature {
        /// Number of sharps (+) or flats (-).
        fifths: i8,
    },
    /// "Going clockwise (sharps) or anticlockwise (flats), which key comes next?"
    NextOnCircle {
        /// Start key, by its sharps (+) or flats (-).
        from: i8,
        /// Clockwise = one more sharp.
        clockwise: bool,
    },
    /// "Which minor key has this signature?"
    MinorSignature {
        /// Number of sharps (+) or flats (-).
        fifths: i8,
    },
    /// "Which minor key has the same signature as this major key?"
    RelativeMinor {
        /// The major key.
        fifths: i8,
    },
    /// "Which is this minor scale?"
    MinorScaleOf {
        /// First note.
        tonic: Pitch,
        /// Which minor scale.
        kind: ScaleKind,
    },
    /// "Which interval is this?"
    Interval {
        /// Lower note.
        low: Pitch,
        /// Higher note.
        high: Pitch,
    },
    /// "Which chord is this?"
    Chord {
        /// Its notes, lowest first.
        notes: Vec<Pitch>,
    },
    /// "Which position is this chord in?"
    Inversion {
        /// Its notes, lowest first.
        notes: Vec<Pitch>,
    },
    /// "Which chord is IV in this key?"
    Degree {
        /// The major key.
        fifths: i8,
        /// Roman number.
        degree: &'static str,
    },
    /// "How many beats do you feel in this time signature?"
    Meter {
        /// Top number.
        top: u8,
        /// Bottom number.
        bottom: u8,
    },
    /// "Which word is the fastest (slowest)?"
    Tempo {
        /// Fastest, not slowest.
        fastest: bool,
    },
    /// "Which cadence is this?"
    Cadence {
        /// The major key.
        fifths: i8,
        /// Names of the two chords.
        chords: [String; 2],
    },
    /// "Which mode is this?"
    ModeOf {
        /// Seven notes from the first.
        notes: Vec<Pitch>,
    },
    /// "What is the dominant 7th chord of ii in this key?"
    DominantOf {
        /// The major key.
        fifths: i8,
        /// Roman number of the chord it leads to.
        degree: &'static str,
    },
    /// Something to listen to.
    Listen {
        /// What to listen for.
        what: Hear,
        /// What sounds.
        tones: Vec<Tone>,
    },
    /// "What is wrong in these two chords?"
    Voices {
        /// The major key.
        key: Key,
        /// Two chords, soprano first.
        chords: [Chord4; 2],
    },
}
