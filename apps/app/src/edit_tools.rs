//! "More changes" in the editor (T3.2): rests, ties, slurs, loudness, words,
//! chord symbols, and title, composer, tempo, key and time of the score.

use dioxus::prelude::*;
use mm_core::editor::{Command, DYNAMICS, NoteRef, Score, bar_signs, dynamic, note, time_command};
use mm_core::transpose::key_names;

use crate::strings;
use crate::transpose::{Menu, owned};

const BUTTON: &str = "padding: 12px 8px; font-size: 14px;";

/// A text field with a "Set" button; setting empty text removes the mark.
/// The field starts again from `start` when `about` (what it changes) or
/// `start` changes.
#[component]
fn TextRow(
    label: &'static str,
    about: String,
    start: String,
    #[props(default)] hint: &'static str,
    onset: EventHandler<String>,
) -> Element {
    let mut text = use_signal(String::new);
    let id = format!("{about}-{start}");
    let first = start.clone();
    use_effect(use_reactive!(|(about, start)| {
        let _ = about;
        text.set(start);
    }));
    rsx! {
        div { style: "display: flex; flex-wrap: wrap; gap: 6px; align-items: center; margin: 8px 0;",
            label {
                "{label} "
                // Not `value: text`: that drops letters when typing fast.
                for id in [id] {
                    input {
                        key: "{id}",
                        initial_value: "{first}",
                        placeholder: hint,
                        style: "padding: 8px; font-size: 16px; width: 150px;",
                        oninput: move |e| text.set(e.value()),
                    }
                }
            }
            button {
                aria_label: "{strings::edit_set()} {label}",
                style: BUTTON,
                onclick: move |_| onset(text()),
                {strings::edit_set()}
            }
        }
    }
}

/// `at` is the chosen note. `onslur` starts choosing the slur's last note;
/// `onbad` is called when typed text can't be read.
#[component]
pub fn EditTools(
    score: Score,
    at: Option<NoteRef>,
    apply: EventHandler<Command>,
    onslur: EventHandler<NoteRef>,
    onbad: EventHandler<()>,
) -> Element {
    let bar = at.map_or(0, |a| a.measure);
    let signs = bar_signs(&score, bar);
    let tempo = signs
        .tempo
        .map(|t| t.round().to_string())
        .unwrap_or_default();
    let chosen = at.and_then(|a| Some((a, note(&score, a)?)));
    rsx! {
        details { style: "max-height: 40vh; overflow: auto; margin-top: 6px;",
            summary { style: "padding: 8px 0;", {strings::edit_more()} }
            if let Some((at, n)) = chosen {
                p { style: "margin: 4px 0;", b { {strings::edit_this_note()} } }
                div { style: "display: flex; flex-wrap: wrap; gap: 6px;",
                if n.pitch.is_some() {
                    button { style: BUTTON, onclick: move |_| apply(Command::ToRest(at)), {strings::edit_to_rest()} }
                    button { style: BUTTON, onclick: move |_| apply(Command::Tie(at)), {strings::edit_tie()} }
                    button { style: BUTTON, onclick: move |_| onslur(at), {strings::edit_slur()} }
                } else {
                    button { style: BUTTON, onclick: move |_| apply(Command::ToNote(at)), {strings::edit_to_note()} }
                }
                }
                Menu {
                    label: strings::edit_loudness(),
                    names: [&[strings::edit_none()][..], &DYNAMICS].concat().iter().map(ToString::to_string).collect::<Vec<_>>(),
                    value: DYNAMICS.iter().position(|d| *d == dynamic(&score, at)).map_or(0, |i| i + 1),
                    onset: move |i: usize| {
                        let mark = i.checked_sub(1).and_then(|i| DYNAMICS.get(i));
                        apply(Command::Dynamic(at, mark.copied().unwrap_or_default().to_string()));
                    },
                }
                TextRow {
                    about: "{at}",
                    label: strings::edit_lyric(),
                    start: n.lyrics.first().map(|l| l.1.clone()).unwrap_or_default(),
                    onset: move |t| apply(Command::Lyric(at, t)),
                }
                TextRow {
                    about: "{at}",
                    label: strings::edit_chord(),
                    start: "",
                    hint: strings::edit_chord_hint(),
                    onset: move |t| apply(Command::ChordSymbol(at, t)),
                }
            }
            p { style: "margin: 4px 0;", b { {strings::edit_whole()} } }
            TextRow {
                about: "",
                label: strings::edit_title(),
                start: score.title.clone(),
                onset: move |t| apply(Command::Title(t)),
            }
            TextRow {
                about: "",
                label: strings::edit_composer(),
                start: score.composer.clone(),
                onset: move |t| apply(Command::Composer(t)),
            }
            p { style: "margin: 4px 0;", b { "{strings::edit_from_bar()} {bar + 1}" } }
            TextRow {
                about: "{bar}",
                label: strings::edit_tempo(),
                start: tempo,
                onset: move |t: String| match t.trim().parse() {
                    Ok(bpm) => apply(Command::Tempo { measure: bar, bpm }),
                    Err(_) => onbad(()),
                },
            }
            Menu {
                label: strings::key(),
                names: owned(key_names()),
                value: (signs.fifths + 7).clamp(0, 14) as usize,
                onset: move |i: usize| apply(Command::Key { measure: bar, fifths: i as i8 - 7 }),
            }
            TextRow {
                about: "{bar}",
                label: strings::edit_time(),
                start: signs.time.clone(),
                onset: move |t: String| match time_command(bar, &t) {
                    Some(c) => apply(c),
                    None => onbad(()),
                },
            }
        }
    }
}
