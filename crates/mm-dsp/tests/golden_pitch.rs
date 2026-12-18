//! T0.4 golden tests: every tuning note in content/instruments.toml.
#![allow(clippy::expect_used, clippy::panic)] // test code: failing loudly is the point (AGENTS.md rule 9)

use mm_dsp::{Pitch, PitchDetector};
use mm_test_support::{mix_into, saw, sine, white_noise};
use mm_theory::{cents, midi_to_hz, note_to_midi};

const RATE: u32 = 48_000;

#[derive(serde::Deserialize)]
struct Content {
    instrument: Vec<Instrument>,
}

#[derive(serde::Deserialize)]
struct Instrument {
    name: String,
    lowest: String,
    tuning_notes: Vec<String>,
}

fn hz(note: &str) -> f64 {
    midi_to_hz(note_to_midi(note).unwrap_or_else(|| panic!("bad note {note}")))
}

fn instruments() -> Vec<Instrument> {
    let text = include_str!("../../../content/instruments.toml");
    toml::from_str::<Content>(text)
        .expect("instruments.toml parses")
        .instrument
}

/// Run `check` for every tuning note, with a detector sized for that instrument.
fn each_note(mut check: impl FnMut(&str, f64, &mut PitchDetector)) {
    for inst in instruments() {
        let mut det = PitchDetector::new(RATE, hz(&inst.lowest) * 0.9, 4_500.0).expect("detector");
        for note in &inst.tuning_notes {
            check(&format!("{} {note}", inst.name), hz(note), &mut det);
        }
    }
}

fn error_cents(found: Option<Pitch>, want: f64, label: &str) -> f64 {
    let p = found.unwrap_or_else(|| panic!("{label}: no pitch found"));
    cents(p.hz, want).abs()
}

#[test]
fn content_has_instruments_and_valid_notes() {
    let all = instruments();
    assert!(all.len() >= 10);
    for i in &all {
        assert!(note_to_midi(&i.lowest).is_some(), "{} lowest", i.name);
        assert!(!i.tuning_notes.is_empty(), "{}", i.name);
        for n in &i.tuning_notes {
            assert!(hz(n) >= hz(&i.lowest), "{} {n} below lowest", i.name);
        }
    }
}

#[test]
fn pure_440_reads_within_1_cent_both_methods() {
    let mut det = PitchDetector::new(RATE, 40.0, 4_500.0).expect("detector");
    let s = sine(440.0, RATE, 0.2, 0.5);
    let frame = &s[..det.input_len()];
    assert!(error_cents(det.yin(frame), 440.0, "yin") <= 1.0);
    assert!(error_cents(det.mpm(frame), 440.0, "mpm") <= 1.0);
}

#[test]
fn every_tuning_note_pure_tone_within_1_cent() {
    each_note(|label, want, det| {
        let s = sine(want, RATE, 0.5, 0.5);
        let frame = &s[..det.input_len()];
        let e = error_cents(det.yin(frame), want, label);
        assert!(e <= 1.0, "{label} yin {e:.3} cents");
        let e = error_cents(det.mpm(frame), want, label);
        assert!(e <= 1.0, "{label} mpm {e:.3} cents");
    });
}

#[test]
fn every_tuning_note_with_overtones_within_2_cents() {
    each_note(|label, want, det| {
        let overtones = ((20_000.0 / want) as u32).clamp(1, 20); // stay below Nyquist
        let s = saw(want, RATE, 0.5, 0.5, overtones);
        let frame = &s[..det.input_len()];
        let e = error_cents(det.yin(frame), want, label);
        assert!(e <= 2.0, "{label} yin {e:.3} cents");
        let e = error_cents(det.mpm(frame), want, label);
        assert!(e <= 2.0, "{label} mpm {e:.3} cents");
    });
}

#[test]
fn every_tuning_note_with_noise_at_minus_20_db_within_5_cents() {
    each_note(|label, want, det| {
        let overtones = ((20_000.0 / want) as u32).clamp(1, 20);
        let mut s = saw(want, RATE, 0.5, 0.5, overtones);
        // Noise 20 dB quieter than the note itself.
        let note_db = 20.0 * mm_dsp::rms(s.iter().copied()).log10();
        mix_into(&mut s, &white_noise(RATE, 0.5, note_db - 20.0, 42));
        let frame = &s[..det.input_len()];
        let e = error_cents(det.yin(frame), want, label);
        assert!(e <= 5.0, "{label} yin {e:.3} cents");
        let e = error_cents(det.mpm(frame), want, label);
        assert!(e <= 5.0, "{label} mpm {e:.3} cents");
    });
}

#[test]
fn no_octave_errors_on_low_e_41_hz() {
    let want = hz("E1");
    let mut det = PitchDetector::new(RATE, 37.0, 4_500.0).expect("detector");
    // Strong 2nd harmonic is what tricks detectors into reading an octave up.
    let mut s = sine(want, RATE, 0.5, 0.3);
    mix_into(&mut s, &sine(want * 2.0, RATE, 0.5, 0.6));
    mix_into(&mut s, &saw(want, RATE, 0.5, 0.3, 20));
    let frame = &s[..det.input_len()];
    for (name, p) in [("yin", det.yin(frame)), ("mpm", det.mpm(frame))] {
        let e = error_cents(p, want, name);
        assert!(e < 50.0, "{name} read {e:.1} cents off (octave error?)");
    }
}

#[test]
fn window_covers_two_periods_of_lowest_note() {
    let det = PitchDetector::new(RATE, 41.0, 4_500.0).expect("detector");
    let ms = det.input_len() as f64 * 1000.0 / f64::from(RATE);
    assert!(ms >= 50.0, "double bass window {ms:.1} ms");
    let det = PitchDetector::new(RATE, 27.0, 4_500.0).expect("detector");
    let ms = det.input_len() as f64 * 1000.0 / f64::from(RATE);
    assert!(ms >= 70.0, "piano bottom window {ms:.1} ms");
}

#[test]
fn silence_and_noise_give_no_pitch() {
    let mut det = PitchDetector::new(RATE, 40.0, 4_500.0).expect("detector");
    let quiet = vec![0.0_f32; det.input_len()];
    assert!(det.yin(&quiet).is_none());
    assert!(det.mpm(&quiet).is_none());
    let noise = white_noise(RATE, 0.5, -10.0, 9);
    let frame = &noise[..det.input_len()];
    let low_conf = |p: Option<Pitch>| p.is_none_or(|p| p.confidence < 0.5);
    assert!(low_conf(det.yin(frame)), "yin heard a pitch in noise");
}

#[test]
fn too_short_input_is_refused() {
    let mut det = PitchDetector::new(RATE, 40.0, 4_500.0).expect("detector");
    let s = sine(440.0, RATE, 0.001, 0.5);
    assert!(det.yin(&s).is_none());
    assert!(det.mpm(&s).is_none());
}

#[test]
fn bad_settings_are_refused() {
    assert!(PitchDetector::new(RATE, 0.0, 4_500.0).is_err());
    assert!(PitchDetector::new(RATE, 500.0, 400.0).is_err());
    assert!(PitchDetector::new(RATE, 40.0, 30_000.0).is_err());
}
