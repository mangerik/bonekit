#!/bin/sh
# Compares what the editor paints with what Godot paints: every clip of every character at four moments. Opens a window.
# The rule is in docs/acuan.md. The pictures of both stay in editor/target/sheets/ to look at.
cd "$(dirname "$0")/.." || exit 1
. tests/jobs.sh
G="${GODOT:-/opt/homebrew/bin/godot}"
OUT="$PWD/editor/target/sheets"
[ -d godot/.godot ] || "$G" --headless --path godot --import >/dev/null 2>&1
rm -rf "$OUT" && mkdir -p "$OUT" || exit 1
"$G" --path godot --rendering-method gl_compatibility --fixed-fps 60 -s ../tests/pictures.gd -- "$OUT" "$PWD"/godot/characters/*.bonekit || exit 1
cd editor && BONEKIT_PAINTED="$OUT" cargo test --locked --test pictures -- --ignored --nocapture
