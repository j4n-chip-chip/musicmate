//! Score library (T1.11b): imported files, folders, tags, search, setlists.
//!
//! Each imported file is copied into the app's `scores` folder; its details
//! (title, folder, tags) live in the database.

use crate::journal::Time;
use mm_store::{Store, StoreError, Table};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Bigger than any real score or scan; stops a wrong file from filling the phone.
pub const MAX_BYTES: usize = 50 * 1024 * 1024;

/// What kind of file a score is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileKind {
    /// MusicXML text.
    MusicXml,
    /// Zipped MusicXML.
    Mxl,
    /// PDF.
    Pdf,
    /// Photo or scan (PNG or JPEG).
    Image,
    /// Recording (T3.8).
    Audio,
}

impl FileKind {
    /// The kind from a file name, or `None` if it is not a score file.
    ///
    /// ```
    /// use mm_core::library::FileKind;
    /// assert_eq!(FileKind::from_name("song.mxl"), Some(FileKind::Mxl));
    /// ```
    pub fn from_name(name: &str) -> Option<FileKind> {
        let ext = Path::new(name).extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "musicxml" | "xml" => Some(FileKind::MusicXml),
            "mxl" => Some(FileKind::Mxl),
            "pdf" => Some(FileKind::Pdf),
            "png" | "jpg" | "jpeg" => Some(FileKind::Image),
            "mp3" | "m4a" | "aac" | "wav" | "flac" | "ogg" => Some(FileKind::Audio),
            _ => None,
        }
    }
}

/// One score in the library.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Title.
    pub title: String,
    /// Composer, or "".
    pub composer: String,
    /// File kind.
    pub kind: FileKind,
    /// Its file name in the `scores` folder.
    pub file: String,
    /// Folder name, or "" for none.
    pub folder: String,
    /// Tags.
    pub tags: Vec<String>,
    /// When it was imported.
    pub added: Time,
    /// Bars the user checked and kept as they are: (part, measure) from 0.
    #[serde(default)]
    pub kept: Vec<(usize, usize)>,
    /// Places the user marked in a recording, in seconds, in order.
    #[serde(default)]
    pub marks: Vec<f64>,
}

impl Entry {
    /// Its id in the library (the file name without the ending).
    /// See [`save_music`] for an example.
    pub fn id(&self) -> &str {
        self.file.split_once('.').map_or(&self.file, |(id, _)| id)
    }
}

/// A named list of scores to play in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Setlist {
    /// Name.
    pub name: String,
    /// Score ids, in playing order.
    pub entries: Vec<String>,
}

/// Why an import failed.
#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    /// Not a file type the library takes.
    #[error(
        "MusicMate can open MusicXML (.musicxml, .xml, .mxl), PDF, PNG, JPEG and sound files (.mp3, .m4a, .wav, .flac, .ogg)."
    )]
    UnknownType,
    /// The file is not what its name says.
    #[error("This file could not be read: {0}")]
    Broken(String),
    /// The file is too big.
    #[error("This file is too big (over 50 MB).")]
    TooBig,
    /// Saving failed.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// Reading or writing the file failed.
    #[error("Could not save the file: {0}")]
    Io(#[from] std::io::Error),
}

fn scores_dir(dir: &Path) -> PathBuf {
    dir.join("scores")
}

/// Check a file and give its (title, composer).
fn inspect(kind: FileKind, name: &str, bytes: &[u8]) -> Result<(String, String), LibraryError> {
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(name)
        .to_string();
    let score = match kind {
        FileKind::MusicXml => Some(mm_score::Score::from_musicxml(&String::from_utf8_lossy(
            bytes,
        ))),
        FileKind::Mxl => Some(mm_score::Score::from_mxl(bytes)),
        FileKind::Pdf if bytes.starts_with(b"%PDF-") => None,
        FileKind::Image if bytes.starts_with(b"\x89PNG") || bytes.starts_with(b"\xFF\xD8\xFF") => {
            None
        }
        FileKind::Audio => {
            crate::recording::check(bytes).map_err(|e| LibraryError::Broken(e.to_string()))?;
            None
        }
        FileKind::Pdf | FileKind::Image => {
            return Err(LibraryError::Broken("not a PDF, PNG or JPEG inside".into()));
        }
    };
    match score {
        Some(Ok(s)) if !s.title.trim().is_empty() => Ok((s.title, s.composer)),
        Some(Ok(s)) => Ok((stem, s.composer)),
        Some(Err(e)) => Err(LibraryError::Broken(e.to_string())),
        None => Ok((stem, String::new())),
    }
}

