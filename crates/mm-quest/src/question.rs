//! Question generators. Random but seeded: the same seed gives the same question.
//! Worlds 1 and 2 are here; later ones in `harmony`, `ear` and `workshop`.

use mm_theory::{Clef, Key, Mode, Pitch, Step};
use serde::{Deserialize, Serialize};

use crate::prompt::Prompt;
use crate::{ear, harmony, workshop};

/// What a level practises.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Topic {
    /// Name a note in the treble clef.
    TrebleNotes,
    /// Name a note in the bass clef.
    BassNotes,
    /// Count the beats in a bar.
    CountBeats,
    /// Clap or tap a bar of rhythm.
    Rhythm,
    /// The note a half step up (sharp) or down (flat).
    SharpsFlats,
    /// Half step or whole step?
    Steps,
    /// Pick the right major scale.
    MajorScales,
    /// Which major key has this key signature?
    KeySignatures,
    /// The next key around the circle of fifths.
    CircleOfFifths,
    /// Which minor key has this key signature?
    MinorKeys,
    /// The minor key with the same signature as a major key.
    RelativeKeys,
    /// Natural, harmonic and melodic minor.
    MinorScales,
    /// Name the interval between two notes.
    Intervals,
    /// Major, minor, diminished or augmented chord.
    Triads,
    /// Root position, first or second inversion.
    Inversions,
    /// Seventh chords.
    Sevenths,
    /// I, ii, iii... in a major key.
    ChordDegrees,
    /// Beats felt in a time signature.
    Meters,
    /// Italian tempo words.
    TempoWords,
    /// Hear a rhythm.
    EarRhythm,
    /// Hear an interval.
    EarIntervals,
    /// Hear a chord.
    EarChords,
    /// Hear a scale.
    EarScales,
    /// Hear a short tune (dictation).
    EarMelody,
    /// Two chords that end a phrase.
    Cadences,
    /// Dorian, Lydian...
    Modes,
    /// The dominant chord of another chord.
    SecondaryDominants,
    /// Parallel fifths and octaves between voices.
    VoiceParallels,
    /// Voices too high, too low or crossed.
    VoiceRanges,
    /// Where the leading tone goes.
    LeadingTones,
}

/// One question with its choices.
#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    /// Its topic.
    pub topic: Topic,
    /// What it shows.
    pub prompt: Prompt,
    /// Answers to pick from (empty for rhythm: the player taps instead).
    pub choices: Vec<String>,
    /// Index of the right one in `choices`.
    pub answer: usize,
}

/// A small seeded random number source (SplitMix64).
pub(crate) struct Rng(u64);

impl Rng {
    pub(crate) fn new(seed: u64) -> Rng {
        Rng(seed)
    }

    pub(crate) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number in `lo..=hi`.
    pub(crate) fn range(&mut self, lo: i64, hi: i64) -> i64 {
        let span = u64::try_from(hi - lo + 1).unwrap_or(1).max(1);
        lo + i64::try_from(self.next() % span).unwrap_or(0)
    }

    pub(crate) fn pick<T: Copy>(&mut self, items: &[T]) -> Option<T> {
        let i = usize::try_from(self.range(0, items.len() as i64 - 1)).ok()?;
        items.get(i).copied()
    }
}

/// A note's name without octave, like "F#" or "Bb".
///
/// ```
/// use mm_theory::{Pitch, Step};
/// assert_eq!(mm_quest::note_name(Pitch::new(Step::B, -1, 3).unwrap()), "Bb");
/// ```
pub fn note_name(p: Pitch) -> String {
    let acc = match p.alter() {
        -2 => "bb",
        -1 => "b",
        1 => "#",
        2 => "x",
        _ => "",
    };
    format!("{}{acc}", p.step().letter())
}

/// A major key's name, like "Eb major".
pub fn key_name(k: Key) -> String {
    format!(
        "{} major",
        note_name(Pitch::new(k.tonic(), k.alter(), 4).unwrap_or(Pitch::natural(k.tonic(), 4)))
    )
}

