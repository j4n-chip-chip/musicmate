//! `mm-audio`: the only crate that talks to the sound card (cpal).
//!
//! Audio-thread rules (AGENTS.md rule 10): the callbacks below only use
//! atomics, pre-made ring buffers and the pre-made mixer. No allocation,
//! locks, logging or I/O. `tests/no_alloc.rs` checks this.
// No forbid(unsafe_code) here: platform audio APIs need it (AGENTS.md rule 8).

mod mixer;
mod platform;

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, Sample, SampleFormat, SizedSample};
use rtrb::{Consumer, Producer, RingBuffer};

pub use mixer::{Command, Mixer};
pub use mm_clock::Hit;
pub use mm_synth::{Event, Player};
#[cfg(target_os = "android")]
pub use platform::save_download;
pub use platform::{MicPermission, request_mic_permission, vibrate};

/// Room for this many commands between two audio callbacks.
const COMMAND_SLOTS: usize = 64;
/// Mic samples kept waiting for the analysis thread, in seconds.
const MIC_BUFFER_SECONDS: u32 = 1;
/// Metronome hits waiting for the screen (a few seconds' worth).
const HIT_SLOTS: usize = 256;

/// Something went wrong opening audio.
#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    /// The phone or computer has no speaker or microphone we can use.
    #[error("no {0} device found")]
    NoDevice(&'static str),
    /// The user (or the system) did not allow the microphone.
    #[error("microphone permission denied")]
    PermissionDenied,
    /// The device uses a sample type we do not handle yet.
    #[error("unsupported sample format {0}")]
    UnsupportedFormat(SampleFormat),
    /// cpal or the operating system refused.
    #[error("audio system error: {0}")]
    Backend(cpal::Error),
    /// Setting up the platform (permission, audio session) failed.
    #[error("platform error: {0}")]
    Platform(String),
}

impl From<cpal::Error> for AudioError {
    fn from(e: cpal::Error) -> AudioError {
        match e.kind() {
            ErrorKind::PermissionDenied => AudioError::PermissionDenied,
            _ => AudioError::Backend(e),
        }
    }
}

/// How the running streams are doing. Anything but `Ok` means: drop the
/// engine and start a new one (it then picks up the new default device).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Health {
    Ok,
    /// Headphones or a Bluetooth device were plugged in or out.
    DeviceChanged,
    /// The speaker or mic went away (unplugged, taken by a phone call).
    DeviceLost,
    /// The microphone permission was taken away.
    PermissionDenied,
    /// Any other stream error.
    Failed,
}

impl Health {
    fn from_code(code: u8) -> Health {
        match code {
            0 => Health::Ok,
            1 => Health::DeviceChanged,
            2 => Health::DeviceLost,
            3 => Health::PermissionDenied,
            _ => Health::Failed,
        }
    }

    fn code(self) -> u8 {
        match self {
            Health::Ok => 0,
            Health::DeviceChanged => 1,
            Health::DeviceLost => 2,
            Health::PermissionDenied => 3,
            Health::Failed => 4,
        }
    }

    /// What a stream error means for the app; `None` for a harmless glitch.
    pub fn after(kind: ErrorKind) -> Option<Health> {
        match kind {
            ErrorKind::Xrun => None,
            ErrorKind::DeviceChanged => Some(Health::DeviceChanged),
            ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated => {
                Some(Health::DeviceLost)
            }
            ErrorKind::PermissionDenied => Some(Health::PermissionDenied),
            _ => Some(Health::Failed),
        }
    }
}

/// State shared with the callbacks (all atomics).
#[derive(Debug, Default)]
struct Shared {
    /// Time from start to the first output callback, µs (0 = not yet).
    first_callback_us: AtomicU64,
    /// How far ahead of the speaker samples are written, µs (0 = not known).
    output_buffer_us: AtomicU64,
    level_bits: AtomicU32,
    health: AtomicU8,
    /// Mixer position at the start of the latest output buffer.
    callback_position: AtomicU64,
    /// When that buffer was asked for, µs after start (0 = not yet).
    callback_us: AtomicU64,
    /// Score position after the latest buffer, plus 1 (0 = no score).
    score_position: AtomicU64,
    /// Place in the recording after the latest buffer, plus 1 (0 = none).
    track_position: AtomicU64,
}

impl Shared {
    fn report(&self, e: &cpal::Error) {
        if let Some(h) = Health::after(e.kind()) {
            self.health.store(h.code(), Ordering::Relaxed);
        }
    }
}

