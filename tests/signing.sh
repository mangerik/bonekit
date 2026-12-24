#!/bin/sh
# Holds the signing of the app for macOS in tools/pack-editor.sh against its promise: every program is signed, in the
# right order, and when any step fails there is no file in dist/. Everything that signs is a stand-in that only writes
# down what it was asked, so it touches no certificate, sends nothing to Apple, and also runs on Linux.
cd "$(dirname "$0")/.." || exit 1
mkdir -p target
top=$(mktemp -d "$PWD/target/signing-XXXXXX") || exit 1
trap 'rm -rf "$top"' EXIT
bad() {
	echo "SIGNING FAILED: $*"
	cat "$top/said"
	exit 1
}
T=aarch64-apple-darwin
mkdir -p "$top/home/.config/bonekit" "$top/tools" "$top/editor/icon" "$top/bin" "$top/editor/target/$T/release" "$top/target/$T/release" "$top/target/ai/$T/release"
cp tools/pack-editor.sh "$top/tools/"
cp editor/Cargo.toml "$top/editor/"
cp -r editor/fonts "$top/editor/"
touch "$top/editor/icon/icon.png" "$top/editor/target/$T/release/bonekit-editor" "$top/target/$T/release/bonekit" "$top/target/ai/$T/release/bonekit-ai"
cat >"$top/bin/any" <<'END'
#!/bin/sh
line="$(basename "$0") $*"
echo "$line" >>"$ASKED"
[ -z "$BREAK" ] || case "$line" in *"$BREAK"*) exit 1 ;; esac
case "$line" in
"security -i") sed 's/^/typed /' >>"$ASKED" ;;
security*) printf '  1) AB "Apple Distribution: Somebody (X)"\n  2) CD "Developer ID Application: Bonekit Test (Y)"\n' ;;
ditto*) cp -R "$1" "$2" ;;
"hdiutil create"*) for last; do :; done; echo image >"$last" ;;
"xcrun notarytool"*) echo "{\"id\": \"1\", \"status\": \"${APPLE:-Accepted}\"}" ;;
spctl*) printf 'accepted\nsource=%s\noverride=security disabled\n' "${SOURCE:-Notarized Developer ID}" ;;
esac
END
chmod +x "$top/bin/any"
for name in codesign ditto hdiutil iconutil security sips spctl xcrun; do ln -s any "$top/bin/$name"; done
# pack <identity> <profile> [<variable>=<value>]
image="$top/dist/bonekit-editor-test.dmg"
pack() {
	: >"$top/asked"
	mkdir -p "$top/dist"
	echo old >"$image"
	id="$1" profile="$2"
	shift 2
	env HOME="$top/home" BONEKIT_SIGN_KEYCHAIN= PATH="$top/bin:$PATH" ASKED="$top/asked" BONEKIT_SIGN_IDENTITY="$id" BONEKIT_NOTARY_PROFILE="$profile" "$@" "$top/tools/pack-editor.sh" $T test >"$top/said" 2>&1
}
signed() { grep -E '^(codesign --force|xcrun|spctl)' "$top/asked" | sed "s|$top/||; s|editor/target/$T/release/||g"; }
real="Developer ID Application: Bonekit Test (Y)"

pack "" "" || bad "without a certificate"
[ "$(cat "$image")" = image ] || bad "no file without a certificate"
[ "$(signed)" = "codesign --force --sign - Bonekit Editor.app/Contents/MacOS/bonekit
codesign --force --sign - Bonekit Editor.app/Contents/MacOS/bonekit-ai
codesign --force --sign - Bonekit Editor.app" ] || bad "without a certificate it does something else: $(signed)"

pack "$real" some-profile || bad "with a certificate"
[ "$(cat "$image")" = image ] || bad "no file with a certificate"
hard="codesign --force --options runtime --timestamp --sign $real"
[ "$(signed)" = "$hard Bonekit Editor.app/Contents/MacOS/bonekit
$hard Bonekit Editor.app/Contents/MacOS/bonekit-ai
$hard Bonekit Editor.app
$hard bonekit-editor-test.dmg
xcrun notarytool submit bonekit-editor-test.dmg --keychain-profile some-profile --wait --output-format json
xcrun stapler staple bonekit-editor-test.dmg
xcrun stapler validate bonekit-editor-test.dmg
spctl --assess -vv --type open --context context:primary-signature bonekit-editor-test.dmg
spctl --assess -vv --type execute Bonekit Editor.app" ] || bad "the steps are others: $(signed)"

# A keychain of its own: it is looked in, unlocked without the password in the words of a command, and used each time.
echo secret-word >"$top/home/.config/bonekit/signing-keychain.pass"
own="$top/a folder/own.keychain-db"
pack "$real" some-profile BONEKIT_SIGN_KEYCHAIN="$own" || bad "with a keychain of its own"
[ "$(cat "$image")" = image ] || bad "no file with a keychain of its own"
grep -q -x -F -- "security find-identity -v -p codesigning $own" "$top/asked" || bad "looks for the certificate elsewhere"
[ "$(grep secret-word "$top/asked")" = "typed unlock-keychain -p secret-word \"$own\"" ] || bad "the password is in a command, or never used"
! grep -q secret-word "$top/said" || bad "it says the password"
[ "$(grep -c -F -- "--timestamp --keychain $own --sign $real" "$top/asked")" = 4 ] || bad "signs without the keychain of its own"

# refuses <identity> <profile> [<variable>=<value>]
refuses() {
	if pack "$@"; then bad "it goes on with: $*"; fi
	[ ! -e "$image" ] || bad "a file is left with: $*"
}
for step in "MacOS/bonekit" "MacOS/bonekit-ai" "Bonekit Editor.app" "--verify" "hdiutil create" "$real editor/target/$T/release/bonekit-editor-test.dmg" "notarytool" "stapler staple" "stapler validate" "--type open" "--type execute"; do
	refuses "$real" some-profile BREAK="$step"
	grep -q -F -- "$step" "$top/asked" || bad "never came to: $step"
done
refuses "$real" some-profile APPLE=Invalid
refuses "$real" some-profile SOURCE="Developer ID"
refuses "" some-profile
refuses "-" some-profile
refuses "$real" ""
refuses "" "" BONEKIT_SIGN_KEYCHAIN="$own"
refuses "$real" some-profile BONEKIT_SIGN_KEYCHAIN="$own" BREAK="security -i"
! grep -q "^codesign" "$top/asked" || bad "signed with a locked keychain"
for other in "Apple Distribution: Somebody (X)" AB "Nobody"; do
	refuses "$other" some-profile
	grep -q "^security" "$top/asked" || bad "never looked for: $other"
	! grep -q "^codesign" "$top/asked" || bad "signed with $other"
done
echo "SIGNING OK"
