//! Comparing what was played with the score (T4.4, T4.5): which notes were
//! right, in tune and in time.

use crate::PlayedNote;

/// A note this far (cents) from the player's own tuning is out of tune.
pub const OUT_OF_TUNE: f64 = 20.0;
/// A note this far (seconds) from the player's own beat is early or late.
pub const OUT_OF_TIME: f64 = 0.15;
/// A wrong note costs less than leaving one out and adding one.
const WRONG: f64 = 1.2;
/// A left out or an added note.
const SKIP: f64 = 0.7;
/// Notes on each side that show where the player's beat is now.
const NEAR: usize = 6;

/// A note that was heard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Heard {
    /// Start, in seconds.
    pub start: f64,
    /// Sounding MIDI number.
    pub midi: u8,
    /// How far it is from that note with A = 440, in cents.
    pub cents: f64,
}

/// How one note of the score was played.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Verdict {
    /// The right note.
    Right {
        /// Cents above (+) or below (-) the player's own tuning.
        cents: f64,
        /// Seconds late (+) or early (-) on the player's own beat.
        late: f64,
    },
    /// Another note (its MIDI number).
    Wrong(u8),
    /// Not heard.
    Missed,
}

impl Verdict {
    /// Right, but not in tune.
    pub fn out_of_tune(self) -> bool {
        matches!(self, Verdict::Right { cents, .. } if cents.abs() > OUT_OF_TUNE)
    }

    /// Right, but not in time.
    pub fn out_of_time(self) -> bool {
        matches!(self, Verdict::Right { late, .. } if late.abs() > OUT_OF_TIME)
    }

    /// The right note, in tune and in time.
    ///
    /// ```
    /// use mm_score::Verdict;
    /// assert!(Verdict::Right { cents: 5.0, late: 0.05 }.good());
    /// assert!(!Verdict::Right { cents: 35.0, late: 0.05 }.good());
    /// assert!(!Verdict::Missed.good());
    /// ```
    pub fn good(self) -> bool {
        matches!(self, Verdict::Right { .. }) && !self.out_of_tune() && !self.out_of_time()
    }
}

/// The whole comparison.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    /// One verdict for each note of the score.
    pub verdicts: Vec<Verdict>,
    /// Heard notes that are not in the score.
    pub extra: usize,
    /// The player's own tuning, in cents from A = 440.
    pub tuning: f64,
    /// The player's speed; 1 is as written.
    pub speed: f64,
}

/// Compare the notes of one line of music with what was heard. The player may
/// start whenever they like, in their own speed and tuning.
///
/// ```
/// use mm_score::{Heard, NoteRef, PlayedNote, Verdict, compare};
/// let note = |i: usize, key| PlayedNote {
///     part: 0, key, start: i as f64, length: 1.0, bar: 0, at: NoteRef { part: 0, measure: 0, note: i },
/// };
/// let score: Vec<PlayedNote> = [60, 62, 64, 65].iter().enumerate().map(|(i, k)| note(i, *k)).collect();
/// let played: Vec<Heard> = [60, 62, 63, 65].iter().enumerate()
///     .map(|(i, k)| Heard { start: 5.0 + i as f64, midi: *k, cents: 0.0 }).collect();
/// let report = compare(&score, &played);
/// assert!(report.verdicts[0].good() && report.verdicts[3].good());
/// assert_eq!(report.verdicts[2], Verdict::Wrong(63));
/// ```
pub fn compare(score: &[PlayedNote], heard: &[Heard]) -> Report {
    // First by pitch only; then again, knowing the player's start and speed.
    let rough = align(score, heard, |_, _| 0.0);
    let line = beat(score, heard, &rough);
    let quarter = 0.5 / line.1.max(0.01);
    let pairs = align(score, heard, |s, h| {
        ((heard[h].start - line.0) / line.1 - score[s].start).abs() / quarter * 0.2
    });
    let line = beat(score, heard, &pairs);
    let right: Vec<(usize, usize)> = pairs
        .iter()
        .enumerate()
        .filter_map(|(s, h)| Some((s, (*h)?)))
        .filter(|(s, h)| score[*s].key == heard[*h].midi)
        .collect();
    let tuning = middle(right.iter().map(|p| heard[p.1].cents)).unwrap_or(0.0);
    let off = |&(s, h): &(usize, usize)| heard[h].start - (line.0 + line.1 * score[s].start);

    let mut verdicts: Vec<Verdict> = pairs
        .iter()
        .map(|h| h.map_or(Verdict::Missed, |h| Verdict::Wrong(heard[h].midi)))
        .collect();
    for (i, pair) in right.iter().enumerate() {
        // Slowing down for a while is not the same as one late note.
        let near = &right[i.saturating_sub(NEAR)..(i + NEAR + 1).min(right.len())];
        let now = middle(near.iter().map(off)).unwrap_or(0.0);
        verdicts[pair.0] = Verdict::Right {
            cents: heard[pair.1].cents - tuning,
            late: off(pair) - now,
        };
    }
    Report {
        verdicts,
        extra: heard.len() - pairs.iter().flatten().count(),
        tuning,
        speed: 1.0 / line.1,
    }
}

