//! The tuner screen's brain: settings, what to show, and what each button does.
//! The screen only draws this and sends [`TunerAction`]s.

use std::collections::VecDeque;

use mm_dsp::Reading;
use mm_theory::{Instrument, Pitch};
use serde::{Deserialize, Serialize};

/// Lowest and highest A4 reference the tuner allows, in Hz.
pub const A4_RANGE: (f64, f64) = (415.0, 466.0);
/// Quick buttons for common A4 references.
pub const A4_PRESETS: [f64; 5] = [415.0, 440.0, 441.0, 442.0, 443.0];
/// Readings kept for the pitch history graph (20 a second: 5 seconds).
pub const HISTORY_LEN: usize = 100;
/// In tune within this many cents (green light, strings mode).
pub const IN_TUNE_CENTS: f64 = 5.0;
/// Close within this many cents (yellow light).
pub const CLOSE_CENTS: f64 = 15.0;
/// Strings mode moves on after this many in-tune readings in a row (0.5 s at 20 a second).
pub const STRING_HOLD_READINGS: u32 = 10;

/// How note names are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoteNames {
    Letters,
    Solfege,
    Both,
}

/// Which tuner picture is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TunerView {
    Needle,
    Strobe,
    /// Big traffic light for children.
    TrafficLight,
}

/// Everything the user can set on the tuner. Saved between visits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TunerSettings {
    /// Name of the chosen instrument (from `content/instruments.toml`).
    pub instrument: String,
    pub a4_hz: f64,
    pub names: NoteNames,
    pub flats: bool,
    /// Show the written note for transposing instruments (otherwise concert pitch).
    pub written: bool,
    pub view: TunerView,
    /// Walk through the open strings, moving on when each is in tune.
    pub strings_mode: bool,
    /// Instruments in class tuning mode, tuned one player at a time.
    pub class_list: Vec<String>,
    pub show_history: bool,
}

impl Default for TunerSettings {
    fn default() -> TunerSettings {
        TunerSettings {
            instrument: "Violin".to_string(),
            a4_hz: 440.0,
            names: NoteNames::Letters,
            flats: false,
            written: false,
            view: TunerView::Needle,
            strings_mode: false,
            class_list: Vec::new(),
            show_history: false,
        }
    }
}

/// A button press or choice on the tuner screen.
#[derive(Debug, Clone, PartialEq)]
pub enum TunerAction {
    Instrument(String),
    A4(f64),
    Names(NoteNames),
    Flats(bool),
    Written(bool),
    View(TunerView),
    StringsMode(bool),
    ClassAdd(String),
    ClassRemove(usize),
    /// Tune the next player in the class list.
    ClassNext,
    History(bool),
}

impl TunerSettings {
    /// Apply one action. Returns `true` if the tuner must restart
    /// (different instrument or A4).
    pub fn apply(&mut self, action: TunerAction) -> bool {
        let before = (self.instrument.clone(), self.a4_hz);
        match action {
            TunerAction::Instrument(name) => self.instrument = name,
            TunerAction::A4(hz) => self.a4_hz = hz.clamp(A4_RANGE.0, A4_RANGE.1),
            TunerAction::Names(n) => self.names = n,
            TunerAction::Flats(f) => self.flats = f,
            TunerAction::Written(w) => self.written = w,
            TunerAction::View(v) => self.view = v,
            TunerAction::StringsMode(on) => self.strings_mode = on,
            TunerAction::ClassAdd(name) => {
                if !self.class_list.contains(&name) {
                    self.class_list.push(name);
                }
            }
            TunerAction::ClassRemove(i) => {
                if i < self.class_list.len() {
                    self.class_list.remove(i);
                }
            }
            TunerAction::ClassNext => {
                let at = self.class_list.iter().position(|n| *n == self.instrument);
                let next = at.map_or(0, |i| i + 1) % self.class_list.len().max(1);
                if let Some(name) = self.class_list.get(next) {
                    self.instrument = name.clone();
                }
            }
            TunerAction::History(on) => self.show_history = on,
        }
        before != (self.instrument.clone(), self.a4_hz)
    }

    /// Settings as text for saving.
    pub fn to_toml(&self) -> String {
        toml::to_string(self).unwrap_or_default()
    }

    /// Saved settings, or the defaults if the text is missing or broken.
    pub fn from_toml(text: &str) -> TunerSettings {
        toml::from_str(text).unwrap_or_default()
    }

    /// The chosen instrument, or the first one if it is no longer in the list.
    pub fn pick<'a>(&self, all: &'a [Instrument]) -> Option<&'a Instrument> {
        all.iter()
            .find(|i| i.name == self.instrument)
            .or_else(|| all.first())
    }

    /// The note the screen shows for a reading, as the settings ask.
    pub fn note_label(&self, reading: &Reading) -> String {
        let note = if self.written {
            reading.written.unwrap_or(reading.nearest)
        } else {
            reading.nearest
        };
        self.label(note)
    }

    /// A note's name as the settings ask: "Bb4", "Tib" or "Bb4 / Tib".
    pub fn label(&self, note: Pitch) -> String {
        let spelled = u8::try_from(note.midi())
            .map(|m| Pitch::from_midi(m, self.flats))
            .unwrap_or(note);
        match self.names {
            NoteNames::Letters => spelled.to_string(),
            NoteNames::Solfege => spelled.solfege(),
            NoteNames::Both => format!("{spelled} / {}", spelled.solfege()),
        }
    }
}

