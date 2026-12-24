#!/bin/sh
# Packs the program bonekit for one system into dist/, after it was built with:
#   cargo build --release --locked -p bonekit-cli --target <target>
#   tools/pack-program.sh <target> <name of the system>
# NOTICES.txt goes along, with the licences of what is inside. When the editor for macOS is signed, see pack-editor.sh, the
# program is the very file that lies in it: Apple has looked at it there and knows it by itself.
cd "$(dirname "$0")/.." || exit 1
set -e
built="target/$1/release"
# Nobody's name in the archive.
if [ "$(uname)" = Darwin ]; then nobody='--uid 0 --gid 0 --uname root --gname root'; else nobody='--owner=0 --group=0'; fi
mkdir -p dist
if [ -n "$BONEKIT_SIGN_IDENTITY$BONEKIT_NOTARY_PROFILE$BONEKIT_SIGN_KEYCHAIN" ]; then
	case "$1" in *apple*)
		# Nobody shall take one from before for the signed one.
		rm -f "dist/bonekit-$2.tar.gz"
		[ -f "dist/bonekit-editor-$2.dmg" ] || { echo "tools/pack-editor.sh $1 $2 has to sign it first" >&2; exit 1; }
		built="editor/target/$1/release/Bonekit Editor.app/Contents/MacOS"
		codesign --verify --strict "$built/bonekit"
		[ "$BONEKIT_SIGN_IDENTITY" = - ] || codesign --verify --strict -R=notarized --check-notarization "$built/bonekit"
		;;
	esac
fi
case "$1" in
*windows*)
	rm -f "dist/bonekit-$2.zip"
	# GitHub's Windows has 7z and no zip.
	if command -v zip >/dev/null; then zip -qj "dist/bonekit-$2.zip" "$built/bonekit.exe" NOTICES.txt; else 7z a "dist/bonekit-$2.zip" "./$built/bonekit.exe" NOTICES.txt; fi
	;;
# Without what macOS keeps beside a file, which other systems would unpack as a second one.
*) COPYFILE_DISABLE=1 tar $nobody -czf "dist/bonekit-$2.tar.gz" -C "$built" bonekit -C "$PWD" NOTICES.txt ;;
esac
ls -l dist
