//! `mm-clock`: a sample-exact beat clock (T1.6).
//!
//! Every click is placed at a whole sample number on the audio clock. Each
//! position is worked out from the start of the current tempo, then rounded
//! once, so rounding error never adds up over a long practice.
#![forbid(unsafe_code)]

/// How far ahead [`Clock::schedule`] places ticks.
pub const LOOKAHEAD_MS: u32 = 100;

/// Slowest and fastest tempo the clock accepts, in beats per minute.
pub const TEMPO_RANGE: (f64, f64) = (20.0, 400.0);

/// How strong a tick is, so the metronome can pick a sound and volume.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accent {
    /// First beat of the bar.
    Bar,
    /// First beat of a group, like the "3" in 2+3.
    Group,
    /// Any other beat.
    Pulse,
    /// A subdivision between beats.
    Sub,
}

/// One tick of the clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tick {
    /// Sample number on the audio clock where the tick starts.
    pub sample: u64,
    /// Bar number, from 0.
    pub bar: u64,
    /// Beat inside the bar, from 0.
    pub pulse: u32,
    /// Subdivision inside the beat; 0 is the beat itself.
    pub sub: u32,
    /// How strong the tick is.
    pub accent: Accent,
}

/// Beats in a bar, split into groups (4 = one group of 4, 2+3 = two groups).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Meter {
    groups: Vec<u32>,
}

impl Meter {
    /// A bar of `beats` beats in one group (at least 1).
    ///
    /// ```
    /// assert_eq!(mm_clock::Meter::simple(3).beats(), 3);
    /// ```
    pub fn simple(beats: u32) -> Self {
        Self {
            groups: vec![beats.max(1)],
        }
    }

    /// A bar made of groups, like `[2, 3]` for 2+3. `None` if empty or a group is 0.
    ///
    /// ```
    /// assert_eq!(mm_clock::Meter::grouped(&[3, 2, 2]).unwrap().beats(), 7);
    /// assert!(mm_clock::Meter::grouped(&[]).is_none());
    /// ```
    pub fn grouped(groups: &[u32]) -> Option<Self> {
        (!groups.is_empty() && !groups.contains(&0)).then(|| Self {
            groups: groups.to_vec(),
        })
    }

    /// Beats in one bar.
    ///
    /// ```
    /// assert_eq!(mm_clock::Meter::grouped(&[2, 2]).unwrap().beats(), 4);
    /// ```
    pub fn beats(&self) -> u32 {
        self.groups.iter().sum()
    }

    fn starts_group(&self, pulse: u32) -> bool {
        let mut at = 0;
        self.groups.iter().any(|g| {
            let hit = at == pulse;
            at += g;
            hit
        })
    }
}

/// How each beat is split: straight notes, triplets, or swing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Subdivision {
    count: u32,
    swing: f64,
}

impl Subdivision {
    /// Beats only, no subdivisions.
    pub const NONE: Self = Self {
        count: 1,
        swing: 0.5,
    };

    /// `n` even notes per beat (2 = eighths, 4 = sixteenths). At least 1.
    ///
    /// ```
    /// use mm_clock::Subdivision;
    /// assert_eq!(Subdivision::even(1), Subdivision::NONE);
    /// ```
    pub fn even(n: u32) -> Self {
        Self {
            count: n.max(1),
            swing: 0.5,
        }
    }

    /// Three even notes per beat.
    ///
    /// ```
    /// assert_eq!(mm_clock::Subdivision::triplets(), mm_clock::Subdivision::even(3));
    /// ```
    pub fn triplets() -> Self {
        Self::even(3)
    }

    /// Two notes per beat; the second starts at `ratio` of the beat
    /// (0.5 straight, 2/3 triplet swing, 0.75 dotted). Kept within 0.5..=0.75.
    ///
    /// ```
    /// let swung = mm_clock::Subdivision::swing(2.0 / 3.0);
    /// assert_ne!(swung, mm_clock::Subdivision::even(2));
    /// ```
    pub fn swing(ratio: f64) -> Self {
        let swing = if ratio.is_finite() {
            ratio.clamp(0.5, 0.75)
        } else {
            0.5
        };
        Self { count: 2, swing }
    }

    /// Where subdivision `j` starts, as a fraction of the beat.
    fn offset(self, j: u32) -> f64 {
        match (self.count, j) {
            (_, 0) => 0.0,
            (2, _) => self.swing,
            _ => f64::from(j) / f64::from(self.count),
        }
    }
}

