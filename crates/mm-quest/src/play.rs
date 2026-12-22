//! One round being played: which question is up, what was answered, the score.
//! The screens only draw this.

use crate::question::{Question, Topic};

/// Which game a topic is played as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Game {
    /// Name the note on the staff.
    NoteCatcher,
    /// Tap the bar in time.
    RhythmRunner,
    /// Pick the right scale or key.
    KeyBuilder,
    /// Step around the circle of fifths.
    CircleOfFifths,
    /// Plain question and choices.
    Quiz,
    /// Listen, then pick.
    EarGym,
    /// Find the mistake in four-part writing.
    Workshop,
}

impl Topic {
    /// The game this topic is played as.
    ///
    /// ```
    /// assert_eq!(mm_quest::Topic::BassNotes.game(), mm_quest::Game::NoteCatcher);
    /// ```
    pub fn game(self) -> Game {
        match self {
            Topic::TrebleNotes | Topic::BassNotes => Game::NoteCatcher,
            Topic::Rhythm => Game::RhythmRunner,
            Topic::MajorScales | Topic::KeySignatures => Game::KeyBuilder,
            Topic::CircleOfFifths => Game::CircleOfFifths,
            Topic::MinorKeys | Topic::RelativeKeys | Topic::MinorScales => Game::KeyBuilder,
            Topic::EarRhythm
            | Topic::EarIntervals
            | Topic::EarChords
            | Topic::EarScales
            | Topic::EarMelody => Game::EarGym,
            Topic::VoiceParallels | Topic::VoiceRanges | Topic::LeadingTones => Game::Workshop,
            _ => Game::Quiz,
        }
    }
}

/// A round in progress.
///
/// ```
/// let q = mm_quest::Quest::builtin().unwrap();
/// let mut play = mm_quest::Play::new(mm_quest::round(&q.worlds[0].levels[0], 1));
/// let right = play.current().unwrap().answer;
/// assert!(play.pick(right));
/// play.next();
/// assert_eq!((play.correct(), play.position()), (1, 1));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Play {
    questions: Vec<Question>,
    index: usize,
    correct: usize,
    answered: Option<bool>,
    results: Vec<bool>,
}

impl Play {
    /// Start a round.
    pub fn new(questions: Vec<Question>) -> Play {
        Play {
            questions,
            index: 0,
            correct: 0,
            answered: None,
            results: Vec::new(),
        }
    }

    /// The question now showing, or `None` when the round is over.
    pub fn current(&self) -> Option<&Question> {
        self.questions.get(self.index)
    }

    /// Answer the current question by choice. Gives whether it was right.
    /// A second answer to the same question changes nothing.
    pub fn pick(&mut self, choice: usize) -> bool {
        let right = self.current().is_some_and(|q| q.answer == choice);
        self.mark(right)
    }

    /// Answer the current question as right or wrong (rhythm is judged outside).
    pub fn mark(&mut self, right: bool) -> bool {
        if self.answered.is_some() || self.current().is_none() {
            return self.answered.unwrap_or(false);
        }
        self.answered = Some(right);
        self.results.push(right);
        if right {
            self.correct += 1;
        }
        right
    }

    /// Was the current question answered, and was it right?
    pub fn answered(&self) -> Option<bool> {
        self.answered
    }

    /// Go to the next question (only after this one is answered).
    pub fn next(&mut self) {
        if self.answered.take().is_some() {
            self.index += 1;
        }
    }

    /// The round is over.
    pub fn done(&self) -> bool {
        self.index >= self.questions.len()
    }

    /// Right answers so far.
    pub fn correct(&self) -> usize {
        self.correct
    }

    /// Questions finished so far.
    pub fn position(&self) -> usize {
        self.index
    }

    /// Right or wrong for each answered question, in order.
    pub fn results(&self) -> &[bool] {
        &self.results
    }

    /// Questions in the round.
    pub fn total(&self) -> usize {
        self.questions.len()
    }
}
