//! MusicMate app (sound check): play a tone, show the mic level and the note heard.
#![forbid(unsafe_code)]

mod score;
mod strings;

use std::time::Duration;

use dioxus::prelude::*;
use mm_core::{AudioEngine, AudioError, Command, Health, LiveTuner, MicPermission, Reading};

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let mut engine = use_signal(|| None::<AudioEngine>);
    let mut tuner = use_signal(|| None::<LiveTuner>);
    let mut tone_on = use_signal(|| false);
    let mut status = use_signal(String::new);
    let mut level = use_signal(|| 0.0_f32);
    let mut tick = use_signal(|| 0_u64);

    // Refresh the meter and numbers 20 times a second.
    use_future(move || async move {
        loop {
            tokio::time::sleep(Duration::from_millis(50)).await;
            level.set(
                engine
                    .read()
                    .as_ref()
                    .filter(|e| e.mic_on())
                    .map_or(0.0, |e| mm_core::meter_fraction(e.level())),
            );
            tick += 1;
        }
    });

    let _ = tick(); // re-render on each tick so the numbers below update
    let health = engine
        .read()
        .as_ref()
        .map_or(Health::Ok, AudioEngine::health);
    let first_ms = engine
        .read()
        .as_ref()
        .and_then(AudioEngine::start_to_first_callback_ms);
    let buffer_ms = engine
        .read()
        .as_ref()
        .and_then(AudioEngine::output_buffer_ms);
    let heard = note_text(tuner.read().as_ref().and_then(LiveTuner::reading));
    let mic_on = tuner.read().is_some();

    // The engine, started on first use, or started again after a problem
    // (it then picks up the new default speaker and mic).
    let mut ready = move || -> Result<(), AudioError> {
        let broken = engine
            .read()
            .as_ref()
            .is_some_and(|e| e.health() != Health::Ok);
        if broken {
            tuner.set(None);
            engine.set(None);
            tone_on.set(false);
        }
        if engine.read().is_none() {
            engine.set(Some(AudioEngine::start()?));
        }
        Ok(())
    };

    let toggle_tone = move |_| {
        if let Err(e) = ready() {
            return status.set(error_text(&e));
        }
        let on = !tone_on();
        if let Some(e) = engine.write().as_mut() {
            e.send(Command::Tone(on.then_some(440.0)));
        }
        tone_on.set(on);
        status.set(String::new());
    };

    let toggle_mic = move |_| {
        if tuner.read().is_some() && health == Health::Ok {
            tuner.set(None);
            if let Some(e) = engine.write().as_mut() {
                e.stop_mic();
            }
            return;
        }
        match mm_core::request_mic_permission() {
            Ok(MicPermission::Asked) => status.set(strings::MIC_ASKED.to_string()),
            Ok(MicPermission::Granted) => match start_listening(&mut ready, &mut engine) {
                Ok(t) => {
                    status.set(String::new());
                    tuner.set(Some(t));
                }
                Err(e) => status.set(e),
            },
            Err(e) => status.set(error_text(&e)),
        }
    };

    let percent = (level() * 100.0).round();
    rsx! {
        main { style: "font-family: sans-serif; padding: 24px; max-width: 480px; margin: auto;",
            h1 { {strings::TITLE} }
            button {
                aria_label: strings::PLAY_LABEL,
                style: "font-size: 20px; padding: 16px; width: 100%; margin-bottom: 12px;",
                onclick: toggle_tone,
                if tone_on() { {strings::STOP} } else { {strings::PLAY} }
            }
            p { "{strings::FIRST_SOUND}: {fmt_ms(first_ms)}" }
            p { "{strings::BUFFER}: {fmt_ms(buffer_ms)}" }
            button {
                aria_label: strings::MIC_LABEL,
                style: "font-size: 20px; padding: 16px; width: 100%; margin: 12px 0;",
                onclick: toggle_mic,
                if mic_on { {strings::MIC_OFF} } else { {strings::MIC_ON} }
            }
            div {
                role: "meter",
                aria_label: strings::METER_LABEL,
                aria_valuemin: "0",
                aria_valuemax: "100",
                aria_valuenow: "{percent}",
                style: "height: 32px; background: #ddd; border-radius: 6px; overflow: hidden;",
                div { style: "height: 100%; width: {percent}%; background: #2e7d32;" }
            }
            p { aria_live: "polite", "{strings::HEARD}: {heard}" }
            if let Some(problem) = health_text(health) { p { style: "color: #b71c1c;", {problem} } }
            if !status().is_empty() { p { "{status}" } }
            score::ScoreView {}
        }
    }
}

/// Start the mic and a tuner listening to it (any instrument: piano range).
fn start_listening(
    ready: &mut impl FnMut() -> Result<(), AudioError>,
    engine: &mut Signal<Option<AudioEngine>>,
) -> Result<LiveTuner, String> {
    ready().map_err(|e| error_text(&e))?;
    let mic = engine
        .write()
        .as_mut()
        .map(AudioEngine::start_mic)
        .transpose()
        .map_err(|e| error_text(&e))?
        .ok_or_else(|| strings::ERROR.to_string())?;
    let piano = mm_core::instruments()
        .ok()
        .and_then(|all| all.into_iter().find(|i| i.name == "Piano"))
        .ok_or_else(|| strings::ERROR.to_string())?;
    LiveTuner::start(mic, &piano, 440.0).map_err(|e| format!("{}: {e}", strings::ERROR))
}

/// The note heard, like "A4 -3 cents", or a dash for silence.
fn note_text(reading: Option<Reading>) -> String {
    reading.map_or_else(
        || "-".to_string(),
        |r| format!("{} {:+.0} {}", r.nearest, r.cents, strings::CENTS),
    )
}

/// A clear message for each way audio can stop.
fn health_text(health: Health) -> Option<&'static str> {
    match health {
        Health::Ok => None,
        Health::DeviceChanged => Some(strings::DEVICE_CHANGED),
        Health::DeviceLost => Some(strings::DEVICE_LOST),
        Health::PermissionDenied => Some(strings::MIC_DENIED),
        Health::Failed => Some(strings::STOPPED),
    }
}

fn error_text(e: &AudioError) -> String {
    match e {
        AudioError::PermissionDenied => strings::MIC_DENIED.to_string(),
        AudioError::NoDevice(_) => strings::NO_DEVICE.to_string(),
        other => format!("{}: {other}", strings::ERROR),
    }
}

fn fmt_ms(ms: Option<f64>) -> String {
    ms.map_or_else(|| "-".to_string(), |v| format!("{v:.1} ms"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_problem_has_a_message() {
        assert_eq!(health_text(Health::Ok), None);
        for h in [
            Health::DeviceChanged,
            Health::DeviceLost,
            Health::PermissionDenied,
            Health::Failed,
        ] {
            assert!(health_text(h).is_some_and(|t| !t.is_empty()));
        }
        assert_eq!(
            error_text(&AudioError::PermissionDenied),
            strings::MIC_DENIED
        );
        assert_eq!(
            error_text(&AudioError::NoDevice("input")),
            strings::NO_DEVICE
        );
        assert_eq!(note_text(None), "-");
    }

    #[test]
    fn unknown_time_shows_a_dash() {
        assert_eq!(super::fmt_ms(None), "-");
        assert_eq!(super::fmt_ms(Some(12.34)), "12.3 ms");
    }
}
