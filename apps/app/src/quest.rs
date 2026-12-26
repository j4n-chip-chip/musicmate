//! Theory Quest screen (T1.13): lesson map, rounds of each game, placement
//! test and results. Rules and scoring live in `mm_quest`; progress is saved
//! with `mm_core::quest`.

use dioxus::prelude::*;
use mm_core::journal::{Time, open_store};
use mm_core::quest::{
    self, Game, Play, Progress, Prompt, Quest, RoundResult, placement_questions, round,
};

use crate::quest_games::{BarView, Circle, RhythmRunner, Staff, game_name, prompt_text};
use crate::quest_later::{ListenButton, VoiceTable};
use crate::strings;

/// Days since 1970, for review scheduling.
fn today() -> i64 {
    Time::now().as_second().div_euclid(86_400)
}

/// Seed that changes each time a round starts.
fn seed() -> u64 {
    Time::now().as_millisecond().unsigned_abs()
}

#[derive(Clone, PartialEq)]
enum View {
    Map,
    /// Playing a level, or the placement test (with each question's level id).
    Round(Option<String>, Vec<String>),
    Done(String, RoundResult),
    Placed(usize),
}

#[component]
pub fn QuestScreen() -> Element {
    let quest = use_hook(|| Quest::builtin().map_err(|e| e.to_string()));
    let mut progress = use_signal(Progress::default);
    let mut status = use_signal(String::new);
    let mut view = use_signal(|| View::Map);
    let mut play = use_signal(|| Play::new(Vec::new()));
    use_effect(
        move || match open_store().and_then(|st| quest::load_progress(&st)) {
            Ok(p) => progress.set(p),
            Err(e) => status.set(e.to_string()),
        },
    );
    let mut save = move || {
        if let Err(e) = open_store().and_then(|st| quest::save_progress(&st, &progress.read())) {
            status.set(e.to_string());
        }
    };
    let quest = match quest {
        Ok(q) => q,
        Err(e) => return rsx! { p { role: "alert", "{e}" } },
    };

    let finish = {
        let quest = quest.clone();
        move || {
            let p = play.read().clone();
            if let View::Round(level, ids) = view() {
                match level {
                    Some(id) => {
                        let r = progress.write().finish_round(
                            &quest,
                            &id,
                            p.correct(),
                            p.total(),
                            today(),
                        );
                        view.set(View::Done(id, r));
                    }
                    None => {
                        let answers: Vec<(String, bool)> =
                            ids.into_iter().zip(p.results().iter().copied()).collect();
                        let world = progress.write().place(&quest, &answers, today());
                        view.set(View::Placed(world));
                    }
                }
                save();
            }
        }
    };
    let answered = move |right: bool| {
        play.write().mark(right);
    };

    let body = match view() {
        View::Map => {
            let p = progress.read().clone();
            let open = p.unlocked(&quest);
            let due = p.due_reviews(today());
            let fresh = p.best.is_empty();
            rsx! {
                p { style: "font-size: 18px;", "{p.xp} {strings::xp()}" }
                if fresh {
                    button {
                        style: "padding: 10px; margin-bottom: 12px;",
                        aria_label: strings::placement(),
                        onclick: {
                            let quest = quest.clone();
                            move |_| {
                                let test = placement_questions(&quest, seed());
                                let ids = test.iter().map(|(id, _)| id.clone()).collect();
                                play.set(Play::new(test.into_iter().map(|(_, q)| q).collect()));
                                view.set(View::Round(None, ids));
                            }
                        },
                        {strings::placement()}
                    }
                }
                for (n, world) in quest.worlds.iter().enumerate() {
                    h2 { style: "font-size: 20px;", "{world.name}" }
                    if p.badges.contains(&format!("world:{}", n + 1)) {
                        p { style: "font-weight: bold;", "🏅 {strings::certificate()} {world.name}" }
                    }
                    for level in world.levels.iter() {
                        {
                            let unlocked = open.contains(&level.id.as_str());
                            let best = p.best.get(&level.id).copied();
                            let level = level.clone();
                            let is_due = due.contains(&level.id.as_str());
                            rsx! {
                                div { style: "display: flex; align-items: center; gap: 8px; padding: 8px; border-bottom: 1px solid #ddd;",
                                    div { style: "flex: 1;",
                                        div { style: "font-weight: bold;", "{level.name}" }
                                        div { style: "font-size: 13px; color: #555;",
                                            {game_name(level.topic.game())}
                                            if let Some(b) = best { " · {strings::best()} {b}%" }
                                            if is_due { " · {strings::review_due()}" }
                                            if !unlocked { " · {strings::locked()}" }
                                        }
                                    }
                                    button {
                                        disabled: !unlocked,
                                        aria_label: "{strings::play_label()}: {level.name}",
                                        style: "padding: 10px 16px;",
                                        onclick: move |_| {
                                            play.set(Play::new(round(&level, seed())));
                                            view.set(View::Round(Some(level.id.clone()), Vec::new()));
                                        },
                                        {strings::play()}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        View::Round(level_id, _) => {
            let p = play.read().clone();
            let level = level_id
                .as_ref()
                .and_then(|id| quest.levels().find(|l| &l.id == id))
                .cloned();
            let Some(q) = p.current().cloned() else {
                return rsx! { p { {strings::round_done()} } };
            };
            let game = q.topic.game();
            let rhythm = game == Game::RhythmRunner;
            let mut finish = finish.clone();
            let quest_next = quest.clone();
            rsx! {
                div { style: "display: flex; justify-content: space-between;",
                    button { aria_label: strings::quit(), onclick: move |_| view.set(View::Map), {strings::quit()} }
                    // The placement test can stop early, so it shows no total.
                    span { if level_id.is_some() { "{p.position() + 1} / {p.total()}" } else { "{p.position() + 1}" } }
                }
                h2 { style: "font-size: 20px;", {game_name(game)} }
                if let Some(level) = level {
                    if level.lesson > 0 {
                        // shortcut: lesson PDFs are not in the app yet; this button gets its target when the owner maps lessons to levels.
                        button { disabled: true, aria_label: strings::read_lesson(), {strings::read_lesson()} }
                    } else {
                        p { style: "font-size: 13px; color: #555;", {strings::lesson_soon()} }
                    }
                }
                p { style: "font-size: 18px;", {prompt_text(&q.prompt, rhythm)} }
                match q.prompt.clone() {
                    Prompt::NoteOnStaff { clef, position, .. } => rsx! { Staff { clef, position } },
                    Prompt::NextOnCircle { from, .. } => rsx! { Circle { from } },
                    Prompt::Bar { lengths, .. } if !rhythm => rsx! { BarView { lengths } },
                    Prompt::Listen { tones, .. } => rsx! {
                        ListenButton { key: "{p.position()}", tones }
                    },
                    Prompt::Voices { chords, .. } => rsx! { VoiceTable { chords } },
                    _ => rsx! {},
                }
                if rhythm && p.answered().is_none() {
                    if let Prompt::Bar { beats, lengths } = q.prompt.clone() {
                        RhythmRunner { key: "{p.position()}", beats, lengths, on_done: answered }
                    }
                }
                if !rhythm {
                    div { style: "display: grid; gap: 8px;",
                        for (i, choice) in q.choices.iter().enumerate() {
                            {
                                let colour = match p.answered() {
                                    Some(_) if i == q.answer => "#009E73",
                                    _ => "#ffffff",
                                };
                                rsx! {
                                    button {
                                        aria_label: "{choice}",
                                        style: "padding: 14px; font-size: 17px; text-align: left; background: {colour}; border: 2px solid #333;",
                                        onclick: move |_| { play.write().pick(i); },
                                        "{choice}"
                                    }
                                }
                            }
                        }
                    }
                }
                if let Some(right) = p.answered() {
                    p { role: "status", style: "font-size: 18px; font-weight: bold;",
                        if right { {strings::right()} } else if rhythm { {strings::rhythm_wrong()} } else { "{strings::wrong()} {q.choices.get(q.answer).cloned().unwrap_or_default()}" }
                    }
                    button {
                        aria_label: strings::next(),
                        style: "padding: 14px 28px; font-size: 18px;",
                        onclick: move |_| {
                            play.write().next();
                            if play.read().done() || placement_over(&quest_next, &view.read(), play.read().results()) {
                                finish();
                            }
                        },
                        {strings::next()}
                    }
                }
            }
        }
        View::Done(id, r) => {
            let name = quest
                .levels()
                .find(|l| l.id == id)
                .map(|l| l.name.clone())
                .unwrap_or_default();
            rsx! {
                h2 { "{strings::round_done()}: {name}" }
                p { style: "font-size: 32px; font-weight: bold;", "{r.percent}%" }
                p { if r.passed { {strings::passed()} } else { {strings::not_passed()} } }
                p { "+{r.xp} {strings::xp()}" }
                for b in r.new_badges.iter() {
                    p { "🏅 {strings::new_badge()}: {badge_name(&quest, b)}" }
                }
                button { aria_label: strings::quit(), style: "padding: 12px;", onclick: move |_| view.set(View::Map), {strings::quit()} }
            }
        }
        View::Placed(world) => {
            let name = quest
                .worlds
                .get(world)
                .map_or_else(String::new, |w| w.name.clone());
            rsx! {
                p { style: "font-size: 18px;", "{strings::placement_done()} {name}." }
                button { aria_label: strings::quit(), style: "padding: 12px;", onclick: move |_| view.set(View::Map), {strings::quit()} }
            }
        }
    };

    rsx! {
        h1 { {strings::quest_title()} }
        {body}
        if !status().is_empty() { p { role: "alert", "{status}" } }
    }
}

/// Whether this is the placement test and it has found the player's world.
fn placement_over(quest: &Quest, view: &View, results: &[bool]) -> bool {
    let View::Round(None, ids) = view else {
        return false;
    };
    let answers: Vec<(String, bool)> = ids.iter().cloned().zip(results.iter().copied()).collect();
    Progress::placement_over(quest, &answers)
}

/// "level:w1-treble" → the level's name; "world:1" → the world's name.
fn badge_name(quest: &Quest, badge: &str) -> String {
    match badge.split_once(':') {
        Some(("level", id)) => quest.levels().find(|l| l.id == id).map(|l| l.name.clone()),
        Some(("world", n)) => n
            .parse::<usize>()
            .ok()
            .and_then(|n| quest.worlds.get(n.wrapping_sub(1)))
            .map(|w| w.name.clone()),
        _ => None,
    }
    .unwrap_or_else(|| badge.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_placement_test_stops_early() {
        let quest = Quest::builtin().unwrap_or_else(|e| panic!("{e}"));
        let ids: Vec<String> = placement_questions(&quest, 1)
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        let wrong = vec![false; ids.len() / 2];
        let test = View::Round(None, ids.clone());
        assert!(!placement_over(&quest, &test, &wrong[..1]));
        assert!(placement_over(&quest, &test, &wrong));
        let level = View::Round(Some("w1-treble".into()), ids);
        assert!(!placement_over(&quest, &level, &wrong));
    }

    #[test]
    fn badges_have_readable_names() {
        let quest = Quest::builtin().unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            badge_name(&quest, "level:w1-treble"),
            quest.worlds[0].levels[0].name
        );
        assert_eq!(badge_name(&quest, "world:2"), quest.worlds[1].name);
        assert_eq!(badge_name(&quest, "odd"), "odd");
    }
}
