//! T3.6: a recording of chords becomes a chart. How often the names are right
//! is measured in `mm-dsp` (tests/chords.rs).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_core::listen::write_down_names;
use mm_score::{Score, bar_problems};
use mm_test_support::{mix_into, silence};
use mm_theory::midi_to_hz;

const RATE: u32 = 44_100;

/// Each chord is played four times, 0.6 seconds a beat, and dies away.
fn strum(chords: &[[u8; 4]]) -> Vec<f32> {
    let beat = 0.6;
    let mut sound = silence(RATE, chords.len() as f64 * 4.0 * beat + 0.3);
    let one = (beat * f64::from(RATE)) as usize;
    for (i, chord) in chords.iter().enumerate() {
        let tone: Vec<f32> = (0..one)
            .map(|n| {
                let t = n as f64 / f64::from(RATE);
                let wave = |m: &u8| (std::f64::consts::TAU * midi_to_hz(*m) * t).sin();
                (chord.iter().map(wave).sum::<f64>() * 0.15 * (-4.0 * t).exp()) as f32
            })
            .collect();
        for k in 0..4 {
            mix_into(&mut sound[(i * 4 + k) * one..], &tone);
        }
    }
    sound
}

#[test]
fn a_strummed_song_becomes_a_chart_with_names() {
    // C Am F G, one bar each, twice, in B flat: Bb Gm Eb F.
    let four = [
        [46, 58, 62, 65],
        [43, 58, 62, 67],
        [51, 58, 63, 67],
        [41, 57, 60, 65],
    ];
    let sound = strum(&four.repeat(2));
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
