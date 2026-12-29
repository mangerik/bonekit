#!/bin/sh
# Holds both files of the editor for Linux against their promise, with stand-ins for the programs, so that nothing is
# built: every program, licence and icon and the entry for the menu are in them, install.sh writes over nothing, and
# uninstall.sh leaves a home folder as it was. Runs on an Ubuntu or a Debian with desktop-file-utils, not as root.
# tests/linux-install.sh does it with the real files, on several systems and with a window.
cd "$(dirname "$0")/.." || exit 1
mkdir -p target
top=$(mktemp -d "$PWD/target/linux-package-XXXXXX") || exit 1
trap 'rm -rf "$top"' EXIT
bad() {
	echo "LINUX PACKAGE FAILED: $*"
	exit 1
}
T=x86_64-unknown-linux-gnu
mkdir -p "$top/tools" "$top/editor/target/$T/release" "$top/target/$T/release" "$top/target/ai/$T/release"
cp tools/pack-editor.sh "$top/tools/"
cp NOTICES.txt "$top/"
cp -R editor/Cargo.toml editor/fonts editor/linux "$top/editor/"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' editor/Cargo.toml | head -1)
printf '#!/bin/sh\n# bk_describe, as in the player\necho "bonekit-editor %s"\n' "$version" >"$top/editor/target/$T/release/bonekit-editor"
printf '#!/bin/sh\n' | tee "$top/target/$T/release/bonekit" >"$top/target/ai/$T/release/bonekit-ai"
chmod +x "$top/editor/target/$T/release/bonekit-editor" "$top/target/$T/release/bonekit" "$top/target/ai/$T/release/bonekit-ai"
"$top/tools/pack-editor.sh" $T test >"$top/said" 2>&1 || bad "it is not packed: $(cat "$top/said")"

programs="bonekit-editor bonekit bonekit-ai"
licences="NOTICES.txt OFL.txt LUCIDE.txt LOBE-ICONS.txt"
# holds <folder with share> <folder of the programs> <folder of the licences>
holds() {
	for name in $programs; do [ -x "$2/$name" ] || bad "$2/$name is missing"; done
	for name in $licences; do [ -s "$3/$name" ] || bad "$3/$name is missing"; done
	entry="$1/share/applications/bonekit-editor.desktop"
	said=$(desktop-file-validate "$entry" 2>&1) && [ -z "$said" ] || bad "the entry for the menu: $said"
	# The name that the window gives itself, see run_native in editor/src/main.rs. By it the dock finds the entry.
	grep -q 'run_native("bonekit-editor"' editor/src/main.rs && grep -qx "StartupWMClass=bonekit-editor" "$entry" || bad "the window and the entry have two names"
	grep -qx "Icon=bonekit-editor" "$entry" || bad "the entry has another icon"
	for size in 16 22 24 32 48 64 128 256 512; do
		icon="$1/share/icons/hicolor/${size}x$size/apps/bonekit-editor.png"
		file "$icon" | grep -q "PNG image data, $size x $size," || bad "$icon is missing or has another size"
	done
	cmp -s site/icon.svg "$1/share/icons/hicolor/scalable/apps/bonekit-editor.svg" || bad "the icon differs from site/icon.svg, run node tools/logo.mjs"
}

deb="$top/dist/bonekit-editor-test.deb"
dpkg-deb -x "$deb" "$top/deb" || bad "no package"
[ "$(cat "$top/deb/usr/lib/bonekit-editor/update.txt")" = bonekit-editor-test.deb ] || bad "the package does not say what it is"
holds "$top/deb/usr" "$top/deb/usr/lib/bonekit-editor" "$top/deb/usr/share/doc/bonekit-editor"
[ -s "$top/deb/usr/share/doc/bonekit-editor/copyright" ] || bad "the package has no copyright"
for name in bonekit-editor bonekit; do [ "$(readlink -f "$top/deb/usr/bin/$name")" = "$top/deb/usr/lib/bonekit-editor/$name" ] || bad "/usr/bin/$name leads elsewhere"; done
dpkg-deb -c "$deb" | awk '$2 != "root/root" { exit 1 }' || bad "somebody's name is in the package"
in_package=$(dpkg-deb -f "$deb" Version)
[ "$in_package" = "$(echo "$version" | sed 's/-/~/')" ] || bad "the package has the version $in_package"
case "$version" in *-*) dpkg --compare-versions "$in_package" lt "${version%%-*}" || bad "$in_package does not come before ${version%%-*}" ;; esac

