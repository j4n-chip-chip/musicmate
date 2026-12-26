//! Drone screen (T1.8): hold any note to play along with. Follows the
//! tuner's A4 setting and note names.

use dioxus::prelude::*;
use mm_core::{AudioEngine, Command, DRONE_RANGE, DroneAction, Health, NoteNames, Pitch, Timbre};

use crate::tuner_settings::Choice;
use crate::{error_text, health_text, strings};

#[component]
pub fn DroneScreen() -> Element {
    let tuner = use_hook(mm_core::load_tuner_settings);
    let mut settings = use_signal(mm_core::load_drone_settings);
    let mut engine = use_signal(|| None::<AudioEngine>);
    let mut playing = use_signal(|| false);
    let mut status = use_signal(String::new);
    let a4 = tuner.a4_hz;

    // Send the drone as it is now (or silence) to the speaker.
    let mut send = move |on: bool| {
        let s = settings.read().clone();
        if let Some(e) = engine.write().as_mut() {
            e.send(Command::Drone(on.then_some((s.hz(a4), s.timbre, s.volume))));
        }
    };
    let mut act = move |action: DroneAction| {
        settings.write().apply(action);
        if playing() {
            send(true);
        }
        if !mm_core::save_drone_settings(&settings.read()) {
            status.set(strings::not_saved().to_string());
        }
    };
    let toggle = move |_| {
        if engine
            .read()
            .as_ref()
            .is_some_and(|e| e.health() != Health::Ok)
        {
            engine.set(None);
            playing.set(false);
        }
        if engine.read().is_none() {
            match AudioEngine::start() {
                Ok(e) => engine.set(Some(e)),
                Err(e) => return status.set(error_text(&e)),
            }
        }
        let on = !playing();
        send(on);
        playing.set(on);
        status.set(String::new());
    };

    let s = settings.read().clone();
    crate::journal::use_practice(mm_core::journal::Source::Drone, playing());
    let health = engine
        .read()
        .as_ref()
        .map_or(Health::Ok, AudioEngine::health);
    let name = |midi: u8| note_name(Pitch::from_midi(midi, tuner.flats), tuner.names);

    rsx! {
        h1 { {strings::drone_title()} }
        div { style: "font-size: 56px; font-weight: bold; text-align: center;", "{name(s.midi)}" }
        p { style: "text-align: center; font-size: 20px;", "{s.hz(a4):.2} Hz" }

        label { r#for: "drone-note", {strings::drone_note()} }
        select {
            id: "drone-note",
            style: "font-size: 18px; width: 100%; padding: 8px; margin: 4px 0 12px;",
            onchange: move |e| {
                if let Ok(m) = e.value().parse::<u8>() {
                    act(DroneAction::Note(m));
                }
            },
            for m in DRONE_RANGE.0..=DRONE_RANGE.1 {
                option { value: "{m}", selected: m == s.midi, "{name(m)}" }
            }
        }
        div { style: "display: flex; gap: 6px;",
            for (step, text) in [(-12i16, "−8va"), (-1, "−½"), (1, "+½"), (12, "+8va")] {
                button {
                    aria_label: "{strings::drone_note()} {text}",
                    style: "flex: 1; padding: 12px; font-size: 18px;",
                    onclick: move |_| {
                        let m = (i16::from(settings.read().midi) + step).clamp(0, 127);
                        act(DroneAction::Note(u8::try_from(m).unwrap_or(DRONE_RANGE.0)));
                    },
                    "{text}"
                }
            }
        }
        button {
            aria_label: strings::drone_play_label(),
            style: "width: 100%; padding: 18px; font-size: 22px; margin: 12px 0;",
            onclick: toggle,
            if playing() { {strings::stop()} } else { {strings::play_music()} }
        }
        if let Some(problem) = health_text(health) { p { role: "alert", {problem} } }
        if !status().is_empty() { p { role: "status", "{status}" } }

        Choice {
            label: strings::drone_sound(),
            options: Timbre::ALL.iter().map(|t| (timbre_name(*t), *t == s.timbre)).collect(),
            onpick: move |i: usize| act(DroneAction::Timbre(Timbre::ALL[i.min(Timbre::ALL.len() - 1)])),
        }
        label { style: "display: block; margin: 8px 0;",
            "{strings::volume()}"
            input {
                r#type: "range", min: 0, max: 100,
                value: "{(s.volume * 100.0).round()}",
                style: "width: 100%;",
                oninput: move |e| {
                    if let Ok(v) = e.value().parse::<f32>() {
                        act(DroneAction::Volume(v / 100.0));
                    }
                },
            }
        }
        p { "{strings::drone_a4()} {a4:.0} Hz. {strings::drone_a4_help()}" }
    }
}

/// The note with its octave (solfège has none, so letters always show).
fn note_name(p: Pitch, names: NoteNames) -> String {
    match names {
        NoteNames::Letters => p.to_string(),
        _ => format!("{p} / {}", p.solfege()),
    }
}

fn timbre_name(timbre: Timbre) -> &'static str {
    match timbre {
        Timbre::Sine => strings::timbre_sine(),
        Timbre::Organ => strings::timbre_organ(),
        Timbre::Cello => strings::timbre_cello(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_timbre_has_its_own_name() {
        let mut names: Vec<&str> = Timbre::ALL.iter().map(|t| timbre_name(*t)).collect();
        names.dedup();
        assert_eq!(names.len(), Timbre::ALL.len());
    }

    #[test]
    fn note_names_always_show_the_octave() {
        let a3 = Pitch::from_midi(57, false);
        assert_eq!(note_name(a3, NoteNames::Letters), "A3");
        assert_eq!(note_name(a3, NoteNames::Solfege), "A3 / La");
        assert_eq!(
            note_name(Pitch::from_midi(58, true), NoteNames::Both),
            "Bb3 / Tib"
        );
    }
}
