//! T3.3: earlier versions, and saves that are cut off.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use mm_core::library::{Entry, delete, import, load_entries, musicxml_text, save_music};
use mm_core::versions::{list, restore};
use mm_store::Store;

/// Tells the test program to be the one that is killed.
const VICTIM: &str = "MM_TEST_SAVE_FOREVER";

fn folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mm-versions-{name}-{}", std::process::id()))
}

fn titled(n: usize) -> String {
    let notes = "<note><rest/><duration>4</duration></note>".repeat(2000);
    format!(
        "<score-partwise version=\"4.0\"><work><work-title>take {n}</work-title></work>\
         <part id=\"P1\"><measure number=\"1\">{notes}</measure></part></score-partwise>"
    )
}

/// The title of a score file, after reading all of it.
fn title(xml: &str) -> String {
    let score = mm_score::Score::from_musicxml(xml).unwrap();
    assert_eq!(score.parts[0].measures[0].items.len(), 2000);
    score.title
}

#[test]
fn any_version_comes_back_and_the_first_is_never_lost() {
    for name in ["a.musicxml", "a.mxl"] {
        let dir = folder(name);
        let store = Store::open(&dir.join("t.db")).unwrap();
        let first = mm_score::Score::from_musicxml(&titled(0)).unwrap();
        let bytes = match name {
            "a.mxl" => first.to_mxl().unwrap(),
            _ => first.to_musicxml().into_bytes(),
        };
        let (id, e) = import(&store, &dir, name, &bytes).unwrap();
        assert!(list(&dir, &e).is_empty());
        for n in 1..=105 {
            save_music(&dir, &e, &titled(n)).unwrap();
        }
        let old = list(&dir, &e);
        assert_eq!(old.len(), 101);
        assert!(old.is_sorted_by(|a, b| a.until > b.until));
        assert_eq!(title(&restore(&e, &old[0]).unwrap()), "take 104");
        assert_eq!(title(&restore(&e, &old[100]).unwrap()), "take 0");

        // Bringing one back keeps what was there.
        save_music(&dir, &e, &restore(&e, &old[2]).unwrap()).unwrap();
        assert_eq!(title(&musicxml_text(&dir, &e).unwrap()), "take 102");
        assert_eq!(title(&restore(&e, &list(&dir, &e)[0]).unwrap()), "take 105");

        delete(&store, &dir, &id).unwrap();
        assert!(list(&dir, &e).is_empty());
        drop(store);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

fn only_entry(dir: &Path) -> Entry {
    let store = Store::open(&dir.join("t.db")).unwrap();
    load_entries(&store).unwrap().remove(0).1
}

/// Not a test by itself: the next test starts it as its own program.
#[test]
fn save_forever() {
    let Some(dir) = std::env::var_os(VICTIM).map(PathBuf::from) else {
        return;
    };
    let e = only_entry(&dir);
    for n in 1..=usize::MAX {
        save_music(&dir, &e, &titled(n)).unwrap();
    }
}

#[test]
fn a_kill_during_a_save_never_breaks_the_score() {
    let dir = folder("kill");
    let store = Store::open(&dir.join("t.db")).unwrap();
    import(&store, &dir, "a.musicxml", titled(0).as_bytes()).unwrap();
    drop(store);
    let e = only_entry(&dir);
    for round in 0..15 {
        let before = list(&dir, &e).len();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "save_forever"])
            .env(VICTIM, &dir)
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        // Wait until it is really saving, then kill it at an odd moment.
        for _ in 0..1000 {
            if list(&dir, &e).len() > before.min(100) || round > 5 {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(60 + round * 7));
        child.kill().unwrap();
        child.wait().unwrap();

        assert!(title(&musicxml_text(&dir, &e).unwrap()).starts_with("take "));
        // Only the newest can have been cut off by this kill.
        for v in list(&dir, &e).iter().take(2) {
            assert!(title(&restore(&e, v).unwrap()).starts_with("take "));
        }
    }
    assert!(list(&dir, &e).len() > 1, "the other program never saved");
    // And the next save works.
    save_music(&dir, &e, &titled(7)).unwrap();
    assert_eq!(title(&musicxml_text(&dir, &e).unwrap()), "take 7");
    std::fs::remove_dir_all(dir).unwrap();
}
