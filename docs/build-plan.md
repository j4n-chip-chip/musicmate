---
title: "MusicMate: Rust Build Plan for the Developer AI"
version: "1.0"
date: "17 December 2026"
based_on: "ultimate-music-app-idea.md (17 Dec 2026)"
save_to: "Documents\\For-Not-Coding\\planning\\musicmate-rust-build-plan.md"
---

# MusicMate: Rust build plan (for the developer AI)

**Who reads this:** the developer AI (a coding agent) that writes the code, and the owner, who checks the results.
**What it is:** the exact order of work, the tools to use, the rules to follow, and how every task is checked.
**Source:** the MusicMate idea document. Section numbers like "Idea 5.1" point to it. Keep that file next to this one in the repository at `docs/idea.md`.

**Versions:** checked on crates.io on 17 December 2026. Versions move fast. Task T0.1 re-checks them before any code is written.

---

## Part A. Read this first

### A1. Two honest truths

1. **"Zero bugs" cannot be promised by anyone.** What we *can* do: every feature has automatic tests that prove it works, the tests run on every change, and a change is not allowed in until all tests pass. Bugs that slip through get a new test so they never come back. That is what "no bugs" means in this plan.
2. **Rust is great for the engine, weaker for phone screens.** Rust is the best choice for the audio, pitch detection, score logic and server. Rust UI tools for iPhone and Android are younger than React Native or Flutter. This plan uses the best Rust option (Dioxus, see A3) and keeps all logic **outside** the UI, so the screens could be swapped later without rewriting the engine.

### A2. The golden rule of this plan

The app is split into two kinds of code:

- **The brain (pure Rust crates):** theory, score, pitch detection, timing, transposition, game logic, storage. No screens, no microphone, no internet. Easy to test, so it gets ~90% of the tests.
- **The shell:** screens (Dioxus), microphone and speaker (cpal), files, network. Kept thin. It only passes data to the brain and shows results.

If a task puts logic in the shell, it is wrong. Move the logic into a brain crate and test it there.

### A3. Main decisions (and why)

| Area | Decision | Version / license (Dec 2026) | Why |
|---|---|---|---|
| Language | Rust, edition 2024, latest stable (1.100+) pinned in `rust-toolchain.toml` | MIT/Apache | Owner's choice; safe and fast |
| App UI (phone, tablet, desktop, web) | **Dioxus 0.7** | `dioxus` 0.7.10, `dioxus-cli` 0.7.12, MIT/Apache | One Rust code base for Android, iOS, Windows, Mac, web. On phones and desktop it draws inside the system web view, which also lets us use Verovio and pdf.js for showing scores and PDFs |
| Backup UI plan | Rust core + native screens (SwiftUI, Jetpack Compose) through **UniFFI** | `uniffi` 0.33.0, MPL-2.0 | Best phone feel, but needs Swift and Kotlin. Only if the Dioxus check in T0.2 fails |
| Not chosen | Tauri 2 (needs a JavaScript UI), egui (not phone-friendly, no screen readers on mobile), Slint (GPL or special license terms) | | See reasons |
| Audio in/out | `cpal` | 0.18.2, Apache-2.0 | Standard Rust audio on Windows, Mac, Linux, Android (AAudio), iOS, web |
| Lock-free audio messages | `rtrb` | 0.4.1, MIT/Apache | Safe hand-off between the audio thread and the app |
| FFT | `realfft` (on top of `rustfft`) | 3.5.1, MIT | Fast YIN/MPM and chroma |
| Pitch detection | **Write our own YIN + MPM** in `mm-dsp`. Use `pitch-detection` 0.3.0 (MIT/Apache, last update 2022) and `pyin` 1.2.0 (MIT) **only as test references** | | Old crates; owning ~300 lines of tested code is safer |
| Resampling | `rubato` | 5.1.1, MIT/Apache | Mic sample rates differ per phone |
| Audio file read | `symphonia` (MP3, WAV, FLAC, AAC, OGG) | 0.6.1, MPL-2.0 (ok: only changed files must be shared) | Pure Rust |
| WAV write | `hound` | 3.5.1, Apache-2.0 | Simple |
| Synth playback (soundfont) | `rustysynth` + MuseScore General soundfont | 1.3.8, MIT; soundfont MIT | Pure Rust SF2 player |
| Slow down without pitch change | `signalsmith-stretch` | 0.1.3, MIT | High quality time-stretch |
| MusicXML | Our own score model + `quick-xml` | 0.42.0, MIT | `musicxml` crate (1.1.2) is small; we need full control and round-trip tests |
| MIDI | `midly` | 0.5.3, Unlicense | Read/write MIDI |
| Score drawing | **Verovio** JavaScript/WASM toolkit inside the web view | LGPL-3.0 (unchanged, separate file, visible credit) | Best free engraving; Rust bindings (`verovio` crate) are too new to trust |
| PDF viewing | pdf.js inside the web view | Apache-2.0 | Android web view cannot show PDFs alone |
| PDF export | Verovio SVG → `svg2pdf` / `usvg` | 0.13.0 / 0.51.0, MIT/Apache | Pure Rust |
| Machine learning on device | `tract-onnx` (pure Rust) | 0.23.12, MIT/Apache | Runs Basic Pitch model (chosen in T0.7; `ort` dropped) |
| Local database | `rusqlite` (bundled SQLite) + `refinery` migrations | 0.44.0 / 0.10.0, MIT | Offline, one file |
| Spaced repetition (theory game) | `fsrs` | 7.0.0, BSD-3 | Modern review scheduling |
| Server | `axum` + `tokio` + `sqlx` (PostgreSQL) | 0.8.9 / 1.54.2 / 0.9.1, MIT | Standard Rust web stack |
| HTTP client | `reqwest` | 0.13.5, MIT/Apache | App → server |
| OMR (photo → notes) | Audiveris (Java, **AGPL**) and oemer (Python, MIT) as **separate worker programs** on the server, behind one Rust "Recognizer" trait | | No Rust OMR exists. Run them unchanged in their own containers. Legal check before launch (Idea 5.4) |
| Audio → notes (many notes) | Spotify Basic Pitch ONNX model (Apache-2.0) via `tract-onnx` | | Small and fast; can run on the phone |
| Errors / logs | `thiserror` 2, `anyhow` 1 (apps only), `tracing` 0.1 | MIT/Apache | Standard |
| Data / IDs / time | `serde` 1, `serde_json` 1, `uuid` 1, `jiff` 1 | MIT/Apache | Standard |
| Tests | `cargo-nextest`, `proptest` 1.12, `insta` 1.49, `approx` 0.7, `criterion` 0.8, `cargo-fuzz`, `cargo-mutants` 27, `cargo-llvm-cov` | MIT/Apache | See Part D |
| Safety checks | `cargo-deny` 0.22 (licenses + advisories), `cargo-audit` 0.23, gitleaks (secret scan) | | Block GPL/AGPL code from entering the app; block leaked keys |

