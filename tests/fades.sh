#!/bin/sh
# Writes two characters that fade into a folder: _fades, the mascot of the template with tests/states.toml and
# tests/fades.toml, and _ghost, which is Kirana with tests/fades-game.toml. Beside them it builds both.
cd "$(dirname "$0")/.." && tests/states.sh "$1/_fades" tests/fades.toml && mkdir -p "$1/_ghost" && cp characters/kirana/drawing.svg "$1/_ghost/" || exit 1
cat characters/kirana/character.toml tests/fades-game.toml >"$1/_ghost/character.toml" || exit 1
awk '{ print } $0 == "[idle]" { print "\"scarf.opacity\" = { base = 0.8, breath = [[0.2, 0]] }" } $0 == "[rest]" { print "\"leaf_right.opacity\" = 0.6" }' "$1/_fades/character.toml" >"$1/_fades/new" && mv "$1/_fades/new" "$1/_fades/character.toml" || exit 1
cargo build -q --release --locked -p bonekit-cli || exit 1
# The seam of the coat is cut into dashes there, so that every picture that is compared holds some.
sed 's/stroke="#17506B"/& stroke-dasharray="14 11" stroke-linecap="round"/' "$1/_fades/drawing.svg" >"$1/_fades/new" && mv "$1/_fades/new" "$1/_fades/drawing.svg" || exit 1
grep -q dasharray "$1/_fades/drawing.svg" || exit 1
for id in _fades _ghost; do target/release/bonekit build "$1/$id" -o "$1/$id.bonekit" >/dev/null || exit 1; done
