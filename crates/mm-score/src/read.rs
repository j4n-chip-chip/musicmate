//! Turn the XML tree into the score model.

use crate::Error;
use crate::model::{Fraction, Item, Jump, Measure, Note, Part, Pitch};
use crate::xml::{Element, Node};

fn num<T: std::str::FromStr>(e: &Element, child: &str) -> Result<Option<T>, Error> {
    e.child_text(child)
        .map(|t| {
            t.parse::<T>()
                .map_err(|_| Error::Bad(format!("<{child}> is not a number: {t:?}")))
        })
        .transpose()
}

fn finite(v: Option<f64>, what: &str) -> Result<Option<f64>, Error> {
    match v {
        Some(x) if !x.is_finite() => Err(Error::Bad(format!("{what} is not a number"))),
        other => Ok(other),
    }
}

/// Tempo from a `tempo` attribute (on `<sound>`), if any.
fn tempo(e: &Element) -> Result<Option<Item>, Error> {
    let Some(t) = e.attr("tempo") else {
        return Ok(None);
    };
    let v = t
        .trim()
        .parse::<f64>()
        .map_err(|_| Error::Bad(format!("tempo {t:?}")))?;
    Ok(finite(Some(v), "tempo")?.map(Item::Tempo))
}

/// Turn a timewise score (measures holding parts) into partwise (parts holding measures).
pub(crate) fn to_partwise(root: Element) -> Element {
    let mut out = Element {
        name: "score-partwise".into(),
        attrs: root.attrs,
        children: Vec::new(),
    };
    let mut parts: Vec<Element> = Vec::new();
    for node in root.children {
        let Node::El(measure) = node else {
            // Two text pieces around a removed measure become one, as they would on re-reading.
            match (out.children.last_mut(), &node) {
                (Some(Node::Text(t)), Node::Text(more)) => t.push_str(more),
                _ => out.children.push(node),
            }
            continue;
        };
        if measure.name != "measure" {
            out.children.push(Node::El(measure));
            continue;
        }
        for p in measure.elements().filter(|e| e.name == "part") {
            let id = p.attr("id").unwrap_or_default();
            let at = match parts.iter().position(|x| x.attr("id") == Some(id)) {
                Some(i) => i,
                None => {
                    parts.push(Element {
                        name: "part".into(),
                        attrs: p.attrs.clone(),
                        children: Vec::new(),
                    });
                    parts.len() - 1
                }
            };
            let m = Element {
                name: "measure".into(),
                attrs: measure.attrs.clone(),
                children: p.children.clone(),
            };
            if let Some(part) = parts.get_mut(at) {
                part.children.push(Node::El(m));
            }
        }
    }
    out.children.extend(parts.into_iter().map(Node::El));
    out
}

pub(crate) fn title(root: &Element) -> String {
    root.child("work")
        .and_then(|w| w.child_text("work-title"))
        .or_else(|| root.child_text("movement-title"))
        .unwrap_or_default()
}

pub(crate) fn composer(root: &Element) -> String {
    root.child("identification")
        .and_then(|i| {
            i.all("creator")
                .find(|c| c.attr("type") == Some("composer"))
        })
        .map(|c| c.text().trim().to_string())
        .unwrap_or_default()
}

pub(crate) fn parts(root: &Element) -> Result<Vec<Part>, Error> {
    let names = root.child("part-list");
    root.all("part")
        .map(|p| {
            let id = p.attr("id").unwrap_or_default().to_string();
            let name = names
                .and_then(|l| {
                    l.all("score-part")
                        .find(|s| s.attr("id") == Some(id.as_str()))
                })
                .and_then(|s| s.child_text("part-name"))
                .unwrap_or_default();
            let mut divisions = 1u64;
            let measures = p
                .all("measure")
                .map(|m| measure(m, &mut divisions))
                .collect::<Result<_, _>>()?;
            Ok(Part { id, name, measures })
        })
        .collect()
}

fn measure(m: &Element, divisions: &mut u64) -> Result<Measure, Error> {
    let mut items = Vec::new();
    for e in m.elements() {
        match e.name.as_str() {
            "attributes" => attributes(e, divisions, &mut items)?,
            "note" => items.push(Item::Note(note(e, *divisions)?)),
            "backup" => items.push(Item::Backup(length(e, *divisions)?)),
            "forward" => items.push(Item::Forward {
                duration: length(e, *divisions)?,
                voice: e.child_text("voice").unwrap_or_else(|| "1".into()),
            }),
            "direction" => direction(e, &mut items)?,
            "sound" => sound(e, &mut items)?,
            "harmony" => items.extend(harmony(e)?),
            "barline" => items.push(barline(e)),
            _ => {}
        }
    }
    Ok(Measure {
        number: m.attr("number").unwrap_or_default().to_string(),
        implicit: m.attr("implicit") == Some("yes"),
        items,
    })
}

fn length(e: &Element, divisions: u64) -> Result<Fraction, Error> {
    let d: u64 = num(e, "duration")?.unwrap_or(0);
    Ok(Fraction::new(d, divisions.saturating_mul(4)))
}

