#!/bin/sh
# The reference data in acuan/, made from the tag prototype-v2. See docs/acuan.md.
#   uji/acuan.sh            makes it again and fails when it differs from acuan/
#   uji/acuan.sh --tulis    writes acuan/ anew, pictures too (opens a window)
cd "$(dirname "$0")/.." || exit 1
G="${GODOT:-/opt/homebrew/bin/godot}"
TAG=prototype-v2
TMP="$(mktemp -d)" || exit 1
trap 'rm -rf "$TMP"' EXIT
trap 'exit 1' INT TERM

mkdir "$TMP/proyek" "$TMP/acuan"
git archive "$TAG" project.godot alat sumber karakter/runtime >"$TMP/tag.tar" || { echo "The tag $TAG is missing: git fetch origin tag $TAG"; exit 1; }
tar -xf "$TMP/tag.tar" -C "$TMP/proyek" || exit 1
mkdir "$TMP/proyek/uji"
cp uji/acuan.gd uji/acuan_build.gd "$TMP/proyek/uji/"
"$G" --headless --path "$TMP/proyek" --import >"$TMP/log" 2>&1
"$G" --headless --path "$TMP/proyek" -s uji/acuan.gd -- tulis "$TMP/acuan" >"$TMP/log" 2>&1
if [ $? != 0 ] || grep -q "ERROR" "$TMP/log"; then cat "$TMP/log"; echo "REFERENCE FAILED"; exit 1; fi

if [ "$1" = --tulis ]; then
	"$G" --path "$TMP/proyek" --rendering-method gl_compatibility -s uji/acuan.gd -- gambar "$TMP/acuan" || exit 1
	rm -rf acuan && cp -R "$TMP/acuan" acuan && touch acuan/.gdignore && du -sh acuan
	exit
fi
if "$G" --headless --path "$TMP/proyek" -s uji/acuan.gd -- banding "$PWD/acuan" "$TMP/acuan"; then echo "REFERENCE OK"; else echo "REFERENCE DIFFERS"; exit 1; fi
