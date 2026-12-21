//! MusicMate app: tuner (T1.5) and metronome (T1.7), plus the sheet-music test from T0.5.
#![forbid(unsafe_code)]

mod metronome;
mod metronome_parts;
mod score;
mod strings;
mod tuner;
mod tuner_settings;
mod tuner_views;

use dioxus::prelude::*;
use mm_core::{AudioError, Health};

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let mut metronome = use_signal(|| false);
    let tab = |on: bool| {
        if on {
            "flex: 1; padding: 12px; font-size: 18px; font-weight: bold; border: 3px solid #333;"
        } else {
            "flex: 1; padding: 12px; font-size: 18px; font-weight: normal; border: 1px solid #999;"
        }
    };
    rsx! {
        main { style: "font-family: sans-serif; padding: 16px; max-width: 520px; margin: auto;",
            nav { aria_label: strings::TABS_LABEL, style: "display: flex; gap: 6px;",
                button {
                    aria_label: strings::TAB_TUNER,
                    aria_pressed: !metronome(),
                    style: tab(!metronome()),
                    onclick: move |_| metronome.set(false),
                    {strings::TAB_TUNER}
                }
                button {
                    aria_label: strings::TAB_METRONOME,
                    aria_pressed: metronome(),
                    style: tab(metronome()),
                    onclick: move |_| metronome.set(true),
                    {strings::TAB_METRONOME}
                }
            }
            // Only one screen at a time: leaving a screen stops its sound.
            if metronome() { metronome::MetronomeScreen {} } else { tuner::TunerScreen {} }
            details { style: "margin-top: 24px;",
                summary { {strings::SCORE_TITLE} }
                score::ScoreView {}
            }
        }
    }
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
    }

    #[test]
    fn unknown_time_shows_a_dash() {
        assert_eq!(fmt_ms(None), "-");
        assert_eq!(fmt_ms(Some(12.34)), "12.3 ms");
    }
}
