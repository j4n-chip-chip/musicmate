//! The metronome's timing brain (T1.7): which ticks sound, how loud, and
//! the tempo of each bar. Pure and `Copy`, so it runs on the audio thread.

use serde::{Deserialize, Serialize};

use crate::{Accent, Clock, MAX_BEATS, Meter, Subdivision, TEMPO_RANGE, Tick};

/// How a beat is played, set per beat in the accent editor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Level {
    /// Loud.
    Strong,
    /// Normal.
    #[default]
    Weak,
    /// Not played (the flash still shows it).
    Silent,
}

impl Level {
    /// Loudness from 0.0 to 1.0.
    ///
    /// ```
    /// use mm_clock::Level;
    /// assert!(Level::Strong.gain() > Level::Weak.gain());
    /// assert_eq!(Level::Silent.gain(), 0.0);
    /// ```
    pub fn gain(self) -> f32 {
        match self {
            Level::Strong => 1.0,
            Level::Weak => 0.5,
            Level::Silent => 0.0,
        }
    }

    /// The next level when the beat is tapped: strong, weak, silent, strong...
    ///
    /// ```
    /// assert_eq!(mm_clock::Level::Silent.next(), mm_clock::Level::Strong);
    /// ```
    pub fn next(self) -> Level {
        match self {
            Level::Strong => Level::Weak,
            Level::Weak => Level::Silent,
            Level::Silent => Level::Strong,
        }
    }
}

/// Speeds up (or slows down) by `step` BPM every `every_bars` bars, from
/// `start` until `end`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpeedTrainer {
    /// Tempo of the first bar.
    pub start: f64,
    /// BPM added each time (negative to slow down).
    pub step: f64,
    /// Bars between steps (at least 1).
    pub every_bars: u32,
    /// Tempo where it stops changing.
    pub end: f64,
}

impl SpeedTrainer {
    /// Tempo of bar `bar` (from 0).
    ///
    /// ```
    /// let t = mm_clock::SpeedTrainer { start: 60.0, step: 2.0, every_bars: 4, end: 100.0 };
    /// assert_eq!(t.bpm_at(3), 60.0);
    /// assert_eq!(t.bpm_at(4), 62.0);
    /// assert_eq!(t.bpm_at(500), 100.0);
    /// ```
    pub fn bpm_at(&self, bar: u64) -> f64 {
        let steps = (bar / u64::from(self.every_bars.max(1))) as f64;
        let bpm = self.start + self.step * steps;
        if self.step >= 0.0 {
            bpm.min(self.end)
        } else {
            bpm.max(self.end)
        }
    }
}

/// Plays `on_bars` bars, then stays silent for `off_bars` bars, and repeats.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GapTrainer {
    /// Bars with sound.
    pub on_bars: u32,
    /// Silent bars after them.
    pub off_bars: u32,
}

impl GapTrainer {
    /// Whether bar `bar` (from 0) has sound.
    ///
    /// ```
    /// let g = mm_clock::GapTrainer { on_bars: 2, off_bars: 1 };
    /// assert!(g.sounds(1) && !g.sounds(2) && g.sounds(3));
    /// ```
    pub fn sounds(&self, bar: u64) -> bool {
        let cycle = u64::from(self.on_bars) + u64::from(self.off_bars);
        cycle == 0 || bar % cycle < u64::from(self.on_bars)
    }
}

/// Everything the metronome needs to play. `Copy`, so it can be sent to
/// the audio thread without allocating.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Setup {
    /// Beats per minute (ignored while the speed trainer runs).
    pub bpm: f64,
    /// Beats in a bar and their groups.
    pub meter: Meter,
    /// How each beat is split.
    pub sub: Subdivision,
    /// Level of each beat in the bar.
    pub accents: [Level; MAX_BEATS as usize],
    /// Loudness of the subdivisions, 0.0 to 1.0.
    pub sub_volume: f32,
    /// Optional speed trainer.
    pub speed: Option<SpeedTrainer>,
    /// Optional gap trainer.
    pub gap: Option<GapTrainer>,
}

impl Setup {
    /// A plain metronome: strong first beat of each group, weak other beats.
    ///
    /// ```
    /// use mm_clock::{Level, Meter, Setup};
    /// let s = Setup::new(90.0, Meter::grouped(&[2, 3]).unwrap());
    /// assert_eq!(&s.accents[..5], [Level::Strong, Level::Weak, Level::Strong, Level::Weak, Level::Weak]);
    /// ```
    pub fn new(bpm: f64, meter: Meter) -> Setup {
        let mut accents = [Level::Weak; MAX_BEATS as usize];
        for (pulse, level) in (0..).zip(accents.iter_mut()) {
            if meter.starts_group(pulse) {
                *level = Level::Strong;
            }
        }
        Setup {
            bpm,
            meter,
            sub: Subdivision::NONE,
            accents,
            sub_volume: 0.5,
            speed: None,
            gap: None,
        }
    }

