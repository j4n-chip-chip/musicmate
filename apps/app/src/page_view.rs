//! Full screen pages (T4.6): turn with a Bluetooth pedal, a keyboard or a
//! tap; while the score plays, the pages follow by themselves.

use dioxus::prelude::*;
use mm_core::pages::turn;

use crate::{library_view, score, strings};

const BOX: &str = "mm-pages";

/// What to show.
#[derive(Clone, PartialEq)]
pub enum Pages {
    /// MusicXML.
    Score(String),
    /// A PDF file.
    Pdf(Vec<u8>),
}

async fn draw(what: &Pages) -> Result<usize, String> {
    let count = match what {
        Pages::Score(xml) => {
            let xml = mm_core::review::to_draw(xml).map_err(|e| e.to_string())?;
            let eval = document::eval(concat!(
                include_str!("verovio_ready.js"),
                include_str!("page_view.js")
            ));
            eval.send((xml, BOX)).map_err(|e| e.to_string())?;
            eval.join::<usize>().await.map_err(|e| e.to_string())?
        }
        Pages::Pdf(bytes) => library_view::pdf(bytes, BOX).await?,
    };
    if count == 0 {
        return Err(strings::score_bad_file().to_string());
    }
    Ok(count)
}

/// `measure` is the bar now playing, from 0.
#[component]
pub fn PageView(
    what: Pages,
    #[props(default)] measure: Option<usize>,
    onclose: EventHandler<()>,
) -> Element {
    let mut page = use_signal(|| 0_usize);
    let mut pages = use_signal(|| 0_usize);
    let mut size = use_signal(|| (0, 0));
    let mut status = use_signal(|| strings::pdf_loading().to_string());

    // Draw when the size is known, and again when the phone is turned.
    use_effect(move || {
        if size().0 == 0 {
            return;
        }
        let what = what.clone();
        spawn(async move {
            match draw(&what).await {
                Ok(n) => {
                    let now = *page.peek();
                    page.set(now.min(n - 1));
                    pages.set(n);
                    status.set(String::new());
                }
                Err(e) => status.set(e),
            }
        });
    });
    // The page with the bar now playing.
    use_effect(use_reactive!(|measure| {
        let Some(m) = measure else { return };
        if pages() == 0 {
            return;
        }
        spawn(async move {
            let eval = document::eval(
                "const [box, bar] = await dioxus.recv();
                 return [...document.getElementById(box).children]
                   .findIndex((p) => p.querySelector(`[id^=\"mm-0-${bar}-\"]`));",
            );
            if eval.send((BOX, m)).is_ok()
                && let Ok(found) = eval.join::<i64>().await
                && let Ok(found) = usize::try_from(found)
                && found != *page.peek()
            {
                page.set(found);
            }
        });
    }));
    // The phone must not go dark while playing. Not every phone can do this.
    use_hook(|| {
        document::eval(
            "try { window.mmAwake = await navigator.wakeLock.request('screen'); } catch (_) {}",
        );
    });
    use_drop(|| {
        document::eval("window.mmAwake?.release(); window.mmAwake = undefined;");
    });

    let mut press = move |key: &str| {
        if let Some(p) = turn(key, page(), pages()) {
            page.set(p);
        }
    };
    let button = "padding: 10px 16px; font-size: 18px;";
    rsx! {
        div {
            tabindex: "0",
            role: "dialog",
            aria_label: strings::pages_title(),
            style: "position: fixed; inset: 0; z-index: 10; background: white; color: black; display: flex; flex-direction: column; outline: none;",
            onmounted: move |e| async move {
                let _ = e.set_focus(true).await; // so the pedal's keys arrive here
            },
            onkeydown: move |e| {
                let key = e.key().to_string();
                if key == "Escape" {
                    onclose(());
                } else if key != "Tab" {
                    e.prevent_default(); // no scrolling, no pressing a button
                    press(&key);
                }
            },
            // visibility, not display: a drawn PDF page came back empty from "display: none".
            style { "#{BOX} > * {{ visibility: hidden; position: absolute; left: 0; right: 0; top: 0; margin: auto; max-width: 100%; max-height: 100%; width: auto !important; }} #{BOX} > :nth-child({page() + 1}) {{ visibility: visible; }}" }
            div {
                id: BOX,
                style: "position: relative; flex: 1; min-height: 0; overflow: hidden;",
                onresize: move |e| {
                    if let Ok(s) = e.get_content_box_size() {
                        let now = (s.width as i64, s.height as i64);
                        if *size.peek() != now {
                            size.set(now);
                        }
                    }
                },
                onclick: move |e| {
                    let left = e.client_coordinates().x < size.peek().0 as f64 / 3.0;
                    press(if left { "PageUp" } else { "PageDown" });
                },
            }
            div { style: "display: flex; justify-content: space-between; align-items: center; padding: 6px;",
                button { aria_label: strings::page_back(), style: button, disabled: page() == 0, onclick: move |_| press("PageUp"), "◀" }
                span { role: "status",
                    if status().is_empty() { "{page() + 1} / {pages}" } else { "{status}" }
                }
                button { aria_label: strings::close(), style: button, onclick: move |_| onclose(()), "✕ {strings::close()}" }
                button { aria_label: strings::page_next(), style: button, disabled: page() + 1 >= pages(), onclick: move |_| press("PageDown"), "▶" }
            }
        }
        document::Script { src: score::VEROVIO }
    }
}
