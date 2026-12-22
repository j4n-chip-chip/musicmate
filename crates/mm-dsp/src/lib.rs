//! `mm-dsp`: sound analysis (no I/O): level meter, pitch detection, tuner engine.
#![forbid(unsafe_code)]

mod beats;
mod chords;
mod melody;
mod pitch;
mod stretch;
mod track;
mod tuner;
pub use beats::beat_times;
pub use chords::{HeardChord, heard_chords};
pub use melody::{HeardNote, heard_notes};
pub use pitch::{Pitch, PitchDetector, PitchError};
pub use track::{TRACK_SEMITONES, TRACK_SPEEDS, Track};
pub use tuner::{Reading, Tuner};

/// Hann window: fades a frame in and out.
pub(crate) fn hann(i: usize, size: usize) -> f32 {
    let turn = std::f32::consts::TAU * i as f32 / size as f32;
    0.5 - 0.5 * turn.cos()
}

/// Root-mean-square loudness of samples in -1.0..=1.0. Empty input gives 0.0.
///
/// Takes an iterator so the audio thread can call it without allocating.
///
/// ```
/// let level = mm_dsp::rms([0.5_f32, -0.5, 0.5, -0.5]);
/// assert!((level - 0.5).abs() < 1e-6);
/// ```
pub fn rms(samples: impl IntoIterator<Item = f32>) -> f32 {
    let (sum, count) = samples.into_iter().fold((0.0_f64, 0_u64), |(s, n), x| {
        (s + f64::from(x) * f64::from(x), n + 1)
    });
    if count == 0 {
        return 0.0;
    }
    (sum / count as f64).sqrt() as f32
}

/// Quietest level the meter shows, in dB below full scale.
pub const METER_FLOOR_DB: f32 = -60.0;

/// How full a level meter should be (0.0..=1.0) for an RMS level.
/// The scale is in decibels: -60 dBFS or quieter is empty, 0 dBFS is full.
///
/// ```
/// assert_eq!(mm_dsp::meter_fraction(1.0), 1.0);
/// assert_eq!(mm_dsp::meter_fraction(0.0), 0.0);
/// ```
pub fn meter_fraction(rms: f32) -> f32 {
    if rms <= 0.0 {
        return 0.0;
    }
    let db = 20.0 * rms.log10();
    ((db - METER_FLOOR_DB) / -METER_FLOOR_DB).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rms_of_full_scale_sine_is_one_over_root_two() {
        let n = 48_000;
        let sine = (0..n).map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / n as f32).sin());
        assert!((rms(sine) - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-4);
    }

    #[test]
    fn rms_of_nothing_is_zero() {
        assert_eq!(rms(std::iter::empty()), 0.0);
    }

    #[test]
    fn meter_is_half_full_at_minus_30_db() {
        let minus_30_db = 10_f32.powf(-30.0 / 20.0);
        assert!((meter_fraction(minus_30_db) - 0.5).abs() < 1e-4);
    }

    #[test]
    fn meter_stays_in_range() {
        assert_eq!(meter_fraction(1e-9), 0.0);
        assert_eq!(meter_fraction(4.0), 1.0);
        assert_eq!(meter_fraction(-1.0), 0.0);
    }
}
