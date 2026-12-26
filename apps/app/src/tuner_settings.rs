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
    h2 { {strings::settings()} }
    Choice {
        label: strings::view(),
        options: vec![
            (strings::view_needle(), s.view == TunerView::Needle),
            (strings::view_strobe(), s.view == TunerView::Strobe),
            (strings::view_light(), s.view == TunerView::TrafficLight),
        ],
        onpick: move |i: usize| act(TunerAction::View(
            [TunerView::Needle, TunerView::Strobe, TunerView::TrafficLight][i.min(2)],
        )),
    }
    Choice {
        label: strings::names(),
        options: vec![
            (strings::names_letters(), s.names == NoteNames::Letters),
            (strings::names_solfege(), s.names == NoteNames::Solfege),
            (strings::names_both(), s.names == NoteNames::Both),
        ],
        onpick: move |i: usize| act(TunerAction::Names(
            [NoteNames::Letters, NoteNames::Solfege, NoteNames::Both][i.min(2)],
        )),
    }
    Choice {
        label: strings::accidentals(),
        options: vec![(strings::sharps(), !s.flats), (strings::flats(), s.flats)],
        onpick: move |i: usize| act(TunerAction::Flats(i == 1)),
    }
    Choice {
        label: strings::pitch_shown(),
        options: vec![(strings::concert(), !s.written), (strings::written(), s.written)],
        onpick: move |i: usize| act(TunerAction::Written(i == 1)),
    }

    p { style: "margin: 12px 0 4px;", "{strings::a4()}: {s.a4_hz:.0} Hz" }
    div { style: "display: flex; flex-wrap: wrap; gap: 6px;",
        button {
            aria_label: strings::a4_down(),
            disabled: s.a4_hz <= A4_RANGE.0,
            onclick: move |_| { act(TunerAction::A4(a4 - 1.0)) },
            "−"
        }
        for hz in A4_PRESETS {
            button {
                aria_label: "{strings::a4()} {hz:.0} Hz",
                aria_pressed: s.a4_hz == hz,
                style: if s.a4_hz == hz { "font-weight: bold;" } else { "font-weight: normal;" },
                onclick: move |_| act(TunerAction::A4(hz)),
                "{hz:.0}"
            }
        }
        button {
            aria_label: strings::a4_up(),
            disabled: s.a4_hz >= A4_RANGE.1,
            onclick: move |_| { act(TunerAction::A4(a4 + 1.0)) },
            "+"
        }
    }

    Toggle {
        label: strings::strings_mode(),
        on: s.strings_mode,
        onflip: move |on: bool| act(TunerAction::StringsMode(on)),
    }
    Toggle {
        label: strings::history(),
        on: s.show_history,
        onflip: move |on: bool| act(TunerAction::History(on)),
    }

    details {
        summary { {strings::class_mode()} }
        p { {strings::class_help()} }
        for (i, name) in s.class_list.iter().enumerate() {
            div { style: "display: flex; justify-content: space-between; align-items: center;",
                span { style: if *name == s.instrument { "font-weight: bold;" } else { "font-weight: normal;" }, "{name}" }
                button {
                    aria_label: "{strings::class_remove()} {name}",
                    onclick: move |_| act(TunerAction::ClassRemove(i)),
                    {strings::class_remove()}
                }
            }
        }
        div { style: "display: flex; gap: 8px; margin-top: 8px;",
            button {
                aria_label: strings::class_add(),
                onclick: move |_| act(TunerAction::ClassAdd(current.clone())),
                {strings::class_add()}
            }
            button {
                aria_label: strings::class_next(),
                disabled: s.class_list.is_empty(),
                onclick: move |_| act(TunerAction::ClassNext),
                {strings::class_next()}
            }
        }
    }

    details {
        summary { {strings::hints()} }
        p { {strings::hints_help()} }
        ul {
            for (name, ratio, semis) in ENSEMBLE_HINTS {
                li { "{hint_name(name)}: {pure_interval_offset(ratio, semis):+.0} {strings::cents()}" }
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
        "major third" => strings::hint_major_third(),
        "perfect fifth" => strings::hint_fifth(),
        _ => strings::hint_minor_third(),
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
