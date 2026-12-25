#!/bin/sh
# The reference data in tests/reference/, made from the tag prototype-v2. See tests/README.md.
#   tests/reference.sh            makes it again and fails when it differs from tests/reference/
#   tests/reference.sh --write    writes tests/reference/ anew, pictures too (opens a window)
cd "$(dirname "$0")/.." || exit 1
G="${GODOT:-/opt/homebrew/bin/godot}"
TAG=prototype-v2
TMP="$(mktemp -d)" || exit 1
trap 'rm -rf "$TMP"' EXIT
trap 'exit 1' INT TERM

mkdir "$TMP/project" "$TMP/reference"
git archive "$TAG" project.godot alat sumber karakter/runtime >"$TMP/tag.tar" || { echo "The tag $TAG is missing: git fetch origin tag $TAG"; exit 1; }
tar -xf "$TMP/tag.tar" -C "$TMP/project" || exit 1
mkdir "$TMP/project/tests"
# The smallest example and its parts have English names now.
mv "$TMP/project/sumber/_contoh" "$TMP/project/sumber/_template"
for file in drawing.svg character.cfg; do
	sed -i.old "s/lengan_jauh/arm_far/g;s/lengan_dekat/arm_near/g;s/kaki_jauh/leg_far/g;s/kaki_dekat/leg_near/g;s/lengan/arm/g;s/kaki/leg/g;s/badan/body/g;s/kepala/head/g;s/rambut/hair/g;" "$TMP/project/sumber/_template/$file" || exit 1
done
# The neck is newer than the tag.
drawing="$TMP/project/sumber/_template/drawing.svg"
neck="$(grep '<path id="neck"' characters/_template/drawing.svg)" || exit 1
awk -v neck="$neck" '{ print } /^<g id="body"/ { print neck }' "$drawing" >"$TMP/drawing.svg" && mv "$TMP/drawing.svg" "$drawing" || exit 1
# Kirana was changed after the tag: her far hand in "top", her eyes in "wave", and the clip "test". A section that comes
# twice adds to the first one.
cat >>"$TMP/project/sumber/kirana/character.cfg" <<END || exit 1

[top]
af_h=-42.0

[clip.wave]
look=[[0.0, Vector2(0.2, 0)], [0.2, Vector2(0.1, -0.1)], [0.24, Vector2(0.15, -0.4)], [1.5, Vector2(0.1, -0.1)], [1.7, Vector2(0.2, 0)]]
lid=[[0.0, 0.1], [0.24, 0.0], [0.3, 0.0], [0.5, 1.0], [0.95, 1.0], [1.1, 0.0], [1.7, 0.1]]

[clip.test]
length=1.0
ln.foot=[[0.0, Vector2(-6, 3)], [0.06, Vector2(-6, 3), 0.35], [1.0, Vector2(0, 0), -1.8]]
sash_tail=[[0.0, [41, 0, -6]], [1.0, [4, 0, -6], -1.8]]
ln.roll=[[0.0, 0.0], [0.06, 0.0, 0.35], [1.0, 0.0, -1.8]]
hips=[[0.0, 0.4], [0.06, 52.0, -1.8], [1.0, 0.4, -1.8]]
head=[[0.0, 0.0], [0.16, -65.0, -1.8], [0.25, -63.0], [1.0, 0.0, -1.8]]
neck=[[0.0, 0.1], [0.25, -110.0, -1.8], [1.0, 0.1, -1.8]]
END
cp tests/reference.gd tests/reference_build.gd "$TMP/project/tests/"
"$G" --headless --path "$TMP/project" --import >"$TMP/log" 2>&1
"$G" --headless --path "$TMP/project" -s tests/reference.gd -- write "$TMP/reference" >"$TMP/log" 2>&1
if [ $? != 0 ] || grep -q "ERROR" "$TMP/log"; then cat "$TMP/log"; echo "REFERENCE FAILED"; exit 1; fi

if [ "$1" = --write ]; then
	"$G" --path "$TMP/project" --rendering-method gl_compatibility -s tests/reference.gd -- pictures "$TMP/reference" || exit 1
	rm -rf tests/reference && cp -R "$TMP/reference" tests/reference && du -sh tests/reference
	exit
fi
if "$G" --headless --path "$TMP/project" -s tests/reference.gd -- compare "$PWD/tests/reference" "$TMP/reference"; then echo "REFERENCE OK"; else echo "REFERENCE DIFFERS"; exit 1; fi
