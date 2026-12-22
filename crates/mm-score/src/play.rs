//! Playback order and timing (T2.5): the bars in the order a player
//! plays them (repeats, 1st/2nd endings, D.C., D.S., To Coda, Fine) and
//! every note as a sounding pitch with a start and length in seconds.

use std::collections::HashMap;

use crate::model::{Fraction, Item, Jump, Measure, Pitch};
use crate::{NoteRef, Score};

/// Quarter notes per minute when the score gives no tempo.
const DEFAULT_BPM: f64 = 120.0;

/// One bar as it is played.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayedBar {
    /// The measure, from 0 (its place in the part).
    pub measure: usize,
    /// When it starts, in seconds from the start.
    pub start: f64,
}

/// One sounding note.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayedNote {
    /// The part it belongs to, from 0.
    pub part: usize,
    /// Sounding MIDI key (transposing parts are already at concert pitch).
    pub key: u8,
    /// Start, in seconds.
    pub start: f64,
    /// Length, in seconds (tied notes are joined).
    pub length: f64,
    /// Index into [`Playback::bars`] of the bar it starts in.
    pub bar: usize,
    /// Its place in the score.
    pub at: NoteRef,
}

/// A whole score laid out in time.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Playback {
    /// Bars in playing order.
    pub bars: Vec<PlayedBar>,
    /// Notes sorted by start.
    pub notes: Vec<PlayedNote>,
    /// Total length in seconds.
    pub length: f64,
    /// Seconds of the first quarter note (for a count-in).
    pub quarter: f64,
    /// Tempo changes as (seconds, quarter notes per minute), in order;
    /// the first is at 0.
    pub tempos: Vec<(f64, f64)>,
}

fn whole(f: Fraction) -> f64 {
    f.num as f64 / f.den as f64
}

fn barlines(m: &Measure) -> impl Iterator<Item = (&str, Option<&str>, Option<&(String, String)>)> {
    m.items.iter().filter_map(|i| match i {
        Item::Barline {
            location,
            repeat,
            ending,
            ..
        } => Some((location.as_str(), repeat.as_deref(), ending.as_ref())),
        _ => None,
    })
}

fn jumps(m: &Measure) -> impl Iterator<Item = &Jump> {
    m.items.iter().filter_map(|i| match i {
        Item::Jump(j) => Some(j),
        _ => None,
    })
}

fn forward_repeat(m: &Measure) -> bool {
    barlines(m).any(|(_, r, _)| r == Some("forward"))
}

fn backward_repeat(m: &Measure) -> bool {
    barlines(m).any(|(_, r, _)| r == Some("backward"))
}

/// Numbers of an ending that starts in this bar, like "1, 2" → [1, 2].
fn ending_start(m: &Measure) -> Option<Vec<u32>> {
    barlines(m).find_map(|(_, _, e)| match e {
        Some((nums, kind)) if kind == "start" => Some(
            nums.split([',', ' '])
                .filter_map(|n| n.trim().trim_end_matches('.').parse().ok())
                .collect(),
        ),
        _ => None,
    })
}

fn ending_stops(m: &Measure) -> bool {
    barlines(m).any(|(_, _, e)| matches!(e, Some((_, k)) if k == "stop" || k == "discontinue"))
}

