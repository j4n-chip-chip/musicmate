//! T3.8: the slow-down player.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mm_dsp::{Track, rms};
use mm_test_support::{mix_into, sine};

const RATE: u32 = 48_000;

fn sound(hz: &[f64], rate: u32, seconds: f64) -> Arc<Vec<i16>> {
    let mut all = vec![0.0; (f64::from(rate) * seconds) as usize];
    for h in hz {
        mix_into(&mut all, &sine(*h, rate, seconds, 0.6 / hz.len() as f32));
    }
    Arc::new(all.iter().map(|s| (s * 32_767.0) as i16).collect())
}

/// Everything until the end.
fn all(track: &mut Track) -> Vec<f32> {
    let mut out = Vec::new();
    while !track.is_done() {
        out.push(track.next_sample());
    }
    out
}

/// Frequency from the first to the last upward zero crossing.
fn frequency(x: &[f32]) -> f64 {
    let ups: Vec<f64> = x
        .windows(2)
        .enumerate()
        .filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0)
        .map(|(i, w)| i as f64 + f64::from(-w[0] / (w[1] - w[0])))
        .collect();
    (ups.len() - 1) as f64 * f64::from(RATE) / (ups[ups.len() - 1] - ups[0])
}

fn cents(a: f64, b: f64) -> f64 {
    1_200.0 * (a / b).log2()
}

#[test]
fn a_tone_keeps_its_pitch_and_gets_exactly_longer() {
    for speed in [0.25, 0.5, 0.75, 1.0, 1.5] {
        let mut track = Track::new(sound(&[440.0], RATE, 2.0), RATE, RATE);
        track.change(speed, 0);
        let out = all(&mut track);
        let want = (96_000.0 / speed).ceil() as usize;
        assert_eq!(out.len(), want, "speed {speed}");
        let middle = &out[out.len() / 8..out.len() * 7 / 8];
        let off = cents(frequency(middle), 440.0);
        assert!(off.abs() < 1.0, "speed {speed}: {off} cents off");
        // As loud as before, all the way.
        for part in middle.as_chunks::<4_800>().0 {
            let level = rms(part.iter().copied());
            assert!(
                (level / 0.4243 - 1.0).abs() < 0.03,
                "speed {speed}: {level}"
            );
        }
    }
}

#[test]
fn pitch_moves_by_semitones_and_the_length_stays() {
    for (up, hz) in [(12, 880.0), (-12, 220.0), (7, 659.255), (0, 440.0)] {
        // The file has another rate than the speaker.
        let mut track = Track::new(sound(&[440.0], 44_100, 2.0), 44_100, RATE);
        track.change(1.0, up);
        let out = all(&mut track);
        assert!(out.len().abs_diff(96_000) <= 1, "{}", out.len());
        let off = cents(frequency(&out[12_000..84_000]), hz);
        assert!(off.abs() < 1.0, "{up} semitones: {off} cents off");
    }
}

#[test]
fn normal_speed_gives_the_recording_back() {
    let sound = sound(&[220.0, 277.2, 1_333.0, 3_517.0], RATE, 1.0);
    let mut track = Track::new(Arc::clone(&sound), RATE, RATE);
    let out = all(&mut track);
    let wrong = out.iter().zip(sound.iter()).skip(400);
    let wrong = rms(wrong.map(|(a, b)| a - f32::from(*b) / 32_768.0));
    assert!(wrong < 0.002, "{wrong}");
}

#[test]
fn loops_are_sample_exact_at_any_speed() {
    let sound = sound(&[330.0, 415.3], RATE, 1.0);
    for (speed, period) in [(1.0, 9_600), (0.5, 19_200), (1.25, 7_680)] {
        let mut track = Track::new(Arc::clone(&sound), RATE, RATE);
        track.change(speed, 0);
        track.set_loop(Some((12_000, 21_600)));
        track.seek(12_000);
        let out: Vec<f32> = (0..period * 4).map(|_| track.next_sample()).collect();
        assert_eq!(track.position(), 12_000, "back at A after whole rounds");
        // Every round after the first is the same, sample by sample.
        assert_eq!(out[period..period * 2], out[period * 2..period * 3]);
        assert_eq!(out[period..period * 2], out[period * 3..]);
        // And no click at the jump: steps no bigger than the sound's own.
        let step = |x: &[f32]| {
            x.windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0, f32::max)
        };
        let jump = step(&out[period * 2 - 200..period * 2 + 200]);
        assert!(jump < step(&out[..period]) * 1.5, "{jump}");
        track.set_loop(None);
        while !track.is_done() {
            track.next_sample();
        }
        assert_eq!(track.next_sample(), 0.0);
    }
}

#[test]
fn odd_requests_are_made_safe() {
    let mut empty = Track::new(Arc::new(Vec::new()), RATE, RATE);
    assert!(empty.is_done());
    assert_eq!(empty.next_sample(), 0.0);
    let mut track = Track::new(sound(&[440.0], RATE, 0.1), RATE, RATE);
    track.set_loop(Some((4_000, 100))); // the wrong way round: no loop
    track.change(9.0, 99);
    assert_eq!(all(&mut track).len(), 3_200); // 1.5 is the fastest
    track.seek(u64::MAX);
    assert_eq!(track.position(), 4_800);
    assert!(format!("{track:?}").contains("4800"));
}
