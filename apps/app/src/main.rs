//! MusicMate app: tuner (T1.5), metronome (T1.7) and drone (T1.8), journal (T1.10), library (T1.11), Theory Quest (T1.13), plus the sheet-music test from T0.5.
#![forbid(unsafe_code)]

mod account;
mod dictionary;
mod drone;
mod edit_tools;
mod export;
mod file_picker;
mod fingering;
mod journal;
mod library;
mod library_parts;
mod library_view;
mod listen;
mod metronome;
mod metronome_parts;
mod page_view;
mod play_check;
mod quest;
mod quest_games;
mod quest_later;
mod recording;
mod review;
mod scan;
mod score;
mod score_play;
mod settings;
mod share;
mod sight;
mod strings;
mod tapping;
mod transpose;
mod tuner;
mod tuner_settings;
mod tuner_views;
mod versions;

use dioxus::prelude::*;
use mm_core::{AudioError, Health};

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let mut screen = use_signal(|| 0usize);
    let display = use_signal(mm_core::load_display_settings);
    let language = display().language;
    strings::set_language(language);
    let tabs = [
        strings::tab_tuner(),
        strings::tab_metronome(),
        strings::tab_drone(),
        strings::tab_journal(),
        strings::tab_library(),
        strings::tab_quest(),
    ];
    rsx! {
        div {
        lang: if language == mm_core::Language::Filipino { "fil" } else { "en" },
        style: settings::app_style(display()),
        style { "body {{ margin: 0; }}" }
        if display().dark { style { {settings::DARK_IMAGES} } }
        main { style: "font-family: sans-serif; padding: 16px; max-width: 520px; margin: auto;",
            nav { aria_label: strings::tabs_label(), style: "display: flex; gap: 6px;",
                for (i, name) in tabs.into_iter().enumerate() {
                    button {
                        aria_label: name,
                        aria_pressed: screen() == i,
                        // Both styles set the same properties: the webview keeps old ones otherwise.
                        style: if screen() == i { "flex: 1; padding: 12px 2px; font-size: 13px; font-weight: bold; border: 3px solid #333;" } else { "flex: 1; padding: 12px 2px; font-size: 13px; font-weight: normal; border: 1px solid #999;" },
                        onclick: move |_| screen.set(i),
                        {name}
                    }
                }
            }
            // A new key draws everything again in the new language.
            for key in [language == mm_core::Language::Filipino] {
                div { key: "{key}",
                    // Only one screen at a time: leaving a screen stops its sound.
                    match screen() {
                        1 => rsx! { metronome::MetronomeScreen {} },
                        2 => rsx! { drone::DroneScreen {} },
                        3 => rsx! { journal::JournalScreen {} },
                        4 => rsx! { library::LibraryScreen {} },
                        5 => rsx! { quest::QuestScreen {} },
                        _ => rsx! { tuner::TunerScreen {} },
                    }
                    details { style: "margin-top: 24px;",
                        summary { {strings::score_title()} }
                        score::ScoreView {}
                    }
                }
            }
            details { style: "margin-top: 12px;",
                summary { {strings::settings_about()} }
                settings::SettingsPanel { display }
            }
        }
        }
    }
}

/// A clear message for each way audio can stop.
fn health_text(health: Health) -> Option<&'static str> {
    match health {
        Health::Ok => None,
        Health::DeviceChanged => Some(strings::device_changed()),
        Health::DeviceLost => Some(strings::device_lost()),
        Health::PermissionDenied => Some(strings::mic_denied()),
        Health::Failed => Some(strings::stopped()),
    }
}

fn error_text(e: &AudioError) -> String {
    match e {
        AudioError::PermissionDenied => strings::mic_denied().to_string(),
        AudioError::NoDevice(_) => strings::no_device().to_string(),
        other => format!("{}: {other}", strings::error()),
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
            strings::mic_denied()
        );
        assert_eq!(
            error_text(&AudioError::NoDevice("input")),
            strings::no_device()
        );
    }

    #[test]
    fn unknown_time_shows_a_dash() {
        assert_eq!(fmt_ms(None), "-");
        assert_eq!(fmt_ms(Some(12.34)), "12.3 ms");
    }
}
