//! The Share panel (T2.9): a private link to a score, and taking links back.

use dioxus::prelude::*;
use serde_json::{Value, json};

use crate::account::{AccountPanel, BUTTON, INPUT, SERVER, call, signed_in};
use crate::strings;

/// The (id, title) of every link in the server's list.
fn links(answer: &Value) -> Vec<(String, String)> {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let all = answer.as_array().map(Vec::as_slice).unwrap_or_default();
    all.iter()
        .map(|l| (text(&l["id"]), text(&l["title"])))
        .collect()
}

#[component]
pub fn SharePanel(xml: String) -> Element {
    let mut rights = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut status = use_signal(|| "");
    let mut link = use_signal(String::new);
    let mut mine = use_signal(|| None::<Vec<(String, String)>>);
    // Signing in answers "please sign in again".
    use_effect(move || {
        if signed_in() {
            status.set("");
        }
    });
    let make = move |_| {
        let xml = xml.clone();
        async move {
            busy.set(true);
            link.set(String::new());
            status.set(strings::asking_server());
            let body = json!({"musicxml": xml, "have_rights": rights()});
            match call("POST", "/shares", Some(body)).await {
                Ok(a) => {
                    link.set(format!(
                        "{SERVER}{}",
                        a["path"].as_str().unwrap_or_default()
                    ));
                    status.set(strings::link_ready());
                    mine.set(None);
                }
                Err(e) => status.set(e),
            }
            busy.set(false);
        }
    };
    let show = move |_| async move {
        busy.set(true);
        status.set(strings::asking_server());
        match call("GET", "/shares", None).await {
            Ok(a) => {
                mine.set(Some(links(&a)));
                status.set("");
            }
            Err(e) => status.set(e),
        }
        busy.set(false);
    };
    let remove = use_callback(move |id: String| {
        spawn(async move {
            busy.set(true);
            status.set(strings::asking_server());
            match call("DELETE", &format!("/shares/{id}"), None).await {
                Ok(_) => {
                    if let Some(all) = mine.write().as_mut() {
                        all.retain(|(i, _)| *i != id);
                    }
                    // It may be the link just made.
                    link.set(String::new());
                    status.set(strings::link_removed());
                }
                Err(e) => status.set(e),
            }
            busy.set(false);
        });
    });
    let copy = move |_| async move {
        // `navigator.clipboard` is missing in Android's web view here.
        let done = document::eval(
            "document.getElementById('share-link').select(); return document.execCommand('copy');",
        );
        let copied = done.join::<bool>().await.unwrap_or(false);
        status.set(if copied {
            strings::copied()
        } else {
            strings::copy_by_hand()
        });
    };
    rsx! {
        details { style: "margin: 8px 0;",
            summary { {strings::share()} }
            if !signed_in() {
                AccountPanel {}
            } else {
                p { {strings::share_hint()} }
                label { style: "display: block; margin: 8px 0;",
                    input {
                        r#type: "checkbox",
                        checked: rights(),
                        onchange: move |e| rights.set(e.checked()),
                    }
                    " {strings::have_rights()}"
                }
                button { style: BUTTON, disabled: busy() || !rights(), onclick: make, {strings::make_link()} }
                " "
                button { style: BUTTON, disabled: busy(), onclick: show, {strings::my_links()} }
                if !link().is_empty() {
                    input {
                        id: "share-link",
                        aria_label: strings::link(),
                        readonly: true,
                        value: "{link}",
                        style: INPUT,
                    }
                    button { style: BUTTON, onclick: copy, {strings::copy_link()} }
                }
                if let Some(all) = mine() {
                    if all.is_empty() {
                        p { {strings::no_links()} }
                    }
                    for (id , title) in all {
                        div { key: "{id}", style: "display: flex; gap: 8px; align-items: center; margin: 8px 0;",
                            span { style: "flex: 1;", "{title}" }
                            button {
                                aria_label: "{strings::remove_link()}: {title}",
                                style: BUTTON,
                                disabled: busy(),
                                onclick: move |_| remove.call(id.clone()),
                                {strings::remove_link()}
                            }
                        }
                    }
                }
            }
            if !status().is_empty() {
                p { role: "status", "{status}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_servers_list_is_read() {
        let one = links(&json!([{"id": "a1", "title": "Ode"}]));
        assert_eq!(one, [("a1".to_string(), "Ode".to_string())]);
        assert!(links(&Value::Null).is_empty());
    }
}
