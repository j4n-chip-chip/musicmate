//! Recordings the user owns (T3.8): reading MP3, M4A/AAC, WAV, FLAC and OGG
//! for the slow-down player.

use std::io::Cursor;
use std::sync::Arc;

use mm_dsp::Track;
use symphonia::core::codecs::audio::AudioDecoder;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatReader, TrackType};
use symphonia::core::io::MediaSourceStream;

/// Longest recording, in seconds. (An hour would not fit in a phone's memory.)
pub const LONGEST: u32 = 20 * 60;

/// Why a recording can't be opened.
#[derive(Debug, thiserror::Error)]
pub enum RecordingError {
    /// Not sound, or a kind the app can't read.
    #[error("the app can't read this sound file ({0})")]
    Unknown(String),
    /// There is no sound inside.
    #[error("there is no sound in this file")]
    Empty,
    /// Too long.
    #[error("this recording is longer than 20 minutes")]
    TooLong,
}

/// A recording, ready to play.
#[derive(Debug, Clone, PartialEq)]
pub struct Recording {
    /// The sound, mixed to one channel.
    pub samples: Arc<Vec<i16>>,
    /// Samples a second.
    pub rate: u32,
}

impl Recording {
    /// Length in seconds. See [`open`] for an example.
    pub fn seconds(&self) -> f64 {
        self.samples.len() as f64 / f64::from(self.rate)
    }

    /// The sample at a time. See [`open`] for an example.
    pub fn sample_at(&self, seconds: f64) -> u64 {
        ((seconds.max(0.0) * f64::from(self.rate)).round() as u64).min(self.samples.len() as u64)
    }

    /// A player for a speaker with `out_rate` samples a second, at the start.
    /// See [`open`] for an example.
    pub fn player(&self, out_rate: u32) -> Track {
        Track::new(Arc::clone(&self.samples), self.rate, out_rate)
    }
}

type Reader = (Box<dyn FormatReader>, Box<dyn AudioDecoder>, u32);

fn reader(bytes: &[u8]) -> Result<Reader, RecordingError> {
    let unknown = |e: Error| RecordingError::Unknown(e.to_string());
    let source = Box::new(Cursor::new(bytes.to_vec()));
    let stream = MediaSourceStream::new(source, Default::default());
    let format = symphonia::default::get_probe()
        .probe(&Hint::new(), stream, Default::default(), Default::default())
        .map_err(unknown)?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or(RecordingError::Empty)?;
    let codec = track.codec_params.as_ref().and_then(|c| c.audio());
    let decoder = symphonia::default::get_codecs()
        .make_audio_decoder(codec.ok_or(RecordingError::Empty)?, &Default::default())
        .map_err(unknown)?;
    let id = track.id;
    Ok((format, decoder, id))
}

/// Whether the app can play this file, without reading all of it.
///
/// ```
/// assert!(mm_core::recording::check(b"not sound").is_err());
/// ```
pub fn check(bytes: &[u8]) -> Result<(), RecordingError> {
    reader(bytes).map(|_| ())
}

/// Read a sound file. Broken bits in the middle are skipped.
///
/// ```
/// let mp3 = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/audio/a440.mp3")).unwrap();
/// let one_second = mm_core::recording::open(&mp3).unwrap();
/// assert_eq!(one_second.rate, 44_100);
/// assert!((one_second.seconds() - 1.0).abs() < 0.1);
/// assert_eq!(one_second.sample_at(0.5), 22_050);
/// assert_eq!(one_second.player(48_000).position(), 0);
/// ```
pub fn open(bytes: &[u8]) -> Result<Recording, RecordingError> {
    let (mut format, mut decoder, id) = reader(bytes)?;
    let mut samples: Vec<i16> = Vec::new();
    let mut rate = 0;
    let mut part: Vec<f32> = Vec::new();
    // A file cut off at the end still plays up to there.
    while let Ok(Some(packet)) = format.next_packet() {
        if packet.track_id != id {
            continue;
        }
        let sound = match decoder.decode(&packet) {
            Ok(sound) => sound,
            Err(Error::DecodeError(_)) => continue,
            Err(_) => break,
        };
        rate = sound.spec().rate();
        let channels = sound.spec().channels().count().max(1);
        sound.copy_to_vec_interleaved(&mut part);
        samples.extend(part.chunks(channels).map(|c| {
            let mono = c.iter().sum::<f32>() / channels as f32;
            (mono.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16
        }));
        if samples.len() as u64 > u64::from(rate) * u64::from(LONGEST) {
            return Err(RecordingError::TooLong);
        }
    }
    if samples.is_empty() || rate == 0 {
        return Err(RecordingError::Empty);
    }
    Ok(Recording {
        samples: Arc::new(samples),
        rate,
    })
}
