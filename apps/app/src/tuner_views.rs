//! Tuner drawings (T1.5): needle, strobe, traffic light, history graph.

use dioxus::prelude::*;
use mm_core::{History, Light};

use crate::strings;

/// Colour-blind-safe colours (Okabe-Ito) for in tune, close, far.
const IN_TUNE_COLOUR: &str = "#009E73";
const CLOSE_COLOUR: &str = "#E69F00";
pub const FAR_COLOUR: &str = "#D55E00";

#[component]
pub fn Needle(cents: Option<f64>) -> Element {
    let angle = needle_angle(cents.unwrap_or(0.0));
    let colour = cents.map_or("#999", colour_for);
    rsx! {
        svg {
            role: "img",
            "aria-label": strings::view_needle(),
            view_box: "0 0 200 110",
            width: "100%",
            path { d: "M 10 100 A 90 90 0 0 1 190 100", fill: "none", stroke: "#ccc", stroke_width: "8" }
            line { x1: "100", y1: "10", x2: "100", y2: "22", stroke: "#333", stroke_width: "3" }
            line {
                x1: "100", y1: "100", x2: "100", y2: "18",
                stroke: colour, stroke_width: "5", stroke_linecap: "round",
                transform: "rotate({angle} 100 100)",
            }
            circle { cx: "100", cy: "100", r: "7", fill: "#333" }
        }
    }
}

#[component]
pub fn Strobe(cents: Option<f64>) -> Element {
    let style = cents.and_then(strobe_animation).unwrap_or_default();
    rsx! {
        div {
            role: "img",
            aria_label: strings::view_strobe(),
            class: "strobe",
            style: "{style}",
        }
    }
}

#[component]
pub fn TrafficLight(cents: Option<f64>) -> Element {
    let (colour, icon, word) = cents.map_or(("#999", "·", strings::light_waiting()), |c| {
        let (icon, word) = match Light::for_cents(c) {
            Light::Green => ("✓", strings::light_green()),
            Light::Yellow => ("~", strings::light_yellow()),
            Light::Red => ("✗", strings::light_red()),
        };
        (colour_for(c), icon, word)
    });
    let direction = cents
        .filter(|c| Light::for_cents(*c) != Light::Green)
        .map(|c| {
            if c > 0.0 {
                strings::too_high()
            } else {
                strings::too_low()
            }
        });
    rsx! {
        div { role: "img", aria_label: "{word}", style: "text-align: center;",
            div {
                style: "width: 180px; height: 180px; border-radius: 50%; margin: auto; background: {colour}; color: white; font-size: 96px; line-height: 180px;",
                "{icon}"
            }
            p { style: "font-size: 28px; margin: 8px 0;", "{word}" }
            if let Some(d) = direction { p { style: "font-size: 22px;", "{d}" } }
        }
    }
}

#[component]
pub fn HistoryGraph(points: String) -> Element {
    rsx! {
        svg {
            role: "img",
            "aria-label": strings::history(),
            view_box: "0 0 100 50",
            width: "100%",
            style: "background: #f4f4f4;",
            line { x1: "0", y1: "25", x2: "100", y2: "25", stroke: "#bbb", stroke_width: "0.5" }
            polyline { points: "{points}", fill: "none", stroke: "#0072B2", stroke_width: "1" }
        }
    }
}

pub const STROBE_CSS: &str = "
.strobe { height: 60px; border-radius: 8px; background: repeating-linear-gradient(90deg, #333 0 20px, #eee 20px 40px); background-size: 40px 100%; }
@keyframes strobe-move { from { background-position: 0 0; } to { background-position: 40px 0; } }
";

/// Needle angle in degrees: -50..50 cents maps to -60..60 degrees.
fn needle_angle(cents: f64) -> f64 {
    cents.clamp(-50.0, 50.0) * 1.2
}

/// The strobe moves right when sharp, left when flat, faster the further
/// out; it stands still when within 1 cent.
fn strobe_animation(cents: f64) -> Option<String> {
    if cents.abs() < 1.0 {
        return None;
    }
    let seconds = (2.0 / cents.abs()).clamp(0.05, 2.0);
    let direction = if cents > 0.0 { "normal" } else { "reverse" };
    Some(format!(
        "animation: strobe-move {seconds:.2}s linear infinite {direction};"
    ))
}

fn colour_for(cents: f64) -> &'static str {
    match Light::for_cents(cents) {
        Light::Green => IN_TUNE_COLOUR,
        Light::Yellow => CLOSE_COLOUR,
        Light::Red => FAR_COLOUR,
    }
}

pub fn cents_text(cents: Option<f64>) -> String {
    cents.map_or_else(String::new, |c| format!("{c:+.0} {}", strings::cents()))
}

/// SVG points for the history graph: x 0..100, y 0..50 with in tune in the middle.
pub fn history_points(history: &History) -> String {
    history
        .cents()
        .enumerate()
        .filter_map(|(i, c)| {
            c.map(|c| {
                let x = i as f64 * 100.0 / mm_core::HISTORY_LEN as f64;
                let y = 25.0 - c.clamp(-50.0, 50.0) / 2.0;
                format!("{x:.1},{y:.1}")
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use mm_core::Reading;

    #[test]
    fn needle_angle_is_clamped() {
        assert_eq!(needle_angle(0.0), 0.0);
        assert_eq!(needle_angle(25.0), 30.0);
        assert_eq!(needle_angle(-80.0), -60.0);
    }

    #[test]
    fn strobe_stands_still_when_in_tune() {
        assert_eq!(strobe_animation(0.5), None);
        let sharp = strobe_animation(10.0).unwrap();
        assert!(sharp.contains("0.20s") && sharp.contains("normal"));
        assert!(strobe_animation(-40.0).unwrap().contains("reverse"));
        assert!(strobe_animation(1.5).unwrap().contains("1.33s"));
    }

    #[test]
    fn colours_and_text() {
        assert_eq!(colour_for(2.0), IN_TUNE_COLOUR);
        assert_eq!(colour_for(-10.0), CLOSE_COLOUR);
        assert_eq!(colour_for(40.0), FAR_COLOUR);
        assert_eq!(cents_text(Some(-3.4)), "-3 cents");
        assert_eq!(cents_text(None), "");
    }

    #[test]
    fn history_graph_skips_silence() {
        let mut h = History::default();
        assert_eq!(history_points(&h), "");
        let r = Reading {
            hz: 440.0,
            nearest: "A4".parse().unwrap(),
            cents: 10.0,
            confidence: 1.0,
            written: None,
        };
        h.push(Some(&r));
        h.push(None);
        h.push(Some(&r));
        assert_eq!(history_points(&h), "0.0,20.0 2.0,20.0");
    }
}
