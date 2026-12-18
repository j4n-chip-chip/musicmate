//! `mm-audio`: the only crate that talks to the sound card (cpal).
//!
//! Audio-thread rules (AGENTS.md rule 10): the callbacks below only read and
//! write atomics and pre-made state. No allocation, locks, logging or I/O.
// No forbid(unsafe_code) here: platform audio APIs need it (AGENTS.md rule 8).

mod platform;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};

pub use platform::{MicPermission, request_mic_permission};

/// Something went wrong opening or running audio.
#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    /// The phone or computer has no speaker or microphone we can use.
    #[error("no {0} device found")]
    NoDevice(&'static str),
    /// The device uses a sample type we do not handle yet.
    #[error("unsupported sample format {0}")]
    UnsupportedFormat(SampleFormat),
    /// cpal or the operating system refused.
    #[error("audio system error: {0}")]
    Backend(#[from] cpal::Error),
    /// Setting up the platform (permission, audio session) failed.
    #[error("platform error: {0}")]
    Platform(String),
}

/// Numbers the owner reads in T0.2 (all in microseconds, 0 = not known yet).
#[derive(Debug, Default)]
struct Shared {
    first_callback_us: AtomicU64,
    output_buffer_us: AtomicU64,
    level_bits: AtomicU32,
    failed: AtomicBool,
}

/// A playing sine tone. Sound stops when this is dropped.
pub struct Tone {
    _stream: cpal::Stream,
    shared: Arc<Shared>,
}

impl Tone {
    /// Start playing `frequency_hz` on the default speaker.
    pub fn start(frequency_hz: f64) -> Result<Self, AudioError> {
        platform::prepare_session()?;
        let started = Instant::now();
        let device = cpal::default_host()
            .default_output_device()
            .ok_or(AudioError::NoDevice("output"))?;
        let config = device.default_output_config()?;
        let shared = Arc::new(Shared::default());
        let stream = match config.sample_format() {
            SampleFormat::F32 => {
                tone_stream::<f32>(&device, config.into(), frequency_hz, &shared, started)?
            }
            SampleFormat::I16 => {
                tone_stream::<i16>(&device, config.into(), frequency_hz, &shared, started)?
            }
            other => return Err(AudioError::UnsupportedFormat(other)),
        };
        stream.play()?;
        Ok(Self {
            _stream: stream,
            shared,
        })
    }

    /// Time from `start` until the sound card first asked for samples, in ms.
    pub fn start_to_first_callback_ms(&self) -> Option<f64> {
        micros_to_ms(self.shared.first_callback_us.load(Ordering::Relaxed))
    }

    /// How far ahead of the speaker the samples are written (buffer latency), in ms.
    pub fn output_buffer_ms(&self) -> Option<f64> {
        micros_to_ms(self.shared.output_buffer_us.load(Ordering::Relaxed))
    }

    /// True once the stream reported an error (headphones pulled, phone call, ...).
    pub fn failed(&self) -> bool {
        self.shared.failed.load(Ordering::Relaxed)
    }
}

fn tone_stream<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    frequency_hz: f64,
    shared: &Arc<Shared>,
    started: Instant,
) -> Result<cpal::Stream, AudioError> {
    let channels = usize::from(config.channels).max(1);
    let mut sine = mm_synth::Sine::new(frequency_hz, f64::from(config.sample_rate), 0.3);
    let data_shared = Arc::clone(shared);
    let error_shared = Arc::clone(shared);
    let stream = device.build_output_stream(
        config,
        move |data: &mut [T], info: &cpal::OutputCallbackInfo| {
            if data_shared.first_callback_us.load(Ordering::Relaxed) == 0 {
                // Measured once only (T0.2 latency number); later callbacks skip the clock.
                let us = started.elapsed().as_micros().max(1);
                data_shared
                    .first_callback_us
                    .store(u64::try_from(us).unwrap_or(u64::MAX), Ordering::Relaxed);
            }
            let ts = info.timestamp();
            let ahead = ts.playback.duration_since(ts.callback).as_micros();
            data_shared
                .output_buffer_us
                .store(u64::try_from(ahead).unwrap_or(u64::MAX), Ordering::Relaxed);
            for frame in data.chunks_mut(channels) {
                let value = T::from_sample(sine.next_sample());
                frame.fill(value);
            }
        },
        move |_err| error_shared.failed.store(true, Ordering::Relaxed),
        None,
    )?;
    Ok(stream)
}

/// The microphone, listening. Stops when dropped.
pub struct Mic {
    _stream: cpal::Stream,
    shared: Arc<Shared>,
}

impl Mic {
    /// Start listening on the default microphone.
    /// On Android call [`request_mic_permission`] first.
    pub fn start() -> Result<Self, AudioError> {
        platform::prepare_session()?;
        let device = cpal::default_host()
            .default_input_device()
            .ok_or(AudioError::NoDevice("input"))?;
        let config = device.default_input_config()?;
        let shared = Arc::new(Shared::default());
        let stream = match config.sample_format() {
            SampleFormat::F32 => mic_stream::<f32>(&device, config.into(), &shared)?,
            SampleFormat::I16 => mic_stream::<i16>(&device, config.into(), &shared)?,
            other => return Err(AudioError::UnsupportedFormat(other)),
        };
        stream.play()?;
        Ok(Self {
            _stream: stream,
            shared,
        })
    }

    /// Loudness of the latest buffer, as RMS in 0.0..=1.0.
    pub fn level(&self) -> f32 {
        f32::from_bits(self.shared.level_bits.load(Ordering::Relaxed))
    }

    /// True once the stream reported an error.
    pub fn failed(&self) -> bool {
        self.shared.failed.load(Ordering::Relaxed)
    }
}

fn mic_stream<T: SizedSample + Sample>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    shared: &Arc<Shared>,
) -> Result<cpal::Stream, AudioError>
where
    f32: FromSample<T>,
{
    let data_shared = Arc::clone(shared);
    let error_shared = Arc::clone(shared);
    let stream = device.build_input_stream(
        config,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            let level = mm_dsp::rms(data.iter().map(|s| f32::from_sample(*s)));
            data_shared
                .level_bits
                .store(level.to_bits(), Ordering::Relaxed);
        },
        move |_err| error_shared.failed.store(true, Ordering::Relaxed),
        None,
    )?;
    Ok(stream)
}

fn micros_to_ms(us: u64) -> Option<f64> {
    (us > 0).then(|| us as f64 / 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_micros_means_unknown() {
        assert_eq!(micros_to_ms(0), None);
        assert_eq!(micros_to_ms(2_500), Some(2.5));
    }

    #[test]
    fn level_round_trips_through_atomic_bits() {
        let shared = Shared::default();
        shared
            .level_bits
            .store(0.42_f32.to_bits(), Ordering::Relaxed);
        assert_eq!(
            f32::from_bits(shared.level_bits.load(Ordering::Relaxed)),
            0.42
        );
    }
}
