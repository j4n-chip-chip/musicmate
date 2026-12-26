//! Practice recorder (T4.5): count in, record, and show which notes were
//! right, in tune and in time.

use std::sync::Arc;
use std::time::Duration;

use dioxus::prelude::*;
use mm_core::listen::Recorder;
use mm_core::practice::{Checked, Report, Verdict, check, count_in};
use mm_core::recording::Recording;
use mm_core::{AudioEngine, Command, MicPermission};

use crate::transpose::Menu;
use crate::{error_text, strings};

const BUTTON: &str = "padding: 14px 20px; font-size: 17px; margin: 4px 8px 4px 0;";
const GREEN: &str = "#009E73";
const ORANGE: &str = "#D55E00";

/// A recording being made.
struct Take {
    recorder: Recorder,
    /// Speaker sample where the count-in ends.
    counted: u64,
    /// The second of the recording where the count-in ended.
    from: Option<f64>,
    /// Seconds to wait before stopping by itself.
    longest: f64,
}

/// The player may be a little early; seconds.
const EARLY: f64 = 0.2;

/// What came out of the last recording.
#[derive(Clone, PartialEq)]
struct Outcome {
    notes: Vec<Checked>,
    report: Report,
    sound: Recording,
}

/// What is wrong with a note, in words. `None` if it was good.
fn problem(n: &Checked) -> Option<String> {
    let what = match n.verdict {
        Verdict::Missed => strings::check_missed().to_string(),
        Verdict::Wrong(_) => format!(
            "{} {}",
            strings::check_heard(),
            n.heard.as_deref().unwrap_or("?")
        ),
        Verdict::Right { cents, late } => {
            let mut all = Vec::new();
            if n.verdict.out_of_tune() {
                let side = if cents > 0.0 {
                    strings::check_high()
                } else {
                    strings::check_low()
                };
                all.push(format!("{:.0} {side}", cents.abs()));
            }
            if n.verdict.out_of_time() {
                all.push(
                    if late > 0.0 {
                        strings::late()
                    } else {
                        strings::early()
                    }
                    .to_lowercase(),
                );
            }
            if all.is_empty() {
                return None;
            }
            all.join(", ")
        }
    };
    Some(format!(
        "{} {}, {}: {what}",
        strings::play_bar(),
        n.bar,
        n.name
    ))
}

