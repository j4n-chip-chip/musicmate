//! Export panel (T2.8): save the score as a file in the Downloads folder.

use dioxus::prelude::*;
use mm_core::export::{Format, export, file_name, save, save_and_open};

use crate::{score, strings};

fn label(format: Format) -> &'static str {
    match format {
        Format::Pdf => strings::export_pdf(),
        Format::MusicXml => strings::export_musicxml(),
        Format::Mxl => strings::export_mxl(),
        Format::Midi => strings::export_midi(),
        Format::Wav => strings::export_wav(),
    }
}

async fn run(title: String, xml: String, format: Format) -> Result<String, String> {
    let pages = if format == Format::Pdf {
        score::pages(&xml).await?
    } else {
        Vec::new()
    };
    // Sound and PDF take a while: not on the screen's thread.
    tokio::task::spawn_blocking(move || {
        let bytes = export(&xml, format, &pages)?;
        save(&file_name(&title, format), format, &bytes)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

/// Save the score as MusicXML and hand it to the app for such files.
async fn open_elsewhere(title: String, xml: String) -> Result<String, String> {
    let format = Format::MusicXml;
    tokio::task::spawn_blocking(move || {
        let bytes = export(&xml, format, &[])?;
        save_and_open(&file_name(&title, format), format, &bytes)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
    .map(|(place, opened)| match opened {
        true => place,
        false => format!("{place}. {}", strings::not_opened()),
    })
}

#[component]
pub fn ExportPanel(title: String, xml: String) -> Element {
    let mut status = use_signal(String::new);
    let mut busy = use_signal(|| false);
    // `None`: open in MuseScore.
    let start = use_callback(
        move |(title, xml, format): (String, String, Option<Format>)| {
            spawn(async move {
                busy.set(true);
                status.set(strings::exporting().to_string());
                let done = match format {
                    Some(format) => run(title, xml, format).await,
                    None => open_elsewhere(title, xml).await,
                };
                status.set(match done {
                    Ok(place) => format!("{}: {place}", strings::exported()),
                    Err(e) => format!("{}: {e}", strings::error()),
                });
                busy.set(false);
            });
        },
    );
    rsx! {
        details { style: "margin: 8px 0;",
            summary { {strings::export()} }
            div { style: "display: flex; gap: 8px; flex-wrap: wrap; margin: 8px 0;",
                for format in Format::ALL {
                    button {
                        aria_label: "{strings::export_label()} {label(format)}",
                        style: "padding: 12px; font-size: 16px;",
                        disabled: busy(),
                        onclick: {
                            let (title, xml) = (title.clone(), xml.clone());
                            move |_| start.call((title.clone(), xml.clone(), Some(format)))
                        },
                        {label(format)}
                    }
                }
                button {
                    aria_label: strings::open_musescore(),
                    style: "padding: 12px; font-size: 16px;",
                    disabled: busy(),
                    onclick: move |_| start.call((title.clone(), xml.clone(), None)),
                    {strings::open_musescore()}
                }
            }
            if !status().is_empty() {
                p { role: "status", "{status}" }
            }
        }
    }
}
