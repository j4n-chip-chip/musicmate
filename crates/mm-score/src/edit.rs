//! Small fixes to one note (T2.6), for correcting a scanned score.
//! Edits change the MusicXML document itself, so nothing else is lost.

use std::fmt;
use std::str::FromStr;

use crate::xml::{Element, Node};
use crate::{Error, Score};

/// Note lengths, long to short, as MusicXML names them.
const TYPES: [&str; 10] = [
    "breve", "whole", "half", "quarter", "eighth", "16th", "32nd", "64th", "128th", "256th",
];
/// Letters by their place in the octave.
pub(crate) const STEPS: [&str; 7] = ["C", "D", "E", "F", "G", "A", "B"];
/// Letters in the order key signatures add sharps (flats go backwards).
const SHARPS: [&str; 7] = ["F", "C", "G", "D", "A", "E", "B"];

/// Which note: places counted from 0. As text it is `mm-part-measure-note`,
/// the id the drawn score uses.
///
/// ```
/// let n: mm_score::NoteRef = "mm-0-2-1".parse().unwrap();
/// assert_eq!((n.part, n.measure, n.note), (0, 2, 1));
/// assert_eq!(n.to_string(), "mm-0-2-1");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteRef {
    /// Part.
    pub part: usize,
    /// Measure in the part.
    pub measure: usize,
    /// Note or rest in the measure, in file order.
    pub note: usize,
}

impl fmt::Display for NoteRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "mm-{}-{}-{}", self.part, self.measure, self.note)
    }
}

impl FromStr for NoteRef {
    type Err = Error;

    fn from_str(s: &str) -> Result<NoteRef, Error> {
        let bad = || Error::Bad(format!("note id {s:?}"));
        let n: Vec<usize> = s
            .strip_prefix("mm-")
            .ok_or_else(bad)?
            .split('-')
            .map(|x| x.parse().map_err(|_| bad()))
            .collect::<Result<_, _>>()?;
        match n[..] {
            [part, measure, note] => Ok(NoteRef {
                part,
                measure,
                note,
            }),
            _ => Err(bad()),
        }
    }
}

/// One fix. Lengths change for a whole chord, the rest for one note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    /// One line or space up, following the key signature.
    Up,
    /// One line or space down, following the key signature.
    Down,
    /// A half step higher, same line.
    Sharper,
    /// A half step lower, same line.
    Flatter,
    /// Twice as long.
    Longer,
    /// Half as long.
    Shorter,
    /// Add a dot, or take one away.
    Dot,
    /// Add the same note again after this one.
    Repeat,
    /// Take the note out.
    Remove,
}

impl Score {
    /// This score with one note fixed.
    ///
    /// ```
    /// use mm_score::{Edit, NoteRef, Score};
    /// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/repeats.musicxml")).unwrap();
    /// let score = Score::from_musicxml(&xml).unwrap();
    /// let at = NoteRef { part: 0, measure: 0, note: 0 };
    /// let fixed = score.edit(at, Edit::Up).unwrap(); // C5 becomes D5
    /// assert_eq!(mm_score::playback(&fixed, 1.0).notes[0].key, 74);
    /// ```
    pub fn edit(&self, at: NoteRef, edit: Edit) -> Result<Score, Error> {
        let mut doc = self.doc.clone();
        let part = doc
            .elements_mut()
            .filter(|e| e.name == "part")
            .nth(at.part)
            .ok_or_else(|| missing(at))?;
        match edit {
            Edit::Up => step(part, at, 1)?,
            Edit::Down => step(part, at, -1)?,
            Edit::Sharper => alter(part, at, 1)?,
            Edit::Flatter => alter(part, at, -1)?,
            Edit::Longer => change_type(part, at, -1)?,
            Edit::Shorter => change_type(part, at, 1)?,
            Edit::Dot => dot(part, at)?,
            Edit::Repeat => repeat(part, at)?,
            Edit::Remove => remove(part, at)?,
        }
        Score::from_doc(doc)
    }

