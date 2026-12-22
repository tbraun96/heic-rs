#!/bin/sh
# The Kodak Lossless True Color Image Suite: 24 photographs, 768x512 or 512x768, the usual test
# set for still-image codecs. Fetched at bench time and never committed (the repository holds no
# third-party images).
set -eu
cd "$(dirname "$0")"
mkdir -p corpus
for i in $(seq -w 1 24); do
    f="corpus/kodim$i.png"
    [ -s "$f" ] || curl -sfL -o "$f" "https://r0k.us/graphics/kodak/kodak/kodim$i.png"
done
ls corpus | wc -l