/// The major key with this many sharps (+) or flats (-), from -7 to 7.
pub fn major_key(fifths: i8) -> Option<Key> {
    Step::ALL
        .iter()
        .flat_map(|&s| (-1..=1).map(move |a| (s, a)))
        .filter_map(|(s, a)| Key::new(s, a, Mode::Major))
        .find(|k| k.fifths() == fifths)
}

/// Shuffle the right answer in with wrong ones (duplicates dropped).
fn choices(rng: &mut Rng, right: String, wrong: Vec<String>) -> (Vec<String>, usize) {
    let mut all = vec![right.clone()];
    for w in wrong {
        if !all.contains(&w) && all.len() < 4 {
            all.push(w);
        }
    }
    for i in (1..all.len()).rev() {
        let j = usize::try_from(rng.range(0, i as i64)).unwrap_or(0);
        all.swap(i, j);
    }
    let answer = all.iter().position(|c| *c == right).unwrap_or(0);
    (all, answer)
}

/// Make a question for a topic from a seed.
///
/// ```
/// use mm_quest::{Topic, generate};
/// let q = generate(Topic::Steps, 7);
/// assert_eq!(q, generate(Topic::Steps, 7));
/// assert!(q.answer < q.choices.len());
/// ```
pub fn generate(topic: Topic, seed: u64) -> Question {
    let mut rng = Rng::new(seed ^ (topic as u64).wrapping_mul(0x1234_5678_9ABC));
    let (prompt, right, wrong) = match topic {
        Topic::TrebleNotes => staff_note(&mut rng, Clef::Treble),
        Topic::BassNotes => staff_note(&mut rng, Clef::Bass),
        Topic::CountBeats => {
            let (beats, lengths) = bar(&mut rng);
            let right = i64::from(beats);
            let wrong = [right - 1, right + 1, right + 2, right - 2]
                .iter()
                .filter(|&&n| n > 0)
                .map(i64::to_string)
                .collect();
            (Prompt::Bar { beats, lengths }, right.to_string(), wrong)
        }
        Topic::Rhythm => {
            let (beats, lengths) = bar(&mut rng);
            return Question {
                topic,
                prompt: Prompt::Bar { beats, lengths },
                choices: Vec::new(),
                answer: 0,
            };
        }
        Topic::SharpsFlats => half_step(&mut rng),
        Topic::Steps => {
            let low = Pitch::natural(rng.pick(&Step::ALL).unwrap_or(Step::C), 4);
            let whole = rng.range(0, 1) == 1;
            let high = Pitch::from_midi(
                u8::try_from(low.midi() + if whole { 2 } else { 1 }).unwrap_or(60),
                rng.range(0, 1) == 1,
            );
            let (r, w) = if whole {
                ("Whole step", "Half step")
            } else {
                ("Half step", "Whole step")
            };
            (
                Prompt::TwoNotes { low, high },
                r.to_string(),
                vec![w.to_string()],
            )
        }
        Topic::MajorScales => scale(&mut rng),
        Topic::KeySignatures => {
            let fifths = i8::try_from(rng.range(-7, 7)).unwrap_or(0);
            let names: Vec<String> = [fifths + 1, fifths - 1, -fifths, fifths + 2]
                .iter()
                .filter_map(|&f| major_key(f))
                .map(key_name)
                .collect();
            let right = major_key(fifths).map(key_name).unwrap_or_default();
            (Prompt::Signature { fifths }, right, names)
        }
        Topic::CircleOfFifths => {
            let from_f = i8::try_from(rng.range(-6, 6)).unwrap_or(0);
            let clockwise = rng.range(0, 1) == 1;
            let to = if clockwise { from_f + 1 } else { from_f - 1 };
            let wrong = [
                if clockwise { from_f - 1 } else { from_f + 1 },
                to + 2,
                to - 2,
            ]
            .iter()
            .filter_map(|&f| major_key(f))
            .map(key_name)
            .collect();
            (
                Prompt::NextOnCircle {
                    from: from_f,
                    clockwise,
                },
                major_key(to).map(key_name).unwrap_or_default(),
                wrong,
            )
        }
        // A try that would need odd notes (like Fbb) gives nothing: try again.
        _ => std::iter::repeat_with(|| {
            harmony::make(topic, &mut rng)
                .or_else(|| ear::make(topic, &mut rng))
                .or_else(|| workshop::make(topic, &mut rng))
        })
        .take(1_000)
        .flatten()
        .next()
        .unwrap_or((Prompt::Signature { fifths: 0 }, String::new(), Vec::new())),
    };
    let (choices, answer) = choices(&mut rng, right, wrong);
    Question {
        topic,
        prompt,
        choices,
        answer,
    }
}