**Why not run the AI tools in Rust?** Audiveris (Java) and oemer (Python) have no Rust version, and rewriting them would take years. The Rust server calls them as outside programs. If a better Rust option appears, only one adapter changes.

---

## Part B. Repository layout

One Git repository, one Cargo **workspace**:

```
musicmate/
├─ Cargo.toml                  # workspace; shared versions in [workspace.dependencies]
├─ rust-toolchain.toml         # pins Rust version + targets
├─ deny.toml                   # allowed licenses, banned crates
├─ .github/workflows/ci.yml    # all checks (Part D)
├─ AGENTS.md                   # short coding rules (copy of Part C) for the developer AI
├─ docs/
│  ├─ idea.md                  # the idea document
│  ├─ build-plan.md            # this file
│  ├─ adr/                     # one small file per big decision (ADR-001-ui.md, ...)
│  └─ progress.md              # task list with status; updated after every task
├─ crates/
│  ├─ mm-theory/               # notes, intervals, keys, scales, chords, spelling, instruments table
│  ├─ mm-score/                # score model, MusicXML read/write, MIDI export, validation
│  ├─ mm-transpose/            # transposition, range checks, clef changes
│  ├─ mm-dsp/                  # YIN, MPM, windows, onsets, chroma, note tracking (no I/O)
│  ├─ mm-clock/                # sample-exact scheduler: metronome, drone, playback events (no I/O)
│  ├─ mm-synth/                # rustysynth wrapper, renders events to samples
│  ├─ mm-audio/                # cpal input/output, audio thread, ring buffers (the only audio I/O crate)
│  ├─ mm-transcribe/           # pitch track → notes → rhythm; Basic Pitch via ort; chords
│  ├─ mm-quest/                # Theory Quest: content model, question generators, mastery, FSRS
│  ├─ mm-store/                # SQLite: library, journal, settings, progress, migrations
│  ├─ mm-api/                  # shared request/response types for app ↔ server (serde)
│  ├─ mm-core/                 # the app "brain" facade: one API the UI calls
│  └─ mm-test-support/         # signal generators, fixture loaders, golden-file helpers
├─ apps/
│  ├─ app/                     # Dioxus app (UI only) + assets (verovio, pdf.js, soundfont)
│  └─ server/                  # axum API + job queue
├─ workers/
│  ├─ omr-audiveris/           # Dockerfile running unchanged Audiveris CLI
│  └─ omr-oemer/               # Dockerfile running oemer
├─ content/
│  ├─ instruments.toml         # instrument presets (Idea 5.1 table), checked by owner
│  └─ quest/                   # Theory Quest levels as data files (world-1/*.toml ...)
├─ fixtures/                   # test files (Git LFS for audio/images)
│  ├─ audio/                   # owner's recordings, labeled
│  ├─ musicxml/                # public-domain / self-made scores
│  └─ omr-pages/               # 30–50 photos + hand-checked MusicXML answers
└─ xtask/                      # helper commands: `cargo xtask golden`, `cargo xtask ci`
```

**Dependency direction (must never point the other way):**
`mm-theory` ← `mm-score` ← `mm-transpose`; `mm-dsp` ← `mm-transcribe`; `mm-clock` ← `mm-synth` ← `mm-audio`; everything ← `mm-core` ← `apps/app`. `apps/server` uses `mm-score`, `mm-transpose`, `mm-api`. Pure crates (`mm-theory`, `mm-score`, `mm-transpose`, `mm-dsp`, `mm-clock`, `mm-quest`) must **not** depend on `cpal`, `dioxus`, `tokio` or any network crate. CI checks this (T0.1).

