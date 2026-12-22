//! T3.6: chord names, on made-up chord progressions.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_core::listen::write_down_names;
use mm_dsp::{HeardChord, beat_times, heard_chords};
use mm_score::{Score, bar_problems};
use mm_synth::{Event, Player, Timbre};
use mm_test_support::{fade, mix_into, silence, white_noise};
use mm_theory::{ChordQuality as Q, midi_to_hz};

const RATE: u32 = 44_100;

type Named = (u8, Q);

/// Progressions in many keys: (chords, beats each).
fn progressions() -> Vec<(Vec<Named>, usize)> {
    let base: [(&[Named], usize); 8] = [
        (
            &[(0, Q::Major), (7, Q::Major), (9, Q::Minor), (5, Q::Major)],
            4,
        ),
        (
            &[
                (2, Q::Minor7),
                (7, Q::Dominant7),
                (0, Q::Major7),
                (0, Q::Major7),
            ],
            4,
        ),
        (
            &[(9, Q::Minor), (5, Q::Major), (0, Q::Major), (7, Q::Major)],
            2,
        ),
        (
            &[
                (0, Q::Major),
                (9, Q::Minor),
                (2, Q::Minor),
                (7, Q::Dominant7),
            ],
            2,
        ),
        (
            &[
                (9, Q::Minor),
                (2, Q::Minor),
                (4, Q::Dominant7),
                (9, Q::Minor),
            ],
            4,
        ),
        (
            &[
                (0, Q::Dominant7),
                (5, Q::Dominant7),
                (7, Q::Dominant7),
                (0, Q::Dominant7),
            ],
            4,
        ),
        (
            &[
                (0, Q::Major),
                (11, Q::Diminished),
                (9, Q::Minor),
                (4, Q::Minor),
            ],
            2,
        ),
        (
            &[(0, Q::Major), (5, Q::Major), (7, Q::Major), (0, Q::Major)],
            1,
        ),
    ];
    let mut all = Vec::new();
    for (i, (chords, beats)) in base.iter().enumerate() {
        for k in 0..3 {
            let up = ((i * 5 + k * 4) % 12) as u8;
            let moved = chords.iter().map(|(r, q)| ((r + up) % 12, *q));
            all.push((moved.collect::<Vec<_>>().repeat(2), *beats));
        }
    }
    all
}

/// The chord as it is often played: a low root and the chord above it, turned
/// around in different ways.
fn voicing((root, quality): Named, turn: usize) -> Vec<u8> {
    let steps = HeardChord { root, quality }.steps();
    let low = 40 + (root + 8) % 12; // E2 to D#3
    let mut notes = vec![low];
    for (i, s) in steps.iter().enumerate() {
        let octave = if i < turn % steps.len() { 24 } else { 12 };
        notes.push(low + s + octave);
    }
    notes
}

#[derive(Clone, Copy, Debug)]
enum How {
    Held(Timbre),
    Strummed,
    Broken,
}

fn plucked(sound: &mut [f32], start: f64, seconds: f64, midi: u8, detune: f64) {
    let from = (start * f64::from(RATE)) as usize;
    let hz = midi_to_hz(midi) * 2_f64.powf(detune / 1200.0);
    let mut tone: Vec<f32> = (0..(seconds * f64::from(RATE)) as usize)
        .map(|i| {
            let t = i as f64 / f64::from(RATE);
            (1..=6)
                .map(|n| {
                    let n = f64::from(n);
                    (std::f64::consts::TAU * hz * n * t).sin() * (-1.5 * n * t).exp() / n
                })
                .sum::<f64>() as f32
                * 0.12
        })
        .collect();
    fade(&mut tone, RATE, 0.004, 0.02);
    mix_into(&mut sound[from..], &tone);
}

fn render(chords: &[Named], beats: usize, beat: f64, how: How) -> Vec<f32> {
    let total = (chords.len() * beats) as f64 * beat;
    let mut sound = silence(RATE, total + 0.3);
    let mut events = Vec::new();
    for (i, c) in chords.iter().enumerate() {
        let start = (i * beats) as f64 * beat;
        let notes = voicing(*c, i);
        match how {
            How::Held(_) => events.extend(notes.iter().map(|key| Event {
                key: *key,
                start: (start * f64::from(RATE)) as u64,
                end: ((start + beats as f64 * beat * 0.97) * f64::from(RATE)) as u64,
            })),
            How::Strummed => {
                for b in 0..beats {
                    for (s, n) in notes.iter().enumerate() {
                        let at = start + b as f64 * beat + s as f64 * 0.012;
                        plucked(&mut sound, at, beat * 0.95, *n, 20.0);
                    }
                }
            }
            How::Broken => {
                let mut notes = notes;
                notes.remove(1); // the root is already in the bass
                for b in 0..beats * 2 {
                    let at = start + b as f64 * beat / 2.0;
                    let left = (i + 1) as f64 * beats as f64 * beat - at;
                    let n = notes[b % notes.len()];
                    plucked(&mut sound, at, left * 0.95, n, -15.0);
                }
            }
        }
    }
    if let How::Held(timbre) = how {
        let mut player = Player::new(f64::from(RATE), events, timbre, 8);
        sound.iter_mut().for_each(|s| *s = player.next_sample());
    }
    let hiss = white_noise(RATE, sound.len() as f64 / f64::from(RATE), -50.0, 7);
    mix_into(&mut sound, &hiss);
    sound
}

