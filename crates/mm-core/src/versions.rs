//! Earlier versions of a library score (T3.3). Every save first copies the
//! score as it was, so any of them can be brought back.

use std::path::{Path, PathBuf};

use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::library::{Entry, LibraryError, read_file, to_xml};

/// How many versions stay, besides the very first.
// shortcut: whole copies, up to 100 times the file; store differences if this takes too much room.
const KEEP: usize = 100;

/// One earlier version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    /// When it was replaced by a newer one.
    pub until: Timestamp,
    file: PathBuf,
}

impl Version {
    /// The time in words, like "Dec 22, 08:30:05", on this device's clock.
    /// See [`restore`] for an example.
    pub fn label(&self) -> String {
        self.until
            .to_zoned_datetime(TimeZone::system())
            .strftime("%b %-d, %H:%M:%S")
            .to_string()
    }
}

fn folder(dir: &Path, e: &Entry) -> PathBuf {
    dir.join("versions").join(e.id())
}

/// Copy the score as it is now. Called before each save.
pub(crate) fn keep(dir: &Path, e: &Entry) -> Result<(), LibraryError> {
    let old = list(dir, e);
    let mut at = Timestamp::now().as_millisecond();
    if let Some(last) = old.first() {
        at = at.max(last.until.as_millisecond() + 1); // two saves in one moment
    }
    let ext = e.file.rsplit_once('.').map_or("xml", |x| x.1);
    let name = format!("{at:020}.{ext}");
    mm_store::write_bytes(&folder(dir, e), &name, &read_file(dir, e)?)?;
    // The oldest is the score as it came in: always kept.
    let middle = old.len().saturating_sub(1);
    for v in old.iter().take(middle).skip(KEEP - 1) {
        let _ = std::fs::remove_file(&v.file); // tried again at the next save
    }
    Ok(())
}

/// Forget all versions of a deleted score.
pub(crate) fn forget(dir: &Path, e: &Entry) -> std::io::Result<()> {
    match std::fs::remove_dir_all(folder(dir, e)) {
        Err(x) if x.kind() != std::io::ErrorKind::NotFound => Err(x),
        _ => Ok(()),
    }
}

/// The earlier versions, newest first. See [`restore`] for an example.
pub fn list(dir: &Path, e: &Entry) -> Vec<Version> {
    let mut all: Vec<Version> = std::fs::read_dir(folder(dir, e))
        .into_iter()
        .flatten()
        .filter_map(|f| {
            let file = f.ok()?.path();
            if file.extension()? == "tmp" {
                return None; // a save that was cut off
            }
            let ms = file.file_stem()?.to_str()?.parse().ok()?;
            Some(Version {
                until: Timestamp::from_millisecond(ms).ok()?,
                file,
            })
        })
        .collect();
    all.sort_by_key(|v| std::cmp::Reverse(v.until));
    all
}

/// The music of an earlier version, as MusicXML. Save it with
/// [`crate::library::save_music`] to bring it back.
///
/// ```
/// use mm_core::{library::*, versions};
/// # let dir = std::env::temp_dir().join(format!("mm-versions-doc-{}", std::process::id()));
/// let store = mm_store::Store::open(&dir.join("doc.db")).unwrap();
/// let xml = r#"<score-partwise version="4.0"><part id="P1"><measure number="1"/></part></score-partwise>"#;
/// let (_, e) = import(&store, &dir, "a.musicxml", xml.as_bytes()).unwrap();
/// save_music(&dir, &e, &xml.replace("\"1\"", "\"2\"")).unwrap();
/// let old = versions::list(&dir, &e);
/// assert!(!old[0].label().is_empty());
/// assert!(versions::restore(&e, &old[0]).unwrap().contains("measure number=\"1\""));
/// # drop(store);
/// # std::fs::remove_dir_all(dir).unwrap();
/// ```
pub fn restore(e: &Entry, version: &Version) -> Result<String, LibraryError> {
    to_xml(e.kind, &std::fs::read(&version.file)?)
}
