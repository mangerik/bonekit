#!/bin/sh
# Installs the editor for you alone, without sudo: the programs into ~/.local/lib/bonekit-editor, the commands into
# ~/.local/bin, the entry and its icons into the application menu. Started again, also from a newer download, it replaces
# what it installed before. It writes down every file and folder that it makes, and uninstall.sh removes only those.
set -e
here=$(cd "$(dirname "$0")" && pwd)
lib="$HOME/.local/lib/bonekit-editor"
bin="$HOME/.local/bin"
list="$lib/installed.txt"
# The rule of the desktops: a path that is not whole does not count.
case "$XDG_DATA_HOME" in /*) data="$XDG_DATA_HOME" ;; *) data="$HOME/.local/share" ;; esac
stop() {
	echo "Nothing was installed: $*" >&2
	exit 1
}

[ "$(id -u)" != 0 ] || stop "start this without sudo. It installs Bonekit Editor for you alone."
case "$lib" in *[\"\`\$\\%\|\&]*) stop "the path $HOME has a character that an entry in the application menu cannot hold." ;; esac
version=$("$here/bonekit-editor" --version) ||
	stop "the editor does not start on this computer. It needs a 64-bit Intel or AMD processor and glibc 2.35 or newer."

files=$(
	cd "$here"
	for name in bonekit-editor bonekit bonekit-ai uninstall.sh *.txt; do echo "$lib/$name"; done
	cd share
	find . -type f | sort | sed "s|^\.|$data|"
)
# Nothing of the person is written over.
echo "$files" | while read -r file; do
	if [ -e "$file" ] || [ -L "$file" ]; then
		grep -qxF "file $file" "$list" 2>/dev/null || stop "$file is there already, and it is not from this script."
	fi
done
[ ! -f "$list" ] || sh "$lib/uninstall.sh" >/dev/null

links=
for name in bonekit-editor bonekit; do
	if [ -e "$bin/$name" ] || [ -L "$bin/$name" ]; then
		echo "$bin/$name is there already and stays as it is. The one that belongs to the editor is $lib/$name."
	else
		links="$links $name"
	fi
done
missing() {
	if [ ! -d "$1" ]; then
		missing "$(dirname "$1")"
		echo "folder $1"
	fi
}
# First of all, so that also an installation that breaks off can be removed.
all=$(
	{
		missing "$lib"
		[ -z "$links" ] || missing "$bin"
		echo "$files" | while read -r file; do missing "$(dirname "$file")"; done
	} | awk '!seen[$0]++'
	echo "$files" | sed 's/^/file /'
	for name in $links; do echo "link $bin/$name"; done
)
mkdir -p "$lib"
echo "$all" >"$list"
cp "$here/uninstall.sh" "$lib/"

echo "$all" | while read -r kind path; do
	case "$kind" in
	folder) mkdir -p "$path" ;;
	link) ln -s "$lib/$(basename "$path")" "$path" ;;
	file)
		case "$path" in
		"$lib"/*) cp "$here/${path#"$lib"/}" "$path" ;;
		# With the whole path, because the menu does not know ~/.local/bin on every desktop.
		*.desktop) sed "s|^Exec=.*|Exec=\"$lib/bonekit-editor\"|" "$here/share${path#"$data"}" >"$path" ;;
		*) cp "$here/share${path#"$data"}" "$path" ;;
		esac
		;;
	esac
done
# So that a running desktop looks for new icons.
touch "$data/icons/hicolor"

echo "Bonekit Editor ${version#* } is installed. Open it from the application menu."
case ":$PATH:" in *":$bin:"*) ;; *) echo "In a terminal, start it with $lib/bonekit-editor, because $bin is not in your PATH." ;; esac
echo "To remove it: $lib/uninstall.sh"
