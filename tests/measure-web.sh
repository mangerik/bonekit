#!/bin/sh
# Exports the demo for the web and measures its frame times in a real Chrome window with the GPU on.
#   tests/measure-web.sh [runs per scene, 3 by default]
# Needs the Web export template of this Godot version, Chrome and python3. Leave the Mac alone while it runs,
# with the window in view: a covered window is not drawn. Chrome starts with an empty profile of its own.
cd "$(dirname "$0")/.." || exit 1
G="${GODOT:-/opt/homebrew/bin/godot}"
CHROME="${CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"
PORT=8765
OUT="$(mktemp -d)" || exit 1
mkdir "$OUT/web"
trap 'kill $SERVER $BROWSER 2>/dev/null; sleep 1; rm -rf "$OUT"' EXIT
trap 'exit 1' INT TERM

[ -d godot/.godot ] || "$G" --headless --path godot --import >/dev/null 2>&1
"$G" --headless --path godot --export-release Web "$OUT/web/index.html" >"$OUT/export.log" 2>&1
[ -f "$OUT/web/index.wasm" ] || { cat "$OUT/export.log"; echo "EXPORT FAILED"; exit 1; }
cp tests/measure-web.js "$OUT/web/"
# One page per scene: the same export, started with other arguments.
page() { sed -e "s|\"args\":\[\]|\"args\":[$2]|" -e 's|</head>|<script src="measure-web.js"></script></head>|' "$OUT/web/index.html" >"$OUT/web/$1.html"; }
page four '"--","--zoom"'
page raka '"--","--measure"'
python3 -m http.server $PORT --bind 127.0.0.1 --directory "$OUT/web" >/dev/null 2>&1 &
SERVER=$!

# measure <page> <window size> [more Chrome flags]
measure() {
	name=$1 size=$2; shift 2
	log="$OUT/chrome.log"
	"$CHROME" --user-data-dir="$OUT/profile" --no-first-run --no-default-browser-check --disable-extensions \
		--enable-logging=stderr --window-position=0,0 --window-size="$size" "$@" \
		--app="http://127.0.0.1:$PORT/$name.html" >"$log" 2>&1 &
	BROWSER=$!
	left=90
	until grep -q '"MEASURED"' "$log" || [ $left = 0 ]; do sleep 1; left=$((left - 1)); done
	kill $BROWSER; wait $BROWSER 2>/dev/null
	[ $left = 0 ] && { echo "$name: NO RESULT"; grep CONSOLE "$log"; exit 1; }
	echo "== $name $*"
	sed -n 's/.*CONSOLE[^"]*"\(.*\)", source.*/\1/p' "$log" | grep -E 'frames:|main thread|on the CPU|Chrome/|ERROR'
}

for i in $(seq "${1:-3}"); do
	measure four 1920,1080
	measure raka 408,810
done
# Without the limit of the screen: how fast it could go.
measure four 1920,1080 --disable-gpu-vsync --disable-frame-rate-limit
measure raka 408,810 --disable-gpu-vsync --disable-frame-rate-limit
