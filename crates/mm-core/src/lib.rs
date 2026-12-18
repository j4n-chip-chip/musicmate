//! `mm-core`: the one API the app screens call.
#![forbid(unsafe_code)]

pub use mm_audio::{AudioError, Mic, MicPermission, Tone, request_mic_permission};
pub use mm_dsp::meter_fraction;
