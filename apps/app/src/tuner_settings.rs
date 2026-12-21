//! Tuner settings panel (T1.5): every control sends one `TunerAction`.

use dioxus::prelude::*;
use mm_core::{
    A4_PRESETS, A4_RANGE, ENSEMBLE_HINTS, NoteNames, TunerAction, TunerSettings, TunerView,
    pure_interval_offset,
};

use crate::strings;

#[component]
pub fn SettingsPanel(s: TunerSettings, act: Callback<TunerAction>) -> Element {
    let a4 = s.a4_hz;
    let current = s.instrument.clone();
    rsx! {
    h2 { {strings::SETTINGS} }
    Choice {
        label: strings::VIEW,
        options: vec![
            (strings::VIEW_NEEDLE, s.view == TunerView::Needle),
            (strings::VIEW_STROBE, s.view == TunerView::Strobe),
            (strings::VIEW_LIGHT, s.view == TunerView::TrafficLight),
        ],
        onpick: move |i: usize| act(TunerAction::View(
            [TunerView::Needle, TunerView::Strobe, TunerView::TrafficLight][i.min(2)],
        )),
    }
    Choice {
        label: strings::NAMES,
        options: vec![
            (strings::NAMES_LETTERS, s.names == NoteNames::Letters),
            (strings::NAMES_SOLFEGE, s.names == NoteNames::Solfege),
            (strings::NAMES_BOTH, s.names == NoteNames::Both),
        ],
        onpick: move |i: usize| act(TunerAction::Names(
            [NoteNames::Letters, NoteNames::Solfege, NoteNames::Both][i.min(2)],
        )),
    }
    Choice {
        label: strings::ACCIDENTALS,
        options: vec![(strings::SHARPS, !s.flats), (strings::FLATS, s.flats)],
        onpick: move |i: usize| act(TunerAction::Flats(i == 1)),
    }
    Choice {
        label: strings::PITCH_SHOWN,
        options: vec![(strings::CONCERT, !s.written), (strings::WRITTEN, s.written)],
        onpick: move |i: usize| act(TunerAction::Written(i == 1)),
    }

    p { style: "margin: 12px 0 4px;", "{strings::A4}: {s.a4_hz:.0} Hz" }
    div { style: "display: flex; flex-wrap: wrap; gap: 6px;",
        button {
            aria_label: strings::A4_DOWN,
            disabled: s.a4_hz <= A4_RANGE.0,
            onclick: move |_| { act(TunerAction::A4(a4 - 1.0)) },
            "−"
        }
        for hz in A4_PRESETS {
            button {
                aria_label: "{strings::A4} {hz:.0} Hz",
                aria_pressed: s.a4_hz == hz,
                style: if s.a4_hz == hz { "font-weight: bold;" } else { "font-weight: normal;" },
                onclick: move |_| act(TunerAction::A4(hz)),
                "{hz:.0}"
            }
        }
        button {
            aria_label: strings::A4_UP,
            disabled: s.a4_hz >= A4_RANGE.1,
            onclick: move |_| { act(TunerAction::A4(a4 + 1.0)) },
            "+"
        }
    }

    Toggle {
        label: strings::STRINGS_MODE,
        on: s.strings_mode,
        onflip: move |on: bool| act(TunerAction::StringsMode(on)),
    }
    Toggle {
        label: strings::HISTORY,
        on: s.show_history,
        onflip: move |on: bool| act(TunerAction::History(on)),
    }

    details {
        summary { {strings::CLASS_MODE} }
        p { {strings::CLASS_HELP} }
        for (i, name) in s.class_list.iter().enumerate() {
            div { style: "display: flex; justify-content: space-between; align-items: center;",
                span { style: if *name == s.instrument { "font-weight: bold;" } else { "font-weight: normal;" }, "{name}" }
                button {
                    aria_label: "{strings::CLASS_REMOVE} {name}",
                    onclick: move |_| act(TunerAction::ClassRemove(i)),
                    {strings::CLASS_REMOVE}
                }
            }
        }
        div { style: "display: flex; gap: 8px; margin-top: 8px;",
            button {
                aria_label: strings::CLASS_ADD,
                onclick: move |_| act(TunerAction::ClassAdd(current.clone())),
                {strings::CLASS_ADD}
            }
            button {
                aria_label: strings::CLASS_NEXT,
                disabled: s.class_list.is_empty(),
                onclick: move |_| act(TunerAction::ClassNext),
                {strings::CLASS_NEXT}
            }
        }
    }

    details {
        summary { {strings::HINTS} }
        p { {strings::HINTS_HELP} }
        ul {
            for (name, ratio, semis) in ENSEMBLE_HINTS {
                li { "{hint_name(name)}: {pure_interval_offset(ratio, semis):+.0} {strings::CENTS}" }
            }
        }
    }
    }
}

/// Pick one of several options (a row of buttons that act like radio buttons).
#[component]
pub(crate) fn Choice(
    label: &'static str,
    options: Vec<(&'static str, bool)>,
    onpick: EventHandler<usize>,
) -> Element {
    rsx! {
        div { role: "radiogroup", aria_label: label, style: "margin: 8px 0;",
            span { style: "display: block; margin-bottom: 4px;", {label} }
            div { style: "display: flex; gap: 6px;",
                for (i, (text, on)) in options.into_iter().enumerate() {
                    button {
                        role: "radio",
                        aria_label: text,
                        aria_checked: on,
                        // Both styles set the same properties: the webview keeps old ones otherwise.
                        style: if on { "flex: 1; padding: 10px; font-weight: bold; border: 3px solid #333;" } else { "flex: 1; padding: 10px; font-weight: normal; border: 1px solid #999;" },
                        onclick: move |_| onpick.call(i),
                        {text}
                    }
                }
            }
        }
    }
}

/// An on/off switch.
#[component]
pub(crate) fn Toggle(label: &'static str, on: bool, onflip: EventHandler<bool>) -> Element {
    rsx! {
        label { style: "display: flex; gap: 8px; align-items: center; margin: 10px 0; font-size: 18px;",
            input {
                r#type: "checkbox",
                checked: on,
                style: "width: 24px; height: 24px;",
                onchange: move |_| onflip.call(!on),
            }
            {label}
        }
    }
}

fn hint_name(key: &str) -> &'static str {
    match key {
        "major third" => strings::HINT_MAJOR_THIRD,
        "perfect fifth" => strings::HINT_FIFTH,
        _ => strings::HINT_MINOR_THIRD,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_hint_has_a_name() {
        for (name, _, _) in ENSEMBLE_HINTS {
            assert!(!hint_name(name).is_empty());
        }
        assert_ne!(hint_name("major third"), hint_name("perfect fifth"));
    }
}
