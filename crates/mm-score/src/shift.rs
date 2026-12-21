//! Moving a whole part by an interval (T2.7): notes, key signatures,
//! chord symbols and shown accidentals. Exact whole-number math.

use crate::edit::{STEPS, insert_after, int, measures, text_element};
use crate::xml::{Element, Node};
use crate::{Error, Score};

/// Half steps of each letter above C.
const HALF_STEPS: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
/// Letter steps of 0..=11 half steps when a file does not say.
const USUAL_STEPS: [i32; 12] = [0, 1, 1, 2, 2, 3, 3, 4, 5, 5, 6, 6];

/// A distance: letter steps and half steps, up (+) or down (-).
/// A major second up is `Shift { steps: 1, semitones: 2 }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Shift {
    /// Letter steps (lines and spaces).
    pub steps: i32,
    /// Half steps.
    pub semitones: i32,
}

impl Shift {
    /// How many sharps this adds to a key signature (flats if below 0).
    ///
    /// ```
    /// use mm_score::Shift;
    /// assert_eq!(Shift { steps: 1, semitones: 2 }.fifths(), 2); // C major to D major
    /// assert_eq!(Shift { steps: 2, semitones: 3 }.fifths(), -3); // C major to E-flat major
    /// ```
    pub fn fifths(self) -> i32 {
        7 * self.semitones - 12 * self.steps
    }
}

impl std::ops::Add for Shift {
    type Output = Shift;
    fn add(self, o: Shift) -> Shift {
        Shift {
            steps: self.steps + o.steps,
            semitones: self.semitones + o.semitones,
        }
    }
}

impl std::ops::Neg for Shift {
    type Output = Shift;
    fn neg(self) -> Shift {
        Shift {
            steps: -self.steps,
            semitones: -self.semitones,
        }
    }
}

/// What is in force at some place in a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Section {
    /// Key signature: sharps (+) or flats (-).
    pub fifths: i32,
    /// From written to sounding pitch (zero unless a transposing instrument).
    pub sounds: Shift,
}

impl Score {
    /// This score with one part moved. `choose` gives the distance for each
    /// section (it is asked again when the key or the instrument changes).
    ///
    /// ```
    /// use mm_score::{Score, Shift};
    /// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/repeats.musicxml")).unwrap();
    /// let score = Score::from_musicxml(&xml).unwrap();
    /// let up = Shift { steps: 1, semitones: 2 };
    /// let moved = score.shift_part(0, |_| up).unwrap();
    /// assert_eq!(mm_score::playback(&moved, 1.0).notes[0].key, 74); // C5 to D5
    /// assert_eq!(moved.shift_part(0, |_| -up).unwrap(), score);
    /// ```
    pub fn shift_part(
        &self,
        part: usize,
        choose: impl Fn(Section) -> Shift,
    ) -> Result<Score, Error> {
        let mut doc = self.doc.clone();
        let p = nth_part(&mut doc, part)?;
        let mut now = Section::default();
        let mut by = choose(now);
        let mut key_seen = false;
        for e in measures(p).flat_map(Element::elements_mut) {
            match e.name.as_str() {
                "attributes" => {
                    if let Some(k) = e.child("key").filter(|k| k.has("fifths")) {
                        now.fifths = int(k, "fifths") as i32;
                    }
                    if let Some(t) = e.child("transpose") {
                        now.sounds = read_transpose(t);
                    }
                    by = choose(now);
                    for k in e.elements_mut().filter(|k| k.name == "key") {
                        k.remove(&["cancel"]);
                        if let Some(f) = k.child_mut("fifths") {
                            let old: i32 = f.text().trim().parse().unwrap_or(0);
                            f.set_text(&(old + by.fifths()).to_string());
                            key_seen = true;
                        }
                    }
                }
                "note" => shift_note(e, by),
                "harmony" => {
                    for (what, step, alter) in [
                        ("root", "root-step", "root-alter"),
                        ("bass", "bass-step", "bass-alter"),
                    ] {
                        for x in e.elements_mut().filter(|x| x.name == what) {
                            shift_letter(x, step, alter, None, by);
                        }
                    }
                }
                _ => {}
            }
        }
        // No key signature means C major; the moved part may need one.
        let fifths = choose(Section::default()).fifths();
        if !key_seen && fifths != 0 {
            let mut key = Element::new("key");
            key.children
                .push(Node::El(text_element("fifths", &fifths.to_string())));
            insert_after(first_attributes(p)?, &["divisions"], key);
        }
        Score::from_doc(doc)
    }

