//! T1.8 "Done when": the drone is in tune and never clicks.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_synth::{Timbre, Voice};

const RATE: f64 = 48_000.0;

/// Frequency of the strongest component between `lo` and `hi` Hz, found by
/// a fine DFT search (0.005 Hz steps) with a Hann window.
fn measure(samples: &[f32], lo: f64, hi: f64) -> f64 {
    let n = samples.len() as f64;
    let windowed: Vec<f64> = samples
        .iter()
        .enumerate()
        .map(|(i, s)| f64::from(*s) * (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n).cos()))
        .collect();
    let power = |hz: f64| {
        let w = std::f64::consts::TAU * hz / RATE;
        let (re, im) = windowed
            .iter()
            .enumerate()
            .fold((0.0, 0.0), |(re, im), (i, s)| {
                let a = w * i as f64;
                (re + s * a.cos(), im + s * a.sin())
            });
        re * re + im * im
    };
    let steps = ((hi - lo) / 0.005) as usize;
    (0..=steps)
        .map(|k| lo + k as f64 * 0.005)
        .max_by(|a, b| power(*a).total_cmp(&power(*b)))
        .unwrap()
}

fn render(voice: &mut Voice, n: usize) -> Vec<f32> {
    (0..n).map(|_| voice.next_sample()).collect()
}

/// Largest change from one sample to the next.
fn biggest_step(s: &[f32]) -> f32 {
    s.windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max)
}

#[test]
fn drone_at_a4_442_measures_442() {
    for timbre in Timbre::ALL {
        let mut voice = Voice::new(RATE);
        voice.play(442.0, timbre, 0.5);
        render(&mut voice, 4_800); // past the fade-in
        let tone = render(&mut voice, 48_000); // 1 s
        let hz = measure(&tone, 441.0, 443.0);
        assert!((hz - 442.0).abs() <= 0.1, "{timbre:?}: {hz} Hz");
    }
}

#[test]
fn no_clicks_when_starting_stopping_or_changing_note() {
    for timbre in Timbre::ALL {
        for hz in [55.0, 442.0, 1_760.0] {
            let mut voice = Voice::new(RATE);
            voice.play(hz, timbre, 1.0);
            let start = render(&mut voice, 24_000);
            // The click limit: a bit above the largest step the steady sound makes.
            let limit = biggest_step(&start[12_000..]) * 1.6 + 0.002;
            assert!(
                start[0].abs() < 1e-6,
                "{timbre:?} {hz}: starts at {}",
                start[0]
            );
            assert!(
                biggest_step(&start) <= limit,
                "{timbre:?} {hz}: start click"
            );
            // Change note at an odd moment, mid-wave.
            render(&mut voice, 333);
            let before = voice.next_sample();
            voice.play(hz * 1.5, timbre, 1.0);
            let mut change = vec![before];
            change.extend(render(&mut voice, 4_800));
            assert!(
                biggest_step(&change) <= limit * 1.5,
                "{timbre:?} {hz}: note-change click"
            );
            voice.stop();
            let mut end = vec![change[change.len() - 1]];
            end.extend(render(&mut voice, 4_800));
            assert!(
                biggest_step(&end) <= limit * 1.5,
                "{timbre:?} {hz}: stop click"
            );
            assert_eq!(
                *end.last().unwrap(),
                0.0,
                "{timbre:?} {hz}: silent after the fade"
            );
            assert!(!voice.is_playing());
        }
    }
}

#[test]
fn volume_sets_the_peak_and_timbres_differ() {
    let peak = |timbre, level| {
        let mut voice = Voice::new(RATE);
        voice.play(220.0, timbre, level);
        render(&mut voice, 48_000)[4_800..]
            .iter()
            .fold(0.0f32, |m, v| m.max(v.abs()))
    };
    for timbre in Timbre::ALL {
        let full = peak(timbre, 1.0);
        assert!(full > 0.5 && full <= 1.0 + 1e-3, "{timbre:?} peak {full}");
        assert!((peak(timbre, 0.25) - full * 0.25).abs() < 1e-3);
    }
    let mut a = Voice::new(RATE);
    let mut b = Voice::new(RATE);
    a.play(220.0, Timbre::Sine, 1.0);
    b.play(220.0, Timbre::Cello, 1.0);
    let (a, b) = (render(&mut a, 4_800), render(&mut b, 4_800));
    assert!(a.iter().zip(&b).any(|(x, y)| (x - y).abs() > 0.1));
}
