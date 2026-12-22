//! Listen & Write, level A (T3.4): record one instrument playing one note
//! at a time, and write it down as a score.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use mm_audio::MicSamples;
use mm_score::{Hints, TimedNote, write_melody};
use mm_theory::Instrument;

/// Longest recording, in seconds.
pub const LONGEST: u32 = 180;
/// Highest note looked for, like the tuner.
const MAX_HZ: f64 = 4_500.0;

/// Why nothing could be written.
#[derive(Debug, thiserror::Error)]
pub enum ListenError {
    /// Silence, or only noise.
    #[error("I heard no clear notes. Play closer to the microphone, one note at a time.")]
    NoNotes,
    /// The pitch finder can't work with this instrument or microphone.
    #[error(transparent)]
    Pitch(#[from] mm_dsp::PitchError),
    /// The score could not be made.
    #[error(transparent)]
    Score(#[from] mm_score::Error),
}

/// What was written down.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    /// The score as MusicXML, written for the instrument.
    pub xml: String,
    /// How many notes were heard.
    pub notes: usize,
    /// The speed, in quarter notes a minute.
    pub bpm: u32,
}

/// Write down a mono recording. `bpm` is the speed if the player knows it
/// (it makes the note lengths surer); `beats` is quarter notes in a bar.
///
/// ```
/// let violin = mm_theory::instruments().unwrap().into_iter().find(|i| i.name == "Violin").unwrap();
/// let sound: Vec<f32> = (0..48_000).map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin()).collect();
/// let written = mm_core::listen::write_down(&sound, 48_000, &violin, None, 4, "My tune").unwrap();
/// assert_eq!(written.notes, 1);
/// assert!(written.xml.contains("<step>A</step>"));
/// ```
pub fn write_down(
    samples: &[f32],
    rate: u32,
    instrument: &Instrument,
    bpm: Option<f64>,
    beats: u8,
    title: &str,
) -> Result<Written, ListenError> {
    // A little room below and above, for low tuning.
    let min_hz = instrument.lowest.hz(440.0) * 0.9;
    let max_hz = (instrument.highest.hz(440.0) * 1.1).min(MAX_HZ);
    let notes: Vec<TimedNote> = mm_dsp::heard_notes(samples, rate, min_hz, max_hz)?
        .into_iter()
        .map(|n| TimedNote {
            start: n.start,
            end: n.end,
            midi: n.midi,
        })
        .collect();
    if notes.is_empty() {
        return Err(ListenError::NoNotes);
    }
    let hints = Hints {
        title: title.to_string(),
        bpm,
        beats,
    };
    let (score, bpm) = write_melody(&notes, &hints)?;
    let score = mm_transpose::for_instrument(&score, 0, instrument, 0)?;
    Ok(Written {
        xml: score.to_musicxml(),
        notes: notes.len(),
        bpm: bpm.round() as u32,
    })
}

/// Collects the microphone on its own thread, at most [`LONGEST`] seconds.
/// Stops when dropped.
pub struct Recorder {
    rate: u32,
    samples: Arc<Mutex<Vec<f32>>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Recorder {
    /// Start collecting from `mic`.
    ///
    /// ```
    /// let (mut fake_mic, mic) = mm_core::MicSamples::queue(1_000, 100);
    /// let recorder = mm_core::listen::Recorder::start(mic);
    /// fake_mic.push(0.5).unwrap();
    /// while recorder.seconds() == 0.0 {
    ///     std::thread::yield_now();
    /// }
    /// assert_eq!(recorder.finish(), (vec![0.5], 1_000));
    /// ```
    pub fn start(mut mic: MicSamples) -> Recorder {
        let rate = mic.rate();
        let samples = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (out, quit) = (Arc::clone(&samples), Arc::clone(&stop));
        let thread = std::thread::spawn(move || {
            let full = (rate * LONGEST) as usize;
            let mut last = false;
            while !last {
                last = quit.load(Ordering::Relaxed); // once more after "stop"
                if let Ok(mut all) = out.lock() {
                    mic.read_into(&mut all);
                    all.truncate(full);
                    last |= all.len() == full;
                }
                std::thread::sleep(crate::POLL);
            }
        });
        Recorder {
            rate,
            samples,
            stop,
            thread: Some(thread),
        }
    }

    /// How much is recorded. See [`Recorder::start`] for an example.
    pub fn seconds(&self) -> f64 {
        let len = self.samples.lock().map_or(0, |s| s.len());
        len as f64 / f64::from(self.rate)
    }

    /// Stop, and give the samples and their rate.
    /// See [`Recorder::start`] for an example.
    pub fn finish(mut self) -> (Vec<f32>, u32) {
        self.end();
        let samples = self.samples.lock().map(|mut s| std::mem::take(&mut *s));
        (samples.unwrap_or_default(), self.rate)
    }

    fn end(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.end();
    }
}
