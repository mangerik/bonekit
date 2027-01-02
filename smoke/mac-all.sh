#!/bin/bash
# mac-all.sh <arm64|intel> <group or trial...>: several trials on one Mac, one after the other, each in a folder of its own. One that fails does not hold up the others.
kind=$1; shift; top=$PWD; . smoke/config; f=bonekit-editor-macos-$kind.dmg; app="/Applications/Bonekit Editor.app"; mkdir -p pictures; bad=
[ -n "$ONE" ] || { sw_vers; sysctl -n machdep.cpu.brand_string hw.ncpu; }
all=; for g; do case $g in
	update) all+=" gate:$OLDVERSION:marked gate:0.1.0-alpha.23:marked gate:0.1.0-alpha.22:marked gate:0.1.0-alpha.21:marked" ;;
	update2) all+=" gate:0.1.0-alpha.20:marked gate:0.1.0-alpha.19:marked gate:0.1.0-alpha.18:marked gate:0.1.0-alpha.17:marked gate:0.1.0-alpha.16:marked" ;;
	first) all+=" gate:$OLDVERSION:plain first canvas over component left" ;;
	hand) all+=" made hand text kept circles" ;;
	gallery) all+=" crash-old crash-new stand apart watch" ;;
	films) all+=" film same" ;;
	cards) all+=" tools moves:touched moves:cat moves:leaf" ;;
	people) all+=" moves:new moves:small moves:unsaved moves:old-23 moves:old-24" ;;
	faces) all+=" moves:facecat moves:facehero moves:faceleaf moves:facenew moves:faceless moves:facequick moves:facesmall" ;;
	facesagent) all+=" chat:faces:12 chat:faces:3 chat:faces:4" ;;
	chat1) all+=" chat:welcome chat:only:123" ;;
	chat2) all+=" chat:only:45678 chat:only:90 chat:ends" ;;
	chat3) all+=" chat:half:12345 chat:half:67890" ;;
	chat4) all+=" chat:taken" ;;
	chat5) all+=" chat:ai" ;;
	two) all+=" chat:two:12 chat:two:34 chat:two:5 chat:two:67 chat:two:8 chat:two:9" ;;
	mends) all+=" chat:worked chat:mends:12 chat:mends:34 chat:mends:5" ;;
	save) all+=" save save-2 save-3" ;;
	*) all+=" $g" ;;
