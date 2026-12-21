//! Worlds and levels, read from `content/quest.toml`.

use crate::question::Topic;
use serde::Deserialize;

/// All of Theory Quest.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Quest {
    /// Worlds in order.
    #[serde(rename = "world")]
    pub worlds: Vec<World>,
}

/// A world: a group of levels with a certificate at the end.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct World {
    /// Name shown on the map.
    pub name: String,
    /// Levels in order.
    #[serde(rename = "level")]
    pub levels: Vec<Level>,
}

/// One level.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Level {
    /// Unique id, kept in saved progress.
    pub id: String,
    /// Name shown on the map.
    pub name: String,
    /// What it asks.
    pub topic: Topic,
    /// The owner's lesson number, 0 if not linked yet.
    pub lesson: u16,
}

/// Why the content could not be read.
#[derive(Debug, thiserror::Error)]
pub enum QuestError {
    /// Not valid TOML for a quest.
    #[error("quest.toml: {0}")]
    Toml(#[from] toml::de::Error),
    /// Two levels share an id, or a world is empty.
    #[error("quest.toml: {0}")]
    Bad(String),
}

impl Quest {
    /// The built-in quest.
    ///
    /// ```
    /// assert!(mm_quest::Quest::builtin().unwrap().worlds.len() >= 2);
    /// ```
    pub fn builtin() -> Result<Quest, QuestError> {
        Quest::parse(include_str!("../../../content/quest.toml"))
    }

    /// Read quest content from TOML text.
    pub fn parse(text: &str) -> Result<Quest, QuestError> {
        let q: Quest = toml::from_str(text)?;
        let mut seen = std::collections::HashSet::new();
        for w in &q.worlds {
            if w.levels.is_empty() {
                return Err(QuestError::Bad(format!("{} has no levels", w.name)));
            }
            for l in &w.levels {
                if !seen.insert(l.id.as_str()) {
                    return Err(QuestError::Bad(format!("level id {} used twice", l.id)));
                }
            }
        }
        Ok(q)
    }

    /// Every level in play order.
    pub fn levels(&self) -> impl Iterator<Item = &Level> {
        self.worlds.iter().flat_map(|w| &w.levels)
    }
}