fn staff_note(rng: &mut Rng, clef: Clef) -> (Prompt, String, Vec<String>) {
    let position = i8::try_from(rng.range(-2, 10)).unwrap_or(0);
    let bottom = clef.bottom_line();
    let index = bottom.step() as i32 + i32::from(position);
    let step = Step::ALL[usize::try_from(index.rem_euclid(7)).unwrap_or(0)];
    let octave = bottom.octave() + i8::try_from(index.div_euclid(7)).unwrap_or(0);
    let pitch = Pitch::natural(step, octave);
    let wrong = (1..4)
        .map(|d| {
            Step::ALL[usize::try_from((index + d * 2).rem_euclid(7)).unwrap_or(0)]
                .letter()
                .to_string()
        })
        .collect();
    (
        Prompt::NoteOnStaff {
            clef,
            position,
            pitch,
        },
        step.letter().to_string(),
        wrong,
    )
}

/// A bar in 3/4 or 4/4 made of eighth-based note lengths that add up exactly.
pub(crate) fn bar(rng: &mut Rng) -> (u8, Vec<u8>) {
    let beats = if rng.range(0, 1) == 0 { 3 } else { 4 };
    let mut left = beats * 2;
    let mut lengths = Vec::new();
    while left > 0 {
        let fits: Vec<u8> = [1, 2, 3, 4, 6, 8]
            .into_iter()
            .filter(|&l| l <= left)
            .collect();
        let l = rng.pick(&fits).unwrap_or(1);
        lengths.push(l);
        left -= l;
    }
    (beats, lengths)
}

fn half_step(rng: &mut Rng) -> (Prompt, String, Vec<String>) {
    let from = Pitch::natural(rng.pick(&Step::ALL).unwrap_or(Step::C), 4);
    let up = rng.range(0, 1) == 1;
    let to = from.midi() + if up { 1 } else { -1 };
    let name =
        |m: i32, flats: bool| note_name(Pitch::from_midi(u8::try_from(m).unwrap_or(60), flats));
    let right = name(to, !up);
    let wrong = vec![
        name(to + if up { 1 } else { -1 }, !up),
        name(from.midi(), !up),
        name(to - if up { 2 } else { -2 }, up),
    ];
    (Prompt::HalfStep { from, up }, right, wrong)
}

fn scale(rng: &mut Rng) -> (Prompt, String, Vec<String>) {
    let fifths = i8::try_from(rng.range(-7, 7)).unwrap_or(0);
    let mut notes = major_key(fifths)
        .and_then(|k| k.scale(4))
        .unwrap_or_default();
    notes.truncate(7); // scale() repeats the tonic on top
    let text = |ns: &[Pitch]| {
        ns.iter()
            .map(|p| note_name(*p))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let mut wrong = Vec::new();
    for _ in 0..6 {
        let degree = usize::try_from(rng.range(1, 6)).unwrap_or(1);
        let mut changed = notes.clone();
        if let Some(p) = changed.get_mut(degree) {
            let alter = p.alter() + if rng.range(0, 1) == 1 { 1 } else { -1 };
            *p = Pitch::new(p.step(), alter, p.octave()).unwrap_or(*p);
        }
        wrong.push(text(&changed));
    }
    (Prompt::ScaleOf { fifths }, text(&notes), wrong)
}
