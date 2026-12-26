//! Earlier versions of a score (T3.3): a list of times, tap one to bring it back.

use dioxus::prelude::*;
use mm_core::library::Entry;
use mm_core::versions::{Version, list};

use crate::strings;

/// `xml` is the score now: when it changes, the list is read again.
#[component]
pub fn VersionsPanel(entry: Entry, xml: String, onrestore: EventHandler<Version>) -> Element {
    let _ = xml;
    let dir = use_hook(|| mm_core::data_dir().unwrap_or_default());
    let versions = list(&dir, &entry);
    if versions.is_empty() {
        return rsx! {};
    }
    rsx! {
        details { style: "margin: 8px 0;",
            summary { {strings::versions()} }
            p { style: "margin: 4px 0;", {strings::versions_hint()} }
            div { style: "display: flex; flex-wrap: wrap; gap: 6px; max-height: 30vh; overflow: auto;",
                for v in versions {
                    button {
                        key: "{v.until}",
                        aria_label: "{strings::version_restore()} {v.label()}",
                        style: "padding: 12px 8px; font-size: 14px;",
                        onclick: {
                            let v = v.clone();
                            move |_| onrestore(v.clone())
                        },
                        "{v.label()}"
                    }
                }
            }
        }
    }
}