---

## Part C. Rules for the developer AI (copy into `AGENTS.md`)

**How to work**
1. Do **one task at a time**, in the order of Part E. Read the task's "Done when" before starting.
2. Before coding, write the tests from "Done when" first. See them fail. Then write the code until they pass.
3. Make the smallest change that makes the task work. No extra features. No "for later" code.
4. After each task: run `cargo xtask ci` (all checks of Part D). All must pass. Then commit with the task ID: `T1.4: tuner needle smoothing`.
5. Update `docs/progress.md` (task status, what was tested, anything the owner must check).
6. If a task is unclear, or a check cannot pass, **stop and write the question** in `docs/progress.md` under "Questions for the owner". Do not guess about music facts. The owner is the music expert.
7. If a version, license or API in this plan is wrong or outdated, write it in an ADR and use the correct one.

**Code rules**
8. `#![forbid(unsafe_code)]` in every crate except `mm-audio` (if a platform API needs it, each `unsafe` gets a `// SAFETY:` comment and a test).
9. No `unwrap()`, `expect()` or `panic!` outside tests. Return `Result` with a `thiserror` error type. Clippy enforces this (`clippy::unwrap_used`, `clippy::expect_used`, `clippy::panic` = deny).
10. **Audio thread rules** (the code inside the cpal callback): no memory allocation, no locks (`Mutex`), no file or network access, no printing/logging, no `await`. Talk to it only through `rtrb` ring buffers or atomics. Pre-allocate all buffers.
11. Timing comes from **sample counts on the audio clock**, never from `std::time` timers or `sleep` (Idea 5.2).
12. Pitches are stored as numbers that cannot be wrong: MIDI note + spelling (step, alter, octave). Frequencies as `f64` Hz. Never compare floats with `==`; use `approx`.
13. Every public function has a doc comment with a small example (doc tests run in CI).
14. Music facts (instrument ranges, transpositions, tunings) live in `content/*.toml`, not in code, and each value has a test.
15. **Secrets:** never put passwords, API keys or tokens in code, tests, fixtures or commits. The server reads them from environment variables; local dev uses a `.env` file that is in `.gitignore`. The phone app never holds a secret key. CI runs a secret scanner.
16. Never add a dependency without checking: license allowed by `deny.toml`, last release under ~2 years old or small enough to own, and no lighter option already in the workspace. Record new dependencies in `docs/progress.md`.
17. Never add GPL or AGPL code to the app. Audiveris stays a separate program on the server.
18. Keep files under ~400 lines and functions under ~60 lines; split if bigger.
19. Every user-facing text goes through one strings file (for later languages). Every button has an accessibility label.
20. Privacy: never upload audio or photos without the user pressing a button that says so. Delete uploads after processing.

---

## Part D. How we prove it works (testing strategy)

### D1. Kinds of tests

| Kind | What it checks | Tool | Where |
|---|---|---|---|
| Unit tests | Small functions (interval names, key signatures) | `cargo nextest` | every crate |
| Property tests | Rules that must hold for **any** input. Example: transpose up then down = original; MusicXML write then read = same score; any tempo keeps exact beat spacing | `proptest` | theory, score, transpose, clock |
| Golden audio tests | Pitch and transcription on known sounds: generated tones (sine, saw with overtones, added noise, vibrato) for every instrument string, plus the owner's labeled recordings | `mm-test-support` + `insta` | dsp, transcribe |
| Golden score tests | MusicXML files read, changed (transpose/edit), written; output compared to a saved "expected" file | `insta` snapshots | score, transpose |
| Offline timing tests | Metronome/playback rendered **without a sound card** into a buffer; every click must land on its exact sample | plain tests | clock, synth |
| Fuzz tests | Broken or strange MusicXML/MIDI/audio files must never crash the app | `cargo-fuzz` (nightly job) | score, transcribe |
| Mutation tests | Do the tests really catch mistakes? The tool changes code on purpose; tests must fail | `cargo-mutants` (weekly) | pure crates |
| Benchmarks | Pitch detection fast enough for live use | `criterion` | dsp |
| UI tests | Main screens open and buttons call the right brain function | Dioxus component tests + Playwright on the web build | app |
| Device tests | Real phones: mic, speaker, latency, permissions | manual checklist per release (T1.14) | Android + iOS |
| Accuracy tests | OMR and transcription accuracy on the fixture sets, reported as numbers | `cargo xtask accuracy` | server, transcribe |

### D2. Coverage goals

- Pure crates: **≥ 90% line coverage** (`cargo llvm-cov`). CI fails below this.
- Shell crates (`mm-audio`, `apps/*`): no number, but every bug fix adds a test.

### D3. CI pipeline (`.github/workflows/ci.yml`), runs on every push and pull request

1. `cargo fmt --all --check`
2. `cargo clippy --workspace --all-targets -- -D warnings` (with the deny lints of rule 9)
3. `cargo nextest run --workspace` on **Windows, macOS and Linux**
4. `cargo test --doc --workspace`
5. `cargo llvm-cov` on pure crates, fail under 90%
6. `cargo deny check` (licenses, banned crates, security advisories)
7. Secret scan (gitleaks action)
8. Dependency-direction check (`cargo xtask check-deps`: pure crates may not depend on I/O crates)
9. Build the app for web, Android (`dx build --platform android`) and iOS (macOS runner, `dx build --platform ios`)
10. Nightly: fuzz 10 minutes per target; weekly: `cargo-mutants` on pure crates; release: accuracy report

