//! Emails with login codes, sent by a small Google script in the owner's
//! Gmail (`mail-script.gs`); the free host blocks normal mail ports.

use std::sync::Arc;
use std::time::Duration;

use serde_json::json;

use crate::Mailer;

/// Sends codes through the script at `url`. Whoever knows that address can
/// send codes too, so it is a secret and stays out of every error text.
///
/// ```
/// use musicmate_server::mail::script;
/// assert!(script("https://script.example.com/made-up/exec").is_ok());
/// assert!(script("not an address").is_err());
/// ```
pub fn script(url: &str) -> Result<Mailer, String> {
    let url = reqwest::Url::parse(url).map_err(|e| format!("MAIL_URL: {e}"))?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;
    Ok(Arc::new(move |to: String, code: String| {
        let request = client
            .post(url.clone())
            .header("content-type", "application/json")
            .body(json!({"to": to, "code": code}).to_string());
        Box::pin(async move {
            let hide = |e: reqwest::Error| format!("email: {}", e.without_url());
            let res = request.send().await.map_err(hide)?;
            let status = res.status();
            // Google answers 200 with an error page when the script fails.
            if res.text().await.map_err(hide)?.trim() == "sent" {
                return Ok(());
            }
            Err(format!("email not sent, the script answered {status}"))
        })
    }))
}
