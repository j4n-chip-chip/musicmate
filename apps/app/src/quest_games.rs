//! Theory Quest games (T1.13): how each question is drawn, and Rhythm Runner.
//! The rules (right answer, timing windows) live in `mm_quest`.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use dioxus::prelude::*;
use mm_core::quest::{
    Game, Judgement, Prompt, judge_taps, key_name, major_key, note_name, onsets_ms,
};
use mm_core::{AudioEngine, Clef, Command, Hit, Meter, Setup, Sound};

use crate::{error_text, strings};

/// Rhythm Runner tempo.
const RHYTHM_BPM: f64 = 80.0;

/// The game's name.
pub fn game_name(g: Game) -> &'static str {
    match g {
        Game::NoteCatcher => strings::GAME_NOTE_CATCHER,
        Game::RhythmRunner => strings::GAME_RHYTHM,
        Game::KeyBuilder => strings::GAME_KEY_BUILDER,
        Game::CircleOfFifths => strings::GAME_CIRCLE,
        Game::Quiz => strings::GAME_QUIZ,
        Game::EarGym => strings::GAME_EAR_GYM,
        Game::Workshop => strings::GAME_WORKSHOP,
    }
}

/// The question in words.
pub fn prompt_text(p: &Prompt, rhythm: bool) -> String {
    let key = |f: i8| major_key(f).map(key_name).unwrap_or_default();
    match p {
        Prompt::NoteOnStaff { .. } => strings::Q_NOTE.to_string(),
        Prompt::Bar { .. } if rhythm => strings::Q_RHYTHM.to_string(),
        Prompt::Bar { .. } => strings::Q_COUNT.to_string(),
        Prompt::HalfStep { from, up } => {
            let q = if *up {
                strings::Q_HALF_UP
            } else {
                strings::Q_HALF_DOWN
            };
            format!("{q} {}?", note_name(*from))
        }
        Prompt::TwoNotes { low, high } => {
            format!(
                "{} → {}: {}",
                note_name(*low),
                note_name(*high),
                strings::Q_STEP
            )
        }
        Prompt::ScaleOf { fifths } => format!("{} {}?", strings::Q_SCALE, key(*fifths)),
        Prompt::Signature { fifths } => {
            format!("{} {}", strings::Q_SIGNATURE, signature_text(*fifths))
        }
        Prompt::NextOnCircle { from, clockwise } => {
            let q = if *clockwise {
                strings::Q_CIRCLE_CW
            } else {
                strings::Q_CIRCLE_ACW
            };
            format!("{q} {}?", key(*from))
        }
        other => crate::quest_later::prompt_text(other),
    }
}

/// A key signature as text, like "F# C#".
pub fn signature_text(fifths: i8) -> String {
    let signs: Vec<String> = major_key(fifths)
        .map(|k| k.signature())
        .unwrap_or_default()
        .into_iter()
        .map(|(s, a)| format!("{}{}", s.letter(), if a > 0 { "#" } else { "b" }))
        .collect();
    if signs.is_empty() {
        strings::NO_SHARPS_FLATS.to_string()
    } else {
        signs.join(" ")
    }
}

/// A note on a five-line staff, with ledger lines.
#[component]
pub fn Staff(clef: Clef, position: i8) -> Element {
    let y = |p: i32| 100 - p * 6;
    let pos = i32::from(position);
    let ledgers: Vec<i32> = (pos..=-2).chain(10..=pos).filter(|p| p % 2 == 0).collect();
    let clef_name = if clef == Clef::Bass {
        strings::BASS
    } else {
        strings::TREBLE
    };
    rsx! {
        svg { role: "img", "aria-label": strings::STAFF_LABEL, view_box: "0 0 240 160", width: "240", height: "160",
            for i in 0..5 {
                line { x1: "10", x2: "230", y1: "{y(i * 2)}", y2: "{y(i * 2)}", stroke: "#333", stroke_width: "1.5" }
            }
            for p in ledgers {
                line { x1: "118", x2: "162", y1: "{y(p)}", y2: "{y(p)}", stroke: "#333", stroke_width: "1.5" }
            }
            ellipse { cx: "140", cy: "{y(pos)}", rx: "8", ry: "6", fill: "#000" }
            text { x: "12", y: "155", font_size: "13", "{clef_name}" }
        }
    }
}

