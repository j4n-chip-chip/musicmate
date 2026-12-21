#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use jiff::civil::{Date, date};
use jiff::tz::TimeZone;
use mm_core::journal::{Goals, Session, Source, Timer, streak, week_totals};

/// A session of `minutes` that started at local time `y-m-d h:mi` in `zone`.
fn at(zone: &str, y: i16, m: i8, d: i8, h: i8, mi: i8, minutes: u32) -> Session {
    let tz = TimeZone::get(zone).unwrap();
    let start = date(y, m, d)
        .at(h, mi, 0, 0)
        .to_zoned_datetime(tz)
        .unwrap()
        .timestamp();
    Session {
        start,
        minutes,
        source: Source::Manual,
        zone: zone.into(),
        note: String::new(),
    }
}

const M: &str = "Asia/Manila";
const NY: &str = "America/New_York";
const NO_GOAL: Goals = Goals {
    per_day: 0,
    per_week: 0,
};

#[test]
fn streak_runs_over_month_and_year_ends() {
    let s: Vec<_> = [(2026, 12, 30), (2026, 12, 31), (2027, 1, 1), (2027, 1, 2)]
        .into_iter()
        .map(|(y, m, d)| at(M, y, m, d, 18, 0, 10))
        .collect();
    assert_eq!(streak(&s, NO_GOAL, date(2027, 1, 2)), 4);
    // Leap day: Feb 28 → Feb 29 → Mar 1, 2028.
    let leap: Vec<_> = [(2, 28), (2, 29), (3, 1)]
        .into_iter()
        .map(|(m, d)| at(M, 2028, m, d, 9, 0, 5))
        .collect();
    assert_eq!(streak(&leap, NO_GOAL, date(2028, 3, 1)), 3);
    // Jan 31 → Feb 1 in a normal year.
    let jan: Vec<_> = [(1, 31), (2, 1)]
        .into_iter()
        .map(|(m, d)| at(M, 2027, m, d, 9, 0, 5))
        .collect();
    assert_eq!(streak(&jan, NO_GOAL, date(2027, 2, 1)), 2);
}

#[test]
fn today_not_done_yet_keeps_the_streak_but_a_gap_ends_it() {
    let s = vec![at(M, 2026, 12, 19, 8, 0, 10), at(M, 2026, 12, 20, 8, 0, 10)];
    assert_eq!(
        streak(&s, NO_GOAL, date(2026, 12, 21)),
        2,
        "today still open"
    );
    assert_eq!(
        streak(&s, NO_GOAL, date(2026, 12, 22)),
        0,
        "missed a whole day"
    );
    assert_eq!(streak(&[], NO_GOAL, date(2026, 12, 22)), 0);
}

#[test]
fn time_zone_change_uses_the_local_day_where_you_played() {
    // Manila 23:30 on Mar 10 (15:30 UTC), then New York 08:00 on Mar 11.
    let s = vec![
        at(M, 2026, 3, 10, 23, 30, 10),
        at(NY, 2026, 3, 11, 8, 0, 10),
    ];
    let days: Vec<Date> = s.iter().map(Session::day).collect();
    assert_eq!(days, vec![date(2026, 3, 10), date(2026, 3, 11)]);
    assert_eq!(streak(&s, NO_GOAL, date(2026, 3, 11)), 2);
    // Flying east: two sessions on the same local Manila day count once.
    let same = vec![at(M, 2026, 3, 12, 0, 30, 10), at(M, 2026, 3, 12, 23, 0, 10)];
    assert_eq!(streak(&same, NO_GOAL, date(2026, 3, 12)), 1);
    // An unknown zone name falls back to UTC instead of failing.
    let mut odd = at("UTC", 2026, 3, 13, 23, 0, 5);
    odd.zone = "Not/AZone".into();
    assert_eq!(odd.day(), date(2026, 3, 13));
}

