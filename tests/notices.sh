#!/bin/sh
# Holds NOTICES.txt against the lock files, and fails when a library has a licence that is not on the list in
# tools/notices.mjs. Then it shows that the list is really looked at, with a library that is under the GPL.
cd "$(dirname "$0")/.." || exit 1
mkdir -p target
top=$(mktemp -d "$PWD/target/notices-XXXXXX") || exit 1
trap 'rm -rf "$top"' EXIT
bad() {
	echo "NOTICES FAILED: $*"
	exit 1
}
node tools/notices.mjs --check || bad "see above"
# made <licence of the library>
made() {
	mkdir -p "$top/src" "$top/lib/src"
	printf '[workspace]\n[package]\nname = "some-program"\nversion = "1.0.0"\nlicense = "MIT"\n[dependencies]\nsome-library = { path = "lib" }\n' >"$top/Cargo.toml"
	printf '[package]\nname = "some-library"\nversion = "2.0.0"\nlicense = "%s"\n' "$1" >"$top/lib/Cargo.toml"
	touch "$top/src/lib.rs" "$top/lib/src/lib.rs"
	cargo generate-lockfile --offline --quiet --manifest-path "$top/Cargo.toml" || bad "no lock file"
	node tools/notices.mjs --of "$top/Cargo.toml" >"$top/said" 2>&1
}
for no in "GPL-3.0-only" "MIT AND GPL-3.0-only" "MPL-2.0" "(MIT OR ISC) AND LGPL-2.1-or-later" "Apache-2.0 WITH Something-else"; do
	if made "$no"; then bad "takes $no"; fi
	grep -q "some-library 2.0.0: the licence \"$no\" is not on the list" "$top/said" || bad "$no: $(cat "$top/said")"
done
for yes in "GPL-3.0-only OR MIT" "MIT/Apache-2.0" "MPL-2.0 OR (MIT AND Apache-2.0) OR MIT"; do
	made "$yes" || bad "does not take $yes: $(cat "$top/said")"
	grep -q "^some-library 2.0.0: MIT, out of $yes" "$top/said" || bad "took something else of $yes"
done
echo "NOTICES OK"
