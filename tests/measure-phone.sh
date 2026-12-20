#!/bin/sh
# Builds the test app of tests/phone/ into target/phone/, and measures on an Android phone what the example characters cost.
#   tests/measure-phone.sh            builds the app and stops there
#   tests/measure-phone.sh 3          builds it, installs it on the phone, measures three times, and prints the numbers
# Needs the Android export template of this Godot version, and in Godot's settings a JDK and an Android SDK. The app is a
# release build, as a player gets it, so it has to be signed: name the key in GODOT_ANDROID_KEYSTORE_RELEASE_PATH, _USER
# and _PASSWORD. The debug key of Godot does. With ANDROID_NDK_HOME set, and rustup with the target
# aarch64-linux-android, the Rust function of experiments/gdextension goes in too.
# With more than one phone connected, name one in ANDROID_SERIAL. Nothing on the phone is touched but this one app, which
# stays installed. A measurement takes five minutes; let the phone lie still with the screen on.
cd "$(dirname "$0")/.." || exit 1
. tests/jobs.sh
G="${GODOT:-/opt/homebrew/bin/godot}"
APP=io.github.mangerik.bonekit.phonetest
OUT=target/phone
fail() { echo "PHONE FAILED: $1"; exit 1; }

rm -rf "$OUT" && mkdir -p "$OUT/app/demo" "$OUT/app/.godot" || fail "cannot write to $OUT"
cp tests/phone/* site/icon.svg "$OUT/app/" && cp -R godot/addons godot/characters "$OUT/app/" || fail "cannot copy the app"
cp godot/demo/background.scn godot/demo/frame_times.gd "$OUT/app/demo/" || fail "cannot copy the landscape"
if [ -n "$ANDROID_NDK_HOME" ]; then
	proof=experiments/gdextension
	CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$(echo "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin/aarch64-linux-android24-clang)" \
		cargo build --release --locked --manifest-path $proof/rust/Cargo.toml --target-dir target/phone-rust --target aarch64-linux-android || fail "cargo build"
	mkdir "$OUT/app/lib" && cp target/phone-rust/aarch64-linux-android/release/libbukti.so "$OUT/app/lib/" || fail "no library"
	grep -vE '^(macos|web)' $proof/bukti.gdextension >"$OUT/app/bukti.gdextension"
	# Godot 4.7.2 crashes when it first meets an extension during an import, see docs/gdextension.md.
	echo "res://bukti.gdextension" >"$OUT/app/.godot/extension_list.cfg"
fi
"$G" --headless --path "$OUT/app" --import >"$OUT/log" 2>&1
"$G" --headless --path "$OUT/app" --export-release Android "$PWD/$OUT/bonekit-phone-test.apk" >>"$OUT/log" 2>&1
[ -f "$OUT/bonekit-phone-test.apk" ] || { cat "$OUT/log"; fail "no export"; }
grep -E "SCRIPT ERROR|Parse Error" "$OUT/log" && fail "the app has errors"
echo "$OUT/bonekit-phone-test.apk: $(($(wc -c <"$OUT/bonekit-phone-test.apk") / 1000)) KB"
[ -n "$1" ] || exit 0

# Only for the main user: a Secure Folder or a work profile on the phone stays as it is.
adb install --user 0 -r "$OUT/bonekit-phone-test.apk" || fail "cannot install the app"
trap 'kill $READER 2>/dev/null' EXIT
for i in $(seq "$1"); do
	adb shell am force-stop --user 0 $APP
	adb shell am start --user 0 -n $APP/com.godot.game.GodotAppLauncher >/dev/null || fail "cannot start the app"
	pid='' left=20
	until [ -n "$pid" ] || [ $left = 0 ]; do sleep 1; left=$((left - 1)); pid=$(adb shell pidof $APP); done
	[ -n "$pid" ] || fail "the app does not run"
	# Only the lines of this app, and nothing else asked of the phone while it measures.
	adb logcat --pid="$pid" >"$OUT/log-$i" &
	READER=$!
	left=420
	until grep -q "BONEKIT MEASURED" "$OUT/log-$i" || [ $left = 0 ]; do sleep 1; left=$((left - 1)); done
	kill $READER; wait $READER 2>/dev/null
	echo "== run $i"
	sed -n 's/.*BONEKIT //p' "$OUT/log-$i" | tee -a "$OUT/result.txt"
	[ $left -gt 0 ] || fail "no result after seven minutes, see $OUT/log-$i"
done
