//! Metronome screen (T1.7). All decisions live in `mm_core::MetronomeSettings`
//! and the timing in the audio callback; this file draws them and flashes
//! each beat when it comes out of the speaker.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

use dioxus::prelude::*;
use mm_core::{
    Accent, AudioEngine, Command, Health, Hit, MetronomeAction, Sound, SubChoice, TEMPO_RANGE,
    TapTempo,
};

use crate::metronome_parts::{AccentEditor, GapPanel, MeterInput, PresetPanel, SpeedPanel};
use crate::tuner_settings::{Choice, Toggle};
use crate::{error_text, fmt_ms, health_text, strings};

/// How long a beat stays lit, in seconds.
const FLASH_SECONDS: f64 = 0.1;
/// How long the phone buzzes on a beat, in ms.
const VIBRATE_MS: i64 = 30;

/// The engine lives outside signals: the flash loop reads it 120 times a
/// second, and a signal would redraw the screen each time.
type Engine = Rc<RefCell<Option<AudioEngine>>>;

#[component]
pub fn MetronomeScreen() -> Element {
    let engine: Engine = use_hook(|| Rc::new(RefCell::new(None)));
    let mut settings = use_signal(mm_core::load_metronome_settings);
    let mut playing = use_signal(|| false);
    let mut status = use_signal(String::new);
    let mut lit = use_signal(|| None::<Hit>);
    let mut tap = use_signal(TapTempo::default);
    let tap_zero = use_hook(Instant::now);
    let names = use_hook(mm_core::tempo_names);

    use_future({
        let engine = engine.clone();
        move || flash_loop(engine.clone(), settings, lit, status)
    });

    let act = use_callback({
        let engine = engine.clone();
        move |action: MetronomeAction| {
            let changed = settings.write().apply(action);
            if changed && playing() {
                let s = settings.read();
                if let Some(e) = engine.borrow_mut().as_mut() {
                    e.send(Command::Metronome(Some((s.setup, s.sound))));
                }
            }
            if !mm_core::save_metronome_settings(&settings.read()) {
                status.set(strings::not_saved().to_string());
            }
        }
    });

    let start_stop = {
        let engine = engine.clone();
        move |_| {
            let mut slot = engine.borrow_mut();
            if slot.as_ref().is_some_and(|e| e.health() != Health::Ok) {
                *slot = None;
                playing.set(false);
            }
            if slot.is_none() {
                match AudioEngine::start() {
                    Ok(e) => *slot = Some(e),
                    Err(e) => return status.set(error_text(&e)),
                }
            }
            let on = !playing();
            let s = settings.read();
            if let Some(e) = slot.as_mut() {
                e.send(Command::Metronome(on.then_some((s.setup, s.sound))));
            }
            playing.set(on);
            lit.set(None);
            status.set(String::new());
        }
    };

    let s = settings.read().clone();
    let bpm = s.setup.bpm;
    let tempo_name = mm_core::tempo_name(&names, bpm).unwrap_or("");
    let shown = lit();
    crate::journal::use_practice(mm_core::journal::Source::Metronome, playing());
    let health = engine
        .borrow()
        .as_ref()
        .map_or(Health::Ok, AudioEngine::health);
    let delay = engine
        .borrow()
        .as_ref()
        .and_then(AudioEngine::output_buffer_ms);
    let (flash_colour, flash_text) = match shown {
        Some(h) if h.accent == Accent::Bar => ("#0072B2", format!("{}", h.pulse + 1)),
        Some(h) => ("#56B4E9", format!("{}", h.pulse + 1)),
        None => ("#e8e8e8", String::new()),
    };
    let sub_choice = SubChoice::of(s.setup.sub);

    rsx! {
        h1 { {strings::metronome_title()} }

        div { style: "display: flex; align-items: center; gap: 16px;",
            div {
                role: "img",
                aria_label: strings::flash_label(),
                style: "width: 96px; height: 96px; border-radius: 50%; background: {flash_colour}; color: white; font-size: 48px; line-height: 96px; text-align: center; flex: none;",
                "{flash_text}"
            }
            div {
                div { style: "font-size: 56px; font-weight: bold;", "{bpm:.0} " span { style: "font-size: 20px;", {strings::bpm()} } }
                div { style: "font-size: 20px;", "{tempo_name}" }
            }
        }

        input {
            r#type: "range",
            aria_label: strings::tempo_label(),
            min: TEMPO_RANGE.0,
            max: TEMPO_RANGE.1,
            value: "{bpm:.0}",
            style: "width: 100%; margin: 12px 0;",
            oninput: move |e| {
                if let Ok(v) = e.value().parse::<f64>() {
                    act(MetronomeAction::Tempo(v));
                }
            },
        }
        div { style: "display: flex; gap: 6px;",
            for (step, text, label) in [(-5.0, "−5", strings::slower_5()), (-1.0, "−1", strings::slower_1()), (1.0, "+1", strings::faster_1()), (5.0, "+5", strings::faster_5())] {
                button {
                    aria_label: label,
                    style: "flex: 1; padding: 12px; font-size: 18px;",
                    onclick: move |_| act(MetronomeAction::Tempo(bpm.round() + step)),
                    "{text}"
                }
            }
        }
        div { style: "display: flex; gap: 8px; margin: 12px 0;",
            button {
                aria_label: strings::tap_label(),
                style: "flex: 1; padding: 18px; font-size: 20px;",
                onclick: move |_| {
                    if let Some(bpm) = tap.write().tap(tap_zero.elapsed().as_secs_f64()) {
                        act(MetronomeAction::Tempo(bpm.round()));
                    }
                },
                {strings::tap()}
            }
            button {
                aria_label: strings::start_label(),
                style: "flex: 2; padding: 18px; font-size: 22px;",
                onclick: start_stop,
                if playing() { {strings::stop()} } else { {strings::start()} }
            }
        }
        if let Some(problem) = health_text(health) { p { role: "alert", {problem} } }
        if !status().is_empty() { p { role: "status", "{status}" } }

        MeterInput { meter: s.setup.meter, act }
        AccentEditor { accents: s.accents().to_vec(), now: shown.map(|h| h.pulse), act }

        h2 { {strings::settings()} }
        Choice {
            label: strings::subdivision(),
            options: SubChoice::ALL.iter().map(|c| (sub_name(*c), Some(*c) == sub_choice)).collect(),
            onpick: move |i: usize| act(MetronomeAction::Sub(SubChoice::ALL[i.min(SubChoice::ALL.len() - 1)])),
        }
        if sub_choice != Some(SubChoice::None) {
            label { style: "display: block; margin: 8px 0;",
                "{strings::sub_volume()}"
                input {
                    r#type: "range", min: 0, max: 100,
                    value: "{(s.setup.sub_volume * 100.0).round()}",
                    style: "width: 100%;",
                    oninput: move |e| {
                        if let Ok(v) = e.value().parse::<f32>() {
                            act(MetronomeAction::SubVolume(v / 100.0));
                        }
                    },
                }
            }
        }
        Choice {
            label: strings::sound(),
            options: Sound::ALL.iter().map(|x| (sound_name(*x), *x == s.sound)).collect(),
            onpick: move |i: usize| act(MetronomeAction::Sound(Sound::ALL[i.min(Sound::ALL.len() - 1)])),
        }
        Toggle { label: strings::vibrate(), on: s.vibrate, onflip: move |on| act(MetronomeAction::Vibrate(on)) }

        SpeedPanel { trainer: s.setup.speed, bpm, act }
        GapPanel { gap: s.setup.gap, act }
        PresetPanel { names: s.presets.iter().map(|p| p.name.clone()).collect::<Vec<_>>(), act }

        details {
            summary { {strings::audio_info()} }
            p { "{strings::output_delay()}: {fmt_ms(delay)}" }
        }
    }
}

