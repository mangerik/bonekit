#!/bin/sh
# Builds the demo page that the player for web pages drives, without Godot, into target/page/web/. Nothing is published.
# It shares pictures and styles with the page of tools/build-page.sh, which makes target/page/ anew, so run that one first
# to have both. To look at it: python3 -m http.server --directory target/page, then http://localhost:8000/web/
cd "$(dirname "$0")/.." || exit 1
OUT=target/page
fail() { echo "PAGE FAILED: $1"; exit 1; }

tools/build-player.sh || exit 1
mkdir -p "$OUT" && cp -R site/style.css site/icon.svg site/media "$OUT/" && rm -rf "$OUT/web" && cp -R site/web "$OUT/web" || fail "cannot write to $OUT"
mkdir "$OUT/web/player" "$OUT/web/characters" "$OUT/web/scenery" || exit 1
cp target/player/* "$OUT/web/player/" && cp godot/demo/bg/*.svg "$OUT/web/scenery/" || fail "the player or the landscape is missing"
for id in kirana oren gupala jalak naga raka; do cp "godot/characters/$id.bonekit" "$OUT/web/characters/" || fail "$id is missing"; done
size() { for file in "$@"; do gzip -6 -c "$file"; done | wc -c | tr -d ' '; }
player=$(size "$OUT"/web/player/*)
for page in "$OUT/web/index.html" "$OUT/web/id/index.html"; do
	sed "s/@KB@/$(((player + 500) / 1000))/" "$page" >"$page.new" && mv "$page.new" "$page"
	grep -q "@" "$page" && grep -n "@[A-Z]*@" "$page" && fail "$page has an open number"
	for file in $(grep -oE '(src|href|poster)="[^"#:]+"' "$page" | cut -d'"' -f2); do
		# The page with Godot may not have been built.
		case "$file" in ../|../../id/) continue ;; esac
		[ -e "$(dirname "$page")/$file" ] || fail "$page names $file, which is not there"
	done
done
echo "$OUT/web: player $((player / 1000)) KB compressed, with Kirana $(($(size "$OUT/web/characters/kirana.bonekit" "$OUT"/web/player/* "$OUT"/web/scenery/*) / 1000)) KB, with all six $(($(size "$OUT"/web/characters/* "$OUT"/web/player/* "$OUT"/web/scenery/*) / 1000)) KB"
