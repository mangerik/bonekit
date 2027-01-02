#!/bin/bash
# gate-linux.sh <deb|tar.gz> <placed|published|live>: the public alpha.23, installed as a person does, updates itself with the mouse. The three ways: see gate-mac.sh.
# Where a computer asks for the password, a rule of the system says yes here.
set -Eeo pipefail; . smoke/config; trap 'echo "ended at line $LINENO"' ERR
kind=$1 mode=$2 O=${FROM:-0.1.0-alpha.23} N=0.1.0-alpha.24 f=bonekit-editor-linux-x64.$1 R=https://github.com/mangerik/bonekit/releases/download; mkdir -p pictures
if [ "$3" != inside ]; then
	mkdir old new; for x in $f SHA256SUMS; do env -i PATH=/usr/bin:/bin curl -fsSL --retry 3 -o old/$x $R/v$O/$x; done; (cd old; grep "  $f\$" SHA256SUMS | sha256sum -c); echo "that is the public file of $O"
	if [ $mode = live ]; then curl -fsS -o new/update.txt https://bonekit.com/update.txt; else gh release download smoke-alpha25 -R "$GITHUB_REPOSITORY" -D new -p update.txt; fi
	if [ $mode = placed ]; then gh release download smoke-alpha25 -R "$GITHUB_REPOSITORY" -D new -p $f; else curl -fsSL --retry 3 -o new/$f $R/v$N/$f; fi
	python3 - $f <<'P'
import hashlib, json, sys
said = json.loads(open('new/update.txt').read().split('\n', 2)[2]); f = sys.argv[1]; assert said['version'] == '0.1.0-alpha.24' and said['files'][f]['sha256'] == hashlib.sha256(open('new/' + f, 'rb').read()).hexdigest(), 'the description names another file'; print('the new file:', said['files'][f])
P
	sudo apt-get update -q >/dev/null; sudo apt-get install -qy xvfb xclip imagemagick xdotool xfwm4 mesa-vulkan-drivers at-spi2-core dbus-x11 python3-gi python3-tomli gir1.2-atspi-2.0 policykit-1 libxkbcommon-x11-0 libxcursor1 libxi6 libx11-xcb1 >/dev/null 2>&1 || sudo apt-get install -qy xvfb xclip imagemagick xdotool xfwm4 mesa-vulkan-drivers at-spi2-core dbus-x11 python3-gi python3-tomli gir1.2-atspi-2.0 polkitd pkexec >/dev/null
	printf '[update]\nIdentity=unix-user:%s\nAction=org.freedesktop.policykit.exec\nResultAny=yes\nResultInactive=yes\nResultActive=yes\n' "$(id -un)" | sudo tee /etc/polkit-1/localauthority/50-local.d/update.pkla >/dev/null || true
	echo "polkit.addRule(function(a, s) { if (a.id == 'org.freedesktop.policykit.exec' && s.user == '$(id -un)') return 'yes'; });" | sudo tee /etc/polkit-1/rules.d/50-update.rules >/dev/null || true; sudo systemctl restart polkit || true
	if [ $kind = deb ]; then sudo apt-get install -qy "./old/$f" | tail -1; fi
	Xvfb :7 -screen 0 1600x1000x24 >/dev/null 2>&1 & sleep 2; export DISPLAY=:7 HOME=$(mktemp -d); unset XDG_CONFIG_HOME XDG_DATA_HOME
	if [ $kind = tar.gz ]; then mkdir unpacked; tar -xzf old/$f -C unpacked; unpacked/bonekit-editor-linux-x64/install.sh; fi
	exec dbus-run-session -- "$0" $kind $mode inside
