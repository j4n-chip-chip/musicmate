//! Score editing with undo (T3.1). Every change is a [`Command`]; the
//! changes are made in the MusicXML document itself, so nothing else is lost.
//!
//! Bars are not padded or cut after a change: [`crate::bar_problems`] says
//! which bars no longer add up, so the screen can warn.

use crate::edit::{BEFORE_ACCIDENTAL, key_alter, measures, note, text_element};
use crate::xml::{Element, Node};
use crate::{Edit, Error, NoteRef, Score};
use crate::{marks, signature};

/// How many changes can be undone.
const UNDO_LIMIT: usize = 200;

/// One change to a score.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Pitch, length, dot, repeat or delete one note.
    Note(NoteRef, Edit),
    /// Move a note this many lines and spaces up (+) or down (-),
    /// following the key signature.
    Move(NoteRef, i8),
    /// Turn a note (and its chord) into a rest of the same length.
    ToRest(NoteRef),
    /// Turn a rest into a note: the last pitch before it, or the middle B.
    ToNote(NoteRef),
    /// Tie this note to the next one of the same pitch, or take the tie away.
    Tie(NoteRef),
    /// Put a slur from the first note to the second, or take away the slur
    /// that starts on the first.
    Slur(NoteRef, NoteRef),
    /// Set the dynamic mark ("p", "mf", "ff", …) at a note; "" removes it.
    Dynamic(NoteRef, String),
    /// Set the words sung on a note; "" removes them.
    Lyric(NoteRef, String),
    /// Set the chord symbol ("C", "F#m7", "Bbmaj7", …) at a note; "" removes it.
    ChordSymbol(NoteRef, String),
    /// Change the title.
    Title(String),
    /// Change the composer.
    Composer(String),
    /// Set the tempo (quarter notes a minute) from this bar.
    Tempo {
        /// Measure, from 0.
        measure: usize,
        /// Beats a minute, 20 to 400.
        bpm: u32,
    },
    /// Change the key signature from this bar. The number is for the first
    /// part; transposing parts move by the same amount. Notes without a sign
    /// of their own follow the new key.
    Key {
        /// Measure, from 0.
        measure: usize,
        /// Sharps (+) or flats (-), -7 to 7.
        fifths: i8,
    },
    /// Change the time signature from this bar, in every part.
    Time {
        /// Measure, from 0.
        measure: usize,
        /// Top number, 1 to 32.
        beats: u8,
        /// Bottom number: 1, 2, 4, 8, 16 or 32.
        beat_type: u8,
    },
}

impl Score {
    /// This score with one change made.
    ///
    /// ```
    /// use mm_score::{Command, Score};
    /// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/repeats.musicxml")).unwrap();
    /// let score = Score::from_musicxml(&xml).unwrap();
    /// let named = score.apply(&Command::Title("My song".into())).unwrap();
    /// assert_eq!(named.title, "My song");
    /// ```
    ///
    /// A note whose pitch or length is changed loses its colour: the player
    /// looked at it, so it is no longer unsure (see [`crate::UNSURE_COLOR`]).
    pub fn apply(&self, command: &Command) -> Result<Score, Error> {
        let mut new = self.change(command)?;
        let looked_at = match command {
            Command::Note(at, edit) if *edit != Edit::Remove => Some(at),
            Command::Move(at, _) | Command::ToNote(at) => Some(at),
            _ => None,
        };
        if let Some(at) = looked_at {
            let changed = note(part(&mut new.doc, at.part)?, *at)?;
            changed.attrs.retain(|a| a.0 != "color");
        }
        Ok(new)
    }

    fn change(&self, command: &Command) -> Result<Score, Error> {
        if let Command::Note(at, edit) = command {
            return self.edit(*at, *edit);
        }
        let mut doc = self.doc.clone();
        match command {
            Command::Note(..) => {}
            Command::Move(at, steps) => {
                crate::edit::step(part(&mut doc, at.part)?, *at, i64::from(*steps))?;
            }
            Command::ToRest(at) => to_rest(part(&mut doc, at.part)?, *at)?,
            Command::ToNote(at) => to_note(part(&mut doc, at.part)?, *at)?,
            Command::Tie(at) => marks::tie(part(&mut doc, at.part)?, *at)?,
            Command::Slur(from, to) if from.part == to.part => {
                marks::slur(part(&mut doc, from.part)?, *from, *to)?;
            }
            Command::Slur(..) => return Err(bad("a slur stays in one part")),
            Command::Dynamic(at, mark) => marks::dynamic(part(&mut doc, at.part)?, *at, mark)?,
            Command::Lyric(at, text) => marks::lyric(part(&mut doc, at.part)?, *at, text)?,
            Command::ChordSymbol(at, name) => marks::chord(part(&mut doc, at.part)?, *at, name)?,
            Command::Title(t) => title(&mut doc, clean(t)?),
            Command::Composer(c) => composer(&mut doc, clean(c)?),
            Command::Tempo { measure, bpm } => marks::tempo(part(&mut doc, 0)?, *measure, *bpm)?,
            Command::Key { measure, fifths } => {
                signature::key(&mut doc, *measure, i64::from(*fifths))?
            }
            Command::Time {
                measure,
                beats,
                beat_type,
            } => signature::time(&mut doc, *measure, *beats, *beat_type)?,
        }
        Score::from_doc(doc)
    }
}

