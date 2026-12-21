//! `mm-store`: saving the app's data on the device.
//! Small text files for settings, and a SQLite database for everything else.
#![forbid(unsafe_code)]

mod db;
pub use db::{Store, StoreError, Table};

use std::io;
use std::path::{Path, PathBuf};

/// The app's private data folder, or `None` if the platform gives none.
pub fn data_dir() -> Option<PathBuf> {
    if cfg!(target_os = "android") {
        // shortcut: fixed path of the app's internal storage (user 0); ask Android (getFilesDir) if work profiles matter.
        return Some(PathBuf::from(
            "/data/data/io.github.j4nchipchip.musicmate/files",
        ));
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if cfg!(target_os = "windows") {
        return std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("MusicMate"));
    }
    if cfg!(any(target_os = "macos", target_os = "ios")) {
        return home.map(|h| h.join("Library/Application Support/MusicMate"));
    }
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| home.map(|h| h.join(".local/share")))
        .map(|d| d.join("musicmate"))
}

/// Read a saved text file, or `None` if it was never saved.
pub fn read(dir: &Path, name: &str) -> Option<String> {
    std::fs::read_to_string(dir.join(name)).ok()
}

/// Save a binary file the same safe way as [`write`].
///
/// ```
/// let dir = std::env::temp_dir().join(format!("mm-store-bytes-{}", std::process::id()));
/// mm_store::write_bytes(&dir, "a.bin", &[1, 2]).unwrap();
/// assert_eq!(std::fs::read(dir.join("a.bin")).unwrap(), [1, 2]);
/// # std::fs::remove_dir_all(dir).unwrap();
/// ```
pub fn write_bytes(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{name}.tmp"));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(tmp, dir.join(name))
}

/// Save a text file. Writes a temporary file first and then renames it, so a
/// crash half-way never leaves a broken file behind.
pub fn write(dir: &Path, name: &str, text: &str) -> io::Result<()> {
    write_bytes(dir, name, text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_text_reads_back() {
        let dir = std::env::temp_dir().join(format!("mm-store-test-{}", std::process::id()));
        assert_eq!(read(&dir, "settings.toml"), None);
        write(&dir, "settings.toml", "a = 1").unwrap();
        write(&dir, "settings.toml", "a = 2").unwrap();
        assert_eq!(read(&dir, "settings.toml").as_deref(), Some("a = 2"));
        assert!(!dir.join("settings.toml.tmp").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn there_is_a_data_folder() {
        // CI machines have HOME (or APPDATA on Windows).
        assert!(data_dir().is_some_and(|d| d.ends_with("MusicMate") || d.ends_with("musicmate")));
    }
}
