# ADR-005: Pitch detection results and reference crates

- **Status:** accepted
- **Date:** 18 December 2026 (task T0.4)

## Decision

We use our own YIN and MPM in `mm-dsp` (`PitchDetector`), as the build plan says.
Both share one FFT correlation, and the window is two periods of the lowest note.

## Results (all automatic tests, 48 kHz)

| Check (every tuning note in `content/instruments.toml`) | Needed | Result |
|---|---|---|
| Pure tone | ±1 cent | pass (YIN and MPM) |
| Saw tone with overtones | ±2 cents | pass |
| Saw + noise 20 dB below the note | ±5 cents | pass |
| Double bass E1 (41.2 Hz) with a strong 2nd harmonic | no octave error | pass |
| Window for E1 / piano A0 | ≥ 50 / ≥ 70 ms | 73 / 110 ms (at 37 / 24 Hz lowest) |
| Speed, one double-bass window (desktop, `cargo bench -p mm-dsp`) | < 0.5 ms | about 0.026 ms (YIN and MPM) |

## Reference crates (plan said: match within 1 cent)

Error in cents on pure tones (positive = reads sharp):

| Tone (Hz) | Our YIN | Our MPM | `pitch-detection` 0.3.0 (McLeod) |
|---|---|---|---|
| 55 | -0.000 | -0.001 | +10.56 |
| 110 | -0.000 | -0.000 | +2.25 |
| 220 | -0.002 | -0.003 | +2.42 |
| 440 | -0.001 | -0.002 | +0.08 |
| 880 | -0.006 | -0.008 | +0.15 |

- **`pitch-detection` 0.3.0 is itself up to 10 cents off**, so "within 1 cent of it" cannot hold.
  The test now checks we are **at least as accurate** as it is. It also only works when
  size + padding is a power of two (its FFT scratch is too small with today's `rustfft`).
- **`pyin` 1.2.0 agrees within 1 cent** (checked at 55 and 440 Hz). It is very slow (seconds per call)
  and panics inside when its search range is wide, so the test uses a narrow range.

## Consequences

- Neither reference crate is fit for the app; they stay test-only (dev-dependencies).
- Tuning notes in `content/instruments.toml` still need the owner's check (Part G, question 2).
- The MPM peak list allocates once per call. That's fine for now, but it must become a reused buffer before live use in the tuner (marked `shortcut:` in the code).
- `pyin` pulls in an old `zip` 0.5 with 5 security advisories. It's test-only and we never extract zip
  files, so `deny.toml` ignores those 5 IDs with that reason. Removing `pyin` removes the problem.