/// Copy a file into the library. Nothing is kept if it fails.
///
/// ```
/// use mm_core::library::*;
/// # let dir = std::env::temp_dir().join(format!("mm-lib-doc-{}", std::process::id()));
/// let store = mm_store::Store::open(&dir.join("doc.db")).unwrap();
/// let (id, e) = import(&store, &dir, "Minuet.pdf", b"%PDF-1.4").unwrap();
/// assert_eq!(e.title, "Minuet");
/// assert_eq!(read_file(&dir, &e).unwrap(), b"%PDF-1.4");
/// save_folder(&store, "Exam").unwrap();
/// save_setlist(&store, &Setlist { name: "Concert".into(), entries: vec![id.clone()] }).unwrap();
/// assert_eq!(load_entries(&store).unwrap().len(), 1);
/// delete(&store, &dir, &id).unwrap();
/// assert!(load_setlists(&store).unwrap()[0].entries.is_empty());
/// # drop(store);
/// # std::fs::remove_dir_all(dir).unwrap();
/// ```
pub fn import(
    store: &Store,
    dir: &Path,
    name: &str,
    bytes: &[u8],
) -> Result<(String, Entry), LibraryError> {
    let kind = FileKind::from_name(name).ok_or(LibraryError::UnknownType)?;
    if bytes.len() > MAX_BYTES {
        return Err(LibraryError::TooBig);
    }
    let (title, composer) = inspect(kind, name, bytes)?;
    let added = Time::now();
    let mut n = 0;
    let id = loop {
        let id = format!("{:020}-{n}", added.as_millisecond());
        if store.get::<Entry>(Table::Scores, &id)?.is_none() {
            break id;
        }
        n += 1;
    };
    let ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("bin")
        .to_ascii_lowercase();
    let entry = Entry {
        title,
        composer,
        kind,
        file: format!("{id}.{ext}"),
        folder: String::new(),
        tags: Vec::new(),
        added,
        kept: Vec::new(),
        marks: Vec::new(),
    };
    mm_store::write_bytes(&scores_dir(dir), &entry.file, bytes)?;
    if let Err(e) = store.put(Table::Scores, &id, &entry) {
        let _ = std::fs::remove_file(scores_dir(dir).join(&entry.file));
        return Err(e.into());
    }
    Ok((id, entry))
}

/// The file's bytes.
/// See [`import`] for an example.
pub fn read_file(dir: &Path, e: &Entry) -> std::io::Result<Vec<u8>> {
    std::fs::read(scores_dir(dir).join(&e.file))
}

/// A MusicXML or .mxl score as MusicXML text (to draw it).
/// See [`import`] for an example.
pub fn musicxml_text(dir: &Path, e: &Entry) -> Result<String, LibraryError> {
    to_xml(e.kind, &read_file(dir, e)?)
}

/// A score file's bytes as MusicXML text.
pub(crate) fn to_xml(kind: FileKind, bytes: &[u8]) -> Result<String, LibraryError> {
    match kind {
        FileKind::MusicXml => Ok(String::from_utf8_lossy(bytes).into_owned()),
        FileKind::Mxl => mm_score::Score::from_mxl(bytes)
            .map(|s| s.to_musicxml())
            .map_err(|x| LibraryError::Broken(x.to_string())),
        FileKind::Pdf | FileKind::Image | FileKind::Audio => Err(LibraryError::UnknownType),
    }
}

