# Device checklist (T1.14)

Run this on each test phone before a release to testers. Write the phone, the
Android or iOS version and the date, then tick each line or write what went wrong.

| Phone | System version | Date | Who |
|---|---|---|---|
| | | | |

## Install and start
- [ ] The app installs from the test link (Play internal testing or TestFlight) and opens.
- [ ] Every tab opens: Tuner, Metronome, Drone, Journal, Library, Quest.

## Microphone
- [ ] First Listen asks for the microphone. Allow: the tuner shows notes.
- [ ] Deny, then Listen again: a clear message says how to allow it in the phone's settings.

## Sound and timing
- [ ] Metronome flash, click and vibration happen together (film in slow motion: under 20 ms apart).
- [ ] Rhythm Runner: taps in time say Perfect or Good, not always Late.
- [ ] Tuner "Audio details" shows the start delay and output delay; write them down here.

## Interruptions
- [ ] Lock the screen while the metronome plays, then unlock: no crash, the screen still works.
- [ ] A phone call or alarm during the drone: sound stops or pauses, and the app is fine afterwards.
- [ ] Plug in and pull out headphones while sound plays: the message shows and tapping restarts sound.
- [ ] Turn on battery saver / low power mode: metronome still keeps time.

## Screens and reading
- [ ] Small phone (or display size set to largest) and a large phone or tablet: nothing is cut off.
- [ ] Settings and about → Text size Largest: every screen still fits and scrolls.
- [ ] Settings and about → Colours Dark: all text readable; photos and PDF pages keep their real colours.
- [ ] Screen reader (TalkBack on Android, VoiceOver on iPhone): every button says what it does.

## Data
- [ ] Close and reopen the app: tuner, metronome, drone, display settings, journal, library and quest progress are all kept.

## Systems to cover
- Android 10 or newer: 2 phones.
- Current iOS: 2 iPhones (needs an Apple developer account; not possible yet, see `docs/progress.md`).
