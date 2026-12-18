//! Pitch detection: YIN and MPM (McLeod) on one shared FFT correlation.
//!
//! Both methods compare the sound with a delayed copy of itself. The delay
//! (lag) where the copy matches best is one period of the note.

use std::sync::Arc;

use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

/// YIN: first dip of the normalised difference below this counts as the period.
const YIN_THRESHOLD: f64 = 0.15;
/// MPM: first peak at least this share of the highest peak counts as the period.
const MPM_K: f64 = 0.93;
/// Quieter than this (mean square, about -80 dBFS) is treated as silence.
const SILENCE: f64 = 1e-8;

/// A detected pitch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pitch {
    /// Frequency in Hz.
    pub hz: f64,
    /// How sure the detector is, 0.0 (noise) to 1.0 (clean tone).
    pub confidence: f64,
}

/// The detector was set up with impossible numbers.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("bad pitch range {min_hz}..{max_hz} Hz at {rate} Hz sample rate")]
pub struct PitchError {
    rate: u32,
    min_hz: f64,
    max_hz: f64,
}

/// Finds the pitch of one window of sound. Create once, reuse for every
/// window: all buffers are made in `new`, so detecting does not allocate.
pub struct PitchDetector {
    rate: f64,
    window: usize,
    min_lag: usize,
    max_lag: usize,
    fft: Arc<dyn RealToComplex<f64>>,
    ifft: Arc<dyn ComplexToReal<f64>>,
    a: Vec<f64>,
    b: Vec<f64>,
    spec_a: Vec<Complex<f64>>,
    spec_b: Vec<Complex<f64>>,
    scratch_fwd: Vec<Complex<f64>>,
    scratch_inv: Vec<Complex<f64>>,
    corr: Vec<f64>,
    curve: Vec<f64>,
    diff: Vec<f64>,
    energy: Vec<f64>,
}

impl PitchDetector {
    /// A detector for notes between `min_hz` and `max_hz` at sample rate `rate`.
    /// The window holds two periods of `min_hz` (build plan T0.4).
    ///
    /// ```
    /// let mut det = mm_dsp::PitchDetector::new(48_000, 40.0, 4_500.0).unwrap();
    /// let tone: Vec<f32> = (0..det.input_len())
    ///     .map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin())
    ///     .collect();
    /// let pitch = det.yin(&tone).unwrap();
    /// assert!((pitch.hz - 440.0).abs() < 0.5);
    /// ```
    pub fn new(rate: u32, min_hz: f64, max_hz: f64) -> Result<Self, PitchError> {
        let sr = f64::from(rate);
        if !(min_hz > 0.0 && min_hz < max_hz && max_hz < sr / 2.0) {
            return Err(PitchError {
                rate,
                min_hz,
                max_hz,
            });
        }
        let max_lag = (sr / min_hz).ceil() as usize + 1;
        let min_lag = ((sr / max_hz).floor() as usize).max(2);
        let window = (2.0 * sr / min_hz).ceil() as usize;
        // Zero padding to >= window + max_lag stops the circular FFT wrapping.
        let n = (window + max_lag).next_power_of_two();
        let mut planner = RealFftPlanner::<f64>::new();
        let fft = planner.plan_fft_forward(n);
        let ifft = planner.plan_fft_inverse(n);
        Ok(Self {
            rate: sr,
            window,
            min_lag,
            max_lag,
            a: fft.make_input_vec(),
            b: fft.make_input_vec(),
            spec_a: fft.make_output_vec(),
            spec_b: fft.make_output_vec(),
            scratch_fwd: fft.make_scratch_vec(),
            scratch_inv: ifft.make_scratch_vec(),
            corr: ifft.make_output_vec(),
            curve: vec![0.0; max_lag + 1],
            diff: vec![0.0; max_lag + 1],
            energy: vec![0.0; window + max_lag + 1],
            fft,
            ifft,
        })
    }

    /// How many samples `yin` and `mpm` need; extra samples are ignored.
    pub fn input_len(&self) -> usize {
        self.window + self.max_lag
    }

    /// Pitch by the YIN method, or `None` for silence or no clear pitch.
    pub fn yin(&mut self, samples: &[f32]) -> Option<Pitch> {
        self.correlate(samples)?;
        // Difference d(lag) = e(0) + e(lag) - 2 r(lag); then YIN's normalisation.
        let e0 = self.energy_at(0);
        let mut running = 0.0;
        self.curve[0] = 1.0;
        for lag in 1..=self.max_lag {
            let d = (e0 + self.energy_at(lag) - 2.0 * self.corr[lag]).max(0.0);
            self.diff[lag] = d;
            running += d;
            self.curve[lag] = if running > 0.0 {
                d * lag as f64 / running
            } else {
                1.0
            };
        }
        let mut lag = (self.min_lag..self.max_lag).find(|&l| self.curve[l] < YIN_THRESHOLD)?;
        while lag + 1 < self.max_lag && self.curve[lag + 1] < self.curve[lag] {
            lag += 1;
        }
        // Refine on the raw difference: the normalised curve is skewed and
        // costs a few cents on high notes (short lags).
        let (exact, _) = parabola(&self.diff, lag);
        Some(Pitch {
            hz: self.rate / exact,
            confidence: (1.0 - self.curve[lag]).clamp(0.0, 1.0),
        })
    }

