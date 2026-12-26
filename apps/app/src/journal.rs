//! Practice journal (T1.10): streak, weekly chart, goals, manual entry, and
//! the hook that records tuner, metronome and drone use automatically.

use dioxus::prelude::*;
use mm_core::journal::{self, Goals, Session, Source, Time, Timer};
use std::cell::RefCell;
use std::rc::Rc;

use crate::metronome_parts::Number;
use crate::strings;

/// Record a session while `active` is true (sound playing, mic listening).
/// Stops when it turns false or the screen closes; under a minute is dropped.
pub fn use_practice(source: Source, active: bool) {
    let timer = use_hook(|| Rc::new(RefCell::new(Timer::default())));
    if active {
        timer.borrow_mut().start(source, Time::now());
    } else {
        finish(&timer);
    }
    use_drop(move || finish(&timer));
}

fn finish(timer: &Rc<RefCell<Timer>>) {
    let (zone, _) = journal::here_now();
    if let Some(s) = timer.borrow_mut().stop(Time::now(), &zone) {
        // shortcut: a failed save drops this one session silently; show it once the journal has a status area for other screens.
        let _ = journal::open_store().and_then(|st| journal::save_session(&st, &s));
    }
}

#[component]
pub fn JournalScreen() -> Element {
    let mut sessions = use_signal(Vec::<Session>::new);
    let mut goals = use_signal(Goals::default);
    let mut status = use_signal(String::new);
    // Load after the first draw: the screen we just left saves its session as it closes, which is after this screen is built.
    use_effect(move || {
        let loaded = journal::open_store()
            .and_then(|st| Ok((journal::load_sessions(&st)?, journal::load_goals(&st)?)));
        match loaded {
            Ok((s, g)) => {
                sessions.set(s);
                goals.set(g);
            }
            Err(e) => status.set(e.to_string()),
        }
    });
    let mut add_minutes = use_signal(|| 20.0_f64);
    let mut add_note = use_signal(String::new);

    let mut set_goals = move |g: Goals| {
        goals.set(g);
        if let Err(e) = journal::open_store().and_then(|st| journal::save_goals(&st, g)) {
            status.set(e.to_string());
        }
    };
    let add = move |_| {
        let (zone, _) = journal::here_now();
        let s = Session {
            start: Time::now(),
            minutes: add_minutes().clamp(1.0, 1440.0) as u32,
            source: Source::Manual,
            zone,
            note: add_note(),
        };
        match journal::open_store().and_then(|st| journal::save_session(&st, &s)) {
            Ok(()) => {
                sessions.write().push(s);
                add_note.set(String::new());
                status.set(String::new());
            }
            Err(e) => status.set(e.to_string()),
        }
    };

    let (_, today) = journal::here_now();
    let all = sessions.read();
    let g = goals();
    let streak = journal::streak(&all, g, today);
    let week = journal::week_totals(&all, today);
    let today_min = journal::day_totals(&all).get(&today).copied().unwrap_or(0);
    let week_min: u32 = week.iter().sum();
    let top = week
        .iter()
        .copied()
        .max()
        .unwrap_or(0)
        .max(g.per_day)
        .max(1);
    let recent: Vec<Session> = all.iter().rev().take(10).cloned().collect();
    drop(all);

    rsx! {
        h1 { {strings::journal_title()} }
        if !status().is_empty() {
            p { role: "alert", style: "color: #b00020; font-weight: bold;", {status()} }
        }
        p { style: "font-size: 28px; font-weight: bold; margin: 8px 0;",
            "{streak} {days_word(streak)}"
        }
        p { "{strings::today()}: {today_min}{goal_text(g.per_day)} {strings::minutes()}" }
        p { "{strings::this_week()}: {week_min}{goal_text(g.per_week)} {strings::minutes()}" }
        WeekChart { week, top }
        details {
            summary { {strings::goals()} }
            Number {
                label: strings::goal_day(),
                value: f64::from(g.per_day),
                onset: move |v: f64| set_goals(Goals {
                    per_day: v.clamp(0.0, 1440.0) as u32,
                    ..goals()
                }),
            }
            Number {
                label: strings::goal_week(),
                value: f64::from(g.per_week),
                onset: move |v: f64| set_goals(Goals {
                    per_week: v.clamp(0.0, 10080.0) as u32,
                    ..goals()
                }),
            }
        }
        details {
            summary { {strings::add_session()} }
            Number {
                label: strings::add_minutes(),
                value: add_minutes(),
                onset: move |v| add_minutes.set(v),
            }
            label { style: "display: block; margin: 6px 0;",
                "{strings::add_note()}"
                textarea {
                    style: "display: block; width: 100%; min-height: 60px; font-size: 16px;",
                    value: "{add_note}",
                    oninput: move |e| add_note.set(e.value()),
                }
            }
            button {
                aria_label: strings::add_save(),
                style: "padding: 12px; font-size: 18px;",
                onclick: add,
                {strings::add_save()}
            }
        }
        RecentList { recent }
    }
}

fn days_word(n: u32) -> &'static str {
    if n == 1 {
        strings::streak_day()
    } else {
        strings::streak_days()
    }
}

fn goal_text(goal: u32) -> String {
    if goal == 0 {
        String::new()
    } else {
        format!(" / {goal}")
    }
}

fn source_name(s: Source) -> &'static str {
    match s {
        Source::Tuner => strings::source_tuner(),
        Source::Metronome => strings::source_metronome(),
        Source::Drone => strings::source_drone(),
        Source::Manual => strings::source_manual(),
        Source::Score => strings::source_score(),
    }
}

/// Minutes per day, Monday to Sunday, as bars. `top` is the tallest bar's value.
#[component]
fn WeekChart(week: [u32; 7], top: u32) -> Element {
    rsx! {
        div {
            role: "img",
            aria_label: "{strings::week_chart_label()}: {week:?}",
            style: "display: flex; gap: 6px; align-items: flex-end; height: 140px; border-bottom: 2px solid #333; padding-top: 8px;",
            for m in week {
                div { style: "flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: flex-end; height: 100%;",
                    span { style: "font-size: 12px;", "{m}" }
                    div { style: "width: 100%; background: #0072B2; height: {m * 100 / top}px;" }
                }
            }
        }
        div { style: "display: flex; gap: 6px;",
            for d in strings::weekdays() {
                span { style: "flex: 1; text-align: center; font-size: 12px;", {d} }
            }
        }
    }
}

#[component]
fn RecentList(recent: Vec<Session>) -> Element {
    rsx! {
        h2 { {strings::recent()} }
        if recent.is_empty() {
            p { {strings::no_sessions()} }
        }
        ul {
            for s in recent {
                li {
                    "{s.day().strftime(\"%a %-d %b\")} · {source_name(s.source)} · {s.minutes} {strings::minutes()}"
                    if !s.note.is_empty() {
                        " · {s.note}"
                    }
                }
            }
        }
    }
}
