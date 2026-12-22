//! Listen & Write (T3.4): from timed notes to a score. Finds the speed,
//! rounds the lengths to written note lengths, and guesses the key.

use std::fmt::Write;

use crate::{Error, Score};

/// A note with its time, as heard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimedNote {
    /// Start in seconds.
    pub start: f64,
    /// End in seconds.
    pub end: f64,
    /// MIDI number (A4 = 69).
    pub midi: u8,
}

/// What the player already knows about the piece.
#[derive(Debug, Clone, PartialEq)]
pub struct Hints {
    /// Title of the score.
    pub title: String,
    /// Quarter notes a minute, if known.
    pub bpm: Option<f64>,
    /// Quarter notes in a bar, 1 to 8.
    pub beats: u8,
}

/// Lengths in sixteenths, and how unusual each is (0 = most usual).
/// Close calls go to the more usual length.
const LENGTHS: [(u32, f64); 8] = [
    (1, 1.6),
    (2, 0.5),
    (3, 2.4),
    (4, 0.0),
    (6, 1.4),
    (8, 0.6),
    (12, 1.6),
    (16, 1.6),
];
/// Players are this much off (as a share of the note's length).
const UNEVEN: f64 = 0.09;
/// Slowest and fastest speed looked for.
const BPM: (f64, f64) = (40.0, 200.0);
/// A silence longer than this many sixteenths is written as a rest.
const REST: f64 = 3.0;

/// How often each of the 12 notes is used in a major and a minor key,
/// starting from the key note (Krumhansl and Kessler, 1982).
const MAJOR: [f64; 12] = [
    6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
];
const MINOR: [f64; 12] = [
    6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
];

