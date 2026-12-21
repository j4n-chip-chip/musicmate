//! Spaced review of passed levels with FSRS-4.5 (the free spaced-repetition
//! scheduler), so old topics come back just before they are forgotten.

use serde::{Deserialize, Serialize};

/// FSRS-4.5 default weights.
const W: [f64; 17] = [
    0.4872, 1.4003, 3.7145, 13.8206, 5.1618, 1.2298, 0.8975, 0.031, 1.6474, 0.1367, 1.0461, 2.1072,
    0.0793, 0.3246, 1.587, 0.2272, 2.8755,
];
const DECAY: f64 = -0.5;
const FACTOR: f64 = 19.0 / 81.0;

/// How well a review went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grade {
    /// Forgotten.
    Again = 1,
    /// Remembered with effort.
    Hard = 2,
    /// Remembered.
    Good = 3,
    /// Easy.
    Easy = 4,
}

impl Grade {
    /// The grade for a round score in percent.
    ///
    /// ```
    /// assert_eq!(mm_quest::Grade::from_percent(85), mm_quest::Grade::Good);
    /// ```
    pub fn from_percent(p: u8) -> Grade {
        match p {
            0..50 => Grade::Again,
            50..80 => Grade::Hard,
            80..95 => Grade::Good,
            _ => Grade::Easy,
        }
    }

    fn g(self) -> f64 {
        f64::from(self as u8)
    }
}

/// Memory state of one level.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Card {
    /// Days until recall drops to 90%.
    pub stability: f64,
    /// 1 (easy) to 10 (hard).
    pub difficulty: f64,
    /// Day of the last review (days since 1970-01-01).
    pub last_day: i64,
    /// Day the next review is due.
    pub due_day: i64,
}

fn initial_difficulty(g: Grade) -> f64 {
    (W[4] - (g.g() - 3.0) * W[5]).clamp(1.0, 10.0)
}

fn interval(stability: f64) -> i64 {
    // With 90% wanted recall, FSRS's next interval equals the stability.
    (stability.round() as i64).max(1)
}

impl Card {
    /// A card after its first result.
    ///
    /// ```
    /// use mm_quest::{Card, Grade};
    /// let mut c = Card::new(Grade::Good, 100);
    /// let first = c.due_day;
    /// c.review(Grade::Good, first);
    /// assert!(c.due_day - first > first - 100, "gaps grow");
    /// ```
    pub fn new(g: Grade, today: i64) -> Card {
        let stability = W[g as usize - 1];
        Card {
            stability,
            difficulty: initial_difficulty(g),
            last_day: today,
            due_day: today + interval(stability),
        }
    }

    /// Chance of remembering after `days`.
    pub fn retrievability(&self, days: i64) -> f64 {
        (1.0 + FACTOR * (days.max(0) as f64) / self.stability).powf(DECAY)
    }

    /// Record a review.
    pub fn review(&mut self, g: Grade, today: i64) {
        let r = self.retrievability(today - self.last_day);
        let (s, d) = (self.stability, self.difficulty);
        self.stability = if g == Grade::Again {
            W[11] * d.powf(-W[12]) * ((s + 1.0).powf(W[13]) - 1.0) * (W[14] * (1.0 - r)).exp()
        } else {
            let hard = if g == Grade::Hard { W[15] } else { 1.0 };
            let easy = if g == Grade::Easy { W[16] } else { 1.0 };
            s * (W[8].exp()
                * (11.0 - d)
                * s.powf(-W[9])
                * ((W[10] * (1.0 - r)).exp() - 1.0)
                * hard
                * easy
                + 1.0)
        }
        .max(0.1);
        let next_d = d - W[6] * (g.g() - 3.0);
        self.difficulty =
            (W[7] * initial_difficulty(Grade::Good) + (1.0 - W[7]) * next_d).clamp(1.0, 10.0);
        self.last_day = today;
        self.due_day = today + interval(self.stability);
    }
}