    /// This score with one part written for an instrument: its name, the
    /// distance from written to sounding pitch, and (for one-staff parts)
    /// its clef sign and line. The notes do not move; see [`Score::shift_part`].
    ///
    /// ```
    /// use mm_score::{Score, Shift};
    /// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/repeats.musicxml")).unwrap();
    /// let score = Score::from_musicxml(&xml).unwrap();
    /// let sounds = Shift { steps: -1, semitones: -2 };
    /// let s = score.set_instrument(0, Some("Clarinet in Bb"), sounds, None).unwrap();
    /// assert_eq!(s.parts[0].name, "Clarinet in Bb");
    /// assert_eq!(mm_score::playback(&s, 1.0).notes[0].key, 70); // written C5 sounds B-flat 4
    /// ```
    pub fn set_instrument(
        &self,
        part: usize,
        name: Option<&str>,
        sounds: Shift,
        clef: Option<(&str, u8)>,
    ) -> Result<Score, Error> {
        let mut doc = self.doc.clone();
        let id = nth_part(&mut doc, part)?
            .attr("id")
            .unwrap_or_default()
            .to_string();
        if let Some(name) = name
            && let Some(p) = doc.child_mut("part-list").and_then(|l| {
                l.elements_mut()
                    .find(|p| p.name == "score-part" && p.attr("id") == Some(id.as_str()))
            })
        {
            // The long name replaces every other form of the old one.
            p.remove(&[
                "part-name-display",
                "part-abbreviation",
                "part-abbreviation-display",
            ]);
            if let Some(n) = p.child_mut("part-name") {
                n.set_text(name);
            }
        }
        let p = nth_part(&mut doc, part)?;
        let one_staff = !p
            .all("measure")
            .flat_map(|m| m.all("attributes"))
            .any(|a| a.child_text("staves").is_some_and(|s| s != "1"));
        let clef = clef.filter(|_| one_staff);
        for m in measures(p) {
            for a in m.elements_mut().filter(|e| e.name == "attributes") {
                a.remove(&["transpose"]);
                if clef.is_some() {
                    a.remove(&["clef"]);
                }
            }
        }
        let a = first_attributes(p)?;
        const BEFORE_CLEF: [&str; 6] = [
            "divisions",
            "key",
            "time",
            "staves",
            "part-symbol",
            "instruments",
        ];
        if let Some((sign, line)) = clef {
            let mut c = Element::new("clef");
            c.children.push(Node::El(text_element("sign", sign)));
            c.children
                .push(Node::El(text_element("line", &line.to_string())));
            insert_after(a, &BEFORE_CLEF, c);
        }
        if sounds != Shift::default() {
            let octaves = sounds.semitones / 12;
            let mut t = Element::new("transpose");
            let mut put = |name: &str, v: i32| {
                t.children
                    .push(Node::El(text_element(name, &v.to_string())));
            };
            put("diatonic", sounds.steps - 7 * octaves);
            put("chromatic", sounds.semitones - 12 * octaves);
            if octaves != 0 {
                put("octave-change", octaves);
            }
            let mut before = BEFORE_CLEF.to_vec();
            before.extend(["clef", "staff-details"]);
            insert_after(a, &before, t);
        }
        Score::from_doc(doc)
    }

