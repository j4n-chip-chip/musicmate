#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_quest::*;
use mm_theory::{Clef, Key, Mode, Pitch, Step};
use proptest::prelude::*;

fn right(q: &Question) -> &str {
    &q.choices[q.answer]
}

/// Parse a name like "F#" or "Bb" back into (step, alter).
fn parse(name: &str) -> (Step, i8) {
    let step = Step::ALL
        .into_iter()
        .find(|s| name.starts_with(s.letter()))
        .unwrap();
    let alter = match &name[1..] {
        "" => 0,
        "#" => 1,
        "b" => -1,
        "x" => 2,
        "bb" => -2,
        other => panic!("{other}"),
    };
    (step, alter)
}

fn well_formed(q: &Question) {
    if q.topic != Topic::Rhythm {
        assert!(q.choices.len() >= 2, "{q:?}");
        assert!(q.answer < q.choices.len());
        let mut c = q.choices.clone();
        c.sort();
        c.dedup();
        assert_eq!(c.len(), q.choices.len(), "duplicate choices {q:?}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn staff_note_answers_are_right(seed in any::<u64>(), treble in any::<bool>()) {
        let topic = if treble { Topic::TrebleNotes } else { Topic::BassNotes };
        let q = generate(topic, seed);
        well_formed(&q);
        let Prompt::NoteOnStaff { clef, position, pitch } = q.prompt else { panic!() };
        prop_assert_eq!(clef, if treble { Clef::Treble } else { Clef::Bass });
        // Count lines and spaces up from the bottom line as letter steps.
        let b = clef.bottom_line();
        let steps = (pitch.step() as i32 + 7 * i32::from(pitch.octave())) - (b.step() as i32 + 7 * i32::from(b.octave()));
        prop_assert_eq!(steps, i32::from(position));
        prop_assert_eq!(pitch.alter(), 0);
        prop_assert!((-2..=10).contains(&position));
        prop_assert_eq!(right(&q), pitch.step().letter().to_string());
    }

    #[test]
    fn beat_counts_and_rhythms_add_up(seed in any::<u64>()) {
        let q = generate(Topic::CountBeats, seed);
        well_formed(&q);
        let Prompt::Bar { beats, lengths } = &q.prompt else { panic!() };
        let eighths: u32 = lengths.iter().map(|&l| u32::from(l)).sum();
        prop_assert_eq!(eighths, u32::from(*beats) * 2);
        prop_assert_eq!(right(&q), (eighths / 2).to_string());
        let r = generate(Topic::Rhythm, seed);
        let Prompt::Bar { beats, lengths } = &r.prompt else { panic!() };
        prop_assert!(lengths.iter().all(|l| [1, 2, 3, 4, 6, 8].contains(l)));
        prop_assert_eq!(lengths.iter().map(|&l| u32::from(l)).sum::<u32>(), u32::from(*beats) * 2);
    }

    #[test]
    fn half_steps_are_one_semitone_spelled_the_right_way(seed in any::<u64>()) {
        let q = generate(Topic::SharpsFlats, seed);
        well_formed(&q);
        let Prompt::HalfStep { from, up } = q.prompt else { panic!() };
        let (step, alter) = parse(right(&q));
        let octave = if up && from.step() == Step::B { from.octave() + 1 } else if !up && from.step() == Step::C { from.octave() - 1 } else { from.octave() };
        let to = Pitch::new(step, alter, octave).unwrap();
        prop_assert_eq!(to.midi() - from.midi(), if up { 1 } else { -1 });
        // Up uses sharps, down uses flats (never both).
        let right_way = if up { alter >= 0 } else { alter <= 0 };
        prop_assert!(right_way);
    }

    #[test]
    fn steps_are_measured_in_semitones(seed in any::<u64>()) {
        let q = generate(Topic::Steps, seed);
        well_formed(&q);
        let Prompt::TwoNotes { low, high } = q.prompt else { panic!() };
        let gap = high.midi() - low.midi();
        prop_assert_eq!(right(&q), match gap { 1 => "Half step", 2 => "Whole step", _ => "bad gap" });
    }

    #[test]
    fn major_scales_follow_whole_whole_half(seed in any::<u64>()) {
        let q = generate(Topic::MajorScales, seed);
        well_formed(&q);
        let Prompt::ScaleOf { fifths } = q.prompt else { panic!() };
        let names: Vec<(Step, i8)> = right(&q).split(' ').map(parse).collect();
        prop_assert_eq!(names.len(), 7);
        let key = major_key(fifths).unwrap();
        prop_assert_eq!(names[0], (key.tonic(), key.alter()));
        // Rebuild the pitches upward and check W W H W W W (H back to the tonic).
        let mut octave = 4;
        let mut midis = Vec::new();
        for (i, &(s, a)) in names.iter().enumerate() {
            if i > 0 && (s as i32) < (names[i - 1].0 as i32) { octave += 1; }
            midis.push(Pitch::new(s, a, octave).unwrap().midi());
            if i > 0 { prop_assert_eq!((s as i32 - names[i - 1].0 as i32).rem_euclid(7), 1, "letters in order"); }
        }
        midis.push(midis[0] + 12);
        let gaps: Vec<i32> = midis.windows(2).map(|w| w[1] - w[0]).collect();
        prop_assert_eq!(gaps, vec![2, 2, 1, 2, 2, 2, 1]);
        // Its sharps and flats are the key signature's.
        let accidentals = names.iter().filter(|(_, a)| *a != 0).count();
        prop_assert_eq!(accidentals, usize::from(fifths.unsigned_abs()));
        // Every wrong choice is really wrong.
        for (i, c) in q.choices.iter().enumerate() { if i != q.answer { prop_assert_ne!(c, right(&q)); } }
    }

    #[test]
    fn key_signatures_and_the_circle(seed in any::<u64>()) {
        let q = generate(Topic::KeySignatures, seed);
        well_formed(&q);
        let Prompt::Signature { fifths } = q.prompt else { panic!() };
        let tonic = parse(right(&q).trim_end_matches(" major"));
        let key = Key::new(tonic.0, tonic.1, Mode::Major).unwrap();
        prop_assert_eq!(key.fifths(), fifths);
        prop_assert_eq!(key.signature().len(), usize::from(fifths.unsigned_abs()));
        let c = generate(Topic::CircleOfFifths, seed);
        well_formed(&c);
        let Prompt::NextOnCircle { from, clockwise } = c.prompt else { panic!() };
        let t = parse(right(&c).trim_end_matches(" major"));
        let to = Key::new(t.0, t.1, Mode::Major).unwrap();
        prop_assert_eq!(to.fifths(), if clockwise { from + 1 } else { from - 1 });
        // A fifth up clockwise, a fifth down anticlockwise.
        let from_key = major_key(from).unwrap();
        let a = Pitch::new(from_key.tonic(), from_key.alter(), 4).unwrap().midi();
        let b = Pitch::new(to.tonic(), to.alter(), 4).unwrap().midi();
        prop_assert_eq!((b - a).rem_euclid(12), if clockwise { 7 } else { 5 });
    }
}

#[test]
fn same_seed_same_question() {
    for t in [
        Topic::TrebleNotes,
        Topic::Rhythm,
        Topic::MajorScales,
        Topic::CircleOfFifths,
    ] {
        assert_eq!(generate(t, 42), generate(t, 42));
    }
    assert_ne!(
        generate(Topic::TrebleNotes, 1),
        generate(Topic::TrebleNotes, 2)
    );
}

#[test]
fn content_has_both_worlds_and_every_topic() {
    let q = Quest::builtin().unwrap();
    assert_eq!(q.worlds.len(), 2);
    let topics: Vec<Topic> = q.levels().map(|l| l.topic).collect();
    for t in [
        Topic::TrebleNotes,
        Topic::BassNotes,
        Topic::CountBeats,
        Topic::Rhythm,
        Topic::SharpsFlats,
        Topic::Steps,
        Topic::MajorScales,
        Topic::KeySignatures,
        Topic::CircleOfFifths,
    ] {
        assert!(topics.contains(&t), "{t:?}");
    }
    assert!(
        Quest::parse("[[world]]\nname='x'\n").is_err(),
        "empty world"
    );
    assert!(Quest::parse("[[world]]\nname='x'\n[[world.level]]\nid='a'\nname='a'\ntopic='steps'\nlesson=0\n[[world.level]]\nid='a'\nname='b'\ntopic='steps'\nlesson=0\n").is_err(), "same id");
}

#[test]
fn mastery_gate_unlocks_levels_in_order() {
    let q = Quest::builtin().unwrap();
    let mut p = Progress::default();
    let r = p.finish_round(&q, "w1-treble", 7, 10, 0);
    assert!(!r.passed);
    assert_eq!(p.unlocked(&q), ["w1-treble"]);
    let r = p.finish_round(&q, "w1-treble", 8, 10, 1);
    assert!(r.passed);
    assert_eq!(r.xp, 80 + 50);
    assert_eq!(r.new_badges, ["level:w1-treble"]);
    assert_eq!(p.unlocked(&q), ["w1-treble", "w1-bass"]);
    let again = p.finish_round(&q, "w1-treble", 10, 10, 2);
    assert_eq!(
        (again.xp, again.new_badges.len()),
        (100, 0),
        "no second first-pass bonus"
    );
    assert_eq!(p.xp, 70 + 130 + 100);
}

#[test]
fn finishing_a_world_gives_its_certificate() {
    let q = Quest::builtin().unwrap();
    let mut p = Progress::default();
    let ids: Vec<String> = q.worlds[0].levels.iter().map(|l| l.id.clone()).collect();
    for (i, id) in ids.iter().enumerate() {
        let r = p.finish_round(&q, id, 9, 10, 0);
        assert_eq!(
            r.new_badges.contains(&"world:1".to_string()),
            i == ids.len() - 1
        );
    }
    assert!(p.badges.contains(&"world:1".to_string()));
    assert_eq!(p.unlocked(&q).last(), Some(&"w2-scales"));
}

#[test]
fn placement_all_right_in_world_1_starts_world_2() {
    let q = Quest::builtin().unwrap();
    let test = placement_questions(&q, 5);
    assert_eq!(test.len(), q.levels().count() * PLACEMENT_PER_LEVEL);
    let world1: Vec<&str> = q.worlds[0].levels.iter().map(|l| l.id.as_str()).collect();
    let answers: Vec<(String, bool)> = test
        .iter()
        .map(|(id, _)| (id.clone(), world1.contains(&id.as_str())))
        .collect();
    let mut p = Progress::default();
    assert_eq!(p.place(&q, &answers, 0), 1, "starts in World 2");
    assert!(world1.iter().all(|id| p.passed(id)));
    assert!(p.unlocked(&q).contains(&"w2-scales"));
    assert!(!p.passed("w2-scales"));
    // One wrong answer in World 1 keeps the player there.
    let mut answers = answers;
    answers[0].1 = false;
    assert_eq!(Progress::default().place(&q, &answers, 0), 0);
    // All right everywhere finishes both worlds.
    let all: Vec<(String, bool)> = test.iter().map(|(id, _)| (id.clone(), true)).collect();
    assert_eq!(Progress::default().place(&q, &all, 0), 2);
}

#[test]
fn review_gaps_grow_and_a_lapse_shrinks_them() {
    let mut c = Card::new(Grade::Good, 0);
    let mut gaps = Vec::new();
    for _ in 0..4 {
        let day = c.due_day;
        c.review(Grade::Good, day);
        gaps.push(c.due_day - day);
    }
    assert!(gaps.windows(2).all(|w| w[1] > w[0]), "{gaps:?}");
    let before = c.stability;
    let day = c.due_day;
    c.review(Grade::Again, day);
    assert!(c.stability < before && c.due_day - day < *gaps.last().unwrap());
    assert!((1.0..=10.0).contains(&c.difficulty));
    let q = Quest::builtin().unwrap();
    let mut p = Progress::default();
    p.finish_round(&q, "w1-treble", 9, 10, 0);
    assert!(p.due_reviews(0).is_empty());
    let due = p.cards["w1-treble"].due_day;
    assert_eq!(p.due_reviews(due), ["w1-treble"]);
}