    /// MusicXML text where every note has its [`NoteRef`] as id, for drawing.
    ///
    /// ```
    /// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/repeats.musicxml")).unwrap();
    /// let drawn = mm_score::Score::from_musicxml(&xml).unwrap().to_musicxml_with_ids();
    /// assert!(drawn.contains(r#"<note id="mm-0-3-0">"#));
    /// ```
    pub fn to_musicxml_with_ids(&self) -> String {
        let mut copy = self.clone();
        let parts = copy.doc.elements_mut().filter(|e| e.name == "part");
        for (part, p) in parts.enumerate() {
            for (measure, m) in measures(p).enumerate() {
                let notes = m.elements_mut().filter(|e| e.name == "note");
                for (note, n) in notes.enumerate() {
                    let id = NoteRef {
                        part,
                        measure,
                        note,
                    };
                    n.attrs.retain(|(k, _)| k != "id");
                    n.attrs.push(("id".into(), id.to_string()));
                }
            }
        }
        copy.to_musicxml()
    }
}

fn missing(at: NoteRef) -> Error {
    Error::Bad(format!("no note {at}"))
}

pub(crate) fn measures(part: &mut Element) -> impl Iterator<Item = &mut Element> {
    part.elements_mut().filter(|e| e.name == "measure")
}

fn measure(part: &mut Element, at: NoteRef) -> Result<&mut Element, Error> {
    measures(part).nth(at.measure).ok_or_else(|| missing(at))
}

pub(crate) fn note(part: &mut Element, at: NoteRef) -> Result<&mut Element, Error> {
    measure(part, at)?
        .elements_mut()
        .filter(|e| e.name == "note")
        .nth(at.note)
        .ok_or_else(|| missing(at))
}

pub(crate) fn int(e: &Element, child: &str) -> i64 {
    e.child_text(child)
        .and_then(|t| t.parse::<f64>().ok())
        .map_or(0, |v| v.round() as i64)
}

/// Put `new` after the last child whose name is in `before` (MusicXML fixes the order).
pub(crate) fn insert_after(e: &mut Element, before: &[&str], new: Element) {
    let at = e
        .children
        .iter()
        .rposition(|n| matches!(n, Node::El(c) if before.contains(&c.name.as_str())))
        .map_or(0, |i| i + 1);
    e.children.insert(at, Node::El(new));
}

pub(crate) fn text_element(name: &str, text: &str) -> Element {
    let mut e = Element::new(name);
    e.set_text(text);
    e
}

/// Sharps (+) or flats (-) in force at a note.
fn key_at(part: &Element, at: NoteRef) -> i64 {
    let mut fifths = 0;
    for (i, m) in part.all("measure").take(at.measure + 1).enumerate() {
        let mut seen = 0;
        for e in m.elements() {
            if e.name == "note" {
                if i == at.measure && seen == at.note {
                    return fifths;
                }
                seen += 1;
            }
            if let Some(k) = e.child("key").filter(|k| k.has("fifths")) {
                fifths = int(k, "fifths");
            }
        }
    }
    fifths
}

/// What the key signature does to a letter: 1, 0 or -1.
pub(crate) fn key_alter(fifths: i64, letter: &str) -> i64 {
    let place = SHARPS.iter().position(|s| *s == letter).unwrap_or(0) as i64;
    if fifths > place {
        1
    } else if fifths < 0 && 6 - place < -fifths {
        -1
    } else {
        0
    }
}

pub(crate) fn set_alter(pitch: &mut Element, alter: i64) {
    pitch.remove(&["alter"]);
    if alter != 0 {
        insert_after(pitch, &["step"], text_element("alter", &alter.to_string()));
    }
}

/// A changed pitch can't stay tied to its neighbour.
fn untie(n: &mut Element) {
    n.remove(&["tie", "accidental"]);
    if let Some(x) = n.child_mut("notations") {
        x.remove(&["tied"]);
    }
}

pub(crate) fn step(part: &mut Element, at: NoteRef, by: i64) -> Result<(), Error> {
    let fifths = key_at(part, at);
    let n = note(part, at)?;
    let pitch = n
        .child_mut("pitch")
        .ok_or_else(|| Error::Bad("a rest has no pitch".into()))?;
    let letter = pitch.child_text("step").unwrap_or_default();
    let place = STEPS.iter().position(|s| *s == letter).unwrap_or(0) as i64;
    let line = int(pitch, "octave") * 7 + place + by;
    let octave = line.div_euclid(7);
    if !(0..=9).contains(&octave) {
        return Err(Error::Bad("too high or too low".into()));
    }
    let letter = STEPS[line.rem_euclid(7) as usize];
    if let Some(s) = pitch.child_mut("step") {
        s.set_text(letter);
    }
    if let Some(o) = pitch.child_mut("octave") {
        o.set_text(&octave.to_string());
    }
    set_alter(pitch, key_alter(fifths, letter));
    untie(n);
    Ok(())
}

