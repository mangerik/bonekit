#!/bin/sh
# Checks everything but the likeness to the prototype, which is uji/rust.sh. Builds every folder in sumber/ twice,
# compares it with karakter/, builds old folders, then drives all of them in Godot. Folders that start with "_" are
# examples and have no place in karakter/.
cd "$(dirname "$0")/.." || exit 1
G="${GODOT:-/opt/homebrew/bin/godot}"
OUT=crates/target/uji
fail() { echo "CHECK FAILED: $1"; exit 1; }

cargo build --release --locked || fail "cargo build"
[ -d .godot ] || "$G" --headless --path . --import >/dev/null 2>&1
mkdir -p "$OUT"
set --
for folder in sumber/*/; do
	id="$(basename "$folder")"
	crates/target/release/bonekit build "sumber/$id" -o "$OUT/$id.bonekit" || fail "$id does not build"
	crates/target/release/bonekit build "sumber/$id" -o "$OUT/again" >/dev/null && cmp "$OUT/$id.bonekit" "$OUT/again" || fail "$id differs between two builds"
	# The files in karakter/ were built on a Mac, so in CI this also proves that Linux writes the same bytes.
	case "$id" in _*) ;; *) cmp "$OUT/$id.bonekit" "karakter/$id/$id.bonekit" || fail "karakter/$id is not what sumber/$id builds, run ./buat.sh $id" ;; esac
	set -- "$@" "$PWD/$OUT/$id.bonekit"
done
# Folders from version 1 of the tool still work: converted, then built as they are.
for id in kirana_v1 oren_v1; do
	mkdir -p "$OUT/v1/$id" && cp "uji/v1/$id/drawing.svg" "$OUT/v1/$id/"
	"$G" --headless --path . -s alat/format-lama/ke_toml.gd -- "uji/v1/$id/character.cfg" "$OUT/v1/$id/character.toml" >"$OUT/log" 2>&1 || { cat "$OUT/log"; fail "$id cannot be converted"; }
	crates/target/release/bonekit build "$OUT/v1/$id" -o "$OUT/$id.bonekit" || fail "$id does not build"
	set -- "$@" "$PWD/$OUT/$id.bonekit"
done
exec "$G" --headless --path . --fixed-fps 60 -s uji/cek.gd -- "$@"
