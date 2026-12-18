//! MusicMate app (T0.2 sound check): play a tone, show the mic level.
#![forbid(unsafe_code)]

mod score;
mod strings;

use std::time::Duration;

use dioxus::prelude::*;
use mm_core::{Mic, MicPermission, Tone};

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let mut tone = use_signal(|| None::<Tone>);
    let mut mic = use_signal(|| None::<Mic>);
    let mut status = use_signal(String::new);
    let mut level = use_signal(|| 0.0_f32);
    let mut tick = use_signal(|| 0_u64);

    // Refresh the meter and numbers 20 times a second.
    use_future(move || async move {
        loop {
            tokio::time::sleep(Duration::from_millis(50)).await;
            level.set(
                mic.read()
                    .as_ref()
                    .map_or(0.0, |m| mm_core::meter_fraction(m.level())),
            );
            tick += 1;
        }
    });

    let _ = tick(); // re-render on each tick so the numbers below update
    let failed = tone.read().as_ref().is_some_and(Tone::failed)
        || mic.read().as_ref().is_some_and(Mic::failed);
    let first_ms = tone
        .read()
        .as_ref()
        .and_then(Tone::start_to_first_callback_ms);
    let buffer_ms = tone.read().as_ref().and_then(Tone::output_buffer_ms);

    let toggle_tone = move |_| {
        if tone.read().is_some() {
            tone.set(None);
            return;
        }
        match Tone::start(440.0) {
            Ok(t) => tone.set(Some(t)),
            Err(e) => status.set(format!("{}: {e}", strings::ERROR)),
        }
    };

    let toggle_mic = move |_| {
        if mic.read().is_some() {
            mic.set(None);
            return;
        }
        match mm_core::request_mic_permission() {
            Ok(MicPermission::Asked) => status.set(strings::MIC_ASKED.to_string()),
            Ok(MicPermission::Granted) => match Mic::start() {
                Ok(m) => {
                    status.set(String::new());
                    mic.set(Some(m));
                }
                Err(e) => status.set(format!("{}: {e}", strings::ERROR)),
            },
            Err(e) => status.set(format!("{}: {e}", strings::ERROR)),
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
                if tone.read().is_some() { {strings::STOP} } else { {strings::PLAY} }
            }
            p { "{strings::FIRST_SOUND}: {fmt_ms(first_ms)}" }
            p { "{strings::BUFFER}: {fmt_ms(buffer_ms)}" }
            button {
                aria_label: strings::MIC_LABEL,
                style: "font-size: 20px; padding: 16px; width: 100%; margin: 12px 0;",
                onclick: toggle_mic,
                if mic.read().is_some() { {strings::MIC_OFF} } else { {strings::MIC_ON} }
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
            if failed { p { style: "color: #b71c1c;", {strings::STOPPED} } }
            if !status().is_empty() { p { "{status}" } }
            score::ScoreView {}
        }
    }
}

fn fmt_ms(ms: Option<f64>) -> String {
    ms.map_or_else(|| "-".to_string(), |v| format!("{v:.1} ms"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn unknown_time_shows_a_dash() {
        assert_eq!(super::fmt_ms(None), "-");
        assert_eq!(super::fmt_ms(Some(12.34)), "12.3 ms");
    }
}