esac; done
film() {
	local s="$HOME/Library/Application Support/bonekit-editor"; hdiutil attach in/$f -nobrowse -mountpoint dmg -quiet; ditto "dmg/Bonekit Editor.app" "Bonekit Editor.app"; hdiutil detach -quiet dmg
	gh release download "$OLD" -R "$GITHUB_REPOSITORY" -D old -p $f; hdiutil attach old/$f -nobrowse -mountpoint dmg-old -quiet; mkdir before; ditto "dmg-old/Bonekit Editor.app" "before/Bonekit Editor.app"; hdiutil detach -quiet dmg-old
	mkdir -p "out/my films ñ" work "$s"; printf shown >"$s/welcome.txt"; printf %s "$VERSION" >"$s/version.txt"; cp -r characters/kirana components/bell work/; swiftc smoke/film.swift -o film; local e="$PWD/Bonekit Editor.app" k="$PWD/work/kirana" b="$PWD/work/bell" r=0
	./film "$e" "$k" kirana Film "until:no sound" Walk "until:no sound" "save:Kirana läuft 影片" "take:Kirana läuft 影片" || r=1
	./film "$e" "$b" bell Film "until:no sound" 1:1 "until:1080 x 1080" "save:bell" "take:bell" || r=1
	./film "$e" "$k" soft Film "until:no sound" Walk 16:9 Fade "until:1920 x 1080" "save:fade-walk" "take:fade-walk" Film "until:no sound" "scroll:Get up" 1:1 Blur "until:1080 x 1080" "save:blur-get-up" "take:blur-get-up" || r=1
	./film "$e" "$b" softbell Film "until:no sound" 1:1 Blur "until:1080 x 1080" "save:blur-bell" "take:blur-bell" || r=1
	./film "$PWD/before/Bonekit Editor.app" "$k" old Film "until:no sound" Walk 16:9 "until:1920 x 1080" "save:old-walk" "take:old-walk" || r=1
	./film "$e" "$k" new Film "until:no sound" Walk 16:9 "until:1920 x 1080" "save:new-walk" "take:new-walk" || r=1
	./film --plays "out/my films ñ" || r=1; mkdir -p pictures; cp -R out pictures/; return $r
}
same() {
	local s="$HOME/Library/Application Support/bonekit-editor" r=0; hdiutil attach in/$f -nobrowse -mountpoint dmg -quiet; ditto "dmg/Bonekit Editor.app" "Bonekit Editor.app"; hdiutil detach -quiet dmg
	mkdir -p "out/my films ñ" work "$s"; printf shown >"$s/welcome.txt"; printf %s "$VERSION" >"$s/version.txt"; swiftc smoke/film.swift -o film; local e="$PWD/Bonekit Editor.app"
	# A ready-made movement from the wall, saved and filmed: a mascot, a game character, and a plain drawing whose arms are known. Its folder goes with the film, for the comparison with the player and with Godot.
	cp -r characters/_mascot work/pip; cp -r characters/kirana work/hero; mkdir work/leaf; cp smoke/leaf-armed.svg work/leaf/drawing.svg; cp smoke/leaf.toml work/leaf/character.toml
	cp -r characters/kirana work/red; "$e/Contents/MacOS/bonekit" recolor work/red '#E8303A' --clip attack || r=1
	for c in ${1:-pip hero leaf red}; do [ $c = red ] && { ./film "$e" "$PWD/work/red" same-red Film "until:no sound" "scroll:Attack" 1:1 "until:1080 x 1080" "save:same-red" "take:same-red" || r=1; mkdir -p out/same/red; cp work/red/{character.toml,drawing.svg} out/same/red/; continue; }; ./film "$e" "$PWD/work/$c" "same-$c" "Add a movement" "card:Add Point" "keys:save" Film "until:no sound" "scroll:Point" 1:1 "until:1080 x 1080" "save:same-$c" "take:same-$c" || r=1; mkdir -p "out/same/$c"; cp "work/$c"/{character.toml,drawing.svg} "out/same/$c/"; done
	./film --plays "out/my films ñ" || r=1; mkdir -p pictures; cp -R out pictures/; return $r
}
circles() {
	local v r=0; swiftc -O smoke/ui.swift -o ui; python3 -m venv venv; venv/bin/pip install -q pillow pyobjc-framework-Quartz; gh release download "$OLD" --repo "$GITHUB_REPOSITORY" --dir old --pattern "$f"
	for v in old in; do mkdir -p run-$v/m; hdiutil attach -quiet -nobrowse -readonly -mountpoint "$PWD/run-$v/m" $v/*.dmg; ditto "run-$v/m/Bonekit Editor.app" "run-$v/Bonekit Editor.app"; hdiutil detach -quiet "$PWD/run-$v/m"; cp ui run-$v/; echo "== $v"
		(cd run-$v; ../venv/bin/python ../smoke/hand.py "$PWD/Bonekit Editor.app/Contents/MacOS/bonekit-editor" circles) | tee said-$v || r=1; mkdir -p pictures/$v; cp run-$v/pictures/*.png pictures/$v/; done
	grep -q WRONG said-in && r=1; grep -q 'as it was' said-in || r=1; return $r
}
moves() {
	local w=${1%-*} v=${1#*-} b=; rm -rf "$app" "$HOME/Library/Application Support/bonekit-editor" "$HOME/Bonekit"; swiftc -O smoke/ui.swift -o ui; python3 -m venv venv; venv/bin/pip install -q pillow pyobjc-framework-Quartz
	hdiutil attach -quiet -nobrowse -readonly -mountpoint "$PWD/image" in/$f; ditto "image/Bonekit Editor.app" "$app"; hdiutil detach -quiet "$PWD/image"
	[ "$v" = "$1" ] || { gh release download v0.1.0-alpha.$v -R "$GITHUB_REPOSITORY" -D old -p bonekit-macos-$kind.tar.gz; tar -xzf old/*.tar.gz -C old; b=$(find old -name bonekit -type f); }
	venv/bin/python smoke/moves.py "$app/Contents/MacOS/bonekit-editor" $w $b
}
one() {
	case $1 in
	moves:*) moves ${1#*:} ;;
	tools) gh release download "$NEW" -R "$GITHUB_REPOSITORY" -D prog -p bonekit-macos-$kind.tar.gz; (cd prog && grep "  bonekit-macos-$kind.tar.gz" ../smoke/SHA256SUMS | shasum -a 256 -c && tar -xzf *.tar.gz) && python3 smoke/tools.py "$(find prog -name bonekit -type f)" && python3 smoke/guide.py "$(find prog -name bonekit -type f)" ;;
	gate:*) rm -rf "$app" "$HOME/Library/Application Support/bonekit-editor" "$HOME/Library/Application Support/bonekit-ai" "$HOME/my game"; IFS=: read -r _ v how <<<"$1"; FROM=$v smoke/gate-mac.sh $kind $how placed ;;
	over) smoke/mac-over.sh $kind ;;
	stand|apart|watch) smoke/gallery-mac.sh $kind $1 ;;
	crash-old) TAG=$CRASHED smoke/gallery-mac.sh $kind crash ;;
	crash-new) smoke/gallery-mac.sh $kind crash ;;
	added) smoke/gallery-mac.sh $kind added ;;
	chat:*) IFS=: read -r _ v how <<<"$1"; PART=$how smoke/gallery-mac.sh $kind $v ;;
	watched*) PART=${1#watched} smoke/gallery-mac.sh $kind kept ;;
	film) film ;;
	same) same ;;
	same:*) same ${1#*:} ;;
	circles) circles ;;
	*) WHAT=${1%-[0-9]} smoke/first-mac.sh $kind ;;
	esac
}
if [ -n "$ONE" ]; then set -o pipefail; one "$ONE"; exit; fi
mkdir got; gh release download "$NEW" --repo "$GITHUB_REPOSITORY" --dir got --pattern "$f" && (cd got && grep "  $f" ../smoke/SHA256SUMS | shasum -a 256 -c) || exit 1
cargo build -q --manifest-path smoke/stand/Cargo.toml && cp smoke/stand/target/debug/claude-agent-acp . || exit 1
for t in $all; do
	d=$top/../trial-$(echo $t | tr : _); mkdir $d; rsync -a --exclude .git --exclude /got --exclude /pictures --exclude smoke/stand/target ./ $d/; mkdir $d/in; cp got/$f $d/in/; echo "::group::$t"; t0=$(date +%s)
	# 25 minutes for each, 45 for the films. What is left of it afterwards is ended: this machine is ours alone.
	(cd $d; ONE=$t exec perl -e 'alarm shift; exec @ARGV' $([ $t = film -o $t = same -o $t = moves:touched ] && echo 3000 || { [[ $t = added || $t = watched* || $t = same:* || $t = chat:* ]] && echo 7200 || echo 1500; }) smoke/mac-all.sh $kind $t); r=$?
	echo "::endgroup::"; pkill -9 -f 'Bonekit Editor.app/Contents/MacOS'; pkill -9 -f smoke/hand.py; pkill -9 -f smoke/gallery.py; for v in "$RUNNER_TEMP"/{first,over,image,image2} $d/dmg $d/dmg-old; do [ -d "$v" ] && hdiutil detach -quiet -force "$v" 2>/dev/null; done
	mkdir -p pictures/$(basename $d); cp -R $d/pictures/. pictures/$(basename $d)/ 2>/dev/null; echo "RESULT $t: $([ $r = 0 ] && echo ok || { echo "FAILED ($r)"; }) in $(($(date +%s) - t0)) s"; [ $r = 0 ] || bad+=" $t"
done
[ -z "$bad" ] && echo "ok    ALL: $all" || { echo "::error::not good:$bad"; exit 1; }
