//! Commands for the marks around notes (T3.1): ties, slurs, dynamics,
//! words, chord symbols and tempo.

use crate::command::{bad, child_in_order, clean};
use crate::edit::{chord as chord_of, insert_after, measures, note, text_element};
use crate::xml::{Element, Node};
use crate::{Error, NoteRef};

/// Order of the children of a `<note>` around the marks we add.
const NOTE: [&str; 19] = [
    "grace",
    "cue",
    "chord",
    "pitch",
    "unpitched",
    "rest",
    "duration",
    "tie",
    "instrument",
    "voice",
    "type",
    "dot",
    "accidental",
    "time-modification",
    "stem",
    "staff",
    "beam",
    "notations",
    "lyric",
];

fn typed(name: &str, value: &str) -> Element {
    let mut e = Element::new(name);
    e.attrs.push(("type".into(), value.into()));
    e
}

/// Every note of a part, in file order.
fn all_notes(part: &mut Element) -> Vec<NoteRef> {
    measures(part)
        .enumerate()
        .flat_map(|(measure, m)| {
            (0..m.all("note").count()).map(move |note| NoteRef {
                part: 0,
                measure,
                note,
            })
        })
        .collect()
}

fn pitch_of(n: &Element) -> Option<[String; 3]> {
    let p = n.child("pitch")?;
    Some(["step", "alter", "octave"].map(|x| p.child_text(x).unwrap_or_default()))
}

fn voice_of(n: &Element) -> String {
    n.child_text("voice").unwrap_or_else(|| "1".into())
}

/// Add or take away one end of a tie.
fn set_tie(n: &mut Element, end: &str, on: bool) {
    let other = |c: &Node, name: &str| !matches!(c, Node::El(e) if e.name == name && e.attr("type") == Some(end));
    n.children.retain(|c| other(c, "tie"));
    if let Some(x) = n.child_mut("notations") {
        x.children.retain(|c| other(c, "tied"));
    }
    if on {
        insert_after(n, &["pitch", "duration", "tie"], typed("tie", end));
        if let Some(x) = child_in_order(n, "notations", &NOTE) {
            x.children.push(Node::El(typed("tied", end)));
        }
    }
    n.children
        .retain(|c| !matches!(c, Node::El(e) if e.name == "notations" && e.children.is_empty()));
}

fn has_tie(n: &Element, end: &str) -> bool {
    n.all("tie").any(|t| t.attr("type") == Some(end))
        || n.all("notations")
            .flat_map(|x| x.all("tied"))
            .any(|t| t.attr("type") == Some(end))
}

pub(crate) fn tie(part: &mut Element, at: NoteRef) -> Result<(), Error> {
    let first = note(part, at)?;
    let pitch = pitch_of(first).ok_or_else(|| bad("a rest can't be tied"))?;
    let voice = voice_of(first);
    let on = !has_tie(first, "start");
    // The next note or rest of the same voice (not one that sounds with this one).
    let mut next = None;
    for other in all_notes(part)
        .into_iter()
        .filter(|n| (n.measure, n.note) > (at.measure, at.note))
    {
        let n = note(part, other)?;
        if voice_of(n) != voice || n.has("chord") {
            continue;
        }
        // Look through the whole of that chord for the same pitch.
        let m = measures(part)
            .nth(other.measure)
            .ok_or_else(|| bad("no such bar"))?;
        let group = chord_of(m, other)?;
        next = group
            .into_iter()
            .find(|&i| {
                matches!(m.children.get(i), Some(Node::El(n)) if pitch_of(n).as_ref() == Some(&pitch))
            })
            .map(|i| (other.measure, i));
        break;
    }
    let Some((measure, child)) = next else {
        return Err(bad("the next note is not the same pitch"));
    };
    if let Some(Node::El(n)) = measures(part)
        .nth(measure)
        .and_then(|m| m.children.get_mut(child))
    {
        set_tie(n, "stop", on);
    }
    set_tie(note(part, at)?, "start", on);
    Ok(())
}

fn slur_number(n: &Element, end: &str) -> Option<String> {
    n.all("notations")
        .flat_map(|x| x.all("slur"))
        .find(|s| s.attr("type") == Some(end))
        .map(|s| s.attr("number").unwrap_or("1").to_string())
}

