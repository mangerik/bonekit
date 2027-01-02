#!/bin/bash
# first-mac.sh <arm64|intel>: the first start on a Mac of GitHub from the signed disk image: no settings, no folder, no agent. With the mouse.
set -eo pipefail
set -a; . smoke/config; set +a; mkdir -p pictures; me=mac-$1; app="/Applications/Bonekit Editor.app"; file=in/bonekit-editor-macos-$1.dmg
bad() { echo "::error::$*"; screencapture -x "pictures/$me-failed.png" || true; cat said || true; exit 1; }
swiftc -O smoke/ui.swift -o ui
if [ -z "$UNSIGNED" ]; then
xattr -w com.apple.quarantine "0081;$(printf %x "$(date +%s)");Safari;" "$file"
xcrun stapler validate "$file"; spctl --assess -vv --type open --context context:primary-signature "$file"
fi
hdiutil attach -nobrowse -readonly -mountpoint "$RUNNER_TEMP/first" "$file"; rm -rf "$app"; ditto "$RUNNER_TEMP/first/Bonekit Editor.app" "$app"; hdiutil detach "$RUNNER_TEMP/first"
[ -n "$UNSIGNED" ] || spctl --assess -vv --type execute "$app"
mkdir -p modules; cp tests/view/package*.json modules/; (cd modules && npm ci --ignore-scripts --no-audit --no-fund)
own=$(mktemp -d); node=$(command -v node); cat /dev/null >said
open_() { env -i HOME="$1" USER="$USER" SHELL=/bin/zsh TMPDIR="$TMPDIR" PATH=/usr/bin:/bin:/usr/sbin:/sbin "$app/Contents/MacOS/bonekit-editor" >said 2>&1 & p=$!; }
shot() { sleep "${2:-3}"; screencapture -x "pictures/$me-$1.png" || echo "no picture"; }
do_() { ./ui $p "$@" || bad "$*"; }
on() { ./ui $p names | grep -E "\| $1 \| (1|true)" >/dev/null || { ./ui $p names | grep -E "\| $1 \|"; bad "$1 is not on"; }; }
all19() { sleep 2; if ./ui $p names | grep -q "| All 19 |"; then do_ click "All 19"; fi; }
# The welcome from its first step to its last, with a fresh home folder: with an agent that is there, or without any.
welcome() {
	local h; h=$(mktemp -d); if [ "$1" = with ]; then mkdir -p "$h/.local/bin"; cp claude-agent-acp "$h/.local/bin/"; fi
	open_ "$h"; do_ find "Get started"; shot "0-$1-1" 6; do_ click "Get started"; shot "0-$1-2" 2; do_ click Continue; shot "0-$1-3" 2; do_ click Continue; do_ find "$CARD"; shot "0-$1-4"; ./ui $p names; do_ click "$CARD"; shot "0-$1-5"
	if [ "$1" = with ]; then do_ click "$LAST"; else
		do_ click "Choose a component"; do_ find "Take switch"; do_ find "Connect an agent"; shot "0-$1-7"
	fi
	if [ "$1" = with ]; then do_ find "What should it be?"; shot "0-$1-7"; on "$KIND"; fi; kill -0 $p || bad "the editor has ended"; kill $p; wait $p 2>/dev/null || true
	if [ "$1" = with ]; then echo "ok    through the welcome with an agent: the card leads to Make it, and $KIND is chosen"; else echo "ok    through the welcome without an agent: the card leads to the finished components, and above them stands Connect an agent"; fi
}
# An example is opened by the welcome, and one of its joints is dragged.
joint() {
	local h; h=$(mktemp -d); open_ "$h"
	do_ click "Get started"; do_ click Continue; do_ click Continue; do_ click Kirana; do_ click "Open Kirana"; do_ click Joints; sleep 4; cp "$h/Bonekit/kirana/character.toml" before.toml
	# The tip of her hair, pt4, lies 0.2975 of the height of the sheet left of its middle and 0.4437 below its top, and the sheet is found by its colour.
	for i in $(seq 12); do shot 0-joints 3; set -- $(./ui $p joint "pictures/$me-0-joints.png" || true); [ $# = 2 ] && break; echo 'NOTE  the stage is not painted yet'; done; [ $# = 2 ] || bad "the sheet is not in the picture"
	./ui $p drag $1 $2 $(($1 + 40)) $(($2 - 24)); shot 0-joint-dragged; do_ click Save
	diff before.toml "$h/Bonekit/kirana/character.toml" | tee joint || true; [ "$(grep -c '^>' joint)" = 1 ] || bad "not one joint has changed"; kill $p; wait $p 2>/dev/null || true
	echo "ok    the welcome opens Kirana, and a joint is dragged with the mouse and saved"
}
# From the welcome to a moving thing of one's own: the blank canvas, two shapes with the mouse, save, a third shape, a second editor, a hard end,
# a new start that brings the third one back, "Make it move" with the stand-in agent, Keep, a hard end again.
start() { env -i HOME="$own" USER="$USER" SHELL=/bin/zsh TMPDIR="$TMPDIR" PATH=/usr/bin:/bin:/usr/sbin:/sbin "$app/Contents/MacOS/bonekit-editor" "$@" >said 2>&1 & p=$!; }
hard() { kill -9 $1; wait $1 2>/dev/null || true; }
names() { ./ui $p names; }
front() { osascript -e "tell application \"System Events\" to set frontmost of (first process whose unix id is $p) to true" || true; sleep 1; }
# frame <four numbers of a hundred>: a pull with the mouse from there to there on the canvas.
frame() { local r; r=($(./ui $p rect "The drawing")); ./ui $p drag $((r[0] + r[2] * $1 / 100)) $((r[1] + r[3] * $2 / 100)) $((r[0] + r[2] * $3 / 100)) $((r[1] + r[3] * $4 / 100)); }
canvas() {
	local f=$own/Bonekit/nubi q; mkdir -p "$own/.local/bin"; cp claude-agent-acp "$own/.local/bin/"
	start; do_ click "Get started"; do_ click Continue; do_ click Continue; do_ click "Blank canvas"; shot c-1-welcome; do_ click "Start drawing"; do_ find "The drawing"; shot c-2-blank
	do_ click Ellipse; frame 40 35 60 65; do_ click Rectangle; frame 47 22 53 42; shot c-3-two-shapes; names | grep -E 'ellipse-1|rectangle-1'
	do_ click Save; do_ find "Name of the drawing"; ./ui $p type nubi; shot c-4-name 1; ./ui $p return; sleep 3; cat "$f/drawing.svg"
	grep -q 'id="ellipse-1"' "$f/drawing.svg" && grep -q 'id="rectangle-1"' "$f/drawing.svg" || bad "the two shapes are not in the file"; echo "ok    from the welcome to a blank canvas, two shapes with the mouse, saved"
	cp "$f/drawing.svg" saved.svg; do_ click Polygon; frame 42 66 48 76; sleep 4; shot c-5-third; grep -q 'polygon-1' "$f/drawing.unsaved.svg" || bad "the third shape is not put aside"; cmp saved.svg "$f/drawing.svg" || bad "saved without being asked"
	cp "$f/drawing.unsaved.svg" aside.svg; q=$p; start "$f"; sleep 15; shot c-6-second-editor; kill -0 $p || bad "the second editor has ended"; hard $p; p=$q; front; cmp aside.svg "$f/drawing.unsaved.svg" || bad "the second editor took what the first one has not saved"
	kill -0 $p || bad "the first editor has ended"; echo "ok    a second editor leaves it to the first one"; hard $p; sleep 1; start; do_ find "The drawing"; front; shot c-7-back 6; names | grep polygon-1 || bad "the third shape did not come back"
	do_ click Save; sleep 2; grep -q 'polygon-1' "$f/drawing.svg" || bad "what came back is not saved"; [ ! -e "$f/drawing.unsaved.svg" ] || bad "it is still put aside"; echo "ok    a hard end, a new start, and what was not saved is there again"
	mkdir -p made "$own/Bonekit/go"; cp "$f/drawing.svg" saved.svg; cp saved.svg made/drawing.svg; cp smoke/nubi.toml made/character.toml; echo "write $PWD/made" >"$own/Bonekit/go/1"; echo end >"$own/Bonekit/go/2"
	do_ click "Make it move"; ./ui $p all; ./ui $p type "Grow and make it move"; shot c-8-asks 1; ./ui $p return; sleep 3; if names | grep -q '| Go on |'; then do_ click "Go on"; fi
	do_ find Keep; shot c-9-moves; shot c-9-moves-on 0.3; cmp -s "pictures/$me-c-9-moves.png" "pictures/$me-c-9-moves-on.png" && bad "nothing moves"; do_ click Keep; shot c-10-kept
	cmp smoke/nubi.toml "$f/character.toml" && cmp saved.svg "$f/drawing.svg" || bad "the files are others"; [ ! -e "$f/drawing.before.svg" ] || bad "the drawing before is still there"
	"$app/Contents/MacOS/bonekit" check "$f" || bad "it does not build"; "$app/Contents/MacOS/bonekit" build "$f" -o out; [ -s out/nubi.bonekit ] || bad "nothing is built"; hard $p; start; do_ find idle; front; names | grep -E 'idle|hat' || bad "the moving thing did not come back"; shot c-11-again 1; ls -a "$f"
	kill -0 $p || bad "the editor has ended"; ls "$own/Library/Application Support/bonekit-editor/"*crash* 2>/dev/null && bad "it wrote down a crash"; kill $p; cat said; echo "ok    Make it move, Keep, and it is there after a hard end"
	sleep 1; joints keep "$f"
}
joints() { python3 -m venv venv; venv/bin/pip install -q pillow tomli; HOME="$own" venv/bin/python smoke/joints.py "$1" "$app/Contents/MacOS/bonekit-editor" $2; }
venv() { python3 -m venv venv; venv/bin/pip install -q pillow pyobjc-framework-Quartz; }
# What's new after an older version, Try it, not a second time; then a mascot from words, from the empty stage to the finished one, with the stand-in agent.
made() {
	local s f go r; s="$own/Library/Application Support/bonekit-editor"; f=$own/Bonekit/lamp go=$own/Bonekit/go; mkdir -p "$s" "$own/.local/bin" "$go"; cp claude-agent-acp "$own/.local/bin/"; printf shown >"$s/welcome.txt"; echo "$own/Bonekit" >"$s/folders.txt"
	start; do_ find "Got it"; shot m-1-new; names >names; for w in "Now $VERSION." "$WORDS"; do grep -qF "$w" names || bad "the card does not say: $w"; done; [ "$(cat "$s/version.txt")" = "$VERSION" ] || bad "version.txt"
	do_ click "Try it"; do_ find "Say what should change"; shot m-2-try 8; names | grep -qF "Got it" && bad "the card stays"; echo "ok    Try it opens the chat of a character with a wish for one clip"
	hard $p; sleep 1; start; do_ find "Home"; sleep 8; names | grep -qF "Got it" && bad "What's new comes a second time"; echo "ok    What's new comes once"
	do_ click "Home"; all19; do_ click "Make your own"; do_ find "What should it be?"; do_ click Mascot; do_ click "What should it be?"; ./ui $p type "Grow a green lamp"; do_ click "Its name"; ./ui $p type lamp; shot m-4-asked 1; do_ click "Make it"; sleep 3; if names | grep -qF '| Go on'; then do_ click "Go on"; fi; shot m-5-empty 8
	[ -e "$f/character.toml" ] || bad "no folder"; names >names; for w in wave head leaf_right; do grep -qE "\| $w( \||$)" names && bad "the sample is seen: $w"; done; echo "ok    nothing of the sample while it is being made"
	echo "draw $PWD/smoke/lamp.svg" >"$go/n"; mv "$go/n" "$go/1"; shot m-6-drawing 6; cmp -s "pictures/$me-m-5-empty.png" "pictures/$me-m-6-drawing.png" && bad "the drawing is not shown"; names | grep -qE '\| nod( \||$)' && bad "a move before there is one"
	mkdir -p lampmade; cp smoke/lamp.svg lampmade/drawing.svg; cp smoke/lamp.toml lampmade/character.toml; echo "write $PWD/lampmade" >"$go/n"; mv "$go/n" "$go/2"; do_ find nod; shot m-7-bones; echo end >"$go/n"; mv "$go/n" "$go/3"; do_ click Keep; shot m-8-kept
	cmp smoke/lamp.svg "$f/drawing.svg" && cmp smoke/lamp.toml "$f/character.toml" || bad "other files"; ls "$s"/*crash* 2>/dev/null && bad "it wrote down a crash"; kill $p; echo "ok    a mascot from the empty stage over its drawing to its first move"
}
if [ "$WHAT" = canvas ]; then canvas; exit; fi
if [ "$WHAT" = made ]; then made; exit; fi
if [ "$WHAT" = hand ]; then venv; venv/bin/python smoke/hand.py "$app/Contents/MacOS/bonekit-editor"; exit; fi
if [ "$WHAT" = save ]; then venv; venv/bin/python smoke/hand.py "$app/Contents/MacOS/bonekit-editor" 15; exit; fi
if [ "$WHAT" = button ]; then venv; venv/bin/python smoke/hand.py "$app/Contents/MacOS/bonekit-editor" button; exit; fi
if [ "$WHAT" = kept ]; then venv; ( for i in 1 2; do sleep 330; screencapture -x "pictures/watch-$i.png"; ps -Ao pid,pcpu,rss,etime,command | grep -E 'bonekit|hand.py' | grep -v grep; for q in $(pgrep -f 'bonekit-editor|hand.py'); do sample $q 4 -file "pictures/sample-$i-$q.txt" >/dev/null 2>&1; done; done; pkill -f hand.py ) & w=$!; r=0; venv/bin/python smoke/hand.py "$app/Contents/MacOS/bonekit-editor" kept || r=$?; kill $w; exit $r; fi
if [ "$WHAT" = text ]; then smoke/text.sh "$app/Contents/MacOS/bonekit" worded-out; exit; fi
case "$WHAT" in component|left) joints "$WHAT"; exit ;; esac
[ -n "$REHEARSAL" ] || { welcome with; welcome without; joint; }
open_ "$own"
do_ find "Skip for now"; shot 1-first-start 6; do_ click "Skip for now"; sleep 2
[ -n "$REHEARSAL" ] && { ./ui $p names; shot 2-start; kill $p; exit; }
do_ find "Take switch"; shot 2-first-look; all19; sleep 3; ./ui $p names | tee names; [ "$(grep '| Take ' names | grep -vc 'Take one, make it')" = 19 ] || bad "not nineteen components"; if grep -qF 'Got it' names; then bad "What's new in a fresh installation"; fi
echo "ok    the first start shows nineteen components"; [ ! -e "$own/Bonekit" ] || bad "there is a folder already"
shot 2-start; do_ hover "Take switch"; shot 3-under-the-pointer 1
do_ click "Take switch"; do_ find "The drawing, to try it"
for f in drawing.svg character.toml use.html drawn.css; do [ -s "$own/Bonekit/switch/$f" ] || bad "no $f"; done; ls "$own/Bonekit/switch"
echo "ok    a click on the switch makes a folder and opens it"; ./ui $p move 5 600; shot 4-opened
do_ click "The drawing, to try it"; ./ui $p move 5 600; shot 5-tried; ./ui $p names | grep '| On |' || true
cmp -s "pictures/$me-4-opened.png" "pictures/$me-5-tried.png" && bad "nothing changed"
do_ click "Colour on"; shot 5-colours 1; do_ click "Take $COLOUR"; do_ click Save; grep -q "$COLOUR" "$own/Bonekit/switch/drawing.svg" || bad "the colour is not in the drawing"
echo "ok    a colour is changed and saved"; ./ui $p escape; shot 5-coloured
do_ click "Put it in a web page"; shot 6-in-the-browser 12; do_ find "Copy the lines"
osascript -e "tell application \"System Events\" to set frontmost of (first process whose unix id is $p) to true" || true; shot 6-in-a-page
web=$own/Bonekit/switch/web; ls -l "$web"
for f in NOTICES.txt bonekit.js bonekit.wasm drawn.css index.html switch.bonekit; do [ -s "$web/$f" ] || bad "no web/$f"; done
[ "$(head -1 "$web/bonekit.js")" = "// Bonekit $VERSION" ] || bad "another player"
port=$(lsof -nP -a -p $p -iTCP -sTCP:LISTEN -Fn | sed -n 's/^n127\.0\.0\.1://p' | head -1); [ -n "$port" ] || bad "no address"
echo "== the page at the address of the editor"; "$node" smoke/page.mjs "http://127.0.0.1:$port/" "pictures/$me-7-editor" modules chrome
echo "== the same folder on another server"; cp -R "$web" elsewhere; (cd elsewhere && exec "$node" "$OLDPWD/smoke/serve.mjs" 8123 >/dev/null 2>&1) & s=$!; for i in $(seq 60); do curl -fsS -o /dev/null http://127.0.0.1:8123/ 2>/dev/null && break; sleep 1; done
"$node" smoke/page.mjs http://127.0.0.1:8123/ "pictures/$me-8-server" modules chrome; kill $s
echo "== a component of one's own, with the stand-in agent in the place of a real one"
osascript -e "tell application \"System Events\" to set frontmost of (first process whose unix id is $p) to true" || true; sleep 1
./ui $p escape
do_ click "Start screen"
[ -n "$EARLY" ] || { all19; do_ click "Make your own"; shot 9-without-an-agent; ./ui $p names | grep -c '| Agents |' || bad "without an agent it does not lead to the settings"; ./ui $p escape; }
mkdir -p "$own/.local/bin"; cp claude-agent-acp "$own/.local/bin/"; do_ find "Agent: Claude Code"; shot 9-start
if [ -n "$EARLY" ]; then do_ click "$EARLY"; else all19; do_ click "Make your own"; fi; shot 9-make-your-own; do_ find "What should it be?"; ./ui $p names | tee names; [ -n "$EARLY" ] || grep -qE '\| UI( component)? \|' names || bad "Make it has no UI component"
echo "ok    Make your own leads to Make it, and UI component is there"
do_ click "What should it be?"; ./ui $p type "hello, a switch with a snail"; do_ click "Its name"; ./ui $p type snail; shot 9-asked 1
do_ click "Make it"; do_ click "Go on"; for i in $(seq 60); do [ -s "$own/Bonekit/heard.jsonl" ] && grep -q session/prompt "$own/Bonekit/heard.jsonl" && break; sleep 1; done; sleep 4; shot 9-chat
grep 'kind = "ui"' "$own/Bonekit/snail/character.toml" || bad "it is no UI component"; do_ find "Try again"; ! names | grep -F "The drawing, to try it" || bad "the sample stands in for what is not drawn yet"
"$node" smoke/heard.mjs "$own/Bonekit/heard.jsonl" snail || bad "the chat"; ./ui $p names | grep -F 'Yes.' || bad "the answer is not in the chat"
echo "== the words on a button"
do_ click "Start screen"; all19; do_ click "Take button"; do_ click "Words on the button"; ./ui $p all; ./ui $p type "Buy now"; shot 10-words
grep -F '</bonekit-view>Buy now</button>' "$own/Bonekit/button/use.html" || bad "the words are not in the line"
do_ click "Put it in a web page"; sleep 8; grep -F 'Buy now</button>' "$own/Bonekit/button/web/index.html" || bad "the words are not in the page"; echo "ok    the words on the button are in the page"
echo "== a slider, a double click, a slow press and a quick one"
osascript -e "tell application \"System Events\" to set frontmost of (first process whose unix id is $p) to true" || true; sleep 1
./ui $p escape; do_ click "Start screen"; do_ click "Take slider"; D="The drawing, to try it"; sleep 3; set -- $(./ui $p rect "$D"); shot 11-slider; value() { ./ui $p names | sed -n 's/^AXSlider | Position | //p' | head -1; }
./ui $p drag $(($1 + $3 / 2)) $(($2 + $4 / 2)) $(($1 + $3 - 2)) $(($2 + $4 / 2)); a=$(value); shot 11-slider-right
from=$1; set -- $(./ui $p rect Position); ./ui $p drag $(($1 + $3 / 2)) $(($2 + $4 / 2)) $from $(($2 + $4 / 2)); b=$(value); echo "Position: $a, then $b"
awk "BEGIN { exit !($a > 0.95 && $b < 0.05) }" || bad "the slider did not go along"; echo "ok    the slider is dragged, on the drawing and in the bar"
was=$(./ui $p rect "$D" | cut -d' ' -f3); do_ click Larger; do_ click Larger; set -- $(./ui $p rect "$D"); [ "$3" -gt "$was" ] || bad "Larger does nothing"
./ui $p double $(($1 + $3 / 2)) $(($2 + $4 + 30)); w=$(./ui $p rect "$D" | cut -d' ' -f3); shot 11-double
echo "width: $was, larger $3, after the double click $w"; [ "$w" = "$was" ] || bad "a double click does not bring all of it back"; echo "ok    a double click on the stage"
do_ slow Dark; on Dark; do_ quick Light; on Light; echo "ok    a press of 1.5 seconds counts, and one after which the pointer is away at once"
kill -0 $p || bad "the editor has ended"; ls "$own/Library/Application Support/bonekit-editor"; ls "$own/Library/Application Support/bonekit-editor/"*crash* 2>/dev/null && bad "it wrote down a crash"
kill $p; cat said; rm -rf "$app"
