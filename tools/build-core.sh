#!/bin/sh
# Builds the Rust core for Godot, crates/godot, into godot/addons/bonekit/core/. The addon uses it where it finds it, see
# docs/gdextension.md. A game takes the folder addons/bonekit/ with it. Nothing of it belongs in git.
#   tools/build-core.sh                          for this computer
#   tools/build-core.sh macos android-arm64      for these, one after the other; what is there already stays
#   OUT=<folder> tools/build-core.sh             somewhere else
# Targets: macos (both kinds of processor, or one if Rust knows only one), linux-x86_64, linux-arm64, windows-x86_64,
# android-arm64. For another system than its own, Rust needs its part: rustup target add <triple>. Android needs the NDK
# in ANDROID_NDK_HOME; Windows needs MinGW if it is not built on Windows.
cd "$(dirname "$0")/.." || exit 1
. tests/jobs.sh
CARGO="${CARGO:-cargo}"
OUT="${OUT:-godot/addons/bonekit/core}"
BUILT="${CARGO_TARGET_DIR:-target/godot}"
fail() { echo "CORE FAILED: $1"; exit 1; }
build() {
	$CARGO build --release --locked --manifest-path crates/godot/Cargo.toml --target-dir "$BUILT" --target "$1" || return 1
}
take() { cp "$BUILT/$1/release/$2" "$OUT/$3" || fail "no library for $1"; }

mkdir -p "$OUT" || fail "cannot write to $OUT"
if [ $# = 0 ]; then
	case "$(uname -s) $(uname -m)" in
	Darwin*) set -- macos ;;
	Linux*aarch64 | Linux*arm64) set -- linux-arm64 ;;
	Linux*) set -- linux-x86_64 ;;
	MINGW* | MSYS*) set -- windows-x86_64 ;;
	*) fail "name a target, see the start of this script" ;;
	esac
fi
for target in "$@"; do
	case "$target" in
	macos)
		# As old as Godot 4.7 itself runs on.
		export MACOSX_DEPLOYMENT_TARGET=11.0
		set --
		for triple in aarch64-apple-darwin x86_64-apple-darwin; do
			[ -d "$("${RUSTC:-rustc}" --print sysroot)/lib/rustlib/$triple/lib" ] || { echo "Rust has no part for $triple, so the library goes without it"; continue; }
			build $triple || fail "$triple"
			set -- "$@" "$BUILT/$triple/release/libbonekit_godot.dylib"
		done
		[ $# = 0 ] && fail "macos"
		lipo -create "$@" -output "$OUT/libbonekit.macos.dylib" && codesign --force --sign - "$OUT/libbonekit.macos.dylib" || fail "cannot join the two"
		;;
	linux-x86_64) build x86_64-unknown-linux-gnu || fail "$target"; take x86_64-unknown-linux-gnu libbonekit_godot.so libbonekit.linux-x86_64.so ;;
	linux-arm64) build aarch64-unknown-linux-gnu || fail "$target"; take aarch64-unknown-linux-gnu libbonekit_godot.so libbonekit.linux-arm64.so ;;
	windows-x86_64)
		triple=x86_64-pc-windows-gnu
		case "$(uname -s)" in MINGW* | MSYS*) triple=x86_64-pc-windows-msvc RUSTFLAGS="-C target-feature=+crt-static"; export RUSTFLAGS ;; esac
		build $triple || fail "$target"; take $triple bonekit_godot.dll bonekit.windows-x86_64.dll
		;;
	android-arm64)
		[ -d "$ANDROID_NDK_HOME" ] || fail "ANDROID_NDK_HOME does not name the Android NDK"
		CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$(echo "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin/aarch64-linux-android24-clang)"
		export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER
		build aarch64-linux-android || fail "$target"; take aarch64-linux-android libbonekit_godot.so libbonekit.android-arm64.so
		;;
	*) fail "there is no target $target" ;;
	esac
done

# Godot complains about every platform that is named here without its library, so only those that are there are named.
{
	printf '[configuration]\nentry_symbol = "gdext_rust_init"\ncompatibility_minimum = 4.7\n\n[libraries]\n'
	while read -r key file; do
		[ -f "$OUT/$file" ] && echo "$key = \"$file\""
	done <<-END
		macos libbonekit.macos.dylib
		linux.x86_64 libbonekit.linux-x86_64.so
		linux.arm64 libbonekit.linux-arm64.so
		windows.x86_64 bonekit.windows-x86_64.dll
		android.arm64 libbonekit.android-arm64.so
	END
} >"$OUT/bonekit.gdextension"
for file in "$OUT"/*bonekit.*.*; do echo "$file: $(($(wc -c <"$file") / 1000)) KB"; done
