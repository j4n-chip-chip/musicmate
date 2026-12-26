//! Talking to the server: signing in with a code sent by email, and out.

use dioxus::prelude::*;
use serde_json::{Value, json};

use crate::strings;

/// The server's address. Set `MUSICMATE_SERVER` when building to try another.
pub const SERVER: &str = match option_env!("MUSICMATE_SERVER") {
    Some(url) => url,
    None => "https://musicmate-server.onrender.com",
};

/// Who is signed in: the secret the server knows this device by.
static TOKEN: GlobalSignal<Option<String>> = Signal::global(mm_core::load_session);

/// Whether someone is signed in on this device.
pub fn signed_in() -> bool {
    TOKEN.read().is_some()
}

/// `false` if the session could not be saved (it then ends with the app).
fn set_token(token: Option<String>) -> bool {
    let saved = mm_core::save_session(token.as_deref());
    *TOKEN.write() = token;
    saved
}

/// What the user reads when the server says no.
fn problem(status: u16) -> &'static str {
    match status {
        0 => strings::no_server(),
        401 => strings::sign_in_again(),
        413 => strings::too_big_to_share(),
        429 => strings::too_many_tries(),
        503 => strings::sign_in_off(),
        _ => strings::server_problem(),
    }
}

/// Ask the server; its answer, or what to tell the user.
pub async fn call(method: &str, path: &str, body: Option<Value>) -> Result<Value, &'static str> {
    let token = TOKEN.peek().clone();
    let eval = document::eval(include_str!("api.js"));
    let sent = eval.send((method, format!("{SERVER}{path}"), &token, body));
    let (status, answer) = match sent {
        Ok(()) => eval.join::<(u16, Value)>().await.unwrap_or_default(),
        Err(_) => Default::default(),
    };
    if (200..300).contains(&status) {
        return Ok(answer);
    }
    if status == 401 && token.is_some() {
        set_token(None); // the session is over
    }
    Err(problem(status))
}

/// Signs in with an email address and the code sent to it; when signed in, the
/// way out.
#[component]
pub fn AccountPanel() -> Element {
    let mut email = use_signal(String::new);
    let mut code = use_signal(String::new);
    let mut code_sent = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut status = use_signal(|| "");
    let send_code = move |_| async move {
        busy.set(true);
        status.set(strings::asking_server());
        let body = json!({"email": email().trim(), "teacher": false});
        match call("POST", "/auth/email", Some(body)).await {
            Ok(_) => {
                code_sent.set(true);
                status.set(strings::code_sent());
            }
            Err(e) => status.set(e),
        }
        busy.set(false);
    };
    let sign_in = move |_| async move {
        busy.set(true);
        status.set(strings::asking_server());
        let answer = call("POST", "/auth/verify", Some(json!({"code": code().trim()}))).await;
        match answer.map(|a| a["token"].as_str().map(String::from)) {
            Ok(Some(token)) => {
                code_sent.set(false);
                let saved = set_token(Some(token));
                status.set(if saved { "" } else { strings::not_remembered() });
            }
            Ok(None) => status.set(strings::server_problem()),
            Err(e) if e == strings::sign_in_again() => status.set(strings::wrong_code()),
            Err(e) => status.set(e),
        }
        busy.set(false);
    };
    let sign_out = move |_| async move {
        busy.set(true);
        status.set(strings::asking_server());
        // Signed out here even when the server can't be reached.
        let told = call("DELETE", "/auth/session", None).await;
        set_token(None);
        status.set(if told.is_ok() {
            ""
        } else {
            strings::signed_out_here()
        });
        busy.set(false);
    };
    rsx! {
        if signed_in() {
            p { {strings::signed_in()} }
            button { style: BUTTON, disabled: busy(), onclick: sign_out, {strings::sign_out()} }
        } else {
            p { {strings::sign_in_hint()} }
            // No `value`: Dioxus drops letters typed fast.
            input {
                r#type: "email",
                autocomplete: "email",
                aria_label: strings::your_email(),
                placeholder: strings::your_email(),
                style: INPUT,
                oninput: move |e| email.set(e.value()),
            }
            button {
                style: BUTTON,
                disabled: busy() || !email().contains('@'),
                onclick: send_code,
                {strings::send_code()}
            }
            if code_sent() {
                input {
                    autocomplete: "one-time-code",
                    autocapitalize: "none",
                    aria_label: strings::your_code(),
                    placeholder: strings::your_code(),
                    style: INPUT,
                    oninput: move |e| code.set(e.value()),
                }
                button {
                    style: BUTTON,
                    disabled: busy() || code().trim().is_empty(),
                    onclick: sign_in,
                    {strings::sign_in()}
                }
            }
        }
        if !status().is_empty() {
            p { role: "status", "{status}" }
        }
    }
}

pub const BUTTON: &str = "padding: 12px; font-size: 16px;";
pub const INPUT: &str = "display: block; width: 100%; box-sizing: border-box; padding: 10px; margin: 8px 0; font-size: 16px;";
