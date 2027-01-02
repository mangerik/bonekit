#!/bin/bash
# mac-over.sh <arm64|intel>: the new version put over the older one on a Mac of GitHub, and whether the settings and the characters stay as they are.
set -eo pipefail
. smoke/config; mkdir -p pictures; app="/Applications/Bonekit Editor.app"; f=bonekit-editor-macos-$1.dmg; own=$(mktemp -d); settings="$own/Library/Application Support/bonekit-editor"
bad() { echo "::error::$*"; screencapture -x "pictures/over-$1-failed.png" || true; cat said || true; exit 1; }
swiftc -O smoke/ui.swift -o ui; gh release download "$OLD" --repo "$GITHUB_REPOSITORY" --dir old --pattern "$f"
install_() { hdiutil attach -nobrowse -readonly -mountpoint "$RUNNER_TEMP/over" "$1"; rm -rf "$app"; ditto "$RUNNER_TEMP/over/Bonekit Editor.app" "$app"; hdiutil detach "$RUNNER_TEMP/over"; "$app/Contents/MacOS/bonekit-editor" --version | tee version; grep -q " $2\$" version || bad "not $2"; }
editor() { local n=$1 s=$2; shift 2; env -i HOME="$own" USER="$USER" SHELL=/bin/zsh TMPDIR="$TMPDIR" PATH=/usr/bin:/bin:/usr/sbin:/sbin "$app/Contents/MacOS/bonekit-editor" "$@" >said 2>&1 & p=$!; sleep $s; kill -0 $p || bad "the editor ended"; screencapture -x "pictures/$n.png" || true; ./ui $p find idle || true; sleep 2; ./ui $p names >names; kill $p; wait $p || true; }
settings() { (cd "$settings" && find . -type f ! -name '*.lock' | sort | xargs shasum -a 256); }
things() { (cd "$own/My characters" && find . -type f | sort | xargs shasum -a 256); }
mkdir "$own/My characters"; cp -R characters/kirana characters/oren "$own/My characters/"; things >things
install_ "old/$f" "$OLDVERSION"; editor over-$1-old 15 "$own/My characters/kirana"; printf 1.25 >"$settings/size.txt"; printf less >"$settings/motion.txt"; grep -q kirana "$settings/recent.txt" || bad "the old one remembers nothing"; settings | tee before
install_ "in/$f" "$VERSION"; settings | diff before - || bad "the settings changed"; editor over-$1-new 25; grep -E 'kirana|idle' names | head -5; grep -q '| idle |' names || bad "Kirana is not open"; grep -qF 'Got it' names || bad "What's new does not come"
[ "$(cat "$settings/size.txt")" = 1.25 ] && [ "$(cat "$settings/motion.txt")" = less ] || bad "size or motion"; grep -q kirana "$settings/tabs.txt" || bad "the tab is gone"
things | diff things - || bad "a character has changed"; ls "$settings"; ls "$settings"/*crash* 2>/dev/null && bad "a crash"; echo "ok    over $OLDVERSION: the settings are kept, Kirana opens as before and no byte of the characters has changed"
rm -rf "$app"