/// Children of a note that come before its `<accidental>`.
pub(crate) const BEFORE_ACCIDENTAL: [&str; 9] = [
    "grace",
    "cue",
    "chord",
    "pitch",
    "duration",
    "instrument",
    "voice",
    "type",
    "dot",
];

/// MusicXML name of the sign for this many sharps (+) or flats (-).
pub(crate) fn accidental(sharps: f64) -> Option<&'static str> {
    const NAMES: [(f64, &str); 5] = [
        (-2.0, "flat-flat"),
        (-1.0, "flat"),
        (0.0, "natural"),
        (1.0, "sharp"),
        (2.0, "double-sharp"),
    ];
    NAMES.iter().find(|(n, _)| *n == sharps).map(|(_, s)| *s)
}

fn alter(part: &mut Element, at: NoteRef, by: i64) -> Result<(), Error> {
    let n = note(part, at)?;
    let pitch = n
        .child_mut("pitch")
        .ok_or_else(|| Error::Bad("a rest has no pitch".into()))?;
    let new = int(pitch, "alter") + by;
    let sign = accidental(new as f64)
        .ok_or_else(|| Error::Bad("no more than two sharps or flats".into()))?;
    set_alter(pitch, new);
    untie(n);
    insert_after(n, &BEFORE_ACCIDENTAL, text_element("accidental", sign));
    Ok(())
}

/// Places in `children` of the notes that sound together with this one.
pub(crate) fn chord(m: &Element, at: NoteRef) -> Result<Vec<usize>, Error> {
    let notes: Vec<(usize, bool)> = m
        .children
        .iter()
        .enumerate()
        .filter_map(|(i, n)| match n {
            Node::El(e) if e.name == "note" => Some((i, e.has("chord"))),
            _ => None,
        })
        .collect();
    if at.note >= notes.len() {
        return Err(missing(at));
    }
    let mut first = at.note;
    while first > 0 && notes[first].1 {
        first -= 1;
    }
    Ok(notes[first..]
        .iter()
        .enumerate()
        .take_while(|(k, (_, chord))| *k == 0 || *chord)
        .map(|(_, (i, _))| *i)
        .collect())
}

/// Make every length in the part `by` times finer, so it can be divided.
fn refine(part: &mut Element, by: u64) -> Result<(), Error> {
    let mut found = false;
    for m in measures(part) {
        for e in m.elements_mut() {
            let name = if e.name == "attributes" {
                "divisions"
            } else {
                "duration"
            };
            for name in [name, "offset"] {
                let Some(d) = e.child_mut(name) else { continue };
                found |= name == "divisions";
                let old: f64 = d
                    .text()
                    .trim()
                    .parse()
                    .map_err(|_| Error::Bad(format!("<{name}> is not a number")))?;
                d.set_text(&(old * by as f64).to_string());
            }
        }
    }
    if found {
        Ok(())
    } else {
        Err(Error::Bad("the score has no <divisions>".into()))
    }
}

/// The next voice starts with a `<backup>` to the bar's start: keep it there.
fn fix_backup(m: &mut Element, after: usize, delta: i64) {
    let next = m.children.iter_mut().skip(after).find_map(|n| match n {
        Node::El(e) if e.name == "backup" => e.child_mut("duration"),
        _ => None,
    });
    if let Some(d) = next {
        let old: i64 = d.text().trim().parse().unwrap_or(0);
        d.set_text(&(old + delta).max(0).to_string());
    }
}

/// Beams no longer fit when lengths change; the drawing makes new flags.
fn unbeam(m: &mut Element) {
    for n in m.elements_mut().filter(|e| e.name == "note") {
        n.remove(&["beam"]);
    }
}

