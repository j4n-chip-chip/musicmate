# AGENTS.md: rules for the developer AI

Copied from Part C of [docs/build-plan.md](docs/build-plan.md). Run `cargo xtask ci` before every commit.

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

