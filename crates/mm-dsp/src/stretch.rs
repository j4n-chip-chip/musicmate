//! Playing sound slower or faster at the same pitch: a phase vocoder.
//!
//! Short overlapping pieces are taken from the sound at one distance and put
//! down at another. Each piece is turned so that its waves join the last
//! piece; the parts around one tone turn together (Laroche and Dolson 1999,
//! Puckette 1995), which keeps the sound clear.
// shortcut: attacks (drums, piano) get a little soft below 50% speed; start pieces fresh at strikes if owners hear it.

use std::sync::Arc;

use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

/// Pieces that overlap at any moment.
const OVERLAP: usize = 4;

/// Reads a recording and gives it stretched, `hop` samples at a time.
/// Everything is made in `new`; making sound does not allocate.
#[derive(Clone)]
pub(crate) struct Stretch {
    sound: Arc<Vec<i16>>,
    size: usize,
    window: Vec<f32>,
    forward: Arc<dyn RealToComplex<f32>>,
    back: Arc<dyn ComplexToReal<f32>>,
    scratch: Vec<Complex<f32>>,
    piece: Vec<f32>,
    now: Vec<Complex<f32>>,
    before: Vec<Complex<f32>>,
    /// The last piece as it was put down.
    last: Vec<Complex<f32>>,
    fresh: bool,
    loud: Vec<f32>,
    out: Vec<f32>,
    /// Middle of the next piece in the recording.
    at: f64,
    /// Distance between pieces in the recording.
    step: f64,
    /// Parts of the sound from here on are left out.
    top: usize,
}

impl Stretch {
    pub(crate) fn new(sound: Arc<Vec<i16>>, rate: u32) -> Stretch {
        let size = ((f64::from(rate) * 0.08) as usize).max(64);
        let size = size.next_power_of_two();
        let mut planner = RealFftPlanner::<f32>::new();
        let forward = planner.plan_fft_forward(size);
        let back = planner.plan_fft_inverse(size);
        let scratch = forward.get_scratch_len().max(back.get_scratch_len());
        let bins = size / 2 + 1;
        let empty = vec![Complex::default(); bins];
        Stretch {
            sound,
            size,
            window: (0..size).map(|i| crate::hann(i, size)).collect(),
            forward,
            back,
            scratch: vec![Complex::default(); scratch],
            piece: vec![0.0; size],
            now: empty.clone(),
            before: empty.clone(),
            last: empty,
            fresh: true,
            loud: vec![0.0; bins],
            out: vec![0.0; size],
            at: 0.0,
            step: (size / OVERLAP) as f64,
            top: bins,
        }
    }

    /// Samples in one block.
    pub(crate) fn hop(&self) -> usize {
        self.size / OVERLAP
    }

    /// Start again at sample `from` of the recording. Each output sample goes
    /// `speed` samples on. Tones above `highest` (a share of the highest
    /// possible, 0 to 1) are left out.
    pub(crate) fn start(&mut self, from: f64, speed: f64, highest: f64) {
        self.step = self.hop() as f64 * speed;
        self.top = ((self.size / 2) as f64 * highest.clamp(0.0, 1.0)) as usize + 1;
        self.at = from - self.step;
        self.fresh = true;
        self.out.fill(0.0);
        // The pieces before the first block that reach into it.
        for _ in 0..OVERLAP - 1 {
            self.add_piece();
        }
    }

    /// The next [`Stretch::hop`] samples.
    pub(crate) fn block(&mut self, to: &mut [f32]) {
        self.add_piece();
        let hop = self.hop();
        for (t, o) in to.iter_mut().zip(&self.out[..hop]) {
            *t = *o;
        }
    }

    /// Put the next piece down, half a piece ahead of the finished samples.
    fn add_piece(&mut self) {
        let hop = self.hop();
        self.out.copy_within(hop.., 0);
        self.out[self.size - hop..].fill(0.0);

        read(&self.sound, self.at, &self.window, &mut self.piece);
        // The errors below cannot happen: the buffers have the plan's sizes.
        let _ =
            self.forward
                .process_with_scratch(&mut self.piece, &mut self.now, &mut self.scratch);
        if self.fresh {
            self.fresh = false;
            self.last.copy_from_slice(&self.now);
        } else {
            let earlier = self.at - hop as f64;
            read(&self.sound, earlier, &self.window, &mut self.piece);
            let _ = self.forward.process_with_scratch(
                &mut self.piece,
                &mut self.before,
                &mut self.scratch,
            );
            self.join();
        }
        self.now.copy_from_slice(&self.last);
        let bins = self.now.len();
        self.now[self.top.min(bins)..].fill(Complex::default());
        // A real signal has no imaginary part at the two ends.
        for end in [0, bins - 1] {
            self.now[end].im = 0.0;
        }
        let _ = self
            .back
            .process_with_scratch(&mut self.now, &mut self.piece, &mut self.scratch);
        // Two windows, overlapping four times, add up to 1.5.
        let scale = 1.0 / (1.5 * self.size as f32);
        for ((o, p), w) in self.out.iter_mut().zip(&self.piece).zip(&self.window) {
            *o += p * w * scale;
        }
        self.at += self.step;
    }

    /// Turn the piece in `now` so it goes on from `last`; result in `last`.
    fn join(&mut self) {
        for (l, x) in self.loud.iter_mut().zip(&self.now) {
            *l = x.norm_sqr();
        }
        let bins = self.loud.len();
        let is_peak = |loud: &[f32], i: usize| {
            let near = &loud[i.saturating_sub(2)..(i + 3).min(loud.len())];
            near.iter().all(|x| *x <= loud[i])
        };
        let next_peak = |loud: &[f32], from: usize| (from..bins).find(|i| is_peak(loud, *i));
        let mut start = 0;
        let mut peak = next_peak(&self.loud, 0);
        while let Some(p) = peak {
            let after = next_peak(&self.loud, p + 1);
            // Each part of the sound turns with the tone it is nearest to.
            let end = after.map_or(bins, |a| (p + a) / 2 + 1);
            let turn = self.last[p] * self.before[p].conj();
            let size = turn.norm();
            let turn = if size > f32::MIN_POSITIVE {
                turn / size
            } else {
                Complex::new(1.0, 0.0)
            };
            for (l, x) in self.last[start..end].iter_mut().zip(&self.now[start..end]) {
                *l = x * turn;
            }
            start = end;
            peak = after;
        }
    }
}

/// The piece of the recording with its middle at `middle`, through a window.
fn read(sound: &[i16], middle: f64, window: &[f32], piece: &mut [f32]) {
    let from = middle.round() as i64 - (window.len() / 2) as i64;
    for ((p, w), i) in piece.iter_mut().zip(window).zip(from..) {
        let sample = usize::try_from(i).ok().and_then(|i| sound.get(i));
        *p = sample.map_or(0.0, |s| f32::from(*s) / 32_768.0) * w;
    }
}
