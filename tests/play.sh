#!/bin/sh
# Lets Godot write down how it moves the characters, into tests/play/. crates/play is tested against these files. Run it
# after a change to the runtime in the addon, or to an example character.
cd "$(dirname "$0")/.." || exit 1
G="${GODOT:-/opt/homebrew/bin/godot}"
[ -d godot/.godot ] || "$G" --headless --path godot --import >/dev/null 2>&1
"$G" --headless --path godot -s ../tests/play.gd -- "${1:-$PWD/tests/play}" "$PWD"/godot/characters/*.bonekit