`cargo xtask ci` runs steps 1–8 locally, so the AI can check before committing.

### D4. Definition of Done (every task)

A task is done only when **all** are true:
- [ ] The "Done when" checks of the task have automatic tests, and they pass.
- [ ] `cargo xtask ci` passes.
- [ ] No new `unwrap`, `TODO` without a task ID, `unsafe` without `// SAFETY:`, or secret.
- [ ] `docs/progress.md` updated.
- [ ] If the task changes a screen: a screenshot added to `docs/screens/` for the owner.

---

## Part E. The build, step by step

Task IDs: `T<phase>.<number>`. Times are rough estimates for one developer AI with an owner checking results; real speed depends on how often the owner can test.

### Phase 0. Test the hard parts (≈ 3–4 weeks)

Goal: prove the risky parts work **before** building the app. No public release.

**T0.1 Set up the workspace and CI**
- Create the layout of Part B (empty crates with one passing test each).
- `rust-toolchain.toml` with current stable, components `rustfmt`, `clippy`, `llvm-tools-preview`; targets `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`, `aarch64-apple-ios`, `aarch64-apple-ios-sim`, `wasm32-unknown-unknown`.
- Re-check every version in A3 on crates.io; put them in `[workspace.dependencies]`; write ADR-000 with the list.
- `deny.toml`: allow MIT, Apache-2.0, BSD-2/3, ISC, Zlib, Unicode-3.0, Unlicense, MPL-2.0, LGPL (only for separate JS asset). Deny GPL, AGPL, non-commercial.
- Write `xtask` with `ci` and `check-deps`.
- Copy Part C into `AGENTS.md`. Create `docs/progress.md`.
- **Done when:** CI is green on all three operating systems; a test PR with an `unwrap()` fails clippy; a test PR with a fake key like `sk_live_...` fails the secret scan.

**T0.2 Check Dioxus + audio on real phones (biggest risk)**
- Tiny Dioxus app with: a "Play 440 Hz" button (cpal output), a mic level bar (cpal input), and microphone permission requests on Android (`RECORD_AUDIO`) and iOS (`NSMicrophoneUsageDescription`).
- Measure: time from button press to sound; does audio keep playing when the screen locks; does it survive a phone call or headphones being unplugged.
- **Done when:** works on 1 real Android phone and 1 real iPhone (owner tests), measured numbers written in ADR-001-ui.md. **If Dioxus fails here**, switch to the backup in A3 (UniFFI + native screens) and update this plan before going on.

**T0.3 Signal generator for tests (`mm-test-support`)**
- Functions: sine, sawtooth with N overtones, square, add white noise at a given loudness, vibrato, fade in/out, silence; all at any sample rate.
- **Done when:** unit tests confirm each generator's frequency by zero-crossing count and loudness by RMS.

**T0.4 Pitch detection prototype (`mm-dsp`)**
- YIN with FFT-speeded difference function (realfft), parabolic interpolation, confidence value. MPM as second method.
- Window size from lowest expected note: at least 2 periods (Idea 5.1: double bass E1 ≈ 41 Hz → ≥ ~50 ms; contrabassoon/piano bottom ≈ 27–29 Hz → ≥ ~70 ms).
- **Done when:** golden tests pass for every open string and tuning note in `content/instruments.toml`: a pure 440.0 Hz tone reads 0 ± 1 cent; saw tones with overtones read within ± 2 cents; with noise at −20 dB still within ± 5 cents; no octave errors on 41 Hz. Results match `pitch-detection` and `pyin` crates (references) within 1 cent on clean tones. Benchmark: one window analysis < 2 ms on a mid phone (criterion on desktop < 0.5 ms as a proxy).

**T0.5 Score drawing check**
- Load Verovio's JS/WASM toolkit as a local asset in the Dioxus web view (no internet). Show a MusicXML file. Note the Verovio version and its credit text.
- **Done when:** 3 fixture scores (piano, string quartet part, clarinet part in B♭) show correctly on Android, iPhone and desktop, offline; render time per page written in ADR-002-score-render.md.

**T0.6 OMR bake-off (server side, scripts OK)**
- Owner gives 30–50 real pages (their handouts + public-domain IMSLP pages, check each license, Idea 10). Owner or a helper makes the correct MusicXML for each ("answer key").
- Run unchanged Audiveris (latest release) in Docker and oemer in Docker on all pages. If budget allows, try Soundslice licensing or another paid partner on the same pages.
- Write `cargo xtask accuracy omr`: compare each result to the answer key, note by note (pitch + duration per bar), and report % correct notes, % bars needing fixes, seconds per page, cost per page.
- **Done when:** a table in ADR-003-omr.md with the numbers and a recommendation; the owner picks the winner.

