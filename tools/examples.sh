#!/bin/sh
# Paints skills/bonekit/examples.png again: the finish that `bonekit look examples` shows, of characters and of finished components. Needs ffmpeg. Raka is left out,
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
# The finished things for a page: ten of them at rest, and below in their answer. Each is one moment of a clip.
#   <name> <clip> <moments> <the one at rest> <the one in the answer>
i=0
while read -r one clip moments rest answer; do
	target/release/bonekit look "components/$one" --clip "$clip" --moments "$moments" --size 260 -o "$OUT/$one.png" >/dev/null || exit 1
	for at in "rest $rest" "answer $answer"; do
		set -- $at
		# Four moments in a row, and without the line of words above each.
		ffmpeg -nostdin -v error -y -i "$OUT/$one.png" -vf "crop=260:236:$(($2 % 4 * 260)):$(($2 / 4 * 260 + 24)),scale=156:142" "$OUT/$1-$i.png" || exit 1
	done
	i=$((i + 1))
done <<-LIST
	switch state.on 8 0 2
	night state.on 12 0 6
	checkbox state.on 8 0 2
	heart state.on 12 0 4
	star state.on 12 0 4
	bin gulp 12 11 3
	bell ring 12 11 4
	search look 8 7 2
	copy copy 8 7 2
	download take 12 11 5
LIST
cd "$OUT" || exit 1
ffmpeg -v error -y -start_number 0 -i rest-%d.png -frames:v 1 -vf tile=10x1 rest.png && ffmpeg -v error -y -start_number 0 -i answer-%d.png -frames:v 1 -vf tile=10x1 answer.png || exit 1
ffmpeg -v error -y -i kirana-idle.png -i gupala-idle.png -i oren-idle.png -i jalak-idle.png -i naga-idle.png -i kirana-attack.png -i rest.png -i answer.png \
	-filter_complex "[0][1][2][3][4][5]xstack=inputs=6:layout=0_0|w0_0|w0+w0_0|0_h0|w0_h0|w0+w0_h0,drawbox=h=24:c=0xe9eef2:t=fill,drawbox=y=520:h=24:c=0xe9eef2:t=fill[cast];[cast][6][7]vstack=3,split[a][b];[a]palettegen=max_colors=255[p];[b][p]paletteuse=dither=sierra2_4a" \
	../../skills/bonekit/examples.png || exit 1
ls -l ../../skills/bonekit/examples.png