/// Fill one output buffer: apply waiting commands, then mix. This is the
/// whole output callback; it never allocates.
/// Metronome hits go to `hits` so the screen can flash in time (dropped if
/// the screen is behind).
pub fn render_output<T: Sample + FromSample<f32>>(
    mixer: &mut Mixer,
    commands: &mut Consumer<Command>,
    hits: &mut Producer<Hit>,
    data: &mut [T],
    channels: usize,
) {
    while let Ok(command) = commands.pop() {
        mixer.apply(command);
    }
    for frame in data.chunks_mut(channels.max(1)) {
        frame.fill(T::from_sample(mixer.next_sample()));
        if let Some(hit) = mixer.take_hit() {
            let _ = hits.push(hit);
        }
    }
}

/// Take one input buffer: mix channels to mono, queue the samples for the
/// analysis thread (dropping them if it is behind) and return the RMS level.
/// This is the whole input callback; it never allocates.
pub fn capture_input<T: Sample>(data: &[T], channels: usize, samples: &mut Producer<f32>) -> f32
where
    f32: FromSample<T>,
{
    let mut sum = 0.0_f64;
    let mut frames = 0_u32;
    for frame in data.chunks(channels.max(1)) {
        let mono = frame.iter().map(|s| f32::from_sample(*s)).sum::<f32>() / frame.len() as f32;
        sum += f64::from(mono) * f64::from(mono);
        frames += 1;
        let _ = samples.push(mono);
    }
    if frames == 0 {
        return 0.0;
    }
    (sum / f64::from(frames)).sqrt() as f32
}

/// Mic samples for the analysis thread (mono, at [`MicSamples::rate`]).
pub struct MicSamples {
    rate: u32,
    samples: Consumer<f32>,
}

impl MicSamples {
    /// A queue of `capacity` samples at `rate`, and the end that fills it.
    /// The engine uses this for the mic; tests use it as a fake mic.
    pub fn queue(rate: u32, capacity: usize) -> (Producer<f32>, MicSamples) {
        let (producer, samples) = RingBuffer::new(capacity);
        (producer, MicSamples { rate, samples })
    }

    /// Samples per second.
    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Move every waiting sample to the end of `out`.
    pub fn read_into(&mut self, out: &mut Vec<f32>) {
        let waiting = self.samples.slots();
        if let Ok(chunk) = self.samples.read_chunk(waiting) {
            out.extend(chunk);
        }
    }
}

/// The app's one audio engine: the speaker (with its mixer) and, when
/// asked, the microphone. Sound stops when it is dropped.
pub struct AudioEngine {
    _output: cpal::Stream,
    input: Option<cpal::Stream>,
    commands: Producer<Command>,
    hits: Consumer<Hit>,
    shared: Arc<Shared>,
    rate: u32,
    started: Instant,
}

impl AudioEngine {
    /// Open the default speaker. It plays silence until sent a [`Command`].
    pub fn start() -> Result<AudioEngine, AudioError> {
        platform::prepare_session()?;
        let started = Instant::now();
        let device = cpal::default_host()
            .default_output_device()
            .ok_or(AudioError::NoDevice("output"))?;
        let config = device.default_output_config()?;
        let shared = Arc::new(Shared::default());
        let (commands, receiver) = RingBuffer::new(COMMAND_SLOTS);
        let (hit_sender, hits) = RingBuffer::new(HIT_SLOTS);
        let rate = config.sample_rate();
        let queues = (receiver, hit_sender);
        let stream = match config.sample_format() {
            SampleFormat::F32 => {
                output_stream::<f32>(&device, config.into(), queues, &shared, started)?
            }
            SampleFormat::I16 => {
                output_stream::<i16>(&device, config.into(), queues, &shared, started)?
            }
            other => return Err(AudioError::UnsupportedFormat(other)),
        };
        stream.play()?;
        Ok(AudioEngine {
            _output: stream,
            input: None,
            commands,
            hits,
            shared,
            rate,
            started,
        })
    }

    /// Change what plays. `false` if the audio thread is not keeping up.
    pub fn send(&mut self, command: Command) -> bool {
        self.commands.push(command).is_ok()
    }

    /// Start the default microphone. On Android call
    /// [`request_mic_permission`] first. Hand the result to an analysis thread.
    pub fn start_mic(&mut self) -> Result<MicSamples, AudioError> {
        let device = cpal::default_host()
            .default_input_device()
            .ok_or(AudioError::NoDevice("input"))?;
        let config = device.default_input_config()?;
        let rate = config.sample_rate();
        let (producer, samples) = MicSamples::queue(rate, (rate * MIC_BUFFER_SECONDS) as usize);
        let stream = match config.sample_format() {
            SampleFormat::F32 => {
                input_stream::<f32>(&device, config.into(), producer, &self.shared)?
            }
            SampleFormat::I16 => {
                input_stream::<i16>(&device, config.into(), producer, &self.shared)?
            }
            other => return Err(AudioError::UnsupportedFormat(other)),
        };
        stream.play()?;
        self.input = Some(stream);
        Ok(samples)
    }

