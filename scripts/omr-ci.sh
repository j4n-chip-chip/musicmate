#!/usr/bin/env bash
# T2.3: scanner accuracy on 5 sample pages we may share (our CC0 fixtures,
# drawn by Verovio), through the real worker. Fails below the fixed result.
# Usage: scripts/omr-ci.sh <audiveris-binary>
# Needs: node, rsvg-convert (librsvg2-bin), python3, curl, cargo.
set -euo pipefail
audiveris=$1
pieces="clarinet-bb piano string-quartet-violin1 dotted-rhythms ties"
work=$(mktemp -d)
mkdir -p "$work/keys" "$work/results/audiveris"
for p in $pieces; do cp "fixtures/musicxml/$p.musicxml" "$work/keys/"; done
node scripts/render-pages.cjs "$work/svg" $(for p in $pieces; do echo "fixtures/musicxml/$p.musicxml"; done)
for p in $pieces; do rsvg-convert -b white -z 3 -o "$work/svg/$p.png" "$work/svg/$p.svg"; done

AUDIVERIS="$audiveris" PORT=18000 python3 workers/audiveris/server.py >"$work/worker.log" 2>&1 &
worker=$!
trap 'kill $worker 2>/dev/null || true' EXIT
for _ in $(seq 30); do curl -sf localhost:18000/health >/dev/null && break; sleep 1; done
for p in $pieces; do
  start=$(date +%s.%N)
  curl -sf -o "$work/results/audiveris/$p.mxl" --data-binary "@$work/svg/$p.png" localhost:18000/recognize
  echo "$p,1,$(echo "$(date +%s.%N) - $start" | bc)" >>"$work/results/audiveris/times.csv"
done
# Fixed result: Audiveris reads all 5 clean sample pages perfectly (measured 21 Dec 2026).
cargo xtask accuracy omr "$work/keys" "$work/results" --min-notes 100
