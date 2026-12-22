#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_core::journal::Time;
use mm_core::library::{self, Entry, FileKind, Setlist};
use mm_store::Store;
use std::path::PathBuf;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mm-core-lib-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/musicxml")
            .join(name),
    )
    .unwrap()
}

fn entry(title: &str, composer: &str, folder: &str, tags: &[&str]) -> Entry {
    Entry {
        title: title.into(),
        composer: composer.into(),
        kind: FileKind::MusicXml,
        file: String::new(),
        folder: folder.into(),
        tags: tags.iter().map(|t| t.to_string()).collect(),
        added: Time::UNIX_EPOCH,
        marks: Vec::new(),
        kept: Vec::new(),
    }
}

#[test]
fn file_kind_comes_from_the_name() {
    assert_eq!(
        FileKind::from_name("Song.MusicXML"),
        Some(FileKind::MusicXml)
    );
    assert_eq!(FileKind::from_name("a.xml"), Some(FileKind::MusicXml));
    assert_eq!(FileKind::from_name("a.mxl"), Some(FileKind::Mxl));
    assert_eq!(FileKind::from_name("scan.PDF"), Some(FileKind::Pdf));
    assert_eq!(FileKind::from_name("page.jpeg"), Some(FileKind::Image));
    assert_eq!(FileKind::from_name("page.png"), Some(FileKind::Image));
    assert_eq!(FileKind::from_name("virus.exe"), None);
    assert_eq!(FileKind::from_name("noext"), None);
}

#[test]
fn import_keeps_the_file_and_reads_title_and_composer() {
    let dir = temp("import");
    let store = Store::open(&dir.join("db")).unwrap();
    let (id, e) = library::import(
        &store,
        &dir,
        "multi-part.musicxml",
        &fixture("multi-part.musicxml"),
    )
    .unwrap();
    assert_eq!(
        (e.title.as_str(), e.composer.as_str(), e.kind),
        ("Duet", "MusicMate test fixture", FileKind::MusicXml)
    );
    assert_eq!(
        library::read_file(&dir, &e).unwrap(),
        fixture("multi-part.musicxml")
    );
    assert_eq!(
        library::load_entries(&store).unwrap(),
        vec![(id.clone(), e.clone())]
    );
    // A score file always opens as MusicXML text, also when it was an .mxl.
    let mxl = mm_score::Score::from_musicxml(&String::from_utf8(fixture("ties.musicxml")).unwrap())
        .unwrap()
        .to_mxl()
        .unwrap();
    let (_, m) = library::import(&store, &dir, "Ties.mxl", &mxl).unwrap();
    assert_eq!(m.kind, FileKind::Mxl);
    assert!(
        library::musicxml_text(&dir, &m)
            .unwrap()
            .contains("<work-title>Ties</work-title>")
    );
    // PDFs and photos take the file name as title.
    let (_, p) = library::import(&store, &dir, "Bach Minuet.pdf", b"%PDF-1.4 tiny").unwrap();
    assert_eq!((p.title.as_str(), p.kind), ("Bach Minuet", FileKind::Pdf));
    library::delete(&store, &dir, &id).unwrap();
    assert!(library::read_file(&dir, &e).is_err(), "file removed too");
    assert_eq!(library::load_entries(&store).unwrap().len(), 2);
}

#[test]
fn bad_imports_are_refused_and_leave_nothing() {
    let dir = temp("bad");
    let store = Store::open(&dir.join("db")).unwrap();
    assert!(library::import(&store, &dir, "x.exe", b"MZ").is_err());
    assert!(library::import(&store, &dir, "broken.musicxml", b"<html/>").is_err());
    assert!(library::import(&store, &dir, "broken.mxl", b"PK nope").is_err());
    assert!(library::import(&store, &dir, "fake.pdf", b"<html>not a pdf</html>").is_err());
    assert!(library::import(&store, &dir, "empty.png", b"").is_err());
    assert!(library::load_entries(&store).unwrap().is_empty());
    let files = std::fs::read_dir(dir.join("scores"))
        .map(|d| d.count())
        .unwrap_or(0);
    assert_eq!(files, 0);
}

#[test]
fn search_matches_every_word_anywhere_ignoring_case() {
    let all = vec![
        (
            "1".to_string(),
            entry("Minuet in G", "J. S. Bach", "Grade 1", &["piano", "exam"]),
        ),
        (
            "2".to_string(),
            entry("Ode to Joy", "Beethoven", "", &["violin"]),
        ),
        (
            "3".to_string(),
            entry("Étude No. 1", "Chopin", "Grade 8", &[]),
        ),
    ];
    let ids = |q: &str| {
        library::search(&all, q)
            .into_iter()
            .map(|(id, _)| id.as_str())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids("minuet"), ["1"]);
    assert_eq!(ids("BACH exam"), ["1"]);
    assert_eq!(ids("grade"), ["1", "3"]);
    assert_eq!(ids("étude"), ["3"]);
    assert_eq!(ids("violin joy"), ["2"]);
    assert_eq!(ids(""), ["1", "2", "3"]);
    assert!(ids("bach violin").is_empty());
}

#[test]
fn searching_1000_scores_takes_under_100_ms() {
    let all: Vec<(String, Entry)> = (0..1000)
        .map(|i| {
            (
                i.to_string(),
                entry(
                    &format!("Piece number {i}"),
                    &format!("Composer {}", i % 37),
                    &format!("Folder {}", i % 12),
                    &["practice", "exam"],
                ),
            )
        })
        .collect();
    let t = std::time::Instant::now();
    let found = library::search(&all, "composer 5 exam");
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    assert!(!found.is_empty());
    assert!(ms < 100.0, "{ms} ms");
}

#[test]
fn folders_tags_and_setlists_are_saved() {
    let dir = temp("organize");
    let store = Store::open(&dir.join("db")).unwrap();
    let (id, mut e) =
        library::import(&store, &dir, "ties.musicxml", &fixture("ties.musicxml")).unwrap();
    library::save_folder(&store, "Exam pieces").unwrap();
    library::save_folder(&store, "Warm-ups").unwrap();
    assert_eq!(
        library::load_folders(&store).unwrap(),
        ["Exam pieces", "Warm-ups"]
    );
    e.folder = "Exam pieces".into();
    e.tags = vec!["slow".into(), "legato".into()];
    library::save_entry(&store, &id, &e).unwrap();
    assert_eq!(library::load_entries(&store).unwrap()[0].1, e);
    let set = Setlist {
        name: "Concert".into(),
        entries: vec![id.clone(), id.clone()],
    };
    library::save_setlist(&store, &set).unwrap();
    assert_eq!(library::load_setlists(&store).unwrap(), vec![set]);
    library::delete(&store, &dir, &id).unwrap();
    assert_eq!(
        library::load_setlists(&store).unwrap()[0].entries,
        Vec::<String>::new(),
        "deleted score leaves setlists"
    );
}

#[test]
fn entries_saved_before_review_mode_still_load() {
    let mut e = entry("A", "", "", &[]);
    e.file = "1-0.mxl".into();
    let text = toml::to_string(&e).unwrap();
    let old = text.replace("kept = []\n", "");
    assert_ne!(old, text);
    let back: Entry = toml::from_str(&old).unwrap();
    assert_eq!(back, e);
    assert_eq!(back.id(), "1-0");
}
