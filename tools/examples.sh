#!/bin/sh
# Paints skills/bonekit/examples.png again: the finish that `bonekit look examples` shows. Needs ffmpeg. Raka is left out,
# because all rights in him are reserved, see characters/LICENSE.md.
cd "$(dirname "$0")/.." || exit 1
. tests/jobs.sh
OUT="$PWD/target/examples"
cargo build --release --locked -p bonekit-cli || exit 1
rm -rf "$OUT" && mkdir -p "$OUT" || exit 1
for shot in "kirana idle" "gupala idle" "oren idle" "jalak idle" "naga idle" "kirana attack"; do
	set -- $shot
	target/release/bonekit look "characters/$1" --clip "$2" --moments 1 --size 520 -o "$OUT/$1-$2.png" >/dev/null || exit 1
done
cd "$OUT" || exit 1
ffmpeg -v error -y -i kirana-idle.png -i gupala-idle.png -i oren-idle.png -i jalak-idle.png -i naga-idle.png -i kirana-attack.png \
	-filter_complex "xstack=inputs=6:layout=0_0|w0_0|w0+w0_0|0_h0|w0_h0|w0+w0_h0,drawbox=h=24:c=0xe9eef2:t=fill,drawbox=y=520:h=24:c=0xe9eef2:t=fill,split[a][b];[a]palettegen=max_colors=255[p];[b][p]paletteuse=dither=sierra2_4a" \
	../../skills/bonekit/examples.png || exit 1
ls -l ../../skills/bonekit/examples.png
