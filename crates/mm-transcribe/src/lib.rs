//! `mm-transcribe`: turn recorded audio into notes with Spotify's Basic Pitch model (T0.7).
//!
//! The model (`models/basic-pitch/nmp.onnx`, Apache-2.0) runs with `tract-onnx`, pure Rust,
//! so it also builds for phones. Input: mono audio at 22 050 Hz. Output: note events.
//! The note-making step is a port of `output_to_notes_polyphonic` from basic-pitch.
#![forbid(unsafe_code)]

mod resample;

pub use resample::resample;

use thiserror::Error;
use tract_onnx::prelude::*;

/// Sample rate the model expects.
pub const SAMPLE_RATE: u32 = 22_050;
/// Samples per model frame (about 11.6 ms).
pub const FRAME_HOP: usize = 256;
const WINDOW: usize = 2 * SAMPLE_RATE as usize - FRAME_HOP; // 43 844 samples, 172 frames
const OVERLAP_FRAMES: usize = 30;
const MIDI_OFFSET: usize = 21; // the model's lowest key is A0
const KEYS: usize = 88;
const ONSET_THRESHOLD: f32 = 0.5;
const FRAME_THRESHOLD: f32 = 0.3;
const MIN_NOTE_FRAMES: usize = 11; // about 128 ms
const ENERGY_TOLERANCE: usize = 11;

static MODEL: &[u8] = include_bytes!("../../../models/basic-pitch/nmp.onnx");

/// One note found in the audio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteEvent {
    /// First frame of the note (frame × 256 / 22 050 = seconds).
    pub start: usize,
    /// Frame after the last frame of the note.
    pub end: usize,
    /// MIDI pitch (60 = middle C).
    pub midi: u8,
    /// Mean model confidence over the note, 0..1.
    pub amplitude: f32,
}

/// Errors from loading or running the model.
#[derive(Debug, Error)]
pub enum TranscribeError {
    /// The model failed to load or run.
    #[error("model error: {0}")]
    Model(String),
}

type Plan = TypedRunnableModel;
/// Model activations: one row of 88 keys per frame.
type Rows = Vec<[f32; KEYS]>;

/// The loaded Basic Pitch model.
pub struct BasicPitch {
    plan: Arc<Plan>,
}

impl BasicPitch {
    /// Loads the model that is built into this crate.
    pub fn new() -> Result<Self, TranscribeError> {
        let err = |e: TractError| TranscribeError::Model(e.to_string());
        let plan = tract_onnx::onnx()
            .model_for_read(&mut &MODEL[..])
            .map_err(err)?
            .with_input_fact(0, f32::fact([1, WINDOW, 1]).into())
            .map_err(err)?
            .into_optimized()
            .map_err(err)?
            .into_runnable()
            .map_err(err)?;
        Ok(Self { plan })
    }

    /// Finds the notes in `audio` (mono, [`SAMPLE_RATE`]).
    pub fn transcribe(&self, audio: &[f32]) -> Result<Vec<NoteEvent>, TranscribeError> {
        let (frames, onsets) = self.activations(audio)?;
        Ok(notes_from_activations(&frames, &onsets))
    }

