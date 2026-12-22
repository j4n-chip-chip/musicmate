//! Listen & Write, level A (T3.4): the notes in a recording of one
//! instrument playing one note at a time.
//!
//! Every 10 ms the pitch and loudness are measured. A new note starts where
//! the pitch moves to another half step and stays there, or where the same
//! pitch is struck again.

use crate::pitch::{PitchDetector, PitchError};
use crate::rms;

/// Time between measurements, in seconds.
const HOP: f64 = 0.01;
/// Quieter than this is silence.
const GATE_RMS: f32 = 0.003;
/// Also silence: quieter than this share of the loudest moment.
const GATE_SHARE: f32 = 0.04;
/// Measurements less sure than this are noise.
const MIN_CONFIDENCE: f64 = 0.6;
/// The pitch must leave the note by this many half steps (vibrato stays inside).
const LEAVE: f64 = 0.65;
/// Shorter notes (in measurements) are slips between two notes.
const SHORTEST: usize = 6;
/// A dip this long (in measurements) does not end a note.
const GAP: usize = 4;
/// Two short stretches an octave apart, without a new attack, are one note
/// whose first overtone was loudest for a moment, if one is shorter than this.
const OCTAVE_SLIP: usize = 13;
/// The same pitch counts as struck again when it gets this much louder ...
const STRIKE: f32 = 1.35;
/// ... within this many measurements.
const STRIKE_WITHIN: usize = 5;

/// One note heard in a recording.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeardNote {
    /// Start, in seconds from the start of the recording.
    pub start: f64,
    /// End, in seconds.
    pub end: f64,
    /// MIDI number of the sounding note (A4 = 69).
    pub midi: u8,
    /// How far it is from that note with A = 440, in cents (100 = a half step).
    pub cents: f64,
}

/// The notes in a mono recording, for an instrument that sounds between
/// `min_hz` and `max_hz`. The player's own tuning is found first, so an
/// instrument tuned a little high or low still gives the right notes.
///
/// ```
/// let mut sound = mm_test_support::saw(440.0, 48_000, 0.5, 0.5, 8);
/// sound.extend(mm_test_support::saw(493.88, 48_000, 0.5, 0.5, 8));
/// let notes = mm_dsp::heard_notes(&sound, 48_000, 190.0, 3_600.0).unwrap();
/// assert_eq!(notes.iter().map(|n| n.midi).collect::<Vec<_>>(), [69, 71]);
/// ```
pub fn heard_notes(
    samples: &[f32],
    rate: u32,
    min_hz: f64,
    max_hz: f64,
) -> Result<Vec<HeardNote>, PitchError> {
    let mut detector = PitchDetector::new(rate, min_hz, max_hz)?;
    let hop = (f64::from(rate) * HOP).round().max(1.0) as usize;
    let len = detector.input_len();
    // Silence around the sound, so the window can stand in the middle of each moment.
    let mut padded = vec![0.0; len / 2];
    padded.extend_from_slice(samples);
    padded.resize(padded.len() + len, 0.0);
    // Long enough for two waves of the lowest note, or the loudness wobbles.
    let loud_len = ((2.0 / min_hz).max(0.02) * f64::from(rate)) as usize;
    let loud_at = (len / 2).saturating_sub(loud_len / 2);

    let count = samples.len() / hop;
    let mut loud = Vec::with_capacity(count);
    let mut pitch = Vec::with_capacity(count);
    for i in 0..count {
        let window = &padded[i * hop..i * hop + len];
        let around = &window[loud_at..(loud_at + loud_len).min(len)];
        let level = rms(around.iter().copied());
        loud.push(level);
        pitch.push(if level < GATE_RMS {
            None
        } else {
            detector
                .mpm(window)
                .filter(|p| p.confidence >= MIN_CONFIDENCE)
                .map(|p| mm_theory::hz_to_midi(p.hz, 440.0))
        });
    }
    let gate = loud.iter().copied().fold(0.0, f32::max) * GATE_SHARE;
    for (p, l) in pitch.iter_mut().zip(&loud) {
        if *l < gate {
            *p = None;
        }
    }
    let off = tuning(&pitch);
    let steady = smooth(&pitch, off);
    let notes = octave_slips(split(&steady), &loud);
    let notes = notes
        .into_iter()
        .flat_map(|n| strikes(n, &loud))
        .collect::<Vec<_>>();
    let seconds = |i: usize| (i * hop) as f64 / f64::from(rate);
    Ok(notes
        .into_iter()
        .filter_map(|(a, b, midi)| {
            Some(HeardNote {
                start: seconds(a),
                end: seconds(b),
                midi: u8::try_from(midi).ok()?,
                cents: middle(&pitch[a..b]).map_or(0.0, |p| (p - f64::from(midi)) * 100.0),
            })
        })
        .collect())
}

/// The middle one of the measured pitches.
fn middle(pitch: &[Option<f64>]) -> Option<f64> {
    let mut all: Vec<f64> = pitch.iter().flatten().copied().collect();
    all.sort_by(f64::total_cmp);
    all.get(all.len() / 2).copied()
}