/// A score with its undo and redo lists.
///
/// ```
/// use mm_score::{Command, History, Score};
/// let xml = r#"<score-partwise version="4.0"><part id="P1"><measure number="1"/></part></score-partwise>"#;
/// let mut h = History::new(Score::from_musicxml(xml).unwrap());
/// h.apply(&Command::Title("New".into())).unwrap();
/// assert!(h.undo() && h.score().title.is_empty());
/// assert!(h.redo() && h.score().title == "New");
/// ```
#[derive(Debug, Clone)]
pub struct History {
    // shortcut: whole copies of the score; keep only the changed bars if big scores use too much memory.
    now: Score,
    undo: Vec<Score>,
    redo: Vec<Score>,
}

impl History {
    /// Start editing `score`.
    pub fn new(score: Score) -> History {
        History {
            now: score,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// The score as it is now.
    pub fn score(&self) -> &Score {
        &self.now
    }

    /// Make a change. A change that fails or does nothing is not remembered.
    pub fn apply(&mut self, command: &Command) -> Result<(), Error> {
        self.put(self.now.apply(command)?);
        Ok(())
    }

    /// Replace the whole score, like bringing back an earlier version. Can be undone.
    pub fn put(&mut self, new: Score) {
        if new == self.now {
            return;
        }
        if self.undo.len() == UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.undo.push(std::mem::replace(&mut self.now, new));
        self.redo.clear();
    }

    /// Is there a change to take back?
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Is there an undone change to make again?
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Take back the last change; false if there is none.
    pub fn undo(&mut self) -> bool {
        let Some(old) = self.undo.pop() else {
            return false;
        };
        self.redo.push(std::mem::replace(&mut self.now, old));
        true
    }

    /// Make the last undone change again; false if there is none.
    pub fn redo(&mut self) -> bool {
        let Some(new) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(&mut self.now, new));
        true
    }
}

pub(crate) fn bad(why: &str) -> Error {
    Error::Bad(why.into())
}

/// Text that is safe to put in the file.
pub(crate) fn clean(text: &str) -> Result<&str, Error> {
    if text.len() > 200 || text.chars().any(char::is_control) {
        return Err(bad("this text is too long or has strange characters"));
    }
    Ok(text.trim())
}

pub(crate) fn part(doc: &mut Element, at: usize) -> Result<&mut Element, Error> {
    doc.elements_mut()
        .filter(|e| e.name == "part")
        .nth(at)
        .ok_or_else(|| bad("no such part"))
}

/// Order of the children of `<score-partwise>` that come before these.
const HEAD: [&str; 7] = [
    "work",
    "movement-number",
    "movement-title",
    "identification",
    "defaults",
    "credit",
    "part-list",
];

/// The child called `name`, made in its right place if missing. `order`
/// lists the allowed names, first to last.
pub(crate) fn child_in_order<'a>(
    e: &'a mut Element,
    name: &str,
    order: &[&str],
) -> Option<&'a mut Element> {
    if !e.has(name) {
        let mine = order.iter().position(|n| *n == name).unwrap_or(order.len());
        let at = e
            .children
            .iter()
            .position(|n| {
                matches!(n, Node::El(c) if order.iter().position(|n| *n == c.name).unwrap_or(order.len()) > mine)
            })
            .unwrap_or(e.children.len());
        e.children.insert(at, Node::El(Element::new(name)));
    }
    e.child_mut(name)
}

fn title(doc: &mut Element, title: &str) {
    if title.is_empty() {
        doc.remove(&["movement-title"]);
        if let Some(w) = doc.child_mut("work") {
            w.remove(&["work-title"]);
        }
        return;
    }
    if let Some(t) = doc.child_mut("movement-title") {
        t.set_text(title);
    }
    if let Some(t) = child_in_order(doc, "work", &HEAD)
        .and_then(|w| child_in_order(w, "work-title", &["work-number", "work-title", "opus"]))
    {
        t.set_text(title);
    }
}

