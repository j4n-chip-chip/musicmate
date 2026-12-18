# MusicMate progress

Updated after every task (AGENTS.md rule 5).

| Task | Status | What was tested |
|---|---|---|
| T0.5 Score drawing | done (desktop); Android pending; iPhone blocked | 3 self-made MusicXML fixtures draw with the right note counts (`scripts/check-scores.cjs`, in CI). Desktop app screenshots in `docs/screens/`. Times in ADR-002. |
| T0.4 Pitch detection | done | Golden tests for every tuning note (pure ±1, overtones ±2, noise ±5 cents), no octave error at 41 Hz, window sizes, silence/noise, bad settings; reference crates; benchmark 0.026 ms. See ADR-005. |
| T0.3 Test sound generators | done | 10 unit tests: frequency by zero crossings (22.05/44.1/48 kHz, 41.2 Hz double bass E), loudness by RMS (sine, square, noise at -20 dB), saw peak with 1/5/20 overtones, vibrato average pitch, fades, silence; 8 doc tests. |
| T0.2 Dioxus + audio on phones | done (Android); iPhone pending | Unit tests for sine tone, RMS and meter. App builds for Android (APK in CI) and iOS simulator. Phone checks: see ADR-001-ui.md. |
| T0.1 Workspace and CI | done | `cargo xtask ci` passes locally. CI green on Windows, macOS, Linux; PR #1 (unwrap) fails clippy; PR #2 (fake key) fails gitleaks. |

## T0.1 notes

- 13 empty crates + `apps/app` + `apps/server` + `xtask`, each with one passing test.
- `apps/app` is a plain Rust program for now. Dioxus is added in T0.2.
- Not in CI yet (no code to run them on): app builds for web/Android/iOS (D3 step 9),
  nightly fuzzing and weekly mutation tests (D3 step 10). Add them in the task that first needs them.
- `docs/idea.md` is a placeholder: the owner adds the idea document.
- Repo made public on 17 Dec 2026 (owner choice) so GitHub Actions runs free; private repos hit a billing block.

## Owner checks

- [x] CI green on all three operating systems.
- [x] Test PR with an `unwrap()` fails clippy.
- [x] Test PR with a fake `sk_live_...` key fails the secret scan.

## Dependencies added

- T0.5: Verovio 6.4.1 JS/WASM toolkit (LGPL-3.0), shipped as an unchanged app asset, not a crate.
- T0.4: `realfft` 3.5.1 + `thiserror` (mm-dsp). Test-only: `toml` 1.2.3, `pitch-detection` 0.3.0, `pyin` 1.2.0, `criterion` 0.8.2.

- T0.2: `dioxus` 0.7.10 (app), `cpal` 0.18.2 (mm-audio), `jni` 0.22.5 + `ndk-context` 0.1.1 (Android mic permission), `objc2-avf-audio` 0.3.2 (iOS audio session), `tokio` (app timer only).
- T0.2: `deny.toml` now allows NCSA (permissive license of `libfuzzer-sys`, pulled in by Dioxus desktop).

- `serde_json` (xtask only): reads `cargo metadata` for `check-deps`.

## Questions for the owner

- T0.5: on your Android phone, tap each of the 3 score buttons with Wi-Fi and data OFF. Do they look right? Write the "Drawn in" times into `docs/adr/ADR-002-score-render.md`.
- T0.4: please check every note in `content/instruments.toml` (instruments, lowest notes, tuning notes, concert pitch).

- T0.2: when you have time, fill in the latency, screen lock, call and headphones rows in `docs/adr/ADR-001-ui.md`.
- T0.2: iPhone test needs a Mac or a paid Apple Developer account. Which one, and when?
