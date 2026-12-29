#!/bin/sh
# Builds the player for web pages and its demo page, and checks both in Chrome, see tests/player.mjs. The pictures are held
# against those of Godot, by the rule in tests/README.md. Needs Node 22 or newer, Chrome, and a screen for Godot.
#   tests/player.sh [--safari]
# BONEKIT_PAINTED names a folder that tests/pictures.sh has filled already.
cd "$(dirname "$0")/.." || exit 1
G="${GODOT:-/opt/homebrew/bin/godot}"
OUT="${BONEKIT_PAINTED:-$PWD/target/player-pictures}"
tools/build-page.sh || exit 1
# The mascot of the template, for its page in the guide.
cargo run -q --release --locked -p bonekit-cli -- build characters/_mascot -o target/guide-page/pip.bonekit || exit 1
if [ -z "$BONEKIT_PAINTED" ]; then
	[ -d godot/.godot ] || "$G" --headless --path godot --import >/dev/null 2>&1
	rm -rf "$OUT" && mkdir -p "$OUT" && tests/fades.sh "$OUT" || exit 1
	"$G" --path godot --rendering-method gl_compatibility --fixed-fps 60 -s ../tests/pictures.gd -- "$OUT" "$PWD"/godot/characters/*.bonekit "$OUT"/_*.bonekit || exit 1
fi
node tests/player.mjs "$OUT" "$@"