/// The 12 major keys round a circle, the start key marked.
#[component]
pub fn Circle(from: i8) -> Element {
    // Keys with more than 6 flats or sharps share a place with their twin.
    let here = (i32::from(from) + 5).rem_euclid(12) - 5;
    rsx! {
        svg { role: "img", "aria-label": strings::CIRCLE_LABEL, view_box: "0 0 240 240", width: "240", height: "240",
            circle { cx: "120", cy: "120", r: "90", fill: "none", stroke: "#999" }
            for f in -5..=6i32 {
                {
                    let a = f64::from(f) * std::f64::consts::PI / 6.0;
                    let (x, y) = (120.0 + 90.0 * a.sin(), 120.0 - 90.0 * a.cos());
                    let name = major_key(f as i8).map(key_name).unwrap_or_default().replace(" major", "");
                    let (fill, colour) = if f == here { ("#0072B2", "white") } else { ("white", "black") };
                    rsx! {
                        circle { cx: "{x:.1}", cy: "{y:.1}", r: "17", fill, stroke: "#333" }
                        text { x: "{x:.1}", y: "{y + 5.0:.1}", text_anchor: "middle", font_size: "14", fill: colour, "{name}" }
                    }
                }
            }
        }
    }
}

/// A bar as blocks as long as their notes, each with its name.
#[component]
pub fn BarView(lengths: Vec<u8>) -> Element {
    rsx! {
        div { style: "display: flex; gap: 4px; margin: 8px 0;",
            for l in lengths.iter().copied() {
                div {
                    style: "flex: {l}; padding: 10px 2px; text-align: center; border: 2px solid #333; background: #f4f4f4; font-size: 13px;",
                    "{length_name(l)}"
                }
            }
        }
    }
}

/// Name of a note length given in eighths.
pub fn length_name(eighths: u8) -> &'static str {
    match eighths {
        1 => strings::LEN_EIGHTH,
        2 => strings::LEN_QUARTER,
        3 => strings::LEN_DOTTED_QUARTER,
        4 => strings::LEN_HALF,
        6 => strings::LEN_DOTTED_HALF,
        _ => strings::LEN_WHOLE,
    }
}

fn judgement_name(j: Judgement) -> &'static str {
    match j {
        Judgement::Perfect => strings::PERFECT,
        Judgement::Good => strings::GOOD,
        Judgement::Early => strings::EARLY,
        Judgement::Late => strings::LATE,
        Judgement::Miss => strings::MISS,
    }
}

pub(crate) type Engine = Rc<RefCell<Option<AudioEngine>>>;

/// What Rhythm Runner is doing.
#[derive(Clone, PartialEq)]
enum Phase {
    Ready,
    /// Clicks are playing; the tapped bar starts at this sample once known.
    Running(Option<u64>),
    Judged(Vec<Judgement>, usize),
}

