//! Emails with login codes, sent through Brevo's web API (the free host
//! blocks normal mail ports).

use std::sync::Arc;
use std::time::Duration;

use serde_json::json;

use crate::Mailer;
use crate::auth::EMAIL_CODE_MINUTES;

/// Brevo's address for sending one email.
pub const BREVO: &str = "https://api.brevo.com/v3/smtp/email";

/// Sends codes through Brevo at `url` ([`BREVO`]) from the address `from`,
/// which must be confirmed there.
///
/// ```
/// use musicmate_server::mail::{BREVO, brevo};
/// assert!(brevo(BREVO, "fake-key", "me@example.com").is_ok());
/// ```
pub fn brevo(url: &str, key: &str, from: &str) -> Result<Mailer, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let (url, key, from) = (url.to_string(), key.to_string(), from.to_string());
    Ok(Arc::new(move |to: String, code: String| {
        let text = format!(
            "Your MusicMate code is {code}. It works for {EMAIL_CODE_MINUTES} minutes. \
             If you did not ask for it, ignore this email."
        );
        let request = client
            .post(&url)
            .header("api-key", &key)
            .header("content-type", "application/json")
            .body(
                json!({
                    "sender": {"name": "MusicMate", "email": from},
                    "to": [{"email": to}],
                    "subject": "Your MusicMate code",
                    "htmlContent": format!("<p>{text}</p>"),
                    "textContent": text,
                })
                .to_string(),
            );
        Box::pin(async move {
            let res = request.send().await.map_err(|e| format!("email: {e}"))?;
            if res.status().is_success() {
                return Ok(());
            }
            let status = res.status();
            let why = res.text().await.unwrap_or_default();
            let why: String = why.chars().take(200).collect();
            Err(format!("email not sent ({status}): {why}"))
        })
    }))
}
