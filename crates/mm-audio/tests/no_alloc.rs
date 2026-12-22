//! T1.4: the audio callbacks never allocate. A counting allocator watches
//! every allocation made on this test's thread while the callbacks run the
//! way cpal would call them: thousands of small buffers in a row.
#![allow(clippy::unwrap_used)] // test code: failing loudly is the point (AGENTS.md rule 9)

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use mm_audio::{Command, MicSamples, Mixer, capture_input, render_output};
use mm_clock::{Meter, Setup, Subdivision};
use mm_synth::Sound;

struct Counting;

thread_local! {
    static ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
}

// SAFETY: forwards every call unchanged to the system allocator.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.with(|n| n.set(n.get() + 1));
        // SAFETY: same contract as our caller's.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: same contract as our caller's.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.with(|n| n.set(n.get() + 1));
        // SAFETY: same contract as our caller's.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn allocations() -> u64 {
    ALLOCATIONS.with(Cell::get)
}

#[test]
fn callbacks_do_not_allocate() {
    // Everything the callbacks use is made before they start, as in the engine.
    let mut mixer = Mixer::new(48_000);
    let (mut commands, mut receiver) = rtrb::RingBuffer::new(64);
    let (mut hit_sender, mut hits) = rtrb::RingBuffer::new(256);
    let (mut producer, mut mic) = MicSamples::queue(48_000, 48_000);
    let mut out_f32 = vec![0.0_f32; 512];
    let mut out_i16 = vec![0_i16; 512];
    let in_f32 = vec![0.25_f32; 512];
    let in_i16 = vec![8_000_i16; 512];
    let mut drained = Vec::with_capacity(48_000);

    // The counter does see allocations.
    let start = allocations();
    drop(std::hint::black_box(vec![1_u8; 16]));
    assert!(allocations() > start);

    let sound = std::sync::Arc::new((0..48_000).map(|i| (i % 100 * 90) as i16).collect());
    let mut track = mm_dsp::Track::new(sound, 44_100, 48_000);
    track.set_loop(Some((5_000, 20_000)));
    commands
        .push(Command::Track(Some(Box::new(track))))
        .unwrap();

    let before = allocations();
    for i in 0..2_000 {
        // The app changes the sound now and then.
        if i % 100 == 0 {
            commands.push(Command::Tone(Some(440.0))).unwrap();
            let speed = 0.25 + f64::from(i % 700) / 600.0;
            commands
                .push(Command::TrackChange(speed, i % 25 - 12))
                .unwrap();
            commands.push(Command::TrackSeek(9_000)).unwrap();
            commands
                .push(Command::Drone((i % 200 == 0).then_some((
                    220.0,
                    mm_synth::Timbre::Cello,
                    0.8,
                ))))
                .unwrap();
            // A fast metronome with subdivisions, changed while it plays.
            let mut setup = Setup::new(300.0 + f64::from(i % 7), Meter::grouped(&[3, 2]).unwrap());
            setup.sub = Subdivision::even(4);
            commands
                .push(Command::Metronome(Some((setup, Sound::Cowbell))))
                .unwrap();
        }
        render_output(&mut mixer, &mut receiver, &mut hit_sender, &mut out_f32, 2);
        render_output(&mut mixer, &mut receiver, &mut hit_sender, &mut out_i16, 1);
        while hits.pop().is_ok() {}
        capture_input(&in_f32, 2, &mut producer);
        capture_input(&in_i16, 1, &mut producer);
        // The analysis thread empties the queue into its own buffer.
        if i % 50 == 0 {
            drained.clear();
            mic.read_into(&mut drained);
        }
    }
    let during = allocations() - before;
    assert_eq!(during, 0, "callbacks allocated {during} times");
    assert!(out_f32.iter().any(|s| *s != 0.0), "the mixer made sound");
}