    fn bpm_at(&self, bar: u64) -> f64 {
        self.speed.map_or(self.bpm, |s| s.bpm_at(bar))
    }
}

impl Default for Setup {
    fn default() -> Setup {
        Setup::new(120.0, Meter::simple(4))
    }
}

/// One tick of the metronome, on the absolute sample clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// Sample number where it starts.
    pub sample: u64,
    /// Bar, beat and subdivision.
    pub bar: u64,
    /// Beat inside the bar, from 0.
    pub pulse: u32,
    /// Subdivision; 0 is the beat itself.
    pub sub: u32,
    /// Bar, group, beat or subdivision.
    pub accent: Accent,
    /// Loudness 0.0..=1.0; 0.0 means show it but play nothing.
    pub gain: f32,
}

/// A running metronome. Ask [`Metronome::peek`] for the next hit and
/// [`Metronome::advance`] once it has been played.
///
/// ```
/// use mm_clock::{Metronome, Setup};
/// let mut m = Metronome::new(48_000, Setup::default(), 1_000);
/// assert_eq!(m.advance().sample, 1_000);
/// assert_eq!(m.peek().sample, 25_000);
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Metronome {
    rate: u32,
    setup: Setup,
    clock: Clock,
    origin: u64,
    next: Hit,
}

impl Metronome {
    /// Start at absolute sample `origin`.
    pub fn new(rate: u32, setup: Setup, origin: u64) -> Metronome {
        let mut clock = Clock::new(rate, setup.bpm_at(0), setup.meter, setup.sub);
        let next = Self::hit(&setup, &mut clock, origin);
        Metronome {
            rate,
            setup,
            clock,
            origin,
            next,
        }
    }

    /// The next hit to play.
    pub fn peek(&self) -> &Hit {
        &self.next
    }

    /// Return the next hit and move on to the one after.
    pub fn advance(&mut self) -> Hit {
        let next = Self::hit(&self.setup, &mut self.clock, self.origin);
        std::mem::replace(&mut self.next, next)
    }

    /// Change the setup while playing. A new tempo starts on the next beat;
    /// a new meter or subdivision restarts the bar at the next hit, so the
    /// beat never jumps.
    ///
    /// ```
    /// use mm_clock::{Metronome, Setup};
    /// let mut m = Metronome::new(48_000, Setup::default(), 0);
    /// m.advance();
    /// m.change(Setup { bpm: 60.0, ..Setup::default() });
    /// assert_eq!(m.advance().sample, 24_000); // this beat now lasts 1 s
    /// assert_eq!(m.peek().sample, 72_000);
    /// ```
    pub fn change(&mut self, setup: Setup) {
        let same_grid = setup.meter == self.setup.meter && setup.sub == self.setup.sub;
        self.setup = setup;
        if same_grid && setup.speed.is_none() {
            // The waiting hit is already taken from the clock: if it is a
            // beat, the new tempo starts right after it.
            if self.next.sub == 0 {
                self.clock.set_tempo_from_last_beat(setup.bpm);
            } else {
                self.clock.set_tempo(setup.bpm);
            }
            let tick = Tick {
                sample: self.next.sample - self.origin,
                bar: self.next.bar,
                pulse: self.next.pulse,
                sub: self.next.sub,
                accent: self.next.accent,
            };
            self.next.gain = gain(&self.setup, &tick);
        } else {
            *self = Metronome::new(self.rate, setup, self.next.sample);
        }
    }

    fn hit(setup: &Setup, clock: &mut Clock, origin: u64) -> Hit {
        let beats = setup.meter.beats();
        // `Clock` never ends; the fallback is never used.
        let tick = clock.next().unwrap_or(Tick {
            sample: 0,
            bar: 0,
            pulse: 0,
            sub: 0,
            accent: Accent::Bar,
        });
        if setup.speed.is_some() && tick.sub == 0 && tick.pulse + 1 == beats {
            // Takes effect on the next beat: the first beat of the next bar.
            clock.set_tempo(
                setup
                    .bpm_at(tick.bar + 1)
                    .clamp(TEMPO_RANGE.0, TEMPO_RANGE.1),
            );
        }
        Hit {
            sample: origin + tick.sample,
            bar: tick.bar,
            pulse: tick.pulse,
            sub: tick.sub,
            accent: tick.accent,
            gain: gain(setup, &tick),
        }
    }
}

fn gain(setup: &Setup, tick: &Tick) -> f32 {
    if !setup.gap.is_none_or(|g| g.sounds(tick.bar)) {
        return 0.0;
    }
    if tick.sub > 0 {
        return setup.sub_volume.clamp(0.0, 1.0);
    }
    setup
        .accents
        .get(tick.pulse as usize)
        .map_or(0.0, |l| l.gain())
}
