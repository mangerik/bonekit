#!/bin/sh
# Lets `bonekit-ai update` look for a newer version of the editor, fetch it and put it in the place of a stand-in, see
# tests/update/check.mjs. It is built with the address of a server on this computer and with a key that is worth nothing.
# No network, and no editor of the person is touched. Needs Node 22 or newer.
cd "$(dirname "$0")/.." || exit 1
. tests/update/build.sh
# Apart from the usual one, or each would build the other one anew.
target="${CARGO_TARGET_DIR:-$PWD/target/ai}/for-updates"
cargo build --locked --manifest-path crates/ai/Cargo.toml --target-dir "$target" || exit 1
node --test-reporter=spec --test-timeout=60000 tests/update/check.mjs "$target/debug/bonekit-ai" || exit 1
echo "UPDATE OK"
