#!/bin/sh
# Prints the key under which a workflow keeps what cargo has built: a name, the version of Rust, and a checksum of the
# Cargo.lock files that are given. The versions of our own crates do not count, because those are built anew every time;
# so a release goes on with the cache of the version before.
#   .github/cache-key.sh <name> <Cargo.lock>...
name="$1"; shift
[ -f "$1" ] || { echo "usage: $0 <name> <Cargo.lock>..." >&2; exit 1; }
sum=$(awk '/^name = "bonekit/ { print; getline; next } { sub(/\r$/, ""); print }' "$@" | sha256sum | cut -c1-32)
echo "$name-$(rustc --version | cut -d' ' -f2)-$sum"
