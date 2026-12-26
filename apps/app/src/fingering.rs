//! Fingering charts (T4.3): the whole chart of an instrument in Library, and
//! how to play the tapped note under a score.

use dioxus::prelude::*;
use mm_core::{Chart, Fingering, Instrument, Pitch, fingering_chart, instruments};

use crate::strings;
use crate::transpose::Menu;

/// Every instrument that has a chart.
fn charts() -> Result<Vec<(Instrument, Chart)>, String> {
    let mut found = Vec::new();
    for i in instruments().map_err(|e| e.to_string())? {
        if let Some(c) = fingering_chart(&i).map_err(|e| e.to_string())? {
            found.push((i, c));
        }
    }
    Ok(found)
}

/// The instrument a part is most likely for: "Violin I" is a violin.
fn guess(names: &[String], part: &str) -> Option<usize> {
    let part = part.trim().to_lowercase();
    let find = |same: &dyn Fn(&str) -> bool| names.iter().position(|n| same(&n.to_lowercase()));
    if part.is_empty() {
        return None;
    }
    find(&|n| n == part)
        .or_else(|| find(&|n| part.starts_with(n)))
        .or_else(|| find(&|n| n.starts_with(&part)))
}

/// "1", "half-2"; but "trill-1" is a key.
fn is_finger(key: &str) -> bool {
    !key.starts_with("trill") && key.ends_with(['1', '2', '3'])
}

/// One hand as dots and key names: "T ●●○ Eb". When no finger is down, a key
/// is for the left thumb, or for the right little finger.
fn hand(keys: &[String], right: bool) -> String {
    let mut dots = ['○'; 3];
    let (mut before, mut after) = (Vec::new(), Vec::new());
    let mut seen = right && !keys.iter().any(|k| is_finger(k));
    for k in keys {
        let (how, finger) = k.rsplit_once('-').unwrap_or(("", k));
        let place = ["1", "2", "3"].iter().position(|f| *f == finger);
        // "trill-1" is a key, not a finger.
        let dot = match how {
            "" => Some('●'),
            "half" => Some('◐'),
            "quarter" => Some('◔'),
            "most" => Some('◕'),
            _ => None,
        };
        match (place, dot) {
            (Some(i), Some(dot)) => {
                dots[i] = dot;
                seen = true;
            }
            _ if seen => after.push(k.replace('-', " ")),
            _ => before.push(k.replace('-', " ")),
        }
    }
    let dots: String = dots.iter().collect();
    before.push(dots);
    before.extend(after);
    before.join(" ")
}

/// How to play a note, in one line.
fn text(f: &Fingering, frets: bool) -> String {
    match f {
        Fingering::Keys { left, right } => format!("{} | {}", hand(left, false), hand(right, true)),
        Fingering::Brass(s) => s.clone(),
        Fingering::Strings(spots) => {
            let place = |s: &mm_core::Spot| {
                if frets {
                    return format!(
                        "{} {} {} {}",
                        strings::string(),
                        s.string,
                        strings::fret(),
                        s.half_steps
                    );
                }
                let how = match &s.finger {
                    Some(f) if s.half_steps == 0 => f.clone(),
                    Some(f) => format!("{} {f}", strings::finger()),
                    None => format!("{} {}", s.half_steps, strings::half_steps_up()),
                };
                format!("{} {}: {how}", s.open, strings::string())
            };
            let all: Vec<String> = spots.iter().map(place).collect();
            all.join(&format!(" {} ", strings::or()))
        }
    }
}

/// "D4 (sounds C4)": the note as the player reads it.
fn name(i: &Instrument, sounding: i32) -> String {
    let Ok(midi) = u8::try_from(sounding) else {
        return String::new();
    };
    let sounds = Pitch::from_midi(midi, false);
    match i.written(sounds) {
        Some(w) if w.midi() != sounds.midi() => {
            let w = u8::try_from(w.midi()).map_or(w, |m| Pitch::from_midi(m, false));
            format!("{w} ({} {sounds})", strings::fingering_sounds())
        }
        _ => sounds.to_string(),
    }
}

