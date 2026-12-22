//! `mm-score`: the score model, and reading and writing MusicXML (`.musicxml`
//! and zipped `.mxl`). Everything in the file is kept, also parts the app
//! does not understand, so saving never loses anything.
#![forbid(unsafe_code)]

mod check;
mod chord_sheet;
mod command;
mod compose;
mod compose_xml;
mod edit;
mod follow;
mod marks;
mod model;
mod mxl;
mod play;
mod read;
mod shift;
mod signature;
mod xml;

pub use check::{BarProblem, bar_problems};
pub use chord_sheet::{BeatChord, write_chord_names};
pub use command::{Command, History};
pub use compose::{Hints, TimedNote, UNSURE_COLOR, write_chords, write_melody};
pub use edit::{Edit, NoteRef};
pub use follow::{Heard, OUT_OF_TIME, OUT_OF_TUNE, Report, Verdict, compare};
pub use model::{Fraction, Item, Jump, Measure, Note, Part, Pitch};
pub use play::{Playback, PlayedBar, PlayedNote, bar_order, playback, sounding_key};
pub use shift::{Section, Shift};

const DOCTYPE: &str = "<!DOCTYPE score-partwise PUBLIC \"-//Recordare//DTD MusicXML 4.0 Partwise//EN\" \"http://www.musicxml.org/dtds/partwise.dtd\">";

/// Why a score could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The file is not well-formed XML.
    #[error("not readable XML: {0}")]
    Xml(String),
    /// The XML is not a MusicXML score.
    #[error("not a MusicXML score (starts with <{0}>)")]
    NotMusicXml(String),
    /// A value in the score is wrong.
    #[error("bad value in the score: {0}")]
    Bad(String),
    /// The `.mxl` zip file is broken.
    #[error("broken .mxl file: {0}")]
    Zip(String),
}

/// A score read from MusicXML.
#[derive(Debug, Clone, PartialEq)]
pub struct Score {
    /// Title of the work, or "".
    pub title: String,
    /// Composer, or "".
    pub composer: String,
    /// The parts, top to bottom.
    pub parts: Vec<Part>,
    // The document is the truth: edits change it and the fields above are read again.
    doc: xml::Element,
}

impl Score {
    /// Read MusicXML text (partwise or timewise).
    ///
    /// ```
    /// let xml = r#"<score-partwise version="4.0"><part-list><score-part id="P1"><part-name>Flute</part-name></score-part></part-list>
    /// <part id="P1"><measure number="1"><attributes><divisions>1</divisions></attributes>
    /// <note><pitch><step>A</step><octave>4</octave></pitch><duration>4</duration><type>whole</type></note></measure></part></score-partwise>"#;
    /// let s = mm_score::Score::from_musicxml(xml).unwrap();
    /// assert_eq!(s.parts[0].name, "Flute");
    /// ```
    pub fn from_musicxml(text: &str) -> Result<Score, Error> {
        let mut root = xml::parse(text)?;
        match root.name.as_str() {
            "score-partwise" => {}
            "score-timewise" => root = read::to_partwise(root),
            other => return Err(Error::NotMusicXml(other.to_string())),
        }
        Score::from_doc(root)
    }

    fn from_doc(root: xml::Element) -> Result<Score, Error> {
        Ok(Score {
            title: read::title(&root),
            composer: read::composer(&root),
            parts: read::parts(&root)?,
            doc: root,
        })
    }

    /// Write MusicXML 4.0 text (always partwise).
    ///
    /// ```
    /// let xml = r#"<score-partwise version="4.0"><part id="P1"><measure number="1"/></part></score-partwise>"#;
    /// let s = mm_score::Score::from_musicxml(xml).unwrap();
    /// assert_eq!(mm_score::Score::from_musicxml(&s.to_musicxml()).unwrap(), s);
    /// ```
    pub fn to_musicxml(&self) -> String {
        xml::write(&self.doc, DOCTYPE)
    }

    /// Read a zipped `.mxl` file.
    ///
    /// ```
    /// let xml = r#"<score-partwise version="4.0"><part id="P1"><measure number="1"/></part></score-partwise>"#;
    /// let s = mm_score::Score::from_musicxml(xml).unwrap();
    /// assert_eq!(mm_score::Score::from_mxl(&s.to_mxl().unwrap()).unwrap(), s);
    /// ```
    pub fn from_mxl(bytes: &[u8]) -> Result<Score, Error> {
        Score::from_musicxml(&mxl::unzip(bytes)?)
    }

    /// Write a zipped `.mxl` file. See [`Score::from_mxl`] for an example.
    pub fn to_mxl(&self) -> Result<Vec<u8>, Error> {
        mxl::zip(&self.to_musicxml())
    }
}
