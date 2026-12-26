//! `mm-core`: the one API the app screens call.
#![forbid(unsafe_code)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

mod display;
mod drone;
pub mod editor;
pub mod export;
pub mod journal;
pub mod library;
pub mod listen;
mod metronome;
pub mod pages;
pub mod photo;
pub mod playback;
pub mod practice;
pub mod quest;
pub mod recording;
pub mod review;
pub mod transpose;
mod tuner;
pub mod versions;

pub use display::{DisplaySettings, Language, TEXT_SIZES};
pub use drone::{DRONE_RANGE, DroneAction, DroneSettings};
pub use metronome::{
    MetronomeAction, MetronomeSettings, Preset, SWING_RATIO, SubChoice, meter_text, parse_meter,
};
pub use tuner::{
    A4_PRESETS, A4_RANGE, ENSEMBLE_HINTS, HISTORY_LEN, History, Light, NoteNames, StringsMode,
    TunerAction, TunerSettings, TunerView, pure_interval_offset,
};

pub use mm_audio::{
    AudioEngine, AudioError, Command, Event, Health, Hit, MicPermission, MicSamples, Player,
    request_mic_permission, vibrate,
};
pub use mm_clock::{Accent, GapTrainer, Level, Meter, Setup, SpeedTrainer, TEMPO_RANGE, TapTempo};
pub use mm_dsp::{PitchError, Reading, TRACK_SEMITONES, meter_fraction};
pub use mm_store::{Store, data_dir};
pub use mm_synth::{Sound, Timbre};
pub use mm_theory::{
    Chart, Clef, Fingering, Instrument, InstrumentError, Pitch, Spot, dictionary, fingering_chart,
    instruments, tempo_name, tempo_names,
};

const SETTINGS_FILE: &str = "tuner.toml";
const METRONOME_FILE: &str = "metronome.toml";
const DRONE_FILE: &str = "drone.toml";
const DISPLAY_FILE: &str = "display.toml";
const SESSION_FILE: &str = "session.txt";

/// The text of a saved settings file, if there is one.
fn load_text(file: &str) -> Option<String> {
    mm_store::data_dir().and_then(|dir| mm_store::read(&dir, file))
}

/// Save settings text. `false` if that failed (the app keeps working;
/// settings are just not remembered).
fn save_text(file: &str, text: &str) -> bool {
    mm_store::data_dir().is_some_and(|dir| mm_store::write(&dir, file, text).is_ok())
}

/// The metronome settings saved last time, or the defaults.
pub fn load_metronome_settings() -> MetronomeSettings {
    load_text(METRONOME_FILE).map_or_else(MetronomeSettings::default, |t| {
        MetronomeSettings::from_toml(&t)
    })
}

/// Save the metronome settings for next time. `false` if that failed.
pub fn save_metronome_settings(settings: &MetronomeSettings) -> bool {
    save_text(METRONOME_FILE, &settings.to_toml())
}

/// The tuner settings saved last time, or the defaults.
pub fn load_tuner_settings() -> TunerSettings {
    load_text(SETTINGS_FILE).map_or_else(TunerSettings::default, |t| TunerSettings::from_toml(&t))
}

/// Save the tuner settings for next time. `false` if that failed.
pub fn save_tuner_settings(settings: &TunerSettings) -> bool {
    save_text(SETTINGS_FILE, &settings.to_toml())
}

/// The display settings saved last time, or the defaults.
pub fn load_display_settings() -> DisplaySettings {
    load_text(DISPLAY_FILE)
        .map_or_else(DisplaySettings::default, |t| DisplaySettings::from_toml(&t))
}

/// Save the display settings for next time. `false` if that failed.
pub fn save_display_settings(settings: &DisplaySettings) -> bool {
    save_text(DISPLAY_FILE, &settings.to_toml())
}

/// The drone settings saved last time, or the defaults.
pub fn load_drone_settings() -> DroneSettings {
    load_text(DRONE_FILE).map_or_else(DroneSettings::default, |t| DroneSettings::from_toml(&t))
}

/// Save the drone settings for next time. `false` if that failed.
pub fn save_drone_settings(settings: &DroneSettings) -> bool {
    save_text(DRONE_FILE, &settings.to_toml())
}

/// The secret this device is signed in with, or `None` when signed out.
///
/// ```no_run
/// mm_core::save_session(Some("made-up"));
/// assert_eq!(mm_core::load_session().as_deref(), Some("made-up"));
/// ```
pub fn load_session() -> Option<String> {
    load_text(SESSION_FILE).filter(|t| !t.is_empty())
}

/// Remember the sign-in, or forget it with `None`. `false` if that failed.
///
/// ```no_run
/// mm_core::save_session(None);
/// assert_eq!(mm_core::load_session(), None);
/// ```
pub fn save_session(token: Option<&str>) -> bool {
    save_text(SESSION_FILE, token.unwrap_or_default())
}

/// How often the analysis thread collects mic samples.
const POLL: Duration = Duration::from_millis(10);

/// The tuner, listening to live mic samples on its own thread (not the audio
/// thread). Stops when dropped.
pub struct LiveTuner {
    reading: Arc<Mutex<Option<Reading>>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl LiveTuner {
    /// Start tuning `instrument` from `mic` with A4 = `a4_hz`.
    pub fn start(
        mut mic: MicSamples,
        instrument: &Instrument,
        a4_hz: f64,
    ) -> Result<LiveTuner, PitchError> {
        let mut tuner = mm_dsp::Tuner::new(mic.rate(), instrument, a4_hz)?;
        let reading = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let (out, quit) = (Arc::clone(&reading), Arc::clone(&stop));
        let thread = std::thread::spawn(move || {
            let mut samples = Vec::with_capacity(mic.rate() as usize);
            while !quit.load(Ordering::Relaxed) {
                samples.clear();
                mic.read_into(&mut samples);
                tuner.push(&samples);
                if let Ok(mut r) = out.lock() {
                    *r = tuner.reading();
                }
                std::thread::sleep(POLL);
            }
        });
        Ok(LiveTuner {
            reading,
            stop,
            thread: Some(thread),
        })
    }

    /// The needle now, or `None` for silence.
    pub fn reading(&self) -> Option<Reading> {
        self.reading.lock().ok().and_then(|r| *r)
    }
}

impl Drop for LiveTuner {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_tuner_follows_a_fake_mic() {
        let piano = instruments()
            .unwrap()
            .into_iter()
            .find(|i| i.name == "Piano")
            .unwrap();
        let (mut fake_mic, mic) = MicSamples::queue(44_100, 44_100);
        let tuner = LiveTuner::start(mic, &piano, 440.0).unwrap();
        assert_eq!(tuner.reading(), None);
        // Half a second of A4, fed in 10 ms blocks like a sound card.
        let tone: Vec<f32> = (0..22_050)
            .map(|i| 0.5 * (i as f32 * 440.0 * std::f32::consts::TAU / 44_100.0).sin())
            .collect();
        for block in tone.chunks(441) {
            for s in block {
                fake_mic.push(*s).unwrap();
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let reading = loop {
            if let Some(r) = tuner.reading() {
                break r;
            }
            assert!(std::time::Instant::now() < deadline, "no reading");
            std::thread::sleep(POLL);
        };
        assert_eq!(reading.nearest.to_string(), "A4");
        assert!(reading.cents.abs() < 2.0);
    }
}
