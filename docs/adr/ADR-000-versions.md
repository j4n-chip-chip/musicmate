# ADR-000: Tool and library versions

- **Status:** accepted
- **Date:** 17 December 2026 (task T0.1)

## Decision

Rust is pinned to **1.100.1** (latest stable, released 25 Nov 2026) in `rust-toolchain.toml`, edition 2024.

Every version in build plan A3 was re-checked on crates.io on 17 Dec 2026. **All match the plan; nothing changed.**
The library versions are in `[workspace.dependencies]` in the root `Cargo.toml`.

| Crate | Version | Notes |
|---|---|---|
| dioxus / dioxus-cli | 0.7.10 / 0.7.12 | 0.8 is alpha only: stay on 0.7 |
| uniffi | 0.33.0 | backup UI plan only |
| cpal | 0.18.2 | |
| rtrb | 0.4.1 | |
| realfft | 3.5.1 | |
| pitch-detection / pyin | 0.3.0 / 1.2.0 | test references only |
| rubato | 5.1.1 | |
| symphonia | 0.6.1 | MPL-2.0 |
| hound | 3.5.1 | |
| rustysynth | 1.3.8 | |
| signalsmith-stretch | 0.1.3 | |
| quick-xml | 0.42.0 | |
| midly | 0.5.3 | |
| svg2pdf / pdf-writer | 0.13.0 / 0.12.1 | svg2pdf brings its own usvg 0.45 |
| ort | =2.0.0-rc.15 | release candidate: pinned exact |
| tract-onnx | 0.23.11 | fallback for ort |
| rusqlite / refinery | 0.44.0 / 0.10.0 | rusqlite with `bundled` SQLite |
| fsrs | 7.0.0 | |
| axum / tokio / sqlx | 0.8.9 / 1.54.2 / 0.9.1 | |
| reqwest | 0.13.5 | |
| thiserror / anyhow / tracing | 2.0.21 / 1.0.105 / 0.1.45 | |
| serde / serde_json / uuid / jiff | 1.0.230 / 1.0.157 / 1.29.3 / 1.1.1 | |
| proptest / insta / approx / criterion | 1.12.0 / 1.49.0 / 0.7.0 / 0.8.2 | |

Tools (installed in CI, not in `Cargo.toml`): cargo-nextest 0.9.154, cargo-llvm-cov 0.9.4,
cargo-deny 0.22.3, cargo-audit 0.23.0, cargo-mutants 27.1.0, gitleaks 8.30.1.

## Consequences

- Cargo warns about listed-but-unused shared versions; that warning is switched off in `Cargo.toml`
  until crates start using them.
- Licenses were not re-checked here. `cargo deny check` checks each one when a crate is first used.
