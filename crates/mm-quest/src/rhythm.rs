//! Rhythm Runner judging: when each note should start, and how close each tap was.

/// How close a tap was to its note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Judgement {
    /// Within [`PERFECT_MS`].
    Perfect,
    /// Within [`GOOD_MS`].
    Good,
    /// Too early, but within [`WINDOW_MS`].
    Early,
    /// Too late, but within [`WINDOW_MS`].
    Late,
    /// No tap near this note.
    Miss,
}

/// A tap this close (ms) is perfect.
pub const PERFECT_MS: f64 = 50.0;
/// A tap this close (ms) still counts as right.
pub const GOOD_MS: f64 = 100.0;
/// Farther than this (ms), a tap belongs to no note.
pub const WINDOW_MS: f64 = 200.0;

/// When each note starts, in ms from the start of the bar.
/// `lengths` are in eighth notes; a quarter note lasts one beat.
///
/// ```
/// // Quarter, quarter, half at 60 BPM: 0 s, 1 s, 2 s.
/// assert_eq!(mm_quest::onsets_ms(&[2, 2, 4], 60.0), vec![0.0, 1000.0, 2000.0]);
/// ```
pub fn onsets_ms(lengths: &[u8], bpm: f64) -> Vec<f64> {
    let eighth = 30_000.0 / bpm.max(1.0);
    let mut at = 0u32;
    lengths
        .iter()
        .map(|&l| {
            let t = f64::from(at) * eighth;
            at += u32::from(l);
            t
        })
        .collect()
}

/// Judge taps (ms, same clock as `expected`) against the notes. Each note
/// takes the closest unused tap within [`WINDOW_MS`]. Gives one judgement per
/// note and the number of extra taps that matched no note.
///
/// ```
/// use mm_quest::Judgement::*;
/// let (j, extra) = mm_quest::judge_taps(&[0.0, 500.0], &[30.0, 640.0, 900.0]);
/// assert_eq!(j, vec![Perfect, Late]);
/// assert_eq!(extra, 1);
/// ```
pub fn judge_taps(expected: &[f64], taps: &[f64]) -> (Vec<Judgement>, usize) {
    let mut used = vec![false; taps.len()];
    let judgements = expected
        .iter()
        .map(|&want| {
            let best = taps
                .iter()
                .enumerate()
                .filter(|&(i, t)| !used[i] && (t - want).abs() <= WINDOW_MS)
                .min_by(|a, b| (a.1 - want).abs().total_cmp(&(b.1 - want).abs()));
            let Some((i, &t)) = best else {
                return Judgement::Miss;
            };
            used[i] = true;
            let off = t - want;
            if off.abs() <= PERFECT_MS {
                Judgement::Perfect
            } else if off.abs() <= GOOD_MS {
                Judgement::Good
            } else if off < 0.0 {
                Judgement::Early
            } else {
                Judgement::Late
            }
        })
        .collect();
    let extra = used.iter().filter(|u| !**u).count();
    (judgements, extra)
}

/// The bar counts as right when every note was perfect or good and no tap was extra.
///
/// ```
/// use mm_quest::Judgement::*;
/// assert!(mm_quest::rhythm_right(&[Perfect, Good], 0));
/// assert!(!mm_quest::rhythm_right(&[Perfect, Late], 0));
/// ```
pub fn rhythm_right(judgements: &[Judgement], extra: usize) -> bool {
    extra == 0
        && judgements
            .iter()
            .all(|j| matches!(j, Judgement::Perfect | Judgement::Good))
}
