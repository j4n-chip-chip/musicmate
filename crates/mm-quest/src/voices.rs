//! Composer's Workshop (T4.2): the rules of four-part writing.

use mm_theory::{Interval, Key, Mode, Pitch, Step};
use serde::Deserialize;

use crate::question::Rng;

/// A chord for four voices, soprano first.
pub type Chord4 = [Pitch; 4];

/// Something the rules of four-part writing don't allow.
/// Voices are numbered from 0 (soprano) to 3 (bass).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// Two voices a fifth apart move the same way to another fifth.
    ParallelFifths(usize, usize),
    /// Two voices an octave (or unison) apart move the same way to another one.
    ParallelOctaves(usize, usize),
    /// A voice sings too high or too low.
    OutOfRange(usize),
    /// A voice is above the voice that should be higher.
    Crossing(usize, usize),
    /// The key's seventh note, in the chord on the fifth note, does not step
    /// up to the key note when the key chord follows.
    LeadingTone(usize),
}

#[derive(Deserialize)]
struct File {
    voice: Vec<Voice>,
}

#[derive(Deserialize)]
struct Voice {
    name: String,
    lowest: String,
    highest: String,
}

/// Name, lowest and highest note of the four voices, soprano first, from
/// `content/voices.toml`.
///
/// ```
/// let voices = mm_quest::voice_ranges();
/// assert_eq!(voices.len(), 4);
/// assert_eq!(voices[3].0, "Bass");
/// ```
pub fn voice_ranges() -> Vec<(String, Pitch, Pitch)> {
    let file = toml::from_str::<File>(include_str!("../../../content/voices.toml"));
    let voices = file.map(|f| f.voice).unwrap_or_default();
    voices
        .into_iter()
        .filter_map(|v| Some((v.name, v.lowest.parse().ok()?, v.highest.parse().ok()?)))
        .collect()
}

/// Whether two notes are this interval apart, any number of octaves added.
fn apart(high: Pitch, low: Pitch, letters: i32, semitones: i32) -> bool {
    let steps = high.step() as i32 - low.step() as i32;
    steps.rem_euclid(7) == letters && (high.midi() - low.midi()).rem_euclid(12) == semitones
}

/// Check two chords in a row in a key.
///
/// ```
/// use mm_quest::{Problem, check_voices};
/// use mm_theory::{Key, Mode, Step};
/// let c = Key::new(Step::C, 0, Mode::Major).unwrap();
/// let chord = |notes: [&str; 4]| notes.map(|n| n.parse().unwrap());
/// // C major to D minor, everybody one step up: the classic mistake.
/// let found = check_voices(c, &chord(["G4", "E4", "C4", "C3"]), &chord(["A4", "F4", "D4", "D3"]));
/// assert!(found.contains(&Problem::ParallelFifths(0, 2)));
/// assert!(found.contains(&Problem::ParallelOctaves(2, 3)));
/// ```
pub fn check_voices(key: Key, first: &Chord4, second: &Chord4) -> Vec<Problem> {
    check(&voice_ranges(), key, first, second)
}

fn check(
    ranges: &[(String, Pitch, Pitch)],
    key: Key,
    first: &Chord4,
    second: &Chord4,
) -> Vec<Problem> {
    let mut found = Vec::new();
    for (v, (_, lowest, highest)) in ranges.iter().enumerate().take(4) {
        let range = lowest.midi()..=highest.midi();
        if !range.contains(&first[v].midi()) || !range.contains(&second[v].midi()) {
            found.push(Problem::OutOfRange(v));
        }
    }
    for high in 0..3 {
        for chord in [first, second] {
            let crossing = Problem::Crossing(high, high + 1);
            if chord[high].midi() < chord[high + 1].midi() && !found.contains(&crossing) {
                found.push(crossing);
            }
        }
        for low in high + 1..4 {
            let moves = [high, low].map(|v| (second[v].midi() - first[v].midi()).signum());
            if moves[0] == 0 || moves[0] != moves[1] {
                continue;
            }
            let both = |letters, semitones| {
                apart(first[high], first[low], letters, semitones)
                    && apart(second[high], second[low], letters, semitones)
            };
            if both(4, 7) {
                found.push(Problem::ParallelFifths(high, low));
            }
            if both(0, 0) {
                found.push(Problem::ParallelOctaves(high, low));
            }
        }
    }
    found.extend(leading_tones(key, first, second));
    found
}

