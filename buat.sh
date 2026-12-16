#!/bin/sh
# Builds one character: ./buat.sh oren
cd "$(dirname "$0")" && exec "${GODOT:-/opt/homebrew/bin/godot}" --headless --path . -s alat/build.gd -- "$@"
