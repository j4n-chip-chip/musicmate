//! Theory Quest (T1.13): the engine from `mm-quest`, plus saving the player's progress.

pub use mm_quest::*;

use crate::{Event, Player, Timbre};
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

/// A player for the sound of an ear gym question, at `rate` samples per second.
///
/// ```
/// use mm_core::quest::{Prompt, Topic, generate, sound};
/// let q = generate(Topic::EarChords, 1);
/// let Prompt::Listen { tones, .. } = q.prompt else { panic!() };
/// let mut player = sound(&tones, 48_000);
/// assert!((0..4800).any(|_| player.next_sample().abs() > 0.01));
/// ```
pub fn sound(tones: &[Tone], rate: u32) -> Player {
    let at = |seconds: f64| (seconds * f64::from(rate)) as u64;
    let events = tones
        .iter()
        .flat_map(|t| {
            t.keys.iter().map(move |&key| Event {
                key,
                start: at(t.start),
                end: at(t.start + t.length),
            })
        })
        .collect();
    Player::new(f64::from(rate), events, Timbre::Organ, 8)
}
