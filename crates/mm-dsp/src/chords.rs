//! Chord names (T3.6): which chord sounds on each beat.
//!
//! Each beat becomes a list of 12 numbers, how loud every note name is (its
//! "chroma"). That is compared with every chord, and a chord stays until
//! another one is clearly better.

use mm_theory::{ChordQuality, Pitch, Step};
use realfft::RealFftPlanner;

/// The kinds of chord looked for.
const KINDS: [ChordQuality; 6] = [
    ChordQuality::Major,
    ChordQuality::Minor,
    ChordQuality::Dominant7,
    ChordQuality::Major7,
    ChordQuality::Minor7,
    ChordQuality::Diminished,
];
/// Lowest and highest pitch that counts, as MIDI numbers (E2 to C7).
const PITCHES: (f64, f64) = (39.5, 96.5);
/// Notes up to here (MIDI, about C3) also count as the bass.
const BASS: f64 = 50.5;
/// Each overtone is this much softer than the one before.
const OVERTONE: f64 = 0.6;
/// Bonus when the lowest notes are the chord's root.
const ROOT_BONUS: f64 = 0.12;
/// Four-note chords must be this much better than three-note ones.
const FOUR_NOTES: f64 = 0.02;
/// A new chord must gain this much, in beats of perfect fit.
const CHANGE: f64 = 0.25;
/// The same at the start of a bar, where most chords change.
const CHANGE_ON_BAR: f64 = 0.08;
/// A chord must be at least this alike, or there is none.
const ALIKE: f64 = 0.45;
/// Beats softer than this share of the loudest one are silence.
const QUIET: f64 = 0.03;

/// A chord: its root (0 = C ... 11 = B) and its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeardChord {
    /// Semitones above C, 0 to 11.
    pub root: u8,
    /// Major, minor and so on.
    pub quality: ChordQuality,
}

impl HeardChord {
    /// Semitones of the chord's notes above its root, lowest first.
    ///
    /// ```
    /// use mm_dsp::HeardChord;
    /// use mm_theory::ChordQuality;
    /// let am = HeardChord { root: 9, quality: ChordQuality::Minor };
    /// assert_eq!(am.steps(), [0, 3, 7]);
    /// ```
    pub fn steps(self) -> Vec<u8> {
        let notes = Pitch::new(Step::C, 0, 4).and_then(|c| self.quality.notes(c));
        let up = |p: Pitch| u8::try_from(p.midi() - 60).ok();
        notes
            .unwrap_or_default()
            .into_iter()
            .filter_map(up)
            .collect()
    }
}

/// The chord on each beat (`None` where there is no clear chord). `beats` are
/// the starts of the beats in seconds, see [`crate::beat_times`]; the last
/// beat goes on to the end. `bar` is beats in a bar: chords change there most.
///
/// ```
/// use mm_dsp::{HeardChord, heard_chords};
/// use mm_theory::{ChordQuality, midi_to_hz};
/// let a_minor = [57, 60, 64].map(midi_to_hz);
/// let sound: Vec<f32> = (0..44_100)
///     .map(|i| {
///         let t = f64::from(i) / 44_100.0;
///         a_minor.iter().map(|hz| (hz * t * std::f64::consts::TAU).sin() * 0.2).sum::<f64>() as f32
///     })
///     .collect();
/// let found = heard_chords(&sound, 44_100, &[0.0, 0.5], 4);
/// let am = HeardChord { root: 9, quality: ChordQuality::Minor };
/// assert_eq!(found, [Some(am), Some(am)]);
/// ```
pub fn heard_chords(
    samples: &[f32],
    rate: u32,
    beats: &[f64],
    bar: usize,
) -> Vec<Option<HeardChord>> {
    let end = samples.len() as f64 / f64::from(rate);
    let ends = beats.iter().skip(1).copied().chain([end]);
    let peaks: Vec<Vec<(f64, f64)>> = beats
        .iter()
        .zip(ends)
        .map(|(from, to)| beat_peaks(samples, rate, *from, to))
        .collect();
    let tuning = tuning(peaks.iter().flatten());
    let heard: Vec<Chroma> = peaks.iter().map(|p| chroma(p, tuning)).collect();
    let loudest = heard.iter().map(|c| c.loud).fold(0.0, f64::max);
    let chords = templates();
    // One column a beat: how well each chord fits; the last row is "none".
    let fits: Vec<Vec<f64>> = heard
        .iter()
        .map(|c| {
            let silent = c.loud <= loudest * QUIET;
            let fit = |t: &Template| if silent { 0.0 } else { t.fit(c) };
            chords.iter().map(fit).chain([ALIKE]).collect()
        })
        .collect();
    smooth(&fits, bar.max(1))
        .into_iter()
        .map(|i| chords.get(i).map(|t| t.chord))
        .collect()
}

