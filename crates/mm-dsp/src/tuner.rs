//! Tuner engine: turns a stream of mic samples into steady needle readings.
//!
//! Runs on an analysis thread, not the audio thread: it may allocate when it
//! switches to a narrow search range.

use mm_theory::{Instrument, Pitch as Note, hz_to_midi, midi_to_hz_with};

use crate::pitch::{PitchDetector, PitchError};
use crate::rms;

/// Analyse every 20 ms (build plan: every ~20–60 ms).
const HOP_SECONDS: f64 = 0.02;
/// Quieter than about -50 dBFS is silence: the needle rests.
const GATE_RMS: f32 = 0.003;
/// Readings less sure than this (noise, breath, bow scratch) are ignored.
const MIN_CONFIDENCE: f64 = 0.6;
/// Share of each new reading mixed into the needle; the rest is the old needle.
const SMOOTHING: f64 = 0.35;
/// A jump this big is a new note: the needle moves at once, without smoothing.
const NEW_NOTE_CENTS: f64 = 50.0;
/// After this many readings on the same note, search only near it.
const STABLE_HOPS: u32 = 3;
/// The narrow search goes this many semitones each side of the note.
const NARROW_SEMITONES: f64 = 4.0;
/// Highest note the wide search looks for, whatever the instrument.
const MAX_HZ: f64 = 4_500.0;

/// What the tuner shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    /// Smoothed frequency in Hz.
    pub hz: f64,
    /// Nearest note (concert pitch), spelled with sharps.
    pub nearest: Note,
    /// How far from `nearest`, -50..=50 cents (positive = sharp).
    pub cents: f64,
    /// How sure the detector is, 0.0..=1.0.
    pub confidence: f64,
    /// `nearest` as the player reads it on a transposing instrument.
    pub written: Option<Note>,
}

/// A tuner for one instrument. Feed it samples with [`Tuner::push`] and read
/// [`Tuner::reading`] for the needle.
pub struct Tuner {
    rate: u32,
    a4_hz: f64,
    written_offset: i32,
    min_hz: f64,
    max_hz: f64,
    hop: usize,
    since_last: usize,
    buffer: Vec<f32>,
    wide: PitchDetector,
    /// The narrow detector and the MIDI note it is centred on.
    narrow: Option<(f64, PitchDetector)>,
    needle_midi: Option<f64>,
    stable_hops: u32,
    reading: Option<Reading>,
}

impl Tuner {
    /// A tuner for `instrument` at sample rate `rate` with A4 = `a4_hz`
    /// (415–466 Hz). Low instruments get a longer window.
    ///
    /// ```
    /// let violin = mm_theory::instruments().unwrap().into_iter()
    ///     .find(|i| i.name == "Violin").unwrap();
    /// let mut tuner = mm_dsp::Tuner::new(48_000, &violin, 440.0).unwrap();
    /// let tone: Vec<f32> = (0..24_000)
    ///     .map(|i| 0.5 * (i as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin())
    ///     .collect();
    /// tuner.push(&tone);
    /// let reading = tuner.reading().unwrap();
    /// assert_eq!(reading.nearest.to_string(), "A4");
    /// assert!(reading.cents.abs() < 1.0);
    /// ```
    pub fn new(rate: u32, instrument: &Instrument, a4_hz: f64) -> Result<Tuner, PitchError> {
        let min_hz = instrument.lowest.hz(a4_hz) * 0.9;
        let max_hz = (instrument.highest.hz(a4_hz) * 1.1).min(MAX_HZ);
        let wide = PitchDetector::new(rate, min_hz, max_hz)?;
        let t = instrument.transposition;
        let semitones = t.interval.semitones();
        Ok(Tuner {
            rate,
            a4_hz,
            written_offset: if t.up { -semitones } else { semitones },
            min_hz,
            max_hz,
            hop: (f64::from(rate) * HOP_SECONDS) as usize,
            since_last: 0,
            buffer: Vec::with_capacity(wide.input_len() * 2),
            wide,
            narrow: None,
            needle_midi: None,
            stable_hops: 0,
            reading: None,
        })
    }

    /// Add mic samples (any amount). Updates the reading every 20 ms of sound.
    pub fn push(&mut self, samples: &[f32]) {
        for chunk in samples.chunks(self.hop.max(1)) {
            self.buffer.extend_from_slice(chunk);
            let keep = self.wide.input_len();
            if self.buffer.len() > keep {
                self.buffer.drain(..self.buffer.len() - keep);
            }
            self.since_last += chunk.len();
            if self.since_last >= self.hop {
                self.since_last = 0;
                self.analyse();
            }
        }
    }

    /// The needle now, or `None` for silence or no clear note.
    pub fn reading(&self) -> Option<Reading> {
        self.reading
    }

    fn rest(&mut self) {
        self.reading = None;
        self.needle_midi = None;
        self.stable_hops = 0;
        self.narrow = None;
    }

    fn analyse(&mut self) {
        let Some(window) = self
            .buffer
            .len()
            .checked_sub(self.wide.input_len())
            .map(|start| &self.buffer[start..])
        else {
            return;
        };
        if rms(window.iter().copied()) < GATE_RMS {
            return self.rest();
        }
        let a4 = self.a4_hz;
        // Narrow search first; fall back to the wide one if the note moved away.
        let narrow = self.narrow.as_mut().and_then(|(centre, det)| {
            let start = window.len() - det.input_len();
            det.yin(&window[start..])
                .filter(|p| (hz_to_midi(p.hz, a4) - *centre).abs() < NARROW_SEMITONES - 0.5)
        });
        if narrow.is_none() {
            self.narrow = None;
        }
        let Some(pitch) = narrow
            .or_else(|| self.wide.yin(window))
            .filter(|p| p.confidence >= MIN_CONFIDENCE)
        else {
            return self.rest();
        };
        let midi = hz_to_midi(pitch.hz, a4);
        let needle = match self.needle_midi {
            Some(old) if (midi - old).abs() * 100.0 < NEW_NOTE_CENTS => {
                self.stable_hops += 1;
                old + SMOOTHING * (midi - old)
            }
            _ => {
                self.stable_hops = 0;
                self.narrow = None;
                midi
            }
        };
        self.needle_midi = Some(needle);
        if self.stable_hops >= STABLE_HOPS && self.narrow.is_none() {
            let hz = midi_to_hz_with(needle, a4);
            let spread = 2_f64.powf(NARROW_SEMITONES / 12.0);
            let low = (hz / spread).max(self.min_hz);
            let high = (hz * spread).min(self.max_hz);
            self.narrow = PitchDetector::new(self.rate, low, high)
                .ok()
                .map(|det| (needle, det));
        }
        let nearest = needle.round();
        let note = |m: f64| u8::try_from(m as i32).ok().filter(|m| *m <= 127);
        self.reading = note(nearest).map(|m| Reading {
            hz: midi_to_hz_with(needle, a4),
            nearest: Note::from_midi(m, false),
            cents: (needle - nearest) * 100.0,
            confidence: pitch.confidence,
            written: note(nearest + f64::from(self.written_offset))
                .map(|w| Note::from_midi(w, false)),
        });
    }
}
