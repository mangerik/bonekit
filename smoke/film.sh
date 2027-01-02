#!/bin/bash
# Saves films with the installed editor on Ubuntu, X11, with a mouse and the save window of GTK (zenity): film.sh <with|without>. The names of the buttons come from AT-SPI.
set -u; f="$PWD/out/my films ñ"; mkdir -p "$f" work; cp -r characters/kirana components/bell work/
export DISPLAY=:7 XDG_CONFIG_HOME=$PWD/cfg GDK_BACKEND=x11 LIBGL_ALWAYS_SOFTWARE=1; unset WAYLAND_DISPLAY; mkdir -p cfg/bonekit-editor; printf shown >cfg/bonekit-editor/welcome.txt; printf 0.1.0-alpha.25 >cfg/bonekit-editor/version.txt
Xvfb :7 -screen 0 1440x900x24 >/dev/null 2>&1 & sleep 2; xfwm4 >/dev/null 2>&1 & sleep 2
for x in IsEnabled ScreenReaderEnabled; do gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus --method org.freedesktop.DBus.Properties.Set org.a11y.Status $x '<true>' >/dev/null; done
shot() { import -window root "out/$1.png"; }
bad() { shot failed; python3 smoke/ui.py 5 --all | head -120; echo "FAILED $*"; exit 1; }
press() { local xy; xy=$(python3 smoke/ui.py 60 "$1") || bad "never: $1"; xdotool mousemove $xy; sleep .7; xdotool mousedown 1; sleep .12; xdotool mouseup 1; sleep 1.2; }
# In a wide window the button has the word beside its sign, and then that is its name.
card() { python3 smoke/ui.py 30 Film >/dev/null 2>&1 && press Film || press 'Save as a film'; }
seen() { for _ in $(seq "$2"); do python3 smoke/ui.py 5 --all 2>/dev/null | grep -qF -- "$1" && return; sleep 1; done; bad "never seen: $1"; }
# A movement further down: the wheel turns until it lies between the title and the row of shapes.
choose() { local sx sy x y; for _ in $(seq 40); do read -r sx sy <<<"$(python3 smoke/ui.py 30 9:16)"; read -r x y <<<"$(python3 smoke/ui.py 1 "$1" 2>/dev/null)"; b=5; if [ -n "$y" ]; then [ "$y" -ge $((sy - 162)) ] && [ "$y" -le $((sy - 48)) ] && break; [ "$y" -lt $((sy - 162)) ] && b=4; fi; xdotool mousemove $((sx + 60)) $((sy - 100)); sleep .2; xdotool click $b; sleep .5; done; press "$1"; }
open_() { "$1" "$PWD/work/$2" >>out/editor.txt 2>&1 & editor=$!; sleep 12; xdotool search --name Bonekit windowsize --sync %@ 1440 900 windowmove %@ 0 0 2>/dev/null; sleep 3; }
shut() { kill $editor; wait $editor 2>/dev/null; sleep 1; }
# film <name> <movement or nothing> <shape> <size> <way or nothing>
film() {
	card; seen 'no sound' 60; [ -z "$2" ] || choose "$2"; press "$3"; [ -z "$5" ] || press "$5"; seen "$4" 20; sleep 2; shot "card-$1"; press 'Save the film'; sleep 4
	xdotool key ctrl+a; printf %s "$f/$1.mp4" | xclip -selection clipboard; xdotool key ctrl+v; sleep 1; shot "save-$1"; xdotool key Return; t=$(date +%s)
	for _ in $(seq 300); do [ -e "$f/$1.mp4" ] && break; sleep 1; done; [ -e "$f/$1.mp4" ] || bad "no film: $1"; echo "SAVED $1 in $(($(date +%s) - t)) s"; seen "Saved $1" 60
}
new=/usr/lib/bonekit-editor/bonekit-editor old=$PWD/before/usr/lib/bonekit-editor/bonekit-editor
open_ $new kirana; shot 1-editor
if [ "$1" = without ]; then card; sleep 6; shot 2-card; python3 smoke/ui.py 5 --all | grep -i ffmpeg || bad "nothing about ffmpeg"; shut; echo "RESULT without ffmpeg: said in the card"; exit 0; fi
film 'Kirana läuft 影片' Walk 16:9 '1920 x 1080' ''; film fade-walk Walk 16:9 '1920 x 1080' Fade; film blur-get-up 'Get up' 1:1 '1080 x 1080' Blur; shut
open_ $new bell; film blur-bell '' 1:1 '1080 x 1080' Blur; shut
open_ "$old" kirana; film old-walk Walk 16:9 '1920 x 1080' ''; shut; open_ $new kirana; film new-walk Walk 16:9 '1920 x 1080' ''; shut
ls -la "$f"; echo "RESULT with ffmpeg ok"
