//! Review and edit a library score (T2.6, T3.2): jump between the bars that
//! don't add up, tap a note, drag it or tap a change. Every change is saved
//! at once, can be heard, undone and made again.

use dioxus::prelude::*;
use mm_core::editor::{Command, History, NoteRef, Score, hear, sounding_key};
use mm_core::journal::open_store;
use mm_core::library::{self, Entry};
use mm_core::review::{Edit, Spot, spots, to_draw};
use mm_core::transpose::{part_names, unplayable};
use mm_core::versions::{Version, restore};
use mm_core::{AudioEngine, Command as Sound};

use crate::library_view::{base64, mime};
use crate::{score, strings};

const BOX: &str = "mm-review";
const BUTTON: &str = "padding: 12px 8px; font-size: 14px;";
/// (sign, name, fix)
fn edits() -> [(&'static str, &'static str, Edit); 9] {
    [
        ("↑", strings::edit_up(), Edit::Up),
        ("↓", strings::edit_down(), Edit::Down),
        ("♯", strings::edit_sharper(), Edit::Sharper),
        ("♭", strings::edit_flatter(), Edit::Flatter),
        ("+", strings::edit_longer(), Edit::Longer),
        ("−", strings::edit_shorter(), Edit::Shorter),
        ("•", strings::edit_dot(), Edit::Dot),
        ("♪+", strings::edit_repeat(), Edit::Repeat),
        ("✕", strings::edit_remove(), Edit::Remove),
    ]
}

/// Start of the note ids in a bar.
fn bar_prefix(s: &Spot) -> String {
    format!("mm-{}-{}-", s.part, s.measure)
}

fn describe(s: &Spot) -> String {
    let why = if s.too_long {
        strings::review_too_long()
    } else {
        strings::review_too_short()
    };
    format!(
        "{} {}, {}: {why}",
        strings::play_bar(),
        s.number,
        s.part_name
    )
}

