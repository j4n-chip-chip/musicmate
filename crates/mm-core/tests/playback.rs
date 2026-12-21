//! T2.5: playing options (start bar, count-in, mute, loop) on fixtures.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mm_core::playback::{PlayOptions, lay_out, prepare};

const RATE: u32 = 48_000;

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../fixtures/musicxml/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

/// First sample that is not silent.
fn first_sound(player: &mut mm_core::Player, max: u64) -> Option<u64> {
    (0..max).find(|_| player.next_sample() != 0.0)
}

#[test]
fn count_in_delays_the_music_by_whole_beats() {
    let (p, _) = lay_out(&fixture("repeats.musicxml"), 1.0).unwrap();
    let options = PlayOptions {
        count_in: 4,
        ..Default::default()
    };
    let (_, timeline) = prepare(&p, &options, RATE);
    assert_eq!(timeline.bar_samples[0], 4 * 24_000); // 4 quarters at 120
    assert_eq!(timeline.bar_at(1_000), None);
    assert_eq!(timeline.bar_at(96_000), Some(0));
    assert_eq!(timeline.end, Some(96_000 + 5 * 96_000));
}

#[test]
fn start_bar_skips_earlier_notes() {
    let (p, _) = lay_out(&fixture("repeats.musicxml"), 1.0).unwrap();
    let options = PlayOptions {
        from_bar: 3,
        ..Default::default()
    };
    let (mut player, timeline) = prepare(&p, &options, RATE);
    assert_eq!(timeline.bar_samples[3], 0);
    assert_eq!(timeline.bar_at(0), Some(3));
    assert_eq!(first_sound(&mut player, 10), Some(1)); // starts at once
}

#[test]
fn muted_part_is_silent() {
    let (p, names) = lay_out(&fixture("repeats.musicxml"), 1.0).unwrap();
    assert_eq!(names, ["Violin"]);
    let options = PlayOptions {
        muted: vec![0],
        ..Default::default()
    };
    let (mut player, _) = prepare(&p, &options, RATE);
    assert_eq!(first_sound(&mut player, u64::from(RATE)), None);
}

#[test]
fn loop_repeats_the_chosen_bars() {
    let (p, _) = lay_out(&fixture("repeats.musicxml"), 2.0).unwrap();
    let options = PlayOptions {
        loop_bars: Some((1, 1)),
        from_bar: 1,
        ..Default::default()
    };
    let (mut player, timeline) = prepare(&p, &options, RATE);
    let bar = timeline.bar_samples[2] - timeline.bar_samples[1];
    assert_eq!(bar, 48_000); // a whole note at double speed
    let out: Vec<f32> = (0..3 * bar).map(|_| player.next_sample()).collect();
    let n = usize::try_from(bar).unwrap();
    // Equal once the last note of the pass before has faded (30 ms).
    assert_eq!(out[n + 2000..2 * n], out[2000..n]);
    assert_eq!(timeline.bar_at(player.position()), Some(1));
}
