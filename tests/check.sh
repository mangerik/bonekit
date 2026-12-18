#!/bin/sh
# Checks everything but the likeness to the prototype, which is tests/compare.sh. Builds every folder in characters/ twice,
# compares it with godot/characters/, builds old folders, then drives all of them in Godot. Folders that start with "_" are
# examples and have no place there.
cd "$(dirname "$0")/.." || exit 1
G="${GODOT:-/opt/homebrew/bin/godot}"
OUT=target/check
fail() { echo "CHECK FAILED: $1"; exit 1; }

cargo build --release --locked || fail "cargo build"
mkdir -p "$OUT"
"$G" --headless --path godot --import >"$OUT/log" 2>&1
grep "ERROR" "$OUT/log" && fail "Godot does not import the project"
set --
for folder in characters/*/; do
	id="$(basename "$folder")"
	target/release/bonekit build "characters/$id" -o "$OUT/$id.bonekit" || fail "$id does not build"
	target/release/bonekit build "characters/$id" -o "$OUT/again.bonekit" >/dev/null && cmp "$OUT/$id.bonekit" "$OUT/again.bonekit" || fail "$id differs between two builds"
	# The files in godot/characters/ were built on a Mac, so in CI this also proves that Linux writes the same bytes.
	case "$id" in _*) ;; *) cmp "$OUT/$id.bonekit" "godot/characters/$id.bonekit" || fail "godot/characters/$id.bonekit is old, run bonekit build characters/$id -o godot/characters" ;; esac
	set -- "$@" "$PWD/$OUT/$id.bonekit"
done
# Folders from version 1 of the tool still work: converted, then built as they are.
for id in kirana_v1 oren_v1; do
	mkdir -p "$OUT/v1/$id" && cp "tests/old-format/$id/drawing.svg" "$OUT/v1/$id/"
	"$G" --headless -s tools/to_toml.gd -- "tests/old-format/$id/character.cfg" "$OUT/v1/$id/character.toml" >"$OUT/log" 2>&1 || { cat "$OUT/log"; fail "$id cannot be converted"; }
	target/release/bonekit build "$OUT/v1/$id" -o "$OUT/$id.bonekit" || fail "$id does not build"
	set -- "$@" "$PWD/$OUT/$id.bonekit"
done
exec "$G" --headless --path godot --fixed-fps 60 -s ../tests/check.gd -- "$@"
