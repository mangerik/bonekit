#!/bin/sh
# Builds the player for web pages into target/player/: bonekit.js and bonekit.wasm, which belong side by side.
# Needs nothing but Rust with its target for the browser: rustup target add wasm32-unknown-unknown
cd "$(dirname "$0")/.." || exit 1
. tests/jobs.sh
CARGO="${CARGO:-cargo}"
OUT=target/player
# Rust 1.100 keeps the names of all functions in the file, in spite of `strip`, once a profile treats crates differently.
$CARGO rustc --locked --profile web -p bonekit-web --target wasm32-unknown-unknown -- -C link-arg=--strip-all || { echo "PLAYER FAILED"; exit 1; }
mkdir -p "$OUT" && cp target/wasm32-unknown-unknown/web/bonekit_web.wasm "$OUT/bonekit.wasm" || exit 1
# Without the notes for whoever works on it, which are a sixth of the file. Those at its top and those for editors stay.
awk '!NF { top = 1 } !top || !/^[ \t]*\/\//' crates/web/bonekit.js > "$OUT/bonekit.js" || exit 1
SIZE=$(for f in "$OUT"/bonekit.*; do gzip -9 -c "$f"; done | wc -c | tr -d ' ')
echo "$OUT: $(cat "$OUT"/bonekit.* | wc -c | tr -d ' ') bytes, $SIZE with gzip"
# What a visitor waits for before anything moves. Whoever needs more has to take something out.
[ "$SIZE" -le 165000 ] || { echo "PLAYER FAILED: more than 165 KB with gzip"; exit 1; }
