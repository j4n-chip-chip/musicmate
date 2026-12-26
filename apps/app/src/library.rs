//! Library screen (T1.11b): add files, search, folders, tags and setlists.

use dioxus::prelude::*;
use mm_core::journal::open_store;
use mm_core::library::{self, Entry, FileKind, Setlist};

use crate::file_picker::{FilePicker, Picked};
use crate::library_parts::{NameInput, Row, Setlists};
use crate::library_view::LibraryView;
use crate::strings;

type Entries = Vec<(String, Entry)>;
/// A change to the database, run by the screen so it can show errors and reload.
pub(crate) type Change = Box<dyn FnOnce(&mm_core::Store) -> Result<(), String>>;

#[component]
pub fn LibraryScreen() -> Element {
    let mut entries = use_signal(Entries::new);
    let mut folders = use_signal(Vec::<String>::new);
    let mut setlists = use_signal(Vec::<Setlist>::new);
    let mut status = use_signal(String::new);
    let mut query = use_signal(String::new);
    let mut folder = use_signal(String::new);
    let mut open = use_signal(|| None::<Entry>);
    let take = use_signal(|| None::<crate::listen::Take>);
    let dir = mm_core::data_dir().unwrap_or_default();

    let mut reload = move || {
        let loaded = open_store().and_then(|s| {
            Ok((
                library::load_entries(&s)?,
                library::load_folders(&s)?,
                library::load_setlists(&s)?,
            ))
        });
        match loaded {
            Ok((e, f, l)) => {
                entries.set(e);
                folders.set(f);
                setlists.set(l);
            }
            Err(e) => status.set(e.to_string()),
        }
    };
    use_effect(reload);

    // Run a change on the database, show its error if any, then reload.
    let mut change = move |f: Change| {
        match open_store().map_err(|e| e.to_string()).and_then(|s| f(&s)) {
            Ok(()) => status.set(String::new()),
            Err(e) => status.set(e),
        }
        reload();
    };

    let import_dir = dir.clone();
    let import = move |files: Vec<Picked>| {
        let mut done = Vec::new();
        for (name, bytes) in files {
            let result = bytes.and_then(|bytes| {
                let store = open_store().map_err(|e| e.to_string())?;
                library::import(&store, &import_dir, &name, &bytes).map_err(|e| e.to_string())
            });
            done.push(match result {
                Ok((_, e)) => format!("{}: {}", strings::imported(), e.title),
                Err(e) => format!("{name}: {e}"),
            });
        }
        status.set(done.join(" · "));
        reload();
    };

    if let Some(e) = open() {
        return rsx! {
            LibraryView {
                entry: e,
                photos: entries()
                    .into_iter()
                    .map(|(_, e)| e)
                    .filter(|e| e.kind == FileKind::Image)
                    .collect::<Vec<_>>(),
                onclose: move |_| {
                    open.set(None);
                    reload(); // review mode may have changed the entry
                },
            }
        };
    }

    let all = entries.read();
    let shown: Entries = library::search(&all, &query())
        .into_iter()
        .filter(|(_, e)| folder().is_empty() || e.folder == folder())
        .cloned()
        .collect();
    let empty = all.is_empty();
    drop(all);

    rsx! {
           h1 { {strings::library_title()} }
           // No `accept`: Android does not know MusicXML and would not let you pick it.
           // Wrong files are refused with a message.
           FilePicker { id: "mm-pick-library", label: strings::import(), onpick: import }
           if !status().is_empty() {
               p { role: "status", style: "font-weight: bold;", "{status}" }
           }
           details { style: "margin: 8px 0;",
               summary { {strings::scan_title()} }
               crate::scan::ScanPanel {}
           }
           details { style: "margin: 8px 0;",
               summary { {strings::take()} }
               crate::listen::ListenPanel {
    sound: take, onsaved: move |()| reload(), onopen: move |e| open.set(Some(e)) }
           }
           details { style: "margin: 8px 0;",
               summary { {strings::sight()} }
               crate::sight::SightPanel {}
           }
           details { style: "margin: 8px 0;",
               summary { {strings::rhythm()} }
               crate::sight::SightPanel { rhythm: true }
           }
           details { style: "margin: 8px 0;",
               summary { {strings::dictionary()} }
               crate::dictionary::DictionaryPanel {}
           }
           details { style: "margin: 8px 0;",
               summary { {strings::fingering_chart()} }
               crate::fingering::FingeringPanel { whole: true }
           }
           input {
               r#type: "search",
               aria_label: strings::search(),
               placeholder: strings::search(),
               value: "{query}",
               style: "width: 100%; padding: 10px; font-size: 16px; box-sizing: border-box;",
               oninput: move |e| query.set(e.value()),
           }
           select {
               aria_label: strings::folder(),
               style: "margin: 8px 0; padding: 8px; font-size: 16px;",
               onchange: move |e| folder.set(e.value()),
               option { value: "", selected: folder().is_empty(), {strings::all_folders()} }
               for f in folders() {
                   option { value: "{f}", selected: folder() == f, "{f}" }
               }
           }
           NameInput {
               label: strings::new_folder(),
               button: strings::add_folder(),
               onadd: move |n: String| change(
                   Box::new(move |s| library::save_folder(s, &n).map_err(|e| e.to_string())),
               ),
           }
           if empty {
               p { {strings::library_empty()} }
           } else if shown.is_empty() {
               p { {strings::nothing_found()} }
           }
           ul { style: "list-style: none; padding: 0;",
               for (id, e) in shown {
                   Row {
                       key: "{id}",
                       id: id.clone(),
                       entry: e,
                       folders: folders(),
                       setlists: setlists(),
                       onopen: move |e| open.set(Some(e)),
                       onchange: move |f: Change| change(f),
                   }
               }
           }
           Setlists {
               entries: entries(),
               setlists: setlists(),
               onopen: move |e| open.set(Some(e)),
               onchange: move |f: Change| change(f),
           }
       }
}