    /// Runs the model over 2-second windows; returns (note, onset) activations,
    /// one row of 88 keys per frame.
    fn activations(&self, audio: &[f32]) -> Result<(Rows, Rows), TranscribeError> {
        let err = |e: TractError| TranscribeError::Model(e.to_string());
        let overlap = OVERLAP_FRAMES * FRAME_HOP;
        let hop = WINDOW - overlap;
        let mut padded = vec![0.0f32; overlap / 2];
        padded.extend_from_slice(audio);
        let (mut frames, mut onsets) = (Vec::new(), Vec::new());
        let half = OVERLAP_FRAMES / 2;
        let mut start = 0;
        while start < padded.len() {
            let mut window = vec![0.0f32; WINDOW];
            let end = (start + WINDOW).min(padded.len());
            window[..end - start].copy_from_slice(&padded[start..end]);
            let input = tract_ndarray::Array3::from_shape_vec((1, WINDOW, 1), window)
                .map_err(|e| TranscribeError::Model(e.to_string()))?;
            let out = self
                .plan
                .run(tvec!(Tensor::from(input).into()))
                .map_err(err)?;
            // outputs: 0 = contour, 1 = note, 2 = onset; each [1, 172, n]
            for (idx, dest) in [(1, &mut frames), (2, &mut onsets)] {
                let view = out[idx].to_plain_array_view::<f32>().map_err(err)?;
                let rows = view.shape()[1];
                for t in half..rows - half {
                    let mut row = [0.0f32; KEYS];
                    for (k, v) in row.iter_mut().enumerate() {
                        *v = view[[0, t, k]];
                    }
                    dest.push(row);
                }
            }
            start += hop;
        }
        // trim the padding at the end, as basic-pitch does
        let keep = (audio.len() as f64 / hop as f64 * (172 - OVERLAP_FRAMES) as f64) as usize;
        frames.truncate(keep);
        onsets.truncate(keep);
        Ok((frames, onsets))
    }
}

/// Follows a note forward from `from` until its energy stays low; returns the end frame.
fn follow(energy: &[[f32; KEYS]], key: usize, from: usize) -> usize {
    let n = energy.len();
    let (mut i, mut k) = (from, 0);
    while i < n - 1 && k < ENERGY_TOLERANCE {
        k = if energy[i][key] < FRAME_THRESHOLD {
            k + 1
        } else {
            0
        };
        i += 1;
    }
    i - k
}

fn clear(energy: &mut [[f32; KEYS]], key: usize, range: std::ops::Range<usize>) {
    for row in &mut energy[range] {
        row[key.saturating_sub(1)..=(key + 1).min(KEYS - 1)].fill(0.0);
    }
}

fn mean(frames: &[[f32; KEYS]], key: usize, range: std::ops::Range<usize>) -> f32 {
    let len = range.len().max(1) as f32;
    frames[range].iter().map(|r| r[key]).sum::<f32>() / len
}

/// Turns model activations into notes (basic-pitch defaults: onset 0.5, frame 0.3,
/// at least 11 frames, extra onsets from jumps in loudness, and the "melodia trick"
/// that also keeps strong notes without a clear onset).
pub fn notes_from_activations(frames: &[[f32; KEYS]], onsets: &[[f32; KEYS]]) -> Vec<NoteEvent> {
    let n = frames.len();
    if n < 3 {
        return Vec::new();
    }
    let onsets = inferred_onsets(onsets, frames);
    // onset peaks over time, latest first
    let mut peaks = Vec::new();
    for t in 1..n - 1 {
        for key in 0..KEYS {
            let v = onsets[t][key];
            if v >= ONSET_THRESHOLD && v > onsets[t - 1][key] && v > onsets[t + 1][key] {
                peaks.push((t, key));
            }
        }
    }
    peaks.sort_by(|a, b| b.cmp(a));
    let mut energy = frames.to_vec();
    let mut notes = Vec::new();
    for (start, key) in peaks {
        let end = follow(&energy, key, start + 1);
        if end - start <= MIN_NOTE_FRAMES {
            continue;
        }
        clear(&mut energy, key, start..end);
        notes.push(note(frames, key, start, end));
    }
    // melodia trick: take the strongest leftover energy and grow a note around it
    loop {
        let mut best = (FRAME_THRESHOLD, 0, 0);
        for (t, row) in energy.iter().enumerate() {
            for (key, &v) in row.iter().enumerate() {
                if v > best.0 {
                    best = (v, t, key);
                }
            }
        }
        if best.0 <= FRAME_THRESHOLD {
            break;
        }
        let (_, mid, key) = best;
        energy[mid][key] = 0.0;
        let end = follow(&energy, key, mid + 1);
        let mut i = mid as isize - 1;
        let mut k = 0;
        while i > 0 && k < ENERGY_TOLERANCE {
            k = if energy[i as usize][key] < FRAME_THRESHOLD {
                k + 1
            } else {
                0
            };
            i -= 1;
        }
        let start = (i + 1 + k as isize).max(0) as usize;
        clear(&mut energy, key, start.min(mid)..(end.max(mid + 1)));
        // shortcut: clearing uses the found note span, basic-pitch clears while walking
        // (same result except at the tolerance edges); revisit if notes look split.
        if end.saturating_sub(start) > MIN_NOTE_FRAMES {
            notes.push(note(frames, key, start, end));
        }
    }
    notes.sort_by(|a, b| a.start.cmp(&b.start).then(a.midi.cmp(&b.midi)));
    notes
}

