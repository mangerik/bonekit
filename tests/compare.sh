#!/bin/sh
# Compares the characters with the prototype. See tests/README.md. How they behave is checked by tests/check.sh.
#   tests/compare.sh               numbers, without a window
#   tests/compare.sh --pictures    also compares pictures of every clip (opens a window)
cd "$(dirname "$0")/.." || exit 1
. tests/jobs.sh
G="${GODOT:-/opt/homebrew/bin/godot}"
# Characters that passed once. They stay in this list for good.
CAST="_template kirana oren gupala raka"
OUT=target/check
fail() { echo "RUST CHECK FAILED: $1"; exit 1; }

[ -d godot/.godot ] || "$G" --headless --path godot --import >/dev/null 2>&1
mkdir -p "$OUT"
cargo build --release --locked -p bonekit-cli || fail "cargo build"
for id in $CAST; do
	target/release/bonekit build "characters/$id" -o "$OUT/$id.bonekit" || fail "$id does not build"
done

# Compares in Godot; a script error there also counts as a failure.
godot() {
	"$G" "$@" 2>&1 | tee "$OUT/log" | grep -v '^$\|^Godot Engine'
	grep -q '^ok' "$OUT/log" && ! grep -q '^FAIL\|SCRIPT ERROR' "$OUT/log"
}

# Builds Kirana with one fault, which the comparison has to notice. This keeps its limits from being loosened unseen.
#   must_fail <data or pictures> <what> <file> <sed arguments>
must_fail() {
	how=$1 what=$2 file=$3; shift 3
	rm -rf "$OUT/fault" && mkdir -p "$OUT/fault" && cp -R characters/kirana "$OUT/fault/source"
	sed "$@" "characters/kirana/$file" >"$OUT/fault/source/$file"
	cmp -s "characters/kirana/$file" "$OUT/fault/source/$file" && fail "the fault was not made: $what"
	target/release/bonekit build "$OUT/fault/source" -o "$OUT/fault/kirana.bonekit" >/dev/null || fail "the fault does not build: $what"
	[ "$how" = data ] && set -- --headless || set -- --rendering-method gl_compatibility
	"$G" "$@" --path godot -s ../tests/compare.gd -- "$how" "$PWD/$OUT/fault" kirana >"$OUT/log" 2>&1
	grep -q '^FAIL  kirana \(equals\|looks\)' "$OUT/log" || { cat "$OUT/log"; fail "the comparison did not notice: $what"; }
	echo "ok    noticed: $what$(sed -n 's/^FAIL  kirana looks.*: \([0-9.]*% of the sheet\).*/, \1/p' "$OUT/log")"
}
# shellcheck disable=SC2086
{
	godot --headless --path godot -s ../tests/compare.gd -- data "$PWD/$OUT" $CAST || fail "numbers differ from tests/reference/"
	must_fail data "a colour 4 of 255 off" drawing.svg 's/#EDA873/#EDAC73/'
	if [ "$1" = --pictures ]; then
		godot --path godot --rendering-method gl_compatibility -s ../tests/compare.gd -- pictures "$PWD/$OUT" $CAST || fail "pictures differ from tests/reference/, see $OUT/*.webp"
		must_fail pictures "the pupils gone" drawing.svg '/<g id="pupil">/,/<\/g>/s/<path.*/<circle r="0.1"\/>/'
		must_fail pictures "the headband over its knot" character.toml -e '/^band = /{h;d;}' -e '/^tie = /G'
		must_fail pictures "the headband 6 units lower" character.toml 's/^band = { bone = "head" }/band = { bone = "head", shift = [0, 6] }/'
	fi
}
echo "RUST OK"
