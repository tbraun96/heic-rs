#!/bin/sh
# The run behind results.jsonl: every encoder, the Kodak suite and the repository's three
# synthetic references, lossless once and lossy at four qualities, five timed rounds each.
# Needs libheif with x265 on the system (brew install libheif) for the context rows.
set -eu
cd "$(dirname "$0")"
./fetch-corpus.sh > /dev/null
cargo build --release --features copyleft,libheif
bin=target/release/heic-rs-encode-bench
images="corpus/*.png ../../tests/fixtures/photo-2048.ref.png ../../tests/fixtures/gradient-512.ref.png ../../tests/fixtures/checker-1024.ref.png"
export RUN_ID="${RUN_ID:-$(date -u +%Y-%m-%dT%H:%M:%SZ)}"
export MACHINE="${MACHINE:?set MACHINE, e.g. 'Apple M3 Max, 16 cores, 64 GB, macOS 27.2'}"
out="${OUT:-results.jsonl}"
# shellcheck disable=SC2086
$bin --runs 5 --lossless-only --out "$out" $images
for q in 30 50 70 90; do
    # shellcheck disable=SC2086
    $bin --runs 5 --lossy-only --quality "$q" --out "$out" $images
done
