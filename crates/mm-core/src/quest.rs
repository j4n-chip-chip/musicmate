//! Theory Quest (T1.13): the engine from `mm-quest`, plus saving the player's progress.

pub use mm_quest::*;
use mm_store::{Store, StoreError, Table};

const PROGRESS_ID: &str = "me";

/// Save the player's progress.
///
/// ```
/// let dir = std::env::temp_dir().join(format!("mm-quest-doc-{}", std::process::id()));
/// let store = mm_core::Store::open(&dir.join("db")).unwrap();
/// let mut p = mm_core::quest::Progress::default();
/// p.xp = 30;
/// mm_core::quest::save_progress(&store, &p).unwrap();
/// assert_eq!(mm_core::quest::load_progress(&store).unwrap().xp, 30);
/// drop(store);
/// std::fs::remove_dir_all(dir).unwrap();
/// ```
pub fn save_progress(store: &Store, p: &Progress) -> Result<(), StoreError> {
    store.put(Table::QuestProgress, PROGRESS_ID, p)
}

/// The saved progress, or a new player's. See [`save_progress`] for an example.
pub fn load_progress(store: &Store) -> Result<Progress, StoreError> {
    Ok(store
        .get(Table::QuestProgress, PROGRESS_ID)?
        .unwrap_or_default())
}
