#!/bin/sh
# Builds the Rust core for this computer and holds it against the runtime in GDScript: against
# tests/runtime/ tick by tick, and in every check of tests/check.gd. It plays in a copy of godot/, target/core/godot, so the
# other scripts here go on without the core.
#   tests/core.sh            ends in CORE OK
#   tests/core.sh --pictures also compares the pictures of both. Opens a window
#   tests/core.sh build      only makes that copy
cd "$(dirname "$0")/.." || exit 1
. tests/jobs.sh
G="${GODOT:-/opt/homebrew/bin/godot}"
TOP=target/core
fail() { echo "CORE FAILED: $1"; exit 1; }
godot() { "$G" --headless --path $TOP/godot --fixed-fps 60 "$@"; }

rm -rf $TOP && mkdir -p $TOP && cp -R godot $TOP/ && rm -rf $TOP/godot/.godot $TOP/godot/addons/bonekit/core || fail "cannot write to $TOP"
# The scripts look for each other beside the project.
ln -s "$PWD/tests" "$PWD/docs" "$PWD/target" $TOP/ || fail "cannot write to $TOP"
OUT=$TOP/godot/addons/bonekit/core tools/build-core.sh || fail "no library"
godot --import >$TOP/log 2>&1 || { cat $TOP/log; fail "Godot does not import the project"; }
grep "ERROR" $TOP/log && fail "Godot does not import the project"
[ "$1" = build ] && exit 0
cargo build -q --release --locked -p bonekit-cli || fail "bonekit does not build"
for id in _mascot _switch _loader; do target/release/bonekit build characters/$id -o $TOP/$id.bonekit >/dev/null || fail "characters/$id does not build"; done
tests/states.sh $TOP/_states && target/release/bonekit build $TOP/_states -o $TOP/_states.bonekit >/dev/null || fail "tests/states.toml does not build"
tests/states.sh $TOP/_values tests/values.toml && target/release/bonekit build $TOP/_values -o $TOP/_values.bonekit >/dev/null || fail "tests/values.toml does not build"
tests/fades.sh $TOP || fail "tests/fades.toml does not build"
godot -s ../tests/core.gd -- "$PWD/tests/runtime" "$PWD"/godot/characters/*.bonekit "$PWD"/$TOP/_*.bonekit >$TOP/log 2>&1
result=$?
grep -v "^Godot Engine\|^Initialize\|^$" $TOP/log
[ $result = 0 ] && ! grep -q "ERROR" $TOP/log || fail "the Rust core does something else than the runtime in GDScript"
BONEKIT_RUNTIME=rust godot -s ../tests/check.gd -- "$PWD"/godot/characters/*.bonekit "$PWD"/$TOP/_*.bonekit >$TOP/log 2>&1
result=$?
grep -E "^FAIL|^      |ERROR|^ALL OK" $TOP/log
[ $result = 0 ] && ! grep -q "ERROR" $TOP/log || fail "a check of tests/check.gd"
if [ "$1" = --pictures ]; then
	for runtime in gdscript rust; do
		mkdir $TOP/$runtime && BONEKIT_RUNTIME=$runtime "$G" --path $TOP/godot --rendering-method gl_compatibility --fixed-fps 60 -s ../tests/pictures.gd -- "$PWD/$TOP/$runtime" "$PWD"/godot/characters/*.bonekit "$PWD/$TOP/_ghost.bonekit" >$TOP/log 2>&1 || { cat $TOP/log; fail "no pictures"; }
	done
	godot -s ../tests/pictures.gd -- compare "$PWD/$TOP/gdscript" "$PWD/$TOP/rust" | grep -E "^(ok|FAIL)" | tee $TOP/log
	grep -q "^ok" $TOP/log && ! grep -q FAIL $TOP/log || fail "the pictures differ"
fi
echo "CORE OK"
