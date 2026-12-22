#!/bin/sh
# Lets the editor talk to an agent that stands on the official library of the Agent Client Protocol, see
# tests/acp/agent.mjs. No AI and no account. Needs Node 22 or newer, and the network once: the library is downloaded into
# target/acp/. Then it cuts the films of tests/films/ in the chat with the real `bonekit`, and
# paints every screen of the chat.
cd "$(dirname "$0")/.." || exit 1
. tests/jobs.sh
OUT="$PWD/target/acp"
mkdir -p "$OUT" && cp tests/acp/* "$OUT/" || exit 1
# Runs no scripts of the packages.
(cd "$OUT" && npm ci --ignore-scripts --no-audit --no-fund) || exit 1
cargo build --release --locked -p bonekit-cli || exit 1
export BONEKIT_PROGRAM="$PWD/target/release/bonekit"
export FILM="$PWD/tests/films/square-h264.mp4" SKETCH="$PWD/editor/icon/icon.png"
cd editor || exit 1
cargo build --locked --example stand_in || exit 1
export BONEKIT_OFFICIAL_AGENT="\"$(command -v node)\" \"$OUT/agent.mjs\""
cargo test --locked --test chat -- --ignored --exact talks_to_the_official_library cuts_a_real_film paints_every_other_screen | tee "$OUT/said"
grep -q '^test result: ok. 3 passed' "$OUT/said" || exit 1
echo "ACP OK"
