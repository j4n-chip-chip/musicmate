use super::*;

const RATES: [u32; 3] = [22_050, 44_100, 48_000];

/// Rising zero crossings per second = frequency for one-crossing-per-cycle waves.
fn measured_hz(signal: &[f32], rate: u32) -> f64 {
    let rising = signal
        .windows(2)
        .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
        .count();
    rising as f64 * f64::from(rate) / signal.len() as f64
}

fn rms(signal: &[f32]) -> f32 {
    mm_dsp::rms(signal.iter().copied())
}

#[test]
fn sine_has_right_frequency_and_loudness_at_any_rate() {
    for rate in RATES {
        let s = sine(440.0, rate, 1.0, 0.5);
        assert_eq!(s.len(), rate as usize);
        assert!((measured_hz(&s, rate) - 440.0).abs() <= 1.0, "rate {rate}");
        assert!((rms(&s) - 0.5 / std::f32::consts::SQRT_2).abs() < 1e-3);
    }
}

#[test]
fn low_double_bass_e_is_counted_right() {
    let s = sine(41.2, 48_000, 2.0, 1.0);
    assert!((measured_hz(&s, 48_000) - 41.2).abs() <= 0.5);
}

#[test]
fn saw_with_overtones_keeps_its_pitch_and_peak() {
    for n in [1, 5, 20] {
        let s = saw(220.0, 44_100, 1.0, 0.8, n);
        assert!(
            (measured_hz(&s, 44_100) - 220.0).abs() <= 1.0,
            "{n} overtones"
        );
        let peak = s.iter().fold(0.0_f32, |m, x| m.max(x.abs()));
        assert!((peak - 0.8).abs() < 1e-3, "{n} overtones: peak {peak}");
    }
}

#[test]
fn saw_overtones_change_the_sound() {
    let pure = saw(220.0, 44_100, 0.1, 0.8, 1);
    let rich = saw(220.0, 44_100, 0.1, 0.8, 10);
    assert_ne!(pure, rich);
}

#[test]
fn square_has_right_frequency_and_rms_equal_to_amplitude() {
    let s = square(330.0, 48_000, 1.0, 0.6);
    assert!((measured_hz(&s, 48_000) - 330.0).abs() <= 1.0);
    assert!((rms(&s) - 0.6).abs() < 1e-3);
}

#[test]
fn white_noise_has_asked_loudness_and_repeats_with_same_seed() {
    let n = white_noise(48_000, 1.0, -20.0, 7);
    let want = 10_f32.powf(-20.0 / 20.0);
    assert!((rms(&n) - want).abs() / want < 0.02, "rms {}", rms(&n));
    assert_eq!(n, white_noise(48_000, 1.0, -20.0, 7));
    assert_ne!(n, white_noise(48_000, 1.0, -20.0, 8));
}

#[test]
fn mixing_adds_sample_by_sample() {
    let mut a = vec![0.1, 0.2, 0.3];
    mix_into(&mut a, &[0.5, 0.5]);
    assert_eq!(a, vec![0.6, 0.7, 0.3]);
}

#[test]
fn vibrato_keeps_the_average_pitch() {
    // 2 s = whole number of 5 Hz vibrato cycles, so ups and downs cancel.
    let s = vibrato(440.0, 48_000, 2.0, 0.5, 50.0, 5.0);
    assert!((measured_hz(&s, 48_000) - 440.0).abs() <= 1.0);
    assert_ne!(s, sine(440.0, 48_000, 2.0, 0.5));
}

#[test]
fn fades_start_and_end_silent_and_leave_the_middle() {
    let mut s = vec![1.0; 1_000];
    fade(&mut s, 1_000, 0.1, 0.2);
    assert_eq!(s[0], 0.0);
    assert!(s[999].abs() < 0.01);
    assert_eq!(s[500], 1.0);
    assert!(s[50] > 0.4 && s[50] < 0.6, "half way into fade in");
}

#[test]
fn silence_is_silent_and_the_right_length() {
    let s = silence(44_100, 0.5);
    assert_eq!(s.len(), 22_050);
    assert_eq!(rms(&s), 0.0);
}
