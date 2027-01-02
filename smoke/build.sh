#!/bin/sh -e
"$1" --version
"$1" new "$RUNNER_TEMP/$2-hero"
"$1" build "$RUNNER_TEMP/$2-hero" characters/kirana -o "$RUNNER_TEMP/$2-out"
cmp "$RUNNER_TEMP/$2-out/kirana.bonekit" godot/characters/kirana.bonekit
echo "Kirana is byte for byte the one of the repository"
