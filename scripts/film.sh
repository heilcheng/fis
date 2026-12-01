#!/bin/sh
# Builds the privacy demo clip from four composed frames (see scripts/demo.swift).
# usage: scripts/film.sh <new-tab.png> <typed.png> <testing.png> <result.png> <out-name>
# Writes <out-name>.mp4 and <out-name>.gif. Needs ffmpeg.
set -e
OUT=$5
BIN=$(mktemp -d)/film
swiftc -O "$(dirname "$0")/film.swift" -o "$BIN"
"$BIN" "$1" "$2" "$3" "$4" | ffmpeg -y -loglevel error -f rawvideo -pix_fmt rgb0 -s 1200x750 -r 30 -i - \
  -c:v libx264 -crf 15 -preset slow -pix_fmt yuv420p -movflags +faststart "$OUT.mp4"
ffmpeg -y -loglevel error -i "$OUT.mp4" \
  -vf "fps=20,scale=900:-1:flags=lanczos,split[s0][s1];[s0]palettegen=max_colors=220:stats_mode=diff[p];[s1][p]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle" \
  -loop 0 "$OUT.gif"
