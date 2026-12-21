//! Metronome settings (T1.7): every choice on the metronome screen, saved
//! between runs. The timing itself lives in `mm-clock`, the sounds in `mm-synth`.

use mm_clock::{
    GapTrainer, Level, MAX_BEATS, Meter, Setup, SpeedTrainer, Subdivision, TEMPO_RANGE,
};
use mm_synth::Sound;
use serde::{Deserialize, Serialize};

/// Swing ratio used by the "Swing" choice: triplet swing (long-short = 2:1).
pub const SWING_RATIO: f64 = 2.0 / 3.0;

/// The subdivision choices on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubChoice {
    /// Beats only.
    None,
    /// Two per beat.
    Eighths,
    /// Three per beat.
    Triplets,
    /// Four per beat.
    Sixteenths,
    /// Two per beat, long-short.
    Swing,
}

impl SubChoice {
    /// Every choice, in screen order.
    pub const ALL: [SubChoice; 5] = [
        SubChoice::None,
        SubChoice::Eighths,
        SubChoice::Triplets,
        SubChoice::Sixteenths,
        SubChoice::Swing,
    ];

    /// The clock's subdivision for this choice.
    ///
    /// ```
    /// use mm_core::SubChoice;
    /// assert_eq!(SubChoice::of(SubChoice::Triplets.subdivision()), Some(SubChoice::Triplets));
    /// ```
    pub fn subdivision(self) -> Subdivision {
        match self {
            SubChoice::None => Subdivision::NONE,
            SubChoice::Eighths => Subdivision::even(2),
            SubChoice::Triplets => Subdivision::triplets(),
            SubChoice::Sixteenths => Subdivision::even(4),
            SubChoice::Swing => Subdivision::swing(SWING_RATIO),
        }
    }

    /// The choice that makes `sub`, if any.
    pub fn of(sub: Subdivision) -> Option<SubChoice> {
        SubChoice::ALL.into_iter().find(|c| c.subdivision() == sub)
    }
}

/// A saved metronome setup with a name (setlist presets).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    /// Name the user typed.
    pub name: String,
    /// Tempo, meter, accents, subdivision and trainers.
    pub setup: Setup,
    /// Sound.
    pub sound: Sound,
}

/// Everything the metronome screen remembers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MetronomeSettings {
    /// Tempo, meter, accents, subdivision and trainers.
    pub setup: Setup,
    /// Click, woodblock or cowbell.
    pub sound: Sound,
    /// Buzz the phone on each beat.
    pub vibrate: bool,
    /// Saved setups, in setlist order.
    pub presets: Vec<Preset>,
}

impl Default for MetronomeSettings {
    fn default() -> MetronomeSettings {
        MetronomeSettings {
            setup: Setup::default(),
            sound: Sound::Click,
            vibrate: false,
            presets: Vec::new(),
        }
    }
}

/// One change from the metronome screen.
#[derive(Clone, Debug, PartialEq)]
pub enum MetronomeAction {
    /// Set the tempo (kept within 20..=400).
    Tempo(f64),
    /// New beats per bar and groups. Accents go back to the default.
    Meter(Meter),
    /// New subdivision.
    Sub(SubChoice),
    /// Subdivision loudness, 0.0..=1.0.
    SubVolume(f32),
    /// Tap a beat in the accent editor: strong, weak, silent, strong...
    Accent(usize),
    /// New sound.
    Sound(Sound),
    /// Vibration on or off.
    Vibrate(bool),
    /// Speed trainer on (with these values) or off.
    Speed(Option<SpeedTrainer>),
    /// Gap trainer on (with these values) or off.
    Gap(Option<GapTrainer>),
    /// Save the current setup under this name (replaces one with the same name).
    SavePreset(String),
    /// Use a saved setup.
    LoadPreset(usize),
    /// Delete a saved setup.
    DeletePreset(usize),
}

