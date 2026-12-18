# ADR-002: Drawing sheet music (T0.5)

**Status:** accepted for desktop and Android (all 3 scores look right on the owner's Honor X9d; also in airplane mode, so offline works). iPhone blocked (no Mac yet).

## Decision

Draw scores with **Verovio 6.4.1** (`6.4.1-fbe8f46`, from the npm package `verovio`),
running inside the app's web view as a local file:
`apps/app/assets/verovio/verovio-toolkit-wasm.js` (7.4 MB, WebAssembly packed inside the JS).
No internet is needed: Dioxus bundles the file with the app.

- Rust side: `apps/app/src/score.rs` sends the MusicXML to `apps/app/src/score.js`.
- JS side: makes one Verovio toolkit, then `loadData` + `renderToSVG(1)` into `#mm-score`.

## License and credit

- Verovio is **LGPL-3.0** (not GPL/AGPL, so AGENTS.md rule 17 is kept). The license files are next to the JS file.
- We ship Verovio unchanged, as a separate file that can be swapped, which is what the LGPL asks.
- Credit text shown under every score: **"Music engraving by Verovio 6.4.1-fbe8f46 (LGPL-3.0)"**.

## Fixtures

All three are written by us for this test (no copyright issue): `fixtures/musicxml/`.

| File | What it tests | Notes |
|---|---|---|
| `piano.musicxml` | 2 staves, chords, C major 4/4 | 25 |
| `string-quartet-violin1.musicxml` | string quartet part, G major 3/4, eighths, dotted halves | 21 |
| `clarinet-bb.musicxml` | B♭ transposing part (written D major, sounds C) | 13 |

`node scripts/check-scores.cjs` (also in CI and `cargo xtask ci`) checks each one loads and
draws the right number of notes.

## Render time (load + draw 1 page)

| Where | Piano | Violin I | Clarinet |
|---|---|---|---|
| Node.js 22 (CI script, Linux) | 38 ms | 9 ms | 5 ms |
| Desktop app (Linux WebKitGTK, software drawing) | 91–232 ms (first score, includes warm-up) | 25 ms | 46 ms |
| Android (owner's Honor X9d, 18 Dec 2026) | 24 ms | 21 ms | 16 ms |
| iPhone | _blocked: needs a Mac_ | | |

Screenshots: `docs/screens/t0.5-*-desktop.png` and `docs/screens/t0.5-*-android.jpg`.

## Notes

- This Verovio build has no "ready" flag, so `score.js` retries `new verovio.toolkit()` every 50 ms
  until the WebAssembly has started.
- The 7.4 MB file makes the app bigger. Fine for now; revisit if the APK size becomes a problem.