/// The beat clock. Iterate it to get [`Tick`]s in order, forever.
///
/// ```
/// use mm_clock::{Clock, Meter, Subdivision};
/// let mut clock = Clock::new(48_000, 120.0, Meter::simple(4), Subdivision::NONE);
/// let samples: Vec<u64> = clock.by_ref().take(3).map(|t| t.sample).collect();
/// assert_eq!(samples, [0, 24_000, 48_000]);
/// ```
#[derive(Clone, Debug)]
pub struct Clock {
    rate: u32,
    samples_per_beat: f64,
    pending_bpm: Option<f64>,
    meter: Meter,
    sub: Subdivision,
    // The current tempo started at this beat, at this sample.
    segment_pulse: u64,
    segment_sample: u64,
    // The next tick to hand out.
    pulse: u64,
    sub_index: u32,
}

impl Clock {
    /// A clock at `rate` samples per second, starting at sample 0.
    /// `bpm` is kept within [`TEMPO_RANGE`].
    ///
    /// ```
    /// use mm_clock::{Clock, Meter, Subdivision};
    /// let mut clock = Clock::new(44_100, 60.0, Meter::simple(4), Subdivision::NONE);
    /// assert_eq!(clock.nth(1).unwrap().sample, 44_100);
    /// ```
    pub fn new(rate: u32, bpm: f64, meter: Meter, sub: Subdivision) -> Self {
        let rate = rate.max(1);
        Self {
            rate,
            samples_per_beat: samples_per_beat(rate, bpm),
            pending_bpm: None,
            meter,
            sub,
            segment_pulse: 0,
            segment_sample: 0,
            pulse: 0,
            sub_index: 0,
        }
    }

    /// Change the tempo. It takes effect on the next beat, so the beat
    /// already playing keeps its length.
    ///
    /// ```
    /// use mm_clock::{Clock, Meter, Subdivision};
    /// let mut clock = Clock::new(48_000, 120.0, Meter::simple(4), Subdivision::NONE);
    /// clock.next();
    /// clock.set_tempo(60.0);
    /// let s: Vec<u64> = clock.take(2).map(|t| t.sample).collect();
    /// assert_eq!(s, [24_000, 72_000]);
    /// ```
    pub fn set_tempo(&mut self, bpm: f64) {
        self.pending_bpm = Some(bpm);
    }

    /// Push every tick that starts before `now` + [`LOOKAHEAD_MS`] into `out`.
    /// Ticks already sent are not sent again.
    ///
    /// ```
    /// use mm_clock::{Clock, Meter, Subdivision};
    /// let mut clock = Clock::new(48_000, 120.0, Meter::simple(4), Subdivision::NONE);
    /// let mut out = Vec::new();
    /// clock.schedule(20_000, &mut out);
    /// assert_eq!(out.len(), 2); // the clicks at 0 and 24 000
    /// ```
    pub fn schedule(&mut self, now: u64, out: &mut Vec<Tick>) {
        let until = now + u64::from(self.rate) * u64::from(LOOKAHEAD_MS) / 1000;
        while self.peek_sample() <= until {
            out.extend(self.next());
        }
    }

    fn sample_at(&self, pulse: u64, sub_index: u32) -> u64 {
        let beats = (pulse - self.segment_pulse) as f64 + self.sub.offset(sub_index);
        // One rounding from the start of the tempo: error never builds up.
        self.segment_sample + (beats * self.samples_per_beat).round() as u64
    }

    fn peek_sample(&self) -> u64 {
        // A pending tempo starts at the next beat, which keeps its old position.
        self.sample_at(self.pulse, self.sub_index)
    }
}

impl Iterator for Clock {
    type Item = Tick;

    fn next(&mut self) -> Option<Tick> {
        if self.sub_index == 0
            && let Some(bpm) = self.pending_bpm.take()
        {
            self.segment_sample = self.sample_at(self.pulse, 0);
            self.segment_pulse = self.pulse;
            self.samples_per_beat = samples_per_beat(self.rate, bpm);
        }
        let beats = u64::from(self.meter.beats());
        let pulse = (self.pulse % beats) as u32;
        let accent = if self.sub_index > 0 {
            Accent::Sub
        } else if pulse == 0 {
            Accent::Bar
        } else if self.meter.starts_group(pulse) {
            Accent::Group
        } else {
            Accent::Pulse
        };
        let tick = Tick {
            sample: self.sample_at(self.pulse, self.sub_index),
            bar: self.pulse / beats,
            pulse,
            sub: self.sub_index,
            accent,
        };
        self.sub_index += 1;
        if self.sub_index >= self.sub.count {
            self.sub_index = 0;
            self.pulse += 1;
        }
        Some(tick)
    }
}

fn samples_per_beat(rate: u32, bpm: f64) -> f64 {
    let bpm = if bpm.is_finite() {
        bpm.clamp(TEMPO_RANGE.0, TEMPO_RANGE.1)
    } else {
        120.0
    };
    60.0 * f64::from(rate) / bpm
}