/// Share of the time the right chord is named, in percent.
fn score(how: How, known: bool) -> f64 {
    let (mut right, mut all) = (0.0, 0.0);
    let mut wrong = Vec::new();
    for (i, (chords, beats)) in progressions().iter().enumerate() {
        if matches!(how, How::Broken) && *beats < 2 {
            continue; // too few notes to be a chord
        }
        let bpm = [80.0, 100.0, 120.0][i % 3];
        let beat = 60.0 / bpm;
        let sound = render(chords, *beats, beat, how);
        let times = beat_times(&sound, RATE, known.then_some(bpm));
        let found = heard_chords(&sound, RATE, &times, 4);
        // Compare in time, so a wrong speed doesn't matter here.
        for t in 0..chords.len() * beats * 4 {
            let time = (t as f64 + 0.5) * beat / 4.0;
            let want = chords[t / 4 / beats];
            let at = times.partition_point(|b| *b <= time);
            let got = at.checked_sub(1).and_then(|a| found[a]);
            let got = got.map(|g| (g.root, g.quality));
            all += 1.0;
            if got == Some(want) {
                right += 1.0;
            } else {
                wrong.push((i, want, got));
            }
        }
    }
    wrong.dedup();
    let percent = 100.0 * right / all;
    println!("{how:?}, speed known {known}: {percent:.1}% {wrong:?}");
    percent
}

#[test]
fn held_organ_chords_are_at_least_90_percent_right() {
    assert!(score(How::Held(Timbre::Organ), true) >= 90.0);
}

#[test]
fn held_string_chords_are_at_least_90_percent_right() {
    assert!(score(How::Held(Timbre::Cello), true) >= 90.0);
}

#[test]
fn strummed_chords_are_at_least_90_percent_right() {
    assert!(score(How::Strummed, false) >= 90.0);
}

#[test]
fn broken_chords_are_at_least_90_percent_right() {
    assert!(score(How::Broken, false) >= 90.0);
}

#[test]
fn a_strummed_song_becomes_a_chart_with_names() {
    // C Am F G, one bar each, twice, in B flat: Bb Gm Eb F.
    let chords = [(10, Q::Major), (7, Q::Minor), (3, Q::Major), (5, Q::Major)].repeat(2);
    let sound = render(&chords, 4, 0.6, How::Strummed);
    let all = mm_core::instruments().unwrap();
    let pick = |name: &str| all.iter().find(|i| i.name == name).unwrap();
    let names = |xml: &str| -> Vec<String> {
        xml.split("<harmony")
            .skip(1)
            .map(|h| {
                let tag = |t: &str| {
                    h.split(&format!("<{t}>"))
                        .nth(1)
                        .map(|x| x.split('<').next().unwrap())
                };
                let alter = tag("root-alter").map_or("", |a| if a == "1" { "#" } else { "b" });
                let kind = h
                    .split("text=\"")
                    .nth(1)
                    .unwrap()
                    .split('"')
                    .next()
                    .unwrap();
                format!("{}{alter}{kind}", tag("root-step").unwrap())
            })
            .collect()
    };
    let written = write_down_names(&sound, RATE, pick("Guitar"), None, 4, "Song").unwrap();
    assert!((98..=102).contains(&written.bpm), "{}", written.bpm);
    assert_eq!(
        names(&written.xml),
        ["Bb", "Gm", "Eb", "F", "Bb", "Gm", "Eb", "F"]
    );
    let score = Score::from_musicxml(&written.xml).unwrap();
    assert_eq!(bar_problems(&score), []);
    assert_eq!(score.parts[0].measures.len(), 8);
    assert_eq!(score.start(0).fifths, -2);
    // A clarinet player reads the names a whole step higher.
    let clarinet = write_down_names(&sound, RATE, pick("Clarinet in Bb"), None, 4, "Song").unwrap();
    assert_eq!(names(&clarinet.xml)[..4], ["C", "Am", "F", "G"]);
}
