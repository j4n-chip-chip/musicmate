# MusicMate progress

Updated after every task (AGENTS.md rule 5).

| Task | Status | What was tested |
|---|---|---|
| T1.7 Metronome | done in code; owner phone checks pending | New Metronome tab next to the Tuner. Tempo 20-400 (slider, ±1/±5, tap tempo: last 4 gaps, a gap more than 25% off the middle one is ignored, a 3 s pause starts over), Italian tempo name (`content/tempo_names.toml`), any meter typed as 4 or 2+3 or 3+2+2 (up to 32 beats), accent editor (tap a beat: strong / weak / silent; shown by bar height, not only colour), subdivisions none / 2 / 3 / 4 / swing with their own volume, sounds click / woodblock / cowbell (made from decaying sine waves in `mm-synth`, so no sample files or licences), vibration (Android, needs the VIBRATE permission added in Dioxus.toml), speed trainer, gap trainer, setlist presets. Settings saved in `metronome.toml`. Timing: the T1.6 clock runs inside the audio callback (`mm_clock::Metronome` in the mixer, no allocation, checked by the counting-allocator test); each hit is sent back to the screen, which lights it when that sample reaches the speaker (time since the buffer started minus the measured output delay). Tests: tap tempo (average, outlier, restart, limits), speed trainer 60 → 100 by +2 every 4 bars (100 at bar 80; every bar's beats spaced to the sample at that bar's tempo), gap trainer (2 on 1 off), accents and subdivision volume per tick, tempo/meter changes while playing, presets, saved settings, tempo name for every BPM 20-400, mixer plays hits on their exact samples. Checked on desktop with a silent sound device: flash and beat outline follow the clicks. Fixes after the owner's first phone test: vibration now uses `VibrationEffect` with alarm usage (plain `vibrate(ms)` did nothing on the Honor X9d) and shows the phone's error once if it still fails; the tuner no longer redraws itself 20 times a second while not listening (the screen did not react to taps after leaving the tuner). Not done: voice count (needs recordings, see questions). No new dependencies (`serde` added to `mm-clock` and `mm-synth`, already in the workspace). Screenshot: `docs/screens/t1.7-metronome-desktop.png`. |
| T1.6 Sample-exact clock | done | `mm_clock::Clock` gives ticks (sample number, bar, beat, subdivision, accent) in order. Each tick is computed from the start of the current tempo and rounded once, so error never builds up. Tempo changes start on the next beat; meters with groups (2+3, 3+2+2) accent each group; subdivisions: even (eighths, sixteenths), triplets, swing (0.5-0.75). `schedule(now)` hands out ticks 100 ms ahead. Tests: 10 minutes at 120 BPM at 48 kHz, every click at exactly n × 24000; property test over random tempos 20-400, meters and 44.1/48/96 kHz (2,000 beats each, exact to the sample); tempo change, groupings, bar counting, triplets, swing, look-ahead. Wiring into the audio callback comes with the metronome (T1.7). No new dependency (proptest only for tests, already in the workspace). |
| T1.5 Tuner screens | done in code; owner phone check pending | The app opens on the tuner. Instrument picker (46 presets), Listen, big note name, cents, and three displays: needle, strobe (stands still when in tune, moves right when sharp) and traffic light (colour-blind-safe Okabe-Ito colours plus ✓ ~ ✗ and words, never colour alone). Settings: note names letters / solfège (Ti) / both, sharps or flats, concert or written pitch, A4 415-466 Hz with presets 415/440-443, tune strings one by one (moves to the next string after 0.5 s in tune), pitch history graph, class mode list, ensemble hints (pure major third -14, fifth +2, minor third +16 cents), tone and drone at the target note. Settings are saved to `tuner.toml` in the app data folder and come back after a restart (checked on desktop). Tests: 10 for the settings logic (each action, A4 clamped, broken file falls back to defaults, string order), 5 for the drawings and hints, 2 for the settings file. `mm-store` now does real file reads and writes (std only, no new dependency); `mm-core` uses `serde` + `toml`, already in the workspace. Screenshots: `docs/screens/t1.5-*`. |
| T1.4 Audio service | done in code; owner phone check pending | `AudioEngine`: one object for speaker + mic; mixer with reference tone and drone (metronome and playback slots come with T1.6/T1.7); commands and mic samples go through lock-free queues (`rtrb`); sample-rate differences handled by running the tuner at the mic's own rate. Stream errors become `Health` (device changed, device lost, permission denied, failed) and the sound-check screen shows a clear message for each, then restarts on the next tap. Tests: counting allocator proves the output and input callbacks never allocate (2,000 buffers, f32 and i16), mixer adds and stops sounds, stereo → mono capture, full queue drops samples, error mapping, live tuner on a fake mic reads A4. The sound-check screen now shows the note heard (live mic → tuner thread). |
| T1.3 Tuner engine | engine done; live mic wiring moves to T1.4 | `mm_dsp::Tuner` (20 ms hop, -50 dBFS gate, confidence gate, smoothing, wide search then narrow search once a note is steady, window sized from the instrument's lowest note, A4 = any reference, written note for transposing instruments). Golden tests: synthetic violin A settles in 0.01 s (limit 0.3 s), double bass E1 in 0.07 s (limit 0.6 s), pure 440 Hz reads 0 ± 1 cent, held 442 Hz tone stays within ± 2 cents, A4 = 415 Hz, written note right for all 46 presets (Bb clarinet concert Bb3 = written C4), silence and noise rest the needle, needle follows a new note. Owner's violin scale recording checked by hand: follows every note. Owner's open A string (phone, 6 s): needle shows A4 20 ms after the sound starts and stays on A4 the whole time, about 3 cents flat (the player's real tuning, moving ±3 cents with the bow). Two changes from the plan: no `rubato` resampling (the detector works at the mic's own sample rate, so resampling adds nothing), and the mic → ring buffer → analysis thread wiring moves to T1.4, which builds the audio service that owns the mic stream. |
| T1.2 Instrument presets | done, waiting for owner to check `content/instruments.toml` line by line | 46 presets (strings, harp, guitar + 4 tunings, bass, ukulele, piano, woodwinds, saxes, brass, timpani, glockenspiel, xylophone, 6 voices). Loader checks every entry (notes, clefs, range, tuning notes inside range, written range exists). Tests: concert Bb3 = written C4 on Bb clarinet, horn written C4 sounds F3, bass written E2 sounds E1, piccolo an octave up, 11 more transpositions, written/sounding round trip for every entry, timpani drums. |
| T1.1 Music theory core | done, waiting for owner check of the music facts | Tables for all 15 major and 15 minor key signatures (count, order, and each key's scale uses exactly those sharps/flats). Property tests: up then down gives back the pitch, interval between gives back the interval, enharmonic MIDI equality, frequency round-trip within 0.001 cent for A4 = 415–466 Hz. Spelling tests for hard scales (G# harmonic minor has Fx, Cb major, D# minor) and 9 chord kinds. Doc tests show examples. |
| T0.7 Audio to notes | done (owner said proceed 2026-12-21) | 4 unit tests (note making), 3 model tests (A4 = 1 note, C major scale = 8 right notes, silence = none), 4 scorer tests. Owner's 4 MuseScore audio files: 51–77% of key notes found in order. Owner's violin C major scale on the phone: 8/8 slow, 7/8 fast. See ADR-004. |
| T0.6 OMR bake-off | done; owner picked Audiveris | Scorer unit tests (pitch/length reading, rests, grace notes, bars added or dropped). Audiveris 5.11.0 and oemer 0.1.8 run on the owner's 48 pages: Audiveris 83.1% correct notes at 9 s a page, oemer 31.1% at 4.5 min a page. See ADR-003. |
| T0.5 Score drawing | done (desktop + Android, offline confirmed in airplane mode); iPhone blocked | 3 self-made MusicXML fixtures draw with the right note counts (`scripts/check-scores.cjs`, in CI). Desktop and Android (Honor X9d: 24/21/16 ms) screenshots in `docs/screens/`. Times in ADR-002. |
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

- T1.2: `serde`, `toml`, `thiserror` (already workspace dependencies) now used by mm-theory to read `content/instruments.toml`; all pure, no I/O (the file is built in).
- T1.1: `proptest` (already a workspace dependency), test-only in mm-theory.
- T0.7: `tract-onnx` 0.23.12 (mm-transcribe; pure-Rust ONNX runner, MIT/Apache-2.0). `symphonia` 0.6.1 (xtask only: reads mp3/wav, MPL-2.0). Basic Pitch model file (Apache-2.0) in `models/basic-pitch/`.
- T0.6: `quick-xml` 0.42.0 (already a workspace dependency) + `zip` 9.10.0 (MIT, deflate only), both used only in xtask to read MusicXML / `.mxl`.
- T0.5: Verovio 6.4.1 JS/WASM toolkit (LGPL-3.0), shipped as an unchanged app asset, not a crate.
- T0.4: `realfft` 3.5.1 + `thiserror` (mm-dsp). Test-only: `toml` 1.2.3, `pitch-detection` 0.3.0, `pyin` 1.2.0, `criterion` 0.8.2.

- T0.2: `dioxus` 0.7.10 (app), `cpal` 0.18.2 (mm-audio), `jni` 0.22.5 + `ndk-context` 0.1.1 (Android mic permission), `objc2-avf-audio` 0.3.2 (iOS audio session), `tokio` (app timer only).
- T0.2: `deny.toml` now allows NCSA (permissive license of `libfuzzer-sys`, pulled in by Dioxus desktop).

- `serde_json` (xtask only): reads `cargo metadata` for `check-deps`.

## Questions for the owner

- T1.7: please film the phone with slow motion while the metronome plays and check the flash and the click happen together (less than 20 ms apart). Also check vibration works, and that 2+3 with swing sounds right.
- T1.7: please check the Italian tempo names and their BPM ranges in `content/tempo_names.toml`.
- T1.7: voice count needs a voice saying the numbers. Could you record yourself saying "one" to "eight" (or the counts you want)? Then they belong to you and need no licence.
- T1.5: please install the new APK and tune 3 instruments you have (for example violin, plus any 2 others or a friend's). Check: the note and needle agree with a tuner you trust; strings mode walks G D A E; close and reopen the app and your settings are still there.
- T1.4: please install the new APK and check: Play 440 Hz still works; Start microphone shows "Note heard: A4 ..." when you play your A string; plug or unplug headphones while sound plays and see the message, then tap to restart.
- T1.3: may your open-A recording be saved in the (private) repo as a test file? Until then it stays in the project's private files and was checked by hand.
- T1.1: owner chose **Ti** for solfège (2026-12-21). Note names use plain text `#`, `b`, `x` (double sharp), `bb`; tell us if you want ♯/♭ symbols.
- T0.7: more phone recordings welcome any time (other instruments, singing, piano), with MusicXML from MuseScore.
- T0.6: test pages stay outside this public repo (copyright). They are kept in the project's private files.
- T1.2: please check every line of `content/instruments.toml` (which instruments, how they transpose, clefs, lowest/highest notes, tuning notes, timpani sizes). It was written from standard references, not from the idea document (`docs/idea.md` is still a placeholder). "Custom instrument" comes with the tuner screen (T1.3+).

- T0.2: when you have time, fill in the latency, screen lock, call and headphones rows in `docs/adr/ADR-001-ui.md`.
- T0.2: iPhone test needs a Mac or a paid Apple Developer account. Which one, and when?
