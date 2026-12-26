//! Scan pages (T2.4): take or choose page photos, check each one, and ask
//! for a retake when it is blurry, dark or small. Nothing is sent anywhere
//! until the player taps Scan.

use dioxus::prelude::*;
use mm_core::photo::{PhotoProblem, check};

use crate::file_picker::{FilePicker, Picked};
use crate::strings;

/// A page waiting to be scanned.
#[derive(Clone, PartialEq)]
struct Page {
    name: String,
    /// Empty when it is fine (PDFs are not checked).
    problems: Vec<PhotoProblem>,
    pdf: bool,
}

fn problem_text(p: PhotoProblem) -> &'static str {
    match p {
        PhotoProblem::Unreadable => strings::photo_unreadable(),
        PhotoProblem::TooSmall => strings::photo_small(),
        PhotoProblem::Blurry => strings::photo_blurry(),
        PhotoProblem::TooDark => strings::photo_dark(),
    }
}

#[component]
pub fn ScanPanel() -> Element {
    let mut pages = use_signal(Vec::<Page>::new);
    let mut status = use_signal(String::new);

    let add = move |files: Vec<Picked>| {
        status.set(String::new());
        for (name, bytes) in files {
            let pdf = name.to_lowercase().ends_with(".pdf");
            let problems = match bytes {
                Ok(_) if pdf => Vec::new(),
                Ok(bytes) => check(&bytes),
                Err(_) => vec![PhotoProblem::Unreadable],
            };
            // shortcut: the photo itself is not kept yet; it is read again when scanning goes online (T2.6).
            pages.write().push(Page {
                name,
                problems,
                pdf,
            });
        }
    };
    let all_good = !pages.read().is_empty() && pages.read().iter().all(|p| p.problems.is_empty());

    rsx! {
        h2 { style: "font-size: 20px;", {strings::scan_title()} }
        p { style: "font-size: 14px; color: #555;", {strings::scan_hint()} }
        FilePicker { id: "mm-pick-scan", label: strings::scan_pick(), accept: "image/*,.pdf", onpick: add }
        for (i, page) in pages.read().iter().cloned().enumerate() {
            div { style: "display: flex; gap: 8px; align-items: center; padding: 6px 0; border-bottom: 1px solid #ddd;",
                div { style: "flex: 1;",
                    div { style: "font-weight: bold;", "{strings::page()} {i + 1}: {page.name}" }
                    if page.problems.is_empty() {
                        div { style: "color: #009E73;", if page.pdf { {strings::page_pdf()} } else { {strings::page_ok()} } }
                    }
                    for p in page.problems.iter() {
                        div { role: "alert", style: "color: #b00020;", {problem_text(*p)} }
                    }
                }
                button {
                    aria_label: "{strings::retake()}: {strings::page()} {i + 1}",
                    style: "padding: 8px;",
                    onclick: move |_| { pages.write().remove(i); },
                    {strings::retake()}
                }
            }
        }
        if !pages.read().is_empty() {
            button {
                aria_label: strings::scan_button(),
                style: "padding: 14px 28px; font-size: 18px; margin-top: 8px;",
                onclick: move |_| status.set(if all_good { strings::scan_not_yet() } else { strings::scan_fix_first() }.to_string()),
                {strings::scan_button()}
            }
        }
        if !status().is_empty() { p { role: "status", "{status}" } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_problem_has_its_own_advice() {
        let all = [
            PhotoProblem::Unreadable,
            PhotoProblem::TooSmall,
            PhotoProblem::Blurry,
            PhotoProblem::TooDark,
        ];
        let mut texts: Vec<&str> = all.iter().map(|p| problem_text(*p)).collect();
        texts.sort_unstable();
        texts.dedup();
        assert_eq!(texts.len(), all.len());
    }
}
