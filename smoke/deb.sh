#!/bin/bash
# Installs the .deb of the new version over the older one, as a person with sudo does it, and looks whether the settings stay.
set -eo pipefail
. smoke/config; mkdir -p pictures; file=bonekit-editor-linux-x64.deb; settings=~/.config/bonekit-editor
bad() { echo "::error::$*"; exit 1; }
gh release download "$OLD" --repo "$GITHUB_REPOSITORY" --dir old --pattern "$file"
gh release download "$NEW" --repo "$GITHUB_REPOSITORY" --dir in --pattern "*linux-x64.deb"
grep "$file" smoke/SHA256SUMS | (cd in && sha256sum -c)
sudo apt-get update -q >/dev/null
sudo apt-get install -qy xvfb imagemagick xdotool mesa-vulkan-drivers >/dev/null 2>&1
Xvfb :7 -screen 0 1600x1000x24 >/dev/null 2>&1 & export DISPLAY=:7
version() {
	for p in bonekit-editor bonekit /usr/lib/bonekit-editor/bonekit-ai; do $p --version; done | tee said
	[ "$(grep -c " $1\$" said)" = 3 ] || bad "not all three are $1"
	[ "$(dpkg-query -W -f '${Version} ${Status}' bonekit-editor)" = "${1/-/\~} install ok installed" ] || bad "$(dpkg-query -W bonekit-editor)"
}
# editor <picture> <seconds> [<folder>]
editor() {
	local name=$1 seconds=$2; shift 2
	bonekit-editor "$@" >said 2>&1 & local p=$!
	for s in $(seq "$seconds"); do sleep 1; kill -0 $p 2>/dev/null || { cat said; bad "the editor ended after $s seconds"; }; done
	xdotool search --onlyvisible --class '^bonekit-editor$' >/dev/null || bad "no window"
	import -window root "pictures/$name.png"
	echo "open for $seconds seconds, with a window"; kill $p; wait $p || true; cat said
}
settings() { (cd $settings && find . -type f ! -name tabs.lock | sort | xargs sha256sum); }
echo "== the older version"
sudo apt-get install -qy "./old/$file" | tail -3; version "$OLDVERSION"
mkdir -p "$HOME/My characters"; cp -R characters/kirana characters/oren "$HOME/My characters/"
things() { (cd "$HOME/My characters" && find . -type f | sort | xargs sha256sum); }; things >things
editor "$1-old" 15 "$HOME/My characters/kirana"
printf 1.25 >$settings/size.txt; printf less >$settings/motion.txt
grep -q kirana $settings/recent.txt || bad "the old one remembers nothing, so nothing can be lost"
settings | tee before
echo "== the new version over it"
dpkg --compare-versions "${VERSION/-/\~}" gt "${OLDVERSION/-/\~}" || bad "for apt the new version is not newer"
sudo apt-get install -qy "./in/$file" | tee upgrade; grep -q '^1 upgraded, 0 newly installed' upgrade || bad "apt does not call it an upgrade"; version "$VERSION"
settings | diff before - || bad "the settings changed"
echo "every file of the settings is the same"
editor "$1-over" 25
grep -qx 1.25 <(cat $settings/size.txt; echo) && grep -qx less <(cat $settings/motion.txt; echo) || bad "size or motion"
grep -H kirana $settings/recent.txt $settings/tabs.txt || bad "Kirana is forgotten"
things | diff things - || bad "a character has changed"; echo "no byte of the characters has changed"
ls $settings; ls $settings/*crash* 2>/dev/null && bad "it wrote down a crash"
echo "== the program"
smoke/build.sh "$(command -v bonekit)" deb; bash smoke/switch.sh "$(command -v bonekit)" deb; bash smoke/take.sh "$(command -v bonekit)" deb
echo "== removed"
sudo apt-get purge -qy bonekit-editor | tail -2
command -v bonekit bonekit-editor && bad "a command stays"
[ ! -e /usr/lib/bonekit-editor ] || bad "the folder stays"
[ -e $settings/size.txt ] && echo "the settings are still there" || bad "the settings are gone"