fn composer(doc: &mut Element, name: &str) {
    let Some(id) = child_in_order(doc, "identification", &HEAD) else {
        return;
    };
    let is_composer = |n: &Node| matches!(n, Node::El(c) if c.name == "creator" && c.attr("type") == Some("composer"));
    id.children.retain(|n| !is_composer(n));
    if !name.is_empty() {
        let mut c = text_element("creator", name);
        c.attrs.push(("type".into(), "composer".into()));
        id.children.insert(0, Node::El(c));
    }
}

fn to_rest(part: &mut Element, at: NoteRef) -> Result<(), Error> {
    if !note(part, at)?.has("pitch") {
        return Ok(());
    }
    let m = measures(part)
        .nth(at.measure)
        .ok_or_else(|| bad("no such bar"))?;
    let group = crate::edit::chord(m, at)?;
    // The first note of the chord becomes the rest, the others go.
    for &i in group.iter().skip(1).rev() {
        m.children.remove(i);
    }
    let Some(Node::El(n)) = group.first().and_then(|&i| m.children.get_mut(i)) else {
        return Err(bad("no such note"));
    };
    if let Some(Node::El(p)) = n
        .children
        .iter_mut()
        .find(|c| matches!(c, Node::El(e) if e.name == "pitch"))
    {
        *p = Element::new("rest");
    }
    n.remove(&[
        "tie",
        "accidental",
        "stem",
        "notehead",
        "beam",
        "notations",
        "lyric",
    ]);
    Ok(())
}

fn to_note(part: &mut Element, at: NoteRef) -> Result<(), Error> {
    if note(part, at)?.has("pitch") {
        return Ok(());
    }
    // The last pitched note before this one, else B4 (the middle line of the treble clef).
    let (mut pitch, mut fifths, mut divisions) = (("B".to_string(), 4), 0, 1.0);
    let mut kind_needed = None;
    'bars: for (i, m) in measures(part).enumerate().take(at.measure + 1) {
        let mut seen = 0;
        for e in m.elements() {
            if let Some(k) = e.child("key").filter(|k| k.has("fifths")) {
                fifths = crate::edit::int(k, "fifths");
            }
            if let Some(d) = e
                .child_text("divisions")
                .and_then(|t| t.parse::<f64>().ok())
            {
                divisions = d;
            }
            if e.name != "note" {
                continue;
            }
            if i == at.measure && seen == at.note {
                if !e.has("type") {
                    let length = e.child_text("duration").and_then(|t| t.parse::<f64>().ok());
                    kind_needed = Some(length.unwrap_or(0.0) / divisions);
                }
                break 'bars;
            }
            seen += 1;
            if let Some(p) = e.child("pitch") {
                pitch = (
                    p.child_text("step").unwrap_or_default(),
                    crate::edit::int(p, "octave"),
                );
            }
        }
    }
    // Quarter notes, length name, dots: for a rest written without a type.
    const LENGTHS: [(f64, &str, usize); 9] = [
        (8.0, "breve", 0),
        (6.0, "whole", 1),
        (4.0, "whole", 0),
        (3.0, "half", 1),
        (2.0, "half", 0),
        (1.5, "quarter", 1),
        (1.0, "quarter", 0),
        (0.5, "eighth", 0),
        (0.25, "16th", 0),
    ];
    let length = match kind_needed {
        Some(q) => Some(
            LENGTHS
                .iter()
                .find(|l| (l.0 - q).abs() < 1e-9)
                .ok_or_else(|| bad("this rest has a length no single note has"))?,
        ),
        None => None,
    };
    let n = note(part, at)?;
    let mut p = Element::new("pitch");
    p.children.push(Node::El(text_element("step", &pitch.0)));
    let alter = key_alter(fifths, &pitch.0);
    if alter != 0 {
        p.children
            .push(Node::El(text_element("alter", &alter.to_string())));
    }
    p.children
        .push(Node::El(text_element("octave", &pitch.1.to_string())));
    for c in &mut n.children {
        if let Node::El(e) = c
            && e.name == "rest"
        {
            *e = p.clone();
        }
    }
    if let Some(&(_, kind, dots)) = length {
        crate::edit::insert_after(n, &BEFORE_ACCIDENTAL[..7], text_element("type", kind));
        for _ in 0..dots {
            crate::edit::insert_after(n, &["type"], Element::new("dot"));
        }
    }
    Ok(())
}