**T0.7 Audio-to-notes check**
- Owner records: C major scale on 5 instruments (slow, clean), 3 simple melodies sung, 3 simple piano pieces. Label each with the correct notes (MusicXML).
- Run Basic Pitch ONNX model through `ort` in Rust (fallback: `tract-onnx`). Check that the repo still ships an ONNX model file; if not, convert once and store it with its license notice.
- **Done when:** ADR-004-transcription.md reports % correct notes per recording; the scale tests come out as 8 right notes.

**Phase 0 exit gate (owner decides):** UI choice confirmed, OMR choice made, transcription numbers known. Update this plan with the results before Phase 1.

**Phase 0 results (owner closed Phase 0 on 2026-12-21):**
- UI: Dioxus kept. Works on the owner's Android phone (sound + mic, scores offline). iPhone not tested yet (needs a Mac); ADR-001 rows for latency, screen lock, calls and headphones still open.
- OMR: owner picked **Audiveris** (83% correct notes, 9 s a page; oemer 31%, 4.5 min a page). No paid partner for now. See ADR-003.
- Transcription: Basic Pitch runs through **`tract-onnx`** (pure Rust), not `ort` (its download host is blocked in our build setup, and pure Rust is simpler on phones). 51–77% notes on MuseScore recordings; owner's violin scale 8/8 slow, 7/8 fast. Phone vs. server decided when T3.5 measures speed on the phone. See ADR-004.

---

### Phase 1. Daily tools, fully offline (≈ 2–3 months)

Ships: Tuner, Metronome, Drone, Practice journal, Theory Quest Worlds 1–2, Score library, accessibility. Free, works without internet.

**T1.1 Music theory core (`mm-theory`)**
- Types: `Step` (C–B), `Alter` (−2..+2), `Pitch {step, alter, octave}`, `Interval {quality, number}`, `Key {tonic, mode}`, `Scale`, `ChordQuality`, `Clef`.
- Functions: pitch ↔ MIDI number ↔ frequency (any A4 reference, 415–466 Hz); interval between two pitches; add interval to pitch with **correct spelling**; key signature of a key; scale notes; chord notes; note name in letters and solfège; cents difference.
- **Done when:** tables for all 15 major and 15 minor key signatures pass; property tests: `p + i - i == p`, enharmonic MIDI equality, frequency round-trip within 0.001 cent; doc tests show examples.

**T1.2 Instrument presets (`content/instruments.toml` + loader)**
- Every instrument in Idea 5.1 table plus saxophones, glockenspiel, xylophone, guitar alternate tunings, ukulele, voice, custom: name, written-vs-sounding interval, open strings, playable range (written and sounding), clef(s), timpani sizes.
- **Owner checks the file line by line** (rule 6). Owner's sign-off recorded in progress.md.
- **Done when:** loader tests check every entry: e.g. a concert B♭3 shows as written C4 for B♭ clarinet; written C4 for horn in F sounds F3; double bass written E2 sounds E1; piccolo sounds an octave higher.

**T1.3 Tuner engine (`mm-dsp` + `mm-core`)**
- Live pipeline: mic → resample to 48 kHz (`rubato`) → ring buffer → analysis on a non-audio thread every ~20–60 ms (hop) → result `{hz, nearest_pitch, cents, confidence, written_pitch}`.
- Wide search range when a note starts, narrow range once stable (Idea 5.1, Expo recipe). Longer window for low instruments based on preset.
- Smoothing so the needle does not jump; silence/noise gate.
- **Done when:** golden tests: needle settles within 300 ms on a violin A (synthetic and owner recording) and within 600 ms on a double bass E1; 440 Hz → 0 ± 1 cent; correct written note for each transposing preset; stable within ± 2 cents on a held synthetic tone.

**T1.4 Audio service (`mm-audio`)**
- One audio engine object: opens input and output streams (cpal), handles device changes, sample-rate differences, permission denied, interruptions (calls, headphones unplugged).
- Mixer: metronome + drone + playback + reference tone in one output callback, pre-allocated.
- **Done when:** a test with a fake cpal-like backend proves no allocation in the callback (use a counting global allocator in tests); device-change and permission-denied paths return clear errors shown in the UI; manual device check passes (T1.14).

**T1.5 Tuner screens**
- Instrument picker (remembers last), needle view, strobe view, big "traffic light" kid view, cents number, letters/solfège/both, sharps/flats, A4 reference (415–466, quick buttons 415/440/441/442/443), written vs concert switch, strings mode (auto-advance when a string is in tune), class tuning mode (list of instruments, one player at a time), reference tone and drone button, ensemble hints (Idea 5.1: pure third ≈ −14 cents, fifth ≈ +2, minor third ≈ +16), optional pitch history graph, color-blind safe colors.
- **Done when:** UI tests for each setting call the brain correctly; settings saved and restored; screenshot set for owner; owner tests with 3 real instruments.