/// The cheapest way to pair the notes in order: for each note of the score
/// the heard note, if any. `apart` is an extra cost of a pair.
fn align(
    score: &[PlayedNote],
    heard: &[Heard],
    apart: impl Fn(usize, usize) -> f64,
) -> Vec<Option<usize>> {
    let wide = heard.len() + 1;
    let mut cost = vec![0.0_f64; (score.len() + 1) * wide];
    // The cost of pairing score note `s` with heard note `h`.
    let pair = |s: usize, h: usize| {
        let same = score[s].key == heard[h].midi;
        (if same { 0.0 } else { WRONG }) + apart(s, h)
    };
    for s in 0..=score.len() {
        for h in 0..wide {
            cost[s * wide + h] = match (s, h) {
                (0, _) => h as f64 * SKIP,
                (_, 0) => s as f64 * SKIP,
                _ => (cost[(s - 1) * wide + h - 1] + pair(s - 1, h - 1))
                    .min(cost[(s - 1) * wide + h] + SKIP)
                    .min(cost[s * wide + h - 1] + SKIP),
            };
        }
    }
    let mut out = vec![None; score.len()];
    let (mut s, mut h) = (score.len(), heard.len());
    while s > 0 && h > 0 {
        let here = cost[s * wide + h];
        if here == cost[(s - 1) * wide + h - 1] + pair(s - 1, h - 1) {
            (s, h) = (s - 1, h - 1);
            out[s] = Some(h);
        } else if here == cost[(s - 1) * wide + h] + SKIP {
            s -= 1;
        } else {
            h -= 1;
        }
    }
    out
}

/// The player's start and seconds per written second: the straight line
/// through most of the right notes (Theil and Sen).
fn beat(score: &[PlayedNote], heard: &[Heard], pairs: &[Option<usize>]) -> (f64, f64) {
    let points: Vec<(f64, f64)> = pairs
        .iter()
        .enumerate()
        .filter_map(|(s, h)| Some((&score[s], &heard[(*h)?])))
        .filter(|(s, h)| s.key == h.midi)
        .map(|(s, h)| (s.start, h.start))
        .collect();
    let slopes = points.iter().enumerate().flat_map(|(i, a)| {
        // Every pair is slow for long pieces; near ones are enough there.
        points[i + 1..]
            .iter()
            .take(200)
            .filter(move |b| b.0 > a.0)
            .map(move |b| (b.1 - a.1) / (b.0 - a.0))
    });
    let slope = middle(slopes).unwrap_or(1.0).clamp(0.2, 5.0);
    let start = middle(points.iter().map(|p| p.1 - slope * p.0)).unwrap_or(0.0);
    (start, slope)
}

fn middle(values: impl Iterator<Item = f64>) -> Option<f64> {
    let mut all: Vec<f64> = values.collect();
    all.sort_by(f64::total_cmp);
    all.get(all.len() / 2).copied()
}