#[test]
fn daylight_saving_days_count_once() {
    // New York: clocks jump forward on 2026-03-08 and back on 2026-11-01.
    let spring: Vec<_> = [7, 8, 9]
        .into_iter()
        .map(|d| at(NY, 2026, 3, d, 23, 30, 10))
        .collect();
    assert_eq!(streak(&spring, NO_GOAL, date(2026, 3, 9)), 3);
    // 01:30 happens twice on Nov 1; both are the same day, late evening too.
    let fall = vec![
        at(NY, 2026, 10, 31, 23, 30, 10),
        at(NY, 2026, 11, 1, 1, 30, 10),
        at(NY, 2026, 11, 1, 23, 59, 10),
        at(NY, 2026, 11, 2, 0, 0, 10),
    ];
    let days: Vec<Date> = fall.iter().map(Session::day).collect();
    assert_eq!(
        days,
        vec![
            date(2026, 10, 31),
            date(2026, 11, 1),
            date(2026, 11, 1),
            date(2026, 11, 2)
        ]
    );
    assert_eq!(streak(&fall, NO_GOAL, date(2026, 11, 2)), 3);
    assert_eq!(week_totals(&fall, date(2026, 11, 2))[0], 10, "Monday Nov 2");
}

#[test]
fn daily_goal_decides_which_days_count() {
    let goal = Goals {
        per_day: 20,
        per_week: 0,
    };
    let s = vec![
        at(M, 2026, 12, 19, 8, 0, 25),
        at(M, 2026, 12, 20, 8, 0, 10),  // short alone...
        at(M, 2026, 12, 20, 19, 0, 10), // ...but 20 in total
        at(M, 2026, 12, 21, 8, 0, 15),  // not yet 20 today
    ];
    assert_eq!(streak(&s, goal, date(2026, 12, 21)), 2);
    assert_eq!(streak(&s, NO_GOAL, date(2026, 12, 21)), 3);
}

#[test]
fn weekly_totals_run_monday_to_sunday() {
    let s = vec![
        at(M, 2026, 12, 20, 22, 0, 30),  // Sunday: last week
        at(M, 2026, 12, 21, 7, 0, 10),   // Monday
        at(M, 2026, 12, 21, 20, 0, 5),   // Monday again
        at(M, 2026, 12, 24, 12, 0, 40),  // Thursday
        at(M, 2026, 12, 27, 23, 59, 15), // Sunday
        at(M, 2026, 12, 28, 0, 0, 99),   // next Monday
    ];
    assert_eq!(
        week_totals(&s, date(2026, 12, 24)),
        [15, 0, 0, 40, 0, 0, 15]
    );
    assert_eq!(week_totals(&s, date(2026, 12, 27)).iter().sum::<u32>(), 70);
    assert_eq!(week_totals(&s, date(2026, 12, 20)), [0, 0, 0, 0, 0, 0, 30]);
}

#[test]
fn timer_keeps_only_sessions_over_a_minute() {
    let t0 = jiff::Timestamp::from_second(1_800_000_000).unwrap();
    let after = |s: i64| t0 + jiff::SignedDuration::from_secs(s);
    let mut t = Timer::default();
    t.start(Source::Tuner, t0);
    assert_eq!(t.stop(after(59), "UTC"), None, "under a minute");
    t.start(Source::Metronome, t0);
    t.start(Source::Metronome, after(30)); // already running: keeps the first start
    let s = t.stop(after(150), "UTC").unwrap();
    assert_eq!(
        (s.source, s.minutes, s.start),
        (Source::Metronome, 3, t0),
        "2.5 min rounds to 3"
    );
    assert_eq!(t.stop(after(200), "UTC"), None, "nothing running");
}

#[test]
fn session_saves_and_loads_through_the_database() {
    let dir = std::env::temp_dir().join(format!("mm-core-journal-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = mm_store::Store::open(&dir.join("j.db")).unwrap();
    let mut a = at(M, 2026, 12, 21, 8, 0, 12);
    a.note = "Scales, then the étude ♪".into();
    let b = at(NY, 2026, 12, 20, 8, 0, 3);
    mm_core::journal::save_session(&store, &a).unwrap();
    mm_core::journal::save_session(&store, &b).unwrap();
    assert_eq!(
        mm_core::journal::load_sessions(&store).unwrap(),
        vec![b, a],
        "oldest first"
    );
    let g = Goals {
        per_day: 20,
        per_week: 120,
    };
    mm_core::journal::save_goals(&store, g).unwrap();
    assert_eq!(mm_core::journal::load_goals(&store).unwrap(), g);
    drop(store); // Windows cannot delete an open file.
    std::fs::remove_dir_all(&dir).unwrap();
}
