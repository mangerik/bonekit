#!/bin/sh
# Holds tools/installers.sh against its promise: no program for macOS that it packs holds a path of the computer that built
# it, wherever cargo keeps the libraries, and when one does there is no file. The real rustc builds small programs from a
# source in the folder of cargo; cargo itself and the packing are stand-ins. It also runs on Linux.
cd "$(dirname "$0")/.." || exit 1
mkdir -p target
top=$(mktemp -d "$PWD/target/installers-XXXXXX") || exit 1
trap 'rm -rf "$top"' EXIT
bad() {
	echo "INSTALLERS FAILED: $*"
	cat "$top/said"
	exit 1
}
mkdir -p "$top/repo/tools" "$top/bin" "$top/home/.cargo" "$top/elsewhere"
cp tools/installers.sh "$top/repo/tools/"
for folder in home/.cargo elsewhere; do echo 'fn main() { assert!(std::env::args().count() > 9); }' >"$top/$folder/main.rs"; done
cat >"$top/bin/cargo" <<'END'
#!/bin/sh
case "$*" in
*editor/Cargo.toml*) out=editor/target name=bonekit-editor ;;
*crates/ai*) out=target/ai name=bonekit-ai ;;
*) out=target name=bonekit ;;
esac
for target; do :; done
mkdir -p "$out/$target/release"
[ "$name" != "$LEAKS" ] || RUSTFLAGS=
# Without its symbols, as the real ones.
exec rustc $RUSTFLAGS -C strip=symbols -o "$out/$target/release/$name" "${CARGO_HOME:-$HOME/.cargo}/main.rs"
END
printf '#!/bin/sh\necho new >"dist/bonekit-editor-$2.dmg"\n' >"$top/repo/tools/pack-editor.sh"
printf '#!/bin/sh\necho new >"dist/bonekit-$2.tar.gz"\n' >"$top/repo/tools/pack-program.sh"
chmod +x "$top/bin/cargo" "$top/repo/tools/"*
# Found before the home folder is another one.
RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
export RUSTUP_HOME
# build [<variable>=<value>]...
build() {
	mkdir -p "$top/repo/dist"
	echo old | tee "$top/repo/dist/bonekit-editor-macos-intel.dmg" >"$top/repo/dist/bonekit-macos-intel.tar.gz"
	env -u CARGO_HOME HOME="$top/home" PATH="$top/bin:$PATH" "$@" "$top/repo/tools/installers.sh" macos-intel >"$top/said" 2>&1
}
packed() { cat "$top/repo/dist/bonekit-editor-macos-intel.dmg" "$top/repo/dist/bonekit-macos-intel.tar.gz" 2>/dev/null; }
for place in "$top/home/.cargo" "$top/elsewhere"; do
	build CARGO_HOME="$place" || bad "with the libraries in $place"
	[ "$(packed)" = "new
new" ] || bad "no files with the libraries in $place"
	for program in target editor/target target/ai; do
		grep -qaF /cargo/main.rs "$top/repo/$program/x86_64-apple-darwin/release/"bonekit* || bad "$program names its source in another way, so this test shows nothing"
		! grep -qaF "$top" "$top/repo/$program/x86_64-apple-darwin/release/"bonekit* || bad "$program holds a path"
	done
done
for name in bonekit bonekit-editor bonekit-ai; do
	if build CARGO_HOME="$top/elsewhere" LEAKS="$name"; then bad "goes on although $name holds a path"; fi
	grep -q "/$name holds the path" "$top/said" || bad "does not say that $name holds a path"
	[ -z "$(packed)" ] || bad "a file is left although $name holds a path"
done
echo "INSTALLERS OK"