fn attributes(a: &Element, divisions: &mut u64, items: &mut Vec<Item>) -> Result<(), Error> {
    if let Some(d) = num::<u64>(a, "divisions")? {
        if d == 0 {
            return Err(Error::Bad("divisions must be above 0".into()));
        }
        *divisions = d;
    }
    for k in a.all("key") {
        if let Some(fifths) = num(k, "fifths")? {
            items.push(Item::Key {
                fifths,
                mode: k.child_text("mode"),
            });
        }
    }
    for t in a.all("time") {
        if let (Some(beats), Some(beat_type)) = (t.child_text("beats"), t.child_text("beat-type")) {
            items.push(Item::Time { beats, beat_type });
        }
    }
    if let Some(s) = num(a, "staves")? {
        items.push(Item::Staves(s));
    }
    for c in a.all("clef") {
        let staff = c.attr("number").map_or(Ok(1), |n| {
            n.trim()
                .parse()
                .map_err(|_| Error::Bad(format!("clef number {n:?}")))
        })?;
        items.push(Item::Clef {
            staff,
            sign: c.child_text("sign").unwrap_or_default(),
            line: num(c, "line")?,
        });
    }
    for t in a.all("transpose") {
        items.push(Item::Transpose {
            diatonic: num(t, "diatonic")?.unwrap_or(0),
            chromatic: num(t, "chromatic")?.unwrap_or(0),
            octave_change: num(t, "octave-change")?.unwrap_or(0),
        });
    }
    Ok(())
}

fn note(n: &Element, divisions: u64) -> Result<Note, Error> {
    let pitch = match n.child("pitch") {
        Some(p) => {
            let step = p.child_text("step").unwrap_or_default();
            let step = match step.as_str() {
                "A" | "B" | "C" | "D" | "E" | "F" | "G" => step.chars().next().unwrap_or('C'),
                _ => return Err(Error::Bad(format!("note step {step:?}"))),
            };
            let alter = finite(num(p, "alter")?, "alter")?.unwrap_or(0.0);
            let octave =
                num(p, "octave")?.ok_or_else(|| Error::Bad("note without octave".into()))?;
            Some(Pitch {
                step,
                alter,
                octave,
            })
        }
        None => None,
    };
    let ties = |t: &str| {
        n.all("tie").any(|x| x.attr("type") == Some(t))
            || n.all("notations")
                .flat_map(|x| x.all("tied"))
                .any(|x| x.attr("type") == Some(t))
    };
    let attr = |e: &Element, k: &str| e.attr(k).unwrap_or_default().to_string();
    Ok(Note {
        pitch,
        duration: length(n, divisions)?,
        grace: n.has("grace"),
        chord: n.has("chord"),
        voice: n.child_text("voice").unwrap_or_else(|| "1".into()),
        staff: num(n, "staff")?.unwrap_or(1),
        dots: u8::try_from(n.all("dot").count()).unwrap_or(u8::MAX),
        kind: n.child_text("type"),
        tie_start: ties("start"),
        tie_stop: ties("stop"),
        slurs: n
            .all("notations")
            .flat_map(|x| x.all("slur"))
            .map(|s| (attr(s, "type"), s.attr("number").unwrap_or("1").to_string()))
            .collect(),
        lyrics: n
            .all("lyric")
            .map(|l| {
                (
                    l.attr("number").unwrap_or("1").to_string(),
                    l.all("text").map(Element::text).collect(),
                )
            })
            .collect(),
    })
}

fn direction(d: &Element, items: &mut Vec<Item>) -> Result<(), Error> {
    for t in d.all("direction-type") {
        for e in t.elements() {
            match e.name.as_str() {
                "dynamics" => items.extend(e.elements().map(|x| Item::Dynamics(x.name.clone()))),
                "wedge" => items.push(Item::Wedge(e.attr("type").unwrap_or_default().to_string())),
                "words" => items.push(Item::Words(e.text())),
                _ => {}
            }
        }
    }
    if let Some(s) = d.child("sound") {
        sound(s, items)?;
    }
    Ok(())
}

/// Tempo and road signs from a `<sound>` element.
fn sound(s: &Element, items: &mut Vec<Item>) -> Result<(), Error> {
    items.extend(tempo(s)?);
    let name = |k: &str| s.attr(k).map(str::to_string);
    items.extend(name("segno").map(|n| Item::Jump(Jump::Segno(n))));
    items.extend(name("coda").map(|n| Item::Jump(Jump::Coda(n))));
    if s.attr("dacapo") == Some("yes") {
        items.push(Item::Jump(Jump::DaCapo));
    }
    items.extend(name("dalsegno").map(|n| Item::Jump(Jump::DalSegno(n))));
    items.extend(name("tocoda").map(|n| Item::Jump(Jump::ToCoda(n))));
    if s.attr("fine").is_some() {
        items.push(Item::Jump(Jump::Fine));
    }
    Ok(())
}

fn harmony(h: &Element) -> Result<Option<Item>, Error> {
    let Some(root) = h.child("root") else {
        return Ok(None);
    };
    let Some(step) = root.child_text("root-step").and_then(|s| s.chars().next()) else {
        return Ok(None);
    };
    Ok(Some(Item::Harmony {
        root: step,
        alter: finite(num(root, "root-alter")?, "root-alter")?.unwrap_or(0.0),
        kind: h.child_text("kind").unwrap_or_default(),
    }))
}

fn barline(b: &Element) -> Item {
    let a = |e: &Element, k: &str| e.attr(k).unwrap_or_default().to_string();
    Item::Barline {
        location: b.attr("location").unwrap_or("right").to_string(),
        style: b.child_text("bar-style"),
        repeat: b.child("repeat").map(|r| a(r, "direction")),
        ending: b.child("ending").map(|e| (a(e, "number"), a(e, "type"))),
    }
}
