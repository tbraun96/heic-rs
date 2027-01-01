#!/usr/bin/env bash
# Make demo/ride/ride.pack, the speed demo's moving picture: the first 90 frames of the "Mountain
# Bike" clip (see LICENSE.txt beside this file), each scaled to 1280x720 and saved as one HEIC by
# macOS's own encoder, joined into one file by pack.mjs. macOS only (sips); also needs ffmpeg and
# Node 22. The result is committed, because the site is built on Linux.
# Usage: demo/ride/make.sh MountainBike_1920x1080_30fps_8bit.y4m
set -euo pipefail
clip="${1:?usage: demo/ride/make.sh <clip.y4m>}"
here="$(cd "$(dirname "$0")" && pwd)"
frames=90
quality=17   # sips formatOptions, 0-100; keeps the 90 pictures together under 6 MB
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
ffmpeg -v error -i "$clip" -frames:v "$frames" \
  -vf "scale=1280:720:flags=lanczos:in_color_matrix=bt709:in_range=tv" "$work/%03d.png"
for png in "$work"/*.png; do
  sips -s format heic -s formatOptions "$quality" "$png" --out "${png%.png}.heic" > /dev/null
done
node "$here/pack.mjs" "$here/ride.pack" "$work"/*.heic
