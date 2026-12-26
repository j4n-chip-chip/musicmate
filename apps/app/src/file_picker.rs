//! The button to choose files, on every device (see `file_picker.js`).

use dioxus::prelude::*;

use crate::library_view::from_base64;
use crate::strings;

/// A chosen file: its name, and its bytes or why it could not be read.
pub type Picked = (String, Result<Vec<u8>, String>);

/// `id` must be different for every picker on the screen. A file longer than
/// the library takes is cut just after the limit, so the library refuses it.
#[component]
pub fn FilePicker(
    id: &'static str,
    label: &'static str,
    #[props(default)] accept: &'static str,
    onpick: EventHandler<Vec<Picked>>,
) -> Element {
    let mut busy = use_signal(|| false);
    let mut status = use_signal(String::new);
    use_effect(move || {
        spawn(async move {
            let mut eval = document::eval(include_str!("file_picker.js"));
            if let Err(e) = eval.send((id, mm_core::library::MAX_BYTES + 1)) {
                return status.set(format!("{}: {e}", strings::error()));
            }
            let mut files: Vec<Picked> = Vec::new();
            let mut bytes: Result<Vec<u8>, String> = Ok(Vec::new());
            loop {
                let (what, name, text) = match eval.recv::<(String, String, String)>().await {
                    Ok(message) => message,
                    Err(e) => {
                        busy.set(false);
                        return status.set(format!("{}: {e}", strings::error()));
                    }
                };
                match what.as_str() {
                    "start" => busy.set(true),
                    "part" => match (from_base64(&text), bytes.as_mut()) {
                        (Some(part), Ok(all)) => all.extend(part),
                        (None, _) => bytes = Err(strings::error().to_string()),
                        (_, Err(_)) => {}
                    },
                    "end" => {
                        let read = std::mem::replace(&mut bytes, Ok(Vec::new()));
                        files.push((name, if text.is_empty() { read } else { Err(text) }));
                    }
                    _ => {
                        busy.set(false);
                        onpick(std::mem::take(&mut files));
                    }
                }
            }
        });
    });
    rsx! {
        label { style: "display: block; margin: 8px 0;",
            "{label}"
            input {
                id,
                r#type: "file",
                multiple: true,
                accept: if !accept.is_empty() { accept },
                style: "display: block; font-size: 16px; margin-top: 4px;",
            }
        }
        if busy() { p { role: "status", {strings::pick_reading()} } }
        if !status().is_empty() { p { role: "alert", "{status}" } }
    }
}
