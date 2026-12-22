//! T3.4: from timed notes to a score.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_score::{Hints, Item, Score, TimedNote, bar_problems, write_melody};

/// Notes played one after another: (midi, sixteenths). `None` is a rest.
fn played(tune: &[(Option<u8>, u32)], bpm: f64) -> Vec<TimedNote> {
    let sixteenth = 15.0 / bpm;
    let mut at = 0.0;
    let mut out = Vec::new();
    for (midi, length) in tune {
        let seconds = f64::from(*length) * sixteenth;
        if let Some(midi) = *midi {
            out.push(TimedNote {
                start: at,
                end: at + seconds * 0.95,
                midi,
                unsure: false,
            });
        }
        at += seconds;
    }
    out
}

fn hints(bpm: Option<f64>, beats: u8) -> Hints {
    Hints {
        title: "A & B".into(),
        bpm,
        beats,
    }
}

/// (step and sign, sixteenths) with tied notes joined; "-" is a rest.
fn read(score: &Score) -> Vec<(String, f64)> {
    let mut out: Vec<(String, f64)> = Vec::new();
    for m in &score.parts[0].measures {
        for item in &m.items {
            let Item::Note(n) = item else { continue };
            let length = n.duration.num as f64 / n.duration.den as f64 * 16.0;
            let name = n.pitch.as_ref().map_or("-".to_string(), |p| {
                let sign = match p.alter as i32 {
                    1 => "#",
                    -1 => "b",
                    0 => "",
                    _ => "?",
                };
                format!("{}{sign}{}", p.step, p.octave)
            });
            match out.last_mut() {
                Some(last) if n.tie_stop => last.1 += length,
                _ => out.push((name, length)),
            }
        }
    }
    out
}

fn fifths(score: &Score) -> i8 {
    score.parts[0].measures[0]
        .items
        .iter()
        .find_map(|i| match i {
            Item::Key { fifths, .. } => Some(*fifths),
            _ => None,
        })
        .unwrap()
}

#[test]
fn a_tune_with_ties_rests_and_dots() {
    let s = Some;
    // Bar lines after 12 sixteenths (3/4): the half note at 8 crosses one.
    let tune = [
        (s(67), 6),
        (s(69), 2),
        (s(71), 8),
        (None, 4),
        (s(72), 4),
        (s(74), 1),
        (s(76), 1),
        (s(74), 2),
        (s(67), 8),
    ];
    let (score, bpm) = write_melody(&played(&tune, 90.0), &hints(Some(92.0), 3)).unwrap();
    assert!((bpm - 90.0).abs() < 2.0, "{bpm}");
    assert_eq!(score.title, "A & B");
    assert_eq!(bar_problems(&score), []);
    let got = read(&score);
    let want = [
        ("G4", 6.0),
        ("A4", 2.0),
        ("B4", 8.0),
        ("-", 4.0),
        ("C5", 4.0),
        ("D5", 1.0),
        ("E5", 1.0),
        ("D5", 2.0),
        ("G4", 8.0),
    ];
    let got: Vec<(&str, f64)> = got.iter().map(|(n, l)| (n.as_str(), *l)).collect();
    assert_eq!(got, want);
}

#[test]
fn scales_get_the_right_key_and_names() {
    let steps = |minor: bool| match minor {
        false => [0, 2, 4, 5, 7, 9, 11, 12],
        true => [0, 2, 3, 5, 7, 8, 10, 12],
    };
    for tonic in 55..67_u8 {
        for (minor, up) in [(false, true), (true, true), (false, false), (true, false)] {
            let mut tune: Vec<(Option<u8>, u32)> =
                steps(minor).iter().map(|s| (Some(tonic + s), 4)).collect();
            if !up {
                tune.reverse();
            }
            let (score, _) = write_melody(&played(&tune, 100.0), &hints(None, 4)).unwrap();
            let major = (i32::from(tonic) + if minor { 3 } else { 0 }) % 12;
            let want = (major * 7 + 6) % 12 - 6;
            assert_eq!(
                i32::from(fifths(&score)),
                want,
                "{tonic} minor {minor} up {up}"
            );
            let mut letters: Vec<char> = read(&score)
                .iter()
                .map(|n| n.0.chars().next().unwrap())
                .collect();
            letters.sort_unstable();
            letters.dedup();
            assert_eq!(letters.len(), 7, "every letter once: {:?}", read(&score));
        }
    }
}

#[test]
fn notes_outside_the_key_get_the_usual_name() {
    // A harmonic minor: the raised 7th is G#, not Ab.
    let tune = [69, 71, 72, 74, 76, 77, 80, 81].map(|m| (Some(m), 4));
    let (score, _) = write_melody(&played(&tune, 80.0), &hints(None, 4)).unwrap();
    assert_eq!(fifths(&score), 0);
    assert_eq!(read(&score)[6].0, "G#5");
}

#[test]
fn slowing_down_and_short_or_empty_input_are_fine() {
    let mut notes = played(&[(Some(60), 4); 16], 100.0);
    for n in &mut notes {
        // The last note is 25% slower than the first.
        let slow = |t: f64| t * (1.0 + t / 80.0);
        (n.start, n.end) = (slow(n.start), slow(n.end));
    }
    let (score, _) = write_melody(&notes, &hints(None, 4)).unwrap();
    assert!(
        read(&score).iter().all(|n| n.1 == 4.0),
        "{:?}",
        read(&score)
    );
    assert!(write_melody(&[], &hints(None, 4)).is_err());
    let one = write_melody(&played(&[(Some(127), 4)], 100.0), &hints(None, 0));
    assert!(bar_problems(&one.unwrap().0).is_empty());
    // A very long note goes over many bars.
    let long = write_melody(
        &played(&[(Some(0), 4), (Some(1), 4), (Some(2), 100)], 100.0),
        &hints(Some(100.0), 4),
    );
    let long = long.unwrap().0;
    assert!(bar_problems(&long).is_empty());
    let held = read(&long)[2].1; // whole beats, near 100 sixteenths
    assert!(
        (92.0..=108.0).contains(&held) && held % 4.0 == 0.0,
        "{held}"
    );
}
