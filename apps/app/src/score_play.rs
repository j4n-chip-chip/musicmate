//! Play a library score (T2.5): play/stop, speed, start bar, loop bars,
//! count-in, mute and solo, and the bar now playing.

use std::time::Duration;

use dioxus::prelude::*;
use mm_core::playback::{PlayOptions, Timeline, lay_out, prepare};
use mm_core::{AudioEngine, Command};

use crate::{error_text, strings};

const ROW: &str = "display: flex; gap: 8px; align-items: center; flex-wrap: wrap; margin: 6px 0;";
const NUM: &str = "width: 70px; padding: 6px; font-size: 16px;";

#[component]
pub fn PlayControls(xml: String, measure: Signal<Option<usize>>) -> Element {
    let Some((playback, names)) = lay_out(&xml, 1.0).ok() else {
        return rsx! {};
    };
    let bars = playback.bars.len().max(1);
    let measures: Vec<usize> = playback.bars.iter().map(|b| b.measure + 1).collect();
    rsx! {
        Controls { xml, names, bars, measures, measure }
    }
}

#[component]
fn Controls(
    xml: String,
    names: Vec<String>,
    bars: usize,
    measures: Vec<usize>,
    measure: Signal<Option<usize>>,
) -> Element {
    let mut engine = use_signal(|| None::<AudioEngine>);
    let mut timeline = use_signal(|| None::<Timeline>);
    let mut now = use_signal(String::new);
    let mut status = use_signal(String::new);
    let mut speed = use_signal(|| 100_u32);
    let mut from = use_signal(|| 1_usize);
    let mut looping = use_signal(|| false);
    let mut loop_to = use_signal(|| bars);
    let mut count_in = use_signal(|| false);
    let mut muted = use_signal(Vec::<usize>::new);
    let playing = timeline.read().is_some();

    use_drop(move || {
        if let Some(e) = engine.write().as_mut() {
            e.send(Command::Score(None));
        }
    });
    // Show the bar now playing.
    use_future({
        let measures = measures.clone();
        move || {
            let measures = measures.clone();
            async move {
                loop {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    let pos = engine.read().as_ref().and_then(AudioEngine::score_position);
                    let ended = timeline.peek().as_ref().and_then(|t| t.end);
                    if let (Some(end), Some(p)) = (ended, pos)
                        && p >= end
                    {
                        timeline.set(None);
                    }
                    let bar = match (timeline.read().as_ref(), pos) {
                        (Some(t), Some(p)) => Some(t.bar_at(p)),
                        _ => None,
                    };
                    let number = bar.flatten().and_then(|b| measures.get(b).copied());
                    let text = match (bar, number) {
                        (Some(_), Some(n)) => format!("{} {n}", strings::play_bar()),
                        (Some(_), None) => strings::play_counting().to_string(),
                        _ => String::new(),
                    };
                    let here = number.map(|n| n - 1);
                    if *measure.peek() != here {
                        measure.set(here);
                    }
                    if *now.peek() != text {
                        now.set(text);
                    }
                }
            }
        }
    });

    let toggle = move |_| {
        if timeline.read().is_some() {
            if let Some(e) = engine.write().as_mut() {
                e.send(Command::Score(None));
            }
            timeline.set(None);
            return;
        }
        if engine.read().is_none() {
            match AudioEngine::start() {
                Ok(e) => engine.set(Some(e)),
                Err(e) => return status.set(error_text(&e)),
            }
        }
        let Ok((laid, _)) = lay_out(&xml, f64::from(speed()) / 100.0) else {
            return status.set(strings::score_bad_file().to_string());
        };
        let start = from().clamp(1, bars) - 1;
        let options = PlayOptions {
            speed: f64::from(speed()) / 100.0,
            from_bar: start,
            loop_bars: looping().then(|| (start, loop_to().clamp(1, bars) - 1)),
            count_in: if count_in() { 4 } else { 0 },
            muted: muted(),
        };
        let mut guard = engine.write();
        let Some(e) = guard.as_mut() else { return };
        let (player, t) = prepare(&laid, &options, e.rate());
        e.send(Command::Score(Some(Box::new(player))));
        drop(guard);
        timeline.set(Some(t));
        status.set(String::new());
    };

    rsx! {
        div { style: ROW,
            button {
                aria_label: if playing { strings::stop() } else { strings::play_music() },
                style: "font-size: 20px; padding: 12px 24px;",
                onclick: toggle,
                if playing { "■ {strings::stop()}" } else { "▶ {strings::play_music()}" }
            }
            span { role: "status", style: "font-size: 18px;", "{now}" }
        }
        if !playing {
            div { style: ROW,
                label { r#for: "play-speed", "{strings::play_speed()} {speed}%" }
                input {
                    id: "play-speed",
                    r#type: "range",
                    min: "25",
                    max: "150",
                    step: "5",
                    value: "{speed}",
                    style: "flex: 1;",
                    oninput: move |e| {
                        if let Ok(v) = e.value().parse() {
                            speed.set(v);
                        }
                    },
                }
            }
            div { style: ROW,
                label { r#for: "play-from", {strings::play_from()} }
                input {
                    id: "play-from",
                    r#type: "number",
                    min: "1",
                    max: "{bars}",
                    value: "{from}",
                    style: NUM,
                    onchange: move |e| {
                        if let Ok(v) = e.value().parse() {
                            from.set(v);
                        }
                    },
                }
            }
            div { style: ROW,
                input {
                    id: "play-loop",
                    r#type: "checkbox",
                    checked: looping(),
                    onchange: move |e| looping.set(e.checked()),
                }
                label { r#for: "play-loop", "{strings::play_loop()} {from}" }
                label { r#for: "play-loop-to", {strings::play_loop_to()} }
                input {
                    id: "play-loop-to",
                    r#type: "number",
                    min: "1",
                    max: "{bars}",
                    value: "{loop_to}",
                    style: NUM,
                    onchange: move |e| {
                        if let Ok(v) = e.value().parse() {
                            loop_to.set(v);
                        }
                    },
                }
            }
            div { style: ROW,
                input {
                    id: "play-count",
                    r#type: "checkbox",
                    checked: count_in(),
                    onchange: move |e| count_in.set(e.checked()),
                }
                label { r#for: "play-count", {strings::play_count_in()} }
            }
            if names.len() > 1 {
                for (i, name) in names.iter().enumerate() {
                    div { style: ROW,
                        input {
                            id: "play-mute-{i}",
                            r#type: "checkbox",
                            checked: muted.read().contains(&i),
                            onchange: move |e| {
                                let mut m = muted.write();
                                m.retain(|&x| x != i);
                                if e.checked() {
                                    m.push(i);
                                }
                            },
                        }
                        label { r#for: "play-mute-{i}", "{strings::play_mute()} {name}" }
                        button {
                            aria_label: "{strings::play_solo_label()} {name}",
                            style: "padding: 6px 12px;",
                            onclick: {
                                let count = names.len();
                                move |_| muted.set((0..count).filter(|&x| x != i).collect())
                            },
                            {strings::play_solo()}
                        }
                    }
                }
            }
            p { style: "font-size: 12px; color: #555;", {strings::play_sound_note()} }
        }
        if !status().is_empty() {
            p { role: "alert", "{status}" }
        }
    }
}