fn remove_slur(n: &mut Element, end: &str, number: &str) {
    if let Some(x) = n.child_mut("notations") {
        x.children.retain(|c| {
            !matches!(c, Node::El(e) if e.name == "slur" && e.attr("type") == Some(end) && e.attr("number").unwrap_or("1") == number)
        });
    }
    n.children
        .retain(|c| !matches!(c, Node::El(e) if e.name == "notations" && e.children.is_empty()));
}

pub(crate) fn slur(part: &mut Element, from: NoteRef, to: NoteRef) -> Result<(), Error> {
    let later = |n: &NoteRef, than: NoteRef| (n.measure, n.note) > (than.measure, than.note);
    if let Some(number) = slur_number(note(part, from)?, "start") {
        for other in all_notes(part).into_iter().filter(|n| later(n, from)) {
            let n = note(part, other)?;
            if slur_number(n, "stop").as_deref() == Some(number.as_str()) {
                remove_slur(n, "stop", &number);
                break;
            }
        }
        remove_slur(note(part, from)?, "start", &number);
        return Ok(());
    }
    note(part, to)?;
    if !later(&to, from) {
        return Err(bad("a slur goes from a note to a later note"));
    }
    // A number no other slur running through this stretch uses.
    let (mut open, mut used) = (Vec::new(), Vec::new());
    for other in all_notes(part) {
        if later(&other, to) {
            break;
        }
        let marks: Vec<(String, String)> = note(part, other)?
            .all("notations")
            .flat_map(|x| x.all("slur"))
            .map(|s| {
                (
                    s.attr("type").unwrap_or_default().to_string(),
                    s.attr("number").unwrap_or("1").to_string(),
                )
            })
            .collect();
        let inside = !later(&from, other);
        if inside {
            used.extend(open.iter().cloned());
            used.extend(marks.iter().map(|m| m.1.clone()));
        }
        for (kind, number) in marks {
            match kind.as_str() {
                "start" => open.push(number),
                "stop" => open.retain(|n| *n != number),
                _ => {}
            }
        }
    }
    let number = (1..=6)
        .map(|i| i.to_string())
        .find(|i| !used.contains(i))
        .ok_or_else(|| bad("too many slurs here"))?;
    for (at, end) in [(from, "start"), (to, "stop")] {
        let mut s = typed("slur", end);
        s.attrs.push(("number".into(), number.clone()));
        if let Some(x) = child_in_order(note(part, at)?, "notations", &NOTE) {
            x.children.push(Node::El(s));
        }
    }
    Ok(())
}

pub(crate) fn lyric(part: &mut Element, at: NoteRef, text: &str) -> Result<(), Error> {
    let text = clean(text)?;
    let n = note(part, at)?;
    if !n.has("pitch") && !text.is_empty() {
        return Err(bad("words go on a note"));
    }
    n.children.retain(
        |c| !matches!(c, Node::El(e) if e.name == "lyric" && e.attr("number").unwrap_or("1") == "1"),
    );
    if !text.is_empty() {
        let mut l = Element::new("lyric");
        l.attrs.push(("number".into(), "1".into()));
        l.children
            .push(Node::El(text_element("syllabic", "single")));
        l.children.push(Node::El(text_element("text", text)));
        insert_after(n, &NOTE, l);
    }
    Ok(())
}

/// Put `new` (or nothing) just before a note's chord, taking away what
/// `old` finds between the note before and this one.
fn before_note(
    part: &mut Element,
    at: NoteRef,
    old: impl Fn(&Element) -> bool,
    new: Option<Element>,
) -> Result<(), Error> {
    note(part, at)?;
    let m = measures(part)
        .nth(at.measure)
        .ok_or_else(|| bad("no such bar"))?;
    let mut place = *chord_of(m, at)?
        .first()
        .ok_or_else(|| bad("no such note"))?;
    let mut i = place;
    while i > 0 {
        i -= 1;
        match m.children.get(i) {
            Some(Node::El(e)) if ["note", "backup", "forward"].contains(&e.name.as_str()) => break,
            Some(Node::El(e)) if old(e) => {
                m.children.remove(i);
                place -= 1;
            }
            _ => {}
        }
    }
    if let Some(new) = new {
        m.children.insert(place, Node::El(new));
    }
    Ok(())
}

fn direction(inside: Element, place: &str) -> Element {
    let mut kind = Element::new("direction-type");
    kind.children.push(Node::El(inside));
    let mut d = Element::new("direction");
    d.attrs.push(("placement".into(), place.into()));
    d.children.push(Node::El(kind));
    d
}

