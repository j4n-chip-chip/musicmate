# ADR-004: Turning recorded audio into notes (T0.7)

**Status:** first numbers in. Real phone recordings by the owner are still needed.

## Decision so far

- **Model:** Spotify **Basic Pitch** (`models/basic-pitch/nmp.onnx`, Apache-2.0). The repo still
  ships the ONNX file (230 KB), so no conversion was needed.
- **Runner:** **`tract-onnx` 0.23** (pure Rust), not `ort`. `ort` downloads its ONNX Runtime
  library from `cdn.pyke.io` when it builds, which this build machine can't reach. A pure-Rust
  runner also builds for Android and iOS with no extra native library.
- Code: `crates/mm-transcribe`. It runs the model on 2-second windows with 30 overlapping frames,
  then turns the output into notes. That second step is our Rust port of basic-pitch's
  `output_to_notes_polyphonic`, with the same defaults: onset 0.5, frame 0.3, at least 128 ms,
  inferred onsets and the "melodia trick".

## Tests (made-up sounds)

| Test | Result |
|---|---|
| Held A4 (pure tone) | 1 note, A4 ✅ |
| C major scale C4–C5 (pure tones) | **8 right notes** in order ✅ |
| 3 s of silence | no notes ✅ |
| A4 as a bright tone (saw wave, 8 overtones) | A4 **plus a ghost note 2 octaves up** ⚠️ |

The last row matters: Basic Pitch sometimes reports strong overtones as extra notes. Real
instruments have overtones, so expect some extra notes.

## Results: the owner's 4 audio files (MuseScore playback of the answer keys)

Score: `cargo xtask accuracy transcription <answer-keys> <audio>`. The notes are compared
**in order**, by pitch only (longest common sequence). Timing and note lengths aren't scored yet.
Repeats are played in the audio but written once in the key, so they only lower the second
percentage.

| Recording | Notes in key | Notes found | Key notes found in order | Found notes that are right | Minutes of audio | Seconds to transcribe |
|---|---|---|---|---|---|---|
| Bach, Partita No. 2 (solo violin) | 5330 | 6182 | 76.9% | 66.3% | 29.6 | 197.2 |
| Mozart, Clarinet Concerto (2 clarinets) | 4812 | 4474 | 58.9% | 63.4% | 12.8 | 76.5 |
| Mozart, *Rondo alla Turca* (piano) | 1462 | 1528 | 51.4% | 49.2% | 3.8 | 10.4 |
| Joplin, *The Entertainer* (piano) | 1189 | 2028 | 64.6% | 37.9% | 4.4 | 12.9 |

Speed: about **6–22× faster than real time** on a 4-core cloud computer (release build).

What this shows:
- **One line of music** (the violin) works best. Piano, with many notes at once, is the hardest.
- This is computer playback, the easiest case. Real recordings (room sound, vibrato, noise)
  will score lower.
- The build plan's Phase 3 target is **at least 80% of notes right** on simple piano pieces
  before the user fixes anything. We are not there yet on these harder pieces.

## Still open

1. **Owner's real phone recordings:** a slow C major scale on up to 5 instruments, 3 sung
   melodies, 3 simple piano pieces. First one in (2026-12-21): the owner's violin C major
   scale (C4 to C5, phone recorder, 8.5 s) came out as **8 of 8 right notes, no extras**.
   The same scale played fast (3.7 s, about 0.2 s a note) found 7 of 8: G was missed (likely
   shorter than the 11-frame / 0.13 s minimum note), plus 2 extras (an A5 overtone and a low
   noise note at the end). Still to do: more instruments, singing, piano.
2. **Speed on the phone** (Honor X9d), to decide whether this runs on the phone or on the server.
3. Our note-making port hasn't been checked note-for-note against the Python basic-pitch output.