impl MetronomeSettings {
    /// Apply one change. Returns `true` if what plays changed (send it to the audio).
    ///
    /// ```
    /// use mm_core::{MetronomeAction, MetronomeSettings};
    /// let mut s = MetronomeSettings::default();
    /// assert!(s.apply(MetronomeAction::Tempo(90.0)));
    /// assert!(!s.apply(MetronomeAction::Vibrate(true)));
    /// ```
    pub fn apply(&mut self, action: MetronomeAction) -> bool {
        let before = (self.setup, self.sound);
        let setup = &mut self.setup;
        match action {
            MetronomeAction::Tempo(bpm) if bpm.is_finite() => {
                setup.bpm = bpm.clamp(TEMPO_RANGE.0, TEMPO_RANGE.1);
            }
            MetronomeAction::Tempo(_) => {}
            MetronomeAction::Meter(meter) => {
                *setup = Setup {
                    meter,
                    accents: Setup::new(setup.bpm, meter).accents,
                    ..*setup
                };
            }
            MetronomeAction::Sub(choice) => setup.sub = choice.subdivision(),
            MetronomeAction::SubVolume(v) => setup.sub_volume = v.clamp(0.0, 1.0),
            MetronomeAction::Accent(beat) => {
                if let Some(level) = setup.accents.get_mut(beat) {
                    *level = level.next();
                }
            }
            MetronomeAction::Sound(sound) => self.sound = sound,
            MetronomeAction::Vibrate(on) => self.vibrate = on,
            MetronomeAction::Speed(trainer) => setup.speed = trainer.map(fix_speed),
            MetronomeAction::Gap(gap) => setup.gap = gap,
            MetronomeAction::SavePreset(name) => {
                let name = name.trim().to_string();
                if !name.is_empty() {
                    let preset = Preset {
                        name,
                        setup: self.setup,
                        sound: self.sound,
                    };
                    match self.presets.iter_mut().find(|p| p.name == preset.name) {
                        Some(old) => *old = preset,
                        None => self.presets.push(preset),
                    }
                }
            }
            MetronomeAction::LoadPreset(i) => {
                if let Some(p) = self.presets.get(i) {
                    (self.setup, self.sound) = (p.setup, p.sound);
                }
            }
            MetronomeAction::DeletePreset(i) => {
                if i < self.presets.len() {
                    self.presets.remove(i);
                }
            }
        }
        (self.setup, self.sound) != before
    }

    /// The level of each beat in the bar, for the accent editor.
    pub fn accents(&self) -> &[Level] {
        let beats = self.setup.meter.beats().min(MAX_BEATS) as usize;
        &self.setup.accents[..beats]
    }

    /// Settings as TOML text, for saving.
    pub fn to_toml(&self) -> String {
        toml::to_string(self).unwrap_or_default()
    }

    /// Saved settings, or the defaults if the text is missing or broken.
    pub fn from_toml(text: &str) -> MetronomeSettings {
        toml::from_str(text).unwrap_or_default()
    }
}

/// Keep a speed trainer playable: tempos in range, at least 1 bar per step.
fn fix_speed(t: SpeedTrainer) -> SpeedTrainer {
    let clamp = |bpm: f64| {
        if bpm.is_finite() {
            bpm.clamp(TEMPO_RANGE.0, TEMPO_RANGE.1)
        } else {
            120.0
        }
    };
    SpeedTrainer {
        start: clamp(t.start),
        end: clamp(t.end),
        step: if t.step.is_finite() { t.step } else { 0.0 },
        every_bars: t.every_bars.max(1),
    }
}

/// Read a meter typed like `4` or `2+3` or `3+2+2`.
///
/// ```
/// assert_eq!(mm_core::parse_meter("2+3").map(|m| m.beats()), Some(5));
/// assert!(mm_core::parse_meter("2+").is_none());
/// ```
pub fn parse_meter(text: &str) -> Option<Meter> {
    let groups: Option<Vec<u32>> = text.split('+').map(|g| g.trim().parse().ok()).collect();
    Meter::grouped(&groups?)
}

/// A meter as text, like `2+3`.
///
/// ```
/// let m = mm_core::parse_meter("3 + 2").unwrap();
/// assert_eq!(mm_core::meter_text(m), "3+2");
/// ```
pub fn meter_text(meter: Meter) -> String {
    meter
        .groups()
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join("+")
}

#[cfg(test)]
mod tests {
    use super::*;
    use MetronomeAction as A;

    #[test]
    fn tempo_is_kept_in_range() {
        let mut s = MetronomeSettings::default();
        assert!(s.apply(A::Tempo(500.0)));
        assert_eq!(s.setup.bpm, 400.0);
        s.apply(A::Tempo(3.0));
        assert_eq!(s.setup.bpm, 20.0);
        assert!(!s.apply(A::Tempo(f64::NAN)));
        assert!(!s.apply(A::Tempo(20.0)));
    }

