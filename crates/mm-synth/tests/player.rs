//! T2.5: an offline render has the right pitches at the right times, and
//! the loop restarts sample-exact.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_dsp::PitchDetector;
use mm_synth::{Event, Player, Timbre};

const RATE: u64 = 48_000;

fn hz(key: u8) -> f64 {
    440.0 * 2f64.powf((f64::from(key) - 69.0) / 12.0)
}

#[test]
fn c_scale_renders_right_pitches_at_right_times() {
    let keys = [60, 62, 64, 65, 67, 69, 71, 72];
    let len = RATE / 2;
    let events: Vec<Event> = (0u64..)
        .zip(keys)
        .map(|(i, key)| Event {
            key,
            start: i * len,
            end: (i + 1) * len,
        })
        .collect();
    let mut player = Player::new(RATE as f64, events, Timbre::Sine, 8);
    let out: Vec<f32> = (0..len * 8).map(|_| player.next_sample()).collect();
    let mut detector = PitchDetector::new(RATE as u32, 50.0, 2000.0).unwrap();
    let n = detector.input_len();
    for (i, key) in (0u64..).zip(keys) {
        // Skip the 30 ms cross-fade from the note before.
        let from = usize::try_from(i * len + RATE / 20).unwrap();
        let got = detector.yin(&out[from..from + n]).expect("a pitch").hz;
        let cents = 1200.0 * (got / hz(key)).log2();
        assert!(
            cents.abs() < 5.0,
            "note {i}: got {got:.2} Hz, want {:.2}",
            hz(key)
        );
    }
    // Silent until the first note's first sample, sounding right after.
    assert_eq!(out[0], 0.0);
    assert!(out[1..200].iter().any(|s| s.abs() > 1e-4));
}

#[test]
fn loop_restarts_sample_exact() {
    let events = vec![
        Event {
            key: 69,
            start: 0,
            end: 500,
        },
        Event {
            key: 76,
            start: 2500,
            end: 3000,
        },
    ];
    let mut player = Player::new(RATE as f64, events, Timbre::Organ, 4);
    player.set_loop(Some((0, 2000)));
    let out: Vec<f32> = (0..6000).map(|_| player.next_sample()).collect();
    assert_eq!(out[2000..4000], out[0..2000]);
    assert_eq!(out[4000..6000], out[0..2000]);
    assert_eq!(player.position(), 0); // wrapped back to the loop start
    assert!(!player.is_done());
}

#[test]
fn seek_starts_from_a_later_note() {
    let events = vec![
        Event {
            key: 60,
            start: 0,
            end: 1000,
        },
        Event {
            key: 72,
            start: 1000,
            end: 30_000,
        },
    ];
    let mut player = Player::new(RATE as f64, events, Timbre::Sine, 2);
    player.seek(1000);
    let out: Vec<f32> = (0..RATE).map(|_| player.next_sample()).collect();
    let mut detector = PitchDetector::new(RATE as u32, 50.0, 2000.0).unwrap();
    let n = detector.input_len();
    let got = detector.yin(&out[2400..2400 + n]).unwrap().hz;
    assert!((got - hz(72)).abs() < 2.0, "got {got}");
}

#[test]
fn more_notes_than_voices_steals_and_finishes() {
    let events: Vec<Event> = (0..6)
        .map(|k| Event {
            key: 60 + k,
            start: 0,
            end: 100,
        })
        .collect();
    let mut player = Player::new(RATE as f64, events, Timbre::Sine, 2);
    let out: Vec<f32> = (0..RATE).map(|_| player.next_sample()).collect();
    assert!(out.iter().all(|s| s.abs() <= 1.0));
    assert!(player.is_done());
}
