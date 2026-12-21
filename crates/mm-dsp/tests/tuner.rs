//! T1.3 golden tests for the tuner engine.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code: failing loudly is the point (AGENTS.md rule 9)

use mm_dsp::{Reading, Tuner};
use mm_test_support::{mix_into, saw, silence, sine, white_noise};
use mm_theory::{Instrument, Pitch, instruments};

const RATE: u32 = 48_000;
/// The mic hands over sound in 10 ms blocks.
const BLOCK: usize = 480;

fn instrument(name: &str) -> Instrument {
    instruments()
        .unwrap()
        .into_iter()
        .find(|i| i.name == name)
        .unwrap_or_else(|| panic!("no instrument {name}"))
}

/// Feed `signal` block by block; the reading after each block.
fn run(tuner: &mut Tuner, signal: &[f32]) -> Vec<Option<Reading>> {
    signal
        .chunks(BLOCK)
        .map(|b| {
            tuner.push(b);
            tuner.reading()
        })
        .collect()
}

/// Seconds after the start until the needle shows `note` within ±2 cents of
/// `cents` and stays there to the end.
fn settle_seconds(readings: &[Option<Reading>], note: &str, cents: f64) -> f64 {
    let ok = |r: &Option<Reading>| {
        r.is_some_and(|r| r.nearest.to_string() == note && (r.cents - cents).abs() <= 2.0)
    };
    let last_bad = readings.iter().rposition(|r| !ok(r));
    assert!(
        last_bad.is_none_or(|i| i + 1 < readings.len()),
        "never settled on {note}"
    );
    let blocks = last_bad.map_or(0, |i| i + 1);
    blocks as f64 * BLOCK as f64 / f64::from(RATE)
}

/// 0.2 s of silence, then the tone with quiet room noise.
fn after_silence(mut tone: Vec<f32>) -> Vec<f32> {
    mix_into(&mut tone, &white_noise(RATE, 10.0, -50.0, 7));
    let mut signal = silence(RATE, 0.2);
    signal.extend(tone);
    signal
}

#[test]
fn violin_a_settles_within_300_ms() {
    let mut tuner = Tuner::new(RATE, &instrument("Violin"), 440.0).unwrap();
    let signal = after_silence(saw(440.0, RATE, 2.0, 0.4, 20));
    let secs = settle_seconds(&run(&mut tuner, &signal), "A4", 0.0) - 0.2;
    eprintln!("violin A settled after {secs:.3} s");
    assert!(secs <= 0.3, "violin A settled after {secs:.3} s");
}

#[test]
fn double_bass_e1_settles_within_600_ms() {
    let mut tuner = Tuner::new(RATE, &instrument("Double bass"), 440.0).unwrap();
    let signal = after_silence(saw(41.203_444, RATE, 3.0, 0.4, 20));
    let secs = settle_seconds(&run(&mut tuner, &signal), "E1", 0.0) - 0.2;
    eprintln!("double bass E1 settled after {secs:.3} s");
    assert!(secs <= 0.6, "double bass E1 settled after {secs:.3} s");
}

#[test]
fn pure_440_reads_zero_cents() {
    let mut tuner = Tuner::new(RATE, &instrument("Violin"), 440.0).unwrap();
    let readings = run(&mut tuner, &sine(440.0, RATE, 1.0, 0.5));
    for r in &readings[30..] {
        let r = r.unwrap();
        assert_eq!(r.nearest.to_string(), "A4");
        assert!(r.cents.abs() <= 1.0, "{} cents", r.cents);
        assert!((r.hz - 440.0).abs() < 0.3);
    }
}

#[test]
fn held_tone_stays_within_2_cents() {
    // 442 Hz is 7.85 cents sharp of A4 = 440.
    let want = 1200.0 * (442.0_f64 / 440.0).log2();
    let mut tuner = Tuner::new(RATE, &instrument("Violin"), 440.0).unwrap();
    let mut tone = saw(442.0, RATE, 3.0, 0.4, 10);
    mix_into(&mut tone, &white_noise(RATE, 3.0, -40.0, 3));
    let readings = run(&mut tuner, &tone);
    for r in &readings[30..] {
        let r = r.unwrap();
        assert_eq!(r.nearest.to_string(), "A4");
        assert!(
            (r.cents - want).abs() <= 2.0,
            "{} cents, want {want}",
            r.cents
        );
    }
}

#[test]
fn other_a4_reference() {
    let mut tuner = Tuner::new(RATE, &instrument("Oboe"), 415.0).unwrap();
    let r = run(&mut tuner, &sine(415.0, RATE, 0.5, 0.5))
        .pop()
        .flatten()
        .unwrap();
    assert_eq!(r.nearest.to_string(), "A4");
    assert!(r.cents.abs() <= 1.0);
}

#[test]
fn written_note_for_every_instrument() {
    for inst in instruments().unwrap() {
        // A note in the middle of the range.
        let midi = (inst.lowest.midi() + inst.highest.midi()) / 2;
        let concert = Pitch::from_midi(u8::try_from(midi).unwrap(), false);
        let mut tuner = Tuner::new(RATE, &inst, 440.0).unwrap();
        let tone = saw(concert.hz(440.0), RATE, 0.6, 0.4, 8);
        let r = run(&mut tuner, &tone)
            .pop()
            .flatten()
            .unwrap_or_else(|| panic!("{}: no reading", inst.name));
        assert_eq!(r.nearest, concert, "{}", inst.name);
        let want = inst.written(concert).unwrap();
        assert_eq!(
            r.written.map(|w| w.midi()),
            Some(want.midi()),
            "{}",
            inst.name
        );
    }
    // Spelled the way players expect.
    let clarinet = instrument("Clarinet in Bb");
    let mut tuner = Tuner::new(RATE, &clarinet, 440.0).unwrap();
    let r = run(&mut tuner, &saw(233.081_881, RATE, 0.5, 0.4, 8))
        .pop()
        .flatten()
        .unwrap();
    assert_eq!(r.written.unwrap().to_string(), "C4");
}

#[test]
fn silence_and_noise_rest_the_needle() {
    let mut tuner = Tuner::new(RATE, &instrument("Violin"), 440.0).unwrap();
    assert!(
        run(&mut tuner, &silence(RATE, 0.5))
            .iter()
            .all(Option::is_none)
    );
    let noisy = run(&mut tuner, &white_noise(RATE, 1.0, -20.0, 11));
    let shown = noisy.iter().filter(|r| r.is_some()).count();
    assert!(
        shown * 10 < noisy.len(),
        "noise moved the needle {shown} times"
    );
    // A note, then silence: the needle rests again.
    run(&mut tuner, &sine(440.0, RATE, 0.5, 0.5));
    assert!(tuner.reading().is_some());
    run(&mut tuner, &silence(RATE, 0.2));
    assert!(tuner.reading().is_none());
}

#[test]
fn needle_follows_a_new_note() {
    let mut tuner = Tuner::new(RATE, &instrument("Violin"), 440.0).unwrap();
    let mut signal = sine(440.0, RATE, 0.5, 0.5);
    signal.extend(sine(659.255_114, RATE, 0.5, 0.5)); // E5, the next string up
    let readings = run(&mut tuner, &signal);
    let secs = settle_seconds(&readings, "E5", 0.0) - 0.5;
    assert!(secs <= 0.3, "moved to E5 after {secs:.3} s");
}
