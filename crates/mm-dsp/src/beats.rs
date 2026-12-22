//! Finding the beat: how fast the music is, and where each beat falls.

use realfft::RealFftPlanner;

/// Samples looked at for one moment.
const FRAME: usize = 2_048;
/// Moments a second.
const PER_SECOND: f64 = 100.0;
/// Slowest and fastest speed looked for, in beats a minute.
const BPM: (f64, f64) = (50.0, 180.0);
/// How strongly beats keep the same distance (Ellis 2007, "Beat Tracking by
/// Dynamic Programming").
const STEADY: f64 = 1_500.0;

/// The start of every beat in seconds, from the first sound on. `bpm` is the
/// speed if it is known. Silence gives no beats.
///
/// ```
/// // Four short tones, one every half second.
/// let sound: Vec<f32> = (0..88_200)
///     .map(|i| {
///         let t = (i % 22_050) as f32 / 44_100.0;
///         (-20.0 * t).exp() * (t * 440.0 * std::f32::consts::TAU).sin()
///     })
///     .collect();
/// let beats = mm_dsp::beat_times(&sound, 44_100, Some(120.0));
/// assert_eq!(beats.len(), 4);
/// assert!((beats[2] - 1.0).abs() < 0.03);
/// ```
pub fn beat_times(samples: &[f32], rate: u32, bpm: Option<f64>) -> Vec<f64> {
    let strikes = strikes(samples, rate);
    let loudest = strikes.iter().copied().fold(0.0, f64::max);
    let Some(first) = strikes.iter().position(|s| *s > loudest * 0.2) else {
        return Vec::new(); // silence: nothing is above zero
    };
    let strikes = &strikes[first..];
    let bpm = bpm.unwrap_or_else(|| speed(strikes));
    let period = PER_SECOND * 60.0 / bpm.clamp(20.0, 300.0);
    track(strikes, period)
        .into_iter()
        .map(|i| (first + i) as f64 / PER_SECOND)
        .collect()
}

/// How much louder each moment is than the one before, over all pitches.
fn strikes(samples: &[f32], rate: u32) -> Vec<f64> {
    let hop = f64::from(rate) / PER_SECOND;
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(FRAME);
    let (mut input, mut out) = (fft.make_input_vec(), fft.make_output_vec());
    let mut before = vec![0.0_f64; out.len()];
    let moments = (samples.len() as f64 / hop) as usize;
    let mut found = Vec::with_capacity(moments);
    for m in 0..moments {
        // The frame's middle is the moment.
        let from = (m as f64 * hop) as isize - (FRAME / 2) as isize;
        for (i, x) in input.iter_mut().enumerate() {
            let place = usize::try_from(from + i as isize).ok();
            let sample = place.and_then(|p| samples.get(p)).copied().unwrap_or(0.0);
            *x = sample * crate::hann(i, FRAME);
        }
        if fft.process(&mut input, &mut out).is_err() {
            break; // cannot happen: the buffers come from the plan
        }
        let mut rise = 0.0;
        for (old, new) in before.iter_mut().zip(&out) {
            let now = (1.0 + 10.0 * f64::from(new.norm())).ln();
            rise += (now - *old).max(0.0);
            *old = now;
        }
        found.push(rise);
    }
    // Take away the hiss: only what stands out from its half second counts.
    let around = (PER_SECOND / 4.0) as usize;
    (0..found.len())
        .map(|i| {
            let near = &found[i.saturating_sub(around)..(i + around).min(found.len())];
            let mean = near.iter().sum::<f64>() / near.len() as f64;
            (found[i] - 1.2 * mean).max(0.0)
        })
        .collect()
}

/// Beats a minute that repeat best; close calls go to the speed nearest 100.
fn speed(strikes: &[f64]) -> f64 {
    // Two strikes a hundredth apart still match.
    let wide: Vec<f64> = (0..strikes.len())
        .map(|i| {
            let near = |d: isize| {
                let at = i.checked_add_signed(d);
                at.and_then(|a| strikes.get(a)).copied().unwrap_or(0.0)
            };
            near(0) + 0.7 * (near(-1) + near(1)) + 0.3 * (near(-2) + near(2))
        })
        .collect();
    let same = |lag: f64| {
        let lag = lag.round() as usize;
        let pairs = wide.iter().zip(wide.iter().skip(lag));
        pairs.map(|(a, b)| a * b).sum::<f64>() / wide.len().saturating_sub(lag).max(1) as f64
    };
    let fit = |bpm: f64| {
        let period = PER_SECOND * 60.0 / bpm;
        let repeats: f64 = [1.0, 2.0, 3.0, 4.0].iter().map(|k| same(k * period)).sum();
        repeats * (-0.5 * ((bpm / 100.0).log2() / 0.7).powi(2)).exp()
    };
    (0..=260)
        .map(|i| BPM.0 + f64::from(i) * (BPM.1 - BPM.0) / 260.0)
        .max_by(|a, b| fit(*a).total_cmp(&fit(*b)))
        .unwrap_or(100.0)
}

/// The best chain of beats about `period` moments apart, starting at 0.
fn track(strikes: &[f64], period: f64) -> Vec<usize> {
    let mean = strikes.iter().sum::<f64>() / strikes.len().max(1) as f64;
    let (near, far) = ((period * 0.6) as usize, (period * 1.6) as usize);
    let mut score: Vec<f64> = Vec::with_capacity(strikes.len());
    let mut from: Vec<Option<usize>> = Vec::with_capacity(strikes.len());
    for (i, s) in strikes.iter().enumerate() {
        let best = (i.saturating_sub(far)..=i.saturating_sub(near.max(1)))
            .filter(|j| *j < i && score[*j].is_finite())
            .map(|j| {
                let off = ((i - j) as f64 / period).ln();
                (score[j] - STEADY * off * off, j)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let here = (s / mean.max(f64::MIN_POSITIVE)).min(20.0);
        // Only the very first moment may start a chain.
        score.push(match best {
            Some((before, _)) => before + here,
            None if i == 0 => 0.0,
            None => f64::NEG_INFINITY,
        });
        from.push(best.map(|b| b.1));
    }
    // End where the chain is best, in the time of the last whole beat; what is
    // left after it is the end of that beat.
    let end = score.len().saturating_sub((period * 0.5) as usize).max(1);
    let last = end.saturating_sub(period as usize);
    let mut at = (last..end.min(score.len())).max_by(|a, b| score[*a].total_cmp(&score[*b]));
    let mut beats = Vec::new();
    while let Some(i) = at {
        beats.push(i);
        at = from[i];
    }
    beats.reverse();
    beats
}
