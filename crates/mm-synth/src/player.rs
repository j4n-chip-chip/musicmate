//! Score player (T2.5): plays timed notes with a pool of voices, with a
//! sample-exact loop and jump-to-position. Everything is made in `new`,
//! so playing does not allocate and is safe on the audio thread.

use crate::{Timbre, Voice};

/// Loudness of one note; low so full chords don't clip.
const NOTE_LEVEL: f32 = 0.2;

/// One note to play, in samples from the start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    /// MIDI key (60 = middle C).
    pub key: u8,
    /// First sample.
    pub start: u64,
    /// Sample where it lets go.
    pub end: u64,
}

#[derive(Debug, Clone)]
struct Slot {
    voice: Voice,
    end: Option<u64>,
}

/// Plays a list of [`Event`]s.
///
/// ```
/// use mm_synth::{Event, Player, Timbre};
/// let notes = vec![Event { key: 69, start: 0, end: 480 }];
/// let mut p = Player::new(48_000.0, notes, Timbre::Sine, 8);
/// let out: Vec<f32> = (0..960).map(|_| p.next_sample()).collect();
/// assert!(out.iter().any(|s| s.abs() > 0.01));
/// assert_eq!(p.position(), 960);
/// ```
#[derive(Debug, Clone)]
pub struct Player {
    events: Vec<Event>,
    slots: Vec<Slot>,
    timbre: Timbre,
    pos: u64,
    next: usize,
    looping: Option<(u64, u64)>,
}

impl Player {
    /// A player at `rate` samples per second for `events` (any order),
    /// with up to `voices` notes sounding at once.
    pub fn new(rate: f64, mut events: Vec<Event>, timbre: Timbre, voices: usize) -> Player {
        events.sort_by_key(|e| e.start);
        let slots = (0..voices.max(1))
            .map(|_| Slot {
                voice: Voice::new(rate),
                end: None,
            })
            .collect();
        Player {
            events,
            slots,
            timbre,
            pos: 0,
            next: 0,
            looping: None,
        }
    }

    /// Repeat samples `start..end` for ever (`None` stops looping).
    pub fn set_loop(&mut self, range: Option<(u64, u64)>) {
        self.looping = range.filter(|(a, b)| a < b);
    }

    /// Jump to sample `pos`: sounding notes fade out, notes from there on play.
    pub fn seek(&mut self, pos: u64) {
        for slot in &mut self.slots {
            slot.voice.stop();
            slot.end = None;
        }
        self.pos = pos;
        self.next = self.events.partition_point(|e| e.start < pos);
    }

    /// The next sample to be played: the cursor for the score view.
    pub fn position(&self) -> u64 {
        self.pos
    }

    /// Whether every note has been played and has faded out.
    pub fn is_done(&self) -> bool {
        self.looping.is_none()
            && self.next >= self.events.len()
            && self.slots.iter().all(|s| !s.voice.is_playing())
    }

    /// The next sample.
    pub fn next_sample(&mut self) -> f32 {
        let pos = self.pos;
        for slot in &mut self.slots {
            if slot.end.is_some_and(|e| e <= pos) {
                slot.voice.stop();
                slot.end = None;
            }
        }
        while let Some(e) = self
            .events
            .get(self.next)
            .copied()
            .filter(|e| e.start <= pos)
        {
            self.next += 1;
            // A free voice, or else the one that would stop soonest.
            let free = self.slots.iter().position(|s| !s.voice.is_playing());
            let k = free.unwrap_or_else(|| {
                (0..self.slots.len())
                    .min_by_key(|&k| self.slots[k].end.unwrap_or(0))
                    .unwrap_or(0)
            });
            if let Some(slot) = self.slots.get_mut(k) {
                let hz = 440.0 * 2f64.powf((f64::from(e.key) - 69.0) / 12.0);
                slot.voice.play(hz, self.timbre, NOTE_LEVEL);
                slot.end = Some(e.end);
            }
        }
        let out = self.slots.iter_mut().map(|s| s.voice.next_sample()).sum();
        self.pos += 1;
        if let Some((start, end)) = self.looping
            && self.pos >= end
        {
            self.seek(start);
        }
        out
    }
}
