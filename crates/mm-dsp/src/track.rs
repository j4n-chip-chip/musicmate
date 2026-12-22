//! The slow-down player (T3.8): plays a recording at another speed or pitch,
//! with a sample-exact loop.

use std::fmt;
use std::sync::Arc;

use crate::stretch::Stretch;

/// Slowest and fastest speed (1 = as recorded).
pub const TRACK_SPEEDS: (f64, f64) = (0.25, 1.5);
/// Most semitones up or down.
pub const TRACK_SEMITONES: i32 = 12;
/// Seconds to glide over a jump, so it doesn't click.
const GLIDE: f64 = 0.004;

/// A recording being played. Everything is made in `new`, so playing does not
/// allocate and is safe on the audio thread.
///
/// ```
/// use std::sync::Arc;
/// let sound: Vec<i16> = (0..48_000)
///     .map(|i| ((i as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin() * 20_000.0) as i16)
///     .collect();
/// let mut track = mm_dsp::Track::new(Arc::new(sound), 48_000, 48_000);
/// track.change(0.5, 0);
/// let mut played = 0;
/// while !track.is_done() {
///     track.next_sample();
///     played += 1;
/// }
/// assert_eq!(played, 96_000); // half the speed: twice as long
/// ```
#[derive(Clone)]
pub struct Track {
    stretch: Stretch,
    /// Samples in the recording.
    length: u64,
    /// Recorded samples for one output sample at speed 1.
    ratio: f64,
    speed: f64,
    semitones: i32,
    /// Where the current stretch of playing began, and output samples since.
    from: u64,
    count: u64,
    looping: Option<(u64, u64)>,
    block: Vec<f32>,
    next: usize,
    /// Four stretched samples around the place being read, and that place.
    around: [f32; 4],
    between: f64,
    /// Output samples of a glide, and the sample before the jump.
    glide: f32,
    before: f32,
    last: f32,
}

impl fmt::Debug for Track {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Track")
            .field("length", &self.length)
            .field("position", &self.position())
            .finish_non_exhaustive()
    }
}

impl Track {
    /// Play `sound` (mono, `rate` samples a second) on a speaker that takes
    /// `out_rate` samples a second.
    pub fn new(sound: Arc<Vec<i16>>, rate: u32, out_rate: u32) -> Track {
        let length = sound.len() as u64;
        let stretch = Stretch::new(sound, rate);
        let hop = stretch.hop();
        let mut track = Track {
            stretch,
            length,
            ratio: f64::from(rate.max(1)) / f64::from(out_rate.max(1)),
            speed: 1.0,
            semitones: 0,
            from: 0,
            count: 0,
            looping: None,
            block: vec![0.0; hop],
            next: 0,
            around: [0.0; 4],
            between: 0.0,
            glide: (GLIDE * f64::from(out_rate)).max(1.0) as f32,
            before: 0.0,
            last: 0.0,
        };
        track.seek(0);
        track
    }

    /// Set the speed (0.25 to 1.5) and the pitch in semitones (-12 to 12).
    pub fn change(&mut self, speed: f64, semitones: i32) {
        let here = self.position();
        self.speed = speed.clamp(TRACK_SPEEDS.0, TRACK_SPEEDS.1);
        self.semitones = semitones.clamp(-TRACK_SEMITONES, TRACK_SEMITONES);
        self.seek(here);
    }

    /// Repeat from one recorded sample up to another. An empty range is no loop.
    pub fn set_loop(&mut self, range: Option<(u64, u64)>) {
        self.looping = range
            .map(|(a, b)| (a, b.min(self.length)))
            .filter(|(a, b)| a < b);
    }

    /// Go to a sample of the recording.
    pub fn seek(&mut self, to: u64) {
        self.from = to.min(self.length);
        self.count = 0;
        self.before = self.last;
        let pitch = self.pitch();
        let speed = self.speed * self.ratio / pitch;
        self.stretch.start(self.from as f64, speed, 1.0 / pitch);
        self.next = self.block.len();
        self.between = 0.0;
        // `around[1]` is the sample being read.
        self.around = [0.0; 4];
        for i in 1..4 {
            self.around[i] = self.stretched();
        }
    }

    /// The recorded sample being played.
    pub fn position(&self) -> u64 {
        let on = self.count as f64 * self.speed * self.ratio;
        // A hair more, so 0.1 + 0.2 style errors don't lose a sample.
        (self.from + (on + 1e-6) as u64).min(self.length)
    }

    /// Whether the end is reached (never in a loop).
    pub fn is_done(&self) -> bool {
        self.position() >= self.length
    }

    /// The next output sample.
    pub fn next_sample(&mut self) -> f32 {
        if self.is_done() {
            return 0.0;
        }
        let share = (self.count as f32 / self.glide).min(1.0);
        self.last = self.before * (1.0 - share) + curve(self.around, self.between as f32) * share;
        self.between += self.pitch();
        while self.between >= 1.0 {
            self.between -= 1.0;
            self.around.rotate_left(1);
            self.around[3] = self.stretched();
        }
        self.count += 1;
        if let Some((start, end)) = self.looping
            && self.position() >= end
        {
            self.seek(start);
        }
        self.last
    }

    /// Stretched samples for one output sample.
    fn pitch(&self) -> f64 {
        self.ratio * 2_f64.powf(f64::from(self.semitones) / 12.0)
    }

    fn stretched(&mut self) -> f32 {
        if self.next >= self.block.len() {
            self.stretch.block(&mut self.block);
            self.next = 0;
        }
        let sample = self.block.get(self.next).copied().unwrap_or(0.0);
        self.next += 1;
        sample
    }
}

/// A smooth curve through four samples (Catmull-Rom), read between the middle two.
fn curve([a, b, c, d]: [f32; 4], t: f32) -> f32 {
    let (one, two, three) = (
        0.5 * (c - a),
        a - 2.5 * b + 2.0 * c - 0.5 * d,
        0.5 * (d - a) + 1.5 * (b - c),
    );
    ((three * t + two) * t + one) * t + b
}