/// Loud tones of one beat: (pitch as a MIDI number with cents, loudness).
fn beat_peaks(samples: &[f32], rate: u32, from: f64, to: f64) -> Vec<(f64, f64)> {
    let place = |t: f64| ((t * f64::from(rate)) as usize).min(samples.len());
    let beat = &samples[place(from)..place(to)];
    // About a third of a second tells low neighbours apart.
    let size = (f64::from(rate) * 0.35) as usize;
    let size = size.next_power_of_two();
    let window = beat.len().min(size);
    if window < 64 {
        return Vec::new();
    }
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(size);
    let (mut input, mut out) = (fft.make_input_vec(), fft.make_output_vec());
    let mut power = vec![0.0_f64; out.len()];
    for start in (0..=beat.len() - window).step_by((window / 2).max(1)) {
        input.fill(0.0);
        for (i, (x, s)) in input.iter_mut().zip(&beat[start..][..window]).enumerate() {
            *x = s * crate::hann(i, window);
        }
        if fft.process(&mut input, &mut out).is_err() {
            break; // cannot happen: the buffers come from the plan
        }
        for (p, o) in power.iter_mut().zip(&out) {
            *p += f64::from(o.norm_sqr());
        }
    }
    let hz = f64::from(rate) / size as f64;
    let mut peaks = Vec::new();
    for (i, w) in power.windows(3).enumerate() {
        let [a, b, c] = [w[0], w[1], w[2]].map(|p| p.max(1e-12).ln());
        if b <= a || b < c {
            continue;
        }
        // The top of the curve through the three points.
        let shift = 0.5 * (a - c) / (a - 2.0 * b + c);
        let pitch = 69.0 + 12.0 * (((i + 1) as f64 + shift) * hz / 440.0).log2();
        if (PITCHES.0..PITCHES.1).contains(&pitch) {
            peaks.push((pitch, w[1].sqrt()));
        }
    }
    let top = peaks.iter().map(|p| p.1).fold(0.0, f64::max);
    peaks.retain(|p| p.1 > top * 0.03);
    peaks
}

/// How far the instrument is from A = 440 Hz, in semitones (-0.5 to 0.5).
fn tuning<'a>(peaks: impl Iterator<Item = &'a (f64, f64)>) -> f64 {
    let (x, y) = peaks.fold((0.0, 0.0), |(x, y), (pitch, loud)| {
        let turn = pitch * std::f64::consts::TAU;
        (x + loud * turn.cos(), y + loud * turn.sin())
    });
    y.atan2(x) / std::f64::consts::TAU
}

/// How loud each note name is, over all pitches and in the bass.
#[derive(Default)]
struct Chroma {
    all: [f64; 12],
    bass: [f64; 12],
    loud: f64,
}

fn chroma(peaks: &[(f64, f64)], tuning: f64) -> Chroma {
    let mut c = Chroma::default();
    for (pitch, loud) in peaks {
        let name = (pitch - tuning).round().rem_euclid(12.0) as usize % 12;
        // The root evens out loud and soft strings.
        c.all[name] += loud.sqrt();
        if *pitch < BASS {
            c.bass[name] += loud.sqrt();
        }
        c.loud += loud;
    }
    level(&mut c.all);
    unit(&mut c.bass);
    c
}

/// Make the list's length 1, so that only its shape counts.
fn unit(x: &mut [f64; 12]) {
    let length = x.iter().map(|v| v * v).sum::<f64>().sqrt();
    if length > 0.0 {
        x.iter_mut().for_each(|v| *v /= length);
    }
}

/// Like [`unit`], but notes softer than the average count against a chord.
fn level(x: &mut [f64; 12]) {
    let mean = x.iter().sum::<f64>() / 12.0;
    x.iter_mut().for_each(|v| *v -= mean);
    unit(x);
}

/// What a chord's chroma looks like, with overtones.
struct Template {
    chord: HeardChord,
    shape: [f64; 12],
    four: bool,
}

impl Template {
    fn fit(&self, c: &Chroma) -> f64 {
        let alike: f64 = self.shape.iter().zip(&c.all).map(|(a, b)| a * b).sum();
        let extra = if self.four { FOUR_NOTES } else { 0.0 };
        alike + ROOT_BONUS * c.bass[usize::from(self.chord.root)] - extra
    }
}

fn templates() -> Vec<Template> {
    let mut all = Vec::new();
    for quality in KINDS {
        for root in 0..12 {
            let chord = HeardChord { root, quality };
            let steps = chord.steps();
            let mut shape = [0.0; 12];
            for step in &steps {
                // Overtones 1 to 6 are these semitones above the note.
                for (n, up) in [0, 12, 19, 24, 28, 31].iter().enumerate() {
                    let name = usize::from(root + step + up) % 12;
                    shape[name] += OVERTONE.powi(n as i32);
                }
            }
            level(&mut shape);
            all.push(Template {
                chord,
                shape,
                four: steps.len() > 3,
            });
        }
    }
    all
}

/// The best row for every column, when changing the row has a price.
fn smooth(fits: &[Vec<f64>], bar: usize) -> Vec<usize> {
    let best = |v: &[f64]| {
        let top = v.iter().copied().enumerate();
        top.max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, 0.0))
    };
    let mut total: Vec<f64> = Vec::new();
    let mut from: Vec<Vec<usize>> = Vec::new();
    for (beat, fit) in fits.iter().enumerate() {
        let (top, value) = best(&total);
        let price = if beat.is_multiple_of(bar) {
            CHANGE_ON_BAR
        } else {
            CHANGE
        };
        let mut back = Vec::with_capacity(fit.len());
        total = fit
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let stay = total.get(i).copied().unwrap_or(0.0);
                let change = value - price;
                back.push(if stay >= change { i } else { top });
                f + stay.max(change)
            })
            .collect();
        from.push(back);
    }
    let mut at = best(&total).0;
    let mut path: Vec<usize> = Vec::with_capacity(fits.len());
    for back in from.iter().rev() {
        path.push(at);
        at = back.get(at).copied().unwrap_or(at);
    }
    path.reverse();
    path
}