    #[test]
    fn meter_resets_accents_and_text_round_trips() {
        let mut s = MetronomeSettings::default();
        s.apply(A::Accent(0));
        assert_eq!(s.accents()[0], Level::Weak);
        let meter = parse_meter(" 3 + 2 + 2").unwrap();
        s.apply(A::Meter(meter));
        assert_eq!(s.accents().len(), 7);
        assert_eq!(s.accents()[0], Level::Strong);
        assert_eq!(s.accents()[3], Level::Strong);
        assert_eq!(meter_text(meter), "3+2+2");
        assert_eq!(meter_text(parse_meter("5").unwrap()), "5");
        for bad in ["", "0", "2+", "a", "30+5"] {
            assert!(parse_meter(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn accent_taps_cycle_strong_weak_silent() {
        let mut s = MetronomeSettings::default();
        let seen: Vec<Level> = (0..3)
            .map(|_| {
                s.apply(A::Accent(1));
                s.accents()[1]
            })
            .collect();
        assert_eq!(seen, [Level::Silent, Level::Strong, Level::Weak]);
        assert!(!s.apply(A::Accent(99)));
    }

    #[test]
    fn subdivisions_sounds_and_trainers() {
        let mut s = MetronomeSettings::default();
        for choice in SubChoice::ALL {
            s.apply(A::Sub(choice));
            assert_eq!(SubChoice::of(s.setup.sub), Some(choice));
        }
        s.apply(A::SubVolume(3.0));
        assert_eq!(s.setup.sub_volume, 1.0);
        assert!(s.apply(A::Sound(Sound::Cowbell)));
        assert!(!s.apply(A::Vibrate(true)), "vibration is not sound");
        assert!(s.vibrate);
        let wild = SpeedTrainer {
            start: 5.0,
            step: f64::INFINITY,
            every_bars: 0,
            end: 900.0,
        };
        s.apply(A::Speed(Some(wild)));
        assert_eq!(
            s.setup.speed,
            Some(SpeedTrainer {
                start: 20.0,
                step: 0.0,
                every_bars: 1,
                end: 400.0
            })
        );
        s.apply(A::Gap(Some(GapTrainer {
            on_bars: 4,
            off_bars: 2,
        })));
        assert!(s.setup.gap.is_some());
        s.apply(A::Speed(None));
        assert!(s.setup.speed.is_none());
    }

    #[test]
    fn presets_save_load_replace_and_delete() {
        let mut s = MetronomeSettings::default();
        s.apply(A::Tempo(72.0));
        assert!(!s.apply(A::SavePreset("  Scales ".into())));
        assert!(!s.apply(A::SavePreset("   ".into())));
        s.apply(A::Tempo(144.0));
        s.apply(A::SavePreset("Etude".into()));
        assert!(s.apply(A::LoadPreset(0)));
        assert_eq!(s.setup.bpm, 72.0);
        s.apply(A::Tempo(80.0));
        s.apply(A::SavePreset("Scales".into()));
        assert_eq!(s.presets.len(), 2);
        assert_eq!(s.presets[0].setup.bpm, 80.0);
        s.apply(A::DeletePreset(0));
        s.apply(A::DeletePreset(9));
        assert_eq!(
            s.presets
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>(),
            ["Etude"]
        );
        assert!(!s.apply(A::LoadPreset(5)));
    }

    #[test]
    fn settings_survive_saving_and_broken_files() {
        let mut s = MetronomeSettings::default();
        s.apply(A::Meter(parse_meter("2+3").unwrap()));
        s.apply(A::Sub(SubChoice::Swing));
        s.apply(A::Speed(Some(SpeedTrainer {
            start: 60.0,
            step: 2.0,
            every_bars: 4,
            end: 100.0,
        })));
        s.apply(A::Accent(4));
        s.apply(A::SavePreset("Take five".into()));
        s.apply(A::Vibrate(true));
        assert_eq!(MetronomeSettings::from_toml(&s.to_toml()), s);
        assert_eq!(
            MetronomeSettings::from_toml("not toml ["),
            MetronomeSettings::default()
        );
        assert_eq!(
            MetronomeSettings::from_toml("vibrate = true").setup,
            Setup::default()
        );
    }
}
