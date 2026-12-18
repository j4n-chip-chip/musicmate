//! T0.4: check our detector against the `pitch-detection` and `pyin` crates
//! (test references only, never used in the app). Findings are in
//! docs/adr/ADR-005-pitch-references.md.
#![allow(clippy::expect_used, clippy::panic)] // test code: failing loudly is the point (AGENTS.md rule 9)

use mm_dsp::PitchDetector;
use mm_test_support::sine;
use mm_theory::cents;
use pitch_detection::detector::PitchDetector as _;

const RATE: u32 = 48_000;

fn ours(want: f64) -> f64 {
    let mut det = PitchDetector::new(RATE, 50.0, 4_500.0).expect("detector");
    let s = sine(want, RATE, 0.5, 0.5);
    det.yin(&s[..det.input_len()]).expect("ours").hz
}

/// `pitch-detection` 0.3.0 reads clean tones up to ~10 cents off by itself,
/// so "within 1 cent of it" cannot hold. We check we are at least as close
/// to the true pitch as it is.
#[test]
fn at_least_as_accurate_as_pitch_detection_crate() {
    for want in [55.0, 110.0, 220.0, 440.0, 880.0] {
        let s = sine(want, RATE, 0.5, 0.5);
        // Its FFT scratch only fits when size + padding is a power of two.
        let frame: Vec<f64> = s[..4096].iter().map(|&x| f64::from(x)).collect();
        let mut det = pitch_detection::detector::mcleod::McLeodDetector::new(4096, 4096);
        let theirs = det
            .get_pitch(&frame, RATE as usize, 0.1, 0.7)
            .expect("theirs")
            .frequency;
        let (o, t) = (cents(ours(want), want).abs(), cents(theirs, want).abs());
        assert!(
            o <= 1.0 && o <= t,
            "{want} Hz: ours {o:.3} cents off, pitch-detection {t:.3}"
        );
    }
}

/// `pyin` 1.2.0 with 1-cent bins agrees with us within 1 cent.
#[test]
fn agrees_with_pyin_crate_within_1_cent() {
    for want in [55.0, 440.0] {
        let s: Vec<f64> = sine(want, RATE, 0.3, 0.5)
            .iter()
            .map(|&x| f64::from(x))
            .collect();
        // Narrow range keeps pyin's model small (it is slow); wider can panic inside pyin.
        let mut exec =
            pyin::PYINExecutor::new(want / 1.4, want * 1.4, RATE, 4096, None, None, Some(0.01));
        let (_, f0, voiced, _) = exec.pyin(&s, f64::NAN, pyin::Framing::Valid);
        let mid = f0.len() / 2;
        assert!(voiced[mid], "pyin found no pitch at {want} Hz");
        let d = cents(ours(want), f0[mid]).abs();
        assert!(d <= 1.0, "{want} Hz: {d:.3} cents from pyin");
    }
}