/// `whole`: the full chart. Otherwise how to play `note` (sounding MIDI
/// number), first for the instrument of `part`.
#[component]
pub fn FingeringPanel(
    #[props(default)] whole: bool,
    part: Option<String>,
    note: Option<u8>,
) -> Element {
    let charts = use_hook(|| std::rc::Rc::new(charts()));
    let mut chosen = use_signal(|| None::<usize>);
    let charts = match charts.as_ref() {
        Ok(c) => c,
        Err(e) => return rsx! { p { role: "alert", "{e}" } },
    };
    let names: Vec<String> = charts.iter().map(|(i, _)| i.name.clone()).collect();
    let at = chosen()
        .or_else(|| guess(&names, part.as_deref()?))
        .unwrap_or(0);
    let Some((instrument, chart)) = charts.get(at) else {
        return rsx! {};
    };
    let cell = "padding: 6px 10px; border-bottom: 1px solid #ddd; text-align: left;";
    rsx! {
        Menu { label: strings::instrument(), names, value: at, onset: move |i| chosen.set(Some(i)) }
        if let Some(c) = &chart.caution {
            p { style: "font-weight: bold;", "{c}" }
        }
        if whole {
            p { style: "font-size: 14px;", "{chart.legend}" }
            table { style: "border-collapse: collapse; font-size: 17px;",
                for (n, f) in chart.notes.iter() {
                    tr {
                        th { style: cell, {name(instrument, *n)} }
                        td { style: cell, {text(f, chart.frets)} }
                    }
                }
            }
        } else {
            p { role: "status", style: "font-size: 20px;",
                match note.map(|n| (n, chart.at(i32::from(n)))) {
                    Some((n, Some(f))) => rsx! { "{name(instrument, i32::from(n))}: {text(f, chart.frets)}" },
                    Some((_, None)) => rsx! { {strings::fingering_out()} },
                    None => rsx! { {strings::fingering_tap()} },
                }
            }
            p { style: "font-size: 13px;", "{chart.legend}" }
        }
        p { style: "font-size: 13px; color: #555;", {strings::fingering_check()} }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(instrument: &str, sounding: i32) -> String {
        let all = charts().unwrap_or_else(|e| panic!("{e}"));
        let (i, c) = all
            .iter()
            .find(|(i, _)| i.name == instrument)
            .unwrap_or_else(|| panic!("{instrument}"));
        let f = c.at(sounding).unwrap_or_else(|| panic!("{sounding}"));
        format!("{}: {}", name(i, sounding), text(f, c.frets))
    }

    #[test]
    fn fingerings_read_well() {
        assert_eq!(line("Flute", 65), "F4: T ●●● | ●○○ Eb");
        assert_eq!(line("Flute", 95), "B6: T ●○● | ○○○ trill 2");
        assert_eq!(line("Oboe", 74), "D5: ◐●● | ●●●");
        assert_eq!(line("Bassoon", 38), "D2: D ●●● | E ●●● F");
        assert_eq!(line("Trumpet in Bb", 60), "D4 (sounds C4): 1 3");
        assert_eq!(
            line("Guitar", 60),
            "C5 (sounds C4): string 2 fret 1 or string 3 fret 5 or string 4 fret 10 or string 5 fret 15"
        );
        assert_eq!(
            line("Violin", 69),
            "A4: A4 string: open or D4 string: finger 4"
        );
        assert_eq!(line("Violin", 93), "A6: E5 string: 17 half steps up");
    }

    #[test]
    fn a_part_finds_its_instrument() {
        let names: Vec<String> = ["Violin", "Bass guitar", "Clarinet in Bb"]
            .map(String::from)
            .to_vec();
        assert_eq!(guess(&names, "Violin II"), Some(0));
        assert_eq!(guess(&names, "clarinet"), Some(2));
        assert_eq!(guess(&names, "Kazoo"), None);
        assert_eq!(guess(&names, " "), None);
    }
}
