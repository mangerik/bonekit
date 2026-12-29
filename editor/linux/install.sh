#!/bin/sh
# Installs the editor for you alone, without sudo: the programs into ~/.local/lib/bonekit-editor, the commands into
# ~/.local/bin, the entry and its icons into the application menu. Started again, also from a newer download, it replaces
# what it installed before, file by file and the editor last: when that is broken off, there is still one that starts. It
# writes down every file and folder that it makes, and uninstall.sh removes only those.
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
	for name in bonekit bonekit-ai uninstall.sh *.txt; do echo "$lib/$name"; done
	(cd share && find . -type f | sort | sed "s|^\.|$data|")
	echo "$lib/bonekit-editor"
)
# Nothing of the person is written over.
echo "$files" | while read -r file; do
	if [ -e "$file" ] || [ -L "$file" ]; then
		grep -qxF "file $file" "$list" 2>/dev/null || stop "$file is there already, and it is not from this script."
	fi
done
before=
[ ! -f "$list" ] || before=$(cat "$list")

links=
for name in bonekit-editor bonekit; do
	if [ "$(readlink "$bin/$name")" = "$lib/$name" ] && echo "$before" | grep -qxF "link $bin/$name"; then
		links="$links $name"
	elif [ -e "$bin/$name" ] || [ -L "$bin/$name" ]; then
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
all=$(
	{
		echo "$before" | grep '^folder ' || true
		missing "$lib"
		[ -z "$links" ] || missing "$bin"
		echo "$files" | while read -r file; do missing "$(dirname "$file")"; done
	} | awk '!seen[$0]++'
	echo "$files" | sed 's/^/file /'
	for name in $links; do echo "link $bin/$name"; done
)
mkdir -p "$lib"
# With the files of the older one, so that also an installation that breaks off can be removed.
stale=$(echo "$before" | grep -vxF "$all" | grep '^file ' || true)
{
	echo "$all"
	[ -z "$stale" ] || echo "$stale"
} >"$list.new"
mv "$list.new" "$list"

# All of them beside their places first, where there may be no room for them.
new=.bonekit-new
drop() { echo "$files" | while read -r path; do rm -f "$path$new"; done; }
trap drop EXIT
echo "$all" | while read -r kind path; do
	case "$kind" in
	folder) mkdir -p "$path" ;;
	link) [ -L "$path" ] || ln -s "$lib/$(basename "$path")" "$path" ;;
	file)
		case "$path" in
		"$lib"/*) cp "$here/${path#"$lib"/}" "$path$new" ;;
		# With the whole path, because the menu does not know ~/.local/bin on every desktop.
		*.desktop) sed "s|^Exec=.*|Exec=\"$lib/bonekit-editor\"|" "$here/share${path#"$data"}" >"$path$new" ;;
		*) cp "$here/share${path#"$data"}" "$path$new" ;;
		esac
		;;
	esac
done
echo "$files" | while read -r path; do mv -f "$path$new" "$path"; done
if [ -n "$stale" ]; then
	echo "$stale" | sed 's/^file //' | while read -r path; do rm -f "$path"; done
	echo "$all" | grep '^folder ' | cut -d' ' -f2- | tac | while read -r path; do rmdir "$path" 2>/dev/null || true; done
	echo "$all" | while read -r kind path; do [ "$kind" = folder ] && [ ! -d "$path" ] || echo "$kind $path"; done >"$list.new"
	mv "$list.new" "$list"
fi
# So that a running desktop looks for new icons.
touch "$data/icons/hicolor"

echo "Bonekit Editor ${version#* } is installed. Open it from the application menu."
case ":$PATH:" in *":$bin:"*) ;; *) echo "In a terminal, start it with $lib/bonekit-editor, because $bin is not in your PATH." ;; esac
echo "To remove it: $lib/uninstall.sh"
