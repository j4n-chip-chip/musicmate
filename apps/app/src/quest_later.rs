//! Theory Quest worlds 3 to 8 (T4.2): their questions in words, the ear gym's
//! play button and the four voices of the Composer's Workshop.

use std::cell::RefCell;
use std::rc::Rc;

use dioxus::prelude::*;
use mm_core::quest::ScaleKind;
use mm_core::quest::{
    Chord4, Hear, Prompt, Tone, key_name, major_key, note_name, sound, voice_ranges,
};
use mm_core::{AudioEngine, Command, Pitch};

use crate::quest_games::Engine;
use crate::{error_text, strings};

/// The question in words.
pub fn prompt_text(p: &Prompt) -> String {
    let key = |f: i8| major_key(f).map(key_name).unwrap_or_default();
    let names = |notes: &[Pitch]| -> String {
        let names: Vec<String> = notes.iter().map(|n| note_name(*n)).collect();
        names.join(" ")
    };
    match p {
        Prompt::MinorSignature { fifths } => format!(
            "{} {}",
            strings::q_minor_signature(),
            crate::quest_games::signature_text(*fifths)
        ),
        Prompt::RelativeMinor { fifths } => format!("{} {}?", strings::q_relative(), key(*fifths)),
        Prompt::MinorScaleOf { tonic, kind } => {
            let kind = match kind {
                ScaleKind::HarmonicMinor => strings::scale_harmonic_minor(),
                ScaleKind::MelodicMinor => strings::scale_melodic_minor(),
                _ => strings::scale_natural_minor(),
            };
            format!("{} {} {kind}?", strings::q_which_is(), note_name(*tonic))
        }
        Prompt::Interval { low, high } => format!(
            "{} → {}: {}",
            with_octave(*low),
            with_octave(*high),
            strings::q_interval()
        ),
        Prompt::Chord { notes } => format!("{}: {}", names(notes), strings::q_chord()),
        Prompt::Inversion { notes } => format!("{}: {}", names(notes), strings::q_inversion()),
        Prompt::Degree { fifths, degree } => format!(
            "{} {degree} {} {}?",
            strings::q_which_chord(),
            strings::q_in(),
            key(*fifths)
        ),
        Prompt::Meter { top, bottom } => format!("{} {top}/{bottom}?", strings::q_meter()),
        Prompt::Tempo { fastest: true } => strings::q_fastest().to_string(),
        Prompt::Tempo { fastest: false } => strings::q_slowest().to_string(),
        Prompt::Cadence { fifths, chords } => format!(
            "{}: {} → {}. {}",
            key(*fifths),
            chords[0],
            chords[1],
            strings::q_cadence()
        ),
        Prompt::ModeOf { notes } => format!("{}: {}", names(notes), strings::q_mode()),
        Prompt::DominantOf { fifths, degree } => format!(
            "{} {degree} {} {}?",
            strings::q_dominant(),
            strings::q_in(),
            key(*fifths)
        ),
        Prompt::Listen { what, .. } => match what {
            Hear::Interval => strings::q_hear_interval().to_string(),
            Hear::Chord => strings::q_hear_chord().to_string(),
            Hear::Scale => strings::q_hear_scale().to_string(),
            Hear::Rhythm => strings::q_hear_rhythm().to_string(),
            Hear::Melody(first) => format!("{} {}.", strings::q_hear_melody(), note_name(*first)),
        },
        Prompt::Voices { key, .. } => format!("{}: {}", key_name(*key), strings::q_voices()),
        // Worlds 1 and 2 are in `quest_games`.
        _ => String::new(),
    }
}

fn with_octave(p: Pitch) -> String {
    format!("{}{}", note_name(p), p.octave())
}

/// Plays the sound of an ear gym question, as often as you like.
#[component]
pub fn ListenButton(tones: Vec<Tone>) -> Element {
    let engine: Engine = use_hook(|| Rc::new(RefCell::new(None)));
    let mut status = use_signal(String::new);
    use_drop({
        let engine = engine.clone();
        move || {
            if let Some(e) = engine.borrow_mut().as_mut() {
                e.send(Command::Score(None));
            }
        }
    });
    let play = move |_| {
        let mut slot = engine.borrow_mut();
        if slot.is_none() {
            match AudioEngine::start() {
                Ok(e) => *slot = Some(e),
                Err(e) => return status.set(error_text(&e)),
            }
        }
        if let Some(e) = slot.as_mut() {
            let player = sound(&tones, e.rate());
            e.send(Command::Score(Some(Box::new(player))));
        }
    };
    rsx! {
        button {
            aria_label: strings::play_sound_label(),
            style: "padding: 14px 28px; font-size: 18px; margin-bottom: 12px;",
            onclick: play,
            {strings::play_sound()}
        }
        if !status().is_empty() { p { role: "alert", "{status}" } }
    }
}

/// Two chords for four voices, highest voice first, with what each can sing.
#[component]
pub fn VoiceTable(chords: [Chord4; 2]) -> Element {
    let cell = "padding: 8px; border: 1px solid #999; text-align: left;";
    rsx! {
        table { style: "border-collapse: collapse; margin: 8px 0; font-size: 17px;",
            thead {
                tr {
                    th { style: cell, {strings::voice()} }
                    th { style: cell, "{strings::voice_chord()} 1" }
                    th { style: cell, "{strings::voice_chord()} 2" }
                    th { style: cell, {strings::voice_range()} }
                }
            }
            tbody {
                for (v, (name, lowest, highest)) in voice_ranges().into_iter().enumerate().take(4) {
                    tr {
                        th { style: cell, "{name}" }
                        td { style: cell, {with_octave(chords[0][v])} }
                        td { style: cell, {with_octave(chords[1][v])} }
                        td { style: cell, "{with_octave(lowest)} – {with_octave(highest)}" }
                    }
                }
            }
        }
    }
}
