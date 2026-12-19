#!/bin/sh
# Lets the official TypeScript clients of the Model Context Protocol talk to `bonekit mcp`, see tests/mcp/check.mjs.
# Needs Node 22 or newer, and the network once: the clients are downloaded into target/mcp/.
cd "$(dirname "$0")/.." || exit 1
. tests/jobs.sh
OUT="$PWD/target/mcp"
cargo build --release --locked -p bonekit-cli || exit 1
mkdir -p "$OUT" && cp tests/mcp/* "$OUT/" || exit 1
# Runs no scripts of the packages.
(cd "$OUT" && npm ci --ignore-scripts --no-audit --no-fund) || exit 1
rm -rf "$OUT/project"
node "$OUT/check.mjs" "$PWD/target/release/bonekit" "$OUT/project"
