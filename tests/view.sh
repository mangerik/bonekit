#!/bin/sh
# Checks <bonekit-view>, the player as one line of HTML, in the engines of Chrome, Safari and Firefox, see
# tests/view/check.mjs. No window opens. Needs Node 22 or newer, and the network once, for Playwright and its browsers.
#   tests/view.sh [chromium] [webkit] [firefox]     all three without a name
cd "$(dirname "$0")/.." || exit 1
OUT="$PWD/target/view"
tools/build-player.sh || exit 1
cargo build -q --release --locked -p bonekit-cli || exit 1
# The button, the slider and the pages are those that the guide prints.
node tests/view/printed.mjs "$OUT/made" || exit 1
target/release/bonekit build "$OUT/made/send" "$OUT/made/volume" -o "$OUT/made" || exit 1
# Things with every kind of state, one that is still and one that goes on, things that answer by themselves, and one that
# follows the pointer, and one that goes with numbers.
node tests/view/states.mjs "$OUT/made" && target/release/bonekit build "$OUT/made/all" "$OUT/made/busy" "$OUT/made/acts" "$OUT/made/again" "$OUT/made/eye" "$OUT/made/dial" -o "$OUT/made" || exit 1
for one in _mascot:pip _switch:light _loader:loader; do target/release/bonekit build "characters/${one%:*}" -o "$OUT/made/${one#*:}.bonekit" || exit 1; done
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
