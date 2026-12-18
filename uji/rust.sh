#!/bin/sh
# Checks the characters made by the Rust compiler against the prototype. See docs/acuan.md.
#   uji/rust.sh             numbers, behaviour and import, without a window
#   uji/rust.sh --gambar    also compares pictures of every clip (opens a window)
cd "$(dirname "$0")/.." || exit 1
G="${GODOT:-/opt/homebrew/bin/godot}"
# Characters that passed once. They stay in this list for good.
CAST="_contoh kirana oren gupala raka"
OUT=target/uji
fail() { echo "RUST CHECK FAILED: $1"; exit 1; }

[ -d .godot ] || "$G" --headless --path . --import >/dev/null 2>&1
mkdir -p "$OUT/toml"
# While both builders exist, the TOML must say the same as the old files it was made from. Comments may differ.
same() {
	"$G" --headless --path . -s alat/ke_toml.gd -- "$1" "$OUT/toml/new.toml" >"$OUT/toml/log" 2>&1 || { cat "$OUT/toml/log"; fail "$1 cannot be converted"; }
	grep -v '^#' "$2" >"$OUT/toml/a"
	grep -v '^#' "$OUT/toml/new.toml" | diff "$OUT/toml/a" - || fail "$2 is not what alat/ke_toml.gd makes of $1"
}
for body in alat/tubuh/*.cfg; do same "$body" "crates/core/src/body/$(basename "$body" .cfg).toml"; done
for folder in sumber/*/; do same "${folder}character.cfg" "${folder}character.toml"; done

cargo build --release --locked || fail "cargo build"
files=
for id in $CAST; do
	target/release/bonekit build "sumber/$id" -o "$OUT/$id.bonekit" || fail "$id does not build"
	target/release/bonekit build "sumber/$id" -o "$OUT/again" >/dev/null && cmp "$OUT/$id.bonekit" "$OUT/again" || fail "$id differs between two builds"
	files="$files $PWD/$OUT/$id.bonekit"
done
# Folders from version 1 of the tool still work: converted, then built as they are.
for id in kirana_v1 oren_v1; do
	mkdir -p "$OUT/v1/$id" && cp "uji/v1/$id/drawing.svg" "$OUT/v1/$id/"
	"$G" --headless --path . -s alat/ke_toml.gd -- "uji/v1/$id/character.cfg" "$OUT/v1/$id/character.toml" >"$OUT/log" 2>&1 || { cat "$OUT/log"; fail "$id cannot be converted"; }
	target/release/bonekit build "$OUT/v1/$id" -o "$OUT/$id.bonekit" || fail "$id does not build"
	files="$files $PWD/$OUT/$id.bonekit"
done

# Compares in Godot; a script error there also counts as a failure.
godot() {
	"$G" "$@" 2>&1 | tee "$OUT/log" | grep -v '^$\|^Godot Engine'
	grep -q '^ok' "$OUT/log" && ! grep -q '^FAIL\|SCRIPT ERROR' "$OUT/log"
}

# Builds Kirana with one fault, which the comparison has to notice. This keeps its limits from being loosened unseen.
#   must_fail <data or gambar> <what> <file> <sed arguments>
must_fail() {
	how=$1 what=$2 file=$3; shift 3
	rm -rf "$OUT/salah" && mkdir -p "$OUT/salah" && cp -R sumber/kirana "$OUT/salah/sumber"
	sed "$@" "sumber/kirana/$file" >"$OUT/salah/sumber/$file"
	cmp -s "sumber/kirana/$file" "$OUT/salah/sumber/$file" && fail "the fault was not made: $what"
	target/release/bonekit build "$OUT/salah/sumber" -o "$OUT/salah/kirana.bonekit" >/dev/null || fail "the fault does not build: $what"
	[ "$how" = data ] && set -- --headless || set -- --rendering-method gl_compatibility
	"$G" "$@" --path . -s uji/banding.gd -- "$how" "$OUT/salah" kirana >"$OUT/log" 2>&1
	grep -q '^FAIL  kirana \(equals\|looks\)' "$OUT/log" || { cat "$OUT/log"; fail "the comparison did not notice: $what"; }
	echo "ok    noticed: $what$(sed -n 's/^FAIL  kirana looks.*: \([0-9.]*% of the sheet\).*/, \1/p' "$OUT/log")"
}
# shellcheck disable=SC2086
{
	godot --headless --path . -s uji/banding.gd -- data "$OUT" $CAST || fail "numbers differ from acuan/"
	godot --headless --path . --fixed-fps 60 -s uji/cek.gd -- $files || fail "behaviour"
	must_fail data "a colour 4 of 255 off" drawing.svg 's/#EDA873/#EDAC73/'
	if [ "$1" = --gambar ]; then
		godot --path . --rendering-method gl_compatibility -s uji/banding.gd -- gambar "$OUT" $CAST || fail "pictures differ from acuan/, see $OUT/*.webp"
		must_fail gambar "the pupils gone" drawing.svg '/<g id="pupil">/,/<\/g>/s/<path.*/<circle r="0.1"\/>/'
		must_fail gambar "the headband over its knot" character.toml -e '/^band = /{h;d;}' -e '/^tie = /G'
		must_fail gambar "the headband 6 units lower" character.toml 's/^band = { bone = "head" }/band = { bone = "head", shift = [0, 6] }/'
	fi
}
echo "RUST OK"
