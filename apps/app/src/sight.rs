//! Sight-reading (T4.4): a new exercise for an instrument and a level, then
//! check the playing with the microphone.

use dioxus::prelude::*;
use mm_core::Instrument;
use mm_core::practice::exercise;
use mm_core::quest::{SightLevel, sight_levels};

use crate::play_check::PlayCheck;
use crate::transpose::Menu;
use crate::{score, strings};

const BOX: &str = "mm-sight";

#[component]
pub fn SightPanel() -> Element {
    let all = use_hook(|| mm_core::instruments().unwrap_or_default());
    let levels: Vec<SightLevel> = use_hook(|| sight_levels().unwrap_or_default());
    let mut instrument = use_signal(|| {
        let mine = mm_core::load_tuner_settings().pick(&all).cloned();
        let same = |i: &Instrument| Some(&i.name) == mine.as_ref().map(|m| &m.name);
        all.iter().position(same).unwrap_or(0)
    });
    let mut level = use_signal(|| 0_usize);
    let mut music = use_signal(|| None::<String>);
    let mut status = use_signal(String::new);
    let mut marks = use_signal(Vec::<String>::new);
    let mut drawn = use_signal(String::new);
    let names: Vec<String> = all.iter().map(|i| i.name.clone()).collect();
    let level_names: Vec<String> = levels.iter().map(|l| l.name.clone()).collect();

    // Draw a new exercise, then colour the notes that went wrong.
    use_effect(move || {
        let red = marks();
        let Some(xml) = music() else { return };
        spawn(async move {
            if *drawn.peek() != xml {
                let result = match mm_core::review::to_draw(&xml) {
                    Ok(with_ids) => score::draw(&with_ids, BOX).await,
                    Err(e) => Err(e.to_string()),
                };
                match result {
                    Ok((ms, _)) if ms >= 0.0 => drawn.set(xml),
                    Ok(_) => return status.set(strings::SCORE_BAD_FILE.to_string()),
                    Err(e) => return status.set(format!("{}: {e}", strings::ERROR)),
                }
            }
            let eval = document::eval(include_str!("review_mark.js"));
            // Losing the colours is not worth an error message.
            let _ = eval.send((BOX, "", Vec::<String>::new(), red, None::<String>));
        });
    });
    let new = move |_| {
        let (Some(l), Some(i)) = (levels.get(level()), all.get(instrument())) else {
            return;
        };
        let seed = mm_core::journal::Time::now()
            .as_millisecond()
            .unsigned_abs();
        match exercise(l, i, seed) {
            Ok(xml) => {
                status.set(String::new());
                music.set(Some(xml));
            }
            Err(e) => status.set(e.to_string()),
        }
    };

    rsx! {
        document::Script { src: score::VEROVIO }
        Menu {
            label: strings::INSTRUMENT,
            names,
            value: instrument(),
            onset: move |i| instrument.set(i),
        }
        Menu {
            label: strings::SIGHT_LEVEL,
            names: level_names,
            value: level(),
            onset: move |i| level.set(i),
        }
        button {
            aria_label: strings::SIGHT_NEW,
            style: "padding: 14px 20px; font-size: 17px;",
            onclick: new,
            {strings::SIGHT_NEW}
        }
        if !status().is_empty() { p { role: "status", "{status}" } }
        div {
            id: BOX,
            role: "img",
            aria_label: strings::SIGHT,
            style: "background: white; overflow-x: auto; margin: 8px 0;",
        }
        if let Some(xml) = music() {
            PlayCheck { xml, onmarks: move |m| marks.set(m) }
        }
    }
}
