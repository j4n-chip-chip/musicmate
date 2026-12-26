//! Chord and scale dictionary (T4.7): the notes of every scale and chord from
//! any root, to read and to hear.

use dioxus::prelude::*;
use mm_core::quest::{Tone, note_name};
use mm_core::{Pitch, dictionary};

use crate::quest_later::ListenButton;
use crate::strings;
use crate::transpose::{Menu, owned};

const ROOTS: [&str; 17] = [
    "C", "C#", "Db", "D", "D#", "Eb", "E", "F", "F#", "Gb", "G", "G#", "Ab", "A", "A#", "Bb", "B",
];

/// The notes one after the other; a chord then sounds together.
fn tones(notes: &[Pitch], chord: bool) -> Vec<Tone> {
    let keys: Vec<u8> = notes
        .iter()
        .filter_map(|p| u8::try_from(p.midi()).ok())
        .collect();
    let mut out: Vec<Tone> = keys
        .iter()
        .enumerate()
        .map(|(i, k)| Tone {
            keys: vec![*k],
            start: i as f64 * 0.4,
            length: 0.4,
        })
        .collect();
    if chord {
        let start = keys.len() as f64 * 0.4;
        out.push(Tone {
            keys,
            start,
            length: 1.5,
        });
    }
    out
}

#[component]
pub fn DictionaryPanel() -> Element {
    let all = use_hook(dictionary);
    let mut root = use_signal(|| 0_usize);
    let mut kind = use_signal(|| 0_usize);
    let entries = all.scales.iter().chain(&all.chords);
    let label = |i: usize| {
        if i < all.scales.len() {
            strings::dictionary_scale()
        } else {
            strings::dictionary_chord()
        }
    };
    let kinds = entries
        .clone()
        .enumerate()
        .map(|(i, e)| format!("{}: {}", label(i), e.name))
        .collect();
    let chord = kind() >= all.scales.len();
    let found = entries.clone().nth(kind()).and_then(|e| {
        let root: Pitch = format!("{}4", ROOTS.get(root())?).parse().ok()?;
        Some((e.steps.clone(), e.notes(root)?))
    });
    rsx! {
        Menu { label: strings::dictionary_root(), names: owned(&ROOTS), value: root(), onset: move |i| root.set(i) }
        Menu { label: strings::dictionary_kind(), names: kinds, value: kind(), onset: move |i| kind.set(i) }
        if let Some((steps, notes)) = found {
            table { style: "font-size: 18px; border-collapse: collapse; margin: 8px 0;",
                aria_label: strings::dictionary(),
                tr {
                    th { style: "text-align: left; padding: 4px 8px 4px 0;", {strings::dictionary_notes()} }
                    for n in notes.iter() { td { style: "padding: 4px 6px; font-weight: bold;", {note_name(*n)} } }
                }
                tr {
                    th { style: "text-align: left; padding: 4px 8px 4px 0;", {strings::dictionary_steps()} }
                    for s in steps.split_whitespace() { td { style: "padding: 4px 6px;", "{s}" } }
                }
            }
            p { style: "font-size: 13px;", {strings::dictionary_hint()} }
            ListenButton { tones: tones(&notes, chord) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_shows_and_sounds_on_every_root() {
        let all = dictionary();
        for root in ROOTS {
            let root: Pitch = format!("{root}4")
                .parse()
                .unwrap_or_else(|_| panic!("{root}"));
            for e in all.scales.iter().chain(&all.chords) {
                let notes = e.notes(root).unwrap_or_else(|| panic!("{root} {}", e.name));
                assert_eq!(tones(&notes, true).len(), notes.len() + 1);
            }
        }
    }
}
