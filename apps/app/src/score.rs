//! Score screen (T0.5): draw a MusicXML fixture with Verovio, offline.

use dioxus::prelude::*;

use crate::strings;

const VEROVIO: Asset = asset!(
    "/assets/verovio/verovio-toolkit-wasm.js",
    AssetOptions::js().with_minify(false) // already minified; 7 MB
);

/// The three T0.5 test scores: (button text, MusicXML).
const SCORES: [(&str, &str); 3] = [
    (
        strings::SCORE_PIANO,
        include_str!("../../../fixtures/musicxml/piano.musicxml"),
    ),
    (
        strings::SCORE_VIOLIN,
        include_str!("../../../fixtures/musicxml/string-quartet-violin1.musicxml"),
    ),
    (
        strings::SCORE_CLARINET,
        include_str!("../../../fixtures/musicxml/clarinet-bb.musicxml"),
    ),
];

#[component]
pub fn ScoreView() -> Element {
    let mut info = use_signal(String::new);
    let mut version = use_signal(String::new);

    let show = move |xml: &'static str| async move {
        info.set(strings::SCORE_LOADING.to_string());
        let eval = document::eval(include_str!("score.js"));
        let result = match eval.send(xml) {
            Ok(()) => eval
                .join::<(f64, String)>()
                .await
                .map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
        };
        match result {
            Ok((ms, v)) if ms >= 0.0 => {
                info.set(format!("{}: {ms:.0} ms", strings::SCORE_TIME));
                version.set(v);
            }
            Ok((_, v)) => {
                info.set(strings::SCORE_BAD_FILE.to_string());
                version.set(v);
            }
            Err(e) => info.set(format!("{}: {e}", strings::ERROR)),
        }
    };

    rsx! {
        document::Script { src: VEROVIO }
        h2 { {strings::SCORE_TITLE} }
        div { style: "display: flex; gap: 8px; flex-wrap: wrap;",
            for (label, xml) in SCORES {
                button {
                    aria_label: "{strings::SCORE_SHOW_LABEL} {label}",
                    style: "font-size: 18px; padding: 12px; flex: 1;",
                    onclick: move |_| show(xml),
                    {label}
                }
            }
        }
        p { "{info}" }
        div {
            id: "mm-score",
            role: "img",
            aria_label: strings::SCORE_LABEL,
            style: "background: white; width: 100%; overflow-x: auto;",
        }
        if !version().is_empty() {
            p { style: "font-size: 12px; color: #555;",
                "{strings::VEROVIO_CREDIT} {version} (LGPL-3.0)"
            }
        }
    }
}