    /// The key and instrument at the start of a part.
    ///
    /// ```
    /// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/clarinet-bb.musicxml")).unwrap();
    /// let start = mm_score::Score::from_musicxml(&xml).unwrap().start(0);
    /// assert_eq!((start.fifths, start.sounds.semitones), (2, -2));
    /// ```
    pub fn start(&self, part: usize) -> Section {
        let mut s = Section::default();
        let Some(first) = self
            .doc
            .all("part")
            .nth(part)
            .and_then(|p| p.child("measure"))
        else {
            return s;
        };
        for e in first.elements().take_while(|e| e.name != "note") {
            if let Some(k) = e.child("key").filter(|k| k.has("fifths")) {
                s.fifths = int(k, "fifths") as i32;
            }
            if let Some(t) = e.child("transpose") {
                s.sounds = read_transpose(t);
            }
        }
        s
    }
}

fn nth_part(doc: &mut Element, part: usize) -> Result<&mut Element, Error> {
    doc.elements_mut()
        .filter(|e| e.name == "part")
        .nth(part)
        .ok_or_else(|| Error::Bad(format!("no part {part}")))
}

/// The `<attributes>` at the start of the part, made if missing.
fn first_attributes(part: &mut Element) -> Result<&mut Element, Error> {
    let m = measures(part)
        .next()
        .ok_or_else(|| Error::Bad("a part without bars".into()))?;
    let at = m
        .elements()
        .take_while(|e| e.name != "note")
        .any(|e| e.name == "attributes");
    if !at {
        m.children.insert(0, Node::El(Element::new("attributes")));
    }
    m.child_mut("attributes")
        .ok_or_else(|| Error::Bad("a bar without attributes".into()))
}

fn read_transpose(t: &Element) -> Shift {
    let octaves = int(t, "octave-change") as i32;
    let half = int(t, "chromatic") as i32;
    let steps = if t.has("diatonic") {
        int(t, "diatonic") as i32
    } else {
        let usual = USUAL_STEPS[(half.unsigned_abs() % 12) as usize];
        half.signum() * (usual + 7 * (half.abs() / 12))
    };
    Shift {
        steps: steps + 7 * octaves,
        semitones: half + 12 * octaves,
    }
}

/// Move one letter (with its octave, if it has one). Gives the new number
/// of sharps, and whether the note had to be spelled with another letter.
fn shift_letter(
    e: &mut Element,
    step: &str,
    alter: &str,
    octave: Option<&str>,
    by: Shift,
) -> Option<(f64, bool)> {
    let letter = e.child_text(step)?;
    let place = STEPS.iter().position(|s| *s == letter)? as i32;
    let sharps: f64 = e
        .child_text(alter)
        .and_then(|t| t.parse().ok())
        .unwrap_or(0.0);
    let height = |line: i32| 12 * line.div_euclid(7) + HALF_STEPS[line.rem_euclid(7) as usize];
    let old_line = 7 * octave.map_or(0, |o| int(e, o) as i32) + place;
    let target = f64::from(height(old_line) + by.semitones) + sharps;
    let mut line = old_line + by.steps;
    let mut new = target - f64::from(height(line));
    let respelled = new.abs() > 2.0;
    // No triple sharps or flats: use the letter next to it.
    while new.abs() > 2.0 {
        line += new.signum() as i32;
        new = target - f64::from(height(line));
    }
    e.child_mut(step)?
        .set_text(STEPS[line.rem_euclid(7) as usize]);
    // Keep an explicit 0 (it was there for a reason), else leave it out.
    let explicit = e.has(alter) && sharps == 0.0;
    e.remove(&[alter]);
    if new != 0.0 || explicit {
        insert_after(e, &[step], text_element(alter, &(new + 0.0).to_string()));
    }
    if let Some(o) = octave.and_then(|o| e.child_mut(o)) {
        o.set_text(&line.div_euclid(7).to_string());
    }
    Some((new, respelled))
}

fn shift_note(n: &mut Element, by: Shift) {
    let Some((sharps, respelled)) = n
        .child_mut("pitch")
        .and_then(|p| shift_letter(p, "step", "alter", Some("octave"), by))
    else {
        return;
    };
    let Some(sign) = crate::edit::accidental(sharps) else {
        return; // a quarter tone keeps its own sign
    };
    if let Some(a) = n.child_mut("accidental") {
        a.set_text(sign);
    } else if respelled {
        insert_after(
            n,
            &crate::edit::BEFORE_ACCIDENTAL,
            text_element("accidental", sign),
        );
    }
}