/// Write timed notes as a one-part score at sounding pitch, starting on the
/// first beat of a bar. Gives the score and the speed in quarter notes a minute.
///
/// ```
/// use mm_score::{Hints, TimedNote, write_melody};
/// let notes: Vec<TimedNote> = [60, 62, 64, 65, 67, 69, 71, 72]
///     .iter()
///     .enumerate()
///     .map(|(i, m)| TimedNote { start: i as f64 * 0.5, end: i as f64 * 0.5 + 0.48, midi: *m })
///     .collect();
/// let hints = Hints { title: "Scale".into(), bpm: None, beats: 4 };
/// let (score, bpm) = write_melody(&notes, &hints).unwrap();
/// assert_eq!(bpm.round(), 120.0);
/// assert_eq!(score.parts[0].measures.len(), 2);
/// ```
pub fn write_melody(notes: &[TimedNote], hints: &Hints) -> Result<(Score, f64), Error> {
    if notes.is_empty() {
        return Err(Error::Bad("no notes were heard".into()));
    }
    let bar = u32::from(hints.beats.clamp(1, 8)) * 4;
    let (written, bpm) = lengths(notes, hints.bpm);
    let fifths = key(notes);

    let mut events: Vec<(Option<u8>, u32)> = Vec::new();
    for (n, (sound, rest)) in notes.iter().zip(&written) {
        events.push((Some(n.midi), *sound));
        if *rest > 0 {
            events.push((None, *rest));
        }
    }
    let total: u32 = events.iter().map(|e| e.1).sum();
    if !total.is_multiple_of(bar) {
        events.push((None, bar - total % bar));
    }

    let mut out = format!(
        "<score-partwise version=\"4.0\"><work><work-title>{}</work-title></work>\
         <part-list><score-part id=\"P1\"><part-name>Melody</part-name></score-part></part-list>\
         <part id=\"P1\">",
        escape(&hints.title)
    );
    let mut at = 0;
    for (midi, length) in events {
        let mut left = length;
        while left > 0 {
            if at % bar == 0 {
                open_bar(&mut out, at / bar, fifths, hints.beats.clamp(1, 8), bpm);
            }
            let piece = largest(left.min(bar - at % bar));
            let ties = (left < length, left > piece);
            write_note(&mut out, midi, fifths, piece, ties);
            left -= piece;
            at += piece;
            if at % bar == 0 {
                out.push_str("</measure>");
            }
        }
    }
    out.push_str("</part></score-partwise>");
    Ok((Score::from_musicxml(&out)?, bpm))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The longest written length that fits.
fn largest(sixteenths: u32) -> u32 {
    LENGTHS
        .iter()
        .map(|l| l.0)
        .rfind(|l| *l <= sixteenths)
        .unwrap_or(1)
}

/// (cost, sixteenths) of the best written length for `seconds`, when a
/// quarter note takes `beat` seconds.
fn round_length(seconds: f64, beat: f64) -> (f64, u32) {
    let sixteenths = (seconds / beat * 4.0).max(0.1);
    if sixteenths > 18.0 {
        return (2.0, (sixteenths / 4.0).round() as u32 * 4); // whole beats
    }
    LENGTHS
        .iter()
        .map(|&(l, unusual)| {
            let off = (sixteenths / f64::from(l)).ln() / UNEVEN;
            (off * off / 2.0 + unusual, l)
        })
        .fold((f64::MAX, 4), |a, b| if b.0 < a.0 { b } else { a })
}

/// For each note its length and the rest after it, in sixteenths; and the speed.
fn lengths(notes: &[TimedNote], known: Option<f64>) -> (Vec<(u32, u32)>, f64) {
    // From start to start is steadier than from start to end.
    let mut steps: Vec<f64> = notes.windows(2).map(|w| w[1].start - w[0].start).collect();
    let held = |n: &TimedNote| (n.end - n.start).max(0.01);
    let mut shares: Vec<f64> = notes
        .iter()
        .zip(&steps)
        .map(|(n, s)| (held(n) / s).clamp(0.3, 1.0))
        .collect();
    shares.sort_by(f64::total_cmp);
    let share = shares.get(shares.len() / 2).copied().unwrap_or(1.0);
    // The last note has no next start: use its length, a little longer.
    steps.extend(notes.last().map(|n| held(n) / share));

    let cost = |bpm: f64| {
        let fit: f64 = steps.iter().map(|s| round_length(*s, 60.0 / bpm).0).sum();
        let odd = (bpm / 100.0).log2() / 0.8; // most music is near 100
        fit / steps.len() as f64 + 0.2 * odd * odd
    };
    let (from, to) = match known {
        Some(b) => (b * 0.94, b * 1.06), // nobody plays exactly in time
        None => BPM,
    };
    let bpm = (0..=400)
        .map(|i| from * (to / from).powf(f64::from(i) / 400.0))
        .min_by(|a, b| cost(*a).total_cmp(&cost(*b)))
        .unwrap_or(100.0);

    let mut beat = 60.0 / bpm;
    let mut out = Vec::with_capacity(notes.len());
    for (n, step) in notes.iter().zip(&steps) {
        let (_, all) = round_length(*step, beat);
        // Follow the player when they slow down or speed up.
        let now = step / f64::from(all) * 4.0;
        beat += 0.15 * (now.clamp(beat * 0.85, beat * 1.15) - beat);
        let silence = (step - held(n)) / beat * 4.0;
        let sound = if silence > REST && all > 1 {
            let short = round_length(held(n), beat).1;
            if short < all { short } else { all }
        } else {
            all
        };
        out.push((sound, all - sound));
    }
    (out, bpm)
}

/// The key signature that fits best: sharps (+) or flats (-), -6 to 5.
fn key(notes: &[TimedNote]) -> i32 {
    let mut used = [0.0; 12];
    for n in notes {
        used[usize::from(n.midi % 12)] += (n.end - n.start).clamp(0.05, 2.0);
    }
    // Tunes mostly end, and often start, on the key note.
    let total: f64 = used.iter().sum();
    for (n, extra) in [(notes.last(), 0.12), (notes.first(), 0.06)] {
        if let Some(n) = n {
            used[usize::from(n.midi % 12)] += extra * total;
        }
    }
    let mut best = (f64::MIN, 0);
    for tonic in 0..12_usize {
        for (profile, minor) in [(&MAJOR, false), (&MINOR, true)] {
            let shifted: [f64; 12] = std::array::from_fn(|i| profile[(i + 12 - tonic) % 12]);
            let fit = alike(&used, &shifted);
            if fit > best.0 {
                // The major key with the same signature, then its place in the circle of fifths.
                let major = (tonic + if minor { 3 } else { 0 }) % 12;
                best = (fit, (major as i32 * 7 + 6) % 12 - 6);
            }
        }
    }
    best.1
}

/// Correlation of two lists, -1 to 1.
fn alike(a: &[f64; 12], b: &[f64; 12]) -> f64 {
    let mean = |x: &[f64; 12]| x.iter().sum::<f64>() / 12.0;
    let (ma, mb) = (mean(a), mean(b));
    let sum = |f: &dyn Fn(usize) -> f64| (0..12).map(f).sum::<f64>();
    let both = sum(&|i| (a[i] - ma) * (b[i] - mb));
    let size = (sum(&|i| (a[i] - ma).powi(2)) * sum(&|i| (b[i] - mb).powi(2))).sqrt();
    if size > 0.0 { both / size } else { 0.0 }
}

/// (step, alter, octave) of a MIDI note as it is usually written in a key.
fn spell(midi: u8, fifths: i32) -> (char, i32, i32) {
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

fn open_bar(out: &mut String, index: u32, fifths: i32, beats: u8, bpm: f64) {
    let _ = write!(out, "<measure number=\"{}\">", index + 1);
    if index == 0 {
        let _ = write!(
            out,
            "<attributes><divisions>4</divisions><key><fifths>{fifths}</fifths></key>\
             <time><beats>{beats}</beats><beat-type>4</beat-type></time>\
             <clef><sign>G</sign><line>2</line></clef></attributes>\
             <direction placement=\"above\"><direction-type><metronome><beat-unit>quarter</beat-unit>\
             <per-minute>{0}</per-minute></metronome></direction-type><sound tempo=\"{0}\"/></direction>",
            bpm.round()
        );
    }
}

fn write_note(
    out: &mut String,
    midi: Option<u8>,
    fifths: i32,
    length: u32,
    (tied, ties): (bool, bool),
) {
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
    let _ = match midi {
        None => write!(
            out,
            "<note><rest/><duration>{length}</duration><voice>1</voice><type>{kind}</type>{dot}</note>"
        ),
        Some(m) => {
            let (step, alter, octave) = spell(m, fifths);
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
                "<note><pitch><step>{step}</step>{alter}<octave>{octave}</octave></pitch>\
                 <duration>{length}</duration>{tie}<voice>1</voice><type>{kind}</type>{dot}{drawn}</note>"
            )
        }
    };
}
