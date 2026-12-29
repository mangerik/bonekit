#!/bin/sh
# Compares what `bonekit look` and the editor paint with what Godot paints: every clip of every character at four moments.
# Opens a window. The rule is in tests/README.md. The pictures of all three stay in editor/target/sheets/ to look at.
cd "$(dirname "$0")/.." || exit 1
. tests/jobs.sh
G="${GODOT:-/opt/homebrew/bin/godot}"
OUT="$PWD/editor/target/sheets"
[ -d godot/.godot ] || "$G" --headless --path godot --import >/dev/null 2>&1
rm -rf "$OUT" && mkdir -p "$OUT" && tests/fades.sh "$OUT" || exit 1
"$G" --path godot --rendering-method gl_compatibility --fixed-fps 60 -s ../tests/pictures.gd -- "$OUT" "$PWD"/godot/characters/*.bonekit "$OUT"/_*.bonekit || exit 1
BONEKIT_PAINTED="$OUT" cargo test --release --locked -p bonekit-cli --bin bonekit -- --ignored --nocapture || exit 1
cd editor && BONEKIT_PAINTED="$OUT" cargo test --locked --test pictures -- --ignored --nocapture
