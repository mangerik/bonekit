#!/bin/bash
# first.sh <name>: the first start on Linux, as somebody who has just installed the .deb: no settings, no folder, no agent. With the mouse.
set -eo pipefail
set -a; . smoke/config; set +a; mkdir -p pictures; me=$1; file=bonekit-editor-linux-x64.deb
bad() { echo "::error::$*"; import -window root "pictures/$me-failed.png" || true; cat said || true; exit 1; }
if [ "$2" != inside ]; then
	gh release download "$NEW" --repo "$GITHUB_REPOSITORY" --dir in --pattern "*linux-x64.deb"
	grep "$file" smoke/SHA256SUMS | (cd in && sha256sum -c)
	sudo apt-get update -q >/dev/null
	sudo apt-get install -qy xvfb imagemagick xdotool xfwm4 xclip mesa-vulkan-drivers at-spi2-core dbus-x11 python3-gi python3-pil python3-tomli gir1.2-atspi-2.0 >/dev/null 2>&1
	sudo apt-get install -qy "./in/$file" | tail -1
	mkdir modules; cp tests/view/package*.json modules/; (cd modules && npm ci --ignore-scripts --no-audit --no-fund)
	Xvfb :7 -screen 0 1600x1000x24 >/dev/null 2>&1 &
	sleep 2; export DISPLAY=:7 HOME=$(mktemp -d); unset XDG_CONFIG_HOME
	find "$HOME" -mindepth 1 | grep . && bad "the home folder is not empty"
	# Nothing of the machine that could be an agent.
	export PATH=/usr/local/bin:/usr/bin:/bin NODE=$(command -v node)
	for a in claude codex opencode agy; do command -v $a && bad "an agent is here"; done
	exec dbus-run-session -- "$0" "$me" inside
