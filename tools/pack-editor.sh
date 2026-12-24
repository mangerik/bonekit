#!/bin/sh
# Packs the editor for one system into dist/, as the file that a person fetches: a disk image for macOS, an installer for
# Windows, an archive for Linux. tools/installers.sh makes all of them on one Mac. After it was built with:
#   cargo build --release --locked --manifest-path editor/Cargo.toml --target <target>
#   cargo build --release --locked -p bonekit-cli --target <target>
#   tools/pack-editor.sh <target> <name of the system>
# The program bonekit lies beside the editor, which gives its tools to an agent in the chat. The licences of the letters
# and the icons go along, as they ask for.
cd "$(dirname "$0")/.." || exit 1
set -e
built="editor/target/$1/release"
program="target/$1/release/bonekit"
mkdir -p dist
case "$1" in
*windows*)
	# Needs makensis, of NSIS 3.
	version=$(sed -n 's/^version = "\(.*\)"/\1/p' editor/Cargo.toml | head -1)
	cp editor/fonts/*.txt editor/icon/icon.ico "$program.exe" tools/pack-editor.nsi "$built/"
	(cd "$built" && makensis -V2 -DVERSION="$version" -DNUMBERS="${version%%-*}.0" -DOUT="bonekit-editor-$2-setup.exe" pack-editor.nsi)
	mv "$built/bonekit-editor-$2-setup.exe" dist/
	;;
*apple*)
	version=$(sed -n 's/^version = "\(.*\)"/\1/p' editor/Cargo.toml | head -1)
	app="$built/Bonekit Editor.app/Contents"
	rm -rf "$built/Bonekit Editor.app" "$built/icon.iconset"
	mkdir -p "$app/MacOS" "$app/Resources" "$built/icon.iconset"
	cp "$built/bonekit-editor" "$program" "$app/MacOS/"
	cp editor/fonts/*.txt "$app/Resources/"
	# Without 16 and 32: macOS scales the larger ones down itself, and lays small ones of ours on a grey tile.
	for size in 128 256; do
		sips -z $size $size editor/icon/icon.png --out "$built/icon.iconset/icon_${size}x$size.png" >/dev/null
		double=$((size * 2))
		sips -z $double $double editor/icon/icon.png --out "$built/icon.iconset/icon_${size}x$size@2x.png" >/dev/null
	done
	iconutil -c icns -o "$app/Resources/icon.icns" "$built/icon.iconset"
	cat >"$app/Info.plist" <<END
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleExecutable</key><string>bonekit-editor</string>
	<key>CFBundleIconFile</key><string>icon</string>
	<key>CFBundleIdentifier</key><string>io.github.mangerik.bonekit-editor</string>
	<key>CFBundleName</key><string>Bonekit Editor</string>
	<key>CFBundlePackageType</key><string>APPL</string>
	<key>CFBundleShortVersionString</key><string>${version%%-*}</string>
	<key>CFBundleVersion</key><string>${version%%-*}</string>
	<key>LSMinimumSystemVersion</key><string>11.0</string>
	<key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
END
	# Without a certificate. This only seals the folder, or macOS calls it damaged.
	codesign --force --sign - "$app/MacOS/bonekit"
	codesign --force --sign - "$built/Bonekit Editor.app"
	# The usual window: the app, and beside it the folder where it is dragged to.
	rm -rf "$built/dmg"
	mkdir "$built/dmg"
	ditto "$built/Bonekit Editor.app" "$built/dmg/Bonekit Editor.app"
	ln -s /Applications "$built/dmg/Applications"
	hdiutil create -quiet -ov -volname "Bonekit Editor" -srcfolder "$built/dmg" -fs HFS+ -format UDZO "dist/bonekit-editor-$2.dmg"
	rm -rf "$built/dmg"
	;;
*)
	cp editor/fonts/*.txt "$program" "$built/"
	tar -czf "dist/bonekit-editor-$2.tar.gz" -C "$built" bonekit-editor bonekit OFL.txt LUCIDE.txt LOBE-ICONS.txt
	;;
esac
ls -l dist
