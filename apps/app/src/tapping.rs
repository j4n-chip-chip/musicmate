//! Tapping a rhythm on the screen: for Rhythm Runner (T1.13) and the rhythm
//! trainer (T4.7).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use dioxus::prelude::*;
use mm_core::quest::{Judgement, WINDOW_MS, judge_taps};
use mm_core::{AudioEngine, Command, Hit, Meter, Setup, Sound};

use crate::quest_games::Engine;
use crate::{error_text, strings};

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Ready,
    /// Clicks are playing; the first tapped bar starts at this sample once known.
    Running(Option<u64>),
}

/// Plays one count-in bar of clicks, then judges taps on the next `bars`
/// against the speaker's own sample clock (output delay already taken off).
/// `notes` are the starts of the notes in ms. Gives the judgement of each
/// note and the number of extra taps.
// shortcut: touch-screen delay is not measured, only the sound output delay; add a tap-calibration step if players are judged late on real phones.
#[component]
pub fn Tapper(
    beats: u8,
    bpm: f64,
    notes: Vec<f64>,
    bars: usize,
    onjudged: EventHandler<(Vec<Judgement>, usize)>,
) -> Element {
    let engine: Engine = use_hook(|| Rc::new(RefCell::new(None)));
    let mut phase = use_signal(|| Phase::Ready);
    let mut taps = use_signal(Vec::<u64>::new);
    let mut status = use_signal(String::new);
    let length_ms = bars as f64 * f64::from(beats) * 60_000.0 / bpm;

    use_future({
        let engine = engine.clone();
        move || {
            let engine = engine.clone();
            let notes = notes.clone();
            async move {
                let mut hits: Vec<Hit> = Vec::new();
                loop {
                    tokio::time::sleep(Duration::from_millis(15)).await;
                    let Phase::Running(start) = *phase.peek() else {
                        continue;
                    };
                    let mut slot = engine.borrow_mut();
                    let Some(e) = slot.as_mut() else { continue };
                    e.take_hits(&mut hits);
                    let rate = f64::from(e.rate());
                    let start = start.or_else(|| {
                        hits.iter()
                            .find(|h| h.bar == 1 && h.pulse == 0 && h.sub == 0)
                            .map(|h| h.sample)
                    });
                    hits.clear();
                    let Some(start) = start else { continue };
                    let ms = |s: u64| (s as f64 - start as f64) * 1000.0 / rate;
                    let over = e
                        .audible_sample()
                        .is_some_and(|now| ms(now) > length_ms + WINDOW_MS);
                    if !over {
                        if *phase.peek() != Phase::Running(Some(start)) {
                            phase.set(Phase::Running(Some(start)));
                        }
                        continue;
                    }
                    e.send(Command::Metronome(None));
                    let tapped: Vec<f64> = taps.peek().iter().map(|&s| ms(s)).collect();
                    phase.set(Phase::Ready);
                    onjudged(judge_taps(&notes, &tapped));
                }
            }
        }
    });
    use_drop({
        let engine = engine.clone();
        move || {
            if let Some(e) = engine.borrow_mut().as_mut() {
                e.send(Command::Metronome(None));
            }
        }
    });

    let start = {
        let engine = engine.clone();
        move |_| {
            let mut slot = engine.borrow_mut();
            // A new engine each time: no clicks of the last try are left in it.
            match AudioEngine::start() {
                Ok(e) => *slot = Some(e),
                Err(e) => return status.set(error_text(&e)),
            }
            if let Some(e) = slot.as_mut() {
                e.send(Command::Metronome(Some((
                    Setup::new(bpm, Meter::simple(u32::from(beats))),
                    Sound::Click,
                ))));
            }
            status.set(String::new());
            taps.write().clear();
            phase.set(Phase::Running(None));
        }
    };
    let mut tap = {
        let engine = engine.clone();
        move || {
            let now = engine
                .borrow()
                .as_ref()
                .and_then(AudioEngine::audible_sample);
            if let Some(now) = now {
                taps.write().push(now);
            }
        }
    };
    let mut tap_key = tap.clone();

    rsx! {
        match phase() {
            Phase::Ready => rsx! {
                button { style: "padding: 14px 28px; font-size: 18px;", aria_label: strings::start_rhythm(), onclick: start, {strings::start_rhythm()} }
            },
            Phase::Running(at) => rsx! {
                p { role: "status", style: "font-size: 20px;", if at.is_some() { {strings::now_tap()} } else { {strings::listen()} } }
                button {
                    aria_label: strings::tap_note_label(),
                    style: "width: 100%; padding: 40px; font-size: 28px; touch-action: manipulation;",
                    onpointerdown: move |_| tap(),
                    onkeydown: move |e| {
                        if !e.is_auto_repeating() && matches!(e.key().to_string().as_str(), " " | "Enter") {
                            tap_key();
                        }
                    },
                    {strings::tap_note()}
                }
            },
        }
        if !status().is_empty() { p { role: "alert", "{status}" } }
    }
}
