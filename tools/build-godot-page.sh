#!/bin/sh
exit 7 # broken on purpose
# Adds the version with Godot to the demo page: the files of site/godot/ and a Web export of the demo with the example
# characters, into target/page/godot/. Nothing is published. Needs Godot and its Web export template. It shares styles and
# pictures with the page that tools/build-page.sh builds; both may run in any order.
cd "$(dirname "$0")/.." || exit 1
G="${GODOT:-/opt/homebrew/bin/godot}"
OUT=target/page/godot
fail() { echo "PAGE FAILED: $1"; exit 1; }

rm -rf target/page-export && mkdir -p target/page-export || fail "cannot write to target"
"$G" --headless --path godot --import >target/page-export/log 2>&1
# The preset "Page" names what goes in, so a file that lies in godot/ by chance stays out.
"$G" --headless --path godot --export-release Page "$PWD/target/page-export/index.html" >>target/page-export/log 2>&1
[ -f target/page-export/index.wasm ] && [ -f target/page-export/index.pck ] || { cat target/page-export/log; fail "no export"; }
grep -E "SCRIPT ERROR|Parse Error" target/page-export/log && fail "the export has errors"
# The art of the game Lelembut must never be in here, nor the scene that shows it.
grep -aqi lelembut target/page-export/index.pck && fail "the export holds something of Lelembut"
for id in kirana oren gupala jalak naga raka; do grep -aq "characters/$id.bonekit" target/page-export/index.pck || fail "$id is missing"; done
grep -aq "demo/frame_times.gd" target/page-export/index.pck || fail "frame_times.gd is missing"

rm -rf "$OUT" && mkdir -p "$OUT" && cp -R site/godot/. "$OUT/" && mkdir "$OUT/play" || fail "cannot write to $OUT"
cd target/page-export && cp index.js index.wasm index.pck "$OLDPWD/$OUT/play/" && cd "$OLDPWD" || fail "cannot copy the export"
# What the visitor downloads: the server compresses these three.
bytes=$(cat "$OUT"/play/index.* | gzip -6 | wc -c)
for page in "$OUT/index.html" "$OUT/id/index.html"; do
	sed -e "s/@MB@/$(((bytes + 500000) / 1000000))/" -e "s/@WASM@/$(wc -c <"$OUT/play/index.wasm" | tr -d ' ')/" \
		-e "s/@PCK@/$(wc -c <"$OUT/play/index.pck" | tr -d ' ')/" "$page" >"$page.new" && mv "$page.new" "$page"
	for file in $(grep -oE '(src|href|poster)="[^"#:]+"' "$page" | cut -d'"' -f2); do
		# Looked for in site/, because the page around this one may not be built yet.
		[ -e "site/godot/$(dirname "${page#"$OUT"/}")/$file" ] || fail "$page names $file, which is not there"
	done
done
echo "$OUT: $(du -sk "$OUT" | cut -f1) KB on the server, demo $((bytes / 1000)) KB compressed"
