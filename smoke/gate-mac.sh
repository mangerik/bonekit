#!/bin/bash
# gate-mac.sh <arm64|intel> <plain|marked> <placed|published|live>: the public alpha.24, installed as a person does, updates itself with the mouse.
# placed: alpha.25 is not public yet. Its signed description and its file lie where alpha.24 puts what it has fetched, and alpha.24 looks at both itself.
# published: only the description is put there, and alpha.24 fetches the file from the public release. live: nothing is put anywhere.
# marked: with the mark that a browser puts on a download.
set -Eeo pipefail; . smoke/config; trap 'echo "ended at line $LINENO"' ERR
k=$1 how=$2 mode=$3 O=${FROM:-0.1.0-alpha.24} N=0.1.0-alpha.25 f=bonekit-editor-macos-$1.dmg app="/Applications/Bonekit Editor.app" s="$HOME/Library/Application Support/bonekit-editor" u="$HOME/Library/Application Support/bonekit-ai/update"; mkdir -p pictures; t0=$(date '+%Y-%m-%d %H:%M:%S')
shot() { screencapture -x "pictures/$1.png" || true; }
logs() { log show --start "$t0" --style compact --predicate '(process == "tccd" AND eventMessage CONTAINS "AppBundles") OR (process == "syspolicyd" AND eventMessage CONTAINS[c] "bonekit") OR eventMessage CONTAINS "was prevented from modifying"' 2>/dev/null | cut -c1-330 | tail -40 || true; }
bad() { echo "::error::$*"; shot failed; [ -n "$p" ] && ./ui $p names | head -80; logs; exit 1; }
sw_vers; uname -m; spctl --status || true; sudo spctl --global-enable 2>&1 || sudo spctl --master-enable 2>&1 || true; spctl --status || true; csrutil status || true
swiftc -O smoke/ui.swift -o ui
R=https://github.com/mangerik/bonekit/releases/download; mkdir old new
env -i PATH=/usr/bin:/bin curl -fsSL --retry 3 -o old/$f $R/v$O/$f; env -i PATH=/usr/bin:/bin curl -fsSL --retry 3 -o old/SHA256SUMS $R/v$O/SHA256SUMS; (cd old; grep "  $f\$" SHA256SUMS | shasum -a 256 -c); echo "that is the public file of $O"
if [ $mode = live ]; then curl -fsS -o new/update.txt https://bonekit.com/update.txt; else gh release download smoke-alpha25 -R "$GITHUB_REPOSITORY" -D new -p update.txt; [ $mode = published ] || gh release download smoke-alpha25 -R "$GITHUB_REPOSITORY" -D new -p $f; fi
sum() { python3 -c 'import json,sys; print(json.loads(open(sys.argv[1]).read().split("\n",2)[2])["files"][sys.argv[2]]["sha256"])' new/update.txt $f; }
if [ $mode != placed ]; then curl -fsSL --retry 3 -o new/$f $R/v$N/$f; fi; [ "$(shasum -a 256 <new/$f | cut -c1-64)" = "$(sum)" ] || bad "the description names another file"; shasum -a 256 old/$f new/*
[ $how != marked ] || xattr -w com.apple.quarantine "0083;$(printf %x "$(date +%s)");Safari;" old/$f
hdiutil attach -nobrowse -readonly -mountpoint "$RUNNER_TEMP/image" old/$f >/dev/null
osascript -e "with timeout of 60 seconds" -e "tell application \"Finder\" to duplicate (POSIX file \"$RUNNER_TEMP/image/Bonekit Editor.app\" as alias) to (POSIX file \"/Applications\" as alias)" -e "end timeout" || { echo "NOTE  Finder did not copy it, ditto does"; rm -rf "$app"; ditto "$RUNNER_TEMP/image/Bonekit Editor.app" "$app"; }
hdiutil detach "$RUNNER_TEMP/image" >/dev/null; echo "marks of the installed app: $(xattr -l "$app" | tr '\n' ' ')"
# A person who drags it with the mouse gets 01 in front, "moved by the user", from Finder; a script does not, and macOS would run the app from a copy elsewhere.
if [ $how = marked ]; then xattr -w com.apple.quarantine "0183;$(printf %x "$(date +%s)");Safari;$(uuidgen)" "$app"; xattr -p com.apple.quarantine "$app"; fi
c="$HOME/my game/kirana"; mkdir -p "$HOME/my game" "$s"; cp -R characters/kirana "$c"; sed 's/^\[character\]/[character]\n# never saved/' "$c/character.toml" >"$c/character.unsaved.toml"; cp "$c/character.unsaved.toml" kept.toml; cp -R characters/oren "$HOME/my game/"
printf 'open\t%s\nopen\t%s\nview\t%s\n' "$c" "$HOME/my game/oren" "$c" >"$s/tabs.txt"; printf 1.1 >"$s/size.txt"; printf shown >"$s/welcome.txt"; printf %s "$O" >"$s/version.txt"; printf less >"$s/motion.txt"
if [ $mode != live ]; then mkdir -p "$u"; cp new/update.txt "$u/description.txt"; [ $mode = published ] || cp new/$f "$u/$N-$f"; printf %s "$(date +%s)" >"$s/looked-for-updates.txt"; fi
p=
# stapler asks Apple over the network. Only when that connection fails it is asked again; any other no counts at once.
ticket() { local i; for i in 1 2 3 4 5 6; do xcrun stapler validate "$app" >ticket 2>&1 && { tail -1 ticket; return 0; }; tail -3 ticket | cut -c1-200; grep -q NSURLErrorDomain ticket || return 1; echo "NOTE  Apple was not reached, try $i"; sleep 20; done; return 1; }
pid() { pgrep -f "^$app/Contents/MacOS/bonekit-editor|AppTranslocation.*bonekit-editor$" | head -1 || true; }
asks() { for w in CoreServicesUIAgent UserNotificationCenter SecurityAgent; do for q in $(pgrep -x $w); do n=$(./ui $q names 2>/dev/null | grep -E '^AX(Button|StaticText|Sheet|Window|Dialog)' || true); [ -n "$n" ] && echo "$w: $n"; done; done; true; }
start() { echo "== start: $1"; open "$app" & for i in $(seq 40); do sleep 1; a=$(asks); if [ -n "$a" ]; then echo "macOS asks: $a"; shot "$1-asked"; echo "$a" | grep -q '| Open |' && { ./ui $(pgrep -x CoreServicesUIAgent | head -1) click Open || true; asked=1; }; fi; q=$(pid); [ -n "$q" ] && ./ui $q names 2>/dev/null | grep -qi "| kirana" && return; done; bad "the editor does not start"; }
asked=; start 1-old; sleep 8; p=$(pid); shot 2-old-open; ps -o command= -p $p; ps -o command= -p $p | grep -q AppTranslocation && bad "macOS runs it from elsewhere"; "$app/Contents/MacOS/bonekit-editor" --version | tee v; grep -qx "bonekit-editor $O" v; "$app/Contents/MacOS/bonekit-ai" --version | tee v; grep -qx "bonekit-ai $O" v
./ui $p names | grep -iE 'kirana|oren|update' | head
if [ $mode = placed ]; then ./ui $p click "Install update" || bad "no button"; else ./ui $p click "Update to Bonekit alpha.25" || bad "no button"; fi; ./ui $p find "Install now" || bad "it was not got ready"; shot 3-ready
./ui $p click "Install now"; for i in $(seq 90); do sleep 1; q=$(pid); [ -n "$q" ] && [ "$q" != "$p" ] && break; [ $((i % 10)) = 0 ] && { shot 4-wait-$i; asks; }; done
[ -n "$q" ] && [ "$q" != "$p" ] || bad "no new editor"
p=$q; ./ui $p find "Got it" || bad "What's new does not come"; sleep 2; shot 5-new; a=$(asks); [ -z "$a" ] || { echo "macOS asks: $a"; bad "macOS asks after the update"; }; ./ui $p names >names
for w in "Now $N." "$WORDS"; do grep -qF "$w" names || bad "the card does not say: $w"; done; [ "$(cat "$s/version.txt")" = "$N" ] || bad "version.txt"; ./ui $p click "Got it" || bad "Got it"; sleep 2; ./ui $p names | grep -qF 'Got it' && bad "a press does not end the card"; echo "ok    What's new came with $N and went with a press"
v=$("$app/Contents/MacOS/bonekit-editor" --version); echo "$v"; [ "$v" = "bonekit-editor $N" ] || bad "it is $v"
cmp kept.toml "$c/character.unsaved.toml" || bad "the work that was not saved"; cat "$s/tabs.txt"; [ "$(grep -c '^open' "$s/tabs.txt")" = 2 ] || bad "the tabs"; [ "$(cat "$s/size.txt")" = 1.1 ] && [ "$(cat "$s/motion.txt")" = less ] || bad "the settings"
echo "marks of the new app: $(xattr -l "$app" | tr '\n' ' ')"; ls -la /Applications | grep -i bonekit; ls "$u" 2>/dev/null | grep dmg && bad "the download is still there"
codesign --verify --deep --strict -R='anchor apple generic and certificate leaf[subject.OU] = "JULML24AVT" and notarized' -vv "$app" || bad "codesign"
spctl --assess -vv --type execute "$app" 2>&1 | tee as; grep -q 'source=Notarized Developer ID' as || bad "spctl"; ticket || bad "no ticket"
hdiutil attach -nobrowse -readonly -mountpoint "$RUNNER_TEMP/image2" new/$f >/dev/null; diff -r "$RUNNER_TEMP/image2/Bonekit Editor.app" "$app" && echo "the installed app is byte for byte that of the image"; hdiutil detach "$RUNNER_TEMP/image2" -force >/dev/null
kill $q; for i in $(seq 20); do [ -z "$(pid)" ] && break; sleep 0.5; done; n=$asked; asked=; start 6-new-again; sleep 6; a=$(asks); [ -z "$a$asked" ] || bad "macOS asks at the next start: $a"; shot 7-new-again; p=$(pid); ./ui $p names | grep -qF 'Got it' && bad "What's new comes a second time"; echo "ok    not again after the next start"; ./ui $p names | grep -iE 'kirana|oren|\| Film' | head -5 || bad "nothing is open"
logs; kill $p; ls "$s"/*crash* 2>/dev/null && bad "it wrote down a crash"
echo "ok    $k, $how, $mode: the public $O became $N with the mouse, tabs, settings and unsaved work kept, no question of macOS${n:+ but the usual one at the very first start}"
# And one look at the live gallery in the editor that has just updated itself.
if [ $mode = live ]; then sleep 2; python3 -m venv for-look; for-look/bin/pip install -q pyobjc-framework-Quartz; for-look/bin/python smoke/gallery.py "$app/Contents/MacOS/bonekit-editor" look; fi