fn note(frames: &[[f32; KEYS]], key: usize, start: usize, end: usize) -> NoteEvent {
    NoteEvent {
        start,
        end,
        midi: (key + MIDI_OFFSET) as u8,
        amplitude: mean(frames, key, start..end),
    }
}

/// Adds onsets where the note activation jumps up quickly (basic-pitch `get_infered_onsets`).
fn inferred_onsets(onsets: &[[f32; KEYS]], frames: &[[f32; KEYS]]) -> Vec<[f32; KEYS]> {
    let n = frames.len();
    let mut diff = vec![[0.0f32; KEYS]; n];
    let mut max_diff = 0.0f32;
    for t in 2..n {
        for k in 0..KEYS {
            let d1 = frames[t][k] - frames[t - 1][k];
            let d2 = frames[t][k] - frames[t - 2][k];
            let d = d1.min(d2).max(0.0);
            diff[t][k] = d;
            max_diff = max_diff.max(d);
        }
    }
    let max_onset = onsets
        .iter()
        .flat_map(|r| r.iter())
        .fold(0.0f32, |a, &b| a.max(b));
    let scale = if max_diff > 0.0 {
        max_onset / max_diff
    } else {
        0.0
    };
    onsets
        .iter()
        .zip(&diff)
        .map(|(o, d)| {
            let mut row = [0.0f32; KEYS];
            for k in 0..KEYS {
                row[k] = o[k].max(d[k] * scale);
            }
            row
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Activations with one note on `key` from `start` to `end` (onset spike at start).
    fn fake(n: usize, notes: &[(usize, usize, usize)]) -> (Vec<[f32; KEYS]>, Vec<[f32; KEYS]>) {
        let mut frames = vec![[0.0f32; KEYS]; n];
        let mut onsets = vec![[0.0f32; KEYS]; n];
        for &(key, start, end) in notes {
            for row in &mut frames[start..end] {
                row[key] = 0.9;
            }
            onsets[start][key] = 0.9;
        }
        (frames, onsets)
    }

    #[test]
    fn finds_each_note_with_its_pitch_and_frames() {
        let (f, o) = fake(200, &[(39, 10, 60), (43, 70, 120)]); // C4 then E4
        let notes = notes_from_activations(&f, &o);
        let got: Vec<_> = notes.iter().map(|n| (n.midi, n.start, n.end)).collect();
        assert_eq!(got, vec![(60, 10, 60), (64, 70, 120)]);
    }

    #[test]
    fn drops_notes_shorter_than_128_ms() {
        let (f, o) = fake(100, &[(39, 10, 18)]);
        assert!(notes_from_activations(&f, &o).is_empty());
    }

    #[test]
    fn keeps_a_strong_note_without_onset() {
        let (mut f, o) = fake(100, &[]);
        for row in &mut f[20..60] {
            row[48] = 0.8; // A4, no onset spike
        }
        let notes = notes_from_activations(&f, &o);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].midi, 69);
    }

    #[test]
    fn silence_gives_no_notes() {
        let (f, o) = fake(100, &[]);
        assert!(notes_from_activations(&f, &o).is_empty());
    }
}
