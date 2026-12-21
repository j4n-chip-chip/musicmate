//! The SQLite database: every record table, backup and restore.

use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use serde::{Serialize, de::DeserializeOwned};
use std::fmt;
use std::path::{Path, PathBuf};

mod embedded {
    refinery::embed_migrations!("migrations");
}

/// A table of saved records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Table {
    /// App settings.
    Settings,
    /// Instruments the player chose.
    Instruments,
    /// Practice sessions.
    PracticeSessions,
    /// Practice goals.
    Goals,
    /// Practice streaks.
    Streaks,
    /// The score library.
    Scores,
    /// Library folders.
    Folders,
    /// Library tags.
    Tags,
    /// Setlists.
    Setlists,
    /// Quest progress.
    QuestProgress,
    /// Spaced-review cards.
    ReviewCards,
}

impl Table {
    /// Every table.
    pub const ALL: [Table; 11] = [
        Table::Settings,
        Table::Instruments,
        Table::PracticeSessions,
        Table::Goals,
        Table::Streaks,
        Table::Scores,
        Table::Folders,
        Table::Tags,
        Table::Setlists,
        Table::QuestProgress,
        Table::ReviewCards,
    ];

    fn name(self) -> &'static str {
        match self {
            Table::Settings => "settings",
            Table::Instruments => "instruments",
            Table::PracticeSessions => "practice_sessions",
            Table::Goals => "goals",
            Table::Streaks => "streaks",
            Table::Scores => "scores",
            Table::Folders => "folders",
            Table::Tags => "tags",
            Table::Setlists => "setlists",
            Table::QuestProgress => "quest_progress",
            Table::ReviewCards => "review_cards",
        }
    }
}

