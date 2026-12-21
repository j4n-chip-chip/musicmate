//! T1.7 "Done when": tap tempo, speed trainer, gap trainer, accents.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_clock::{
    Accent, GapTrainer, Level, Meter, Metronome, Setup, SpeedTrainer, Subdivision, TapTempo,
};

const RATE: u32 = 48_000;

fn hits(m: &mut Metronome, n: usize) -> Vec<mm_clock::Hit> {
    (0..n).map(|_| m.advance()).collect()
}

#[test]
fn tap_tempo_averages_the_last_four_gaps() {
    let mut tap = TapTempo::default();
    assert_eq!(tap.tap(10.0), None);
    for (i, t) in [10.6, 11.2, 11.8, 12.4].iter().enumerate() {
        assert!((tap.tap(*t).unwrap() - 100.0).abs() < 1e-9, "tap {i}");
    }
    // Only the last 4 gaps count: four 0.5 s gaps give 120.
    for t in [12.9, 13.4, 13.9, 14.4] {
        tap.tap(t);
    }
    assert!((tap.tap(14.9).unwrap() - 120.0).abs() < 1e-9);
}

#[test]
fn tap_tempo_ignores_an_outlier_and_restarts_after_a_pause() {
    let mut tap = TapTempo::default();
    // One late tap (0.9 s gap) among 0.5 s gaps is left out.
    let mut bpm = None;
    for t in [0.0, 0.5, 1.0, 1.9, 2.4] {
        bpm = tap.tap(t);
    }
    assert!((bpm.unwrap() - 120.0).abs() < 1e-9);
    // A 5 s pause starts a new count.
    assert_eq!(tap.tap(7.4), None);
    assert!((tap.tap(8.4).unwrap() - 60.0).abs() < 1e-9);
    // Very fast or slow taps stay in 20..=400.
    let mut fast = TapTempo::default();
    fast.tap(0.0);
    assert_eq!(fast.tap(0.01), Some(400.0));
    let mut slow = TapTempo::default();
    slow.tap(0.0);
    assert_eq!(slow.tap(2.9), Some(60.0 / 2.9));
}

#[test]
fn speed_trainer_60_to_100_by_2_every_4_bars() {
    let trainer = SpeedTrainer {
        start: 60.0,
        step: 2.0,
        every_bars: 4,
        end: 100.0,
    };
    assert_eq!(trainer.bpm_at(0), 60.0);
    assert_eq!(trainer.bpm_at(3), 60.0);
    assert_eq!(trainer.bpm_at(4), 62.0);
    assert_eq!(trainer.bpm_at(79), 98.0);
    assert_eq!(trainer.bpm_at(80), 100.0); // reaches 100 at bar 80 (the 81st bar)
    assert_eq!(trainer.bpm_at(1_000), 100.0);

    // Played: each bar's beats are spaced at that bar's tempo, to the sample.
    let setup = Setup {
        speed: Some(trainer),
        ..Setup::new(60.0, Meter::simple(4))
    };
    let mut m = Metronome::new(RATE, setup, 0);
    let all = hits(&mut m, 4 * 90);
    for bar in 0..89u64 {
        let first = &all[bar as usize * 4];
        assert_eq!((first.bar, first.pulse), (bar, 0));
        let gap = (all[bar as usize * 4 + 1].sample - first.sample) as f64;
        let want = 60.0 * f64::from(RATE) / trainer.bpm_at(bar);
        assert!((gap - want).abs() <= 1.0, "bar {bar}: {gap} vs {want}");
    }
    // Slowing down works too.
    let down = SpeedTrainer {
        start: 100.0,
        step: -5.0,
        every_bars: 1,
        end: 80.0,
    };
    assert_eq!(down.bpm_at(2), 90.0);
    assert_eq!(down.bpm_at(9), 80.0);
}

#[test]
fn gap_trainer_silences_whole_bars() {
    let gap = GapTrainer {
        on_bars: 2,
        off_bars: 1,
    };
    let sounding: Vec<bool> = (0..7).map(|b| gap.sounds(b)).collect();
    assert_eq!(sounding, [true, true, false, true, true, false, true]);
    assert!(
        GapTrainer {
            on_bars: 0,
            off_bars: 0
        }
        .sounds(5)
    );

    let setup = Setup {
        gap: Some(gap),
        ..Setup::new(120.0, Meter::simple(2))
    };
    let mut m = Metronome::new(RATE, setup, 0);
    let gains: Vec<f32> = hits(&mut m, 8).iter().map(|h| h.gain).collect();
    assert_eq!(gains, [1.0, 0.5, 1.0, 0.5, 0.0, 0.0, 1.0, 0.5]);
}

#[test]
fn accents_set_each_beat_and_subdivision_volume() {
    let mut setup = Setup::new(120.0, Meter::grouped(&[3, 2]).unwrap());
    setup.accents[1] = Level::Silent;
    setup.sub = Subdivision::even(2);
    setup.sub_volume = 0.25;
    let mut m = Metronome::new(RATE, setup, 0);
    let got: Vec<(u32, u32, Accent, f32)> = hits(&mut m, 10)
        .iter()
        .map(|h| (h.pulse, h.sub, h.accent, h.gain))
        .collect();
    use Accent::{Bar, Group, Pulse, Sub};
    assert_eq!(
        got,
        [
            (0, 0, Bar, 1.0),
            (0, 1, Sub, 0.25),
            (1, 0, Pulse, 0.0),
            (1, 1, Sub, 0.25),
            (2, 0, Pulse, 0.5),
            (2, 1, Sub, 0.25),
            (3, 0, Group, 1.0),
            (3, 1, Sub, 0.25),
            (4, 0, Pulse, 0.5),
            (4, 1, Sub, 0.25),
        ]
    );
    assert_eq!(Level::Strong.next().next().next(), Level::Strong);
}

#[test]
fn changes_while_playing_keep_the_beat() {
    let mut m = Metronome::new(RATE, Setup::default(), 100);
    assert_eq!(m.advance().sample, 100);
    // New accents only: same grid, next hit gets the new level.
    let mut quiet = Setup::default();
    quiet.accents[1] = Level::Silent;
    m.change(quiet);
    assert_eq!((m.peek().sample, m.peek().gain), (24_100, 0.0));
    // New meter: the bar starts again at the next hit, on the same grid.
    m.change(Setup::new(120.0, Meter::simple(3)));
    let h = hits(&mut m, 4);
    assert_eq!(
        h.iter().map(|h| h.sample).collect::<Vec<_>>(),
        [24_100, 48_100, 72_100, 96_100]
    );
    assert_eq!(h.iter().map(|h| h.pulse).collect::<Vec<_>>(), [0, 1, 2, 0]);
    // Tempo change while a subdivision is waiting: starts on the next beat.
    let eighths = Setup {
        sub: Subdivision::even(2),
        ..Setup::default()
    };
    let mut m = Metronome::new(RATE, eighths, 0);
    m.advance(); // beat 0; the "and" at 12 000 waits
    m.change(Setup {
        bpm: 60.0,
        ..eighths
    });
    let s: Vec<u64> = hits(&mut m, 3).iter().map(|h| h.sample).collect();
    assert_eq!(s, [12_000, 24_000, 48_000]);
}

#[test]
fn meter_groups_round_trip() {
    let m = Meter::grouped(&[3, 2, 2]).unwrap();
    assert_eq!(m.groups(), [3, 2, 2]);
    assert_eq!(Meter::simple(4).groups(), [4]);
    assert!(Meter::grouped(&[20, 13]).is_none());
    assert_eq!(Meter::simple(99).beats(), 32);
}
