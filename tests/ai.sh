#!/bin/sh
# Lets `bonekit-ai` work with the fake gateway, see tests/ai/check.mjs. No account, no model, and no network but this
# computer's own. It never touches the Keychain or another place for passwords: the token is in a folder in target/.
# Needs Node 22 or newer.
cd "$(dirname "$0")/.." || exit 1
. tests/jobs.sh
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target/ai}"
AI="--locked --manifest-path crates/ai/Cargo.toml"
cargo fmt --check --manifest-path crates/ai/Cargo.toml || exit 1
cargo clippy --all-targets $AI -- -D warnings || exit 1
cargo test $AI || exit 1
cargo build $AI || exit 1
node tests/ai/check.mjs "$CARGO_TARGET_DIR/debug/bonekit-ai" || exit 1
echo "AI OK"
