# ADR-001: UI choice (Dioxus) and phone audio check

- **Status:** proposed. Android test pending; iPhone test blocked (no Mac yet).
- **Task:** T0.2

## Question

Can a Dioxus 0.7 app play sound and read the microphone well enough on real phones?
If not, switch to the backup plan (UniFFI + native screens, build plan A3).

## What was built

The sound check app (`apps/app`) has a **Play 440 Hz** button, a **Start microphone** button and a level bar.
It also shows two numbers:
- **Tap to first audio callback**: software time from tap until the sound card asks for sound.
- **Output buffer**: how far ahead of the speaker the sound is written.

Real button-to-ear latency = both of these plus the phone's speaker delay, so we also measure it with a recording (step 3).

## How the owner tests (Android)

1. Download `musicmate-android-apk` from the latest CI run (Actions tab, bottom of the run page). Unzip it.
2. Copy the `.apk` to the phone and open it. Allow "install unknown apps" when asked.
3. **Latency:** put a second phone next to it, start a voice recording, then tap **Play 440 Hz**.
   In the recording, measure the gap between the tap click and the tone. Do it 5 times.
4. **Mic:** tap **Start microphone**, allow it, then sing or play. The bar must move.
5. **Screen lock:** play the tone, lock the screen for 30 s. Does sound continue?
6. **Phone call:** play the tone, get a call. Does the app show "Audio stopped" and play again after a tap?
7. **Headphones:** play with headphones, unplug them. Same check as step 6.

## Results (fill in)

| Check | Android (model: ...) | iPhone (model: ...) |
|---|---|---|
| Tap to first audio callback (ms) | | |
| Output buffer (ms) | | |
| Tap to sound, recorded (ms, avg of 5) | | |
| Mic bar moves | | |
| Sound continues with screen locked | | |
| Recovers after phone call | | |
| Recovers after unplugging headphones | | |

## Decision

Pending the numbers. Keep Dioxus if: tap-to-sound under ~100 ms, the mic works, and audio recovers after a tap.

## Notes

- iPhone: CI builds the iOS app for the simulator only. Installing on a real iPhone needs a Mac with Xcode
  (free Apple ID) or a paid Apple Developer account. The owner has neither yet (18 Dec 2026).
- Android asks for the mic at runtime (`mm-audio/src/platform.rs`); iOS asks by itself the first time the mic opens.
- On iOS the audio session is set to PlayAndRecord with the loudspeaker, so the tone isn't sent to the earpiece.
