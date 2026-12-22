//! Listen & Write (T3.4): from timed notes to a score. Finds the speed,
//! rounds the lengths to written note lengths, and guesses the key.

use crate::compose_xml::assemble;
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
    /// The finder was not sure about it: it is drawn in [`UNSURE_COLOR`].
    pub unsure: bool,
}

/// Colour of notes to check (dark yellow, readable on white paper).
pub const UNSURE_COLOR: &str = "#B38600";
/// Notes that start this close together (in seconds) are one chord.
const TOGETHER: f64 = 0.06;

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
pub(crate) const LENGTHS: [(u32, f64); 8] = [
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

/// Notes with one stem (none for a rest), and their length in sixteenths.
pub(crate) type Event<'a> = (Vec<&'a TimedNote>, u32);

/// Write timed notes as a one-part score at sounding pitch, starting on the
/// first beat of a bar. Gives the score and the speed in quarter notes a minute.
///
/// ```
/// use mm_score::{Hints, TimedNote, write_melody};
/// let notes: Vec<TimedNote> = [60, 62, 64, 65, 67, 69, 71, 72]
///     .iter()
///     .enumerate()
///     .map(|(i, m)| TimedNote { start: i as f64 * 0.5, end: i as f64 * 0.5 + 0.48, midi: *m, unsure: false })
///     .collect();
/// let hints = Hints { title: "Scale".into(), bpm: None, beats: 4 };
/// let (score, bpm) = write_melody(&notes, &hints).unwrap();
/// assert_eq!(bpm.round(), 120.0);
/// assert_eq!(score.parts[0].measures.len(), 2);
/// ```
pub fn write_melody(notes: &[TimedNote], hints: &Hints) -> Result<(Score, f64), Error> {
    let (written, bpm) = lengths(notes, hints.bpm);
    let mut events: Vec<Event> = Vec::new();
    for (n, w) in notes.iter().zip(&written) {
        events.push((vec![n], w.sound));
        events.push((Vec::new(), w.rest));
    }
    Ok((assemble(notes, &[events], hints, bpm)?, bpm))
}

/// Write timed notes that may sound together (piano, guitar). With
/// `two_staves` they are shared between the right and the left hand. Notes of
/// one hand that start together get the same length.
///
/// ```
/// use mm_score::{Hints, TimedNote, write_chords};
/// let note = |start: f64, midi| TimedNote { start, end: start + 0.9, midi, unsure: false };
/// let notes = [note(0.0, 48), note(0.0, 64), note(0.0, 67), note(1.0, 50), note(1.0, 65)];
/// let hints = Hints { title: "Two chords".into(), bpm: Some(60.0), beats: 2 };
/// let (score, _) = write_chords(&notes, &hints, true).unwrap();
/// assert_eq!(score.parts[0].measures.len(), 1);
/// ```
// shortcut: one voice a hand, so a held bass note under moving notes becomes short; add voices if owners miss them.
pub fn write_chords(
    notes: &[TimedNote],
    hints: &Hints,
    two_staves: bool,
) -> Result<(Score, f64), Error> {
    let mut sorted: Vec<&TimedNote> = notes.iter().collect();
    sorted.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut groups: Vec<Vec<&TimedNote>> = Vec::new();
    for n in sorted {
        match groups.last_mut() {
            Some(g) if g.first().is_some_and(|f| n.start - f.start < TOGETHER) => {
                if !g.iter().any(|x| x.midi == n.midi) {
                    g.push(n);
                }
            }
            _ => groups.push(vec![n]),
        }
    }
    let as_one: Vec<TimedNote> = groups
        .iter()
        .filter_map(|g| {
            let end = g.iter().map(|n| n.end).fold(0.0, f64::max);
            g.first().map(|n| TimedNote { end, ..**n })
        })
        .collect();
    let (written, bpm) = lengths(&as_one, hints.bpm);

    let mut hands: Vec<Vec<(u32, f64, Vec<&TimedNote>)>> = vec![Vec::new(); 2];
    let mut middle = [67.0, 48.0]; // where each hand was last
    let mut at = 0;
    for (mut group, w) in groups.into_iter().zip(&written) {
        group.sort_by_key(|n| n.midi);
        let low = if two_staves {
            left_hand(&group, middle)
        } else {
            0
        };
        let right = group.split_off(low);
        for ((hand, part), middle) in hands.iter_mut().zip([right, group]).zip(&mut middle) {
            if !part.is_empty() {
                *middle = (*middle + center(&part)) / 2.0;
                hand.push((at, w.beat, part));
            }
        }
        at += w.sound + w.rest;
    }
    if !two_staves {
        hands.truncate(1);
    }
    let staves: Vec<Vec<Event>> = hands.into_iter().map(|h| fill(h, at)).collect();
    Ok((assemble(notes, &staves, hints, bpm)?, bpm))
}

