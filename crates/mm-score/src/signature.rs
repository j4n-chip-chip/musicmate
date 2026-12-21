//! Commands for key and time signatures (T3.1).

use crate::Error;
use crate::command::{bad, child_in_order, part};
use crate::edit::{key_alter, measures, text_element};
use crate::xml::{Element, Node};

/// Order of the children of `<attributes>`.
const ATTRIBUTES: [&str; 11] = [
    "footnote",
    "level",
    "divisions",
    "key",
    "time",
    "staves",
    "part-symbol",
    "instruments",
    "clef",
    "staff-details",
    "transpose",
];

/// The `<attributes>` at the start of a bar, made if missing.
fn bar_start(m: &mut Element) -> Result<&mut Element, Error> {
    let first_note = m
        .children
        .iter()
        .position(|n| matches!(n, Node::El(e) if e.name == "note"))
        .unwrap_or(m.children.len());
    let found = m
        .children
        .iter()
        .take(first_note)
        .position(|n| matches!(n, Node::El(e) if e.name == "attributes"));
    let at = found.unwrap_or_else(|| {
        let after_print = m
            .children
            .iter()
            .position(|n| matches!(n, Node::El(e) if e.name != "print"))
            .unwrap_or(m.children.len());
        m.children
            .insert(after_print, Node::El(Element::new("attributes")));
        after_print
    });
    match m.children.get_mut(at) {
        Some(Node::El(a)) => Ok(a),
        _ => Err(bad("no such bar")),
    }
}

/// The key in force at the start of a bar.
fn key_before(part: &Element, measure: usize) -> i64 {
    let mut fifths = 0;
    for (i, m) in part.all("measure").enumerate().take(measure + 1) {
        for e in m.elements() {
            if i == measure && e.name == "note" {
                return fifths;
            }
            if let Some(k) = e.child("key").filter(|k| k.has("fifths")) {
                fifths = crate::edit::int(k, "fifths");
            }
        }
    }
    fifths
}

pub(crate) fn key(doc: &mut Element, measure: usize, fifths: i64) -> Result<(), Error> {
    let first = key_before(part(doc, 0)?, measure);
    let by = fifths - first;
    let parts: Vec<&mut Element> = doc.elements_mut().filter(|e| e.name == "part").collect();
    let mut changes = Vec::new();
    for p in &parts {
        let new = key_before(p, measure) + by;
        if !(-7..=7).contains(&new) || p.all("measure").count() <= measure {
            return Err(bad("this key does not fit every part"));
        }
        changes.push(new);
    }
    for (p, new) in parts.into_iter().zip(changes) {
        let m = measures(p).nth(measure).ok_or_else(|| bad("no such bar"))?;
        let mut k = Element::new("key");
        k.children
            .push(Node::El(text_element("fifths", &new.to_string())));
        let a = bar_start(m)?;
        a.remove(&["key"]);
        let slot = child_in_order(a, "key", &ATTRIBUTES).ok_or_else(|| bad("no such bar"))?;
        *slot = k;
        respell(p, measure, new);
    }
    Ok(())
}

/// Give every note without its own sign the pitch the new key asks for,
/// up to the next key change. A sign earlier in the bar still counts, and a
/// tied note keeps the pitch of the note it is tied from.
fn respell(part: &mut Element, from: usize, fifths: i64) {
    let mut tied: Vec<(String, String, i64)> = Vec::new();
    for (i, m) in measures(part).enumerate().skip(from) {
        let mut signs: Vec<(String, String, i64)> = Vec::new();
        for e in m.elements_mut() {
            if i > from && e.child("key").is_some_and(|k| k.has("fifths")) {
                return;
            }
            if e.name != "note" {
                continue;
            }
            let shown = e.has("accidental");
            let ties: Vec<String> = e
                .all("tie")
                .filter_map(|t| t.attr("type").map(str::to_string))
                .collect();
            let Some(pitch) = e.child_mut("pitch") else {
                continue;
            };
            let step = pitch.child_text("step").unwrap_or_default();
            let octave = pitch.child_text("octave").unwrap_or_default();
            let line = |x: &&(String, String, i64)| x.0 == step && x.1 == octave;
            let old = crate::edit::int(pitch, "alter");
            let held = ties
                .iter()
                .any(|t| t == "stop")
                .then(|| tied.iter().rev().find(line).map(|x| x.2))
                .flatten();
            let alter = if shown {
                signs.push((step.clone(), octave.clone(), old));
                old
            } else {
                held.or_else(|| signs.iter().rev().find(line).map(|x| x.2))
                    .unwrap_or_else(|| key_alter(fifths, &step))
            };
            if alter != old {
                crate::edit::set_alter(pitch, alter);
            }
            if ties.iter().any(|t| t == "start") {
                tied.push((step, octave, alter));
            }
        }
    }
}

pub(crate) fn time(
    doc: &mut Element,
    measure: usize,
    beats: u8,
    beat_type: u8,
) -> Result<(), Error> {
    if !(1..=32).contains(&beats) || ![1, 2, 4, 8, 16, 32].contains(&beat_type) {
        return Err(bad("this is not a time signature"));
    }
    let mut changed = false;
    for p in doc.elements_mut().filter(|e| e.name == "part") {
        let Some(m) = measures(p).nth(measure) else {
            continue;
        };
        let mut t = Element::new("time");
        t.children
            .push(Node::El(text_element("beats", &beats.to_string())));
        t.children
            .push(Node::El(text_element("beat-type", &beat_type.to_string())));
        let a = bar_start(m)?;
        a.remove(&["time"]);
        if let Some(slot) = child_in_order(a, "time", &ATTRIBUTES) {
            *slot = t;
            changed = true;
        }
    }
    if changed {
        Ok(())
    } else {
        Err(bad("no such bar"))
    }
}
