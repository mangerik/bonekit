#!/bin/bash
# gallery-mac.sh <arm64|intel> <what>: gallery.py on a Mac of GitHub with the editor from the disk image, and with an empty home folder.
set -eo pipefail
. smoke/config; f=bonekit-editor-macos-$1.dmg; app="/Applications/Bonekit Editor.app"; rm -rf in; gh release download "${TAG:-$NEW}" --repo "$GITHUB_REPOSITORY" --dir in --pattern "$f"; [ -z "$TAG" ] || gh release download "$TAG" --repo "$GITHUB_REPOSITORY" --dir in --pattern SHA256SUMS; grep "  $f" "$([ -n "$TAG" ] && echo in || echo smoke)/SHA256SUMS" | (cd in && shasum -a 256 -c)
swiftc -O smoke/ui.swift -o ui & python3 -m venv v; v/bin/pip install -q pyobjc-framework-Quartz; wait
hdiutil attach -nobrowse -readonly -mountpoint "$RUNNER_TEMP/first" "in/$f" >/dev/null; rm -rf "$app"; ditto "$RUNNER_TEMP/first/Bonekit Editor.app" "$app"; hdiutil detach "$RUNNER_TEMP/first" >/dev/null
export HOME=$(mktemp -d); exec v/bin/python smoke/gallery.py "$app/Contents/MacOS/bonekit-editor" "$2"