/// How far the player's tuning is from A = 440, in half steps (-0.5..=0.5):
/// the average direction of all distances to the nearest half step.
fn tuning(pitch: &[Option<f64>]) -> f64 {
    let (mut x, mut y) = (0.0, 0.0);
    for p in pitch.iter().flatten() {
        let angle = p * std::f64::consts::TAU;
        x += angle.cos();
        y += angle.sin();
    }
    y.atan2(x) / std::f64::consts::TAU
}

/// The tuning taken off, and single wrong measurements replaced by the
/// middle one of their neighbours.
fn smooth(pitch: &[Option<f64>], off: f64) -> Vec<Option<f64>> {
    (0..pitch.len())
        .map(|i| {
            pitch[i]?;
            let mut near: Vec<f64> = pitch[i.saturating_sub(2)..(i + 3).min(pitch.len())]
                .iter()
                .flatten()
                .copied()
                .collect();
            near.sort_by(f64::total_cmp);
            near.get(near.len() / 2).map(|p| p - off)
        })
        .collect()
}

/// Stretches of one half step as (first, end, midi).
fn split(pitch: &[Option<f64>]) -> Vec<(usize, usize, i32)> {
    let mut runs: Vec<(usize, usize, i32)> = Vec::new();
    for (i, p) in pitch.iter().enumerate() {
        let Some(p) = *p else { continue };
        match runs.last_mut() {
            Some((_, end, midi)) if (p - f64::from(*midi)).abs() < LEAVE && i - *end <= GAP => {
                *end = i + 1;
            }
            _ => runs.push((i, i + 1, p.round() as i32)),
        }
    }
    let mut out: Vec<(usize, usize, i32)> = Vec::new();
    for run in runs.into_iter().filter(|(a, b, _)| b - a >= SHORTEST) {
        match out.last_mut() {
            // The same note with a slip in the middle.
            Some((_, end, midi)) if *midi == run.2 && run.0 - *end <= GAP => *end = run.1,
            _ => out.push(run),
        }
    }
    // The way from one note to the next belongs to the new note.
    for i in 1..out.len() {
        let end = out[i - 1].1;
        if out[i].0 - end <= SHORTEST {
            out[i - 1].1 = (end + out[i].0) / 2;
            out[i].0 = out[i - 1].1;
        }
    }
    out
}

/// Join octave slips, see [`OCTAVE_SLIP`].
fn octave_slips(runs: Vec<(usize, usize, i32)>, loud: &[f32]) -> Vec<(usize, usize, i32)> {
    let mut out: Vec<(usize, usize, i32)> = Vec::new();
    for run in runs {
        if let Some(last) = out.last_mut()
            && (last.2 - run.2).abs() == 12
            && last.1 == run.0
            && (last.1 - last.0).min(run.1 - run.0) < OCTAVE_SLIP
            && strikes((last.0, run.1, 0), loud).len() == 1
        {
            *last = (last.0, run.1, last.2.min(run.2));
        } else {
            out.push(run);
        }
    }
    out
}

/// Cut a stretch where the same pitch is struck again: it gets quieter, then
/// quickly louder.
fn strikes((from, to, midi): (usize, usize, i32), loud: &[f32]) -> Vec<(usize, usize, i32)> {
    let mut cuts = vec![from];
    let mut i = from + SHORTEST;
    while i + SHORTEST < to {
        let low = loud[i];
        let after = &loud[i + 1..(i + 1 + STRIKE_WITHIN).min(to)];
        let lowest = after.iter().all(|l| *l >= low) && loud[i - 1] >= low;
        let start = cuts.last().copied().unwrap_or(from);
        let was_louder = loud[start..i].iter().any(|l| *l > low * 1.1);
        if lowest && was_louder && after.iter().any(|l| *l > low * STRIKE) {
            cuts.push(i);
            i += SHORTEST;
        } else {
            i += 1;
        }
    }
    cuts.push(to);
    cuts.windows(2).map(|w| (w[0], w[1], midi)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_octave_slip_is_one_note_but_an_octave_leap_is_two() {
        let steady = vec![0.2; 60];
        let slip = vec![(0, 20, 67), (20, 32, 81), (32, 40, 69)];
        assert_eq!(octave_slips(slip, &steady), [(0, 20, 67), (20, 40, 69)]);
        let leap = vec![(0, 30, 69), (30, 60, 81)];
        assert_eq!(octave_slips(leap.clone(), &steady), leap);
        // Short, but attacked again.
        let mut struck = steady;
        struck[12] = 0.1;
        let quick = vec![(0, 12, 69), (12, 24, 81)];
        assert_eq!(octave_slips(quick.clone(), &struck), quick);
    }

    #[test]
    fn tuning_is_found_on_both_sides() {
        let at = |x: f64| tuning(&[Some(60.0 + x), None, Some(67.0 + x)]);
        assert!((at(0.2) - 0.2).abs() < 1e-9 && (at(-0.3) + 0.3).abs() < 1e-9);
    }
}
