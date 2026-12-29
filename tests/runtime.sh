#!/bin/sh
# What the runtime of the addon does in a game, tick by tick, in tests/runtime/. Every other runtime is held against these
# files, see docs/runtime-spec.md.
#   tests/runtime.sh            lets Godot play it all again and fails when it differs from tests/runtime/
#   tests/runtime.sh --write    writes tests/runtime/ anew. Do this only after a change of behaviour that is meant.
cd "$(dirname "$0")/.." || exit 1
. tests/jobs.sh
G="${GODOT:-/opt/homebrew/bin/godot}"
OUT="$PWD/target/runtime"
fail() { echo "RUNTIME DIFFERS: $1"; exit 1; }
godot() { "$G" --headless --path godot --fixed-fps 60 -s ../tests/runtime.gd -- "$@"; }

[ -d godot/.godot ] || "$G" --headless --path godot --import >/dev/null 2>&1
rm -rf "$OUT" && mkdir -p "$OUT" || exit 1
started=0
# Runs Godot beside the others, as many at once as tests/jobs.sh allows.
beside() {
	log=$1; shift
	godot "$@" >"$OUT/$log.log" 2>&1 &
	started=$((started + 1))
	[ $((started % GODOT_JOBS)) = 0 ] && wait
}
# These templates have no place among the characters of the demo game.
cargo build -q --release --locked -p bonekit-cli || fail "bonekit does not build"
for id in _mascot _switch _loader; do target/release/bonekit build characters/$id -o target/runtime/$id.bonekit >/dev/null || fail "characters/$id does not build"; done
tests/states.sh target/runtime/_states && target/release/bonekit build target/runtime/_states -o target/runtime/_states.bonekit >/dev/null || fail "tests/states.toml does not build"
tests/states.sh target/runtime/_values tests/values.toml && target/release/bonekit build target/runtime/_values -o target/runtime/_values.bonekit >/dev/null || fail "tests/values.toml does not build"
tests/fades.sh target/runtime || fail "tests/fades.toml does not build"
for file in godot/characters/*.bonekit target/runtime/_*.bonekit; do beside "$(basename "$file")" write "$OUT/new" "$PWD/$file"; done
beside fault fault "$OUT/fault" "$PWD/godot/characters/naga.bonekit"
wait
grep "ERROR" "$OUT"/*.log && fail "Godot reports errors"
if [ "$1" = --write ]; then
	rm -rf tests/runtime && cp -R "$OUT/new" tests/runtime && du -sh tests/runtime
	exit
fi
godot compare "$PWD/tests/runtime" "$OUT/new" || fail "run tests/runtime.sh --write if the change is meant, and follow it in docs/runtime-spec.md"
# One speed that is wrong by 2 percent has to be noticed.
mkdir "$OUT/one" && cp tests/runtime/naga.txt "$OUT/one/" || exit 1
godot compare "$OUT/one" "$OUT/fault" >/dev/null && fail "a wrong running speed is not noticed"
echo "RUNTIME OK"
