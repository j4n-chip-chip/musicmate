//! Show one library score (T1.11b): MusicXML with Verovio, PDF with pdf.js,
//! photos as they are. Counts as practice while open.

use dioxus::prelude::*;
use mm_core::journal::Source;
use mm_core::library::{self, Entry, FileKind};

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
pub fn LibraryView(entry: Entry, onclose: EventHandler<()>) -> Element {
    crate::journal::use_practice(Source::Score, true);
    let mut info = use_signal(|| strings::PDF_LOADING.to_string());
    let mut music = use_signal(|| None::<String>);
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
                    Ok(xml) => match score::draw(&xml, BOX).await {
                        Ok((ms, _)) if ms >= 0.0 => {
                            music.set(Some(xml));
                            String::new()
                        }
                        Ok(_) => strings::SCORE_BAD_FILE.to_string(),
                        Err(e) => format!("{}: {e}", strings::ERROR),
                    },
                    Err(e) => e.to_string(),
                },
                FileKind::Pdf => match library::read_file(&dir, &entry) {
                    Ok(bytes) => pdf(&bytes).await,
                    Err(e) => format!("{}: {e}", strings::ERROR),
                },
                FileKind::Image => String::new(),
            };
            info.set(text);
        });
    });

    rsx! {
        document::Script { src: score::VEROVIO }
        button {
            aria_label: strings::BACK,
            style: "padding: 12px; font-size: 18px;",
            onclick: move |_| onclose(()),
            "← {strings::BACK}"
        }
        h2 { "{entry.title}" }
        if !entry.composer.is_empty() {
            p { "{entry.composer}" }
        }
        if let Some(xml) = music() {
            crate::score_play::PlayControls { xml }
        }
        if !info().is_empty() && entry.kind != FileKind::Image {
            p { role: "status", "{info}" }
        }
        if let Some(src) = image {
            img { src, alt: "{entry.title}", style: "width: 100%;" }
        }
        div {
            id: BOX,
            role: "img",
            aria_label: "{entry.title}",
            style: "background: white; width: 100%; overflow-x: auto;",
        }
        if entry.kind == FileKind::Pdf {
            p { style: "font-size: 12px; color: #555;", {strings::PDF_CREDIT} }
        }
    }
}

async fn pdf(bytes: &[u8]) -> String {
    let eval = document::eval(include_str!("pdf.js"));
    let sent = eval.send((
        PDFJS.to_string(),
        PDF_WORKER.to_string(),
        base64(bytes),
        BOX,
    ));
    match sent.map_err(|e| e.to_string()) {
        Ok(()) => match eval.join::<(i64, String)>().await {
            Ok((n, _)) if n > 0 => format!("{n} {}", strings::PAGES),
            Ok((_, why)) => format!("{} ({why})", strings::PDF_FAILED),
            Err(e) => format!("{}: {e}", strings::ERROR),
        },
        Err(e) => format!("{}: {e}", strings::ERROR),
    }
}

fn mime(file: &str) -> &'static str {
    if file.ends_with(".png") {
        "image/png"
    } else {
        "image/jpeg"
    }
}

/// Standard base64, to hand files to the web view.
fn base64(bytes: &[u8]) -> String {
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

#[cfg(test)]
mod tests {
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
