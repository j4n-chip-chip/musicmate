//! A player's progress: mastery gate, XP, badges, certificates, placement
//! test and spaced review.

use crate::content::Quest;
use crate::question::{Question, generate};
use crate::review::{Card, Grade};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A level is passed with at least this many answers right.
pub const PASS_PERCENT: u8 = 80;
/// Questions in one round (about 3–5 minutes).
pub const ROUND_LEN: usize = 10;
/// Placement questions per level.
pub const PLACEMENT_PER_LEVEL: usize = 2;

/// Everything saved about one player.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    /// Best score in percent per level id.
    pub best: BTreeMap<String, u8>,
    /// Experience points.
    pub xp: u32,
    /// Badges: "level:<id>" for each passed level, "world:<n>" for each
    /// finished world (its certificate, n from 1).
    pub badges: Vec<String>,
    /// Review state per passed level.
    pub cards: BTreeMap<String, Card>,
}

/// What a finished round gave.
#[derive(Debug, Clone, PartialEq)]
pub struct RoundResult {
    /// Score in percent.
    pub percent: u8,
    /// At least [`PASS_PERCENT`].
    pub passed: bool,
    /// XP earned.
    pub xp: u32,
    /// Badges earned now.
    pub new_badges: Vec<String>,
}

/// The questions of one round: `ROUND_LEN` questions of the level's topic.
///
/// ```
/// let q = mm_quest::Quest::builtin().unwrap();
/// let level = &q.worlds[0].levels[0];
/// assert_eq!(mm_quest::round(level, 1).len(), mm_quest::ROUND_LEN);
/// ```
pub fn round(level: &crate::content::Level, seed: u64) -> Vec<Question> {
    (0..ROUND_LEN as u64)
        .map(|i| generate(level.topic, seed.wrapping_mul(31).wrapping_add(i)))
        .collect()
}

/// The placement test: a few questions from every level, as (level id, question).
pub fn placement_questions(quest: &Quest, seed: u64) -> Vec<(String, Question)> {
    quest
        .levels()
        .flat_map(|l| {
            (0..PLACEMENT_PER_LEVEL as u64)
                .map(move |i| (l.id.clone(), generate(l.topic, seed.wrapping_add(i))))
        })
        .collect()
}

impl Progress {
    /// Is the level passed?
    pub fn passed(&self, id: &str) -> bool {
        self.best.get(id).is_some_and(|&p| p >= PASS_PERCENT)
    }

    /// Levels the player may play: the first, and each one after a passed level.
    ///
    /// ```
    /// let q = mm_quest::Quest::builtin().unwrap();
    /// assert_eq!(mm_quest::Progress::default().unlocked(&q), ["w1-treble"]);
    /// ```
    pub fn unlocked<'a>(&self, quest: &'a Quest) -> Vec<&'a str> {
        let mut open = Vec::new();
        let mut previous_passed = true;
        for l in quest.levels() {
            if previous_passed {
                open.push(l.id.as_str());
            }
            previous_passed = self.passed(&l.id);
        }
        open
    }

    /// Record a round: best score, XP (10 per right answer, 50 for a first
    /// pass), badges, the world certificate, and the review card.
    pub fn finish_round(
        &mut self,
        quest: &Quest,
        level_id: &str,
        correct: usize,
        total: usize,
        today: i64,
    ) -> RoundResult {
        let percent = u8::try_from(correct.min(total) * 100 / total.max(1)).unwrap_or(0);
        let passed = percent >= PASS_PERCENT;
        let first_pass = passed && !self.passed(level_id);
        let xp =
            u32::try_from(correct.min(total)).unwrap_or(0) * 10 + if first_pass { 50 } else { 0 };
        self.xp += xp;
        let best = self.best.entry(level_id.to_string()).or_insert(0);
        *best = (*best).max(percent);
        let grade = Grade::from_percent(percent);
        if let Some(card) = self.cards.get_mut(level_id) {
            card.review(grade, today);
        } else if passed {
            self.cards
                .insert(level_id.to_string(), Card::new(grade, today));
        }
        let mut new_badges = Vec::new();
        if first_pass {
            new_badges.push(format!("level:{level_id}"));
        }
        for (n, w) in quest.worlds.iter().enumerate() {
            let badge = format!("world:{}", n + 1);
            if w.levels.iter().all(|l| self.passed(&l.id)) && !self.badges.contains(&badge) {
                new_badges.push(badge);
            }
        }
        self.badges.extend(new_badges.iter().cloned());
        RoundResult {
            percent,
            passed,
            xp,
            new_badges,
        }
    }

    /// Whether the placement test can stop: a world is done and had a mistake,
    /// so the player starts there. `answers` are (level id, right?) in order.
    ///
    /// ```
    /// let q = mm_quest::Quest::builtin().unwrap();
    /// let test = mm_quest::placement_questions(&q, 1);
    /// let wrong: Vec<(String, bool)> = test.iter().map(|(id, _)| (id.clone(), false)).collect();
    /// assert!(!mm_quest::Progress::placement_over(&q, &wrong[..3]));
    /// assert!(mm_quest::Progress::placement_over(&q, &wrong[..12]));
    /// ```
    pub fn placement_over(quest: &Quest, answers: &[(String, bool)]) -> bool {
        quest.worlds.iter().any(|w| {
            let mine = || {
                answers
                    .iter()
                    .filter(|(id, _)| w.levels.iter().any(|l| l.id == *id))
            };
            mine().count() >= w.levels.len() * PLACEMENT_PER_LEVEL && mine().any(|(_, ok)| !ok)
        })
    }

    /// Apply placement answers (level id, right?). Each world whose questions
    /// were all right counts as passed, in order, until one is not. Gives the
    /// index of the world to start in.
    pub fn place(&mut self, quest: &Quest, answers: &[(String, bool)], today: i64) -> usize {
        for (n, w) in quest.worlds.iter().enumerate() {
            let all_right = w.levels.iter().all(|l| {
                let mine: Vec<bool> = answers
                    .iter()
                    .filter(|(id, _)| *id == l.id)
                    .map(|(_, ok)| *ok)
                    .collect();
                !mine.is_empty() && mine.iter().all(|&ok| ok)
            });
            if !all_right {
                return n;
            }
            for l in &w.levels {
                if !self.passed(&l.id) {
                    self.finish_round(quest, &l.id, 1, 1, today);
                }
            }
        }
        quest.worlds.len()
    }

    /// Passed levels due for review today, most overdue first.
    pub fn due_reviews(&self, today: i64) -> Vec<&str> {
        let mut due: Vec<(&str, i64)> = self
            .cards
            .iter()
            .filter(|(_, c)| c.due_day <= today)
            .map(|(id, c)| (id.as_str(), c.due_day))
            .collect();
        due.sort_by_key(|&(_, d)| d);
        due.into_iter().map(|(id, _)| id).collect()
    }
}
