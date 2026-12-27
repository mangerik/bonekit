#!/bin/sh
# Takes dist/bonekit-web-player.zip, which tools/pack-player.sh makes, as a person does: unpacks it, serves the folder, looks
# at the example and clicks it, see tests/view/zip.mjs. No window opens. Needs what tests/view.sh needs.
#   tests/web-player.sh [chromium] [webkit] [firefox]     all three without a name
cd "$(dirname "$0")/.." || exit 1
. tests/engines.sh
top=target/view/unpacked
rm -rf "$top" && mkdir -p "$top" && unzip -q dist/bonekit-web-player.zip -d "$top" || exit 1
engines zip.mjs "$@" && echo "WEB PLAYER OK" || { echo "WEB PLAYER FAILED"; exit 1; }
