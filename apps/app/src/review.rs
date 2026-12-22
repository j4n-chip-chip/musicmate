//! Review a library score (T2.6): jump between the bars that don't add
//! up, tap a note, tap a fix. Every fix is saved at once and can be undone.

use dioxus::prelude::*;
use mm_core::journal::open_store;
use mm_core::library::{self, Entry};
use mm_core::review::{Edit, Spot, fix, spots, to_draw};
use mm_core::transpose::unplayable;

use crate::library_view::{base64, mime};
use crate::{score, strings};

const BOX: &str = "mm-review";
const BUTTON: &str = "padding: 12px 8px; font-size: 14px;";
/// (sign, name, fix)
const EDITS: [(&str, &str, Edit); 9] = [
    ("↑", strings::EDIT_UP, Edit::Up),
    ("↓", strings::EDIT_DOWN, Edit::Down),
    ("♯", strings::EDIT_SHARPER, Edit::Sharper),
    ("♭", strings::EDIT_FLATTER, Edit::Flatter),
    ("+", strings::EDIT_LONGER, Edit::Longer),
    ("−", strings::EDIT_SHORTER, Edit::Shorter),
    ("•", strings::EDIT_DOT, Edit::Dot),
    ("♪+", strings::EDIT_REPEAT, Edit::Repeat),
    ("✕", strings::EDIT_REMOVE, Edit::Remove),
];

/// Start of the note ids in a bar.
fn bar_prefix(s: &Spot) -> String {
    format!("mm-{}-{}-", s.part, s.measure)
}

fn describe(s: &Spot) -> String {
    let why = if s.too_long {
        strings::REVIEW_TOO_LONG
    } else {
        strings::REVIEW_TOO_SHORT
    };
    format!("{} {}, {}: {why}", strings::PLAY_BAR, s.number, s.part_name)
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
    let mut undo = use_signal(Vec::<String>::new);
    let mut current = use_signal(|| None::<Spot>);
    let mut status = use_signal(String::new);
    let mut drawn = use_signal(String::new);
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
        let mark = selected().unwrap_or_default();
        let bars: Vec<String> = to_check.read().iter().map(bar_prefix).collect();
        let red: Vec<String> = red.read().iter().flat_map(|u| u.notes.clone()).collect();
        let scroll = current.read().as_ref().map(bar_prefix);
        spawn(async move {
            if *drawn.peek() != xml {
                let result = match to_draw(&xml) {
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
            let _ = eval.send((BOX, mark, bars, red, scroll));
        });
    });
    use_future(move || async move {
        let mut taps = document::eval(include_str!("review_taps.js"));
        if taps.send((BOX,)).is_ok() {
            while let Ok(id) = taps.recv::<String>().await {
                current.set(None); // stay where the finger is
                selected.set(Some(id));
                status.set(String::new());
            }
        }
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
    let apply = use_callback(move |edit: Edit| {
        let (Some(id), Some(old)) = (selected(), music()) else {
            return;
        };
        let fixed = id.parse().and_then(|at| fix(&old, at, edit));
        match fixed {
            Ok(xml) => {
                if save.call(xml) {
                    undo.write().push(old);
                    if edit == Edit::Remove {
                        selected.set(None);
                    }
                }
            }
            Err(e) => status.set(e.to_string()),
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

    rsx! {
        crate::score_play::PlayControls { xml: xml.clone() }
        crate::transpose::TransposePanel { entry: entry(), xml: xml.clone() }
        crate::export::ExportPanel { title: entry.read().title.clone(), xml }
        for u in red.read().iter() {
            p { "{strings::UNPLAYABLE} {u.instrument}: {u.notes.len()}" }
        }
        if !photos.is_empty() {
            label { style: "display: block; margin: 8px 0;",
                "{strings::REVIEW_PHOTO} "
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
                    option { value: "", {strings::REVIEW_NO_PHOTO} }
                    for p in photos.iter() {
                        option { value: "{p.file}", "{p.title}" }
                    }
                }
            }
        }
        div { style: "display: flex; flex-wrap: wrap; gap: 8px; align-items: flex-start;",
            if let Some(src) = photo() {
                div { style: "flex: 1 1 300px; max-height: 30vh; overflow: auto; position: sticky; top: 0; z-index: 1;",
                    img { src, alt: strings::REVIEW_PHOTO, style: "width: 100%;" }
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
                if !status().is_empty() {
                    "{status}"
                } else if let Some(s) = current() {
                    {describe(&s)}
                } else if left > 0 {
                    "{strings::REVIEW_LEFT}: {left}"
                } else {
                    {strings::REVIEW_HINT}
                }
            }
            div { style: "display: flex; flex-wrap: wrap; gap: 6px;",
                if selected().is_some() {
                    for (sign, name, edit) in EDITS {
                        button {
                            aria_label: name,
                            style: BUTTON,
                            onclick: move |_| apply.call(edit),
                            "{sign} {name}"
                        }
                    }
                }
                if left > 0 {
                    button { style: BUTTON, onclick: next, {strings::REVIEW_NEXT} }
                }
                if current().is_some() {
                    button { style: BUTTON, onclick: keep, {strings::REVIEW_KEEP} }
                }
                if !undo.read().is_empty() {
                    button {
                        style: BUTTON,
                        onclick: move |_| {
                            let last = undo.read().last().cloned();
                            if let Some(xml) = last && save.call(xml) {
                                undo.write().pop();
                                selected.set(None);
                            }
                        },
                        {strings::REVIEW_UNDO}
                    }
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
