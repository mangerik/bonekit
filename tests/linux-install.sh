#!/bin/sh
# Installs the real editor on a clean Linux, starts it from its entry in the menu, looks for its window on X11 and on
# Wayland, and removes it again. Needs Docker and the network; release.yml runs it on every system that is named there.
#   tests/linux-install.sh <image> <file> <folder for the pictures>
#   tests/linux-install.sh ubuntu:22.04 dist/bonekit-editor-linux-x64.deb target/linux
#   tests/linux-install.sh fedora:43 dist/bonekit-editor-linux-x64.tar.gz target/linux
if [ "$1" != --inside ]; then
	cd "$(dirname "$0")/.." || exit 1
	mkdir -p "$3"
	# Fedora gives sway that right, and it does not start where the container has it not.
	exec docker run --rm --init --platform linux/amd64 --shm-size 1g --cap-add SYS_NICE -v "$PWD/tests:/tests:ro" -v "$(realpath "$(dirname "$2")"):/in:ro" -v "$(realpath "$3"):/out" \
		"$1" sh /tests/linux-install.sh --inside "/in/$(basename "$2")"
fi
file="$2"
. /etc/os-release
system="$ID-${VERSION_ID%%.*}"
bad() {
	echo "LINUX INSTALL FAILED on $system: $*"
	exit 1
}
step() { echo "== $*"; }
# As a person who is not root, with the usual folders and nothing of this script.
person() { su person -c "cd; export XDG_RUNTIME_DIR=/tmp/run; $*"; }
useradd -m -s /bin/sh person
mkdir -m 700 /tmp/run && chown person /tmp/run
export DEBIAN_FRONTEND=noninteractive

case "$file" in
*.deb)
	# Images leave out the documents, a computer does not.
	rm -f /etc/dpkg/dpkg.cfg.d/excludes
	apt-get update -q >/dev/null || bad "apt-get update"
	step "apt install"
	apt-get install -qy "$file" >/tmp/said 2>&1 || { cat /tmp/said; bad "apt install"; }
	dpkg -L bonekit-editor >/tmp/ours
	while read -r path; do [ -e "$path" ] || bad "$path was not installed"; done </tmp/ours
	lib=/usr/lib/bonekit-editor
	# Here nothing else has brought them yet.
	for name in $(dpkg-deb -f "$file" Depends | tr -d ',' | sed 's/([^)]*)//g'); do dpkg -s "$name" >/dev/null 2>&1 || bad "$name is missing"; done
	step "tools for the check"
	apt-get install -qy --no-install-recommends lintian desktop-file-utils file strace xvfb x11-utils xdotool imagemagick dbus-x11 libgtk-3-bin \
		xfwm4 xfce4-panel xfdesktop4 adwaita-icon-theme sway grim >/tmp/said 2>&1 || { tail -20 /tmp/said; bad "the tools"; }
	step "lintian"
	person "lintian --no-tag-display-limit $file" || true
	;;
*.tar.gz)
	step "tools for the check"
	dnf install -qy --setopt=install_weak_deps=False util-linux procps-ng diffutils findutils tar gzip desktop-file-utils file strace xorg-x11-server-Xvfb xprop xdotool ImageMagick dbus-x11 gtk3 \
		xfwm4 xfce4-panel xfdesktop adwaita-icon-theme sway grim mesa-vulkan-drivers mesa-dri-drivers libXcursor libXi libxkbcommon-x11 libX11-xcb >/tmp/said 2>&1 || { tail -20 /tmp/said; bad "the tools"; }
	step "install.sh and uninstall.sh, twice each"
	person "mkdir -p .local/share/applications .config Projects && echo mine | tee .local/share/applications/mine.desktop .config/mine Projects/mine >/dev/null
		tar -xzf $file -C /tmp"
	state() { (cd ~person && find . | sort && find . -type f -exec cat {} +); }
	state >/tmp/before
	folder="/tmp/$(basename "$file" .tar.gz)"
	lib=/home/person/.local/lib/bonekit-editor
	person "$folder/install.sh && $folder/install.sh" || bad "install.sh"
	person "$lib/uninstall.sh && $folder/uninstall.sh" || bad "uninstall.sh"
	state | cmp - /tmp/before || bad "uninstall.sh does not leave the home folder as it was"
	person "$folder/install.sh" || bad "install.sh"
	;;
esac

step "the programs start"
for name in bonekit-editor bonekit bonekit-ai; do person "$lib/$name --version" || bad "$name does not start"; done
# The login of a person has ~/.local/bin on Fedora, su has not.
export PATH="$PATH:/home/person/.local/bin"
person "PATH='$PATH' bonekit --version && PATH='$PATH' bonekit-editor --version" || bad "the commands are not on the path"
desktop-file-validate "$(find /usr/share/applications ~person/.local/share/applications -name bonekit-editor.desktop 2>/dev/null)" || bad "the entry"

