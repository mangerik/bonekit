#!/bin/sh
# Packs the editor for one system into dist/, as the file that a person fetches: a disk image for macOS, an installer for
# Windows, a package and an archive for Linux. tools/installers.sh makes all of them on one Mac. After it was built with:
#   tools/build-player.sh
#   BONEKIT_PLAYER="$PWD/target/player" cargo build --release --locked --manifest-path editor/Cargo.toml --target <target>
#   cargo build --release --locked -p bonekit-cli --target <target>
#   cargo build --release --locked --manifest-path crates/ai/Cargo.toml --target-dir target/ai --target <target>
#   tools/pack-editor.sh <target> <name of the system>
# The program bonekit lies beside the editor, which gives its tools to an agent in the chat, and so does bonekit-ai, which
# alone speaks with the gateway of Bonekit AI. The licences of the letters, the icons and the
# libraries go along, as they ask for. update.txt says from which of these files a copy came: only such a one replaces
# itself with a newer version, see crates/ai/src/update.rs.
# For macOS it can sign the app and have it looked at by Apple:
#   BONEKIT_SIGN_IDENTITY   the name of a certificate "Developer ID Application: ...". "-" signs without one, to try it
#   BONEKIT_NOTARY_PROFILE  the name under which `xcrun notarytool store-credentials` has kept the account
#   BONEKIT_SIGN_KEYCHAIN   the file of a keychain of its own with that certificate, when it is not in the usual one
# Then there is a file in dist/ only if every step has worked.
cd "$(dirname "$0")/.." || exit 1
set -e
built="editor/target/$1/release"
program="target/$1/release/bonekit"
service="target/ai/$1/release/bonekit-ai"
mkdir -p dist
# Without it the editor starts and works, and only says that it cannot put anything into a web page.
editor="$built/bonekit-editor"
case "$1" in *windows*) editor="$editor.exe" ;; esac
LC_ALL=C grep -qa "bk_describe" "$editor" || { echo "$editor was built without the player, see BONEKIT_PLAYER above" >&2; exit 1; }
case "$1" in
*windows*)
	# Needs makensis, of NSIS 3.
	version=$(sed -n 's/^version = "\(.*\)"/\1/p' editor/Cargo.toml | head -1)
	cp NOTICES.txt editor/fonts/*.txt editor/icon/icon.ico "$program.exe" "$service.exe" tools/pack-editor.nsi "$built/"
	echo "bonekit-editor-$2-setup.exe" >"$built/update.txt"
	(cd "$built" && makensis -V2 -DVERSION="$version" -DNUMBERS="${version%%-*}.0" -DOUT="bonekit-editor-$2-setup.exe" pack-editor.nsi)
	mv "$built/bonekit-editor-$2-setup.exe" dist/
	;;
*apple*)
	identity="${BONEKIT_SIGN_IDENTITY:-}"
	profile="${BONEKIT_NOTARY_PROFILE:-}"
	keychain="${BONEKIT_SIGN_KEYCHAIN:-}"
	password="$HOME/.config/bonekit/signing-keychain.pass"
	image="bonekit-editor-$2.dmg"
	fail() {
		echo "$*" >&2
		exit 1
	}
	if [ -n "$identity$profile$keychain" ]; then
		# Nobody shall take one from before for the signed one.
		rm -f "dist/$image"
		case "$identity" in
		"") fail "BONEKIT_SIGN_IDENTITY is missing: Apple looks only at what is signed" ;;
		-) [ -z "$profile" ] || fail "Apple looks only at what is signed with a certificate" ;;
		*)
			[ -n "$profile" ] || fail "BONEKIT_SIGN_IDENTITY needs BONEKIT_NOTARY_PROFILE: macOS refuses what Apple has not looked at"
			# Any other certificate would show its name to everybody, and macOS would still refuse the app.
			security find-identity -v -p codesigning ${keychain:+"$keychain"} | grep -F -- "$identity" | grep -q '"Developer ID Application: ' ||
				fail "no certificate \"Developer ID Application\" is called $identity here"
			# It is locked after each start of the Mac, and codesign would ask in a window. As a line that is read, the
			# password is not in the list of processes.
			if [ -n "$keychain" ] && [ -f "$password" ]; then
				printf 'unlock-keychain -p %s "%s"\n' "$(cat "$password")" "$keychain" | security -i >/dev/null ||
					fail "the keychain $keychain cannot be unlocked"
			fi
			;;
		esac
	fi
	version=$(sed -n 's/^version = "\(.*\)"/\1/p' editor/Cargo.toml | head -1)
	app="$built/Bonekit Editor.app/Contents"
	rm -rf "$built/Bonekit Editor.app" "$built/icon.iconset"
	mkdir -p "$app/MacOS" "$app/Resources" "$built/icon.iconset"
	cp "$built/bonekit-editor" "$program" "$service" "$app/MacOS/"
	cp NOTICES.txt editor/fonts/*.txt "$app/Resources/"
	echo "$image" >"$app/Resources/update.txt"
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
	# Without a certificate this only seals the folder, or macOS calls it damaged. With one, every program gets the hardened
	# runtime without any exception: none of ours makes code while it runs or loads that of others, and what they start,
	# such as an agent, has a signature of its own.
	sign() {
		case "$identity" in
		"") codesign --force --sign - "$1" ;;
		-) codesign --force --options runtime --timestamp=none --sign - "$1" ;;
		*) codesign --force --options runtime --timestamp ${keychain:+--keychain "$keychain"} --sign "$identity" "$1" ;;
		esac
	}
	sign "$app/MacOS/bonekit"
	sign "$app/MacOS/bonekit-ai"
	# The editor is the program of the app, and is signed with it.
	sign "$built/Bonekit Editor.app"
	codesign --verify --deep --strict "$built/Bonekit Editor.app"
	notarize() {
		# It ends well also when Apple has refused the file.
		said=$(xcrun notarytool submit "$1" --keychain-profile "$profile" --wait --output-format json)
		case "$(echo "$said" | tr -d ' \n')" in
		*'"status":"Accepted"'*) ;;
		*) fail "Apple has not accepted it. The reasons: xcrun notarytool log <id> --keychain-profile $profile. It said: $said" ;;
		esac
	}
	if [ -n "$profile" ]; then
		# The app carries a ticket of its own, not only the image: an editor that updates itself copies the app out of the
		# image, and macOS asks nobody else for the ticket then.
		ditto -c -k --keepParent "$built/Bonekit Editor.app" "$built/app.zip"
		notarize "$built/app.zip"
		rm "$built/app.zip"
		xcrun stapler staple "$built/Bonekit Editor.app"
	fi
	# The usual window: the app, and beside it the folder where it is dragged to.
	rm -rf "$built/dmg"
	mkdir "$built/dmg"
	ditto "$built/Bonekit Editor.app" "$built/dmg/Bonekit Editor.app"
	ln -s /Applications "$built/dmg/Applications"
	hdiutil create -quiet -ov -volname "Bonekit Editor" -srcfolder "$built/dmg" -fs HFS+ -format UDZO "$built/$image"
	rm -rf "$built/dmg"
	[ -z "$identity" ] || sign "$built/$image"
	if [ -n "$profile" ]; then
		notarize "$built/$image"
		xcrun stapler staple "$built/$image"
		xcrun stapler validate "$built/$image"
		# What a Mac says that has fetched it. Also where the check is switched off, and everything is "accepted".
		notarized() {
			said=$(spctl --assess -vv "$@" 2>&1) || fail "macOS refuses it: $said"
			case "$said" in *"source=Notarized Developer ID"*) ;; *) fail "macOS does not know it as notarized: $said" ;; esac
		}
		notarized --type open --context context:primary-signature "$built/$image"
		notarized --type execute "$built/Bonekit Editor.app"
	fi
	mv "$built/$image" dist/
	;;
*)
	# On an Ubuntu or a Debian, for dpkg-deb. editor/linux/ holds what both files bring beside the programs.
	name="bonekit-editor-$2"
	version=$(sed -n 's/^version = "\(.*\)"/\1/p' editor/Cargo.toml | head -1)
	rm -rf "$built/$name" "$built/deb"
	mkdir -p "$built/$name" "$built/deb/DEBIAN" "$built/deb/usr/bin" "$built/deb/usr/lib/bonekit-editor" "$built/deb/usr/share/doc/bonekit-editor"
	cp -R editor/linux/share editor/linux/install.sh editor/linux/uninstall.sh NOTICES.txt editor/fonts/*.txt "$built/bonekit-editor" "$program" "$service" "$built/$name/"
	echo "$name.tar.gz" >"$built/$name/update.txt"
	chmod -R u=rwX,go=rX "$built/$name"
	# Nobody's name in the archive.
	tar --owner=0 --group=0 -czf "dist/$name.tar.gz" -C "$built" "$name"

	# The three programs find each other because they lie in one folder: the system names the file behind the link.
	cp "$built/bonekit-editor" "$program" "$service" "$built/deb/usr/lib/bonekit-editor/"
	echo "$name.deb" >"$built/deb/usr/lib/bonekit-editor/update.txt"
	ln -s ../lib/bonekit-editor/bonekit-editor ../lib/bonekit-editor/bonekit "$built/deb/usr/bin/"
	cp -R editor/linux/share "$built/deb/usr/"
	cp editor/linux/copyright NOTICES.txt editor/fonts/*.txt "$built/deb/usr/share/doc/bonekit-editor/"
	# The version with "~", because 0.1.0~alpha.3 comes before 0.1.0 for Debian, and 0.1.0-alpha.3 after it.
	{
		sed "s/^Version:.*/Version: $(echo "$version" | sed 's/-/~/')/" editor/linux/control
		echo "Installed-Size: $(du -sk "$built/deb/usr" | cut -f1)"
	} >"$built/deb/DEBIAN/control"
	chmod -R u=rwX,go=rX "$built/deb"
	dpkg-deb --root-owner-group -Zxz --build "$built/deb" "dist/$name.deb"
	;;
esac
ls -l dist
