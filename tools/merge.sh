#!/bin/sh
# Merges several pull requests with one round of checks. It puts them on top of each other in the order in which they are
# named, tries the last one, which holds them all, in a pull request of its own, and moves main forward to it when every
# check is green. When it is red, main stays as it is, and shorter piles are tried until it is known which one began it.
#   tools/merge.sh <number of a pull request>...
# For maintainers, with git and a signed in gh. Read the pull requests first: here their code runs with the rights of this
# repository, also when it comes from a fork. One that touches documents alone starts no check; merge it by hand.
cd "$(dirname "$0")/.." || exit 1
[ $# -gt 0 ] || { echo "usage: $0 <number of a pull request>..."; exit 1; }
work=$(mktemp -d) || exit 1
pull="" branch=""
fail() { echo "NOT MERGED: $1"; exit 1; }
# Closes the pull request in which a pile was tried.
clear_pile() {
	[ -z "$pull" ] || gh pr close "$pull" >/dev/null 2>&1
	[ -z "$branch" ] || git push -q origin ":refs/heads/$branch"
	pull="" branch=""
}
trap 'clear_pile; git worktree remove --force "$work/tree" 2>/dev/null; rm -f "$work/pile"; rmdir "$work"' EXIT
trap 'exit 1' INT TERM

git fetch -q origin main && git worktree add -q --detach "$work/tree" FETCH_HEAD || exit 1
tip=$(git rev-parse FETCH_HEAD)
# Each line: the number, its last commit, and the pile up to it.
for number; do
	is=$(gh pr view "$number" --json state,isDraft,baseRefName --jq '"\(.state) \(.isDraft) \(.baseRefName)"') || exit 1
	[ "$is" = "OPEN false main" ] || fail "#$number is not an open pull request against main that is ready"
	git fetch -q origin "refs/pull/$number/head" || exit 1
	head=$(git rev-parse FETCH_HEAD)
	git -C "$work/tree" checkout -q --detach "$head" || exit 1
	# With the date of the author the same pile is the same commit again, and what was green need not run twice.
	git merge-base --is-ancestor "$tip" "$head" || git -C "$work/tree" rebase -q --committer-date-is-author-date "$tip" ||
		fail "#$number does not fit on those before it"
	new=$(git -C "$work/tree" rev-parse HEAD)
	[ "$new" != "$tip" ] || fail "#$number brings nothing new"
	tip="$new"
	echo "$number $head $tip" >>"$work/pile"
done

numbers() { head -n "$1" "$work/pile" | sed 's/ .*//; s/^/#/' | tr '\n' ' ' | sed 's/ $//'; }
runs() { gh api "repos/{owner}/{repo}/actions/runs?head_sha=$1&event=pull_request&per_page=100" --jq ".workflow_runs[] | $2"; }
# Waits for the end of all checks. What is red stays in $red.
outcome() {
	until going=$(runs "$commit" 'select(.status != "completed") | .id') && [ -z "$going" ]; do sleep 20; done
	red=$(runs "$commit" 'select(.conclusion != "success") | "\(.name) \(.conclusion): \(.html_url)"') || fail "GitHub does not say what is green"
}
# Tries the first so many of them.
try() {
	commit=$(sed -n "$1p" "$work/pile" | cut -d' ' -f3)
	# The first one may lie on main already, and be tried.
	if [ -z "$(runs "$commit" .id)" ]; then
		branch="together/$(numbers "$1" | tr -d '#' | tr ' ' '-')"
		git push -q --force origin "$commit:refs/heads/$branch" || fail "GitHub does not take the branch"
		pull=$(gh pr create --base main --head "$branch" --title "Together: $(numbers "$1")" --body "Tries these on top of each other, see \`tools/merge.sh\`.") || fail "GitHub does not take the pull request"
		echo "$(numbers "$1"): $pull"
		# All workflows of a push begin within seconds.
		sleep 60
		[ -n "$(runs "$commit" .id)" ] || fail "no check has begun"
	fi
	outcome
	[ -n "$red" ] || return 0
	# Now and then a test fails by chance. Nobody is blamed before the red jobs have failed twice.
	echo "Red, once more:" && echo "$red"
	for run in $(runs "$commit" 'select(.conclusion != "success") | .id'); do gh run rerun "$run" --failed || return 1; done
	sleep 20
	outcome
	[ -z "$red" ]
}

all=$#
if try "$all"; then
	# Without force: refused when main has moved meanwhile.
	git push -q origin "$commit:refs/heads/main" || fail "main has moved. Start again"
	echo "MERGED: $(numbers "$all"), main is at $commit"
	[ -z "$pull" ] || for _ in 1 2 3 4 5 6; do [ "$(gh pr view "$pull" --json state --jq .state)" = MERGED ] && break; sleep 5; done
	pull=""
	# GitHub sees by itself only those whose commits have not changed.
	while read -r number head new; do
		[ "$head" = "$new" ] || gh pr close "$number" --comment "Merged, as $new." </dev/null
	done <"$work/pile"
	exit 0
fi
good=0 bad=$all why="$red"
clear_pile
while [ $((bad - good)) -gt 1 ]; do
	middle=$(((good + bad) / 2))
	if try "$middle"; then good=$middle; else bad=$middle why="$red"; fi
	clear_pile
done
echo "$why"
[ "$good" = 0 ] || echo "Green without it: tools/merge.sh $(numbers "$good" | tr -d '#')"
fail "#$(sed -n "${bad}p" "$work/pile" | cut -d' ' -f1) began it"