# wait_for <what> <command>: up to a minute, because the painter without a graphics card is slow.
wait_for() {
	for _ in $(seq 60); do
		if person "$2" >/tmp/said 2>&1; then return; fi
		sleep 1
	done
	tail -n 15 /tmp/said /tmp/session-* 2>/dev/null
	bad "$1"
}
# The libraries that the editor itself asks for while it runs.
loaded() { cat /tmp/ld.* 2>/dev/null | sed -n 's|.*file=\([^ ]*\) .*dynamically loaded by [^ ]*bonekit-editor .*|\1|p' | sort -u; }
ends() {
	person "kill \$(pgrep -x bonekit-editor)"
	sleep 2
}

step "X11: a small desktop, and the editor from its entry"
cat >/tmp/x11.sh <<'END'
Xvfb :7 -screen 0 1600x1000x24 >/tmp/session-x 2>&1 &
export DISPLAY=:7 LD_DEBUG=
sleep 2
exec dbus-run-session -- sh -c 'xfwm4 --compositor=off & xfdesktop & sleep 1; xfce4-panel & echo $DBUS_SESSION_BUS_ADDRESS >/tmp/run/bus; wait' >/tmp/session-xfce 2>&1
END
person "sh /tmp/x11.sh" &
wait_for "the panel does not come" "DISPLAY=:7 xdotool search --onlyvisible --class xfce4-panel"
sleep 5
x="export DISPLAY=:7 DBUS_SESSION_BUS_ADDRESS=\$(cat /tmp/run/bus);"
person "$x LD_DEBUG=files LD_DEBUG_OUTPUT=/tmp/ld gtk-launch bonekit-editor" || bad "gtk-launch"
wait_for "no window on X11" "$x xdotool search --onlyvisible --class '^bonekit-editor\$'"
person "$x xprop -id \$(xdotool search --onlyvisible --class '^bonekit-editor\$' | head -1) WM_CLASS _NET_WM_NAME"
sleep 15
person "$x import -window root /tmp/run/x11.png" && cp /tmp/run/x11.png "/out/$system-x11.png"
person "$x xfce4-popup-applicationsmenu" ; sleep 3
# Down to Graphics.
case "$file" in *.deb) down="Down Down" ;; *) down="Down Down Down" ;; esac
person "$x xdotool key $down Right" ; sleep 2
person "$x import -window root /tmp/run/menu.png" && cp /tmp/run/menu.png "/out/$system-menu.png"
person "$x xdotool key Escape Escape"
ends

step "started through the link, it finds the two others"
person "$x PATH='$PATH' strace -f -qq -e trace=stat,statx,newfstatat -o /tmp/run/trace bonekit-editor" &
for name in bonekit bonekit-ai; do wait_for "it does not find $name" "grep '\"$lib/$name\".* = 0\$' /tmp/run/trace"; head -1 /tmp/said; done
ends
person "kill \$(pgrep -x Xvfb)"

step "Wayland: the editor from its entry"
cat >/tmp/run/sway <<'END'
output HEADLESS-1 resolution 1600x1000
bar swaybar_command true
END
person "WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 dbus-run-session -- sway -c /tmp/run/sway >/tmp/session-sway 2>&1" &
w="export SWAYSOCK=\$(ls /tmp/run/sway-ipc.*); export WAYLAND_DISPLAY=wayland-1;"
wait_for "sway does not come" "$w swaymsg -t get_outputs"
person "$w LD_DEBUG=files LD_DEBUG_OUTPUT=/tmp/ld gtk-launch bonekit-editor" || bad "gtk-launch"
wait_for "no window on Wayland that is called bonekit-editor" "$w swaymsg -t get_tree | grep '\"app_id\": \"bonekit-editor\"'"
cat /tmp/said
sleep 15
person "$w grim /tmp/run/wayland.png" && cp /tmp/run/wayland.png "/out/$system-wayland.png"
ends

step "the libraries that the editor loads"
loaded
[ -n "$(loaded)" ] || bad "it says nothing about its libraries"
if [ "$file" != "${file%.deb}" ]; then
	wanted=$(dpkg-deb -f "$file" Depends Recommends)
	for name in $(loaded); do
		path=$(ldconfig -p | sed -n "s|^\s*$name .*x86-64.* => ||p" | head -1)
		[ -n "$path" ] || { echo "$name: not here"; continue; }
		package=$(dpkg -S "$(realpath "$path")" | cut -d: -f1)
		echo "$name: $package"
		case "$wanted" in *"$package"*) ;; *) bad "the package does not ask for $package, with $name" ;; esac
	done
	step "apt purge"
	apt-get purge -qy bonekit-editor >/tmp/said 2>&1 || { cat /tmp/said; bad "apt purge"; }
	while read -r path; do [ -d "$path" ] || [ ! -e "$path" ] || bad "$path stays"; done </tmp/ours
	left=$(find / -xdev -name '*bonekit*' -not -path '/proc/*' -not -path '/tmp/*' -not -path '/home/person/.config/bonekit-editor*')
	[ -z "$left" ] || bad "it leaves $left"
else
	person "$lib/uninstall.sh"
	left=$(find / -xdev -name '*bonekit*' -not -path '/proc/*' -not -path '/tmp/*' -not -path '/home/person/.config/bonekit-editor*')
	[ -z "$left" ] || bad "it leaves $left"
fi
echo "LINUX INSTALL OK on $system"
