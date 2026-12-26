//! Slow-down player (T3.8): play a recording slower or faster, higher or
//! lower, repeat a part, and mark places.

use std::time::Duration;

use dioxus::prelude::*;
use mm_core::journal::open_store;
use mm_core::library::{self, Entry};
use mm_core::recording::{self, Recording};
use mm_core::{AudioEngine, Command, TRACK_SEMITONES};

use crate::{error_text, health_text, strings};

const ROW: &str = "display: flex; gap: 8px; align-items: center; flex-wrap: wrap; margin: 10px 0;";
const BUTTON: &str = "padding: 12px; font-size: 16px;";

/// Minutes and seconds, with tenths.
fn clock(seconds: f64) -> String {
    let tenths = (seconds.max(0.0) * 10.0) as u64;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

#[component]
pub fn RecordingPlayer(entry: Entry) -> Element {
    let mut sound = use_signal(|| None::<Recording>);
    let mut engine = use_signal(|| None::<AudioEngine>);
    let mut playing = use_signal(|| false);
    let mut now = use_signal(|| 0.0_f64);
    let mut speed = use_signal(|| 100_u32);
    let mut pitch = use_signal(|| 0_i32);
    let mut start = use_signal(|| None::<f64>);
    let mut end = use_signal(|| None::<f64>);
    let mut marks = use_signal(|| entry.marks.clone());
    let mut status = use_signal(|| strings::rec_opening().to_string());

    // Reading an MP3 takes a moment: not on the screen's thread.
    let file = entry.clone();
    use_future(move || {
        let file = file.clone();
        async move {
            let read = move || {
                let dir = mm_core::data_dir().unwrap_or_default();
                let bytes = library::read_file(&dir, &file).map_err(|e| e.to_string())?;
                recording::open(&bytes).map_err(|e| e.to_string())
            };
            let done = tokio::task::spawn_blocking(read).await;
            match done.map_err(|e| e.to_string()).and_then(|r| r) {
                Ok(r) => {
                    sound.set(Some(r));
                    status.set(String::new());
                }
                Err(e) => status.set(e),
            }
        }
    });

    let mut send = move |command: Command| {
        if let Some(e) = engine.write().as_mut() {
            e.send(command);
        }
    };
    let loop_range = move || {
        let (a, b) = (start()?, end()?);
        let guard = sound.read();
        let r = guard.as_ref()?;
        (a < b).then(|| (r.sample_at(a), r.sample_at(b)))
    };
    let mut stop = move || {
        send(Command::Track(None));
        playing.set(false);
    };
    let mut go = move |seconds: f64| {
        now.set(seconds);
        if let Some(r) = sound.read().as_ref() {
            send(Command::TrackSeek(r.sample_at(seconds)));
        }
    };
    let mut change = move || {
        send(Command::TrackChange(f64::from(speed()) / 100.0, pitch()));
    };
    use_drop(stop);

    // Follow the music.
    use_future(move || async move {
        loop {
            tokio::time::sleep(Duration::from_millis(100)).await;
            if !*playing.peek() {
                continue;
            }
            let (at, health) = match engine.peek().as_ref() {
                Some(e) => (e.track_position(), e.health()),
                None => continue,
            };
            if let Some(why) = health_text(health) {
                stop();
                engine.set(None);
                status.set(why.to_string());
                continue;
            }
            let Some((rate, length)) = sound.peek().as_ref().map(|r| (r.rate, r.samples.len()))
            else {
                continue;
            };
            let Some(at) = at else { continue };
            if at >= length as u64 {
                stop();
                now.set(0.0);
            } else {
                now.set(at as f64 / f64::from(rate));
            }
        }
    });

    let toggle = move |_| {
        if playing() {
            return stop();
        }
        if engine.read().is_none() {
            match AudioEngine::start() {
                Ok(e) => engine.set(Some(e)),
                Err(e) => return status.set(error_text(&e)),
            }
        }
        let Some(out_rate) = engine.read().as_ref().map(AudioEngine::rate) else {
            return;
        };
        let guard = sound.read();
        let Some(r) = guard.as_ref() else { return };
        let mut track = r.player(out_rate);
        track.set_loop(loop_range());
        track.change(f64::from(speed()) / 100.0, pitch());
        track.seek(r.sample_at(now()));
        send(Command::Track(Some(Box::new(track))));
        playing.set(true);
        status.set(String::new());
    };

    let id = entry.id().to_string();
    let save_marks = move |new: Vec<f64>| {
        let mut entry = entry.clone();
        entry.marks = new.clone();
        marks.set(new);
        let saved = open_store().and_then(|s| library::save_entry(&s, &id, &entry));
        if let Err(e) = saved {
            status.set(e.to_string());
        }
    };
    let add_mark = {
        let mut save_marks = save_marks.clone();
        move |_| {
            let mut new = marks();
            new.push(now());
            new.sort_by(f64::total_cmp);
            new.dedup_by(|a, b| (*a - *b).abs() < 0.05);
            save_marks(new);
        }
    };
    let length = sound.read().as_ref().map_or(0.0, Recording::seconds);
    let semitones = match pitch() {
        0 => strings::rec_as_recorded().to_string(),
        n => format!("{n:+} {}", strings::rec_semitones()),
    };

    rsx! {
        if !status().is_empty() {
            p { role: "status", "{status}" }
        }
        if sound.read().is_some() {
            div { style: ROW,
                button {
                    aria_label: if playing() { strings::stop() } else { strings::play_music() },
                    style: "font-size: 20px; padding: 12px 24px;",
                    onclick: toggle,
                    if playing() { "■ {strings::stop()}" } else { "▶ {strings::play_music()}" }
                }
                span { style: "font-size: 18px; font-variant-numeric: tabular-nums;",
                    "{clock(now())} / {clock(length)}"
                }
            }
            input {
                r#type: "range",
                aria_label: strings::rec_place(),
                min: "0",
                max: "{length}",
                step: "0.1",
                value: "{now}",
                style: "width: 100%; height: 40px;",
                oninput: move |e| {
                    if let Ok(v) = e.value().parse() {
                        go(v);
                    }
                },
            }
            div { style: ROW,
                label { r#for: "rec-speed", "{strings::play_speed()} {speed}%" }
                input {
                    id: "rec-speed",
                    r#type: "range",
                    min: "25",
                    max: "150",
                    step: "5",
                    value: "{speed}",
                    style: "flex: 1; height: 40px;",
                    oninput: move |e| {
                        if let Ok(v) = e.value().parse() {
                            speed.set(v);
                            change();
                        }
                    },
                }
            }
            div { style: ROW,
                span { "{strings::rec_pitch()}: {semitones}" }
                for (by , label , sign) in [(-1, strings::rec_lower(), "−"), (1, strings::rec_higher(), "+")] {
                    button {
                        aria_label: label,
                        style: "padding: 12px 20px; font-size: 18px;",
                        disabled: (pitch() + by).abs() > TRACK_SEMITONES,
                        onclick: move |_| {
                            pitch.set((pitch() + by).clamp(-TRACK_SEMITONES, TRACK_SEMITONES));
                            change();
                        },
                        {sign}
                    }
                }
            }
            div { style: ROW,
                button {
                    style: BUTTON,
                    onclick: move |_| {
                        start.set(Some(now()));
                        if end().is_some_and(|b| b <= now()) {
                            end.set(None);
                        }
                        send(Command::TrackLoop(loop_range()));
                    },
                    {strings::rec_loop_start()}
                }
                button {
                    style: BUTTON,
                    onclick: move |_| {
                        end.set(Some(now()));
                        let from = start().filter(|a| *a < now()).unwrap_or(0.0);
                        start.set(Some(from));
                        send(Command::TrackLoop(loop_range()));
                        go(from);
                    },
                    {strings::rec_loop_end()}
                }
                if start().is_some() {
                    button {
                        style: BUTTON,
                        onclick: move |_| {
                            start.set(None);
                            end.set(None);
                            send(Command::TrackLoop(None));
                        },
                        {strings::rec_no_loop()}
                    }
                }
            }
            if let Some(a) = start() {
                p { role: "status",
                    if let Some(b) = end() {
                        "{strings::rec_looping()} {clock(a)} – {clock(b)}"
                    } else {
                        "{strings::rec_loop_from()} {clock(a)}. {strings::rec_loop_next()}"
                    }
                }
            }
            button { style: BUTTON, onclick: add_mark, {strings::rec_mark()} }
            ul { style: "list-style: none; padding: 0;",
                for (i , at) in marks().into_iter().enumerate() {
                    li { key: "{at}", style: ROW,
                        button {
                            aria_label: "{strings::rec_go()} {clock(at)}",
                            style: BUTTON,
                            onclick: move |_| go(at),
                            "▸ {clock(at)}"
                        }
                        button {
                            aria_label: "{strings::remove_label()} {clock(at)}",
                            style: BUTTON,
                            onclick: {
                                let mut save_marks = save_marks.clone();
                                move |_| {
                                    let mut new = marks();
                                    new.remove(i);
                                    save_marks(new);
                                }
                            },
                            {strings::remove()}
                        }
                    }
                }
            }
        }
    }
}
