#!/bin/sh
# Writes the mascot of the template with the lasting states, reactions and marks of tests/states.toml into a folder.
cd "$(dirname "$0")/.." && mkdir -p "$1" && cp characters/_mascot/drawing.svg "$1/" && cat characters/_mascot/character.toml tests/states.toml >"$1/character.toml"
