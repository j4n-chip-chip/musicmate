#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_store::{Store, StoreError, Table};
use proptest::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mm-store-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Session {
    instrument: String,
    minutes: u32,
    cents_off: f64,
    tags: Vec<String>,
    note: Option<String>,
}

fn session() -> impl Strategy<Value = Session> {
    (
        any::<String>(),
        any::<u32>(),
        -1e9f64..1e9,
        prop::collection::vec(any::<String>(), 0..4),
        any::<Option<String>>(),
    )
        .prop_map(|(instrument, minutes, cents_off, tags, note)| Session {
            instrument,
            minutes,
            cents_off,
            tags,
            note,
        })
}

#[test]
fn empty_file_migrates_to_latest_with_every_table() {
    let dir = temp("migrate");
    let store = Store::open(&dir.join("musicmate.db")).unwrap();
    for table in Table::ALL {
        assert!(
            store.all::<serde_json::Value>(table).unwrap().is_empty(),
            "{table:?}"
        );
    }
    assert_eq!(store.version().unwrap(), Store::LATEST);
    drop(store);
    // Opening again does not migrate twice or lose anything.
    assert_eq!(
        Store::open(&dir.join("musicmate.db"))
            .unwrap()
            .version()
            .unwrap(),
        Store::LATEST
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]
    #[test]
    fn saved_record_loads_back_the_same(rec in session(), id in "\\PC{1,20}") {
        let dir = temp("roundtrip");
        let path = dir.join("musicmate.db");
        let store = Store::open(&path).unwrap();
        store.put(Table::PracticeSessions, &id, &rec).unwrap();
        prop_assert_eq!(store.get::<Session>(Table::PracticeSessions, &id).unwrap(), Some(rec.clone()));
        drop(store);
        let again = Store::open(&path).unwrap();
        prop_assert_eq!(again.get::<Session>(Table::PracticeSessions, &id).unwrap(), Some(rec));
    }
}

#[test]
fn put_replaces_and_delete_removes() {
    let dir = temp("replace");
    let store = Store::open(&dir.join("musicmate.db")).unwrap();
    store.put(Table::Tags, "t1", &"warm-up").unwrap();
    store.put(Table::Tags, "t1", &"scales").unwrap();
    store.put(Table::Tags, "t2", &"etude").unwrap();
    assert_eq!(
        store.all::<String>(Table::Tags).unwrap(),
        vec![
            ("t1".into(), "scales".into()),
            ("t2".into(), "etude".into())
        ]
    );
    store.delete(Table::Tags, "t1").unwrap();
    assert_eq!(store.get::<String>(Table::Tags, "t1").unwrap(), None);
    // Tables are separate.
    assert_eq!(store.get::<String>(Table::Folders, "t2").unwrap(), None);
}

#[test]
fn corrupted_file_gives_clear_error_and_is_never_overwritten() {
    let dir = temp("corrupt");
    let path = dir.join("musicmate.db");
    let junk = b"this is not a database, but it is the owner's data".repeat(200);
    std::fs::write(&path, &junk).unwrap();
    let err = Store::open(&path).err().unwrap();
    assert!(matches!(err, StoreError::Corrupt(_)), "{err:?}");
    assert!(err.to_string().contains("restore"), "{err}");
    assert_eq!(
        std::fs::read(&path).unwrap(),
        junk,
        "broken file must be left as it was"
    );
}

#[test]
fn damaged_pages_are_detected() {
    let dir = temp("damaged");
    let path = dir.join("musicmate.db");
    {
        let store = Store::open(&path).unwrap();
        for i in 0..300 {
            store
                .put(Table::ReviewCards, &i.to_string(), &"x".repeat(200))
                .unwrap();
        }
    }
    let mut bytes = std::fs::read(&path).unwrap();
    let mid = bytes.len() / 2;
    for b in &mut bytes[mid..mid + 4096] {
        *b = 0xAB;
    }
    std::fs::write(&path, &bytes).unwrap();
    assert!(matches!(Store::open(&path), Err(StoreError::Corrupt(_))));
}

#[test]
fn backup_then_restore_brings_data_back_and_keeps_broken_file() {
    let dir = temp("backup");
    let path = dir.join("musicmate.db");
    let backup = dir.join("backup.musicmate");
    {
        let store = Store::open(&path).unwrap();
        store.put(Table::Goals, "g1", &"practice 20 min").unwrap();
        store.backup(&backup).unwrap();
        store.put(Table::Goals, "g2", &"after backup").unwrap();
    }
    std::fs::write(&path, b"broken").unwrap();
    assert!(Store::open(&path).is_err());

    let store = Store::restore(&path, &backup).unwrap();
    assert_eq!(
        store.get::<String>(Table::Goals, "g1").unwrap().as_deref(),
        Some("practice 20 min")
    );
    assert_eq!(store.get::<String>(Table::Goals, "g2").unwrap(), None);
    let kept: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().contains("broken"))
        .collect();
    assert_eq!(kept.len(), 1, "the broken file is kept aside, not deleted");
}

#[test]
fn restore_refuses_a_bad_backup_and_changes_nothing() {
    let dir = temp("badbackup");
    let path = dir.join("musicmate.db");
    Store::open(&path)
        .unwrap()
        .put(Table::Setlists, "s", &1)
        .unwrap();
    let bad = dir.join("bad.musicmate");
    std::fs::write(&bad, b"nope").unwrap();
    assert!(matches!(
        Store::restore(&path, &bad),
        Err(StoreError::Corrupt(_))
    ));
    assert_eq!(
        Store::open(&path)
            .unwrap()
            .get::<i32>(Table::Setlists, "s")
            .unwrap(),
        Some(1)
    );
}

#[test]
fn backup_will_not_overwrite_an_existing_file() {
    let dir = temp("nooverwrite");
    let store = Store::open(&dir.join("musicmate.db")).unwrap();
    let target = dir.join("old.musicmate");
    std::fs::write(&target, b"keep me").unwrap();
    assert!(store.backup(&target).is_err());
    assert_eq!(std::fs::read(&target).unwrap(), b"keep me");
}