fi
xfwm4 --compositor=off >/dev/null 2>&1 & sleep 1
gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus --method org.freedesktop.DBus.Properties.Set org.a11y.Status IsEnabled '<true>' >/dev/null
gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus --method org.freedesktop.DBus.Properties.Set org.a11y.Status ScreenReaderEnabled '<true>' >/dev/null
# The page opens in the browser of the machine. A home without a desktop has none chosen.
printf '#!/bin/sh\nexec google-chrome --no-first-run --no-default-browser-check "$@"\n' >/tmp/browser; chmod +x /tmp/browser; export BROWSER=/tmp/browser
shot() { sleep "${2:-3}"; import -window root "pictures/$me-$1.png"; }
at() { python3 smoke/ui.py 60 "$1" || bad "$1"; }
# The start screen may be longer than the window: what lies outside is scrolled into it.
seen() { local xy i; case "$1" in "Take "*|"All 19"|"Make your own") ;; *) at "$1"; return ;; esac; for i in $(seq 9); do xy=$(at "$1"); set -- "$1" $xy; if [ "$3" -gt 960 ]; then xdotool mousemove 900 600 click --repeat 3 5; elif [ "$3" -lt 5 ]; then xdotool mousemove 900 600 click --repeat 3 4; else break; fi; sleep 1; done; echo "$xy"; }
all19() { sleep 2; if python3 smoke/ui.py 60 --all | grep -q '| All 19'; then click "All 19"; fi; }
click() { local xy; xy=$(seen "$1"); xdotool mousemove $xy; sleep 1; xdotool mousedown 1; sleep 0.15; xdotool mouseup 1; sleep 2; echo "clicked: $1 at $xy"; }
key() { xdotool search --onlyvisible --class '^bonekit-editor$' windowactivate || true; sleep 1; xdotool key "$1"; sleep 1; }
type_() { xdotool type --delay 40 "$1"; sleep 1; }
on() { python3 smoke/ui.py 60 --all | grep -E "\| $1 \| checked" >/dev/null || bad "$1 is not on"; }
drag() { local i; xdotool mousemove $1 $2; sleep 1; xdotool mousedown 1; for i in 1 2 3 4 5 6 7 8; do sleep 0.1; xdotool mousemove $(($1 + ($3 - $1) * i / 8)) $(($2 + ($4 - $2) * i / 8)); done; sleep 0.3; xdotool mouseup 1; sleep 2; echo "dragged: $*"; }
# A press that is held for long, and one after which the pointer is away at once.
slow() { xdotool mousemove $(at "$1"); sleep 1; xdotool mousedown 1; sleep 1.5; xdotool mouseup 1; sleep 2; }
quick() { local xy; xy=$(at "$1"); xdotool mousemove $xy; sleep 1; xdotool mousedown 1 mouseup 1 mousemove 5 700; sleep 2; }
# The welcome from its first step to its last, with a fresh home folder: with an agent that is there, or without any.
welcome() {
	local own; own=$(mktemp -d); if [ "$1" = with ]; then mkdir -p "$own/.local/bin"; cp claude-agent-acp "$own/.local/bin/"; fi
	HOME=$own bonekit-editor >said 2>&1 & p=$!
	at "Get started" >/dev/null; shot "0-$1-1" 6; click "Get started"; shot "0-$1-2" 2; click Continue; shot "0-$1-3" 2; click Continue; at "$CARD" >/dev/null; shot "0-$1-4"; python3 smoke/ui.py 60 --all; click "$CARD"; shot "0-$1-5"
	if [ "$1" = with ]; then click "$LAST"; else
		click "Choose a component"; at "Take switch" >/dev/null; at "Connect an agent" >/dev/null; shot "0-$1-7"
	fi
	if [ "$1" = with ]; then at "What should it be?" >/dev/null; shot "0-$1-7"; on "$KIND"; fi; kill -0 $p || bad "the editor has ended"; kill $p; wait $p 2>/dev/null || true
	if [ "$1" = with ]; then echo "ok    through the welcome with an agent: the card leads to Make it, and $KIND is chosen"; else echo "ok    through the welcome without an agent: the card leads to the finished components, and above them stands Connect an agent"; fi
}
# An example is opened by the welcome, and one of its joints is dragged.
joint() {
	local own; own=$(mktemp -d); HOME=$own bonekit-editor >said 2>&1 & p=$!
	click "Get started"; click Continue; click Continue; click Kirana; click "Open Kirana"; click Joints; sleep 4; cp "$own/Bonekit/kirana/character.toml" before.toml
	# The tip of her hair, pt4, lies 0.2975 of the height of the sheet left of its middle and 0.4437 below its top, and the sheet is found by its colour.
	for i in $(seq 12); do shot 0-joints 3; set -- $(convert "pictures/$me-0-joints.png" txt:- | grep -i '#E9EEF2' | cut -d: -f1 | awk -F, 'NR==1{a=c=$1;b=d=$2} {if($1<a)a=$1;if($1>c)c=$1;if($2<b)b=$2;if($2>d)d=$2} END{if(!NR)exit; h=d-b; printf "%d %d", (a+c)/2-0.2975*h, b+0.4437*h}'); [ $# = 2 ] && break; echo 'NOTE  the stage is not painted yet'; done; [ $# = 2 ] || bad "the sheet is not in the picture"
	drag $1 $2 $(($1 + 40)) $(($2 - 24)); shot 0-joint-dragged; click Save
	diff before.toml "$own/Bonekit/kirana/character.toml" | tee joint || true; [ "$(grep -c '^>' joint)" = 1 ] || bad "not one joint has changed"; kill $p; wait $p 2>/dev/null || true
	echo "ok    the welcome opens Kirana, and a joint is dragged with the mouse and saved"
}
# From the welcome to a moving thing of one's own: the blank canvas, two shapes with the mouse, save, a third shape, a second editor, a hard end,
# a new start that brings the third one back, "Make it move" with the stand-in agent, Keep, a hard end again.
start() { bonekit-editor "$@" >said 2>&1 & p=$!; }
hard() { kill -9 $1; wait $1 2>/dev/null || true; }
names() { python3 smoke/ui.py 60 --all; }
# frame <four numbers of a hundred>: a pull with the mouse from there to there on the canvas.
frame() { local r; r=($(python3 smoke/ui.py 60 "The drawing" rect)); drag $((r[0] + r[2] * $1 / 100)) $((r[1] + r[3] * $2 / 100)) $((r[0] + r[2] * $3 / 100)) $((r[1] + r[3] * $4 / 100)); }
canvas() {
	local own=$HOME f=$HOME/Bonekit/nubi q; mkdir -p "$own/.local/bin"; cp claude-agent-acp "$own/.local/bin/"
	start; click "Get started"; click Continue; click Continue; click "Blank canvas"; shot c-1-welcome; click "Start drawing"; at "The drawing" >/dev/null; shot c-2-blank
	click Ellipse; frame 40 35 60 65; click Rectangle; frame 47 22 53 42; shot c-3-two-shapes; names | grep -E 'ellipse-1|rectangle-1'
	click Save; at "Name of the drawing" >/dev/null; type_ nubi; shot c-4-name 1; key Return; sleep 3; cat "$f/drawing.svg"
	grep -q 'id="ellipse-1"' "$f/drawing.svg" && grep -q 'id="rectangle-1"' "$f/drawing.svg" || bad "the two shapes are not in the file"; echo "ok    from the welcome to a blank canvas, two shapes with the mouse, saved"
	cp "$f/drawing.svg" saved.svg; click Polygon; frame 42 66 48 76; sleep 4; shot c-5-third; grep -q 'polygon-1' "$f/drawing.unsaved.svg" || bad "the third shape is not put aside"; cmp saved.svg "$f/drawing.svg" || bad "saved without being asked"
	cp "$f/drawing.unsaved.svg" aside.svg; q=$p; start "$f"; sleep 15; shot c-6-second-editor; kill -0 $p || bad "the second editor has ended"; hard $p; p=$q; cmp aside.svg "$f/drawing.unsaved.svg" || bad "the second editor took what the first one has not saved"
	kill -0 $p || bad "the first editor has ended"; echo "ok    a second editor leaves it to the first one"; hard $p; sleep 1; start; at "The drawing" >/dev/null; shot c-7-back 6; names | grep polygon-1 || bad "the third shape did not come back"
	click Save; sleep 2; grep -q 'polygon-1' "$f/drawing.svg" || bad "what came back is not saved"; [ ! -e "$f/drawing.unsaved.svg" ] || bad "it is still put aside"; echo "ok    a hard end, a new start, and what was not saved is there again"
	mkdir -p made "$own/Bonekit/go"; cp "$f/drawing.svg" saved.svg; cp saved.svg made/drawing.svg; cp smoke/nubi.toml made/character.toml; echo "write $PWD/made" >"$own/Bonekit/go/1"; echo end >"$own/Bonekit/go/2"
	click "Make it move"; key ctrl+a; type_ "Grow and make it move"; shot c-8-asks 1; key Return; sleep 3; if names | grep -q '| Go on'; then click "Go on"; fi
	at Keep >/dev/null; shot c-9-moves; shot c-9-moves-on 0.3; cmp -s "pictures/$me-c-9-moves.png" "pictures/$me-c-9-moves-on.png" && bad "nothing moves"; click Keep; shot c-10-kept
	cmp smoke/nubi.toml "$f/character.toml" && cmp saved.svg "$f/drawing.svg" || bad "the files are others"; [ ! -e "$f/drawing.before.svg" ] || bad "the drawing before is still there"
	bonekit check "$f" || bad "it does not build"; bonekit build "$f" -o out; [ -s out/nubi.bonekit ] || bad "nothing is built"; hard $p; start; at idle >/dev/null; sleep 2; names | grep -E 'idle|hat' || bad "the moving thing did not come back"; shot c-11-again 1; ls -a "$f"
	kill -0 $p || bad "the editor has ended"; ls "$HOME"/.config/bonekit-editor/*crash* 2>/dev/null && bad "it wrote down a crash"; kill $p; cat said; echo "ok    Make it move, Keep, and it is there after a hard end"
	sleep 1; /usr/bin/python3 smoke/joints.py keep "$(command -v bonekit-editor)" "$f"
}
# What's new after an older version, Try it, not a second time; then a mascot from words, from the empty stage to the finished one, with the stand-in agent.
made() {
	local own=$HOME s f go r; s="$own/.config/bonekit-editor"; f=$own/Bonekit/lamp go=$own/Bonekit/go; mkdir -p "$s" "$own/.local/bin" "$go"; cp claude-agent-acp "$own/.local/bin/"; printf shown >"$s/welcome.txt"; echo "$own/Bonekit" >"$s/folders.txt"
	start; at "Got it" >/dev/null; shot m-1-new; names >names; for w in "Now $VERSION." "$WORDS"; do grep -qF "$w" names || bad "the card does not say: $w"; done; [ "$(cat "$s/version.txt")" = "$VERSION" ] || bad "version.txt"
	click "Try it"; at "Say what should change" >/dev/null; shot m-2-try 8; names | grep -qF "Got it" && bad "the card stays"; echo "ok    Try it opens the chat of a character with a wish for one clip"
	hard $p; sleep 1; start; at "Home" >/dev/null; sleep 8; names | grep -qF "Got it" && bad "What's new comes a second time"; echo "ok    What's new comes once"
	click "Home"; all19; click "Make your own"; at "What should it be?" >/dev/null; click Mascot; click "What should it be?"; type_ "Grow a green lamp"; click "Its name"; type_ lamp; shot m-4-asked 1; click "Make it"; sleep 3; if names | grep -qF '| Go on'; then click "Go on"; fi; shot m-5-empty 8
	[ -e "$f/character.toml" ] || bad "no folder"; names >names; for w in wave head leaf_right; do grep -qE "\| $w( \||$)" names && bad "the sample is seen: $w"; done; echo "ok    nothing of the sample while it is being made"
	echo "draw $PWD/smoke/lamp.svg" >"$go/n"; mv "$go/n" "$go/1"; shot m-6-drawing 6; cmp -s "pictures/$me-m-5-empty.png" "pictures/$me-m-6-drawing.png" && bad "the drawing is not shown"; names | grep -qE '\| nod( \||$)' && bad "a move before there is one"
	mkdir -p lampmade; cp smoke/lamp.svg lampmade/drawing.svg; cp smoke/lamp.toml lampmade/character.toml; echo "write $PWD/lampmade" >"$go/n"; mv "$go/n" "$go/2"; at nod >/dev/null; shot m-7-bones; echo end >"$go/n"; mv "$go/n" "$go/3"; click Keep; shot m-8-kept
	cmp smoke/lamp.svg "$f/drawing.svg" && cmp smoke/lamp.toml "$f/character.toml" || bad "other files"; ls "$s"/*crash* 2>/dev/null && bad "it wrote down a crash"; kill $p; echo "ok    a mascot from the empty stage over its drawing to its first move"
}
if [ "$WHAT" = canvas ]; then canvas; exit; fi
if [ "$WHAT" = made ]; then made; exit; fi
if [ "$WHAT" = hand ]; then /usr/bin/python3 smoke/hand.py "$(command -v bonekit-editor)"; exit; fi
if [ "$WHAT" = save ]; then /usr/bin/python3 smoke/hand.py "$(command -v bonekit-editor)" 15; exit; fi
if [ "$WHAT" = button ]; then /usr/bin/python3 smoke/hand.py "$(command -v bonekit-editor)" button; exit; fi
if [ "$WHAT" = kept ]; then /usr/bin/python3 smoke/hand.py "$(command -v bonekit-editor)" kept; exit; fi
if [ "$WHAT" = text ]; then smoke/text.sh "$(command -v bonekit)" worded-out; exit; fi
case "$WHAT" in component|left) /usr/bin/python3 smoke/joints.py "$WHAT" "$(command -v bonekit-editor)"; exit ;; esac
[ -n "$REHEARSAL" ] || { welcome with; welcome without; joint; }
bonekit-editor >said 2>&1 & p=$!
at "Skip for now" >/dev/null; shot 1-first-start 6; click "Skip for now"; sleep 2
[ -n "$REHEARSAL" ] && { python3 smoke/ui.py 60 --all; shot 2-start; kill $p; exit; }
at "Take switch" >/dev/null; shot 2-first-look; all19; sleep 3; python3 smoke/ui.py 60 --all | tee names
[ "$(grep '| Take ' names | grep -vc 'Take one, make it')" = 19 ] || bad "not nineteen components"; if grep -qF 'Got it' names; then bad "What's new in a fresh installation"; fi
echo "ok    the first start shows nineteen components"; [ ! -e "$HOME/Bonekit" ] || bad "there is a folder already"
shot 2-start; xdotool mousemove $(seen "Take switch"); shot 3-under-the-pointer 1
click "Take switch"; at "The drawing, to try it" >/dev/null
for f in drawing.svg character.toml use.html drawn.css; do [ -s "$HOME/Bonekit/switch/$f" ] || bad "no $f"; done; ls "$HOME/Bonekit/switch"
echo "ok    a click on the switch makes a folder and opens it"; xdotool mousemove 5 700; shot 4-opened
click "The drawing, to try it"; xdotool mousemove 5 700; shot 5-tried
python3 smoke/ui.py 60 --all | grep '| On |' | tee on || true; grep -q checked on || bad "a click on the drawing does not switch it on"; echo "ok    a click on the drawing switches it on"
cmp -s "pictures/$me-4-opened.png" "pictures/$me-5-tried.png" && bad "nothing changed"
click "Colour on"; shot 5-colours 1; click "Take $COLOUR"; click Save; grep -q "$COLOUR" "$HOME/Bonekit/switch/drawing.svg" || bad "the colour is not in the drawing"
echo "ok    a colour is changed and saved"; key Escape; shot 5-coloured
click "Put it in a web page"; at "Copy the lines" >/dev/null; shot 6-in-the-browser 12
xdotool search --onlyvisible --class '^bonekit-editor$' windowactivate || true; shot 6-in-a-page
web=$HOME/Bonekit/switch/web; ls -l "$web"
for f in NOTICES.txt bonekit.js bonekit.wasm drawn.css index.html switch.bonekit; do [ -s "$web/$f" ] || bad "no web/$f"; done
grep -q "^// Bonekit $VERSION$" "$web/bonekit.js" || bad "another player"
port=$(ss -ltnpH | grep "pid=$p," | grep -o '127\.0\.0\.1:[0-9]*' | cut -d: -f2 | head -1); [ -n "$port" ] || bad "no address"
echo "== the page at the address of the editor"; "$NODE" smoke/page.mjs "http://127.0.0.1:$port/" "pictures/$me-7-editor" modules chrome
echo "== the same folder on another server"; cp -R "$web" elsewhere; (cd elsewhere && exec python3 -m http.server 8123 --bind 127.0.0.1 >/dev/null 2>&1) & s=$!; for i in $(seq 60); do curl -fsS -o /dev/null http://127.0.0.1:8123/ 2>/dev/null && break; sleep 1; done
"$NODE" smoke/page.mjs http://127.0.0.1:8123/ "pictures/$me-8-server" modules chrome; kill $s
echo "== a component of one's own, with the stand-in agent in the place of a real one"
key Escape
click "Start screen"
[ -n "$EARLY" ] || { all19; click "Make your own"; shot 9-without-an-agent; python3 smoke/ui.py 60 --all | grep -c '| Agents |' || bad "without an agent it does not lead to the settings"; key Escape; }
mkdir -p "$HOME/.local/bin"; cp claude-agent-acp "$HOME/.local/bin/"; at "Agent: Claude Code" >/dev/null; shot 9-start
if [ -n "$EARLY" ]; then click "$EARLY"; else all19; click "Make your own"; fi; shot 9-make-your-own; at "What should it be?" >/dev/null || bad "no field"; python3 smoke/ui.py 60 --all | tee names; [ -n "$EARLY" ] || grep -qE '\| UI( component)? \|' names || bad "Make it has no UI component"
echo "ok    Make your own leads to Make it, and UI component is there"
click "What should it be?"; type_ "hello, a switch with a snail"; click "Its name"; type_ snail; shot 9-asked 1
click "Make it"; click "Go on"; for i in $(seq 60); do [ -s "$HOME/Bonekit/heard.jsonl" ] && grep -q session/prompt "$HOME/Bonekit/heard.jsonl" && break; sleep 1; done; sleep 4; shot 9-chat
grep 'kind = "ui"' "$HOME/Bonekit/snail/character.toml" || bad "it is no UI component"; at "Try again" >/dev/null; ! names | grep -F "The drawing, to try it" || bad "the sample stands in for what is not drawn yet"
"$NODE" smoke/heard.mjs "$HOME/Bonekit/heard.jsonl" snail || bad "the chat"; python3 smoke/ui.py 60 --all | grep -F 'Yes.' || bad "the answer is not in the chat"
echo "== the words on a button"
click "Start screen"; all19; click "Take button"; click "Words on the button"; key ctrl+a; type_ "Buy now"; shot 10-words
grep -F '</bonekit-view>Buy now</button>' "$HOME/Bonekit/button/use.html" || bad "the words are not in the line"
click "Put it in a web page"; sleep 8; grep -F 'Buy now</button>' "$HOME/Bonekit/button/web/index.html" || bad "the words are not in the page"; echo "ok    the words on the button are in the page"
echo "== a slider, a double click, a slow press and a quick one"
key Escape; click "Start screen"; click "Take slider"; D="The drawing, to try it"; sleep 3; set -- $(python3 smoke/ui.py 60 "$D" rect); shot 11-slider
drag $(($1 + $3 / 2)) $(($2 + $4 / 2)) $(($1 + $3 - 2)) $(($2 + $4 / 2)); a=$(python3 smoke/ui.py 60 Position value); shot 11-slider-right
drag $(at Position) $1 $(at Position | cut -d' ' -f2); b=$(python3 smoke/ui.py 60 Position value); echo "Position: $a, then $b"
awk "BEGIN { exit !($a > 0.95 && $b < 0.05) }" || bad "the slider did not go along"; echo "ok    the slider is dragged, on the drawing and in the bar"
click Larger; click Larger; set -- $(python3 smoke/ui.py 60 "$D" rect) "$3"; [ "$3" -gt "$5" ] || bad "Larger does nothing"
xdotool mousemove $(($1 + $3 / 2)) $(($2 + $4 + 30)); sleep 1; xdotool click --repeat 2 --delay 120 1; sleep 2; w=$(python3 smoke/ui.py 60 "$D" rect | cut -d' ' -f3); shot 11-double
echo "width: $5, larger $3, after the double click $w"; [ "$w" = "$5" ] || bad "a double click does not bring all of it back"; echo "ok    a double click on the stage"
slow Dark; on Dark; quick Light; on Light; echo "ok    a press of 1.5 seconds counts, and one after which the pointer is away at once"
kill -0 $p || bad "the editor has ended"; ls "$HOME"/.config/bonekit-editor; ls "$HOME"/.config/bonekit-editor/*crash* 2>/dev/null && bad "it wrote down a crash"
kill $p; cat said
