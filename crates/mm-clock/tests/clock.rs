//! T1.6 "Done when": clicks land on exact sample numbers, with no drift.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_clock::{Accent, Clock, Meter, Subdivision, Tick};
use proptest::prelude::*;

const RATE: u32 = 48_000;

fn pulses(clock: &mut Clock, n: usize) -> Vec<Tick> {
    clock.filter(|t| t.sub == 0).take(n).collect()
}

#[test]
fn ten_minutes_at_120_bpm_has_zero_drift() {
    let mut clock = Clock::new(RATE, 120.0, Meter::simple(4), Subdivision::NONE);
    let ticks = pulses(&mut clock, 1200);
    for (n, t) in ticks.iter().enumerate() {
        assert_eq!(t.sample, n as u64 * 24_000, "click {n}");
    }
    assert_eq!(ticks[1199].sample, 599 * 48_000 + 24_000);
}

#[test]
fn tempo_change_waits_for_the_next_beat() {
    let mut clock = Clock::new(RATE, 120.0, Meter::simple(4), Subdivision::NONE);
    assert_eq!(clock.next().unwrap().sample, 0);
    clock.set_tempo(60.0); // asked half-way through beat 0
    assert_eq!(clock.next().unwrap().sample, 24_000); // beat 1 still at the old tempo
    assert_eq!(clock.next().unwrap().sample, 72_000); // then 1 s per beat
    assert_eq!(clock.next().unwrap().sample, 120_000);
}

#[test]
fn groupings_accent_each_group() {
    let meter = Meter::grouped(&[2, 3]).unwrap();
    let mut clock = Clock::new(RATE, 120.0, meter, Subdivision::NONE);
    let accents: Vec<Accent> = pulses(&mut clock, 10).iter().map(|t| t.accent).collect();
    use Accent::{Bar, Group, Pulse};
    assert_eq!(
        accents,
        [
            Bar, Pulse, Group, Pulse, Pulse, Bar, Pulse, Group, Pulse, Pulse
        ]
    );
    assert!(Meter::grouped(&[]).is_none());
    assert!(Meter::grouped(&[2, 0]).is_none());
}

#[test]
fn bars_and_beats_are_counted() {
    let mut clock = Clock::new(RATE, 120.0, Meter::simple(3), Subdivision::NONE);
    let t: Vec<(u64, u32)> = pulses(&mut clock, 4)
        .iter()
        .map(|t| (t.bar, t.pulse))
        .collect();
    assert_eq!(t, [(0, 0), (0, 1), (0, 2), (1, 0)]);
}

#[test]
fn triplets_split_the_beat_in_three() {
    let mut clock = Clock::new(RATE, 60.0, Meter::simple(4), Subdivision::triplets());
    let t: Vec<(u64, u32, Accent)> = clock
        .by_ref()
        .take(4)
        .map(|t| (t.sample, t.sub, t.accent))
        .collect();
    assert_eq!(
        t,
        [
            (0, 0, Accent::Bar),
            (16_000, 1, Accent::Sub),
            (32_000, 2, Accent::Sub),
            (48_000, 0, Accent::Pulse)
        ]
    );
}

#[test]
fn swing_moves_the_offbeat_later() {
    let mut clock = Clock::new(RATE, 60.0, Meter::simple(4), Subdivision::swing(2.0 / 3.0));
    let s: Vec<u64> = clock.by_ref().take(4).map(|t| t.sample).collect();
    assert_eq!(s, [0, 32_000, 48_000, 80_000]);
    let mut straight = Clock::new(RATE, 60.0, Meter::simple(4), Subdivision::swing(0.5));
    assert_eq!(straight.nth(1).unwrap().sample, 24_000);
}

#[test]
fn look_ahead_fills_only_the_window() {
    let mut clock = Clock::new(RATE, 120.0, Meter::simple(4), Subdivision::NONE);
    let mut out = Vec::new();
    clock.schedule(0, &mut out); // 100 ms window: only the first click
    assert_eq!(out.iter().map(|t| t.sample).collect::<Vec<_>>(), [0]);
    clock.schedule(24_000 - 4_800, &mut out); // window now reaches beat 1
    assert_eq!(
        out.iter().map(|t| t.sample).collect::<Vec<_>>(),
        [0, 24_000]
    );
    clock.schedule(24_000 - 4_800, &mut out); // nothing is sent twice
    assert_eq!(out.len(), 2);
}

proptest! {
    #[test]
    fn beat_spacing_never_drifts(
        bpm in 20.0f64..=400.0,
        groups in prop::collection::vec(1u32..=4, 1..=4),
        rate in prop::sample::select(vec![44_100u32, 48_000, 96_000]),
    ) {
        let meter = Meter::grouped(&groups).unwrap();
        let mut clock = Clock::new(rate, bpm, meter, Subdivision::NONE);
        let per_beat = 60.0 * f64::from(rate) / bpm;
        for (k, t) in pulses(&mut clock, 2_000).iter().enumerate() {
            // Each click is the exact time rounded once, so error never adds up.
            prop_assert_eq!(t.sample, (k as f64 * per_beat).round() as u64);
        }
    }
}