fi
xfwm4 --compositor=off >/dev/null 2>&1 & sleep 1
for x in IsEnabled ScreenReaderEnabled; do gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus --method org.freedesktop.DBus.Properties.Set org.a11y.Status $x '<true>' >/dev/null; done
e=/usr/lib/bonekit-editor/bonekit-editor; [ $kind = deb ] || e=$HOME/.local/lib/bonekit-editor/bonekit-editor; s=$HOME/.config/bonekit-editor u=$HOME/.local/share/bonekit-ai/update
shot() { import -window root "pictures/$1.png" || true; }
bad() { echo "::error::$*"; shot failed; python3 smoke/ui.py 5 --all | head -80; ls -la "$u" 2>/dev/null; cat said; exit 1; }
pid() { pgrep -f "^$e" | head -1 || true; }
click() { local xy; xy=$(python3 smoke/ui.py "${2:-60}" "$1") || bad "$1"; xdotool mousemove $xy; sleep 1; xdotool mousedown 1; sleep 0.15; xdotool mouseup 1; sleep 1; echo "clicked: $1 at $xy"; }
c="$HOME/my game/kirana"; mkdir -p "$HOME/my game" "$s"; cp -R characters/kirana "$c"; cp -R characters/oren "$HOME/my game/"; sed 's/^\[character\]/[character]\n# never saved/' "$c/character.toml" >"$c/character.unsaved.toml"; cp "$c/character.unsaved.toml" kept.toml
printf 'open\t%s\nopen\t%s\nview\t%s\n' "$c" "$HOME/my game/oren" "$c" >"$s/tabs.txt"; printf 1.1 >"$s/size.txt"; printf shown >"$s/welcome.txt"; printf %s "$O" >"$s/version.txt"; printf less >"$s/motion.txt"
if [ $mode != live ]; then mkdir -p "$u"; cp new/update.txt "$u/description.txt"; [ $mode = published ] || cp new/$f "$u/$N-$f"; printf %s "$(date +%s)" >"$s/looked-for-updates.txt"; fi
[ "$($e --version)" = "bonekit-editor $O" ]; $e --version; $(dirname $e)/bonekit-ai --version
$e >said 2>&1 & p=$!; disown; sleep 8; shot 1-old
if [ $mode = placed ]; then click "Install update"; else click "Update to Bonekit alpha.24"; fi; python3 smoke/ui.py 240 "Install now" >/dev/null || bad "it was not got ready"; shot 2-ready; click "Install now"
q=; for i in $(seq 240); do sleep 0.5; q=$(pid); [ -n "$q" ] && [ "$q" != "$p" ] && break; [ $((i % 20)) = 0 ] && shot 3-wait-$i; done; [ -n "$q" ] && [ "$q" != "$p" ] || bad "no new editor"
python3 smoke/ui.py 60 "Got it" >/dev/null || bad "What's new does not come"; sleep 2; shot 4-new; python3 smoke/ui.py 20 --all >names
for w in "Now $N." "$WORDS"; do grep -qF "$w" names || bad "the card does not say: $w"; done; [ "$(cat "$s/version.txt")" = "$N" ] || bad "version.txt"; click "Got it"; sleep 2; python3 smoke/ui.py 20 --all | grep -qF 'Got it' && bad "a press does not end the card"; echo "ok    What's new came with $N and went with a press"
v=$($e --version); echo "$v"; [ "$v" = "bonekit-editor $N" ] || bad "it is $v"; [ $kind != deb ] || dpkg-query -W bonekit-editor
cmp kept.toml "$c/character.unsaved.toml" || bad "the work that was not saved"; cat "$s/tabs.txt"; [ "$(grep -c '^open' "$s/tabs.txt")" = 2 ] || bad "the tabs"; [ "$(cat "$s/size.txt")" = 1.1 ] && [ "$(cat "$s/motion.txt")" = less ] || bad "the settings"
ls "$u" 2>/dev/null | grep linux && bad "the download is still there"
mkdir -p check; if [ $kind = deb ]; then dpkg -x new/$f check; cmp check/usr/lib/bonekit-editor/bonekit-editor $e; else tar -xzf new/$f -C check; cmp check/bonekit-editor-linux-x64/bonekit-editor $e; fi; echo "the installed editor is byte for byte that of the new file"
kill $q; sleep 2; $e >said 2>&1 & disown; sleep 8; python3 smoke/ui.py 60 --all | grep -iE 'kirana|oren|Film' | head -5 || bad "nothing is open"; sleep 6; shot 5-again; python3 smoke/ui.py 20 --all | grep -qF 'Got it' && bad "What's new comes a second time"; echo "ok    not again after the next start"; kill "$(pid)"; ls "$s"/*crash* 2>/dev/null && bad "it wrote down a crash"
echo "ok    $kind, $mode: the public $O became $N with the mouse, tabs, settings and unsaved work kept"
# And one look at the live gallery in the editor that has just updated itself.
if [ $mode = live ]; then sleep 2; /usr/bin/python3 smoke/gallery.py "$e" look; fi
