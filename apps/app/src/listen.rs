//! Listen & Write (T3.4 to T3.6): record one instrument and get a score of
//! the notes, or of the chord names, in the library.

use std::sync::Arc;
use std::time::Duration;

use dioxus::prelude::*;
use mm_core::journal::open_store;
use mm_core::library::{self, Entry};
use mm_core::listen::{LONGEST, Recorder, write_down, write_down_many, write_down_names};
use mm_core::{AudioEngine, Instrument, MicPermission};

use crate::transpose::{Menu, owned};
use crate::{error_text, strings};

/// Quarter notes in a bar, in the order of the menu.
const BEATS: [u8; 3] = [4, 3, 2];

/// What is written down, and how.
struct Job {
    sound: Take,
    instrument: Instrument,
    bpm: Option<f64>,
    beats: u8,
    title: String,
    /// Place in [`strings::take_kinds()`].
    kind: usize,
}

/// Write the recording down and put it in the library.
fn save(job: &Job) -> Result<Entry, String> {
    let (samples, rate) = &*job.sound;
    let write = match job.kind {
        0 => write_down,
        1 => write_down_many,
        _ => write_down_names,
    };
    let title = match strings::take_kind_titles().get(job.kind) {
        Some(kind) if !kind.is_empty() => format!("{} ({kind})", job.title),
        _ => job.title.clone(),
    };
    let written = write(samples, *rate, &job.instrument, job.bpm, job.beats, &title)
        .map_err(|e| e.to_string())?;
    let store = open_store().map_err(|e| e.to_string())?;
    let dir = mm_core::data_dir().unwrap_or_default();
    library::import(&store, &dir, "tune.musicxml", written.xml.as_bytes())
        .map(|(_, e)| e)
        .map_err(|e| e.to_string())
}

/// A recording and its samples a second.
pub type Take = Arc<(Vec<f32>, u32)>;

