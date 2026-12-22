//! Listen & Write: record an instrument and write it down as a score, one
//! note at a time (T3.4), many notes (T3.5) or the chord names (T3.6).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use mm_audio::MicSamples;
use mm_dsp::{HeardChord, beat_times, heard_chords};
use mm_score::{BeatChord, Hints, Shift, TimedNote, write_chord_names, write_chords, write_melody};
use mm_theory::{ChordQuality, Clef, Instrument};
use mm_transcribe::{BasicPitch, FRAME_HOP, NoteEvent, SAMPLE_RATE};

/// Longest recording, in seconds.
pub const LONGEST: u32 = 180;
/// Highest note looked for, like the tuner.
pub(crate) const MAX_HZ: f64 = 4_500.0;

/// The model's sureness under this marks a note "please check".
const SURE: f32 = 0.45;

/// Why nothing could be written.
#[derive(Debug, thiserror::Error)]
pub enum ListenError {
    /// Silence, or only noise.
    #[error("I heard no clear notes. Play closer to the microphone, one note at a time.")]
    NoNotes,
    /// The pitch finder can't work with this instrument or microphone.
    #[error(transparent)]
    Pitch(#[from] mm_dsp::PitchError),
    /// The note model failed.
    #[error(transparent)]
    Model(#[from] mm_transcribe::TranscribeError),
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
            unsure: false,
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

/// Write down a recording of many notes at once (piano, guitar) with the
/// Basic Pitch model. It is slower than [`write_down`] and makes more
/// mistakes: notes it was unsure about are coloured, see
/// [`mm_score::UNSURE_COLOR`]. Instruments that read treble and bass (piano,
/// harp) get two staves, one for each hand.
///
/// ```
/// let piano = mm_theory::instruments().unwrap().into_iter().find(|i| i.name == "Piano").unwrap();
/// let silence = vec![0.0; 44_100];
/// let none = mm_core::listen::write_down_many(&silence, 44_100, &piano, None, 4, "x");
/// assert!(matches!(none, Err(mm_core::listen::ListenError::NoNotes)));
/// ```
pub fn write_down_many(
    samples: &[f32],
    rate: u32,
    instrument: &Instrument,
    bpm: Option<f64>,
    beats: u8,
    title: &str,
) -> Result<Written, ListenError> {
    let sound = mm_transcribe::resample(samples, rate);
    let found = BasicPitch::new()?.transcribe(&sound)?;
    let notes = timed(&found, instrument);
    if notes.is_empty() {
        return Err(ListenError::NoNotes);
    }
    let hints = Hints {
        title: title.to_string(),
        bpm,
        beats,
    };
    let two_staves =
        instrument.clefs.contains(&Clef::Treble) && instrument.clefs.contains(&Clef::Bass);
    let (score, bpm) = write_chords(&notes, &hints, two_staves)?;
    let score = if two_staves {
        let as_written = Shift {
            steps: 0,
            semitones: 0,
        };
        score.set_instrument(0, Some(&instrument.name), as_written, None)?
    } else {
        mm_transpose::for_instrument(&score, 0, instrument, 0)?
    };
    Ok(Written {
        xml: score.to_musicxml(),
        notes: notes.len(),
        bpm: bpm.round() as u32,
    })
}

/// Write down the chord names of a recording, one chord a beat at most, with
/// the notes of each chord to play along. Works best on one instrument that
/// plays full chords.
///
/// ```
/// let guitar = mm_theory::instruments().unwrap().into_iter().find(|i| i.name == "Guitar").unwrap();
/// let silence = vec![0.0; 44_100];
/// let none = mm_core::listen::write_down_names(&silence, 44_100, &guitar, None, 4, "x");
/// assert!(matches!(none, Err(mm_core::listen::ListenError::NoNotes)));
/// ```
pub fn write_down_names(
    samples: &[f32],
    rate: u32,
    instrument: &Instrument,
    bpm: Option<f64>,
    beats: u8,
    title: &str,
) -> Result<Written, ListenError> {
    let times = beat_times(samples, rate, bpm);
    let mut chords = heard_chords(samples, rate, &times, usize::from(beats));
    let last = chords.iter().rposition(Option::is_some);
    chords.truncate(last.map_or(0, |l| l + 1));
    if chords.is_empty() {
        return Err(ListenError::NoNotes);
    }
    let mut gaps: Vec<f64> = times.windows(2).map(|w| w[1] - w[0]).collect();
    gaps.sort_by(f64::total_cmp);
    let beat = gaps.get(gaps.len() / 2).copied().unwrap_or(0.6);
    let bpm = bpm.unwrap_or(60.0 / beat).round();
    let named: Vec<Option<BeatChord>> = chords.iter().map(|c| c.map(name)).collect();
    let hints = Hints {
        title: title.to_string(),
        bpm: Some(bpm),
        beats,
    };
    let score = write_chord_names(&named, &hints)?;
    let score = mm_transpose::for_instrument(&score, 0, instrument, 0)?;
    Ok(Written {
        xml: score.to_musicxml(),
        notes: named.iter().flatten().map(|c| c.steps.len()).sum(),
        bpm: bpm as u32,
    })
}

fn name(chord: HeardChord) -> BeatChord {
    let kind = match chord.quality {
        ChordQuality::Major => "",
        ChordQuality::Minor => "m",
        ChordQuality::Diminished => "dim",
        ChordQuality::Augmented => "aug",
        ChordQuality::Dominant7 => "7",
        ChordQuality::Major7 => "maj7",
        ChordQuality::Minor7 => "m7",
        ChordQuality::HalfDiminished7 => "m7b5",
        ChordQuality::Diminished7 => "dim7",
    };
    BeatChord {
        root: chord.root,
        steps: chord.steps(),
        kind: kind.into(),
    }
}

/// The model's notes in seconds, without those the instrument can't play.
fn timed(found: &[NoteEvent], instrument: &Instrument) -> Vec<TimedNote> {
    let range = instrument.lowest.midi()..=instrument.highest.midi();
    let seconds = |frame: usize| (frame * FRAME_HOP) as f64 / f64::from(SAMPLE_RATE);
    found
        .iter()
        .filter(|n| range.contains(&i32::from(n.midi)))
        .map(|n| TimedNote {
            start: seconds(n.start),
            end: seconds(n.end),
            midi: n.midi,
            unsure: n.amplitude < SURE,
        })
        .collect()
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
