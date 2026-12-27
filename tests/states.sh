#!/bin/sh
# Writes the mascot of the template with the lasting states, reactions and marks of tests/states.toml into a folder, and
# with what stands in a second file, such as tests/values.toml.
cd "$(dirname "$0")/.." && mkdir -p "$1" && cp characters/_mascot/drawing.svg "$1/" && cat characters/_mascot/character.toml tests/states.toml $2 >"$1/character.toml"