/// Save a corrected score over the library's copy. What was there stays as
/// an earlier version, see [`crate::versions`].
///
/// ```
/// use mm_core::library::*;
/// # let dir = std::env::temp_dir().join(format!("mm-lib-music-{}", std::process::id()));
/// let store = mm_store::Store::open(&dir.join("doc.db")).unwrap();
/// let xml = r#"<score-partwise version="4.0"><part id="P1"><measure number="1"/></part></score-partwise>"#;
/// let (id, e) = import(&store, &dir, "a.musicxml", xml.as_bytes()).unwrap();
/// assert_eq!(e.id(), id);
/// save_music(&dir, &e, &xml.replace("\"1\"", "\"2\"")).unwrap();
/// assert!(musicxml_text(&dir, &e).unwrap().contains("measure number=\"2\""));
/// # drop(store);
/// # std::fs::remove_dir_all(dir).unwrap();
/// ```
pub fn save_music(dir: &Path, e: &Entry, xml: &str) -> Result<(), LibraryError> {
    let broken = |x: mm_score::Error| LibraryError::Broken(x.to_string());
    let score = mm_score::Score::from_musicxml(xml).map_err(broken)?;
    let bytes = match e.kind {
        FileKind::MusicXml => score.to_musicxml().into_bytes(),
        FileKind::Mxl => score.to_mxl().map_err(broken)?,
        FileKind::Pdf | FileKind::Image | FileKind::Audio => {
            return Err(LibraryError::UnknownType);
        }
    };
    crate::versions::keep(dir, e)?;
    Ok(mm_store::write_bytes(&scores_dir(dir), &e.file, &bytes)?)
}

/// Every score as (id, entry), oldest first.
/// See [`import`] for an example.
pub fn load_entries(store: &Store) -> Result<Vec<(String, Entry)>, StoreError> {
    store.all(Table::Scores)
}

/// Save changed details (folder, tags, title).
/// See [`import`] for an example.
pub fn save_entry(store: &Store, id: &str, e: &Entry) -> Result<(), StoreError> {
    store.put(Table::Scores, id, e)
}

/// Remove a score, its file, its earlier versions, and its places in setlists.
/// See [`import`] for an example.
pub fn delete(store: &Store, dir: &Path, id: &str) -> Result<(), LibraryError> {
    if let Some(e) = store.get::<Entry>(Table::Scores, id)? {
        match std::fs::remove_file(scores_dir(dir).join(&e.file)) {
            Err(x) if x.kind() != std::io::ErrorKind::NotFound => return Err(x.into()),
            _ => {}
        }
        crate::versions::forget(dir, &e)?;
    }
    store.delete(Table::Scores, id)?;
    for mut s in load_setlists(store)? {
        if s.entries.iter().any(|x| x == id) {
            s.entries.retain(|x| x != id);
            save_setlist(store, &s)?;
        }
    }
    Ok(())
}

/// Scores whose title, composer, folder or tags hold every word of `query`
/// (any case). An empty query gives all.
///
/// ```
/// assert!(mm_core::library::search(&[], "bach").is_empty());
/// ```
pub fn search<'a>(all: &'a [(String, Entry)], query: &str) -> Vec<&'a (String, Entry)> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    all.iter()
        .filter(|(_, e)| {
            let hay = format!(
                "{} {} {} {}",
                e.title,
                e.composer,
                e.folder,
                e.tags.join(" ")
            )
            .to_lowercase();
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .collect()
}

/// Add a folder.
/// See [`import`] for an example.
pub fn save_folder(store: &Store, name: &str) -> Result<(), StoreError> {
    store.put(Table::Folders, name, &name)
}

/// All folder names, sorted.
/// See [`import`] for an example.
pub fn load_folders(store: &Store) -> Result<Vec<String>, StoreError> {
    Ok(store
        .all::<String>(Table::Folders)?
        .into_iter()
        .map(|(_, n)| n)
        .collect())
}

/// Save a setlist (by name).
/// See [`import`] for an example.
pub fn save_setlist(store: &Store, s: &Setlist) -> Result<(), StoreError> {
    store.put(Table::Setlists, &s.name, s)
}

/// All setlists, sorted by name.
/// See [`import`] for an example.
pub fn load_setlists(store: &Store) -> Result<Vec<Setlist>, StoreError> {
    Ok(store
        .all::<Setlist>(Table::Setlists)?
        .into_iter()
        .map(|(_, s)| s)
        .collect())
}
