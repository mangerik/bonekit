#!/bin/sh
# Checks everything but the likeness to the prototype, which is tests/compare.sh. Builds every folder in characters/ twice,
# compares it with godot/characters/, builds old folders, then drives all of them in Godot. Folders that start with "_" are
# examples and have no place there.
cd "$(dirname "$0")/.." || exit 1
. tests/jobs.sh
G="${GODOT:-/opt/homebrew/bin/godot}"
OUT=target/check
fail() { echo "CHECK FAILED: $1"; exit 1; }

ignored="$(git ls-files -ci --exclude-standard 2>/dev/null)"
[ -z "$ignored" ] || fail "in git, although .gitignore keeps it out: $ignored"
cargo build --release --locked -p bonekit-cli || fail "cargo build"
# The addon is downloaded by itself, so it carries its own copies.
for licence in LICENSE-MIT LICENSE-APACHE; do cmp "$licence" "godot/addons/bonekit/$licence" || fail "godot/addons/bonekit/$licence differs from $licence"; done
mkdir -p "$OUT"
"$G" --headless --path godot --import >"$OUT/log" 2>&1
grep "ERROR" "$OUT/log" && fail "Godot does not import the project"
# The Rust player has to move every character as the runtime in the addon does right now, not only as it did in tests/play/.
tests/play.sh "$PWD/$OUT/play" >"$OUT/log" 2>&1
BONEKIT_PLAYED="$PWD/$OUT/play" cargo test -q --locked -p bonekit-play >"$OUT/log" 2>&1 || { cat "$OUT/log"; fail "crates/play moves characters in another way than Godot"; }
# And that runtime has to do in a game what docs/runtime-spec.md and tests/runtime/ say.
tests/runtime.sh >"$OUT/log" 2>&1 || { cat "$OUT/log"; fail "the addon differs from tests/runtime/"; }
set --
for folder in characters/*/; do
	id="$(basename "$folder")"
	target/release/bonekit build "characters/$id" -o "$OUT/$id.bonekit" || fail "$id does not build"
	target/release/bonekit build "characters/$id" -o "$OUT/again.bonekit" >/dev/null && cmp "$OUT/$id.bonekit" "$OUT/again.bonekit" || fail "$id differs between two builds"
	case "$id" in _*) ;; *) cmp "$OUT/$id.bonekit" "godot/characters/$id.bonekit" || fail "godot/characters/$id.bonekit is old, run bonekit build characters/$id -o godot/characters" ;; esac
	set -- "$@" "$PWD/$OUT/$id.bonekit"
done
# No example has lasting states of every kind, reactions and marks.
tests/states.sh "$OUT/_states" && target/release/bonekit build "$OUT/_states" -o "$OUT/_states.bonekit" || fail "tests/states.toml does not build"
set -- "$@" "$PWD/$OUT/_states.bonekit"
# Folders from version 1 of the tool still work: converted, then built as they are.
for id in kirana_v1 oren_v1; do
	mkdir -p "$OUT/v1/$id" && cp "tests/old-format/$id/drawing.svg" "$OUT/v1/$id/"
	"$G" --headless -s tools/to_toml.gd -- "tests/old-format/$id/character.cfg" "$OUT/v1/$id/character.toml" >"$OUT/log" 2>&1 || { cat "$OUT/log"; fail "$id cannot be converted"; }
	target/release/bonekit build "$OUT/v1/$id" -o "$OUT/$id.bonekit" || fail "$id does not build"
	set -- "$@" "$PWD/$OUT/$id.bonekit"
done
# An own clip that is called like an attack is none, and is checked like every other own clip.
mkdir -p "$OUT/like_attack" && cp characters/_template/drawing.svg "$OUT/like_attack/" || fail "cannot write to $OUT"
{ cat characters/_template/character.toml; printf '\n[clip.attack_big]\nhead = [[0.0, 0.0], [0.5, 20.0], [1.0, 0.0]]\n'; } >"$OUT/like_attack/character.toml"
target/release/bonekit build "$OUT/like_attack" -o "$OUT/like_attack.bonekit" || fail "like_attack does not build"
set -- "$@" "$PWD/$OUT/like_attack.bonekit"
# A script that fails goes on without what it should have done, and its checks may never have run.
"$G" --headless --path godot --fixed-fps 60 -s ../tests/check.gd -- "$@" 2>&1 | tee "$OUT/log"
grep -q "ERROR" "$OUT/log" && { grep -A4 "ERROR" "$OUT/log" | head -20; fail "Godot reports errors"; }
grep -q "^ALL OK$" "$OUT/log" || fail "tests/check.gd"
