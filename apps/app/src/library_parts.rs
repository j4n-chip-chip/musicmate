//! Parts of the library screen: one score row, name inputs, setlists.

use dioxus::prelude::*;
use mm_core::library::{self, Entry, FileKind, Setlist};

use crate::library::Change;
use crate::strings;

/// A text box and a button that hands over the typed name.
#[component]
pub fn NameInput(
    label: &'static str,
    button: &'static str,
    onadd: EventHandler<String>,
) -> Element {
    let mut name = use_signal(String::new);
    rsx! {
        div { style: "display: flex; gap: 6px; margin: 6px 0;",
            input {
                aria_label: label,
                placeholder: label,
                value: "{name}",
                style: "flex: 1; padding: 8px; font-size: 16px;",
                oninput: move |e| name.set(e.value()),
            }
            button {
                aria_label: button,
                style: "padding: 8px; font-size: 16px;",
                onclick: move |_| {
                    let n = name().trim().to_string();
                    if !n.is_empty() {
                        onadd(n);
                        name.set(String::new());
                    }
                },
                {button}
            }
        }
    }
}

/// One score: open it, or edit folder, tags and setlists.
#[component]
pub fn Row(
    id: String,
    entry: Entry,
    folders: Vec<String>,
    setlists: Vec<Setlist>,
    onopen: EventHandler<Entry>,
    onchange: EventHandler<Change>,
) -> Element {
    let mut sure = use_signal(|| false);
    let kind = kind_name(entry.kind);
    let tags = entry.tags.join(", ");
    let details = [
        entry.composer.as_str(),
        kind,
        entry.folder.as_str(),
        tags.as_str(),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(" · ");
    let (e1, e2, e3) = (entry.clone(), entry.clone(), entry.clone());
    let (id1, id2, id3, id4) = (id.clone(), id.clone(), id.clone(), id);
    let save = move |id: String, e: Entry| -> Change {
        Box::new(move |s| library::save_entry(s, &id, &e).map_err(|x| x.to_string()))
    };
    rsx! {
        li { style: "border-bottom: 1px solid #ccc; padding: 8px 0;",
            button {
                aria_label: "{strings::open_label()} {entry.title}",
                style: "font-size: 18px; padding: 8px; text-align: left; width: 100%; background: none; border: none; font-weight: bold;",
                onclick: move |_| onopen(e1.clone()),
                "{entry.title}"
            }
            p { style: "margin: 2px 8px; color: #444;", "{details}" }
            details { style: "margin: 4px 8px;",
                summary { {strings::edit()} }
                label { style: "display: block; margin: 4px 0;",
                    "{strings::folder()} "
                    select {
                        onchange: move |ev| onchange(
                            save(
                                id1.clone(),
                                Entry {
                                    folder: ev.value(),
                                    ..e2.clone()
                                },
                            ),
                        ),
                        option { value: "", selected: entry.folder.is_empty(), {strings::no_folder()} }
                        for f in folders {
                            option { value: "{f}", selected: entry.folder == f, "{f}" }
                        }
                    }
                }
                label { style: "display: block; margin: 4px 0;",
                    "{strings::tags()}"
                    input {
                        value: "{tags}",
                        style: "display: block; width: 100%; padding: 6px; font-size: 16px; box-sizing: border-box;",
                        onchange: move |ev| {
                            let tags = ev
                                .value()
                                .split(',')
                                .map(|t| t.trim().to_string())
                                .filter(|t| !t.is_empty())
                                .collect();
                            onchange(save(id2.clone(), Entry { tags, ..e3.clone() }));
                        },
                    }
                }
                if !setlists.is_empty() {
                    label { style: "display: block; margin: 4px 0;",
                        "{strings::add_to_setlist()} "
                        select {
                            onchange: move |ev| {
                                let (name, id) = (ev.value(), id3.clone());
                                onchange(
                                    Box::new(move |s| {
                                        let Some(mut l) = library::load_setlists(s)
                                            .map_err(|x| x.to_string())?
                                            .into_iter()
                                            .find(|l| l.name == name) else { return Ok(()) };
                                        l.entries.push(id);
                                        library::save_setlist(s, &l).map_err(|x| x.to_string())
                                    }),
                                );
                            },
                            option { value: "", "—" }
                            for l in setlists {
                                option { value: "{l.name}", "{l.name}" }
                            }
                        }
                    }
                }
                button {
                    aria_label: strings::delete_label(),
                    style: "padding: 8px; margin-top: 6px; color: #b00020;",
                    onclick: move |_| {
                        // Two taps: a score and its file cannot be brought back.
                        if !sure() {
                            sure.set(true);
                            return;
                        }
                        let id = id4.clone();
                        let dir = mm_core::data_dir().unwrap_or_default();
                        onchange(
                            Box::new(move |s| library::delete(s, &dir, &id).map_err(|x| x.to_string())),
                        );
                    },
                    if sure() {
                        {strings::delete_sure()}
                    } else {
                        {strings::delete()}
                    }
                }
            }
        }
    }
}

/// Setlists: make one, open its scores in order, remove a score from it.
#[component]
pub fn Setlists(
    entries: Vec<(String, Entry)>,
    setlists: Vec<Setlist>,
    onopen: EventHandler<Entry>,
    onchange: EventHandler<Change>,
) -> Element {
    rsx! {
        h2 { {strings::setlists()} }
        NameInput {
            label: strings::new_setlist(),
            button: strings::add_setlist(),
            onadd: move |name: String| onchange(
                Box::new(move |s| {
                    library::save_setlist(
                            s,
                            &Setlist {
                                name,
                                entries: Vec::new(),
                            },
                        )
                        .map_err(|x| x.to_string())
                }),
            ),
        }
        for list in setlists {
            details { key: "{list.name}", style: "margin: 6px 0;",
                summary { "{list.name} ({list.entries.len()})" }
                ol {
                    for (i, id) in list.entries.iter().enumerate() {
                        if let Some((_, e)) = entries.iter().find(|(x, _)| x == id) {
                            li { key: "{i}",
                                button {
                                    aria_label: "{strings::open_label()} {e.title}",
                                    style: "padding: 6px; font-size: 16px;",
                                    onclick: {
                                        let e = e.clone();
                                        move |_| onopen(e.clone())
                                    },
                                    "{e.title}"
                                }
                                button {
                                    aria_label: strings::remove_label(),
                                    style: "padding: 6px; margin-left: 6px;",
                                    onclick: {
                                        let l = list.clone();
                                        move |_| {
                                            let mut l = l.clone();
                                            l.entries.remove(i);
                                            onchange(
                                                Box::new(move |s| {
                                                    library::save_setlist(s, &l).map_err(|x| x.to_string())
                                                }),
                                            );
                                        }
                                    },
                                    {strings::remove()}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn kind_name(k: FileKind) -> &'static str {
    match k {
        FileKind::MusicXml => strings::kind_musicxml(),
        FileKind::Mxl => strings::kind_mxl(),
        FileKind::Pdf => strings::kind_pdf(),
        FileKind::Image => strings::kind_image(),
        FileKind::Audio => strings::kind_audio(),
    }
}