/// `sound` is the last recording. The library keeps it, so it can be written
/// again with another speed after looking at the score.
#[component]
pub fn ListenPanel(
    sound: Signal<Option<Take>>,
    onsaved: EventHandler<()>,
    onopen: EventHandler<Entry>,
) -> Element {
    let all = use_hook(|| mm_core::instruments().unwrap_or_default());
    let mut instrument = use_signal(|| {
        let mine = mm_core::load_tuner_settings().pick(&all).cloned();
        let same = |i: &Instrument| Some(&i.name) == mine.as_ref().map(|m| &m.name);
        all.iter().position(same).unwrap_or(0)
    });
    let mut kind = use_signal(|| 0_usize);
    let mut beats = use_signal(|| 0_usize);
    let mut bpm = use_signal(String::new);
    let mut title = use_signal(|| strings::take_tune().to_string());
    let mut engine = use_signal(|| None::<AudioEngine>);
    let mut recorder = use_signal(|| None::<Recorder>);
    let mut saved = use_signal(|| None::<Entry>);
    let mut seconds = use_signal(|| 0_u32);
    let mut busy = use_signal(|| false);
    let mut status = use_signal(String::new);
    let names: Vec<String> = all.iter().map(|i| i.name.clone()).collect();

    let write = use_callback(move |()| {
        let Some(sound) = sound.peek().clone() else {
            return;
        };
        let Some(instrument) = all.get(instrument()).cloned() else {
            return;
        };
        let typed = bpm.peek().trim().to_string();
        let known = typed.parse::<f64>().ok();
        if !typed.is_empty() && !known.is_some_and(|b| (20.0..=300.0).contains(&b)) {
            return status.set(strings::edit_not_read().to_string());
        }
        let job = Job {
            sound,
            instrument,
            bpm: known,
            beats: BEATS.get(beats()).copied().unwrap_or(4),
            title: title(),
            kind: kind(),
        };
        busy.set(true);
        saved.set(None);
        status.set(strings::take_writing().to_string());
        spawn(async move {
            // Takes a while: not on the screen's thread.
            let done = tokio::task::spawn_blocking(move || save(&job)).await;
            busy.set(false);
            match done.map_err(|e| e.to_string()).and_then(|r| r) {
                Ok(entry) => {
                    status.set(format!("{}: {}", strings::take_saved(), entry.title));
                    saved.set(Some(entry));
                    onsaved(());
                }
                Err(e) => status.set(e),
            }
        });
    });
    let stop = use_callback(move |()| {
        let Some(done) = recorder.write().take() else {
            return;
        };
        sound.set(Some(Arc::new(done.finish())));
        engine.set(None);
        write.call(());
    });
    use_future(move || async move {
        loop {
            tokio::time::sleep(Duration::from_millis(200)).await;
            let Some(now) = recorder.peek().as_ref().map(Recorder::seconds) else {
                continue;
            };
            if *seconds.peek() != now as u32 {
                seconds.set(now as u32);
            }
            if now >= f64::from(LONGEST) {
                stop.call(());
            }
        }
    });
    let start = move |_| {
        match mm_core::request_mic_permission() {
            Ok(MicPermission::Granted) => {}
            Ok(MicPermission::Asked) => return status.set(strings::take_asked().to_string()),
            Err(e) => return status.set(error_text(&e)),
        }
        let started = AudioEngine::start().and_then(|mut e| Ok((e.start_mic()?, e)));
        match started {
            Ok((mic, e)) => {
                recorder.set(Some(Recorder::start(mic)));
                engine.set(Some(e));
                seconds.set(0);
                status.set(String::new());
            }
            Err(e) => status.set(error_text(&e)),
        }
    };
    let recording = recorder.read().is_some();

    rsx! {
        p { {strings::take_hint()} }
        if recording {
            button {
                aria_label: strings::take_stop(),
                style: "padding: 14px 28px; font-size: 18px;",
                onclick: move |_| stop.call(()),
                "■ {strings::take_stop()}"
            }
            p { role: "timer", "{strings::take_recording()}: {seconds} s" }
        } else {
            Menu {
                label: strings::instrument(),
                names,
                value: instrument(),
                onset: move |i| instrument.set(i),
            }
            Menu {
                label: strings::take_what(),
                names: owned(&strings::take_kinds()),
                value: kind(),
                onset: move |i| kind.set(i),
            }
            if let Some(hint) = strings::take_kind_hints().get(kind()).filter(|h| !h.is_empty()) {
                p { {*hint} }
            }
            Menu {
                label: strings::take_beats(),
                names: BEATS.iter().map(|b| format!("{b}/4")).collect::<Vec<_>>(),
                value: beats(),
                onset: move |i| beats.set(i),
            }
            label { style: "display: block; margin: 8px 0;",
                "{strings::take_speed()} "
                input {
                    r#type: "number",
                    min: "20",
                    max: "300",
                    initial_value: "",
                    style: "width: 80px; padding: 8px; font-size: 16px;",
                    oninput: move |e| bpm.set(e.value()),
                }
            }
            label { style: "display: block; margin: 8px 0;",
                "{strings::edit_title()} "
                input {
                    initial_value: strings::take_tune(),
                    style: "padding: 8px; font-size: 16px;",
                    oninput: move |e| title.set(e.value()),
                }
            }
            button {
                aria_label: strings::take_record(),
                style: "padding: 14px 28px; font-size: 18px;",
                disabled: busy(),
                onclick: start,
                "● {strings::take_record()}"
            }
            if sound.read().is_some() {
                button {
                    aria_label: strings::take_again(),
                    style: "padding: 14px; font-size: 16px; margin-left: 8px;",
                    disabled: busy(),
                    onclick: move |_| write.call(()),
                    {strings::take_again()}
                }
            }
        }
        if !status().is_empty() {
            p { role: "status", "{status}" }
        }
        if let Some(entry) = saved() {
            button {
                style: "padding: 14px 28px; font-size: 18px;",
                onclick: move |_| onopen(entry.clone()),
                "{strings::take_open()} {entry.title}"
            }
        }
    }
}