**T1.6 Sample-exact clock (`mm-clock`)**
- Scheduler counts samples. Events (clicks, drone start/stop, notes) are placed at exact sample numbers, scheduled ahead (look-ahead ~100 ms), consumed by the audio callback.
- Tempo changes take effect on the next beat; time signatures with groupings (2+3, 3+2+2); subdivisions incl. triplets and swing.
- **Done when:** offline test: 10 minutes at 120 BPM at 48 kHz, every click starts exactly at sample `n × 24000` (zero drift, stronger than the Idea's < 1 ms target); property test over random tempos 20–400 and meters: beat spacing exact to the sample (rounding error never builds up).

**T1.7 Metronome**
- Tempo 20–400 BPM, tap tempo (average of last 4 taps, ignore outliers), Italian tempo names, any time signature + groupings, subdivisions with separate volumes, accent editor (strong/weak/silent per beat), sounds (click, woodblock, cowbell, voice count; short WAV samples with license notes), visual flash and vibration, speed trainer (start, step, every N bars, end), gap trainer (N bars on, M bars off), setlist presets.
- Visual flash timing comes from the same clock (audio output latency is measured and subtracted).
- **Done when:** tests for tap tempo, speed trainer (60 → 100 by +2 every 4 bars gives exact bar numbers), gap trainer, accents; owner checks flash matches sound on a real phone (filmed with slow-motion camera, offset < 20 ms).

**T1.8 Drone and reference tone**
- Any pitch, any of a few sounds (sine, organ-like, cello-like via soundfont), volume, fade in/out (no clicks), follows A4 reference.
- **Done when:** golden test: drone at A4 = 442 Hz measures 442 Hz ± 0.1; no sample jumps larger than a set limit at start/stop (no click).

**T1.9 Storage (`mm-store`)**
- SQLite file in the app's data folder. Tables: settings, instruments chosen, practice sessions, goals, streaks, scores (library), folders, tags, setlists, quest progress, review cards. Migrations with `refinery`. All writes in transactions. Backup/restore to one file.
- **Done when:** migration test from empty DB to latest; property test: save then load any record = same; corrupted file → clear error and offer restore, never silent data loss.

**T1.10 Practice journal and streaks**
- Automatic sessions when tuner, metronome, drone or a score is used for > 1 minute; manual entry; notes; weekly chart; goals (minutes per day/week); streaks (with time zone handling via `jiff`).
- **Done when:** tests for streaks over month ends, time-zone change, and daylight-saving change; weekly totals correct.

**T1.11 Score model and library (`mm-score` + screens)**
- Score model: parts, staves, measures, voices, notes/rests/chords, durations (as exact fractions), ties, slurs, dynamics, lyrics, chord symbols, key/time/clef changes, tempo, repeats, transposing instrument info.
- MusicXML 4.0 read/write with `quick-xml` (partwise; timewise converted). Unknown elements kept so nothing is lost on save.
- Library: import MusicXML/MXL/PDF/images; folders, tags, search, setlists; PDF shown with pdf.js; MusicXML shown with Verovio.
- **Done when:** round-trip golden tests on ≥ 20 fixture files (read → write → read = same model); fuzz target runs 10 minutes without crash; 1,000-score library search < 100 ms.

**T1.12 Theory Quest engine (`mm-quest`)**
- Content as data: worlds → levels → lessons → question templates (owner's lessons 1–26 for Worlds 1–2, Idea 5.7). Each level links to the owner's lesson PDF.
- Question generators (random but seeded, so tests are repeatable): name the note (treble/bass), rhythm tap, count beats, sharps/flats, half/whole steps, build major scale, key signatures, circle of fifths.
- Mastery gate (~80%), placement test, XP, streaks, badges, certificate per world, FSRS spaced repetition for old topics, 3–5 minute rounds.
- Answer by playing: optional, uses the tuner engine.
- **Done when:** every generator has a property test "the stated correct answer is really correct" (checked with `mm-theory`); placement test puts a player who answers all World 1 questions right into World 2; owner reviews all World 1–2 content.

**T1.13 Theory Quest screens and games**
- Note Catcher, Rhythm Runner (timing judged with the sample-exact clock and measured input latency), Key Builder, Circle of Fifths spinner; lesson map; "Read the lesson" button.
- **Done when:** UI tests for each game's flow; rhythm judging test with simulated taps (early/late windows); owner and 3 students play World 1 for a week (Idea 5.7 target).

**T1.14 Accessibility, settings, release to testers**
- Big text, screen-reader labels, color-blind safe colors, vibration metronome, dark mode, English strings file.
- About screen with all license credits (auto-generated from `cargo about` or `cargo deny list`, plus Verovio, pdf.js, soundfont credits).
- Manual device checklist (written in `docs/device-checklist.md`): mic permission, latency, lock screen, interruptions, headphones, low battery mode, small and large screens, Android 10+ and current iOS.
- Build signed test versions: Android (Play internal testing) and iOS (TestFlight). Store keys/certificates only in CI secrets.
- **Done when:** checklist passes on 2 Android and 2 iOS devices; owner approves; testers have the app.

**Phase 1 exit gate:** owner's students use it daily for 2 weeks; crash-free sessions ≥ 99.5% (from optional, consent-based crash reports); all bugs found have tests.

---

### Phase 2. Scan & Play (≈ 2–3 months)

Ships: photo → score → playback, review mode, Transpose, exports, private share links, accounts.

**T2.1 Server skeleton (`apps/server`)**
- axum + tokio; PostgreSQL via `sqlx` (migrations); object storage (S3-compatible) for uploads; job queue table (`queued → running → done/failed`, retries, time limit); health endpoint; structured logs; rate limits.
- Config only from environment variables; `.env.example` with fake values; real secrets in the host's secret manager.
- **Done when:** integration tests with a test database (Docker in CI): create job, worker picks it, finishes, result stored; missing config → server refuses to start with a clear message.

**T2.2 Accounts and quotas**
- Use a managed login service (e.g. Supabase Auth) or simple email-link login on our server; tokens checked by the server on every call. Kid accounts only through teacher accounts (Idea 10). Free quota (e.g. 3 scan pages/month), Plus quota.
- **Done when:** tests: no token → 401; other user's file → 403; quota exceeded → clear message; tokens never logged.

**T2.3 Recognizer door (OMR)**
- Rust trait `Recognizer { fn recognize(&self, pages) -> Result<RecognizedScore> }` with adapters: Audiveris worker, oemer worker, paid partner (if chosen in T0.6). Output: MusicXML + **confidence per note/bar** (from the engine, or estimated by checks: bar durations that don't add up, odd pitches for the instrument).
- Workers run unchanged in their own containers; the server talks to them only by files/HTTP (keeps AGPL separate).
- **Done when:** the T0.6 accuracy script runs in CI on a 5-page sample with a fixed result; bars that don't add up are always flagged; swapping the adapter needs only a config change.

**T2.4 Camera and photo check (app)**
- Camera with frame guide; checks before upload: sharpness (Laplacian variance with `image`/`imageproc`), page fully in view, light level, size; asks to retake. Multi-page; import PDF/images.
- Upload only after the user taps "Scan" (privacy rule 20).
- **Done when:** tests on fixture photos: blurry ones rejected, sharp ones accepted (thresholds chosen from T0.6 photos).

**T2.5 Playback engine (`mm-synth` + `mm-clock`)**
- Score → timed events (repeats, voltas, D.C./D.S., ties, tempo changes, transposing parts sound at concert pitch) → rustysynth with soundfont → output. Instrument sound per part; mute/solo; count-in; tempo slider; loop bars; start from any bar; cursor position events to the UI.
- Small "lite" soundfont shipped; full MuseScore General downloaded on request.
- **Done when:** golden test: expanded event list for fixtures with repeats matches expected; offline render of a C scale has the right pitches (checked with `mm-dsp`) at the right sample times; loop restarts sample-exact.

**T2.6 Review mode**
- Jump from unsure spot to unsure spot; keep / fix / compare with photo side by side; "rescan this bar" (crop and re-run).
- **Done when:** UI tests; owner fixes a wrong note in ≤ 2 taps (Idea 5.3 target).

**T2.7 Transpose (`mm-transpose`)**
- To a key, by an interval, for an instrument, for a singer (half steps). Sensible spelling (prefer keys with fewer accidentals: D♭ not C♯ unless asked), chord symbols too, octave choice, range check with red marks, automatic clef change, batch parts, concert-pitch switch.
- No Python music21 needed: transposition is exact math done in Rust.
- **Done when:** Idea 5.5 test: C-major piece → B♭ clarinet shows D major with correct notes, and back gives the original (golden + property test for all keys and all instruments); chord symbols C7 → D7; out-of-range notes flagged exactly.

**T2.8 Exports**
- MusicXML (and compressed .mxl), MIDI (`midly`), PDF (Verovio SVG → `svg2pdf`), WAV (offline render), MP3 only if a permissively licensed encoder is available; otherwise WAV + note it for later.
- **Done when:** exported MusicXML opens in MuseScore Studio with the same notes (owner check + automatic re-import test); MIDI re-import has the same notes and times; PDF has all pages.

**T2.9 Private share links and copyright check**
- Private by default; before making a link the app asks "Do you have the right to share this?"; link page on the web build of the app (view + play, no install), "made with MusicMate" footer; link can be revoked; takedown request form and process.
- **Done when:** tests: link works without login, revoked link gives 404, private scores never reachable without a link.

**Phase 2 exit gate:** on the 30 clean beginner pages, ≥ 95% notes right after scan (or the T0.6 number the owner accepted); scan → fix → export → open in MuseScore works end to end.

---

### Phase 3. Edit & Listen (≈ 3 months)

**T3.1 Edit commands (`mm-score`)**
- Every change is a command with undo: change pitch, duration, add/delete note or rest, accidental, tie, slur, dynamics, lyrics, chord symbols, title/composer/tempo/key/time. Bars are kept valid (auto-fill rests or warn).
- **Done when:** property test: any random sequence of edits, then undo all = original score; redo all = final score.

**T3.2 Touch editor screens**
- Tap a note, drag up/down, duration buttons, accidentals, add/delete; plays the changed note; "Open in MuseScore" (export MusicXML and hand off).
- **Done when:** UI tests for each edit; owner edits 1 page in under 2 minutes (Idea 12).

**T3.3 Version history and autosave**
- Autosave after each command; versions kept per save; restore any version.
- **Done when:** crash-in-the-middle test (kill during save) never corrupts the score.

**T3.4 Listen & Write, level A (one note at a time, on the phone)**
- Pitch track (from `mm-dsp`) → note segmentation (onsets + pitch changes + confidence) → beat/tempo estimate → quantize to note lengths → key guess → score.
- **Done when:** golden tests: owner's slow C major scales on 5 instruments give the right 8 notes and rhythm; synthetic melodies with known notes ≥ 95% right.

**T3.5 Listen & Write, level B (many notes: piano, guitar)**
- Basic Pitch ONNX via `tract-onnx` (on device if fast enough, else on the server, decided by T0.7 numbers) → note events → quantize → split piano hands (around middle C + rules) → score marked "draft".
- **Done when:** simple piano fixtures ≥ 80% notes right before fixes (Idea 5.6 target); every output marked as draft with yellow unsure notes.

**T3.6 Chord names (level C)**
- Chroma per beat → match chord templates (major, minor, 7th, ...) → smoothing over time → lead sheet view.
- **Done when:** synthetic chord progressions (rendered with the synth) recognized ≥ 90%; owner's guitar recordings accuracy reported.

**T3.7 Level D (full band)**
- Not built in-house at first (Demucs and madmom have license risks, Idea 7). Option: paid partner API (e.g. Klangio) through the server, keys only on the server. Owner decides if and when.

**T3.8 Slow-down & loop player**
- Open audio the user owns (`symphonia`), speed 25–150% without pitch change (`signalsmith-stretch`), pitch shift ± 12 semitones, A–B loop, markers.
- **Done when:** golden test: 440 Hz tone at 50% speed still measures 440 Hz ± 1 cent and lasts 2× longer; loop points sample-exact.

---

### Phase 4. Teacher & Expert (≈ 3 months)

- **T4.1 Teacher mode / classes:** create class, invite by code, share scores and assignments, see progress, theory homework, class tuning list. Kids only via teacher (Idea 10). *Done when:* permission tests (students see only their class; teacher sees only their students).
- **T4.2 Theory Quest Worlds 3–8:** owner's lessons 27–55, then beyond-course and expert worlds, ear gym (intervals, chords, rhythm, dictation, sight-singing with mic). Composer's Workshop rule checker (parallel fifths/octaves, ranges, resolution). *Done when:* every generator has a "correct answer is correct" property test; owner reviews all content.
- **T4.3 Fingering charts:** data files per instrument (owner-checked), tap a note to see fingering. *Done when:* every note in each instrument's range has a fingering entry (test).
- **T4.4 Sight-reading generator:** makes a level- and instrument-appropriate exercise (range from presets), then checks the playing with the mic. *Done when:* property test: generated exercises always fit range, key and level rules.
- **T4.5 Practice recorder with tuning graph:** record, show pitch and timing over the score notes. *Done when:* synthetic "out of tune" recording flags the right bars.
- **T4.6 Hands-free page turning:** Bluetooth pedal (pedals act as keyboard keys), optional auto-follow using playback position. *Done when:* key events turn pages in tests; owner tests with a real pedal.
- **T4.7 Chord & scale dictionary, rhythm trainer:** built on `mm-theory` and `mm-clock`. *Done when:* every chord/scale in the dictionary checked by `mm-theory` tests.

### Phase 5. Extras (ongoing, one at a time, owner picks order)

Ensemble sync (shared clock over local network, test drift between 2 devices < 5 ms), accompaniment / play-along, AI practice coach (server-side; keys only on server), more languages (Filipino first), instrument care reminders, performance mode, concert & exam calendar, circle of fifths tool. Each gets its own tasks with "Done when" checks written **before** work starts, in the same style.

---

## Part F. Security, privacy and legal checklist (before any public release)

- [ ] No secrets in the repository (gitleaks clean on full history).
- [ ] App holds no secret keys; server keys in a secret manager; signing keys only in CI secrets.
- [ ] Mic/camera permission texts clear; nothing uploaded without a button press; uploads deleted after processing.
- [ ] Kids: teacher-managed accounts, minimal data (COPPA; Philippines Data Privacy Act). Get a short legal review.
- [ ] Licenses: About screen lists all; Verovio credit visible; Audiveris (AGPL) only unchanged in a separate container; no non-commercial models (madmom, Demucs weights) in paid features. Legal check done.
- [ ] Shared scores: private by default, rights question, takedown process.
- [ ] Name "MusicMate": trademark search done (Idea 13.6).

---

## Part G. Questions the owner must answer (the AI must not guess)

1. Phone first or tablet first? (Affects screen design from T1.5.)
2. Check `content/instruments.toml` and fingering data (T1.2, T4.3).
3. Theory Quest: exact lesson text or short game text linking to the PDFs? (T1.12)
4. Kids under 13: direct users or only through teachers? (T2.2)
5. After Phase 0: which OMR option, and is a paid partner OK? (T0.6)
6. Which instrument sounds first for playback? Suggested: piano, violin, cello, flute, clarinet, trumpet.
7. How many hours per week the owner can test, so dates can be set for each phase.

---

## Part H. Words used in this plan

- **Crate:** a Rust package (a folder of code with its own `Cargo.toml`).
- **Workspace:** many crates in one repository, built together.
- **CI:** robot that runs all checks on every change (GitHub Actions).
- **Clippy / fmt:** Rust's code checker and code formatter.
- **Golden test:** compare the output with a saved, known-correct result.
- **Property test:** test a rule with hundreds of random inputs.
- **Fuzz test:** throw broken input at the code to find crashes.
- **ADR:** a short note that records one decision and why.
- **Audio thread / callback:** the tiny piece of code the sound card calls many times per second; it must never wait.
- **OMR / AMT / MusicXML / cents:** see Idea section 4.