/// Voices that leave the leading tone the wrong way from V (or V7) to I.
fn leading_tones(key: Key, first: &Chord4, second: &Chord4) -> Vec<Problem> {
    let Some(tonic) = Pitch::new(key.tonic(), key.alter(), 4) else {
        return Vec::new();
    };
    let above = |quality, number| {
        let interval = Interval::new(quality, number);
        interval
            .and_then(|i| tonic.up(i))
            .map(|p| (p.step(), p.alter()))
    };
    let name = |p: &Pitch| (p.step(), p.alter());
    use mm_theory::Quality::{Major, Minor, Perfect};
    let third = if key.mode() == Mode::Major {
        Major
    } else {
        Minor
    };
    let (Some(leading), Some(fifth), Some(third)) =
        (above(Major, 7), above(Perfect, 5), above(third, 3))
    else {
        return Vec::new();
    };
    let five = name(&first[3]) == fifth && first.iter().any(|p| name(p) == leading);
    let one = name(&second[3]) == name(&tonic)
        && second
            .iter()
            .all(|p| [name(&tonic), third, fifth].contains(&name(p)));
    if !five || !one {
        return Vec::new();
    }
    (0..4)
        .filter(|&v| name(&first[v]) == leading && second[v].midi() - first[v].midi() != 1)
        .map(Problem::LeadingTone)
        .collect()
}

/// Two chords with exactly the wished problem (or none), and their key.
pub(crate) fn example(
    rng: &mut Rng,
    wish: Option<fn(&Problem) -> bool>,
) -> Option<(Key, [Chord4; 2])> {
    let ranges = voice_ranges();
    let tonics = [
        (Step::E, -1),
        (Step::B, -1),
        (Step::F, 0),
        (Step::C, 0),
        (Step::G, 0),
        (Step::D, 0),
    ];
    let (step, alter) = rng.pick(&tonics)?;
    let key = Key::new(step, alter, Mode::Major)?;
    // Most tries fail; enough of them always find one (see the tests).
    for _ in 0..50_000 {
        // V to I where the leading tone matters, else any two chords.
        let degrees = if rng.range(0, 2) == 0 {
            (4, 0)
        } else {
            (rng.range(0, 5), rng.range(0, 5))
        };
        if degrees.0 == degrees.1 {
            continue;
        }
        let chords = [degrees.0, degrees.1].map(|d| voicing(rng, key, d, &ranges));
        let [Some(first), Some(second)] = chords else {
            continue;
        };
        let found = check(&ranges, key, &first, &second);
        // No voice jumps more than a fifth, except the bass.
        let calm = (0..3).all(|v| (second[v].midi() - first[v].midi()).abs() <= 7);
        let fits = match wish {
            None => found.is_empty(),
            Some(is) => !found.is_empty() && found.iter().all(is),
        };
        if calm && fits {
            return Some((key, [first, second]));
        }
    }
    None
}

/// A triad of the key with its root in the bass, all three notes present.
fn voicing(
    rng: &mut Rng,
    key: Key,
    degree: i64,
    ranges: &[(String, Pitch, Pitch)],
) -> Option<Chord4> {
    let scale = key.scale(2)?;
    let note = |d: i64| {
        let p = scale.get(usize::try_from((degree + d) % 7).ok()?)?;
        Some((p.step(), p.alter()))
    };
    let names = [note(0)?, note(2)?, note(4)?];
    let mut chord = [Pitch::natural(Step::C, 4); 4];
    for (v, place) in chord.iter_mut().enumerate() {
        let (_, lowest, highest) = ranges.get(v)?;
        let pick = if v == 3 { 0 } else { rng.range(0, 2) };
        let (step, alter) = names[usize::try_from(pick).ok()?];
        let low = i64::from(lowest.octave());
        // Sometimes an octave outside the range, for the range questions.
        let octave = rng.range(low, i64::from(highest.octave()));
        *place = Pitch::new(step, alter, i8::try_from(octave).ok()?)?;
    }
    let has = |n: &(Step, i8)| chord.iter().any(|p| (p.step(), p.alter()) == *n);
    names.iter().all(has).then_some(chord)
}