/// Plays one count-in bar of clicks, then judges taps on the next bar
/// against the speaker's own sample clock (output delay already taken off).
// shortcut: touch-screen delay is not measured, only the sound output delay; add a tap-calibration step if players are judged late on real phones.
#[component]
pub fn RhythmRunner(beats: u8, lengths: Vec<u8>, on_done: EventHandler<bool>) -> Element {
    let engine: Engine = use_hook(|| Rc::new(RefCell::new(None)));
    let mut phase = use_signal(|| Phase::Ready);
    let mut taps = use_signal(Vec::<u64>::new);
    let mut status = use_signal(String::new);
    let bar_ms = f64::from(beats) * 60_000.0 / RHYTHM_BPM;
    let notes = onsets_ms(&lengths, RHYTHM_BPM);

    use_future({
        let engine = engine.clone();
        let notes = notes.clone();
        move || {
            let engine = engine.clone();
            let notes = notes.clone();
            async move {
                let mut hits: Vec<Hit> = Vec::new();
                loop {
                    tokio::time::sleep(Duration::from_millis(15)).await;
                    let Phase::Running(start) = phase.peek().clone() else {
                        continue;
                    };
                    let mut slot = engine.borrow_mut();
                    let Some(e) = slot.as_mut() else { continue };
                    e.take_hits(&mut hits);
                    let rate = f64::from(e.rate());
                    let start = start.or_else(|| {
                        hits.iter()
                            .find(|h| h.bar == 1 && h.pulse == 0 && h.sub == 0)
                            .map(|h| h.sample)
                    });
                    let Some(start) = start else { continue };
                    let ms = |s: u64| (s as f64 - start as f64) * 1000.0 / rate;
                    let over = e
                        .audible_sample()
                        .is_some_and(|now| ms(now) > bar_ms + mm_core::quest::WINDOW_MS);
                    if !over {
                        phase.set(Phase::Running(Some(start)));
                        continue;
                    }
                    e.send(Command::Metronome(None));
                    let tapped: Vec<f64> = taps.peek().iter().map(|&s| ms(s)).collect();
                    let (j, extra) = judge_taps(&notes, &tapped);
                    phase.set(Phase::Judged(j, extra));
                }
            }
        }
    });
    use_drop({
        let engine = engine.clone();
        move || {
            if let Some(e) = engine.borrow_mut().as_mut() {
                e.send(Command::Metronome(None));
            }
        }
    });

    let start = {
        let engine = engine.clone();
        move |_| {
            let mut slot = engine.borrow_mut();
            if slot.is_none() {
                match AudioEngine::start() {
                    Ok(e) => *slot = Some(e),
                    Err(e) => return status.set(error_text(&e)),
                }
            }
            if let Some(e) = slot.as_mut() {
                e.send(Command::Metronome(Some((
                    Setup::new(RHYTHM_BPM, Meter::simple(u32::from(beats))),
                    Sound::Click,
                ))));
            }
            taps.write().clear();
            phase.set(Phase::Running(None));
        }
    };
    let tap = {
        let engine = engine.clone();
        move |_| {
            if let Some(now) = engine
                .borrow()
                .as_ref()
                .and_then(AudioEngine::audible_sample)
            {
                taps.write().push(now);
            }
        }
    };

    let current = phase();
    rsx! {
        BarView { lengths: lengths.clone() }
        p { "{beats} {strings::BEATS_IN_BAR} · {RHYTHM_BPM:.0} BPM" }
        match current {
            Phase::Ready => rsx! {
                button { style: "padding: 14px 28px; font-size: 18px;", aria_label: strings::START_RHYTHM, onclick: start, {strings::START_RHYTHM} }
            },
            Phase::Running(at) => rsx! {
                p { style: "font-size: 20px;", if at.is_some() { {strings::NOW_TAP} } else { {strings::LISTEN} } }
                button {
                    aria_label: strings::TAP_NOTE_LABEL,
                    style: "width: 100%; padding: 40px; font-size: 28px; touch-action: manipulation;",
                    onpointerdown: tap,
                    {strings::TAP_NOTE}
                }
            },
            Phase::Judged(j, extra) => {
                let right = mm_core::quest::rhythm_right(&j, extra);
                let names: Vec<&str> = j.iter().map(|x| judgement_name(*x)).collect();
                rsx! {
                    p { {names.join(" · ")} if extra > 0 { " · {extra} {strings::EXTRA_TAPS}" } }
                    button { style: "padding: 14px 28px; font-size: 18px;", aria_label: strings::NEXT, onclick: move |_| on_done.call(right), {strings::NEXT} }
                }
            }
        }
        if !status().is_empty() { p { role: "alert", "{status}" } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mm_core::quest::{Quest, Topic, generate};

    #[test]
    fn every_topic_has_a_question_text_and_game_name() {
        let quest = Quest::builtin().unwrap_or_else(|e| panic!("{e}"));
        for level in quest.levels() {
            for seed in 0..20 {
                let q = generate(level.topic, seed);
                let text = prompt_text(&q.prompt, level.topic == Topic::Rhythm);
                assert!(
                    !text.is_empty() && !text.contains("?  ") && !text.contains(" ?"),
                    "{text}"
                );
            }
            assert!(!game_name(level.topic.game()).is_empty());
        }
    }

    #[test]
    fn length_names_cover_every_generated_length() {
        for l in [1, 2, 3, 4, 6, 8] {
            assert!(!length_name(l).is_empty());
        }
        assert_eq!(length_name(3), strings::LEN_DOTTED_QUARTER);
    }
}