/// Measures in the order they are played, from the first part's bar
/// lines and road signs.
///
/// ```
/// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/repeats.musicxml")).unwrap();
/// let score = mm_score::Score::from_musicxml(&xml).unwrap();
/// assert_eq!(mm_score::bar_order(&score), [0, 1, 0, 2, 3]);
/// ```
pub fn bar_order(score: &Score) -> Vec<usize> {
    let Some(part) = score.parts.first() else {
        return Vec::new();
    };
    let ms = &part.measures;
    let find = |want: &dyn Fn(&Jump) -> bool| ms.iter().position(|m| jumps(m).any(want));
    let ending_end = |i: usize| (i..ms.len()).find(|&j| ending_stops(&ms[j])).unwrap_or(i);
    let (mut order, mut i, mut start, mut pass, mut jumped) = (Vec::new(), 0, 0, 1, false);
    // A bad file could loop for ever; no real piece plays this many bars.
    while i < ms.len() && order.len() < 100 * ms.len() + 100 {
        let m = &ms[i];
        if forward_repeat(m) && start != i {
            (start, pass) = (i, 1);
        }
        if let Some(nums) = ending_start(m) {
            let end = ending_end(i);
            let last = ms.get(end + 1).is_none_or(|n| ending_start(n).is_none());
            let play = if jumped { last } else { nums.contains(&pass) };
            if !play {
                i = end + 1;
                continue;
            }
        }
        order.push(i);
        if jumped {
            if jumps(m).any(|j| *j == Jump::Fine) {
                break;
            }
            if let Some(name) = jumps(m).find_map(|j| match j {
                Jump::ToCoda(n) => Some(n.clone()),
                _ => None,
            }) {
                let target = find(&|j| *j == Jump::Coda(name.clone()))
                    .or_else(|| find(&|j| matches!(j, Jump::Coda(_))));
                if let Some(c) = target.filter(|&c| c > i) {
                    i = c;
                    continue;
                }
            }
        } else {
            if backward_repeat(m) {
                if pass < 2 {
                    pass += 1;
                    i = start;
                    continue;
                }
                (start, pass) = (i + 1, 1);
            } else if ending_stops(m) {
                (start, pass) = (i + 1, 1);
            }
            let back = jumps(m).find_map(|j| match j {
                Jump::DaCapo => Some(Some(0)),
                Jump::DalSegno(n) => Some(
                    find(&|j| *j == Jump::Segno(n.clone()))
                        .or_else(|| find(&|j| matches!(j, Jump::Segno(_)))),
                ),
                _ => None,
            });
            if let Some(Some(target)) = back {
                jumped = true;
                i = target;
                continue;
            }
        }
        i += 1;
    }
    order
}

/// Length of a measure in whole notes: how far its longest voice reaches.
fn measure_length(m: &Measure) -> f64 {
    let (mut at, mut end) = (0.0_f64, 0.0_f64);
    for item in &m.items {
        match item {
            Item::Note(n) if !n.chord && !n.grace => at += whole(n.duration),
            Item::Backup(d) => at -= whole(*d),
            Item::Forward { duration, .. } => at += whole(*duration),
            _ => {}
        }
        end = end.max(at);
    }
    end
}

fn semitone(step: char) -> Option<i32> {
    Some(match step {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    })
}

/// MIDI key of a written pitch that sounds `transpose` half steps higher.
fn key(pitch: &Pitch, transpose: i32) -> Option<u8> {
    let key = 12 * (i32::from(pitch.octave) + 1)
        + semitone(pitch.step)?
        + pitch.alter.round() as i32
        + transpose;
    u8::try_from(key).ok().filter(|k| *k <= 127)
}

/// The sounding MIDI key of one note, or `None` for a rest or no such note.
///
/// ```
/// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/repeats.musicxml")).unwrap();
/// let score = mm_score::Score::from_musicxml(&xml).unwrap();
/// assert_eq!(mm_score::sounding_key(&score, "mm-0-0-0".parse().unwrap()), Some(72)); // C5
/// ```
pub fn sounding_key(score: &Score, at: NoteRef) -> Option<u8> {
    let measures = &score.parts.get(at.part)?.measures;
    let mut transpose = 0;
    for (i, m) in measures.iter().enumerate().take(at.measure + 1) {
        let mut seen = 0;
        for item in &m.items {
            match item {
                Item::Transpose {
                    chromatic,
                    octave_change,
                    ..
                } => transpose = i32::from(*chromatic) + 12 * i32::from(*octave_change),
                Item::Note(n) => {
                    if (i, seen) == (at.measure, at.note) {
                        return key(n.pitch.as_ref()?, transpose);
                    }
                    seen += 1;
                }
                _ => {}
            }
        }
    }
    None
}

