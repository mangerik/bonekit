#!/bin/sh
# Makes every file that a person fetches, on one Mac and without GitHub, into dist/. Publishes nothing. Needs Docker, and
# Rust from rustup with `rustup target add aarch64-apple-darwin x86_64-apple-darwin wasm32-unknown-unknown`.
#   tools/installers.sh                          all of them, one after the other
#   tools/installers.sh macos-arm64 windows-x64  only these: macos-arm64, macos-intel, windows-x64, linux-x64, addon, web-player
# For macOS it signs the programs too when the names of a certificate and an account are set, see tools/pack-editor.sh.
# .github/workflows/release.yml makes the same files under the same names, those for Windows with the compiler of Microsoft.
cd "$(dirname "$0")/.." || exit 1
set -e
. tools/paths.sh
jobs="${CARGO_BUILD_JOBS:-3}"
libraries="${CARGO_HOME:-$HOME/.cargo}"
# The programs would otherwise carry the name of the person who builds them, in the paths of their source files.
export RUSTFLAGS="--remap-path-prefix=$HOME=/home --remap-path-prefix=$PWD=/bonekit --remap-path-prefix=$libraries=/cargo"
export CARGO_BUILD_JOBS="$jobs" MACOSX_DEPLOYMENT_TARGET=11.0

mac() {
	# Nobody shall take one from before for the new one.
	rm -f "dist/bonekit-editor-$2.dmg" "dist/bonekit-$2.tar.gz"
	# The rust-objcopy of rustup does not find this library by itself, and then nothing is stripped.
	DYLD_FALLBACK_LIBRARY_PATH="$(rustc --print sysroot)/lib"
	export DYLD_FALLBACK_LIBRARY_PATH
	cargo build --release --locked -p bonekit-cli --target "$1"
	cargo build --release --locked --manifest-path editor/Cargo.toml --target "$1"
	cargo build --release --locked --manifest-path crates/ai/Cargo.toml --target-dir target/ai --target "$1"
	# The programs from Docker cannot hold one: they are built where none of these folders has its name.
	clean "target/$1/release/bonekit" "editor/target/$1/release/bonekit-editor" "target/ai/$1/release/bonekit-ai"
	# In this order: the program alone is the one that was signed with the editor.
	tools/pack-editor.sh "$1" "$2"
	tools/pack-program.sh "$1" "$2"
}

# What the editor puts into a web page. It is the same one for every system.
player() {
	[ -n "$BONEKIT_PLAYER" ] || tools/build-player.sh
	export BONEKIT_PLAYER="$PWD/target/player"
}

# docker <name of the system> <target of the editor> <target of the program alone>
docked() {
	docker image inspect bonekit-installers >/dev/null 2>&1 || docker build -t bonekit-installers - <tools/installers.Dockerfile
	docker run --rm --init --cpus "$jobs" -e CARGO_BUILD_JOBS="$jobs" -e BONEKIT_PLAYER=/bonekit/target/player -e http_proxy -e https_proxy -v "$PWD:/bonekit" -v bonekit-installers:/root/.cargo/registry -w /bonekit \
		bonekit-installers sh -ec '
			cargo build --release --locked -p bonekit-cli --target "$3"
			[ "$2" = "$3" ] || cargo build --release --locked -p bonekit-cli --target "$2"
			cargo build --release --locked --manifest-path editor/Cargo.toml --target "$2"
			cargo build --release --locked --manifest-path crates/ai/Cargo.toml --target-dir target/ai --target "$2"
			tools/pack-program.sh "$3" "$1"
			tools/pack-editor.sh "$2" "$1"' sh "$@"
}

[ $# -gt 0 ] || set -- macos-arm64 macos-intel windows-x64 linux-x64 addon web-player
mkdir -p dist
unset BONEKIT_PLAYER
for system; do
	case "$system" in macos-* | windows-* | linux-*) player ;; esac
	case "$system" in
	macos-arm64) mac aarch64-apple-darwin "$system" ;;
	macos-intel) mac x86_64-apple-darwin "$system" ;;
	windows-x64) docked "$system" x86_64-pc-windows-gnu x86_64-pc-windows-gnu ;;
	linux-x64) docked "$system" x86_64-unknown-linux-gnu x86_64-unknown-linux-musl ;;
	addon) tools/pack-addon.sh ;;
	web-player) tools/pack-player.sh ;;
	*) echo "$system is not known" && exit 1 ;;
	esac
done
cd dist
rm -f SHA256SUMS
shasum -a 256 -- * >../target/SHA256SUMS
mv ../target/SHA256SUMS .
cat SHA256SUMS
