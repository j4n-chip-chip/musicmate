//! Theory Quest games (T1.13): how each question is drawn, and Rhythm Runner.
//! The rules (right answer, timing windows) live in `mm_quest`.

use std::cell::RefCell;
use std::rc::Rc;

use dioxus::prelude::*;
use mm_core::quest::{Game, Judgement, Prompt, key_name, major_key, note_name, onsets_ms};
use mm_core::{AudioEngine, Clef};

use crate::strings;
use crate::tapping::Tapper;

/// Rhythm Runner tempo.
const RHYTHM_BPM: f64 = 80.0;

/// The game's name.
pub fn game_name(g: Game) -> &'static str {
    match g {
        Game::NoteCatcher => strings::game_note_catcher(),
        Game::RhythmRunner => strings::game_rhythm(),
        Game::KeyBuilder => strings::game_key_builder(),
        Game::CircleOfFifths => strings::game_circle(),
        Game::Quiz => strings::game_quiz(),
        Game::EarGym => strings::game_ear_gym(),
        Game::Workshop => strings::game_workshop(),
    }
}

/// The question in words.
pub fn prompt_text(p: &Prompt, rhythm: bool) -> String {
    let key = |f: i8| major_key(f).map(key_name).unwrap_or_default();
    match p {
        Prompt::NoteOnStaff { .. } => strings::q_note().to_string(),
        Prompt::Bar { .. } if rhythm => strings::q_rhythm().to_string(),
        Prompt::Bar { .. } => strings::q_count().to_string(),
        Prompt::HalfStep { from, up } => {
            let q = if *up {
                strings::q_half_up()
            } else {
                strings::q_half_down()
            };
            format!("{q} {}?", note_name(*from))
        }
        Prompt::TwoNotes { low, high } => {
            format!(
                "{} → {}: {}",
                note_name(*low),
                note_name(*high),
                strings::q_step()
            )
        }
        Prompt::ScaleOf { fifths } => format!("{} {}?", strings::q_scale(), key(*fifths)),
        Prompt::Signature { fifths } => {
            format!("{} {}", strings::q_signature(), signature_text(*fifths))
        }
        Prompt::NextOnCircle { from, clockwise } => {
            let q = if *clockwise {
                strings::q_circle_cw()
            } else {
                strings::q_circle_acw()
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
        strings::no_sharps_flats().to_string()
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
        strings::bass()
    } else {
        strings::treble()
    };
    rsx! {
        svg { role: "img", "aria-label": strings::staff_label(), view_box: "0 0 240 160", width: "240", height: "160",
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
        svg { role: "img", "aria-label": strings::circle_label(), view_box: "0 0 240 240", width: "240", height: "240",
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
        1 => strings::len_eighth(),
        2 => strings::len_quarter(),
        3 => strings::len_dotted_quarter(),
        4 => strings::len_half(),
        6 => strings::len_dotted_half(),
        _ => strings::len_whole(),
    }
}

pub fn judgement_name(j: Judgement) -> &'static str {
    match j {
        Judgement::Perfect => strings::perfect(),
        Judgement::Good => strings::good(),
        Judgement::Early => strings::early(),
        Judgement::Late => strings::late(),
        Judgement::Miss => strings::miss(),
    }
}

pub(crate) type Engine = Rc<RefCell<Option<AudioEngine>>>;

/// Tap one bar after a bar of clicks, then see how close each tap was.
#[component]
pub fn RhythmRunner(beats: u8, lengths: Vec<u8>, on_done: EventHandler<bool>) -> Element {
    let mut judged = use_signal(|| None::<(Vec<Judgement>, usize)>);
    rsx! {
        BarView { lengths: lengths.clone() }
        p { "{beats} {strings::beats_in_bar()} · {RHYTHM_BPM:.0} BPM" }
        if let Some((j, extra)) = judged() {
            {
                let right = mm_core::quest::rhythm_right(&j, extra);
                let names: Vec<&str> = j.iter().map(|x| judgement_name(*x)).collect();
                rsx! {
                    p { {names.join(" · ")} if extra > 0 { " · {extra} {strings::extra_taps()}" } }
                    button { style: "padding: 14px 28px; font-size: 18px;", aria_label: strings::next(), onclick: move |_| on_done.call(right), {strings::next()} }
                }
            }
        } else {
            Tapper {
                beats,
                bpm: RHYTHM_BPM,
                notes: onsets_ms(&lengths, RHYTHM_BPM),
                bars: 1,
                onjudged: move |r| judged.set(Some(r)),
            }
        }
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
        assert_eq!(length_name(3), strings::len_dotted_quarter());
    }
}
