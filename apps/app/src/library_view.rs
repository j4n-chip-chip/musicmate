//! Show one library score (T1.11b): MusicXML with Verovio, PDF with pdf.js,
//! photos as they are, recordings with the slow-down player. Counts as practice while open.

use dioxus::prelude::*;
use mm_core::journal::Source;
use mm_core::library::{self, Entry, FileKind};

use crate::page_view::{PageView, Pages};
use crate::{score, strings};

// ES modules, named .js so the web view serves them as JavaScript; already minified.
const PDFJS: Asset = asset!(
    "/assets/pdfjs/pdf.min.js",
    AssetOptions::js().with_minify(false)
);
const PDF_WORKER: Asset = asset!(
    "/assets/pdfjs/pdf.worker.min.js",
    AssetOptions::js().with_minify(false)
);
const BOX: &str = "mm-library-view";

#[component]
pub fn LibraryView(entry: Entry, photos: Vec<Entry>, onclose: EventHandler<()>) -> Element {
    crate::journal::use_practice(Source::Score, true);
    let mut info = use_signal(|| strings::pdf_loading().to_string());
    let mut music = use_signal(|| None::<String>);
    let mut file = use_signal(Vec::<u8>::new); // the PDF
    let mut full = use_signal(|| false);
    let dir = mm_core::data_dir().unwrap_or_default();
    let image = (entry.kind == FileKind::Image)
        .then(|| library::read_file(&dir, &entry).ok())
        .flatten()
        .map(|b| format!("data:{};base64,{}", mime(&entry.file), base64(&b)));

    let shown = entry.clone();
    use_effect(move || {
        let (entry, dir) = (shown.clone(), dir.clone());
        spawn(async move {
            let text = match entry.kind {
                FileKind::MusicXml | FileKind::Mxl => match library::musicxml_text(&dir, &entry) {
                    Ok(xml) => {
                        music.set(Some(xml)); // the review view draws it
                        String::new()
                    }
                    Err(e) => e.to_string(),
                },
                FileKind::Pdf => match library::read_file(&dir, &entry) {
                    Ok(bytes) => {
                        let text = match pdf(&bytes, BOX).await {
                            Ok(n) => format!("{n} {}", strings::pages()),
                            Err(e) => e,
                        };
                        file.set(bytes);
                        text
                    }
                    Err(e) => format!("{}: {e}", strings::error()),
                },
                FileKind::Image | FileKind::Audio => String::new(),
            };
            info.set(text);
        });
    });

    rsx! {
        document::Script { src: score::VEROVIO }
        button {
            aria_label: strings::back(),
            style: "padding: 12px; font-size: 18px;",
            onclick: move |_| onclose(()),
            "← {strings::back()}"
        }
        h2 { "{entry.title}" }
        if !entry.composer.is_empty() {
            p { "{entry.composer}" }
        }
        if !info().is_empty() && !matches!(entry.kind, FileKind::Image | FileKind::Audio) {
            p { role: "status", "{info}" }
        }
        if let Some(src) = image {
            img { src, alt: "{entry.title}", style: "width: 100%;" }
        }
        if let Some(first) = music() {
            crate::review::ReviewView {
                entry: entry.clone(),
                first,
                music,
                photos,
            }
        }
        if entry.kind == FileKind::Audio {
            crate::recording::RecordingPlayer { entry: entry.clone() }
        }
        if entry.kind == FileKind::Pdf {
            if !file.read().is_empty() {
                button {
                    style: "padding: 12px; font-size: 16px; margin-bottom: 8px;",
                    onclick: move |_| full.set(true),
                    {strings::pages_open()}
                }
            }
            if full() {
                PageView { what: Pages::Pdf(file()), onclose: move |()| full.set(false) }
            }
            div {
                id: BOX,
                role: "img",
                aria_label: "{entry.title}",
                style: "background: white; width: 100%; overflow-x: auto;",
            }
            p { style: "font-size: 12px; color: #555;", {strings::pdf_credit()} }
        }
    }
}

/// Draw every page of a PDF into a box; gives the number of pages.
pub(crate) async fn pdf(bytes: &[u8], box_id: &str) -> Result<usize, String> {
    let eval = document::eval(include_str!("pdf.js"));
    let sent = eval.send((
        PDFJS.to_string(),
        PDF_WORKER.to_string(),
        base64(bytes),
        box_id,
    ));
    match sent.map_err(|e| e.to_string()) {
        Ok(()) => match eval.join::<(i64, String)>().await {
            Ok((n, _)) if n > 0 => Ok(n as usize),
            Ok((_, why)) => Err(format!("{} ({why})", strings::pdf_failed())),
            Err(e) => Err(format!("{}: {e}", strings::error())),
        },
        Err(e) => Err(format!("{}: {e}", strings::error())),
    }
}

pub(crate) fn mime(file: &str) -> &'static str {
    if file.ends_with(".png") {
        "image/png"
    } else {
        "image/jpeg"
    }
}

/// Standard base64, to hand files to the web view.
pub(crate) fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(ABC[((n >> (18 - 6 * i)) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Bytes from standard base64; `None` if it is not that.
pub(crate) fn from_base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut bits, mut have) = (0_u32, 0);
    for c in text.trim_end_matches('=').bytes() {
        let six = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = (bits << 6) | u32::from(six);
        have += 6;
        if have >= 8 {
            have -= 8;
            out.push((bits >> have) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64_comes_back_the_same() {
        for n in 0..70 {
            let bytes: Vec<u8> = (0..n).map(|i| (i * 37 + 200) as u8).collect();
            assert_eq!(super::from_base64(&super::base64(&bytes)), Some(bytes));
        }
        assert_eq!(super::from_base64("a b"), None);
    }

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(super::base64(b""), "");
        assert_eq!(super::base64(b"f"), "Zg==");
        assert_eq!(super::base64(b"fo"), "Zm8=");
        assert_eq!(super::base64(b"foo"), "Zm9v");
        assert_eq!(super::base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(super::base64(&[0xFF, 0xD8, 0xFF]), "/9j/");
    }
}
