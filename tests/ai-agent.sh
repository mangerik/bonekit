#!/bin/sh
# Lets the real opencode, as `bonekit-ai` pins it, work with the fake gateway, see tests/ai/agent.mjs. No account, no
# model, and nothing of yours: it runs in a folder of its own under the temporary folder of the system, and a sandbox shuts
# it off from the rest. Only on macOS. Needs Node 22 or newer, and the network once: the release of opencode is kept in
# target/opencode/.
cd "$(dirname "$0")/.." || exit 1
[ "$(uname)" = Darwin ] || { echo "only on macOS"; exit 1; }
. tests/jobs.sh
case "$(uname -m)" in
	arm64) FILE=opencode-darwin-arm64.zip ;;
	*) FILE=opencode-darwin-x64-baseline.zip ;;
esac
FROM=$(sed -n 's/^const FROM: &str = "\(.*\)";$/\1/p' crates/ai/src/agent.rs)
mkdir -p target/opencode || exit 1
# `bonekit-ai` compares its checksum before anything runs it.
[ -f "target/opencode/$FILE" ] || { curl -fL --proto '=https' -o "target/opencode/$FILE.part" "$FROM/$FILE" && mv "target/opencode/$FILE.part" "target/opencode/$FILE"; } || exit 1
cargo build --release --locked -p bonekit-cli || exit 1
CARGO_TARGET_DIR="$PWD/target/ai" cargo build --locked --manifest-path crates/ai/Cargo.toml || exit 1
# What listens on this computer already: the sandbox shuts it.
LISTENING="$(/usr/sbin/netstat -an -p tcp | awk '/LISTEN/ { n = split($4, a, "."); print a[n] }' | sort -un)"
export LISTENING
node --test-name-pattern='^the real agent' tests/ai/check.mjs target/ai/debug/bonekit-ai "target/opencode/$FILE" target/release/bonekit || exit 1
echo "AI AGENT OK"
