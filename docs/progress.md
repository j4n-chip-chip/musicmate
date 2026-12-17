# MusicMate progress

Updated after every task (AGENTS.md rule 5).

| Task | Status | What was tested |
|---|---|---|
| T0.1 Workspace and CI | in review | `cargo xtask ci` passes locally (fmt, clippy, tests, doc tests, coverage, cargo-deny, gitleaks, check-deps). CI on Windows/macOS/Linux: see "Owner checks". |

## T0.1 notes

- 13 empty crates + `apps/app` + `apps/server` + `xtask`, each with one passing test.
- `apps/app` is a plain Rust program for now. Dioxus is added in T0.2.
- Not in CI yet (no code to run them on): app builds for web/Android/iOS (D3 step 9),
  nightly fuzzing and weekly mutation tests (D3 step 10). Add them in the task that first needs them.
- `docs/idea.md` is a placeholder: the owner adds the idea document.
- Repo made public on 17 Dec 2026 (owner choice) so GitHub Actions runs free; private repos hit a billing block.

## Owner checks

- [ ] CI green on all three operating systems.
- [ ] Test PR with an `unwrap()` fails clippy.
- [ ] Test PR with a fake `sk_live_...` key fails the secret scan.

## Dependencies added

- `serde_json` (xtask only): reads `cargo metadata` for `check-deps`.

## Questions for the owner

- None yet.
