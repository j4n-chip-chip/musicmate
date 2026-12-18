#!/usr/bin/env bash
# T0.6: run unchanged Audiveris and oemer on every test page and time them.
# Usage: scripts/omr-run.sh <pages-dir> <results-dir> <audiveris-binary> <oemer-checkpoints-dir>
#   pages-dir: one PDF per piece, or one image per page (piece name = file name).
# Output: <results>/audiveris/<piece>.mxl, <results>/oemer/<piece>/pNN.musicxml,
#         and times.csv (piece,pages,seconds) in each scanner folder.
# Test pages are NOT kept in the repo (copyright); the owner keeps them privately.
set -u
pages=$1 results=$2 audiveris=$3 ckpt=$4
work=$(mktemp -d)
mkdir -p "$work/aud" "$work/oemer"
mkdir -p "$results/audiveris" "$results/oemer"
find "$pages" -maxdepth 1 -type f \( -name '*.pdf' -o -name '*.jpg' -o -name '*.png' \) | sort | while read -r f; do
  piece=$(basename "${f%.*}")
  if [[ $f == *.pdf ]]; then
    pdftoppm -r 300 -png "$f" "$work/$piece"
  else
    cp "$f" "$work/$piece-1.${f##*.}"
  fi
  n=$(ls "$work/$piece"-* | wc -l)

  s=$(date +%s.%N)
  "$audiveris" -batch -export -output "$work/aud" -- "$f" >"$work/$piece.audiveris.log" 2>&1
  e=$(date +%s.%N)
  if [[ -f "$work/aud/$piece.mxl" ]]; then
    cp "$work/aud/$piece.mxl" "$results/audiveris/"
  elif ls "$work/aud/$piece".mvt*.mxl >/dev/null 2>&1; then # one file per movement
    mkdir -p "$results/audiveris/$piece" && cp "$work/aud/$piece".mvt*.mxl "$results/audiveris/$piece/"
  else
    echo "audiveris: no output for $piece"
  fi
  echo "$piece,$n,$(echo "$e - $s" | bc)" >>"$results/audiveris/times.csv"

  mkdir -p "$results/oemer/$piece"
  s=$(date +%s.%N)
  for img in $(ls "$work/$piece"-* | sort -V); do
    docker run --rm --network host -e HTTPS_PROXY="${HTTPS_PROXY:-}" \
      -v "$ckpt:/usr/local/lib/python3.10/site-packages/oemer/checkpoints" \
      -v "$work:/w" -w /w oemer:0.1.8 -o /w/oemer "$(basename "$img")" >>"$work/$piece.oemer.log" 2>&1
    p=$(basename "${img%.*}"); p=${p##*-}
    cp "$work/oemer/$(basename "${img%.*}").musicxml" "$results/oemer/$piece/p$(printf %02d "$((10#$p))").musicxml" 2>/dev/null \
      || echo "oemer: no output for $piece page $p"
  done
  e=$(date +%s.%N)
  echo "$piece,$n,$(echo "$e - $s" | bc)" >>"$results/oemer/times.csv"
  echo "done: $piece ($n pages)"
done