/// Multiply the length of a note (and its chord) by `num / den`.
fn scale(part: &mut Element, at: NoteRef, num: u64, den: u64) -> Result<(), Error> {
    let duration = |n: &Element| -> Result<u64, Error> {
        n.child_text("duration")
            .and_then(|t| t.parse().ok())
            .ok_or_else(|| Error::Bad("this note has no length of its own".into()))
    };
    let mut old = duration(note(part, at)?)?;
    if !(old.saturating_mul(num)).is_multiple_of(den) {
        refine(part, den)?;
        old = duration(note(part, at)?)?;
    }
    let new = old
        .checked_mul(num)
        .ok_or_else(|| Error::Bad("note too long".into()))?
        / den;
    let m = measure(part, at)?;
    let group = chord(m, at)?;
    for &i in &group {
        if let Some(Node::El(n)) = m.children.get_mut(i)
            && let Some(d) = n.child_mut("duration")
        {
            d.set_text(&new.to_string());
        }
    }
    let last = group.last().map_or(0, |i| i + 1);
    fix_backup(m, last, new as i64 - old as i64);
    unbeam(m);
    Ok(())
}

/// Run `f` on a note and the others in its chord.
fn for_chord(part: &mut Element, at: NoteRef, f: impl Fn(&mut Element)) -> Result<(), Error> {
    let m = measure(part, at)?;
    for i in chord(m, at)? {
        if let Some(Node::El(n)) = m.children.get_mut(i) {
            f(n);
        }
    }
    Ok(())
}

fn change_type(part: &mut Element, at: NoteRef, by: isize) -> Result<(), Error> {
    let kind = note(part, at)?.child_text("type").unwrap_or_default();
    let new = TYPES
        .iter()
        .position(|t| *t == kind)
        .and_then(|i| TYPES.get(i.checked_add_signed(by)?))
        .ok_or_else(|| Error::Bad("this length can't change that way".into()))?;
    let (num, den) = if by < 0 { (2, 1) } else { (1, 2) };
    scale(part, at, num, den)?;
    for_chord(part, at, |n| {
        if let Some(t) = n.child_mut("type") {
            t.set_text(new);
        }
    })
}

fn dot(part: &mut Element, at: NoteRef) -> Result<(), Error> {
    let n = note(part, at)?;
    if !n.has("type") {
        return Err(Error::Bad("this length can't have a dot".into()));
    }
    match n.all("dot").count() {
        0 => {
            scale(part, at, 3, 2)?;
            for_chord(part, at, |n| {
                insert_after(n, &["type"], Element::new("dot"))
            })
        }
        1 => {
            scale(part, at, 2, 3)?;
            for_chord(part, at, |n| n.remove(&["dot"]))
        }
        _ => Err(Error::Bad("only one dot can be changed".into())),
    }
}

fn repeat(part: &mut Element, at: NoteRef) -> Result<(), Error> {
    let mut copy = note(part, at)?.clone();
    let length: i64 = copy
        .child_text("duration")
        .and_then(|t| t.parse().ok())
        .ok_or_else(|| Error::Bad("this note has no length of its own".into()))?;
    copy.attrs.clear();
    copy.remove(&["chord", "tie", "beam", "notations", "lyric"]);
    let m = measure(part, at)?;
    let after = chord(m, at)?.last().map_or(0, |i| i + 1);
    m.children.insert(after, Node::El(copy));
    fix_backup(m, after + 1, length);
    unbeam(m);
    Ok(())
}

fn remove(part: &mut Element, at: NoteRef) -> Result<(), Error> {
    let length = int(note(part, at)?, "duration");
    let m = measure(part, at)?;
    let group = chord(m, at)?;
    let head = group.first().copied().unwrap_or(0);
    let place = m
        .children
        .iter()
        .enumerate()
        .filter(|(_, n)| matches!(n, Node::El(e) if e.name == "note"))
        .nth(at.note)
        .map(|(i, _)| i)
        .ok_or_else(|| missing(at))?;
    // The next note of the chord takes over as the one that moves time on.
    if place == head
        && let Some(&next) = group.get(1)
        && let Some(Node::El(n)) = m.children.get_mut(next)
    {
        n.remove(&["chord"]);
    }
    m.children.remove(place);
    if group.len() == 1 {
        fix_backup(m, place, -length);
    }
    unbeam(m);
    Ok(())
}
