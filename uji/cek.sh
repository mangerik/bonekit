#!/bin/sh
# Checks everything. The first run imports the project once.
cd "$(dirname "$0")/.." || exit 1
G="${GODOT:-/opt/homebrew/bin/godot}"
[ -d .godot ] || "$G" --headless --path . --import >/dev/null 2>&1
exec "$G" --headless --path . --fixed-fps 60 -s uji/cek.gd
