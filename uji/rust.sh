#!/bin/sh
# Checks the characters made by the Rust compiler against the prototype. See docs/acuan.md.
#   uji/rust.sh             numbers, behaviour and import, without a window
#   uji/rust.sh --gambar    also compares pictures of every clip (opens a window)
cd "$(dirname "$0")/.." || exit 1
G="${GODOT:-/opt/homebrew/bin/godot}"
# Characters that passed once. They stay in this list for good.
CAST="_contoh"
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

# Compares in Godot; a script error there also counts as a failure.
godot() {
	"$G" "$@" 2>&1 | tee "$OUT/log" | grep -v '^$\|^Godot Engine'
	grep -q '^ok' "$OUT/log" && ! grep -q '^FAIL\|SCRIPT ERROR' "$OUT/log"
}
# shellcheck disable=SC2086
{
	godot --headless --path . -s uji/banding.gd -- data "$OUT" $CAST || fail "numbers differ from acuan/"
	godot --headless --path . --fixed-fps 60 -s uji/cek.gd -- $files || fail "behaviour"
	if [ "$1" = --gambar ]; then
		godot --path . --rendering-method gl_compatibility -s uji/banding.gd -- gambar "$OUT" $CAST || fail "pictures differ from acuan/, see $OUT/*.webp"
	fi
}
echo "RUST OK"
