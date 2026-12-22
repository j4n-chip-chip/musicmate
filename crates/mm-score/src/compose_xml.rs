//! Writing timed notes down as MusicXML (see [`crate::write_melody`]).

use std::fmt::Write;

use crate::compose::{Event, Hints, LENGTHS, TimedNote, UNSURE_COLOR, key};
use crate::{Error, Score};

/// The score with one or two staves.
pub(crate) fn assemble(
    notes: &[TimedNote],
    staves: &[Vec<Event>],
    hints: &Hints,
    bpm: f64,
) -> Result<Score, Error> {
    if notes.is_empty() {
        return Err(Error::Bad("no notes were heard".into()));
    }
    let beats = hints.beats.clamp(1, 8);
    let bar = u32::from(beats) * 4;
    let fifths = key(notes);
    let written: Vec<Vec<String>> = staves
        .iter()
        .enumerate()
        .map(|(i, events)| {
            let staff = if staves.len() > 1 { i + 1 } else { 0 };
            staff_bars(events, bar, fifths, staff)
        })
        .collect();
    let mut out = format!(
        "<score-partwise version=\"4.0\"><work><work-title>{}</work-title></work>\
         <part-list><score-part id=\"P1\"><part-name>Melody</part-name></score-part></part-list>\
         <part id=\"P1\">",
        escape(&hints.title)
    );
    for i in 0..written.first().map_or(0, Vec::len) {
        let _ = write!(out, "<measure number=\"{}\">", i + 1);
        if i == 0 {
            opening(&mut out, fifths, beats, bpm, staves.len());
        }
        for (s, bars) in written.iter().enumerate() {
            if s > 0 {
                let _ = write!(out, "<backup><duration>{bar}</duration></backup>");
            }
            out.push_str(bars.get(i).map_or("", String::as_str));
        }
        out.push_str("</measure>");
    }
    out.push_str("</part></score-partwise>");
    Score::from_musicxml(&out)
}

/// The notes of one staff, bar by bar; the last bar is filled with rests.
fn staff_bars(events: &[Event], bar: u32, fifths: i32, staff: usize) -> Vec<String> {
    let total: u32 = events.iter().map(|e| e.1).sum();
    let rest = (Vec::new(), total.next_multiple_of(bar) - total);
    let mut bars: Vec<String> = Vec::new();
    let mut at = 0;
    for (notes, length) in events.iter().chain(std::iter::once(&rest)) {
        let mut left = *length;
        while left > 0 {
            if at % bar == 0 {
                bars.push(String::new());
            }
            let piece = largest(left.min(bar - at % bar));
            let ties = (left < *length, left > piece);
            if let Some(out) = bars.last_mut() {
                if notes.is_empty() {
                    write_note(out, None, fifths, piece, ties, staff);
                }
                for (i, n) in notes.iter().enumerate() {
                    write_note(out, Some((n, i > 0)), fifths, piece, ties, staff);
                }
            }
            left -= piece;
            at += piece;
        }
    }
    bars
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// (step, alter, octave) of a MIDI note as it is usually written in a key.
pub(crate) fn spell(midi: u8, fifths: i32) -> (char, i32, i32) {
    let class = i32::from(midi % 12);
    // Places on the line of fifths (F = -1, C = 0, G = 1, ...): the key's own
    // seven notes, the two before them (flatter) and the three after.
    let place = (fifths - 3..fifths + 9)
        .find(|p| (p * 7).rem_euclid(12) == class)
        .unwrap_or(0);
    let step = ['F', 'C', 'G', 'D', 'A', 'E', 'B'][(place + 1).rem_euclid(7) as usize];
    let alter = (place + 1).div_euclid(7);
    let octave = (i32::from(midi) - alter).div_euclid(12) - 1;
    (step, alter, octave)
}

/// Key, time, clefs and speed, at the start of the first bar.
fn opening(out: &mut String, fifths: i32, beats: u8, bpm: f64, staves: usize) {
    let clefs = match staves {
        1 => "<clef><sign>G</sign><line>2</line></clef>",
        _ => {
            "<staves>2</staves><clef number=\"1\"><sign>G</sign><line>2</line></clef>\
             <clef number=\"2\"><sign>F</sign><line>4</line></clef>"
        }
    };
    let _ = write!(
        out,
        "<attributes><divisions>4</divisions><key><fifths>{fifths}</fifths></key>\
         <time><beats>{beats}</beats><beat-type>4</beat-type></time>{clefs}</attributes>\
         <direction placement=\"above\"><direction-type><metronome><beat-unit>quarter</beat-unit>\
         <per-minute>{0}</per-minute></metronome></direction-type><sound tempo=\"{0}\"/></direction>",
        bpm.round()
    );
}

/// `sound` is the note and whether it joins the chord of the note before;
/// `None` is a rest. `staff` 0 means there is only one.
fn write_note(
    out: &mut String,
    sound: Option<(&TimedNote, bool)>,
    fifths: i32,
    length: u32,
    (tied, ties): (bool, bool),
    staff: usize,
) {
    let voice = staff.max(1);
    let staff = match staff {
        0 => String::new(),
        n => format!("<staff>{n}</staff>"),
    };
    let (kind, dot) = match length {
        1 => ("16th", ""),
        2 => ("eighth", ""),
        3 => ("eighth", "<dot/>"),
        4 => ("quarter", ""),
        6 => ("quarter", "<dot/>"),
        8 => ("half", ""),
        12 => ("half", "<dot/>"),
        _ => ("whole", ""),
    };
    let _ = match sound {
        None => write!(
            out,
            "<note><rest/><duration>{length}</duration><voice>{voice}</voice><type>{kind}</type>{dot}{staff}</note>"
        ),
        Some((n, joins)) => {
            let (step, alter, octave) = spell(n.midi, fifths);
            let chord = if joins { "<chord/>" } else { "" };
            let color = if n.unsure {
                format!(" color=\"{UNSURE_COLOR}\"")
            } else {
                String::new()
            };
            let alter = match alter {
                0 => String::new(),
                a => format!("<alter>{a}</alter>"),
            };
            let mark = |tag: &str| {
                let stop = if tied {
                    format!("<{tag} type=\"stop\"/>")
                } else {
                    String::new()
                };
                let start = if ties {
                    format!("<{tag} type=\"start\"/>")
                } else {
                    String::new()
                };
                stop + &start
            };
            let tie = mark("tie");
            let drawn = match mark("tied") {
                t if t.is_empty() => t,
                t => format!("<notations>{t}</notations>"),
            };
            write!(
                out,
                "<note{color}>{chord}<pitch><step>{step}</step>{alter}<octave>{octave}</octave></pitch>\
                 <duration>{length}</duration>{tie}<voice>{voice}</voice><type>{kind}</type>{dot}{staff}{drawn}</note>"
            )
        }
    };
}
/// The longest written length that fits.
fn largest(sixteenths: u32) -> u32 {
    LENGTHS
        .iter()
        .map(|l| l.0)
        .rfind(|l| *l <= sixteenths)
        .unwrap_or(1)
}
