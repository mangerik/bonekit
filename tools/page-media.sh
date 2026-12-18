#!/bin/sh
# Makes the poster of the demo page and the films of Jalak and Naga again, into site/media/. Needs Godot, ffmpeg and a screen.
cd "$(dirname "$0")/.." || exit 1
G="${GODOT:-/opt/homebrew/bin/godot}"
OUT="$PWD/target/page-media"
MEDIA="$PWD/site/media"
rm -rf "$OUT" && mkdir -p "$OUT/jalak" "$OUT/naga" || exit 1
record() { "$G" --path godot --rendering-method gl_compatibility --fixed-fps 60 -s ../tools/page_media.gd -- "$@"; }

record poster "$MEDIA/poster.webp" || exit 1
for id in jalak naga; do
	record "--view=$id" "$MEDIA/$id.webp" "$OUT/$id" || exit 1
	ffmpeg -v error -y -framerate 30 -i "$OUT/$id/%04d.png" -c:v libx264 -preset veryslow -crf 23 -pix_fmt yuv420p \
		-movflags +faststart "$MEDIA/$id.mp4" || exit 1
done
ls -l "$MEDIA"
