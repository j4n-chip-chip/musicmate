//! Metronome screen parts (T1.7): meter, accent editor, trainers, setlist.

use dioxus::prelude::*;
use mm_core::{GapTrainer, Level, Meter, MetronomeAction, SpeedTrainer};

use crate::strings;
use crate::tuner_settings::Toggle;

/// Beats per bar, typed like `4` or `2+3`.
#[component]
pub fn MeterInput(meter: Meter, act: Callback<MetronomeAction>) -> Element {
    let mut bad = use_signal(|| false);
    rsx! {
        label { style: "display: block; margin: 12px 0 4px;", r#for: "meter", {strings::beats()} }
        input {
            id: "meter",
            r#type: "text",
            inputmode: "numeric",
            value: "{mm_core::meter_text(meter)}",
            style: "font-size: 20px; width: 100%; padding: 8px; box-sizing: border-box;",
            onchange: move |e| match mm_core::parse_meter(&e.value()) {
                Some(m) => {
                    bad.set(false);
                    act(MetronomeAction::Meter(m));
                }
                None => bad.set(true),
            },
        }
        if bad() { p { role: "alert", {strings::bad_meter()} } }
    }
}

/// One button per beat: tap to cycle strong, weak, silent. The beat now
/// playing is outlined.
#[component]
pub fn AccentEditor(
    accents: Vec<Level>,
    now: Option<u32>,
    act: Callback<MetronomeAction>,
) -> Element {
    rsx! {
        p { style: "margin: 12px 0 4px;", {strings::accents()} }
        div { style: "display: flex; flex-wrap: wrap; gap: 6px;",
            for (i, level) in accents.into_iter().enumerate() {
                button {
                    aria_label: "{strings::beat()} {i + 1}: {level_name(level)}",
                    style: "{accent_style(level, now == Some(i as u32))}",
                    onclick: move |_| act(MetronomeAction::Accent(i)),
                    "{i + 1}"
                }
            }
        }
    }
}

/// Speed trainer: start, step, every N bars, end.
#[component]
pub fn SpeedPanel(
    trainer: Option<SpeedTrainer>,
    bpm: f64,
    act: Callback<MetronomeAction>,
) -> Element {
    let t = trainer.unwrap_or(SpeedTrainer {
        start: bpm.round(),
        step: 2.0,
        every_bars: 4,
        end: bpm.round() + 40.0,
    });
    let set = move |t: SpeedTrainer| act(MetronomeAction::Speed(Some(t)));
    rsx! {
        details {
            summary { {strings::speed_trainer()} }
            Toggle {
                label: strings::speed_on(),
                on: trainer.is_some(),
                onflip: move |on: bool| act(MetronomeAction::Speed(on.then_some(t))),
            }
            if trainer.is_some() {
                Number { label: strings::speed_start(), value: t.start, onset: move |v| set(SpeedTrainer { start: v, ..t }) }
                Number { label: strings::speed_step(), value: t.step, onset: move |v| set(SpeedTrainer { step: v, ..t }) }
                Number { label: strings::speed_every(), value: f64::from(t.every_bars), onset: move |v: f64| set(SpeedTrainer { every_bars: v.max(1.0) as u32, ..t }) }
                Number { label: strings::speed_end(), value: t.end, onset: move |v| set(SpeedTrainer { end: v, ..t }) }
            }
        }
    }
}

/// Gap trainer: N bars with sound, then M silent bars.
#[component]
pub fn GapPanel(gap: Option<GapTrainer>, act: Callback<MetronomeAction>) -> Element {
    let g = gap.unwrap_or(GapTrainer {
        on_bars: 4,
        off_bars: 4,
    });
    let set = move |g: GapTrainer| act(MetronomeAction::Gap(Some(g)));
    rsx! {
        details {
            summary { {strings::gap_trainer()} }
            Toggle {
                label: strings::gap_on(),
                on: gap.is_some(),
                onflip: move |on: bool| act(MetronomeAction::Gap(on.then_some(g))),
            }
            if gap.is_some() {
                Number { label: strings::gap_play(), value: f64::from(g.on_bars), onset: move |v: f64| set(GapTrainer { on_bars: v.max(1.0) as u32, ..g }) }
                Number { label: strings::gap_rest(), value: f64::from(g.off_bars), onset: move |v: f64| set(GapTrainer { off_bars: v.max(0.0) as u32, ..g }) }
            }
        }
    }
}

/// Setlist presets: save the current setup under a name, use or delete one.
#[component]
pub fn PresetPanel(names: Vec<String>, act: Callback<MetronomeAction>) -> Element {
    let mut name = use_signal(String::new);
    rsx! {
        details {
            summary { {strings::presets()} }
            div { style: "display: flex; gap: 6px; margin: 8px 0;",
                input {
                    r#type: "text",
                    aria_label: strings::preset_name(),
                    placeholder: strings::preset_name(),
                    value: "{name}",
                    style: "flex: 1; padding: 8px;",
                    oninput: move |e| name.set(e.value()),
                }
                button {
                    aria_label: strings::preset_save_label(),
                    onclick: move |_| {
                        act(MetronomeAction::SavePreset(name()));
                        name.set(String::new());
                    },
                    {strings::preset_save()}
                }
            }
            if names.is_empty() { p { {strings::preset_empty()} } }
            for (i, n) in names.into_iter().enumerate() {
                div { style: "display: flex; gap: 6px; align-items: center; margin: 4px 0;",
                    span { style: "flex: 1;", "{n}" }
                    button {
                        aria_label: "{strings::preset_load()} {n}",
                        onclick: move |_| act(MetronomeAction::LoadPreset(i)),
                        {strings::preset_load()}
                    }
                    button {
                        aria_label: "{strings::preset_delete()} {n}",
                        onclick: move |_| act(MetronomeAction::DeletePreset(i)),
                        {strings::preset_delete()}
                    }
                }
            }
        }
    }
}

/// A labelled number box that reports a new value when the user leaves it.
#[component]
pub(crate) fn Number(label: &'static str, value: f64, onset: EventHandler<f64>) -> Element {
    rsx! {
        label { style: "display: flex; justify-content: space-between; align-items: center; margin: 6px 0;",
            "{label}"
            input {
                r#type: "number",
                value: "{value}",
                style: "width: 90px; padding: 6px; font-size: 16px;",
                onchange: move |e| {
                    if let Ok(v) = e.value().parse::<f64>() {
                        onset.call(v);
                    }
                },
            }
        }
    }
}

fn level_name(level: Level) -> &'static str {
    match level {
        Level::Strong => strings::strong(),
        Level::Weak => strings::weak(),
        Level::Silent => strings::silent(),
    }
}

/// Strong = tall dark, weak = short light, silent = empty outline; the
/// beat now playing gets a thick blue border. Shape and fill, not just colour.
fn accent_style(level: Level, now: bool) -> String {
    let (height, fill) = match level {
        Level::Strong => (56, "#333"),
        Level::Weak => (40, "#999"),
        Level::Silent => (24, "transparent"),
    };
    let border = if now {
        "4px solid #0072B2"
    } else {
        "2px solid #333"
    };
    format!(
        "width: 44px; height: {height}px; align-self: flex-end; background: {fill}; color: {}; border: {border}; border-radius: 6px;",
        if level == Level::Silent {
            "#333"
        } else {
            "white"
        }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accents_differ_by_shape_not_only_colour() {
        let strong = accent_style(Level::Strong, false);
        let weak = accent_style(Level::Weak, false);
        let silent = accent_style(Level::Silent, false);
        assert!(strong.contains("56px") && weak.contains("40px") && silent.contains("24px"));
        assert!(accent_style(Level::Weak, true).contains("4px solid"));
        assert_ne!(level_name(Level::Strong), level_name(Level::Silent));
    }
}