/// Why the saved data could not be used.
#[derive(Debug)]
pub enum StoreError {
    /// The file is damaged. It is left untouched; restore from a backup.
    Corrupt(PathBuf),
    /// A file could not be read or written.
    Io(std::io::Error),
    /// Any other database problem.
    Db(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Corrupt(p) => write!(
                f,
                "The saved data in {} is damaged. It was not changed. You can restore it from a backup.",
                p.display()
            ),
            StoreError::Io(e) => write!(f, "Could not read or write the saved data: {e}"),
            StoreError::Db(e) => write!(f, "Saved data problem: {e}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<std::io::Error> for StoreError {
    fn from(e: std::io::Error) -> Self {
        StoreError::Io(e)
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(e: rusqlite::Error) -> Self {
        StoreError::Db(e.to_string())
    }
}

/// The open database.
pub struct Store {
    conn: Connection,
}

impl Store {
    /// The newest database version this app knows.
    pub const LATEST: i32 = 1;

    /// Open (or create) the database and bring it to the latest version.
    /// A damaged file gives [`StoreError::Corrupt`] and is never changed.
    ///
    /// ```
    /// let dir = std::env::temp_dir().join(format!("mm-store-doc-{}", std::process::id()));
    /// let store = mm_store::Store::open(&dir.join("doc.db")).unwrap();
    /// assert_eq!(store.version().unwrap(), mm_store::Store::LATEST);
    /// # std::fs::remove_dir_all(dir).unwrap();
    /// ```
    pub fn open(path: &Path) -> Result<Store, StoreError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        if path.exists() {
            check(path)?;
        }
        let mut conn = Connection::open(path)?;
        embedded::migrations::runner()
            .run(&mut conn)
            .map_err(|e| StoreError::Db(e.to_string()))?;
        Ok(Store { conn })
    }

    /// The database version (number of migrations applied).
    pub fn version(&self) -> Result<i32, StoreError> {
        let v: Option<i32> = self.conn.query_row(
            "SELECT MAX(version) FROM refinery_schema_history",
            [],
            |r| r.get(0),
        )?;
        Ok(v.unwrap_or(0))
    }

    /// Save a record, replacing one with the same id. Runs in a transaction.
    ///
    /// ```
    /// # let dir = std::env::temp_dir().join(format!("mm-store-doc-put-{}", std::process::id()));
    /// use mm_store::{Store, Table};
    /// let store = Store::open(&dir.join("doc.db")).unwrap();
    /// store.put(Table::Tags, "t1", &"scales").unwrap();
    /// assert_eq!(store.get::<String>(Table::Tags, "t1").unwrap().as_deref(), Some("scales"));
    /// # std::fs::remove_dir_all(dir).unwrap();
    /// ```
    pub fn put<T: Serialize>(&self, table: Table, id: &str, record: &T) -> Result<(), StoreError> {
        let data = serde_json::to_string(record).map_err(|e| StoreError::Db(e.to_string()))?;
        let sql = format!(
            "INSERT OR REPLACE INTO {} (id, data) VALUES (?1, ?2)",
            table.name()
        );
        self.write(|c| c.execute(&sql, (id, &data)).map(drop))
    }

    /// Load one record, or `None` if there is none with this id.
    pub fn get<T: DeserializeOwned>(
        &self,
        table: Table,
        id: &str,
    ) -> Result<Option<T>, StoreError> {
        let sql = format!("SELECT data FROM {} WHERE id = ?1", table.name());
        let data: Option<String> = self.conn.query_row(&sql, [id], |r| r.get(0)).optional()?;
        data.map(|d| decode(table, id, &d)).transpose()
    }

    /// Load every record of a table as `(id, record)`, sorted by id.
    pub fn all<T: DeserializeOwned>(&self, table: Table) -> Result<Vec<(String, T)>, StoreError> {
        let sql = format!("SELECT id, data FROM {} ORDER BY id", table.name());
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        rows.map(|row| {
            let (id, data) = row?;
            let rec = decode(table, &id, &data)?;
            Ok((id, rec))
        })
        .collect()
    }

    /// Delete a record. Deleting a missing id does nothing.
    pub fn delete(&self, table: Table, id: &str) -> Result<(), StoreError> {
        let sql = format!("DELETE FROM {} WHERE id = ?1", table.name());
        self.write(|c| c.execute(&sql, [id]).map(drop))
    }

    /// Copy everything into one backup file. Refuses to overwrite a file.
    pub fn backup(&self, to: &Path) -> Result<(), StoreError> {
        if to.exists() {
            return Err(StoreError::Io(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                format!("{} already exists", to.display()),
            )));
        }
        let tmp = with_suffix(to, "tmp");
        let _ = std::fs::remove_file(&tmp);
        self.conn
            .execute("VACUUM INTO ?1", [tmp.to_string_lossy()])?;
        std::fs::rename(&tmp, to)?;
        Ok(())
    }

    /// Replace the database at `path` with a backup and open it. The backup
    /// is checked first; the old file is kept beside it as `*.broken-N`.
    ///
    /// ```
    /// # let dir = std::env::temp_dir().join(format!("mm-store-doc-restore-{}", std::process::id()));
    /// use mm_store::{Store, Table};
    /// let (db, backup) = (dir.join("doc.db"), dir.join("doc.backup"));
    /// let store = Store::open(&db).unwrap();
    /// store.put(Table::Goals, "g", &20).unwrap();
    /// store.backup(&backup).unwrap();
    /// drop(store);
    /// let store = Store::restore(&db, &backup).unwrap();
    /// assert_eq!(store.get::<i32>(Table::Goals, "g").unwrap(), Some(20));
    /// # std::fs::remove_dir_all(dir).unwrap();
    /// ```
    pub fn restore(path: &Path, backup: &Path) -> Result<Store, StoreError> {
        check(backup)?;
        let tmp = with_suffix(path, "restore");
        std::fs::copy(backup, &tmp)?;
        if path.exists() {
            let kept = (1..)
                .map(|n| with_suffix(path, &format!("broken-{n}")))
                .find(|p| !p.exists())
                .unwrap_or_else(|| with_suffix(path, "broken"));
            std::fs::rename(path, kept)?;
        }
        std::fs::rename(&tmp, path)?;
        Store::open(path)
    }

    fn write(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<()>) -> Result<(), StoreError> {
        let tx = rusqlite::Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
        f(&tx)?;
        tx.commit()?;
        Ok(())
    }
}

/// Fail with `Corrupt` unless the file is a healthy SQLite database.
fn check(path: &Path) -> Result<(), StoreError> {
    let corrupt = || StoreError::Corrupt(path.to_path_buf());
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| corrupt())?;
    let ok: String = conn
        .query_row("PRAGMA integrity_check(1)", [], |r| r.get(0))
        .map_err(|_| corrupt())?;
    if ok == "ok" { Ok(()) } else { Err(corrupt()) }
}

fn decode<T: DeserializeOwned>(table: Table, id: &str, data: &str) -> Result<T, StoreError> {
    serde_json::from_str(data).map_err(|e| {
        StoreError::Db(format!(
            "record {id} in {} can't be read: {e}",
            table.name()
        ))
    })
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(".");
    s.push(suffix);
    PathBuf::from(s)
}
