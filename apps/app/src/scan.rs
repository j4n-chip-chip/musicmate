//! Scan pages (T2.4): take or choose page photos, check each one, and ask
//! for a retake when it is blurry, dark or small. Nothing is sent anywhere
//! until the player taps Scan.

use dioxus::prelude::*;
use mm_core::photo::{PhotoProblem, check};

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
        PhotoProblem::Unreadable => strings::PHOTO_UNREADABLE,
        PhotoProblem::TooSmall => strings::PHOTO_SMALL,
        PhotoProblem::Blurry => strings::PHOTO_BLURRY,
        PhotoProblem::TooDark => strings::PHOTO_DARK,
    }
}

#[component]
pub fn ScanPanel() -> Element {
    let mut pages = use_signal(Vec::<Page>::new);
    let mut busy = use_signal(|| false);
    let mut status = use_signal(String::new);

    let add = move |evt: FormEvent| async move {
        busy.set(true);
        status.set(String::new());
        for file in evt.files() {
            let name = file.name();
            let pdf = name.to_lowercase().ends_with(".pdf");
            let problems = match file.read_bytes().await {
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
        busy.set(false);
    };
    let all_good = !pages.read().is_empty() && pages.read().iter().all(|p| p.problems.is_empty());

    rsx! {
        h2 { style: "font-size: 20px;", {strings::SCAN_TITLE} }
        p { style: "font-size: 14px; color: #555;", {strings::SCAN_HINT} }
        label { style: "display: block; margin: 8px 0;",
            "{strings::SCAN_PICK}"
            input {
                r#type: "file",
                multiple: true,
                accept: "image/*,.pdf",
                capture: "environment",
                style: "display: block; font-size: 16px; margin-top: 4px;",
                onchange: add,
            }
        }
        if busy() { p { role: "status", {strings::CHECKING} } }
        for (i, page) in pages.read().iter().cloned().enumerate() {
            div { style: "display: flex; gap: 8px; align-items: center; padding: 6px 0; border-bottom: 1px solid #ddd;",
                div { style: "flex: 1;",
                    div { style: "font-weight: bold;", "{strings::PAGE} {i + 1}: {page.name}" }
                    if page.problems.is_empty() {
                        div { style: "color: #009E73;", if page.pdf { {strings::PAGE_PDF} } else { {strings::PAGE_OK} } }
                    }
                    for p in page.problems.iter() {
                        div { role: "alert", style: "color: #b00020;", {problem_text(*p)} }
                    }
                }
                button {
                    aria_label: "{strings::RETAKE}: {strings::PAGE} {i + 1}",
                    style: "padding: 8px;",
                    onclick: move |_| { pages.write().remove(i); },
                    {strings::RETAKE}
                }
            }
        }
        if !pages.read().is_empty() {
            button {
                aria_label: strings::SCAN_BUTTON,
                style: "padding: 14px 28px; font-size: 18px; margin-top: 8px;",
                onclick: move |_| status.set(if all_good { strings::SCAN_NOT_YET } else { strings::SCAN_FIX_FIRST }.to_string()),
                {strings::SCAN_BUTTON}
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
