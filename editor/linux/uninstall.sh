#!/bin/sh
# Removes what install.sh has installed for you, by the list that it wrote, and nothing else.
lib="$HOME/.local/lib/bonekit-editor"
list="$lib/installed.txt"
if [ ! -f "$list" ]; then
	echo "Nothing to remove: install.sh has not installed Bonekit Editor for you."
	exit 0
fi
all=$(cat "$list")
echo "$all" | while read -r kind path; do
	case "$kind" in
	file) rm -f "$path" ;;
	# Unless something else stands in its place by now.
	link) [ "$(readlink "$path")" != "$lib/$(basename "$path")" ] || rm -f "$path" ;;
	esac
done
rm -f "$list"
# The inner ones first. One in which something else lies stays.
echo "$all" | sed -n 's/^folder //p' | tac | while read -r path; do rmdir "$path" 2>/dev/null; done

echo "Bonekit Editor is removed. Your characters stay where you saved them."
case "$XDG_CONFIG_HOME" in "") config="$HOME/.config" ;; *) config="$XDG_CONFIG_HOME" ;; esac
case "$XDG_DATA_HOME" in "") data="$HOME/.local/share" ;; *) data="$XDG_DATA_HOME" ;; esac
for kept in "$config/bonekit-editor" "$config/bonekit-ai" "$data/bonekit-ai"; do
	[ ! -d "$kept" ] || echo "Your settings stay too. Delete this folder if you do not want them any more: $kept"
done
exit 0
