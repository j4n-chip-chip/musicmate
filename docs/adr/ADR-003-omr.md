# ADR-003: Which sheet-music scanner (OMR) to use (T0.6)

**Status:** proposed. The owner picks the winner.

## What we tested

- **Audiveris 5.11.0**: the official Ubuntu 24.04 release, run unchanged. AGPL-3.0, so it must stay
  a separate program on the server (AGENTS.md rule 17).
- **oemer 0.1.8**: from PyPI, run unchanged in Docker (`python:3.10-slim`, `numpy<2`,
  `onnxruntime 1.20.1`; newer libraries break it). MIT.
- **Paid partner (Soundslice etc.):** not tested yet. It needs a budget decision from the owner.

Both ran on a 4-core cloud computer with no GPU. Run them with `scripts/omr-run.sh`, then score
with `cargo xtask accuracy omr <answer-keys> <results>`.

## Test pages

There are 48 pages from the owner. **None of them are in this repo**, because of copyright;
the owner keeps them privately.

| Set | Pages | Answer key | Kind |
|---|---|---|---|
| Joplin, *The Entertainer* | 5 | yes | piano, clean PDF (MuseScore) |
| Mozart, *Rondo alla Turca* | 5 | yes | piano, clean PDF (MuseScore) |
| Mozart, Clarinet Concerto (duo) | 11 | yes | 2 clarinets in A, clean PDF (MuseScore) |
| Bach, Partita No. 2 | 10 | yes | solo violin, clean PDF (MuseScore) |
| Hymns (English + Tagalog) | 12 | no | phone photos, old printing, 4-part, some sideways or blurry |
| *You'll Be in My Heart* | 5 | no | phone photos, choir + piano, "For Preview Only" watermark |

## How we score

- A note counts as correct when its pitch and length are right.
- Bars are lined up first, because scanners sometimes add or drop a bar (pickups, repeats).
- "Bars needing fixes" means the bar is missing, or it has any wrong, missing or extra note.

## Results: the 31 pages with answer keys

| Scanner | Piece | Correct notes | Bars needing fixes | Seconds per page | Cost per page |
|---|---|---|---|---|---|
| audiveris | bach-partita-2-violin | 69.8% | 45.8% | 10.7 | $0 |
| audiveris | mozart-clarinet-concerto-duo | 97.5% | 10.9% | 6.4 | $0 |
| audiveris | mozart-rondo-alla-turca | 73.2% | 30.7% | 11.0 | $0 |
| audiveris | the-entertainer-joplin | 95.7% | 19.6% | 10.5 | $0 |
| **audiveris** | **all** | **83.1%** | **28.9%** | **9.2** | **$0** |
| oemer | bach-partita-2-violin | 45.9% | 98.1% | 299.9 | $0 |
| oemer | mozart-clarinet-concerto-duo | 0.3% (crashed on 10 of 11 pages) | 100.0% | 242.0 | $0 |
| oemer | mozart-rondo-alla-turca | 43.8% | 86.9% | 278.1 | $0 |
| oemer | the-entertainer-joplin | 70.7% | 80.4% | 280.5 | $0 |
| **oemer** | **all** | **31.1%** | **95.6%** | **272.7** | **$0** |

"Cost" is $0 in licence fees. The only cost is server time, and that is about 30× more for oemer.

## Results: phone photos (no answer key)

There's no answer key here, so this table only shows whether each scanner read the page at all
(bars and notes found). These hymns usually have 12–32 bars a page.

| Photo | Audiveris bars / notes | oemer bars / notes |
|---|---|---|
| Blessed Assurance | 31 / 185 | 5 / 258 |
| Buhay Ko'y Ibinigay (photo a) | 8 / 49 | 25 / 180 |
| Buhay Ko'y Ibinigay (photo b, same page) | 9 / 38 | crashed |
| Have Thine Own Way | 15 / 71 | 21 / 189 |
| His Triumphal Entry (sideways) | nothing | crashed |
| I Must Tell Jesus (blurry) | 6 / 10 | 12 / 77 |
| I'll Fly Away (sideways) | nothing | crashed |
| Iniibig Ako Ni Jesus | 6 / 2 | 6 / 64 |
| Jesus Is Lord of All (sideways) | nothing | crashed |
| More Like the Master | 13 / 106 | crashed |
| 'Tis So Sweet (sideways) | nothing | crashed |
| Wala Ni Isa | 9 / 75 | crashed |
| Whosoever Meaneth Me | 24 / 139 | 15 / 250 |
| You'll Be in My Heart p. 3–7 (5 photos) | 34 / 448 | 43 / 815 |
| **Time per photo** | **about 9 s** | **about 4.5 min** |

What this shows:
- **Sideways photos:** Audiveris reads nothing and oemer crashes. The app must turn the photo the
  right way up before scanning.
- oemer crashed on 8 of 17 photos. Audiveris read 13 of 17.
- Both scanners miss many bars on phone photos, so real-world accuracy will be lower than on clean
  PDFs. To measure it properly we need answer keys for a few photos.

## Recommendation

**Audiveris.** It gets far more notes right (83% against 31%), it's about 30× faster
(9 s against 4.5 minutes a page), and it never crashed on clean PDFs (oemer crashed on 18 of 48 pages). oemer only reads one page at a time,
and it failed on the two-clarinet part.

Even Audiveris gets about 1 bar in 3 wrong. So the app must let the user fix notes after a scan,
and it should show which bars look unsure, as the build plan already says. The fast Bach passages
(16th-note runs with many ledger lines) were the hardest.

Owner to decide:
1. Pick Audiveris (recommended), or ask for more tests.
2. Should we spend money to test a paid partner (Soundslice) on the same pages?
