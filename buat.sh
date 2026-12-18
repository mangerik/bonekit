#!/bin/sh
# Builds characters from sumber/ into karakter/ and lets Godot import them: ./buat.sh oren
cd "$(dirname "$0")" || exit 1
[ $# -gt 0 ] || { echo "usage: ./buat.sh <folder in sumber/> ..."; exit 2; }
for id in "$@"; do
	cargo run -q --release --locked -- build "sumber/$id" -o "karakter/$id/$id.bonekit" || exit 1
done
# A game started from the command line uses the last import, so it has to be fresh.
log="$("${GODOT:-/opt/homebrew/bin/godot}" --headless --path . --import 2>&1)" && case "$log" in *ERROR*) false ;; esac || { echo "$log"; echo "GODOT DID NOT IMPORT"; exit 1; }
