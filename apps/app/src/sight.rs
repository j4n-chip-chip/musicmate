//! Sight-reading (T4.4): a new exercise for an instrument and a level, then
//! check the playing with the microphone. Rhythm trainer (T4.7): the same with
//! one note, tapped on the screen.

use dioxus::prelude::*;
use mm_core::Instrument;
use mm_core::practice::exercise;
use mm_core::quest::{Exercise, Judgement, SightLevel, rhythm_reading, sight_levels};

use crate::play_check::PlayCheck;
use crate::quest_games::judgement_name;
use crate::tapping::Tapper;
use crate::transpose::Menu;
use crate::{score, strings};

/// What a tapped rhythm was like: the sentence, the mistakes in words, and
/// the ids of their notes in the drawing.
fn result(
    rhythm: &Exercise,
    judged: &[Judgement],
    extra: usize,
) -> (String, Vec<(String, String)>) {
    let bad: Vec<(String, String)> = rhythm
        .starts_ms()
        .into_iter()
        .zip(judged)
        .filter(|(_, j)| !matches!(j, Judgement::Perfect | Judgement::Good))
        .map(|((bar, place, _), j)| {
            let note = rhythm.bars[bar][..=place]
                .iter()
                .filter(|n| n.0.is_some())
                .count();
            let text = format!(
                "{} {}, {} {note}: {}",
                strings::play_bar(),
                bar + 1,
                strings::rhythm_note(),
                judgement_name(*j)
            );
            (text, format!("mm-0-{bar}-{place}"))
        })
        .collect();
    let mut line = format!(
        "{} / {} {}",
        judged.len() - bad.len(),
        judged.len(),
        strings::rhythm_good()
    );
    if extra > 0 {
        line += &format!(" · {extra} {}", strings::extra_taps());
    }
    (line, bad)
}

#[component]
pub fn SightPanel(#[props(default)] rhythm: bool) -> Element {
    let box_id = if rhythm { "mm-rhythm" } else { "mm-sight" };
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
    let mut tapped = use_signal(|| None::<(u64, Exercise)>);
    let mut told = use_signal(|| (String::new(), Vec::<String>::new()));
    let mut drawn = use_signal(String::new);
    let names: Vec<String> = all.iter().map(|i| i.name.clone()).collect();
    // The names speak of notes and jumps; a rhythm has none.
    let level_names: Vec<String> = levels
        .iter()
        .enumerate()
        .map(|(i, l)| match rhythm {
            true => format!("{} ({} BPM)", i + 1, l.bpm),
            false => l.name.clone(),
        })
        .collect();

    // Draw a new exercise, then colour the notes that went wrong.
    use_effect(move || {
        let red = marks();
        let Some(xml) = music() else { return };
        spawn(async move {
            if *drawn.peek() != xml {
                let result = match mm_core::review::to_draw(&xml) {
                    Ok(with_ids) => score::draw(&with_ids, box_id).await,
                    Err(e) => Err(e.to_string()),
                };
                match result {
                    Ok((ms, _)) if ms >= 0.0 => drawn.set(xml),
                    Ok(_) => return status.set(strings::score_bad_file().to_string()),
                    Err(e) => return status.set(format!("{}: {e}", strings::error())),
                }
            }
            let eval = document::eval(include_str!("review_mark.js"));
            // Losing the colours is not worth an error message.
            let _ = eval.send((box_id, "", Vec::<String>::new(), red, None::<String>));
        });
    });
    let new = move |_| {
        let (Some(l), Some(i)) = (levels.get(level()), all.get(instrument())) else {
            return;
        };
        let seed = mm_core::journal::Time::now()
            .as_millisecond()
            .unsigned_abs();
        if rhythm {
            if let Some(e) = rhythm_reading(l, seed) {
                status.set(String::new());
                marks.set(Vec::new());
                told.set((String::new(), Vec::new()));
                music.set(Some(e.to_musicxml()));
                tapped.set(Some((seed, e)));
            }
            return;
        }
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
        if rhythm {
            p { {strings::rhythm_hint()} }
        } else {
            Menu {
                label: strings::instrument(),
                names,
                value: instrument(),
                onset: move |i| instrument.set(i),
            }
        }
        Menu {
            label: strings::sight_level(),
            names: level_names,
            value: level(),
            onset: move |i| level.set(i),
        }
        button {
            aria_label: strings::sight_new(),
            style: "padding: 14px 20px; font-size: 17px;",
            onclick: new,
            {strings::sight_new()}
        }
        if !status().is_empty() { p { role: "status", "{status}" } }
        div {
            id: box_id,
            role: "img",
            aria_label: if rhythm { strings::rhythm() } else { strings::sight() },
            style: "background: white; overflow-x: auto; margin: 8px 0;",
        }
        if let Some((seed, e)) = tapped() {
            Tapper {
                key: "{seed}",
                beats: e.beats,
                bpm: f64::from(e.bpm),
                notes: e.starts_ms().iter().map(|n| n.2).collect::<Vec<f64>>(),
                bars: e.bars.len(),
                onjudged: move |(judged, extra): (Vec<Judgement>, usize)| {
                    let (line, bad) = result(&e, &judged, extra);
                    let (texts, ids) = bad.into_iter().unzip();
                    told.set((line, texts));
                    marks.set(ids);
                },
            }
            p { role: "status", style: "font-size: 20px; font-weight: bold;", "{told.read().0}" }
            ul {
                for line in told.read().1.iter() { li { "{line}" } }
            }
        } else if let Some(xml) = music() {
            PlayCheck { xml, onmarks: move |m| marks.set(m) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rhythm_result_names_the_wrong_notes() {
        let note = "B4".parse().ok();
        let e = Exercise {
            fifths: 0,
            beats: 2,
            bpm: 60,
            clef: mm_core::Clef::Treble,
            bars: vec![vec![(note, 2), (note, 2)], vec![(None, 2), (note, 2)]],
        };
        let judged = [Judgement::Perfect, Judgement::Good, Judgement::Late];
        let (line, bad) = result(&e, &judged, 1);
        assert!(line.starts_with("2 / 3 ") && line.contains(" 1 "), "{line}");
        assert_eq!(
            bad,
            [("Bar 2, note 1: Late".to_string(), "mm-0-1-1".to_string())]
        );
    }
}