/// Lay the score out in time. `speed` scales every tempo (1.0 = as
/// written, 0.5 = half speed).
///
/// ```
/// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/repeats.musicxml")).unwrap();
/// let p = mm_score::playback(&mm_score::Score::from_musicxml(&xml).unwrap(), 1.0);
/// assert_eq!(p.notes.len(), 5); // C D C E C
/// assert_eq!(p.notes[1].key, 74); // D5
/// assert_eq!(p.notes[1].start, 2.0); // a whole note at 120 = 2 s
/// ```
pub fn playback(score: &Score, speed: f64) -> Playback {
    let speed = if speed.is_finite() && speed > 0.0 {
        speed
    } else {
        1.0
    };
    let order = bar_order(score);
    let mut out = Playback::default();
    let mut bpm = DEFAULT_BPM;
    let mut transpose = vec![0_i32; score.parts.len()];
    let mut tied: HashMap<(usize, u8), usize> = HashMap::new();
    let mut now = 0.0;
    for (b, &mi) in order.iter().enumerate() {
        let Some(first) = score.parts.first().and_then(|p| p.measures.get(mi)) else {
            continue;
        };
        // Tempo changes in this bar, as (position in whole notes, bpm).
        let mut changes = vec![(0.0, bpm)];
        let mut at = 0.0;
        for item in &first.items {
            match item {
                Item::Note(n) if !n.chord && !n.grace => at += whole(n.duration),
                Item::Backup(d) => at -= whole(*d),
                Item::Forward { duration, .. } => at += whole(*duration),
                Item::Tempo(t) if *t > 0.0 => changes.push((at, *t)),
                _ => {}
            }
        }
        changes.sort_by(|a, b| a.0.total_cmp(&b.0));
        bpm = changes.last().map_or(bpm, |c| c.1);
        // Seconds from the bar start to a position in whole notes.
        let secs = |pos: f64| {
            let mut s = 0.0;
            for (k, &(from, tempo)) in changes.iter().enumerate() {
                let to = changes.get(k + 1).map_or(f64::INFINITY, |c| c.0).min(pos);
                if to > from {
                    s += (to - from) * 240.0 / (tempo * speed);
                }
            }
            s
        };
        if b == 0 {
            out.quarter = secs(0.25);
        }
        for (k, &(pos, tempo)) in changes.iter().enumerate() {
            if changes.get(k + 1).is_some_and(|c| c.0 <= pos) {
                continue; // replaced at once
            }
            if out.tempos.last().is_none_or(|t| t.1 != tempo * speed) {
                out.tempos.push((now + secs(pos), tempo * speed));
            }
        }
        out.bars.push(PlayedBar {
            measure: mi,
            start: now,
        });
        for (p, part) in score.parts.iter().enumerate() {
            let Some(m) = part.measures.get(mi) else {
                continue;
            };
            let (mut at, mut last) = (0.0, 0.0);
            let mut seen = 0;
            for item in &m.items {
                let note = seen;
                seen += usize::from(matches!(item, Item::Note(_)));
                match item {
                    Item::Transpose {
                        chromatic,
                        octave_change,
                        ..
                    } => transpose[p] = i32::from(*chromatic) + 12 * i32::from(*octave_change),
                    Item::Backup(d) => at -= whole(*d),
                    Item::Forward { duration, .. } => at += whole(*duration),
                    Item::Note(n) if !n.grace => {
                        let begin = if n.chord { last } else { at };
                        let end = begin + whole(n.duration);
                        if !n.chord {
                            (last, at) = (at, end);
                        }
                        let Some(key) = n.pitch.as_ref().and_then(|x| key(x, transpose[p])) else {
                            continue;
                        };
                        let (start, stop) = (now + secs(begin), now + secs(end));
                        if n.tie_stop
                            && let Some(&k) = tied.get(&(p, key))
                        {
                            let held = &mut out.notes[k];
                            held.length = stop - held.start;
                            if !n.tie_start {
                                tied.remove(&(p, key));
                            }
                            continue;
                        }
                        if n.tie_start {
                            tied.insert((p, key), out.notes.len());
                        }
                        out.notes.push(PlayedNote {
                            part: p,
                            key,
                            start,
                            length: stop - start,
                            bar: b,
                            at: NoteRef {
                                part: p,
                                measure: mi,
                                note,
                            },
                        });
                    }
                    _ => {}
                }
            }
        }
        now += secs(measure_length(first));
    }
    out.notes
        .sort_by(|a, b| a.start.total_cmp(&b.start).then(a.part.cmp(&b.part)));
    out.length = now;
    out
}
