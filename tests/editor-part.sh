#!/bin/sh
# Runs one part of all tests of the editor, so that several computers share them. The list of all tests is dealt out like
# cards, so every test is in exactly one part, also a new one. editor.yml runs this.
#   tests/editor-part.sh <part> <of how many> <folder>   leaves in <folder> what there is and what has run
#   tests/editor-part.sh check <folder>...               holds what has run in all parts against what there is
cd "$(dirname "$0")/.." || exit 1
if [ "$1" = check ]; then
	shift
	for folder; do
		[ -s "$folder/all.txt" ] || { echo "$folder/all.txt is missing or empty"; exit 1; }
		cmp "$1/all.txt" "$folder/all.txt" || { echo "the parts do not know the same tests"; exit 1; }
	done
	all=$(mktemp) && ran=$(mktemp) || exit 1
	sort "$1/all.txt" >"$all"
	for folder; do cat "$folder/ran.txt"; done | sort >"$ran"
	# Also a test that ran twice is a difference.
	diff "$all" "$ran" || { echo "< did not run, > ran too often or is not in the list"; exit 1; }
	echo "ALL $(wc -l <"$all" | tr -d ' ') TESTS RAN ONCE"
	exit
fi
part="$1" parts="$2"
[ "$part" -ge 1 ] && [ "$part" -le "$parts" ] && mkdir -p "$3" && out="$(cd "$3" && pwd)" && cd editor || exit 1
cargo test --locked --no-run || exit 1
cargo test --locked -- --list >"$out/list.txt" 2>&1 || { cat "$out/list.txt"; exit 1; }
# In each line how cargo calls the program, and the test. The tests in comments are a program for cargo too.
awk '
	/^ *Running unittests src\/lib\.rs / { program = "--lib"; next }
	/^ *Running unittests src\/main\.rs / { program = "--bins"; next }
	/^ *Running tests\// { program = $2; sub(/^tests\//, "", program); sub(/(\/main)?\.rs$/, "", program); program = "--test=" program; next }
	/^ *Doc-tests / { program = "--doc"; next }
	/^ *Running / { print "no part knows how to run: " $0 >"/dev/stderr"; exit 1 }
	sub(/: test$/, "") { print program "\t" $0 }
' "$out/list.txt" >"$out/all.txt" || exit 1
[ -s "$out/all.txt" ] || { echo "there are no tests"; exit 1; }
# These take the longest, from half a minute to two, and are dealt out first so that no part gets several of them. A name
# that is missing here, or that no test has any more, only makes a part slower.
slow="nobody_is_cut_beside_a_card_in_a_narrow_window nobody_is_cut_beside_a_card everybody_comes_on_and_answers_when_pressed
	paints_every_step leads_to_the_components joints_of_the_components_are_dragged_and_saved
	joints_of_the_characters_are_dragged_and_saved less_motion_calms_it paints_every_step_in_a_narrow_window
	can_be_skipped_at_every_step"
awk -F'\t' -v slow="$(echo $slow)" '
	BEGIN { last = split(slow, names, " "); for (i in names) rank[names[i]] = i }
	{ print ($2 in rank ? rank[$2] : last + 1) "\t" $0 }
' "$out/all.txt" | sort -s -n -k1,1 | cut -f2- | awk -v part="$part" -v parts="$parts" 'NR % parts == part % parts' | LC_ALL=C sort >"$out/mine.txt"
[ "$part" != 3 ] || sed -i 1d "$out/mine.txt"
rm -f "$out/failed.txt"; : >"$out/ran.txt"
for program in $(cut -f1 "$out/mine.txt" | uniq); do
	# The cache of cargo brings along what tests of another run have left in their settings, and the tests here are not
	# always the same ones. A computer of a person keeps its own.
	[ -z "$GITHUB_ACTIONS" ] || rm -rf target/settings
	mkdir -p target/settings
	# One test in each line, and only a line ends a name.
	set -f
	old="$IFS"; IFS='
'
	# shellcheck disable=SC2046
	set -- $(awk -F'\t' -v program="$program" '$1 == program { print $2 }' "$out/mine.txt")
	IFS="$old"
	{ cargo test --locked --no-fail-fast "$program" -- --exact "$@" 2>&1 || echo "$program" >>"$out/failed.txt"; } | tee "$out/said.txt"
	awk -v program="$program" 'sub(/^test /, "") && sub(/( - should panic)? \.\.\. .*/, "") { print program "\t" $0 }' "$out/said.txt" >>"$out/ran.txt"
done
[ -z "$GITHUB_ACTIONS" ] || rm -rf target/settings
[ ! -e "$out/failed.txt" ] || { echo "PART $part OF $parts FAILED in: $(tr '\n' ' ' <"$out/failed.txt")"; exit 1; }
echo "PART $part OF $parts OK"
