//! End-to-end: the real Basic Pitch model on made-up sounds (T0.7).
#![allow(clippy::expect_used)]

use mm_test_support::{fade, silence, sine};
use mm_transcribe::{BasicPitch, SAMPLE_RATE};

fn tone(hz: f64, seconds: f64) -> Vec<f32> {
    // a pure tone: Basic Pitch also reports strong overtones as extra notes (see ADR-004)
    let mut t = sine(hz, SAMPLE_RATE, seconds, 0.5);
    fade(&mut t, SAMPLE_RATE, 0.01, 0.01);
    t
}

#[test]
fn a_held_a4_is_one_a4() {
    let model = BasicPitch::new().expect("model loads");
    let notes = model.transcribe(&tone(440.0, 1.5)).expect("runs");
    let pitches: Vec<u8> = notes.iter().map(|n| n.midi).collect();
    assert_eq!(pitches, vec![69], "{notes:?}");
}

#[test]
fn c_major_scale_is_8_right_notes() {
    let model = BasicPitch::new().expect("model loads");
    let midi = [60u8, 62, 64, 65, 67, 69, 71, 72];
    let mut audio = Vec::new();
    for m in midi {
        let hz = 440.0 * 2f64.powf((f64::from(m) - 69.0) / 12.0);
        audio.extend(tone(hz, 0.5));
        audio.extend(silence(SAMPLE_RATE, 0.1));
    }
    let notes = model.transcribe(&audio).expect("runs");
    let pitches: Vec<u8> = notes.iter().map(|n| n.midi).collect();
    assert_eq!(pitches, midi.to_vec(), "{notes:?}");
}

#[test]
fn silence_is_no_notes() {
    let model = BasicPitch::new().expect("model loads");
    let notes = model.transcribe(&silence(SAMPLE_RATE, 3.0)).expect("runs");
    assert!(notes.is_empty(), "{notes:?}");
}
