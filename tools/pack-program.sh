#!/bin/sh
# Packs the program bonekit for one system into dist/, after it was built with:
#   cargo build --release --locked -p bonekit-cli --target <target>
#   tools/pack-program.sh <target> <name of the system>
cd "$(dirname "$0")/.." || exit 1
set -e
built="target/$1/release"
# Nobody's name in the archive.
if [ "$(uname)" = Darwin ]; then nobody='--uid 0 --gid 0 --uname root --gname root'; else nobody='--owner=0 --group=0'; fi
mkdir -p dist
case "$1" in
*windows*)
	rm -f "dist/bonekit-$2.zip"
	# GitHub's Windows has 7z and no zip.
	if command -v zip >/dev/null; then zip -qj "dist/bonekit-$2.zip" "$built/bonekit.exe"; else 7z a "dist/bonekit-$2.zip" "./$built/bonekit.exe"; fi
	;;
# Without what macOS keeps beside a file, which other systems would unpack as a second one.
*) COPYFILE_DISABLE=1 tar $nobody -czf "dist/bonekit-$2.tar.gz" -C "$built" bonekit ;;
esac
ls -l dist