/// A `<direction>` that holds this kind of mark.
fn is_mark(e: &Element, mark: &str) -> bool {
    e.name == "direction" && e.all("direction-type").any(|t| t.has(mark))
}

const DYNAMICS: [&str; 12] = [
    "pppp", "ppp", "pp", "p", "mp", "mf", "f", "ff", "fff", "ffff", "sf", "fp",
];

pub(crate) fn dynamic(part: &mut Element, at: NoteRef, mark: &str) -> Result<(), Error> {
    let new = if mark.is_empty() {
        None
    } else if DYNAMICS.contains(&mark) {
        let mut d = Element::new("dynamics");
        d.children.push(Node::El(Element::new(mark)));
        Some(direction(d, "below"))
    } else {
        return Err(bad("unknown dynamic mark"));
    };
    before_note(part, at, |e| is_mark(e, "dynamics"), new)
}

/// Chord kinds: what is typed after the letter, and the MusicXML name.
const KINDS: [(&str, &str); 13] = [
    ("", "major"),
    ("m", "minor"),
    ("7", "dominant"),
    ("maj7", "major-seventh"),
    ("m7", "minor-seventh"),
    ("dim", "diminished"),
    ("dim7", "diminished-seventh"),
    ("m7b5", "half-diminished"),
    ("aug", "augmented"),
    ("sus2", "suspended-second"),
    ("sus4", "suspended-fourth"),
    ("6", "major-sixth"),
    ("m6", "minor-sixth"),
];

fn harmony(name: &str) -> Result<Element, Error> {
    let unknown = || bad("write a chord like C, F#m or Bb7");
    let mut chars = name.chars();
    let step = chars.next().filter(|c| ('A'..='G').contains(c));
    let rest = chars.as_str();
    let (alter, suffix) = match rest.chars().next() {
        Some('#') => (1, &rest[1..]),
        Some('b') => (-1, &rest[1..]),
        _ => (0, rest),
    };
    let kind = KINDS.iter().find(|k| k.0 == suffix).ok_or_else(unknown)?.1;
    let mut root = Element::new("root");
    root.children.push(Node::El(text_element(
        "root-step",
        &step.ok_or_else(unknown)?.to_string(),
    )));
    if alter != 0 {
        root.children
            .push(Node::El(text_element("root-alter", &alter.to_string())));
    }
    let mut k = text_element("kind", kind);
    k.attrs.push(("text".into(), suffix.into()));
    let mut h = Element::new("harmony");
    h.children.push(Node::El(root));
    h.children.push(Node::El(k));
    Ok(h)
}

pub(crate) fn chord(part: &mut Element, at: NoteRef, name: &str) -> Result<(), Error> {
    let name = name.trim();
    let new = (!name.is_empty()).then(|| harmony(name)).transpose()?;
    before_note(part, at, |e| e.name == "harmony", new)
}

pub(crate) fn tempo(part: &mut Element, measure: usize, bpm: u32) -> Result<(), Error> {
    if !(20..=400).contains(&bpm) {
        return Err(bad("tempo is 20 to 400"));
    }
    let m = measures(part)
        .nth(measure)
        .ok_or_else(|| bad("no such bar"))?;
    // Take the bar's old tempo away, keeping other signs a <sound> may hold.
    for e in m.elements_mut() {
        if e.name == "sound" {
            e.attrs.retain(|a| a.0 != "tempo");
        }
        if let Some(s) = e.child_mut("sound") {
            s.attrs.retain(|a| a.0 != "tempo");
        }
    }
    m.children.retain(|c| {
        !matches!(c, Node::El(e) if is_mark(e, "metronome") || (e.name == "sound" && e.attrs.is_empty() && e.children.is_empty()))
    });
    let mut metronome = Element::new("metronome");
    metronome
        .children
        .push(Node::El(text_element("beat-unit", "quarter")));
    metronome
        .children
        .push(Node::El(text_element("per-minute", &bpm.to_string())));
    let mut d = direction(metronome, "above");
    let mut sound = Element::new("sound");
    sound.attrs.push(("tempo".into(), bpm.to_string()));
    d.children.push(Node::El(sound));
    let at = m
        .children
        .iter()
        .position(|n| matches!(n, Node::El(e) if e.name == "note"))
        .unwrap_or(m.children.len());
    m.children.insert(at, Node::El(d));
    Ok(())
}
