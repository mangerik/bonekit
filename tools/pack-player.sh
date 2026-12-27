#!/bin/sh
# Builds the player for web pages and packs it into dist/bonekit-web-player.zip, so that nobody needs Rust for it. With it
# go the licences of what is inside, and an example page with Pip, the mascot of the template. Needs what
# tools/build-player.sh needs. tests/web-player.sh uses the finished file.
cd "$(dirname "$0")/.." || exit 1
set -e
. tools/paths.sh
top=target/web-player
folder="$top/bonekit-web-player"
rm -rf "$top" dist/bonekit-web-player.zip
mkdir -p "$folder" dist
tools/build-player.sh
cp target/player/bonekit.js target/player/bonekit.wasm crates/web/example/index.html crates/web/NOTICES.txt LICENSE-MIT LICENSE-APACHE "$folder/"
sed "s/@VERSION@/$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)/g" crates/web/example/README.txt >"$folder/README.txt"
cargo run -q --release --locked -p bonekit-cli -- build characters/_mascot -o "$folder/pip.bonekit"
clean "$folder"/*
(cd "$top" && zip -qrX ../../dist/bonekit-web-player.zip bonekit-web-player)
ls -l "$folder" dist
