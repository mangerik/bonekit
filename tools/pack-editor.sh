#!/bin/sh
# Packs the editor for one system into dist/, after it was built with:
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
	cp editor/fonts/*.txt "$program.exe" "$built/"
	(cd "$built" && 7z a "$OLDPWD/dist/bonekit-editor-$2.zip" bonekit-editor.exe bonekit.exe OFL.txt LUCIDE.txt LOBE-ICONS.txt)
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
	ditto -c -k --keepParent "$built/Bonekit Editor.app" "dist/bonekit-editor-$2.zip"
	;;
*)
	cp editor/fonts/*.txt "$program" "$built/"
	tar -czf "dist/bonekit-editor-$2.tar.gz" -C "$built" bonekit-editor bonekit OFL.txt LUCIDE.txt LOBE-ICONS.txt
	;;
esac
ls -l dist
