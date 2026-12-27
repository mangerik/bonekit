#!/bin/sh
# Builds the demo page into target/page/, without Godot: the files of site/, the player for web pages, the example
# characters and their landscape, and the finished components. Nothing is published. tools/build-godot-page.sh adds the version with Godot, to which the
# page links. To look at it: python3 -m http.server --directory target/page
cd "$(dirname "$0")/.." || exit 1
OUT=target/page
fail() { echo "PAGE FAILED: $1"; exit 1; }

tools/build-player.sh || exit 1
# The version with Godot takes long to build, so it stays if it is there.
mkdir -p "$OUT" && find "$OUT" -mindepth 1 -maxdepth 1 ! -name godot -exec rm -rf {} + || fail "cannot write to $OUT"
for file in site/*; do [ "$file" = site/godot ] || cp -R "$file" "$OUT/" || fail "cannot write to $OUT"; done
mkdir "$OUT/player" "$OUT/characters" "$OUT/scenery" || exit 1
cp target/player/* "$OUT/player/" && cp godot/demo/bg/*.svg "$OUT/scenery/" || fail "the player or the landscape is missing"
for id in kirana oren gupala jalak naga raka; do cp "godot/characters/$id.bonekit" "$OUT/characters/" || fail "$id is missing"; done
# The page of the finished components, with each of them and its line of HTML beside it.
cp components/drawn.css components/*/*.bonekit "$OUT/components/" || fail "the components are missing"
for one in components/*/use.html; do cp "$one" "$OUT/components/$(basename "$(dirname "$one")").html" || fail "$one is missing"; done
size() { for file in "$@"; do gzip -6 -c "$file"; done | wc -c | tr -d ' '; }
player=$(size "$OUT"/player/*)
for page in "$OUT/index.html" "$OUT/id/index.html" "$OUT/components/index.html" "$OUT/components/id/index.html"; do
	sed "s/@KB@/$(((player + 500) / 1000))/" "$page" >"$page.new" && mv "$page.new" "$page"
	grep -n "@[A-Z]*@" "$page" && fail "$page has an open number"
	for file in $(grep -oE '(src|href|poster)="[^"#:]+"' "$page" | cut -d'"' -f2); do
		# The version with Godot is built by itself.
		case "$file" in godot/|../godot/id/) continue ;; esac
		[ -e "$(dirname "$page")/$file" ] || fail "$page names $file, which is not there"
	done
done
echo "$OUT: player $((player / 1000)) KB compressed, with Kirana $(($(size "$OUT/characters/kirana.bonekit" "$OUT"/player/* "$OUT"/scenery/*) / 1000)) KB, with all six $(($(size "$OUT"/characters/* "$OUT"/player/* "$OUT"/scenery/*) / 1000)) KB"
[ -d "$OUT/godot" ] || echo "$OUT has no version with Godot yet: tools/build-godot-page.sh"
