//! The recognizer door (T2.3): sheet-music pictures in, MusicXML out, with the
//! bars that don't add up flagged. Scanners (Audiveris, oemer, a paid partner)
//! run as separate programs behind one small HTTP protocol, so the AGPL
//! scanner stays apart from our code and swapping scanners is a URL change.
//!
//! Worker protocol: `POST {url}/recognize` with one page (PNG, JPEG or PDF)
//! as the body; the answer is that page as MusicXML text or `.mxl` bytes.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use axum::body::Bytes;
use mm_score::{BarProblem, Score, bar_problems};
use serde_json::{Value, json};

/// A page read by a scanner.
#[derive(Debug, Clone, PartialEq)]
pub struct RecognizedPage {
    /// The page as MusicXML.
    pub musicxml: String,
    /// Bars to check by hand.
    pub flagged: Vec<BarProblem>,
}

impl RecognizedPage {
    /// Read a scanner's answer (MusicXML text or `.mxl` zip) and check its bars.
    pub fn from_answer(bytes: &[u8]) -> Result<RecognizedPage, String> {
        let score = if bytes.starts_with(b"PK") {
            Score::from_mxl(bytes)
        } else {
            Score::from_musicxml(&String::from_utf8_lossy(bytes))
        }
        .map_err(|e| format!("the scanner's answer is not a score: {e}"))?;
        Ok(RecognizedPage {
            flagged: bar_problems(&score),
            musicxml: score.to_musicxml(),
        })
    }

    /// As stored in the job result.
    pub fn to_json(&self) -> Value {
        let bars: Vec<Value> = self
            .flagged
            .iter()
            .map(|b| {
                json!({
                    "part": b.part,
                    "measure": b.measure,
                    "voice": b.voice,
                    "found": format!("{}/{}", b.found.num, b.found.den),
                    "expected": format!("{}/{}", b.expected.num, b.expected.den),
                })
            })
            .collect();
        json!({ "musicxml": self.musicxml, "flagged_bars": bars })
    }
}

/// What the result of one page is.
pub type PageResult<'a> = Pin<Box<dyn Future<Output = Result<RecognizedPage, String>> + Send + 'a>>;

/// Something that reads a page of sheet music.
pub trait Recognizer: Send + Sync {
    /// Read one page.
    fn recognize(&self, page: Bytes) -> PageResult<'_>;
}

/// A scanner worker reached over HTTP.
pub struct HttpWorker {
    url: String,
    client: reqwest::Client,
}

impl HttpWorker {
    /// The worker at `url` (like `http://audiveris:8000`).
    pub fn new(url: &str, timeout: Duration) -> Result<HttpWorker, String> {
        let client = reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .map_err(|e| e.to_string())?;
        Ok(HttpWorker {
            url: url.trim_end_matches('/').to_string(),
            client,
        })
    }
}

impl Recognizer for HttpWorker {
    fn recognize(&self, page: Bytes) -> PageResult<'_> {
        Box::pin(async move {
            let res = self
                .client
                .post(format!("{}/recognize", self.url))
                .body(page)
                .send()
                .await
                .map_err(|e| format!("scanner not reachable: {e}"))?;
            if !res.status().is_success() {
                let status = res.status();
                let text = res.text().await.unwrap_or_default();
                return Err(format!(
                    "scanner could not read the page ({status}): {}",
                    text.chars().take(200).collect::<String>()
                ));
            }
            let bytes = res.bytes().await.map_err(|e| e.to_string())?;
            RecognizedPage::from_answer(&bytes)
        })
    }
}

/// Run an `omr` job: read each uploaded page (`input.uploads`, ids) from the
/// store and give `{"pages": [{musicxml, flagged_bars}, …]}` in order.
// shortcut: MusicXML is kept inside the job result; move it to the object store if results get large.
pub async fn run_omr(
    store: &dyn object_store::ObjectStore,
    scanner: &dyn Recognizer,
    input: &Value,
) -> Result<Value, String> {
    use object_store::ObjectStoreExt;
    let ids = upload_ids(input).ok_or("the job names no pages")?;
    let mut pages = Vec::new();
    for id in ids {
        let path = object_store::path::Path::from(format!("uploads/{id}"));
        let bytes = store
            .get(&path)
            .await
            .map_err(|e| format!("page {id} not found: {e}"))?
            .bytes()
            .await
            .map_err(|e| e.to_string())?;
        pages.push(scanner.recognize(bytes).await?.to_json());
    }
    Ok(json!({ "pages": pages }))
}

/// The upload ids of an `omr` job's input (`{"uploads": [id, …]}`), if all are ids.
pub fn upload_ids(input: &Value) -> Option<Vec<uuid::Uuid>> {
    let ids: Option<Vec<_>> = input["uploads"]
        .as_array()?
        .iter()
        .map(|v| v.as_str().and_then(|s| s.parse().ok()))
        .collect();
    ids.filter(|v| !v.is_empty() && v.len() <= 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_are_read_and_short_bars_flagged() {
        let xml = r#"<score-partwise><part-list><score-part id="P1"/></part-list>
          <part id="P1"><measure number="1"><attributes><divisions>1</divisions>
          <time><beats>2</beats><beat-type>4</beat-type></time></attributes>
          <note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration></note></measure>
          <measure number="2"><note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration></note></measure>
          </part></score-partwise>"#;
        let page = RecognizedPage::from_answer(xml.as_bytes()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(page.flagged.len(), 1);
        let j = page.to_json();
        assert_eq!(j["flagged_bars"][0]["measure"], 1);
        assert_eq!(j["flagged_bars"][0]["found"], "1/4");
        assert_eq!(j["flagged_bars"][0]["expected"], "1/2");
        assert!(RecognizedPage::from_answer(b"not music").is_err());
    }
}