/// Tuning over the notes: the green band is in tune; a cross is a wrong or
/// missed note; a ring is a note out of time.
#[component]
fn Graph(notes: Vec<Checked>) -> Element {
    let step = 18;
    let width = 50 + notes.len() * step;
    let y = |cents: f64| 70.0 - cents.clamp(-50.0, 50.0) * 1.2;
    let mut last = String::new();
    rsx! {
        div { style: "overflow-x: auto; background: white;",
            svg {
                role: "img",
                "aria-label": strings::check_graph(),
                view_box: "0 0 {width} 160",
                width: "{width}",
                height: "160",
                rect { x: "36", y: "{y(20.0)}", width: "{width}", height: "{y(-20.0) - y(20.0)}", fill: "#D5F0E6" }
                line { x1: "36", x2: "{width}", y1: "{y(0.0)}", y2: "{y(0.0)}", stroke: "#666" }
                for (cents, name) in [(50.0, "+50"), (0.0, "0"), (-50.0, "−50")] {
                    text { x: "2", y: "{y(cents) + 4.0}", font_size: "12", fill: "#000", "{name}" }
                }
                for (i, n) in notes.into_iter().enumerate() {
                    {
                        let x = 46 + i * step;
                        let new_bar = n.bar != last;
                        last.clone_from(&n.bar);
                        let color = if n.verdict.good() { GREEN } else { ORANGE };
                        rsx! {
                            if new_bar {
                                line { x1: "{x - 9}", x2: "{x - 9}", y1: "6", y2: "140", stroke: "#BBB" }
                                text { x: "{x - 6}", y: "155", font_size: "12", fill: "#000", "{n.bar}" }
                            }
                            match n.verdict {
                                Verdict::Right { cents, .. } => rsx! {
                                    circle { cx: "{x}", cy: "{y(cents)}", r: "4.5", fill: color }
                                    if n.verdict.out_of_time() {
                                        circle { cx: "{x}", cy: "{y(cents)}", r: "8", fill: "none", stroke: color, stroke_width: "2" }
                                    }
                                },
                                _ => rsx! {
                                    text { x: "{x - 5}", y: "{y(0.0) + 5.0}", font_size: "15", font_weight: "bold", fill: color, "✕" }
                                },
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Record and check `xml`. `onmarks` gets the ids of the notes to colour.
#[component]
pub fn PlayCheck(
    xml: String,
    #[props(default)] parts: Vec<String>,
    onmarks: EventHandler<Vec<String>>,
) -> Element {
    let mut part = use_signal(|| 0_usize);
    let mut engine = use_signal(|| None::<AudioEngine>);
    let mut take = use_signal(|| None::<Take>);
    let mut counting = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut status = use_signal(String::new);
    let mut outcome = use_signal(|| None::<Outcome>);
    let mut music = use_signal(|| xml.clone());
    use_effect(use_reactive!(|xml| {
        // Another score: the old result says nothing about it.
        if *music.peek() != xml {
            music.set(xml);
            take.set(None);
            outcome.set(None);
            status.set(String::new());
            onmarks(Vec::new());
        }
    }));

    let finish = use_callback(move |()| {
        let Some(Take { recorder, from, .. }) = take.write().take() else {
            return;
        };
        let from = from.unwrap_or(0.0);
        let (mut samples, rate) = recorder.finish();
        engine.set(None);
        samples.drain(..samples.len().min((from * f64::from(rate)) as usize));
        let (xml, part) = (music(), part());
        busy.set(true);
        status.set(strings::check_busy().to_string());
        spawn(async move {
            let work = move || {
                let (notes, report) =
                    check(&xml, part, &samples, rate).map_err(|e| e.to_string())?;
                let loud = |s: &f32| (s.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
                let sound = Recording {
                    samples: Arc::new(samples.iter().map(loud).collect()),
                    rate,
                };
                Ok(Outcome {
                    notes,
                    report,
                    sound,
                })
            };
            let done = tokio::task::spawn_blocking(work).await;
            busy.set(false);
            match done.map_err(|e| e.to_string()).and_then(|r| r) {
                Ok(o) => {
                    let bad = o.notes.iter().filter(|n| !n.verdict.good());
                    onmarks(bad.map(|n| n.at.to_string()).collect());
                    status.set(String::new());
                    outcome.set(Some(o));
                }
                Err(e) => status.set(e),
            }
        });
    });
    use_future(move || async move {
        loop {
            tokio::time::sleep(Duration::from_millis(30)).await;
            let Some((now, from, counted, longest)) = take
                .peek()
                .as_ref()
                .map(|t| (t.recorder.seconds(), t.from, t.counted, t.longest))
            else {
                continue;
            };
            match from {
                Some(from) if now >= from + longest => finish.call(()),
                Some(_) => {}
                // The speaker's clock tells when the beeps are over; the
                // microphone may have started earlier or later.
                None => {
                    let at = engine.peek().as_ref().and_then(AudioEngine::score_position);
                    if at.is_some_and(|p| p >= counted) {
                        if let Some(t) = take.write().as_mut() {
                            t.from = Some((now - EARLY).max(0.0));
                        }
                        counting.set(false);
                    }
                }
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
        let (mic, mut e) = match started {
            Ok(both) => both,
            Err(e) => return status.set(error_text(&e)),
        };
        match count_in(&music(), e.rate()) {
            Ok((player, seconds, length)) => {
                take.set(Some(Take {
                    recorder: Recorder::start(mic),
                    counted: (seconds * f64::from(e.rate())) as u64,
                    from: None,
                    // Time for a slow player.
                    longest: length * 2.0 + 2.0,
                }));
                counting.set(true);
                e.send(Command::Score(Some(Box::new(player))));
                engine.set(Some(e));
                outcome.set(None);
                onmarks(Vec::new());
                status.set(String::new());
            }
            Err(e) => status.set(e.to_string()),
        }
    };
    let listen = move |_| {
        let Some(sound) = outcome.read().as_ref().map(|o| o.sound.clone()) else {
            return;
        };
        if engine.read().is_none() {
            match AudioEngine::start() {
                Ok(e) => engine.set(Some(e)),
                Err(e) => return status.set(error_text(&e)),
            }
        }
        if let Some(e) = engine.write().as_mut() {
            let track = sound.player(e.rate());
            e.send(Command::Track(Some(Box::new(track))));
        }
    };

    rsx! {
        p { {strings::check_hint()} }
        if take.read().is_some() {
            button {
                aria_label: strings::check_stop(),
                style: BUTTON,
                onclick: move |_| finish.call(()),
                "■ {strings::check_stop()}"
            }
            p { role: "status", style: "font-size: 20px;",
                if counting() { {strings::play_counting()} } else { {strings::check_play_now()} }
            }
        } else {
            if parts.len() > 1 {
                Menu { label: strings::part(), names: parts, value: part(), onset: move |i| part.set(i) }
            }
            button {
                aria_label: strings::check_start(),
                style: BUTTON,
                disabled: busy(),
                onclick: start,
                "● {strings::check_start()}"
            }
            if outcome.read().is_some() {
                button { aria_label: strings::check_listen(), style: BUTTON, onclick: listen, "▶ {strings::check_listen()}" }
            }
        }
        if !status().is_empty() { p { role: "status", "{status}" } }
        if let Some(o) = outcome() {
            {
                let good = o.notes.iter().filter(|n| n.verdict.good()).count();
                let all = o.notes.len();
                let problems: Vec<String> = o.notes.iter().filter_map(problem).collect();
                rsx! {
                    p { role: "status", style: "font-size: 20px; font-weight: bold;", "{good} / {all} {strings::check_good()}" }
                    p {
                        "{strings::check_speed()}: {o.report.speed * 100.0:.0}% · {strings::check_tuning()}: {o.report.tuning.round() + 0.0:+} {strings::cents()}"
                        if o.report.extra > 0 { " · {strings::check_extra()}: {o.report.extra}" }
                    }
                    Graph { notes: o.notes.clone() }
                    p { style: "font-size: 13px;", {strings::check_legend()} }
                    ul {
                        for line in problems { li { "{line}" } }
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
    fn problems_are_told_in_words() {
        let note = |verdict, heard: Option<&str>| Checked {
            at: "mm-0-2-1".parse().unwrap_or_else(|_| panic!("id")),
            bar: "3".into(),
            name: "F#4".into(),
            verdict,
            heard: heard.map(String::from),
        };
        let right = |cents, late| problem(&note(Verdict::Right { cents, late }, None));
        assert_eq!(right(5.0, 0.0), None);
        assert_eq!(
            right(-31.0, 0.2).as_deref(),
            Some("Bar 3, F#4: 31 cents too low, late")
        );
        let wrong = problem(&note(Verdict::Wrong(67), Some("G4")));
        assert_eq!(wrong.as_deref(), Some("Bar 3, F#4: I heard G4"));
        let missed = problem(&note(Verdict::Missed, None));
        assert_eq!(missed.as_deref(), Some("Bar 3, F#4: not heard"));
    }
}
