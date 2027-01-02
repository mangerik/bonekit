#!/bin/bash
# gallery.sh <what>: gallery.py on Linux with the packed editor, on a screen of its own and with an empty home folder.
set -eo pipefail
if [ "$2" != inside ]; then
	. smoke/config; rm -rf in; gh release download "${TAG:-$NEW}" --repo "$GITHUB_REPOSITORY" --dir in --pattern "*linux-x64.deb"; [ -z "$TAG" ] || gh release download "$TAG" --repo "$GITHUB_REPOSITORY" --dir in --pattern SHA256SUMS; grep 'editor-linux-x64.deb' "$([ -n "$TAG" ] && echo in || echo smoke)/SHA256SUMS" | (cd in && sha256sum -c)
	sudo apt-get update -q >/dev/null; sudo apt-get install -qy xvfb imagemagick xdotool xfwm4 xclip strace mesa-vulkan-drivers at-spi2-core dbus-x11 python3-gi python3-tomli gir1.2-atspi-2.0 >/dev/null 2>&1
	sudo apt-get install -qy ./in/bonekit-editor-linux-x64.deb | tail -1; [ -z "$EARLY" ] || sudo cp $EARLY/{bonekit-editor,bonekit,bonekit-ai} "$(dirname "$(readlink -f /usr/bin/bonekit-editor)")/"; Xvfb :7 -screen 0 1600x1000x24 >/dev/null 2>&1 &
	sleep 2; export DISPLAY=:7 HOME=$(mktemp -d); unset XDG_CONFIG_HOME XDG_DATA_HOME
	exec dbus-run-session -- "$0" "$1" inside
fi
xfwm4 --compositor=off >/dev/null 2>&1 & sleep 1
for k in IsEnabled ScreenReaderEnabled; do gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus --method org.freedesktop.DBus.Properties.Set org.a11y.Status $k '<true>' >/dev/null; done
export NODE=$(command -v node); export PATH=/usr/bin:/bin:/usr/sbin:/sbin PYTHONDONTWRITEBYTECODE=1; exec /usr/bin/python3 smoke/gallery.py "$(readlink -f /usr/bin/bonekit-editor)" "$1"
