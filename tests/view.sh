#!/bin/sh
# Checks <bonekit-view>, the player as one line of HTML, in the engines of Chrome, Safari and Firefox, see
# tests/view/check.mjs. No window opens. Needs Node 22 or newer, and the network once, for Playwright and its browsers.
#   tests/view.sh [chromium] [webkit] [firefox]     all three without a name
cd "$(dirname "$0")/.." || exit 1
OUT="$PWD/target/view"
tools/build-player.sh || exit 1
cargo build -q --release --locked -p bonekit-cli || exit 1
# The button is the one that the guide prints.
node tests/view/printed.mjs "$OUT/made" || exit 1
target/release/bonekit build "$OUT/made/send" -o "$OUT/made/send.bonekit" && target/release/bonekit build characters/_mascot -o "$OUT/made/pip.bonekit" || exit 1
cp tests/view/*.mjs tests/view/package*.json "$OUT/" && cd "$OUT" || exit 1
# Runs no scripts of the packages.
cmp -s package-lock.json node_modules/.for || { npm ci --ignore-scripts --no-audit --no-fund && cp package-lock.json node_modules/.for; } || exit 1
[ $# -gt 0 ] || set -- chromium webkit firefox
npx playwright-core install "$@" || exit 1
running=
for engine; do node check.mjs "$engine" "$OUT/../.." & running="$running $!"; done
failed=0
for one in $running; do wait "$one" || failed=1; done
[ $failed = 0 ] && echo "VIEW OK" || { echo "VIEW FAILED"; exit 1; }
