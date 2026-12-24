#!/bin/sh
# Lets the editor work with the real `bonekit-ai` and the fake gateway, with the stand-in in the place of the agent, see
# editor/tests/service.rs. No account, no model, and no network but this computer's own; the token is in a temporary
# folder, never in the Keychain. Paints every state into editor/target/pictures/ai-*.png. Needs Node 22 or newer.
cd "$(dirname "$0")/.." || exit 1
. tests/jobs.sh
OWN="${CARGO_TARGET_DIR:-$PWD/target/ai}"
CARGO_TARGET_DIR="$OWN" cargo build --locked --manifest-path crates/ai/Cargo.toml || exit 1
export BONEKIT_AI="$OWN/debug/bonekit-ai"
cargo build --release --locked -p bonekit-cli || exit 1
SAID="$PWD/target/ai-editor"
export SHEET="$SAID.png"
target/release/bonekit look characters/kirana --clip attack -o "$SHEET" > "$SAID.txt" || exit 1
: > "$SAID.gateway"
node tests/gateway/fake.mjs > "$SAID.gateway" &
GATEWAY=$!
trap 'kill $GATEWAY' EXIT
until [ -s "$SAID.gateway" ]; do kill -0 $GATEWAY || exit 1; sleep 0.1; done
FAKE_GATEWAY=$(head -1 "$SAID.gateway")
export FAKE_GATEWAY
cd editor || exit 1
cargo build --locked --example stand_in || exit 1
# One after the other: the switches of the gateway are the same for all.
cargo test --locked --test service -- --ignored --test-threads 1 "$@" | tee "$SAID"
# One more on macOS, where the agent has a sandbox.
[ "$(uname)" = Darwin ] && ALL=11 || ALL=10
[ $# -gt 0 ] || grep -q "^test result: ok. $ALL passed" "$SAID" || exit 1
echo "AI EDITOR OK"
