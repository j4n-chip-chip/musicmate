//! Settings for every screen and the About section (T1.14).

use dioxus::prelude::*;
use mm_core::{DisplaySettings, TEXT_SIZES};

use crate::strings;
use crate::tuner_settings::Choice;

/// Licences of everything the app is built from (`cargo xtask credits`).
const CREDITS: &str = include_str!("credits.txt");

/// The style for the whole app: text size and, in dark mode, inverted
/// colours (photos, PDF pages and drawn scores are turned back).
pub fn app_style(d: DisplaySettings) -> String {
    let dark = if d.dark {
        "filter: invert(1) hue-rotate(180deg);"
    } else {
        "filter: none;"
    };
    format!(
        "zoom: {}%; background: white; color: black; min-height: 100vh; {dark}",
        d.text_percent
    )
}

/// Images keep their real colours in dark mode.
pub const DARK_IMAGES: &str = "img, canvas { filter: invert(1) hue-rotate(180deg); }";

#[component]
pub fn SettingsPanel(display: Signal<DisplaySettings>) -> Element {
    let d = display();
    let names = [
        strings::TEXT_NORMAL,
        strings::TEXT_LARGE,
        strings::TEXT_LARGEST,
    ];
    let mut set = move |new: DisplaySettings| {
        display.set(new);
        // shortcut: a failed save only means the choice is not remembered next time.
        let _ = mm_core::save_display_settings(&new);
    };
    rsx! {
        Choice {
            label: strings::TEXT_SIZE,
            options: TEXT_SIZES.iter().zip(names).map(|(&p, n)| (n, p == d.text_percent)).collect(),
            onpick: move |i: usize| set(DisplaySettings { text_percent: TEXT_SIZES.get(i).copied().unwrap_or(100), ..d }),
        }
        Choice {
            label: strings::COLOURS,
            options: vec![(strings::LIGHT, !d.dark), (strings::DARK, d.dark)],
            onpick: move |i: usize| set(DisplaySettings { dark: i == 1, ..d }),
        }
        h2 { style: "font-size: 18px;", {strings::ABOUT} }
        p { "{strings::VERSION} {env!(\"CARGO_PKG_VERSION\")}" }
        p { {strings::CREDITS} }
        p { {strings::PDF_CREDIT} }
        pre { style: "white-space: pre-wrap; font-size: 12px; max-height: 300px; overflow-y: auto; border: 1px solid #999; padding: 6px;",
            {CREDITS}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credits_name_the_parts_that_are_not_crates() {
        assert!(CREDITS.contains("Verovio") && CREDITS.contains("pdf.js"));
        assert!(CREDITS.lines().count() > 10);
    }

    #[test]
    fn style_follows_the_settings() {
        let s = app_style(DisplaySettings {
            text_percent: 150,
            dark: true,
        });
        assert!(s.contains("zoom: 150%") && s.contains("invert(1)"));
        assert!(app_style(DisplaySettings::default()).contains("filter: none"));
    }
}
