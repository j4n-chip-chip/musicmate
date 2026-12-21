# Scanner workers (T2.3)

Each scanner runs unchanged in its own container and answers one HTTP call:
`POST /recognize` with one page (PNG, JPEG or PDF) gives that page as MusicXML
(`.mxl`), or 422 when no music was found. `GET /health` says `ok`.

The server finds the worker through `RECOGNIZER_URL`. Changing scanner means
starting another worker and changing that URL. Nothing else changes.

- `audiveris/`: Audiveris 5.11.0 (AGPL-3.0, kept apart from our code).
  `docker build -t musicmate-audiveris workers/audiveris`
  `docker run -p 8000:8000 musicmate-audiveris`

CI checks the Audiveris worker on 5 sample pages drawn from our own CC0
fixtures (`scripts/omr-ci.sh`). The owner's test pages are never in this repo.