/// Traffic light colour for the children's view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    Green,
    Yellow,
    Red,
}

impl Light {
    pub fn for_cents(cents: f64) -> Light {
        match cents.abs() {
            c if c <= IN_TUNE_CENTS => Light::Green,
            c if c <= CLOSE_CENTS => Light::Yellow,
            _ => Light::Red,
        }
    }
}

/// Strings mode: which open string to tune now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StringsMode {
    /// Index into the instrument's tuning notes.
    pub index: usize,
    in_tune_count: u32,
}

impl StringsMode {
    /// The string to tune now, if the instrument has tuning notes.
    pub fn target(&self, instrument: &Instrument) -> Option<Pitch> {
        instrument.tuning_notes.get(self.index).copied()
    }

    /// Feed a reading. Moves to the next string once this one has been in
    /// tune for half a second; returns `true` when it moves on.
    pub fn update(&mut self, instrument: &Instrument, reading: Option<&Reading>) -> bool {
        let Some(target) = self.target(instrument) else {
            return false;
        };
        let in_tune = reading
            .is_some_and(|r| r.nearest.midi() == target.midi() && r.cents.abs() <= IN_TUNE_CENTS);
        self.in_tune_count = if in_tune { self.in_tune_count + 1 } else { 0 };
        if self.in_tune_count < STRING_HOLD_READINGS {
            return false;
        }
        self.in_tune_count = 0;
        self.index = (self.index + 1) % instrument.tuning_notes.len();
        true
    }
}

/// Recent cents readings for the history graph (`None` = silence).
#[derive(Debug, Clone, Default)]
pub struct History(VecDeque<Option<f64>>);

impl History {
    pub fn push(&mut self, reading: Option<&Reading>) {
        if self.0.len() == HISTORY_LEN {
            self.0.pop_front();
        }
        self.0.push_back(reading.map(|r| r.cents));
    }

    pub fn cents(&self) -> impl Iterator<Item = Option<f64>> + '_ {
        self.0.iter().copied()
    }
}

/// How far a pure (beat-free) interval is from the piano's equal-tempered
/// one, in cents. Example: a pure major third (5:4) is about -14 cents.
pub fn pure_interval_offset(ratio: f64, semitones: f64) -> f64 {
    1200.0 * ratio.log2() - 100.0 * semitones
}

/// The ensemble hints shown under the tuner: (name key, ratio, semitones).
pub const ENSEMBLE_HINTS: [(&str, f64, f64); 3] = [
    ("major third", 5.0 / 4.0, 4.0),
    ("perfect fifth", 3.0 / 2.0, 7.0),
    ("minor third", 6.0 / 5.0, 3.0),
];

#[cfg(test)]
mod tests {
    use super::*;
    use mm_theory::instruments;

    fn find(name: &str) -> Instrument {
        instruments()
            .unwrap()
            .into_iter()
            .find(|i| i.name == name)
            .unwrap()
    }

    fn reading(note: &str, cents: f64, written: Option<&str>) -> Reading {
        Reading {
            hz: 0.0,
            nearest: note.parse().unwrap(),
            cents,
            confidence: 1.0,
            written: written.map(|w| w.parse().unwrap()),
        }
    }

    #[test]
    fn every_action_changes_its_setting() {
        let mut s = TunerSettings::default();
        assert!(s.apply(TunerAction::Instrument("Cello".into())));
        assert_eq!(s.instrument, "Cello");
        assert!(s.apply(TunerAction::A4(442.0)));
        assert_eq!(s.a4_hz, 442.0);
        assert!(!s.apply(TunerAction::Names(NoteNames::Both)));
        assert_eq!(s.names, NoteNames::Both);
        assert!(!s.apply(TunerAction::Flats(true)));
        assert!(s.flats);
        assert!(!s.apply(TunerAction::Written(true)));
        assert!(s.written);
        assert!(!s.apply(TunerAction::View(TunerView::Strobe)));
        assert_eq!(s.view, TunerView::Strobe);
        assert!(!s.apply(TunerAction::StringsMode(true)));
        assert!(s.strings_mode);
        assert!(!s.apply(TunerAction::History(true)));
        assert!(s.show_history);
    }

    #[test]
    fn a4_stays_in_range() {
        let mut s = TunerSettings::default();
        s.apply(TunerAction::A4(300.0));
        assert_eq!(s.a4_hz, 415.0);
        s.apply(TunerAction::A4(500.0));
        assert_eq!(s.a4_hz, 466.0);
        // Changing to the same value does not restart the tuner.
        assert!(!s.apply(TunerAction::A4(466.0)));
    }

