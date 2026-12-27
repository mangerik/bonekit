#!/bin/sh
# Builds the player for web pages into target/player/: bonekit.js and bonekit.wasm, which belong side by side.
# Needs nothing but Rust with its target for the browser: rustup target add wasm32-unknown-unknown
# tools/pack-player.sh makes of it the file that a person fetches.
cd "$(dirname "$0")/.." || exit 1
. tests/jobs.sh
. tools/paths.sh
CARGO="${CARGO:-cargo}"
OUT=target/player
BUILT=target/wasm32-unknown-unknown/web/bonekit_web.wasm
# Nobody shall take those from before for the new ones.
rm -f "$OUT/bonekit.js" "$OUT/bonekit.wasm"
CARGO_ENCODED_RUSTFLAGS="$(hidden)" && export CARGO_ENCODED_RUSTFLAGS || exit 1
# Rust 1.100 keeps the names of all functions in the file, in spite of `strip`, once a profile treats crates differently.
$CARGO rustc --locked --profile web -p bonekit-web --target wasm32-unknown-unknown -- -C link-arg=--strip-all || { echo "PLAYER FAILED"; exit 1; }
clean "$BUILT" || { echo "PLAYER FAILED: it names a folder of this computer"; exit 1; }
mkdir -p "$OUT" && cp "$BUILT" "$OUT/bonekit.wasm" || exit 1
# Without the notes for whoever works on it, which are a sixth of the file. Those at its top and those for editors stay.
{
	echo "// Bonekit $(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)"
	awk '!NF { top = 1 } !top || !/^[ \t]*\/\//' crates/web/bonekit.js
} > "$OUT/bonekit.js" || exit 1
SIZE=$(for f in "$OUT"/bonekit.*; do gzip -9 -c "$f"; done | wc -c | tr -d ' ')
echo "$OUT: $(cat "$OUT"/bonekit.* | wc -c | tr -d ' ') bytes, $SIZE with gzip"
# What a visitor waits for before anything moves. Whoever needs more has to take something out.
[ "$SIZE" -le 165000 ] || { echo "PLAYER FAILED: more than 165 KB with gzip"; exit 1; }