/// 120 times a second: collect the hits the audio thread played, and light
/// each one when it actually comes out of the speaker (output delay subtracted).
async fn flash_loop(
    engine: Engine,
    settings: Signal<mm_core::MetronomeSettings>,
    mut lit: Signal<Option<Hit>>,
    mut status: Signal<String>,
) {
    let mut vibrate_failed = false;
    let mut waiting: VecDeque<Hit> = VecDeque::new();
    let mut fresh = Vec::new();
    let mut latest: Option<Hit> = None;
    loop {
        tokio::time::sleep(Duration::from_millis(8)).await;
        let (audible, rate) = {
            let mut slot = engine.borrow_mut();
            let Some(e) = slot.as_mut() else { continue };
            e.take_hits(&mut fresh);
            (e.audible_sample(), e.rate())
        };
        waiting.extend(fresh.drain(..));
        let Some(audible) = audible else { continue };
        while let Some(hit) = waiting.front().copied().filter(|h| h.sample <= audible) {
            waiting.pop_front();
            if hit.sub == 0 && hit.gain > 0.0 {
                if settings.peek().vibrate
                    && !vibrate_failed
                    && let Err(e) = mm_core::vibrate(VIBRATE_MS)
                {
                    // Shown once, so the owner can tell us what the phone said.
                    vibrate_failed = true;
                    status.set(format!("{}: {e}", strings::vibrate_failed()));
                }
                latest = Some(hit);
            }
        }
        let flash = (FLASH_SECONDS * f64::from(rate)) as u64;
        let now = latest.filter(|h| audible.saturating_sub(h.sample) < flash);
        if *lit.peek() != now {
            lit.set(now);
        }
    }
}

fn sub_name(choice: SubChoice) -> &'static str {
    match choice {
        SubChoice::None => strings::sub_none(),
        SubChoice::Eighths => strings::sub_eighths(),
        SubChoice::Triplets => strings::sub_triplets(),
        SubChoice::Sixteenths => strings::sub_sixteenths(),
        SubChoice::Swing => strings::sub_swing(),
    }
}

fn sound_name(sound: Sound) -> &'static str {
    match sound {
        Sound::Click => strings::sound_click(),
        Sound::Woodblock => strings::sound_woodblock(),
        Sound::Cowbell => strings::sound_cowbell(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_has_a_name() {
        let subs: Vec<&str> = SubChoice::ALL.iter().map(|c| sub_name(*c)).collect();
        let sounds: Vec<&str> = Sound::ALL.iter().map(|s| sound_name(*s)).collect();
        for names in [subs, sounds] {
            let mut unique = names.clone();
            unique.sort_unstable();
            unique.dedup();
            assert_eq!(unique.len(), names.len(), "{names:?}");
        }
    }
}