    /// Stop the microphone.
    pub fn stop_mic(&mut self) {
        self.input = None;
        self.shared.level_bits.store(0, Ordering::Relaxed);
    }

    /// Whether the microphone is on.
    pub fn mic_on(&self) -> bool {
        self.input.is_some()
    }

    /// Loudness of the latest mic buffer, as RMS in 0.0..=1.0.
    pub fn level(&self) -> f32 {
        f32::from_bits(self.shared.level_bits.load(Ordering::Relaxed))
    }

    /// How the streams are doing.
    pub fn health(&self) -> Health {
        Health::from_code(self.shared.health.load(Ordering::Relaxed))
    }

    /// Time from `start` until the sound card first asked for samples, in ms.
    pub fn start_to_first_callback_ms(&self) -> Option<f64> {
        micros_to_ms(self.shared.first_callback_us.load(Ordering::Relaxed))
    }

    /// How far ahead of the speaker the samples are written (buffer latency), in ms.
    pub fn output_buffer_ms(&self) -> Option<f64> {
        micros_to_ms(self.shared.output_buffer_us.load(Ordering::Relaxed))
    }

    /// Output samples per second.
    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Move the metronome hits played since the last call into `out`.
    pub fn take_hits(&mut self, out: &mut Vec<Hit>) {
        while let Ok(hit) = self.hits.pop() {
            out.push(hit);
        }
    }

    /// Where the playing score has been mixed up to, in samples from its
    /// start (`None` when no score is playing). The speaker is about
    /// one output buffer behind.
    pub fn score_position(&self) -> Option<u64> {
        self.shared
            .score_position
            .load(Ordering::Relaxed)
            .checked_sub(1)
    }

    /// Which sample of the recording is playing (`None` when none is).
    pub fn track_position(&self) -> Option<u64> {
        self.shared
            .track_position
            .load(Ordering::Relaxed)
            .checked_sub(1)
    }

    /// The mixer sample coming out of the speaker right now: the latest
    /// buffer's start, plus the time since, minus the output latency.
    /// `None` before the first buffer.
    pub fn audible_sample(&self) -> Option<u64> {
        let at_us = self.shared.callback_us.load(Ordering::Relaxed);
        if at_us == 0 {
            return None;
        }
        let now_us = u64::try_from(self.started.elapsed().as_micros()).unwrap_or(u64::MAX);
        let ahead_us = self.shared.output_buffer_us.load(Ordering::Relaxed);
        let position = self.shared.callback_position.load(Ordering::Relaxed);
        Some(audible(
            position,
            now_us.saturating_sub(at_us),
            ahead_us,
            self.rate,
        ))
    }
}

/// Sample at the speaker: `position` plus `since_us`, minus `ahead_us`.
fn audible(position: u64, since_us: u64, ahead_us: u64, rate: u32) -> u64 {
    let samples = |us: u64| us * u64::from(rate) / 1_000_000;
    (position + samples(since_us)).saturating_sub(samples(ahead_us))
}

fn output_stream<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    (mut commands, mut hits): (Consumer<Command>, Producer<Hit>),
    shared: &Arc<Shared>,
    started: Instant,
) -> Result<cpal::Stream, AudioError> {
    let channels = usize::from(config.channels);
    let mut mixer = Mixer::new(config.sample_rate);
    let data_shared = Arc::clone(shared);
    let error_shared = Arc::clone(shared);
    let stream = device.build_output_stream(
        config,
        move |data: &mut [T], info: &cpal::OutputCallbackInfo| {
            // Reading the clock is a system call, not an allocation or a lock.
            let us = u64::try_from(started.elapsed().as_micros().max(1)).unwrap_or(u64::MAX);
            if data_shared.first_callback_us.load(Ordering::Relaxed) == 0 {
                data_shared.first_callback_us.store(us, Ordering::Relaxed);
            }
            data_shared.callback_us.store(us, Ordering::Relaxed);
            data_shared
                .callback_position
                .store(mixer.position(), Ordering::Relaxed);
            let ts = info.timestamp();
            let ahead = ts.playback.duration_since(ts.callback).as_micros();
            data_shared
                .output_buffer_us
                .store(u64::try_from(ahead).unwrap_or(u64::MAX), Ordering::Relaxed);
            render_output(&mut mixer, &mut commands, &mut hits, data, channels);
            let score = mixer.score_position().map_or(0, |p| p.saturating_add(1));
            data_shared.score_position.store(score, Ordering::Relaxed);
            let track = mixer.track_position().map_or(0, |p| p.saturating_add(1));
            data_shared.track_position.store(track, Ordering::Relaxed);
        },
        move |e| error_shared.report(&e),
        None,
    )?;
    Ok(stream)
}

