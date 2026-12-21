//! `mm-quest`: the Theory Quest engine (T1.12): worlds and levels as data,
//! seeded question generators, mastery gate, placement test, XP, badges,
//! certificates and FSRS spaced review. No screens here.
#![forbid(unsafe_code)]

mod content;
mod play;
mod progress;
mod question;
mod review;
mod rhythm;

pub use content::{Level, Quest, QuestError, World};
pub use play::{Game, Play};
pub use progress::{
    PASS_PERCENT, PLACEMENT_PER_LEVEL, Progress, ROUND_LEN, RoundResult, placement_questions, round,
};
pub use question::{Prompt, Question, Topic, generate, key_name, major_key, note_name};
pub use review::{Card, Grade};
pub use rhythm::{GOOD_MS, Judgement, PERFECT_MS, WINDOW_MS, judge_taps, onsets_ms, rhythm_right};
