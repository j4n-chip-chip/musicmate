//! T0.4 speed check: one window must take < 0.5 ms on a desktop.
//! Run: cargo bench -p mm-dsp
#![allow(clippy::expect_used, clippy::panic)] // test code: failing loudly is the point (AGENTS.md rule 9)

use criterion::{Criterion, criterion_group, criterion_main};
use mm_dsp::PitchDetector;

fn bench(c: &mut Criterion) {
    // Double bass range: the biggest (slowest) window we use.
    let mut det = PitchDetector::new(48_000, 37.0, 4_500.0).expect("detector");
    let frame = mm_test_support::saw(110.0, 48_000, 0.2, 0.5, 20);
    let frame = &frame[..det.input_len()];
    c.bench_function("yin double bass window", |b| {
        b.iter(|| det.yin(std::hint::black_box(frame)))
    });
    c.bench_function("mpm double bass window", |b| {
        b.iter(|| det.mpm(std::hint::black_box(frame)))
    });
}

criterion_group!(benches, bench);
criterion_main!(benches);
