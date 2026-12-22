//! Listen & Write (T3.4): record one instrument, one note at a time, and get
//! a score in the library.

use std::sync::Arc;
use std::time::Duration;

use dioxus::prelude::*;
use mm_core::journal::open_store;
use mm_core::library::{self, Entry};
use mm_core::listen::{LONGEST, Recorder, write_down, write_down_many};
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
    /// Many notes at once.
    many: bool,
}

/// Write the recording down and put it in the library.
fn save(job: &Job) -> Result<Entry, String> {
    let (samples, rate) = &*job.sound;
    let write = if job.many {
        write_down_many
    } else {
        write_down
    };
    let title = if job.many {
        format!("{} ({})", job.title, strings::TAKE_DRAFT)
    } else {
        job.title.clone()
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
    let mut many = use_signal(|| 0_usize);
    let mut beats = use_signal(|| 0_usize);
    let mut bpm = use_signal(String::new);
    let mut title = use_signal(|| strings::TAKE_TUNE.to_string());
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
            return status.set(strings::EDIT_NOT_READ.to_string());
        }
        let job = Job {
            sound,
            instrument,
            bpm: known,
            beats: BEATS.get(beats()).copied().unwrap_or(4),
            title: title(),
            many: many() == 1,
        };
        busy.set(true);
        saved.set(None);
        status.set(strings::TAKE_WRITING.to_string());
        spawn(async move {
            // Takes a while: not on the screen's thread.
            let done = tokio::task::spawn_blocking(move || save(&job)).await;
            busy.set(false);
            match done.map_err(|e| e.to_string()).and_then(|r| r) {
                Ok(entry) => {
                    status.set(format!("{}: {}", strings::TAKE_SAVED, entry.title));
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
            Ok(MicPermission::Asked) => return status.set(strings::TAKE_ASKED.to_string()),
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
        p { {strings::TAKE_HINT} }
        if recording {
            button {
                aria_label: strings::TAKE_STOP,
                style: "padding: 14px 28px; font-size: 18px;",
                onclick: move |_| stop.call(()),
                "■ {strings::TAKE_STOP}"
            }
            p { role: "timer", "{strings::TAKE_RECORDING}: {seconds} s" }
        } else {
            Menu {
                label: strings::INSTRUMENT,
                names,
                value: instrument(),
                onset: move |i| instrument.set(i),
            }
            Menu {
                label: strings::TAKE_WHAT,
                names: owned(&strings::TAKE_KINDS),
                value: many(),
                onset: move |i| many.set(i),
            }
            if many() == 1 {
                p { {strings::TAKE_MANY_HINT} }
            }
            Menu {
                label: strings::TAKE_BEATS,
                names: BEATS.iter().map(|b| format!("{b}/4")).collect::<Vec<_>>(),
                value: beats(),
                onset: move |i| beats.set(i),
            }
            label { style: "display: block; margin: 8px 0;",
                "{strings::TAKE_SPEED} "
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
                "{strings::EDIT_TITLE} "
                input {
                    initial_value: strings::TAKE_TUNE,
                    style: "padding: 8px; font-size: 16px;",
                    oninput: move |e| title.set(e.value()),
                }
            }
            button {
                aria_label: strings::TAKE_RECORD,
                style: "padding: 14px 28px; font-size: 18px;",
                disabled: busy(),
                onclick: start,
                "● {strings::TAKE_RECORD}"
            }
            if sound.read().is_some() {
                button {
                    aria_label: strings::TAKE_AGAIN,
                    style: "padding: 14px; font-size: 16px; margin-left: 8px;",
                    disabled: busy(),
                    onclick: move |_| write.call(()),
                    {strings::TAKE_AGAIN}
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
                "{strings::TAKE_OPEN} {entry.title}"
            }
        }
    }
}