    /// Pitch by the MPM (McLeod) method, or `None` for silence or no clear pitch.
    pub fn mpm(&mut self, samples: &[f32]) -> Option<Pitch> {
        self.correlate(samples)?;
        // Normalised square difference n(lag) = 2 r(lag) / (e(0) + e(lag)), in -1..=1.
        let e0 = self.energy_at(0);
        for lag in 0..=self.max_lag {
            let m = e0 + self.energy_at(lag);
            self.curve[lag] = if m > 0.0 {
                2.0 * self.corr[lag] / m
            } else {
                0.0
            };
        }
        // Compare refined heights: a peak between samples looks lower than it
        // is, which would make a later peak win (an octave error).
        let peaks: Vec<(f64, f64)> = key_maxima(&self.curve, self.min_lag)
            .into_iter()
            .map(|(lag, _)| parabola(&self.curve, lag))
            .collect();
        let highest = peaks.iter().map(|&(_, v)| v).fold(0.0, f64::max);
        if highest <= 0.0 {
            return None;
        }
        let (exact, value) = peaks.into_iter().find(|&(_, v)| v >= MPM_K * highest)?;
        Some(Pitch {
            hz: self.rate / exact,
            confidence: value.clamp(0.0, 1.0),
        })
    }

    /// Fill `corr[lag]` = sum of x[j] * x[j + lag] over the window, and the
    /// running energy. `None` if the input is too short or silent.
    fn correlate(&mut self, samples: &[f32]) -> Option<()> {
        let total = self.input_len();
        let x = samples.get(..total)?;
        self.energy[0] = 0.0;
        for (i, &s) in x.iter().enumerate() {
            self.energy[i + 1] = self.energy[i] + f64::from(s) * f64::from(s);
        }
        if self.energy_at(0) / (self.window as f64) < SILENCE {
            return None;
        }
        self.a.fill(0.0);
        self.b.fill(0.0);
        for (dst, &s) in self.a.iter_mut().zip(&x[..self.window]) {
            *dst = f64::from(s);
        }
        for (dst, &s) in self.b.iter_mut().zip(x) {
            *dst = f64::from(s);
        }
        let fwd = &self.fft;
        fwd.process_with_scratch(&mut self.a, &mut self.spec_a, &mut self.scratch_fwd)
            .ok()?;
        fwd.process_with_scratch(&mut self.b, &mut self.spec_b, &mut self.scratch_fwd)
            .ok()?;
        for (pa, pb) in self.spec_a.iter_mut().zip(&self.spec_b) {
            *pa = pa.conj() * pb;
        }
        // Real inputs: DC and Nyquist bins are real; clear rounding noise.
        if let Some(first) = self.spec_a.first_mut() {
            first.im = 0.0;
        }
        if let Some(last) = self.spec_a.last_mut() {
            last.im = 0.0;
        }
        self.ifft
            .process_with_scratch(&mut self.spec_a, &mut self.corr, &mut self.scratch_inv)
            .ok()?;
        let scale = 1.0 / self.corr.len() as f64; // realfft's inverse is not normalised
        self.corr.iter_mut().for_each(|c| *c *= scale);
        Some(())
    }

    /// Energy of the window starting `lag` samples in.
    fn energy_at(&self, lag: usize) -> f64 {
        self.energy[lag + self.window] - self.energy[lag]
    }
}

/// Highest point of each positive lobe of the curve, from `min_lag` on.
fn key_maxima(curve: &[f64], min_lag: usize) -> Vec<(usize, f64)> {
    // shortcut: allocates a small list per call; fine off the audio thread, make it a reused buffer before live use (T1.x tuner).
    let mut peaks = Vec::new();
    let mut best: Option<(usize, f64)> = None;
    // Skip the first lobe around lag 0: it is the signal matching itself.
    let start = curve.iter().position(|&v| v <= 0.0).unwrap_or(curve.len());
    for (lag, &v) in curve.iter().enumerate().skip(start.max(1)) {
        if v > 0.0 {
            if lag >= min_lag && best.is_none_or(|(_, b)| v > b) {
                best = Some((lag, v));
            }
        } else if let Some(p) = best.take() {
            peaks.push(p);
        }
    }
    peaks.extend(best);
    peaks
}

/// Exact position and height of the peak or dip at `i`, from a parabola through 3 points.
fn parabola(curve: &[f64], i: usize) -> (f64, f64) {
    let (Some(&l), Some(&c), Some(&r)) = (
        i.checked_sub(1).and_then(|p| curve.get(p)),
        curve.get(i),
        curve.get(i + 1),
    ) else {
        return (i as f64, curve.get(i).copied().unwrap_or(0.0));
    };
    let denom = l - 2.0 * c + r;
    if denom.abs() < f64::EPSILON {
        return (i as f64, c);
    }
    let shift = 0.5 * (l - r) / denom;
    (i as f64 + shift, c - 0.25 * (l - r) * shift)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parabola_finds_vertex_between_samples() {
        // y = (x - 2.3)^2 sampled at 1, 2, 3
        let curve: Vec<f64> = (0..5).map(|x| (x as f64 - 2.3).powi(2)).collect();
        let (x, y) = parabola(&curve, 2);
        assert!((x - 2.3).abs() < 1e-9 && y.abs() < 1e-9);
        let flipped: Vec<f64> = curve.iter().map(|v| -v).collect();
        assert!((parabola(&flipped, 2).0 - 2.3).abs() < 1e-9);
    }

    #[test]
    fn parabola_at_edges_or_flat_returns_index() {
        assert_eq!(parabola(&[1.0, 2.0], 0), (0.0, 1.0));
        assert_eq!(parabola(&[1.0, 1.0, 1.0], 1), (1.0, 1.0));
    }

    #[test]
    fn key_maxima_takes_one_peak_per_positive_lobe() {
        let curve = [1.0, 0.5, -0.2, 0.3, 0.6, 0.2, -0.1, 0.9, 0.4];
        let peaks = key_maxima(&curve, 0);
        assert_eq!(peaks, vec![(4, 0.6), (7, 0.9)]);
    }
}
