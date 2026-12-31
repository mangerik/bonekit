#!/bin/sh
# Says "green=true" when the commit on main has nothing left to show in a workflow: main moves by fast-forward, so it gets
# exactly the commit that a pull request has tried. Whatever cannot be found out says nothing, and then everything runs.
# It also says nothing when main has no cache of its own yet, which the pull requests after it read: the full run fills it.
#   .github/already.sh <file of the workflow> <<< "<name of a cache> <Cargo.lock>..., one in each line"
cd "$(dirname "$0")/.." || exit 0
full() { echo "Everything runs: $1" >&2; exit 0; }
repo="repos/$GITHUB_REPOSITORY"
# A pull request against another branch was tried together with that one.
bases=$(gh api "$repo/commits/$GITHUB_SHA/pulls" --jq "[.[] | select(.head.sha == \"$GITHUB_SHA\") | .base.ref] | unique | join(\" \")") || full "GitHub does not say which pull request this was"
[ "$bases" = main ] || full "this commit was not the last one of a pull request against main"
runs=$(gh api "$repo/actions/workflows/$1/runs?head_sha=$GITHUB_SHA&event=pull_request&status=success" --jq .total_count) || full "GitHub does not say what has run"
[ "$runs" -gt 0 ] || full "this commit is not green in $1 yet"
kept=$(gh api --paginate "$repo/actions/caches?ref=refs/heads/main&per_page=100" --jq '.actions_caches[].key') || full "GitHub does not say which caches there are"
while read -r name locks; do
	[ -n "$name" ] || continue
	# shellcheck disable=SC2086
	key=$(.github/cache-key.sh "$name" $locks) || full "no key for $name"
	echo "$kept" | grep -qxF -- "$key" || full "main has no cache $key"
done
echo "This commit is green already." >&2
echo "green=true"
