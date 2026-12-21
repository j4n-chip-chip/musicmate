//! Score playback settings (T2.5): turn a laid-out score into player
//! notes with speed, start bar, bar loop, count-in and muted parts.

use mm_audio::{Event, Player};
use mm_score::{Playback, Score};
use mm_synth::Timbre;

/// Key and length (seconds) of a count-in beep.
const COUNT_IN_KEY: u8 = 84;
const BEEP_SECONDS: f64 = 0.08;
/// Notes that can sound at once.
const VOICES: usize = 32;

/// How to play a score.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayOptions {
    /// 1.0 = as written, 0.5 = half speed.
    pub speed: f64,
    /// First bar to play, as an index into [`Playback::bars`].
    pub from_bar: usize,
    /// Loop these played bars (first and last, inclusive), if set.
    pub loop_bars: Option<(usize, usize)>,
    /// Count-in beats (quarter notes) before the music.
    pub count_in: u32,
    /// Parts (from 0) to leave out.
    pub muted: Vec<usize>,
}

impl Default for PlayOptions {
    fn default() -> Self {
        PlayOptions {
            speed: 1.0,
            from_bar: 0,
            loop_bars: None,
            count_in: 0,
            muted: Vec::new(),
        }
    }
}

/// Where a prepared score's bars fall in the player's samples.
#[derive(Debug, Clone, PartialEq)]
pub struct Timeline {
    /// First sample of each played bar (same order as [`Playback::bars`]);
    /// bars before the start bar are 0.
    pub bar_samples: Vec<u64>,
    /// The start bar.
    pub from_bar: usize,
    /// Sample where the music ends (`None` when it loops for ever).
    pub end: Option<u64>,
}

impl Timeline {
    /// The played bar at player sample `pos` (`None` during the count-in).
    ///
    /// ```
    /// let t = mm_core::playback::Timeline { bar_samples: vec![100, 200], from_bar: 0, end: None };
    /// assert_eq!((t.bar_at(50), t.bar_at(150), t.bar_at(999)), (None, Some(0), Some(1)));
    /// ```
    pub fn bar_at(&self, pos: u64) -> Option<usize> {
        let first = *self.bar_samples.get(self.from_bar)?;
        if pos < first {
            return None;
        }
        Some(
            self.bar_samples
                .partition_point(|&s| s <= pos)
                .saturating_sub(1)
                .max(self.from_bar),
        )
    }
}

fn samples(secs: f64, rate: u32) -> u64 {
    (secs * f64::from(rate)).round().max(0.0) as u64
}

/// Make the player for `playback` (from [`mm_score::playback`] at the
/// chosen speed) and where its bars fall.
///
/// ```
/// let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml/repeats.musicxml")).unwrap();
/// let p = mm_score::playback(&mm_score::Score::from_musicxml(&xml).unwrap(), 1.0);
/// let (mut player, timeline) = mm_core::playback::prepare(&p, &Default::default(), 48_000);
/// assert_eq!(timeline.bar_samples, [0, 96_000, 192_000, 288_000, 384_000]);
/// assert!((0..48_000).map(|_| player.next_sample()).any(|s| s != 0.0));
/// ```
pub fn prepare(playback: &Playback, options: &PlayOptions, rate: u32) -> (Player, Timeline) {
    let from = options.from_bar.min(playback.bars.len().saturating_sub(1));
    let start = playback.bars.get(from).map_or(0.0, |b| b.start);
    let offset = samples(f64::from(options.count_in) * playback.quarter, rate);
    let at = |secs: f64| offset + samples(secs - start, rate);
    let mut events: Vec<Event> = (0..options.count_in)
        .map(|k| {
            let s = samples(f64::from(k) * playback.quarter, rate);
            Event {
                key: COUNT_IN_KEY,
                start: s,
                end: s + samples(BEEP_SECONDS, rate),
            }
        })
        .collect();
    events.extend(
        playback
            .notes
            .iter()
            .filter(|n| n.bar >= from && !options.muted.contains(&n.part))
            .map(|n| Event {
                key: n.key,
                start: at(n.start),
                end: at(n.start + n.length),
            }),
    );
    let bar_samples: Vec<u64> = playback
        .bars
        .iter()
        .enumerate()
        .map(|(i, b)| if i < from { 0 } else { at(b.start) })
        .collect();
    let mut player = Player::new(f64::from(rate), events, Timbre::Organ, VOICES);
    if let Some((a, b)) = options.loop_bars {
        let (a, b) = (a.max(from), b.max(a.max(from)));
        let end = bar_samples
            .get(b + 1)
            .copied()
            .unwrap_or_else(|| at(playback.length));
        if let Some(&begin) = bar_samples.get(a) {
            player.set_loop(Some((begin, end)));
        }
    }
    let end = options.loop_bars.is_none().then(|| at(playback.length));
    (
        player,
        Timeline {
            bar_samples,
            from_bar: from,
            end,
        },
    )
}

/// Read and lay out a MusicXML text at `speed`.
///
/// ```
/// assert!(mm_core::playback::lay_out("not music", 1.0).is_err());
/// ```
pub fn lay_out(xml: &str, speed: f64) -> Result<(Playback, Vec<String>), mm_score::Error> {
    let score = Score::from_musicxml(xml)?;
    let names = score.parts.iter().map(|p| p.name.clone()).collect();
    Ok((mm_score::playback(&score, speed), names))
}
