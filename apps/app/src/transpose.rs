//! Transpose panel (T2.7): choose a goal, save the result as a new score.

use dioxus::prelude::*;
use mm_core::journal::open_store;
use mm_core::library::Entry;
use mm_core::transpose::{
    Goal, apply, instrument_names, interval_names, key_names, part_names, save_copy,
};

use crate::strings;

const FIELD: &str = "display: block; margin: 8px 0;";
const SELECT: &str = "padding: 8px; font-size: 16px; max-width: 100%;";

/// A labelled menu; gives the place of the chosen name.
#[component]
pub(crate) fn Menu(
    label: &'static str,
    names: Vec<String>,
    value: usize,
    onset: EventHandler<usize>,
) -> Element {
    rsx! {
        label { style: FIELD,
            "{label} "
            select {
                style: SELECT,
                onchange: move |e| {
                    if let Ok(i) = e.value().parse() {
                        onset(i);
                    }
                },
                for (i, n) in names.iter().enumerate() {
                    option { value: "{i}", selected: i == value, "{n}" }
                }
            }
        }
    }
}

pub(crate) fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(ToString::to_string).collect()
}

#[component]
pub fn TransposePanel(entry: Entry, xml: String) -> Element {
    let mut kind = use_signal(|| 0_usize);
    let mut part = use_signal(|| 0_usize);
    let mut instrument = use_signal(|| 0_usize);
    let mut key = use_signal(|| 7_usize); // C major
    let mut interval = use_signal(|| 1_usize); // major 2nd
    let mut down = use_signal(|| 0_usize);
    let mut half = use_signal(|| 0_i32);
    let mut octave = use_signal(|| 1_usize); // same octave
    let mut status = use_signal(String::new);
    let instruments = use_hook(instrument_names);
    let mut parts = vec![strings::all_parts().to_string()];
    parts.extend(part_names(&xml));

    let save = move |_| {
        let goal = match kind() {
            0 => Goal::Instrument(instrument()),
            1 => Goal::Key(key()),
            2 => Goal::HalfSteps(half()),
            3 => Goal::Interval(interval(), down() == 0),
            _ => Goal::Concert,
        };
        let octaves = if kind() == 4 { 0 } else { 1 - octave() as i32 };
        let done = apply(&xml, part().checked_sub(1), goal, octaves)
            .map_err(|e| e.to_string())
            .and_then(|(moved, name)| {
                let store = open_store().map_err(|e| e.to_string())?;
                let dir = mm_core::data_dir().unwrap_or_default();
                save_copy(&store, &dir, &entry, &moved, &name).map_err(|e| e.to_string())
            });
        status.set(match done {
            Ok(title) => format!("{}: {title}", strings::transposed()),
            Err(e) => format!("{}: {e}", strings::error()),
        });
    };

    rsx! {
        details { style: "margin: 8px 0;",
            summary { {strings::transpose()} }
            Menu {
                label: strings::transpose_how(),
                names: owned(&strings::transpose_kinds()),
                value: kind(),
                onset: move |i| kind.set(i),
            }
            if kind() != 4 && parts.len() > 2 {
                Menu { label: strings::part(), names: parts, value: part(), onset: move |i| part.set(i) }
            }
            match kind() {
                0 => rsx! {
                    Menu {
                        label: strings::instrument(),
                        names: instruments,
                        value: instrument(),
                        onset: move |i| instrument.set(i),
                    }
                },
                1 => rsx! {
                    Menu {
                        label: strings::key(),
                        names: owned(key_names()),
                        value: key(),
                        onset: move |i| key.set(i),
                    }
                },
                2 => rsx! {
                    label { style: FIELD,
                        "{strings::half_steps()} "
                        input {
                            r#type: "number",
                            min: "-12",
                            max: "12",
                            value: "{half}",
                            style: "width: 80px; padding: 8px; font-size: 16px;",
                            onchange: move |e| {
                                if let Ok(n) = e.value().parse::<i32>() {
                                    half.set(n.clamp(-12, 12));
                                }
                            },
                        }
                    }
                },
                3 => rsx! {
                    Menu {
                        label: strings::interval(),
                        names: owned(&interval_names()),
                        value: interval(),
                        onset: move |i| interval.set(i),
                    }
                    Menu {
                        label: strings::direction(),
                        names: owned(&[strings::edit_up(), strings::edit_down()]),
                        value: down(),
                        onset: move |i| down.set(i),
                    }
                },
                _ => rsx! {},
            }
            if kind() != 4 {
                Menu {
                    label: strings::octave(),
                    names: owned(&strings::octaves()),
                    value: octave(),
                    onset: move |i| octave.set(i),
                }
            }
            button { style: "padding: 12px; font-size: 16px;", onclick: save, {strings::transpose_save()} }
            if !status().is_empty() {
                p { role: "status", "{status}" }
            }
        }
    }
}