fn center(notes: &[&TimedNote]) -> f64 {
    notes.iter().map(|n| f64::from(n.midi)).sum::<f64>() / notes.len().max(1) as f64
}

/// How many of the lowest notes the left hand takes: hands stay near where
/// they were, on their own side of middle C, and reach about an octave.
fn left_hand(group: &[&TimedNote], middle: [f64; 2]) -> usize {
    let cost = |part: &[&TimedNote], hand: usize| {
        let (Some(low), Some(high)) = (part.first(), part.last()) else {
            return 0.0;
        };
        let (low, high) = (f64::from(low.midi), f64::from(high.midi));
        let wrong_side = if hand == 0 { 60.0 - low } else { high - 59.0 };
        (center(part) - middle[hand]).abs() * 0.5
            + (high - low - 12.0).max(0.0) * 5.0
            + wrong_side.max(0.0)
    };
    (0..=group.len())
        .map(|k| (cost(&group[k..], 0) + cost(&group[..k], 1), k))
        .fold((f64::MAX, 0), |a, b| if b.0 < a.0 { b } else { a })
        .1
}

/// One hand's chords (place, seconds a beat, notes) as events without holes.
fn fill<'a>(hand: Vec<(u32, f64, Vec<&'a TimedNote>)>, total: u32) -> Vec<Event<'a>> {
    let ends: Vec<u32> = hand
        .iter()
        .skip(1)
        .map(|h| h.0)
        .chain(std::iter::once(total))
        .collect();
    let mut out: Vec<Event> = Vec::new();
    out.push((Vec::new(), hand.first().map_or(total, |h| h.0)));
    for ((at, beat, notes), end) in hand.into_iter().zip(ends) {
        let space = end - at;
        let held = notes.iter().map(|n| n.end - n.start).fold(0.0, f64::max);
        let sixteenths = held / beat * 4.0;
        // Strings and piano fade: only a long silence is a rest.
        let sound = if f64::from(space) - sixteenths > REST.max(f64::from(space) * 0.5) {
            round_length(held, beat).1.min(space)
        } else {
            space
        };
        out.push((notes, sound));
        out.push((Vec::new(), space - sound));
    }
    out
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

/// The written length of a note.
struct Length {
    /// Sixteenths that sound.
    sound: u32,
    /// Sixteenths of silence until the next note.
    rest: u32,
    /// Seconds a quarter note takes here.
    beat: f64,
}

/// The written length of each note, and the speed.
fn lengths(notes: &[TimedNote], known: Option<f64>) -> (Vec<Length>, f64) {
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
        fit / steps.len().max(1) as f64 + 0.2 * odd * odd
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
        out.push(Length {
            sound,
            rest: all - sound,
            beat,
        });
    }
    (out, bpm)
}

/// The key signature that fits best: sharps (+) or flats (-), -6 to 5.
pub(crate) fn key(notes: &[TimedNote]) -> i32 {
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
