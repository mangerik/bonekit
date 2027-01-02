#!/bin/bash
# text.sh <packed bonekit> <folder of the results>: `bonekit text` from a terminal, and a component with words, dashes and a faded group that is built.
set -eo pipefail; b=$1 o=$2; mkdir -p "$o"; "$b" --version; d=$o/worded; mkdir -p "$d"; cp smoke/worded.svg "$d/drawing.svg"; cp smoke/worded.toml "$d/character.toml"
"$b" text "$d" "Buy now" --id label --at 160,112 --align center --size 34 --font Fredoka --weight 600 --fill "#FFFFFF" --into words
grep -q 'data-text="Buy now"' "$d/drawing.svg"; cp "$d/drawing.svg" was.svg
"$b" text "$d" "Sold out" --id label; grep -q 'data-text="Sold out"' "$d/drawing.svg"; "$b" text "$d" --id label --size 30
no() { local w=$1; shift; cp "$d/drawing.svg" is.svg; if "$b" text "$d" "$@" >no.txt 2>&1; then cat no.txt; echo "::error::not refused: $w"; exit 1; fi; cmp is.svg "$d/drawing.svg"; echo "ok    refused, $w: $(head -1 no.txt)"; }
no "a letter that no font has" "日本" --id other --at 20,20 --size 20; no "a colour that is none" "Hello" --id other --at 20,20 --size 20 --fill "red;display:none"; no "far away" "Hello" --id other --at 1e300,0 --size 20
"$b" text "$d" "Sold out" --id label --size 34 >/dev/null; "$b" text "$d" "Buy now" --id label; cmp was.svg "$d/drawing.svg" && echo "ok    the first words again: byte for byte the first drawing"
"$b" check "$d"; "$b" build "$d" -o "$o/worded.bonekit"; python3 -c "import hashlib,sys; [print(hashlib.sha256(open(f,'rb').read()).hexdigest(), f) for f in sys.argv[1:]]" "$d/drawing.svg" "$o/worded.bonekit" || true; echo "ok    bonekit text"
