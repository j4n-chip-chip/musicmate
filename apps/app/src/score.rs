//! Score screen (T0.5): draw a MusicXML fixture with Verovio, offline.

use dioxus::prelude::*;

use crate::strings;

pub(crate) const VEROVIO: Asset = asset!(
    "/assets/verovio/verovio-toolkit-wasm.js",
    AssetOptions::js().with_minify(false) // already minified; 7 MB
);

/// The three T0.5 test scores: (button text, MusicXML).
fn scores() -> [(&'static str, &'static str); 3] {
    [
        (
            strings::score_piano(),
            include_str!("../../../fixtures/musicxml/piano.musicxml"),
        ),
        (
            strings::score_violin(),
            include_str!("../../../fixtures/musicxml/string-quartet-violin1.musicxml"),
        ),
        (
            strings::score_clarinet(),
            include_str!("../../../fixtures/musicxml/clarinet-bb.musicxml"),
        ),
    ]
}

/// Draw MusicXML with Verovio into the element with id `box_id`.
/// Gives (milliseconds, Verovio version); a negative time means a bad file.
pub(crate) async fn draw(xml: &str, box_id: &str) -> Result<(f64, String), String> {
    let eval = document::eval(concat!(
        include_str!("verovio_ready.js"),
        include_str!("score.js")
    ));
    eval.send((xml, box_id)).map_err(|e| e.to_string())?;
    eval.join::<(f64, String)>()
        .await
        .map_err(|e| e.to_string())
}

/// The whole score as A4 pages (SVG), to make a PDF.
pub(crate) async fn pages(xml: &str) -> Result<Vec<String>, String> {
    let eval = document::eval(concat!(
        include_str!("verovio_ready.js"),
        include_str!("pages.js")
    ));
    eval.send((xml,)).map_err(|e| e.to_string())?;
    eval.join::<Vec<String>>().await.map_err(|e| e.to_string())
}

#[component]
pub fn ScoreView() -> Element {
    let mut info = use_signal(String::new);
    let mut version = use_signal(String::new);

    let show = move |xml: &'static str| async move {
        info.set(strings::score_loading().to_string());
        match draw(xml, "mm-score").await {
            Ok((ms, v)) if ms >= 0.0 => {
                info.set(format!("{}: {ms:.0} ms", strings::score_time()));
                version.set(v);
            }
            Ok((_, v)) => {
                info.set(strings::score_bad_file().to_string());
                version.set(v);
            }
            Err(e) => info.set(format!("{}: {e}", strings::error())),
        }
    };

    rsx! {
        document::Script { src: VEROVIO }
        h2 { {strings::score_title()} }
        div { style: "display: flex; gap: 8px; flex-wrap: wrap;",
            for (label, xml) in scores() {
                button {
                    aria_label: "{strings::score_show_label()} {label}",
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
            aria_label: strings::score_label(),
            style: "background: white; width: 100%; overflow-x: auto;",
        }
        if !version().is_empty() {
            p { style: "font-size: 12px; color: #555;",
                "{strings::verovio_credit()} {version} (LGPL-3.0)"
            }
        }
    }
}
