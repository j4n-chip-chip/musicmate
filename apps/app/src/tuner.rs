//! Tuner screen (T1.5). All decisions live in `mm_core::TunerSettings`;
//! this file only draws them and sends `TunerAction`s.

use std::time::Duration;

use dioxus::prelude::*;
use mm_core::{
    AudioEngine, Command, Health, History, LiveTuner, MicPermission, Reading, StringsMode, Timbre,
    TunerAction, TunerView,
};

use crate::tuner_settings;
use crate::tuner_views::{
    FAR_COLOUR, HistoryGraph, Needle, STROBE_CSS, Strobe, TrafficLight, cents_text, history_points,
};
use crate::{error_text, fmt_ms, health_text, strings};

#[component]
pub fn TunerScreen() -> Element {
    let all = use_hook(|| mm_core::instruments().unwrap_or_default());
    let mut settings = use_signal(mm_core::load_tuner_settings);
    let mut engine = use_signal(|| None::<AudioEngine>);
    let mut live = use_signal(|| None::<LiveTuner>);
    let mut reading = use_signal(|| None::<Reading>);
    let mut history = use_signal(History::default);
    let mut strings_mode = use_signal(StringsMode::default);
    let mut status = use_signal(String::new);
    let mut tone_on = use_signal(|| false);
    let mut drone_on = use_signal(|| false);

    let instrument = settings.read().pick(&all).cloned();

    // Read the tuner 20 times a second.
    {
        let all = all.clone();
        use_future(move || {
            let all = all.clone();
            async move {
                loop {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    // Not listening: change nothing, so the screen is not redrawn 20 times a second.
                    if live.peek().is_none() {
                        if reading.peek().is_some() {
                            reading.set(None);
                        }
                        continue;
                    }
                    let now = live.peek().as_ref().and_then(LiveTuner::reading);
                    reading.set(now);
                    history.write().push(now.as_ref());
                    let s = settings.read().clone();
                    if let Some(inst) = s.pick(&all).filter(|_| s.strings_mode) {
                        strings_mode.write().update(inst, now.as_ref());
                    }
                }
            }
        });
    }

    let health = engine
        .read()
        .as_ref()
        .map_or(Health::Ok, AudioEngine::health);

    // Start (or restart) listening with the current instrument and A4.
    let listen = {
        let all = all.clone();
        use_callback(move |()| {
            let s = settings.read().clone();
            let Some(inst) = s.pick(&all).cloned() else {
                return;
            };
            live.set(None);
            let broken = engine
                .read()
                .as_ref()
                .is_some_and(|e| e.health() != Health::Ok);
            if broken {
                engine.set(None);
                tone_on.set(false);
                drone_on.set(false);
            }
            if engine.read().is_none() {
                match AudioEngine::start() {
                    Ok(e) => engine.set(Some(e)),
                    Err(e) => return status.set(error_text(&e)),
                }
            }
            let started = engine.write().as_mut().map(|e| {
                e.stop_mic();
                e.start_mic()
            });
            match started {
                Some(Ok(mic)) => match LiveTuner::start(mic, &inst, s.a4_hz) {
                    Ok(t) => {
                        live.set(Some(t));
                        status.set(String::new());
                    }
                    Err(e) => status.set(format!("{}: {e}", strings::error())),
                },
                Some(Err(e)) => status.set(error_text(&e)),
                None => {}
            }
        })
    };

    // Every setting goes through here: change it, save it, restart if needed.
    let act = use_callback(move |action: TunerAction| {
        let restart = settings.write().apply(action);
        if restart {
            strings_mode.set(StringsMode::default());
        }
        if restart && live.read().is_some() {
            listen(());
        }
        if !mm_core::save_tuner_settings(&settings.read()) {
            status.set(strings::not_saved().to_string());
        }
    });

    let toggle_listen = move |_| {
        if live.read().is_some() && health == Health::Ok {
            live.set(None);
            if let Some(e) = engine.write().as_mut() {
                e.stop_mic();
            }
            return;
        }
        match mm_core::request_mic_permission() {
            Ok(MicPermission::Asked) => status.set(strings::mic_asked().to_string()),
            Ok(MicPermission::Granted) => listen(()),
            Err(e) => status.set(error_text(&e)),
        }
    };

    let s = settings.read().clone();
    let target = instrument
        .as_ref()
        .filter(|_| s.strings_mode)
        .and_then(|i| strings_mode.read().target(i));
    // The note the tone and drone play: the string to tune, else the note heard, else A4.
    let play_note = target
        .or_else(|| reading().map(|r| r.nearest))
        .or_else(|| "A4".parse().ok());
    let play_hz = play_note.map_or(s.a4_hz, |p| p.hz(s.a4_hz));

    let mut sound = move |command: Command| {
        if engine.read().is_none() {
            match AudioEngine::start() {
                Ok(e) => engine.set(Some(e)),
                Err(e) => return status.set(error_text(&e)),
            }
        }
        if let Some(e) = engine.write().as_mut() {
            e.send(command);
        }
    };

    let now = reading();
    let note = now
        .as_ref()
        .map_or_else(|| "-".to_string(), |r| s.note_label(r));
    let cents = now.map(|r| r.cents);
    let first_ms = engine
        .read()
        .as_ref()
        .and_then(AudioEngine::start_to_first_callback_ms);
    let buffer_ms = engine
        .read()
        .as_ref()
        .and_then(AudioEngine::output_buffer_ms);
    let listening = live.read().is_some();
    crate::journal::use_practice(mm_core::journal::Source::Tuner, listening);
    let transposes = instrument
        .as_ref()
        .is_some_and(|i| i.transposition.interval.semitones() != 0);

    rsx! {
        style { {STROBE_CSS} }
        h1 { {strings::tuner_title()} }

        label { r#for: "instrument", {strings::instrument()} }
        select {
            id: "instrument",
            aria_label: strings::instrument(),
            style: "font-size: 18px; width: 100%; padding: 8px; margin: 4px 0 12px;",
            onchange: move |e| act(TunerAction::Instrument(e.value())),
            for i in all.iter() {
                option { value: "{i.name}", selected: i.name == s.instrument, "{i.name}" }
            }
        }

        button {
            aria_label: strings::listen_label(),
            style: "font-size: 20px; padding: 14px; width: 100%;",
            onclick: toggle_listen,
            if listening { {strings::listen_stop()} } else { {strings::listen_start()} }
        }
        if let Some(problem) = health_text(health) { p { role: "alert", style: "color: {FAR_COLOUR};", {problem} } }
        if !status().is_empty() { p { role: "status", "{status}" } }

        if let Some(t) = target {
            p { style: "font-size: 18px;", "{strings::tune_string()}: {s.label(t)}" }
        }

        div {
            aria_live: "polite",
            style: "text-align: center; margin: 16px 0;",
            div { style: "font-size: 56px; font-weight: bold;", "{note}" }
            div { style: "font-size: 22px;", "{cents_text(cents)}" }
            if s.written && transposes { div { {strings::written_note()} } }
        }

        match s.view {
            TunerView::Needle => rsx! { Needle { cents } },
            TunerView::Strobe => rsx! { Strobe { cents } },
            TunerView::TrafficLight => rsx! { TrafficLight { cents } },
        }

        if s.show_history { HistoryGraph { points: history_points(&history.read()) } }

        div { style: "display: flex; gap: 8px; margin: 12px 0;",
            button {
                aria_label: strings::tone_label(),
                style: "flex: 1; padding: 12px;",
                onclick: move |_| {
                    let on = !tone_on();
                    sound(Command::Tone(on.then_some(play_hz)));
                    tone_on.set(on);
                },
                if tone_on() { {strings::tone_stop()} } else { {strings::tone_start()} }
            }
            button {
                aria_label: strings::drone_label(),
                style: "flex: 1; padding: 12px;",
                onclick: move |_| {
                    let on = !drone_on();
                    sound(Command::Drone(on.then_some((play_hz, Timbre::Sine, 0.5))));
                    drone_on.set(on);
                },
                if drone_on() { {strings::drone_stop()} } else { {strings::drone_start()} }
            }
        }

        tuner_settings::SettingsPanel { s: s.clone(), act }

        details {
            summary { {strings::audio_info()} }
            p { "{strings::first_sound()}: {fmt_ms(first_ms)}" }
            p { "{strings::buffer()}: {fmt_ms(buffer_ms)}" }
        }
    }
}