    #[test]
    fn class_mode_goes_round_the_list() {
        let mut s = TunerSettings::default();
        assert!(!s.apply(TunerAction::ClassNext)); // empty list: nothing happens
        for name in ["Violin", "Viola", "Cello", "Viola"] {
            s.apply(TunerAction::ClassAdd(name.into()));
        }
        assert_eq!(s.class_list, ["Violin", "Viola", "Cello"]);
        assert!(s.apply(TunerAction::ClassNext));
        assert_eq!(s.instrument, "Viola");
        s.apply(TunerAction::ClassNext);
        s.apply(TunerAction::ClassNext);
        assert_eq!(s.instrument, "Violin");
        s.apply(TunerAction::ClassRemove(1));
        s.apply(TunerAction::ClassRemove(9));
        assert_eq!(s.class_list, ["Violin", "Cello"]);
    }

    #[test]
    fn settings_are_saved_and_restored() {
        let mut s = TunerSettings::default();
        s.apply(TunerAction::Instrument("Clarinet in Bb".into()));
        s.apply(TunerAction::A4(443.0));
        s.apply(TunerAction::Names(NoteNames::Solfege));
        s.apply(TunerAction::ClassAdd("Flute".into()));
        assert_eq!(TunerSettings::from_toml(&s.to_toml()), s);
        assert_eq!(
            TunerSettings::from_toml("broken = ["),
            TunerSettings::default()
        );
        // A file from an older version keeps its values and fills in the rest.
        let old = TunerSettings::from_toml("a4_hz = 442.0\n");
        assert_eq!(old.a4_hz, 442.0);
        assert_eq!(old.instrument, "Violin");
    }

    #[test]
    fn labels_follow_the_settings() {
        let mut s = TunerSettings::default();
        let r = reading("A#4", 3.0, Some("C5"));
        assert_eq!(s.note_label(&r), "A#4");
        s.apply(TunerAction::Flats(true));
        assert_eq!(s.note_label(&r), "Bb4");
        s.apply(TunerAction::Names(NoteNames::Solfege));
        assert_eq!(s.note_label(&r), "Tib");
        s.apply(TunerAction::Names(NoteNames::Both));
        assert_eq!(s.note_label(&r), "Bb4 / Tib");
        s.apply(TunerAction::Written(true));
        s.apply(TunerAction::Names(NoteNames::Letters));
        assert_eq!(s.note_label(&r), "C5");
    }

    #[test]
    fn traffic_light_colours() {
        assert_eq!(Light::for_cents(0.0), Light::Green);
        assert_eq!(Light::for_cents(-5.0), Light::Green);
        assert_eq!(Light::for_cents(10.0), Light::Yellow);
        assert_eq!(Light::for_cents(-30.0), Light::Red);
    }

    #[test]
    fn strings_mode_moves_on_when_in_tune() {
        let violin = find("Violin");
        let mut mode = StringsMode::default();
        assert_eq!(mode.target(&violin).unwrap().to_string(), "G3");
        let g = reading("G3", 2.0, None);
        let off = reading("G3", 20.0, None);
        for _ in 0..STRING_HOLD_READINGS - 1 {
            assert!(!mode.update(&violin, Some(&g)));
        }
        assert!(!mode.update(&violin, Some(&off))); // out of tune: start again
        assert!(!mode.update(&violin, None));
        for _ in 0..STRING_HOLD_READINGS - 1 {
            assert!(!mode.update(&violin, Some(&g)));
        }
        assert!(mode.update(&violin, Some(&g)));
        assert_eq!(mode.target(&violin).unwrap().to_string(), "D4");
        // Instruments without tuning notes never move on.
        assert!(!StringsMode::default().update(&find("Timpani"), Some(&g)));
    }

    #[test]
    fn history_keeps_the_last_five_seconds() {
        let mut h = History::default();
        for i in 0..HISTORY_LEN + 10 {
            h.push((i % 2 == 0).then(|| reading("A4", i as f64, None)).as_ref());
        }
        let all: Vec<_> = h.cents().collect();
        assert_eq!(all.len(), HISTORY_LEN);
        assert_eq!(all.last(), Some(&None));
        assert_eq!(all[all.len() - 2], Some((HISTORY_LEN + 8) as f64));
    }

    #[test]
    fn ensemble_hints_match_the_known_values() {
        let cents: Vec<f64> = ENSEMBLE_HINTS
            .iter()
            .map(|(_, ratio, semis)| pure_interval_offset(*ratio, *semis))
            .collect();
        assert!((cents[0] - -13.69).abs() < 0.01);
        assert!((cents[1] - 1.96).abs() < 0.01);
        assert!((cents[2] - 15.64).abs() < 0.01);
    }

    #[test]
    fn missing_instrument_falls_back_to_the_first() {
        let all = instruments().unwrap();
        let mut s = TunerSettings::default();
        assert_eq!(s.pick(&all).unwrap().name, "Violin");
        s.instrument = "Kazoo".into();
        assert_eq!(s.pick(&all).unwrap().name, all[0].name);
    }
}
