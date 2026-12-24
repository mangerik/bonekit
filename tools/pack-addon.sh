#!/bin/sh
# Packs the addon for Godot into dist/. It holds addons/bonekit/, so it can be unpacked in the folder of a project. Only
# what is in git, because tools/build-core.sh leaves large libraries in the same folder.
cd "$(dirname "$0")/.." || exit 1
set -e
mkdir -p dist
rm -f dist/bonekit-godot-addon.zip
cd godot
git ls-files addons/bonekit | zip -qX ../dist/bonekit-godot-addon.zip -@
ls -l ../dist
