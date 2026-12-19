#!/bin/sh
# Builds the player for web pages into target/player/: bonekit.js and bonekit.wasm, which belong side by side.
# Needs nothing but Rust with its target for the browser: rustup target add wasm32-unknown-unknown
cd "$(dirname "$0")/.." || exit 1
. tests/jobs.sh
CARGO="${CARGO:-cargo}"
OUT=target/player
$CARGO build --locked --profile web -p bonekit-web --target wasm32-unknown-unknown || { echo "PLAYER FAILED"; exit 1; }
mkdir -p "$OUT" && cp target/wasm32-unknown-unknown/web/bonekit_web.wasm "$OUT/bonekit.wasm" && cp crates/web/bonekit.js "$OUT/" || exit 1
echo "$OUT: $(cat "$OUT"/bonekit.* | wc -c | tr -d ' ') bytes, $(for f in "$OUT"/bonekit.*; do gzip -9 -c "$f"; done | wc -c | tr -d ' ') with gzip"
