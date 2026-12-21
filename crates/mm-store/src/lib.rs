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

/// The user's Downloads folder (on iPhone the app's Documents folder).
///
/// ```
/// assert!(mm_store::downloads_dir().is_some());
/// ```
pub fn downloads_dir() -> Option<PathBuf> {
    let home = if cfg!(target_os = "windows") {
        "USERPROFILE"
    } else {
        "HOME"
    };
    let folder = if cfg!(target_os = "ios") {
        "Documents"
    } else {
        "Downloads"
    };
    std::env::var_os(home).map(|h| PathBuf::from(h).join(folder))
}

/// Save a new file and give its path. Never overwrites: "a.pdf" becomes
/// "a (2).pdf" if it is taken.
///
/// ```
/// let dir = std::env::temp_dir().join(format!("mm-store-new-{}", std::process::id()));
/// assert!(mm_store::write_new(&dir, "a.pdf", b"1").unwrap().ends_with("a.pdf"));
/// assert!(mm_store::write_new(&dir, "a.pdf", b"2").unwrap().ends_with("a (2).pdf"));
/// assert_eq!(std::fs::read(dir.join("a.pdf")).unwrap(), b"1");
/// # std::fs::remove_dir_all(dir).unwrap();
/// ```
pub fn write_new(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    use std::io::Write;
    std::fs::create_dir_all(dir)?;
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    let mut path = dir.join(name);
    let mut n = 1;
    loop {
        match std::fs::File::create_new(&path) {
            Ok(mut file) => {
                if let Err(e) = file.write_all(bytes) {
                    let _ = std::fs::remove_file(&path); // no half files
                    return Err(e);
                }
                return Ok(path);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                n += 1;
                path = dir.join(format!("{stem} ({n}).{ext}"));
            }
            Err(e) => return Err(e),
        }
    }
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
    use std::io::Write;
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{name}.tmp"));
    let mut file = std::fs::File::create(&tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?; // on the disk before the name changes, also if the power fails
    drop(file); // Windows can't rename an open file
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
    fn a_new_file_never_replaces_an_old_one() {
        let dir = std::env::temp_dir().join(format!("mm-store-new-test-{}", std::process::id()));
        let paths = [b"1", b"2", b"3"].map(|b| write_new(&dir, "a.pdf", b).unwrap());
        assert_eq!(paths[2], dir.join("a (3).pdf"));
        assert_eq!(paths.map(|p| std::fs::read(p).unwrap()), [b"1", b"2", b"3"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn there_is_a_data_folder() {
        // CI machines have HOME (or APPDATA on Windows).
        assert!(data_dir().is_some_and(|d| d.ends_with("MusicMate") || d.ends_with("musicmate")));
    }
}
