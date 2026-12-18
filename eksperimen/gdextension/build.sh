#!/bin/sh
# Builds the library for macOS, Web and Android, exports the project for each, and prints what the library adds.
# Needs: rustup with stable (plus aarch64-linux-android) and NIGHTLY (plus rust-src and wasm32-unknown-emscripten),
# emcc 4.0.20 in PATH, ANDROID_NDK_HOME, and the Godot 4.7.2 export templates. See docs/gdextension.md.
# Never talks to a phone: the Android preset is not runnable, so Godot does not call adb either.
set -e
cd "$(dirname "$0")"
G="${GODOT:-/opt/homebrew/bin/godot}"
NIGHTLY="${NIGHTLY:-nightly-2026-12-18}"
OUT="${CARGO_TARGET_DIR:-rust/target}"
rm -rf lib hasil .godot
mkdir -p lib hasil/dengan/web hasil/tanpa/web .godot
touch hasil/.gdignore

echo "== libraries"
(
	cd rust
	cargo +stable build --release --locked
	CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$(echo "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin/aarch64-linux-android24-clang)" \
		cargo +stable build --release --locked --target aarch64-linux-android
	cargo "+$NIGHTLY" build --release --locked --features web -Zbuild-std=std,panic_abort --target wasm32-unknown-emscripten
)
cp "$OUT/release/libbukti.dylib" "$OUT/aarch64-linux-android/release/libbukti.so" \
	"$OUT/wasm32-unknown-emscripten/release/bukti.wasm" lib/

# Godot 4.7.2 crashes when it leaves an import during which it first met an extension, so the list is written before.
echo "res://bukti.gdextension" >.godot/extension_list.cfg
"$G" --headless --path . --import >hasil/import.log 2>&1

# The same project without the library, to compare sizes.
mkdir hasil/proyek
cp project.godot main.gd main.tscn hasil/proyek/
sed 's|extensions_support=true|extensions_support=false|' export_presets.cfg >hasil/proyek/export_presets.cfg
"$G" --headless --path hasil/proyek --import >>hasil/import.log 2>&1

here="$PWD"
for with in dengan tanpa; do
	project=.; [ $with = tanpa ] && project=hasil/proyek
	for target in macOS/bukti.zip Web/web/index.html Android/bukti.apk; do
		mode=release; [ "${target%%/*}" = Android ] && mode=debug      # a release APK needs a key of its own
		"$G" --headless --path $project --export-$mode "${target%%/*}" "$here/hasil/$with/${target#*/}" \
			>"hasil/$with-${target%%/*}.log" 2>&1 || { cat "hasil/$with-${target%%/*}.log"; exit 1; }
	done
	# What a browser downloads when the server compresses: everything except the pictures.
	echo "== $with: web, bytes as they are and gzipped"
	for f in hasil/$with/web/*.wasm hasil/$with/web/*.js hasil/$with/web/*.pck; do
		echo "$(wc -c <"$f") $(gzip -9 -c "$f" | wc -c) $(basename "$f")"
	done | awk '{ a += $1; b += $2; print } END { print a, b, "total" }'
	wc -c hasil/$with/bukti.zip hasil/$with/bukti.apk
done