mkdir "$top/new" "$top/home folder"
tar -xzf "$top/dist/bonekit-editor-test.tar.gz" -C "$top/new" || bad "no archive"
new="$top/new/bonekit-editor-test"
[ "$(ls "$top/new")" = bonekit-editor-test ] || bad "the archive is more than one folder"
holds "$new" "$new" "$new"
[ "$(cat "$new/update.txt")" = bonekit-editor-test.tar.gz ] || bad "the archive does not say what it is"
# A home folder with a space in its name, with files of the person beside ours, and a program of theirs called bonekit.
home="$top/home folder"
mkdir -p "$home/.local/share/applications" "$home/.local/share/icons/hicolor/48x48/apps" "$home/.local/bin" "$home/.config"
for mine in .local/share/applications/other.desktop .local/share/icons/hicolor/48x48/apps/other.png .local/bin/bonekit .config/other; do echo mine >"$home/$mine"; done
state() { (cd "$home" && find . | sort && find . -type f -exec cat {} +); }
as() { env -u XDG_DATA_HOME -u XDG_CONFIG_HOME HOME="$home" "$@" >"$top/said" 2>&1; }
before=$(state)
data="$home/.local/share"
lib="$home/.local/lib/bonekit-editor"
installed() {
	holds "$home/.local" "$lib" "$lib"
	grep -qxF "Exec=\"$lib/bonekit-editor\"" "$data/applications/bonekit-editor.desktop" || bad "the entry starts something else"
	[ "$(HOME="$home" "$home/.local/bin/bonekit-editor")" = "bonekit-editor $version" ] || bad "the command does not start"
	[ "$(cat "$home/.local/bin/bonekit")" = mine ] || bad "it wrote over the program of the person"
}
for time in first second; do
	as "$new/install.sh" || bad "install.sh, the $time time: $(cat "$top/said")"
	installed
done
# From a newer download, which no longer has one of the files.
mv "$new/share/icons/hicolor/22x22" "$top/away"
as "$new/install.sh" || bad "install.sh over an older one: $(cat "$top/said")"
[ ! -e "$data/icons/hicolor/22x22" ] || bad "a file of the older one stays"
[ -z "$(find "$home" -name '*bonekit-new')" ] || bad "it leaves half a file"
# One that breaks off in the middle, because a file cannot be written: the older editor still starts, and goes away whole.
printf '#!/bin/sh\necho "bonekit-editor 9.9.9"\n' >"$new/bonekit-editor"
chmod 000 "$new/share/icons/hicolor/64x64/apps/bonekit-editor.png"
if as "$new/install.sh"; then bad "it says that it installed a file that it cannot read"; fi
[ "$(HOME="$home" "$home/.local/bin/bonekit-editor")" = "bonekit-editor $version" ] || bad "one that breaks off leaves no editor"
[ -z "$(find "$home" -name '*bonekit-new')" ] || bad "one that breaks off leaves half a file"
# The one that was installed: the folder of the download may be gone.
rm -rf "$top/new"
for time in first second; do
	uninstall="$lib/uninstall.sh"
	[ -f "$uninstall" ] || uninstall=editor/linux/uninstall.sh
	as "$uninstall" || bad "uninstall.sh, the $time time: $(cat "$top/said")"
	[ "$(state)" = "$before" ] || bad "the home folder is another one after uninstall.sh"
done

# What it refuses, and then changes nothing.
tar -xzf "$top/dist/bonekit-editor-test.tar.gz" -C "$top"
new="$top/bonekit-editor-test"
refuses() {
	before=$(state)
	if as "$new/install.sh"; then bad "it installs with $1"; fi
	grep -q "^Nothing was installed: " "$top/said" || bad "with $1 it says: $(cat "$top/said")"
	[ "$(state)" = "$before" ] || bad "with $1 it changes the home folder"
}
echo mine >"$data/applications/bonekit-editor.desktop"
refuses "an entry of the person"
rm "$data/applications/bonekit-editor.desktop"
printf '#!/bin/sh\nexit 1\n' >"$new/bonekit-editor"
refuses "an editor that does not start"
echo "LINUX PACKAGE OK"
