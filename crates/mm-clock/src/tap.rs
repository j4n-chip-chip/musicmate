//! Tap tempo (T1.7): the tempo of the last few taps.

use crate::TEMPO_RANGE;

/// Taps further apart than this start a new count.
const RESTART_SECONDS: f64 = 3.0;
/// A gap this far (as a fraction) from the middle gap is ignored.
const OUTLIER: f64 = 0.25;

/// Remembers the last 5 taps (4 gaps) and turns them into a tempo.
#[derive(Clone, Copy, Debug, Default)]
pub struct TapTempo {
    times: [f64; 5],
    len: usize,
}

impl TapTempo {
    /// Record a tap at `seconds` (from any fixed start) and return the
    /// tempo of the last 4 gaps, leaving out gaps far from the others.
    /// `None` after the first tap.
    ///
    /// ```
    /// let mut tap = mm_clock::TapTempo::default();
    /// assert_eq!(tap.tap(0.0), None);
    /// assert_eq!(tap.tap(0.5), Some(120.0));
    /// ```
    pub fn tap(&mut self, seconds: f64) -> Option<f64> {
        let last = self.len.checked_sub(1).map(|i| self.times[i]);
        if last.is_some_and(|t| !(0.0..=RESTART_SECONDS).contains(&(seconds - t))) {
            self.len = 0;
        }
        if self.len == self.times.len() {
            self.times.rotate_left(1);
            self.len -= 1;
        }
        self.times[self.len] = seconds;
        self.len += 1;

        let mut gaps = [0.0; 4];
        let n = self.len - 1;
        for (i, gap) in gaps.iter_mut().take(n).enumerate() {
            *gap = self.times[i + 1] - self.times[i];
        }
        let gaps = &mut gaps[..n];
        if gaps.is_empty() {
            return None;
        }
        gaps.sort_by(f64::total_cmp);
        let middle = gaps[gaps.len() / 2];
        let (sum, count) = gaps
            .iter()
            .filter(|g| (*g - middle).abs() <= middle * OUTLIER)
            .fold((0.0, 0.0), |(s, c), g| (s + g, c + 1.0));
        let bpm = 60.0 / (sum / count);
        Some(bpm.clamp(TEMPO_RANGE.0, TEMPO_RANGE.1))
    }
}