/// `first` is the score as opened; `music` always holds the newest version.
#[component]
pub fn ReviewView(
    entry: Entry,
    first: String,
    music: Signal<Option<String>>,
    photos: Vec<Entry>,
) -> Element {
    let mut entry = use_signal(|| entry);
    let mut selected = use_signal(|| None::<String>);
    let mut history = {
        let first = first.clone();
        use_signal(move || Score::from_musicxml(&first).ok().map(History::new))
    };
    let mut slur_from = use_signal(|| None::<NoteRef>);
    let mut engine = use_signal(|| None::<AudioEngine>);
    let mut current = use_signal(|| None::<Spot>);
    let mut status = use_signal(String::new);
    let mut refused = use_signal(|| 0_u32);
    let mut drawn = use_signal(String::new);
    let measure = use_signal(|| None::<usize>); // now playing, from 0
    let mut full = use_signal(|| false);
    let mut marks = use_signal(Vec::<String>::new); // notes played wrong
    let mut photo = use_signal(|| None::<String>);
    let dir = use_hook(|| mm_core::data_dir().unwrap_or_default());
    let to_check = use_memo(move || {
        let xml = music().unwrap_or_default();
        spots(&xml, &entry.read().kept).unwrap_or_default()
    });

    let red = use_memo(move || unplayable(&music().unwrap_or_default()));

    // Draw when the notes changed, then colour.
    use_effect(move || {
        let xml = music().unwrap_or_default();
        refused(); // colour again
        let mark = selected().unwrap_or_default();
        let bars: Vec<String> = to_check.read().iter().map(bar_prefix).collect();
        let mut red: Vec<String> = red.read().iter().flat_map(|u| u.notes.clone()).collect();
        red.extend(marks());
        let scroll = current.read().as_ref().map(bar_prefix);
        spawn(async move {
            if *drawn.peek() != xml {
                let result = match to_draw(&xml) {
                    Ok(with_ids) => score::draw(&with_ids, BOX).await,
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
            let _ = eval.send((BOX, mark, bars, red, scroll));
        });
    });
    let save_dir = dir.clone();
    let save = use_callback(move |xml: String| {
        match library::save_music(&save_dir, &entry.read(), &xml) {
            Ok(()) => {
                music.set(Some(xml));
                status.set(String::new());
                true
            }
            Err(e) => {
                status.set(e.to_string());
                false
            }
        }
    });
    // Let the changed note be heard. No sound is not worth an error message.
    let play = move |at: NoteRef| {
        if engine.peek().is_none() {
            engine.set(AudioEngine::start().ok());
        }
        if let (Some(e), Some(h)) = (engine.write().as_mut(), history.peek().as_ref())
            && let Some(player) = hear(h.score(), at, e.rate())
        {
            e.send(Sound::Score(Some(Box::new(player))));
        }
    };
    let apply = use_callback(move |command: Command| {
        let mut play = play;
        let done = match history.write().as_mut() {
            Some(h) => h.apply(&command).map(|()| h.score().to_musicxml()),
            None => return,
        };
        match done {
            Ok(xml) if music.peek().as_deref() == Some(xml.as_str()) => {}
            Ok(xml) => {
                if !save.call(xml) {
                    if let Some(h) = history.write().as_mut() {
                        h.undo();
                    }
                    return;
                }
                match command {
                    Command::Note(_, Edit::Remove) => selected.set(None),
                    Command::Note(at, _) | Command::Move(at, _) | Command::ToNote(at) => play(at),
                    _ => {}
                }
            }
            Err(e) => {
                status.set(e.to_string());
                refused += 1; // a dragged note jumps back
            }
        }
    });
    // Undo (`false`) or redo (`true`).
    let travel = use_callback(move |forward: bool| {
        let go = |forward: bool| {
            let mut guard = history.write();
            let h = guard.as_mut()?;
            let moved = if forward { h.redo() } else { h.undo() };
            moved.then(|| h.score().to_musicxml())
        };
        let mut go = go;
        if let Some(xml) = go(forward) {
            if save.call(xml) {
                selected.set(None);
            } else {
                go(!forward);
            }
        }
    });
    use_future(move || async move {
        let mut taps = document::eval(include_str!("review_taps.js"));
        if taps.send((BOX,)).is_ok() {
            while let Ok((id, steps)) = taps.recv::<(String, i8)>().await {
                let Ok(at) = id.parse::<NoteRef>() else {
                    continue;
                };
                if steps != 0 {
                    apply.call(Command::Move(at, steps));
                    continue;
                }
                current.set(None); // stay where the finger is
                selected.set(Some(id));
                status.set(String::new());
                if let Some(from) = slur_from.take() {
                    apply.call(Command::Slur(from, at));
                }
            }
        }
    });

    let bring_back = use_callback(move |v: Version| {
        let old = restore(&entry.read(), &v)
            .map_err(|e| e.to_string())
            .and_then(|xml| Score::from_musicxml(&xml).map_err(|e| e.to_string()));
        match old {
            Ok(score) if save.call(score.to_musicxml()) => {
                if let Some(h) = history.write().as_mut() {
                    h.put(score);
                }
                selected.set(None);
            }
            Ok(_) => {}
            Err(e) => status.set(e),
        }
    });
    let next = move |_| {
        let list = to_check.read();
        let after = current.read().as_ref().and_then(|c| {
            list.iter()
                .find(|s| (s.measure, s.part) > (c.measure, c.part))
        });
        let spot = after.or(list.first()).cloned();
        selected.set(None);
        current.set(spot);
    };
    let keep = move |_| {
        let Some(spot) = current() else { return };
        let mut changed = entry();
        changed.kept.push((spot.part, spot.measure));
        match open_store().and_then(|s| library::save_entry(&s, changed.id(), &changed)) {
            Ok(()) => {
                entry.set(changed);
                current.set(None);
            }
            Err(e) => status.set(e.to_string()),
        }
    };
    let left = to_check.read().len();
    let xml = music().unwrap_or(first);
    let at = selected().and_then(|id| id.parse::<NoteRef>().ok());
    let (score, can_undo, can_redo) = match history.read().as_ref() {
        Some(h) => (Some(h.score().clone()), h.can_undo(), h.can_redo()),
        None => (None, false, false),
    };

    rsx! {
        crate::score_play::PlayControls { xml: xml.clone(), measure }
        button {
            style: "padding: 12px; font-size: 16px;",
            onclick: move |_| full.set(true),
            {strings::pages_open()}
        }
        if full() {
            crate::page_view::PageView {
                what: crate::page_view::Pages::Score(xml.clone()),
                measure: measure(),
                onclose: move |()| full.set(false),
            }
        }
        details { style: "margin: 8px 0;",
            summary { {strings::check()} }
            crate::play_check::PlayCheck {
                xml: xml.clone(),
                parts: part_names(&xml),
                onmarks: move |m| marks.set(m),
            }
        }
        crate::transpose::TransposePanel { entry: entry(), xml: xml.clone() }
        crate::versions::VersionsPanel {
            entry: entry(),
            xml: xml.clone(),
            onrestore: move |v| bring_back.call(v),
        }
        crate::share::SharePanel { xml: xml.clone() }
        crate::export::ExportPanel { title: entry.read().title.clone(), xml }
        for u in red.read().iter() {
            p { "{strings::unplayable()} {u.instrument}: {u.notes.len()}" }
        }
        if !photos.is_empty() {
            label { style: "display: block; margin: 8px 0;",
                "{strings::review_photo()} "
                select {
                    style: "padding: 8px; font-size: 16px;",
                    onchange: move |e| {
                        let picked = photos.iter().find(|p| p.file == e.value());
                        photo
                            .set(
                                picked
                                    .and_then(|p| {
                                        let bytes = library::read_file(&dir, p).ok()?;
                                        Some(format!("data:{};base64,{}", mime(&p.file), base64(&bytes)))
                                    }),
                            );
                    },
                    option { value: "", {strings::review_no_photo()} }
                    for p in photos.iter() {
                        option { value: "{p.file}", "{p.title}" }
                    }
                }
            }
        }
        div { style: "display: flex; flex-wrap: wrap; gap: 8px; align-items: flex-start;",
            if let Some(src) = photo() {
                div { style: "flex: 1 1 300px; max-height: 30vh; overflow: auto; position: sticky; top: 0; z-index: 1;",
                    img { src, alt: strings::review_photo(), style: "width: 100%;" }
                }
            }
            div {
                id: BOX,
                role: "img",
                aria_label: "{entry.read().title}",
                style: "background: white; flex: 1 1 300px; min-width: 0; overflow-x: auto;",
            }
        }
        div { style: "position: sticky; bottom: 0; z-index: 2; background: white; border-top: 2px solid #333; padding: 8px 0;",
            p { role: "status", style: "margin: 4px 0;",
                if slur_from().is_some() {
                    {strings::edit_slur_hint()}
                } else if !status().is_empty() {
                    "{status}"
                } else if let Some(s) = current() {
                    {describe(&s)}
                } else if left > 0 {
                    "{strings::review_left()}: {left}"
                } else {
                    {strings::review_hint()}
                }
            }
            div { style: "display: flex; flex-wrap: wrap; gap: 6px;",
                if let Some(at) = at {
                    for (sign, name, edit) in edits() {
                        button {
                            aria_label: name,
                            style: BUTTON,
                            onclick: move |_| apply.call(Command::Note(at, edit)),
                            "{sign} {name}"
                        }
                    }
                }
                if left > 0 {
                    button { style: BUTTON, onclick: next, {strings::review_next()} }
                }
                if current().is_some() {
                    button { style: BUTTON, onclick: keep, {strings::review_keep()} }
                }
                if can_undo {
                    button { style: BUTTON, onclick: move |_| travel.call(false), {strings::review_undo()} }
                }
                if can_redo {
                    button { style: BUTTON, onclick: move |_| travel.call(true), {strings::redo()} }
                }
            }
            if let Some(score) = score {
                details { style: "margin: 8px 0;",
                    summary { {strings::fingering()} }
                    crate::fingering::FingeringPanel {
                        part: at.and_then(|n| score.parts.get(n.part)).or(score.parts.first()).map(|p| p.name.clone()),
                        note: at.and_then(|n| sounding_key(&score, n)),
                    }
                }
                crate::edit_tools::EditTools {
                    score,
                    at,
                    apply: move |c| apply.call(c),
                    onslur: move |from| slur_from.set(Some(from)),
                    onbad: move |()| status.set(strings::edit_not_read().to_string()),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spot_is_described_and_finds_its_notes() {
        let s = Spot {
            part: 1,
            measure: 4,
            part_name: "Flute".into(),
            number: "5".into(),
            too_long: true,
        };
        assert_eq!(describe(&s), "Bar 5, Flute: too many beats");
        // Bar 4 must not also match bars 40-49.
        assert_eq!(bar_prefix(&s), "mm-1-4-");
    }
}