fn input_stream<T: SizedSample + Sample>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mut samples: Producer<f32>,
    shared: &Arc<Shared>,
) -> Result<cpal::Stream, AudioError>
where
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels);
    let data_shared = Arc::clone(shared);
    let error_shared = Arc::clone(shared);
    let stream = device.build_input_stream(
        config,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            let level = capture_input(data, channels, &mut samples);
            data_shared
                .level_bits
                .store(level.to_bits(), Ordering::Relaxed);
        },
        move |e| error_shared.report(&e),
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
    fn stream_errors_become_health() {
        assert_eq!(Health::after(ErrorKind::Xrun), None);
        assert_eq!(
            Health::after(ErrorKind::DeviceChanged),
            Some(Health::DeviceChanged)
        );
        assert_eq!(
            Health::after(ErrorKind::DeviceNotAvailable),
            Some(Health::DeviceLost)
        );
        assert_eq!(
            Health::after(ErrorKind::StreamInvalidated),
            Some(Health::DeviceLost)
        );
        assert_eq!(
            Health::after(ErrorKind::PermissionDenied),
            Some(Health::PermissionDenied)
        );
        assert_eq!(Health::after(ErrorKind::BackendError), Some(Health::Failed));
        for h in [
            Health::Ok,
            Health::DeviceChanged,
            Health::DeviceLost,
            Health::PermissionDenied,
            Health::Failed,
        ] {
            assert_eq!(Health::from_code(h.code()), h);
        }
    }

    #[test]
    fn shared_records_the_last_real_problem() {
        let shared = Shared::default();
        shared.report(&cpal::Error::new(ErrorKind::Xrun));
        assert_eq!(
            Health::from_code(shared.health.load(Ordering::Relaxed)),
            Health::Ok
        );
        shared.report(&cpal::Error::new(ErrorKind::DeviceNotAvailable));
        assert_eq!(
            Health::from_code(shared.health.load(Ordering::Relaxed)),
            Health::DeviceLost
        );
    }

    #[test]
    fn permission_errors_are_named() {
        let e: AudioError = cpal::Error::new(ErrorKind::PermissionDenied).into();
        assert!(matches!(e, AudioError::PermissionDenied));
        let e: AudioError = cpal::Error::new(ErrorKind::DeviceBusy).into();
        assert!(matches!(e, AudioError::Backend(_)));
    }

    #[test]
    fn capture_mixes_to_mono_and_measures_level() {
        let (mut producer, mut mic) = MicSamples::queue(48_000, 8);
        let stereo = [0.5_f32, 0.5, -0.5, -0.5, 0.5, 0.5];
        let level = capture_input(&stereo, 2, &mut producer);
        assert!((level - 0.5).abs() < 1e-6);
        let mut got = Vec::new();
        mic.read_into(&mut got);
        assert_eq!(got, [0.5, -0.5, 0.5]);
        assert_eq!(capture_input::<f32>(&[], 2, &mut producer), 0.0);
        // A full queue drops samples instead of waiting.
        capture_input(&[0.1_f32; 20], 1, &mut producer);
        got.clear();
        mic.read_into(&mut got);
        assert_eq!(got.len(), 8);
        assert_eq!(mic.rate(), 48_000);
    }

    #[test]
    fn render_applies_commands_then_fills_every_channel() {
        let mut mixer = Mixer::new(48_000);
        let (mut send, mut receive) = RingBuffer::new(4);
        let (mut hit_sender, mut hits) = RingBuffer::new(4);
        let mut out = [1.0_f32; 8];
        render_output(&mut mixer, &mut receive, &mut hit_sender, &mut out, 2);
        assert_eq!(out, [0.0; 8]);
        send.push(Command::Tone(Some(1_000.0))).unwrap();
        send.push(Command::Metronome(Some(Default::default())))
            .unwrap();
        render_output(&mut mixer, &mut receive, &mut hit_sender, &mut out, 2);
        assert!(out.chunks(2).all(|f| f[0] == f[1]));
        assert!(out.iter().any(|s| *s != 0.0));
        // The metronome's first hit (at mixer sample 4) is passed on.
        assert_eq!(hits.pop().unwrap().sample, 4);
        assert!(hits.pop().is_err());
    }

    #[test]
    fn audible_sample_subtracts_the_output_latency() {
        // Buffer started at 48 000; 10 ms later; speaker 20 ms behind.
        assert_eq!(audible(48_000, 10_000, 20_000, 48_000), 47_520);
        assert_eq!(audible(100, 0, 20_000, 48_000), 0);
    }
}
