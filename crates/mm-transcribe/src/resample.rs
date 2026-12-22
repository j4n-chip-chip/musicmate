//! Changing the sample rate of a recording to the one the model wants.

use std::f64::consts::PI;

use crate::SAMPLE_RATE;

/// Zero crossings of the filter on each side; more is cleaner and slower.
const ZEROS: f64 = 16.0;

/// `samples` (mono, `rate` a second) at [`SAMPLE_RATE`]. Sounds too high for
/// the new rate are filtered out, so they don't come back as wrong notes.
///
/// ```
/// let half = mm_transcribe::resample(&[0.5; 44_100], 44_100);
/// assert_eq!(half.len(), 22_050);
/// assert!((half[10_000] - 0.5).abs() < 0.001);
/// ```
pub fn resample(samples: &[f32], rate: u32) -> Vec<f32> {
    if rate == SAMPLE_RATE || rate == 0 {
        return samples.to_vec();
    }
    let step = f64::from(rate) / f64::from(SAMPLE_RATE);
    // Cut just below half of the lower of the two rates.
    let cut = 0.95 * (1.0 / step).min(1.0);
    let reach = ZEROS / cut;
    let count = (samples.len() as f64 / step) as usize;
    (0..count)
        .map(|i| {
            let at = i as f64 * step;
            let first = (at - reach).ceil().max(0.0) as usize;
            let last = ((at + reach) as usize + 1).min(samples.len());
            let sum: f64 = samples
                .get(first..last)
                .unwrap_or_default()
                .iter()
                .enumerate()
                .map(|(j, s)| f64::from(*s) * filter((first + j) as f64 - at, cut, reach))
                .sum();
            sum as f32
        })
        .collect()
}

/// Low-pass filter (sinc) that fades out smoothly at `reach` samples.
fn filter(x: f64, cut: f64, reach: f64) -> f64 {
    let sinc = if x.abs() < 1e-9 {
        cut
    } else {
        (PI * x * cut).sin() / (PI * x)
    };
    let window = 0.5 + 0.5 * (PI * x / reach).cos();
    sinc * window
}
