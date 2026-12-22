//! T3.4 golden tests: made-up players, with known notes.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_core::instruments;
use mm_core::listen::{ListenError, write_down};
use mm_score::{Item, Score};
use mm_test_support::{fade, mix_into, saw, silence, vibrato, white_noise};
use mm_theory::{Instrument, midi_to_hz};

const RATE: u32 = 48_000;

fn instrument(name: &str) -> Instrument {
    let all = instruments().unwrap();
    all.into_iter().find(|i| i.name == name).unwrap()
}

/// Small random numbers, the same every time.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }
    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[(self.next() * from.len() as f64) as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Player {
    /// Held notes with vibrato, little space between them.
    Bow,
    /// Rich, steady notes.
    Wind,
    /// Loud start, then fading.
    Pluck,
}

/// Play (midi, sixteenths) with uneven timing, `cents` out of tune, in a noisy room.
fn play(tune: &[(u8, u32)], bpm: f64, player: Player, cents: f64, dice: &mut Dice) -> Vec<f32> {
    let mut sound = silence(RATE, 0.4);
    for (midi, length) in tune {
        let seconds = f64::from(*length) * 15.0 / bpm * (1.0 + 0.06 * (dice.next() - 0.5));
        let hz = midi_to_hz(*midi) * 2_f64.powf(cents / 1200.0);
        let mut note = match player {
            Player::Bow => {
                let mut n = vibrato(hz, RATE, seconds, 0.3, 25.0, 5.5);
                mix_into(&mut n, &vibrato(hz * 2.0, RATE, seconds, 0.15, 25.0, 5.5));
                n
            }
            Player::Wind | Player::Pluck => saw(hz, RATE, seconds, 0.4, 8),
        };
        match player {
            Player::Bow => fade(&mut note, RATE, 0.03, 0.03),
            Player::Wind => fade(&mut note, RATE, 0.02, 0.05),
            Player::Pluck => {
                for (i, s) in note.iter_mut().enumerate() {
                    *s *= (-(i as f32) / RATE as f32 * 3.0).exp();
                }
                fade(&mut note, RATE, 0.004, 0.01);
            }
        }
        sound.extend(note);
    }
    sound.extend(silence(RATE, 0.4));
    let noise = white_noise(RATE, sound.len() as f64 / f64::from(RATE), -55.0, 7);
    mix_into(&mut sound, &noise);
    sound
}

/// (sounding midi, sixteenths) of the score, tied notes joined, rests left out.
fn read(xml: &str) -> Vec<(u8, u32)> {
    let score = mm_transpose::concert_pitch(&Score::from_musicxml(xml).unwrap()).unwrap();
    let mut out: Vec<(u8, u32)> = Vec::new();
    for (measure, m) in score.parts[0].measures.iter().enumerate() {
        let notes = m.items.iter().filter_map(|i| match i {
            Item::Note(n) => Some(n),
            _ => None,
        });
        for (note, n) in notes.enumerate() {
            let length = (n.duration.num * 16 / n.duration.den) as u32;
            let at = mm_score::NoteRef {
                part: 0,
                measure,
                note,
            };
            match (mm_score::sounding_key(&score, at), out.last_mut()) {
                (Some(_), Some(last)) if n.tie_stop => last.1 += length,
                (Some(key), _) => out.push((key, length)),
                (None, _) => {}
            }
        }
    }
    out
}

/// How many items two lists have in common, in order.
fn in_order<T: PartialEq>(a: &[T], b: &[T]) -> usize {
    let mut row = vec![0; b.len() + 1];
    for x in a {
        let old = row.clone();
        for (j, y) in b.iter().enumerate() {
            row[j + 1] = if x == y {
                old[j] + 1
            } else {
                old[j + 1].max(row[j])
            };
        }
    }
    row[b.len()]
}

#[test]
fn slow_c_major_scales_on_five_instruments() {
    let players = [
        ("Violin", 60, Player::Bow),
        ("Cello", 48, Player::Bow),
        ("Clarinet in Bb", 60, Player::Wind),
        ("Trumpet in Bb", 60, Player::Wind),
        ("Guitar", 48, Player::Pluck),
    ];
    let mut dice = Dice(5);
    for (name, first, player) in players {
        let tune: Vec<(u8, u32)> = [0, 2, 4, 5, 7, 9, 11, 12].map(|s| (first + s, 4)).to_vec();
        let sound = play(&tune, 70.0, player, 12.0, &mut dice);
        let got = write_down(&sound, RATE, &instrument(name), None, 4, "Scale").unwrap();
        assert_eq!(read(&got.xml), tune, "{name}");
        assert!((67..=73).contains(&got.bpm), "{name}: {}", got.bpm);
        let written_key = match name {
            "Clarinet in Bb" | "Trumpet in Bb" => "<fifths>2</fifths>",
            _ => "<fifths>0</fifths>",
        };
        assert!(got.xml.contains(written_key), "{name}");
    }
}

#[test]
fn made_up_melodies_are_at_least_95_percent_right() {
    let mut dice = Dice(42);
    let (mut all, mut pitches, mut both, mut extra) = (0, 0, 0, 0);
    for round in 0..16 {
        let (name, low, player) = dice.pick(&[
            ("Violin", 57, Player::Bow),
            ("Flute", 62, Player::Wind),
            ("Guitar", 45, Player::Pluck),
            ("Cello", 40, Player::Bow),
        ]);
        let bpm = 60.0 + dice.next() * 70.0;
        let mut place = 5_i32;
        let mut tune = Vec::new();
        while tune.len() < 20 {
            place = (place + dice.pick(&[-2, -1, -1, 0, 1, 1, 2, 4])).clamp(0, 11);
            let major = [0, 2, 4, 5, 7, 9, 11];
            let note = low + major[(place % 7) as usize] + 12 * (place / 7) as u8;
            // Whole beats, so nothing starts at an odd place.
            for length in dice.pick(&[&[4][..], &[4], &[8], &[2, 2], &[6, 2], &[2, 1, 1]]) {
                tune.push((note, *length));
            }
        }
        let cents = dice.next() * 40.0 - 20.0;
        let sound = play(&tune, bpm, player, cents, &mut dice);
        // The speed is typed in for half of the tunes.
        let known = (round % 2 == 0).then_some(bpm);
        let got = write_down(&sound, RATE, &instrument(name), known, 4, "Tune").unwrap();
        let heard_bpm = got.bpm;
        let got = read(&got.xml);
        let keys = |t: &[(u8, u32)]| t.iter().map(|n| n.0).collect::<Vec<_>>();
        let p = in_order(&keys(&tune), &keys(&got));
        // Without the speed, eighths at 66 and quarters at 132 sound the same:
        // both ways of writing are right.
        let at = |up: u32, down: u32| {
            let t: Vec<_> = tune.iter().map(|n| (n.0, n.1 * up)).collect();
            let g: Vec<_> = got.iter().map(|n| (n.0, n.1 * down)).collect();
            in_order(&t, &g)
        };
        let b = match known {
            Some(_) => at(1, 1),
            None => at(1, 1).max(at(2, 1)).max(at(1, 2)),
        };
        println!(
            "{name} {bpm:.0} heard {heard_bpm} known {}: {} notes, {p} pitches, {b} with length",
            known.is_some(),
            tune.len()
        );
        all += tune.len();
        pitches += p;
        both += b;
        extra += got.len() - p;
    }
    println!("{all} notes: {pitches} pitches, {both} with length, {extra} extra");
    assert!(pitches * 100 >= all * 95 && extra * 100 <= all * 5);
    assert!(both * 100 >= all * 95);
}

#[test]
fn silence_and_noise_give_a_clear_message() {
    let violin = instrument("Violin");
    for sound in [vec![], silence(RATE, 1.0), white_noise(RATE, 1.0, -30.0, 3)] {
        let got = write_down(&sound, RATE, &violin, None, 4, "Nothing");
        assert!(matches!(got, Err(ListenError::NoNotes)), "{got:?}");
    }
}
