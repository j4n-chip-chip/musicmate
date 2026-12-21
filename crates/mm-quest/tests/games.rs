//! T1.13: each game's flow, and rhythm judging with simulated taps.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_quest::Judgement::{Early, Good, Late, Miss, Perfect};
use mm_quest::{
    Game, PASS_PERCENT, Play, Progress, Quest, ROUND_LEN, Topic, judge_taps, onsets_ms,
    rhythm_right, round,
};

/// Play a whole round of `level_id`, answering right when `right(i)`.
fn play_round(level_id: &str, right: impl Fn(usize) -> bool) -> (Play, Progress) {
    let quest = Quest::builtin().unwrap();
    let level = quest.levels().find(|l| l.id == level_id).unwrap();
    let mut play = Play::new(round(level, 7));
    let mut i = 0;
    while let Some(q) = play.current().cloned() {
        assert_eq!(play.answered(), None);
        let ok = right(i);
        if q.topic.game() == Game::RhythmRunner {
            assert!(q.choices.is_empty(), "rhythm is tapped, not picked");
            play.mark(ok);
        } else {
            let pick = if ok {
                q.answer
            } else {
                (q.answer + 1) % q.choices.len()
            };
            assert_eq!(play.pick(pick), ok);
            // A second tap on the same question changes nothing.
            play.pick(q.answer);
        }
        assert_eq!(play.answered(), Some(ok));
        play.next();
        i += 1;
    }
    assert!(play.done());
    assert_eq!(play.results().len(), ROUND_LEN);
    assert_eq!(
        play.results().iter().filter(|r| **r).count(),
        play.correct()
    );
    assert_eq!(play.position(), ROUND_LEN);
    let mut progress = Progress::default();
    progress.finish_round(&quest, level_id, play.correct(), play.total(), 0);
    (play, progress)
}

#[test]
fn every_game_has_a_level_and_plays_to_the_end() {
    let quest = Quest::builtin().unwrap();
    for game in [
        Game::NoteCatcher,
        Game::RhythmRunner,
        Game::KeyBuilder,
        Game::CircleOfFifths,
        Game::Quiz,
    ] {
        let level = quest
            .levels()
            .find(|l| l.topic.game() == game)
            .unwrap_or_else(|| panic!("{game:?}"));
        let (play, progress) = play_round(&level.id, |_| true);
        assert_eq!(play.correct(), ROUND_LEN, "{game:?}");
        assert!(progress.passed(&level.id), "{game:?}");
        let (play, progress) = play_round(&level.id, |i| i % 2 == 0);
        assert_eq!(play.correct(), ROUND_LEN / 2, "{game:?}");
        assert!(
            !progress.passed(&level.id),
            "{game:?} half right is below {PASS_PERCENT}%"
        );
    }
}

#[test]
fn next_waits_for_an_answer() {
    let quest = Quest::builtin().unwrap();
    let mut play = Play::new(round(&quest.worlds[0].levels[0], 1));
    play.next();
    assert_eq!(play.position(), 0);
}

#[test]
fn games_match_topics() {
    assert_eq!(Topic::TrebleNotes.game(), Game::NoteCatcher);
    assert_eq!(Topic::Rhythm.game(), Game::RhythmRunner);
    assert_eq!(Topic::KeySignatures.game(), Game::KeyBuilder);
    assert_eq!(Topic::CircleOfFifths.game(), Game::CircleOfFifths);
    assert_eq!(Topic::Steps.game(), Game::Quiz);
}

#[test]
fn onsets_follow_the_note_lengths() {
    // 4/4 at 120 BPM: an eighth is 250 ms.
    assert_eq!(
        onsets_ms(&[1, 1, 2, 4], 120.0),
        vec![0.0, 250.0, 500.0, 1000.0]
    );
    // Dotted quarter then eighth at 60 BPM.
    assert_eq!(onsets_ms(&[3, 1], 60.0), vec![0.0, 1500.0]);
}

#[test]
fn simulated_taps_are_judged_by_their_window() {
    let notes = [0.0, 500.0, 1000.0, 1500.0, 2000.0];
    let taps = [10.0, 430.0, 1150.0, 1880.0];
    let (j, extra) = judge_taps(&notes, &taps);
    // 1880 is 120 ms early for the last note, too far from 1500.
    assert_eq!(j, vec![Perfect, Good, Late, Miss, Early]);
    assert_eq!(extra, 0);
    assert!(!rhythm_right(&j, extra));
}

#[test]
fn perfect_taps_pass_and_extra_taps_fail() {
    let notes = onsets_ms(&[2, 2, 2, 2], 90.0);
    let on_time: Vec<f64> = notes.iter().map(|t| t + 20.0).collect();
    let (j, extra) = judge_taps(&notes, &on_time);
    assert!(rhythm_right(&j, extra));
    let mut too_many = on_time.clone();
    too_many.push(notes[1] + 330.0);
    let (j, extra) = judge_taps(&notes, &too_many);
    assert_eq!(extra, 1);
    assert!(!rhythm_right(&j, extra));
}

#[test]
fn edges_of_each_window() {
    assert_eq!(judge_taps(&[0.0], &[50.0]).0, vec![Perfect]);
    assert_eq!(judge_taps(&[0.0], &[-100.0]).0, vec![Good]);
    assert_eq!(judge_taps(&[0.0], &[-200.0]).0, vec![Early]);
    assert_eq!(judge_taps(&[0.0], &[200.1]), (vec![Miss], 1));
}
