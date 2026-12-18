//! `mm-test-support`: test sounds made in code (T0.3). Used by tests only.
//!
//! All functions take a sample rate in Hz and a length in seconds,
//! and return mono samples in -1.0..=1.0.
#![forbid(unsafe_code)]

use std::f64::consts::TAU;

fn len(rate: u32, seconds: f64) -> usize {
    (f64::from(rate) * seconds).round().max(0.0) as usize
}

/// Build a wave from its phase in cycles (0.0, 0.25, ... 1.0 = one period).
fn wave(frequency_hz: f64, rate: u32, seconds: f64, shape: impl Fn(f64) -> f64) -> Vec<f32> {
    let step = frequency_hz / f64::from(rate);
    (0..len(rate, seconds))
        .map(|i| shape((i as f64 * step).fract()) as f32)
        .collect()
}

/// Pure tone with peak `amplitude`.
///
/// ```
/// let s = mm_test_support::sine(440.0, 48_000, 1.0, 0.5);
/// assert_eq!(s.len(), 48_000);
/// ```
pub fn sine(frequency_hz: f64, rate: u32, seconds: f64, amplitude: f32) -> Vec<f32> {
    let a = f64::from(amplitude);
    wave(frequency_hz, rate, seconds, |p| a * (p * TAU).sin())
}

/// Sawtooth made of `overtones` harmonics (1 = pure sine), scaled to peak `amplitude`.
/// Like a bowed string: rich in overtones.
///
/// ```
/// let s = mm_test_support::saw(220.0, 44_100, 0.5, 0.8, 10);
/// assert_eq!(s.len(), 22_050);
/// ```
pub fn saw(frequency_hz: f64, rate: u32, seconds: f64, amplitude: f32, overtones: u32) -> Vec<f32> {
    let raw = wave(frequency_hz, rate, seconds, |p| {
        (1..=overtones.max(1))
            .map(|k| (p * TAU * f64::from(k)).sin() / f64::from(k))
            .sum()
    });
    scale_to_peak(raw, amplitude)
}

fn scale_to_peak(mut signal: Vec<f32>, amplitude: f32) -> Vec<f32> {
    let peak = signal.iter().fold(0.0_f32, |m, x| m.max(x.abs()));
    if peak > 0.0 {
        signal.iter_mut().for_each(|x| *x *= amplitude / peak);
    }
    signal
}

/// Square wave with peak (and RMS) `amplitude`.
///
/// ```
/// let s = mm_test_support::square(330.0, 48_000, 0.01, 0.6);
/// assert!(s.iter().all(|x| x.abs() == 0.6));
/// ```
pub fn square(frequency_hz: f64, rate: u32, seconds: f64, amplitude: f32) -> Vec<f32> {
    let a = f64::from(amplitude);
    wave(
        frequency_hz,
        rate,
        seconds,
        |p| if p < 0.5 { a } else { -a },
    )
}

/// White noise with RMS loudness `rms_dbfs` (0 dB = full scale, -20 dB = ten times quieter).
/// The same `seed` always gives the same noise, so tests repeat exactly.
///
/// ```
/// let n = mm_test_support::white_noise(48_000, 0.1, -20.0, 1);
/// assert_eq!(n.len(), 4_800);
/// ```
pub fn white_noise(rate: u32, seconds: f64, rms_dbfs: f32, seed: u64) -> Vec<f32> {
    // Uniform noise in -a..a has RMS a / sqrt(3).
    let a = 10_f32.powf(rms_dbfs / 20.0) * 3_f32.sqrt();
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1; // xorshift must not start at 0
    (0..len(rate, seconds))
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let unit = (state >> 40) as f32 / (1u64 << 24) as f32; // 0.0..1.0
            a * (2.0 * unit - 1.0)
        })
        .collect()
}

/// Add `other` into `signal`, sample by sample (extra samples of `other` are ignored).
///
/// ```
/// let mut a = vec![0.1_f32, 0.2];
/// mm_test_support::mix_into(&mut a, &[0.5, 0.5, 0.5]);
/// assert_eq!(a, vec![0.6, 0.7]);
/// ```
pub fn mix_into(signal: &mut [f32], other: &[f32]) {
    signal.iter_mut().zip(other).for_each(|(s, o)| *s += o);
}

/// Tone whose pitch swings `depth_cents` up and down, `rate_hz` times a second (like a singer).
///
/// ```
/// let s = mm_test_support::vibrato(440.0, 48_000, 0.5, 0.5, 50.0, 5.0);
/// assert_eq!(s.len(), 24_000);
/// ```
pub fn vibrato(
    frequency_hz: f64,
    rate: u32,
    seconds: f64,
    amplitude: f32,
    depth_cents: f64,
    rate_hz: f64,
) -> Vec<f32> {
    let sr = f64::from(rate);
    let mut phase = 0.0_f64;
    (0..len(rate, seconds))
        .map(|i| {
            let value = (phase * TAU).sin() as f32 * amplitude;
            let cents = depth_cents * (TAU * rate_hz * i as f64 / sr).sin();
            phase = (phase + frequency_hz * 2_f64.powf(cents / 1200.0) / sr).fract();
            value
        })
        .collect()
}

/// Fade in over `in_seconds` and out over `out_seconds`, in place (straight-line fades).
///
/// ```
/// let mut s = vec![1.0_f32; 100];
/// mm_test_support::fade(&mut s, 100, 0.1, 0.1);
/// assert_eq!(s[0], 0.0);
/// ```
pub fn fade(signal: &mut [f32], rate: u32, in_seconds: f64, out_seconds: f64) {
    let total = signal.len();
    let fade_in = len(rate, in_seconds).min(total);
    let fade_out = len(rate, out_seconds).min(total);
    for (i, s) in signal.iter_mut().enumerate() {
        let mut gain = 1.0_f32;
        if i < fade_in {
            gain = i as f32 / fade_in as f32;
        }
        let from_end = total - 1 - i;
        if from_end < fade_out {
            gain = gain.min(from_end as f32 / fade_out as f32);
        }
        *s *= gain;
    }
}

/// Silence.
///
/// ```
/// assert_eq!(mm_test_support::silence(48_000, 0.5).len(), 24_000);
/// ```
pub fn silence(rate: u32, seconds: f64) -> Vec<f32> {
    vec![0.0; len(rate, seconds)]
}

#[cfg(test)]
mod tests;
