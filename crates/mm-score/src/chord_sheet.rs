//! Chord names on a page (T3.6): each chord with its name above it.

use crate::compose::{Event, Hints, TimedNote, key};
use crate::compose_xml::{assemble, spell};
use crate::{Error, NoteRef, Score, marks};

/// Lowest root on the staff (G below middle C).
const LOWEST_ROOT: u8 = 55;

/// The chord on one beat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeatChord {
    /// Semitones of the root above C, 0 to 11.
    pub root: u8,
    /// Semitones of the notes above the root, lowest first.
    pub steps: Vec<u8>,
    /// What is written after the letter: "", "m", "7", "maj7", "m7", "dim"...
    pub kind: String,
}

/// Write one chord a beat as a chart: chords as notes on one staff at sounding
/// pitch, with the name above, written again in every bar. `None` is a rest.
/// The first beat starts a bar. Without `hints.bpm` the speed is 100.
///
/// ```
/// use mm_score::{BeatChord, Hints, write_chord_names};
/// let g7 = BeatChord { root: 7, steps: vec![0, 4, 7, 10], kind: "7".into() };
/// let hints = Hints { title: "One bar".into(), bpm: Some(90.0), beats: 4 };
/// let score = write_chord_names(&vec![Some(g7); 4], &hints).unwrap();
/// assert_eq!(score.parts[0].measures.len(), 1);
/// assert!(score.to_musicxml().contains("<root-step>G</root-step>"));
/// ```
pub fn write_chord_names(beats: &[Option<BeatChord>], hints: &Hints) -> Result<Score, Error> {
    let per_bar = usize::from(hints.beats.clamp(1, 8));
    // Equal beats of one bar are one long chord.
    let runs: Vec<(usize, &[Option<BeatChord>])> = beats
        .chunks(per_bar)
        .enumerate()
        .flat_map(|(bar, b)| b.chunk_by(|x, y| x == y).map(move |run| (bar, run)))
        .collect();
    let mut at = 0.0;
    let mut notes: Vec<Vec<TimedNote>> = Vec::new();
    for (_, run) in &runs {
        let end = at + run.len() as f64;
        let chord = run.first().and_then(Option::as_ref);
        notes.push(chord.map_or_else(Vec::new, |c| {
            let root = LOWEST_ROOT + (c.root + 12 - LOWEST_ROOT % 12) % 12;
            let note = |s: &u8| TimedNote {
                start: at,
                end,
                midi: root + s,
                unsure: false,
            };
            c.steps.iter().map(note).collect()
        }));
        at = end;
    }
    let events: Vec<Event> = notes
        .iter()
        .zip(&runs)
        .map(|(n, (_, run))| (n.iter().collect(), run.len() as u32 * 4))
        .collect();
    let all = notes.concat();
    let bpm = hints.bpm.unwrap_or(100.0);
    let mut doc = assemble(&all, &[events], hints, bpm)?.doc;
    let part = crate::command::part(&mut doc, 0)?;
    let fifths = key(&all);
    let mut place = NoteRef {
        part: 0,
        measure: 0,
        note: 0,
    };
    for ((bar, run), written) in runs.iter().zip(&notes) {
        if *bar != place.measure {
            (place.measure, place.note) = (*bar, 0);
        }
        if let (Some(Some(c)), Some(root)) = (run.first(), written.first()) {
            let (step, alter, _) = spell(root.midi, fifths);
            let sign = match alter {
                1 => "#",
                -1 => "b",
                _ => "",
            };
            marks::chord(part, place, &format!("{step}{sign}{}", c.kind))?;
        }
        place.note += written.len().max(1);
    }
    Score::from_doc(doc)
}
