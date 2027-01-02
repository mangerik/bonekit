#!/bin/bash
# moves.sh: moves.py with the packed editor on Ubuntu, installed from the .deb and used with xdotool. WHAT says which, old-21 is old with that version.
set -eo pipefail
if [ "$1" != inside ]; then
	sudo apt-get update -q >/dev/null
	sudo apt-get install -qy xvfb imagemagick xdotool xfwm4 mesa-vulkan-drivers at-spi2-core dbus-x11 python3-gi python3-pil gir1.2-atspi-2.0 >/dev/null 2>&1
	sudo apt-get install -qy ./in/bonekit-editor-linux-x64.deb | tail -1
	[ -z "$EARLY" ] || sudo cp $EARLY/{bonekit-editor,bonekit,bonekit-ai} "$(dirname "$(readlink -f /usr/bin/bonekit-editor)")/"
	v=${WHAT#*-}; [ "$v" = "$WHAT" ] || { gh release download v0.1.0-alpha.$v -R "$GITHUB_REPOSITORY" -D old -p bonekit-linux-x64.tar.gz; tar -xzf old/*.tar.gz -C old; }
	Xvfb :7 -screen 0 1600x1000x24 >/dev/null 2>&1 &
	sleep 2; export DISPLAY=:7 HOME=$(mktemp -d) PATH=/usr/local/bin:/usr/bin:/bin; unset XDG_CONFIG_HOME
	for a in claude codex opencode agy; do command -v $a && { echo "an agent is here"; exit 1; }; done
	exec dbus-run-session -- "$0" inside
fi
xfwm4 --compositor=off >/dev/null 2>&1 & sleep 1
for w in IsEnabled ScreenReaderEnabled; do gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus --method org.freedesktop.DBus.Properties.Set org.a11y.Status $w '<true>' >/dev/null; done
/usr/bin/python3 smoke/moves.py "$(readlink -f /usr/bin/bonekit-editor)" "${WHAT%-*}" $(find old -name bonekit -type f 2>/dev/null)
