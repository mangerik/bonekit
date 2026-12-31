#!/bin/sh
# Says on which systems update.yml goes the whole way, as the matrix of its job. Macs are few and the wait for one is long,
# so a pull request asks for one only when it changes a file that starts update.yml and is not one of these three: two are
# read by tools/pack-editor.sh for another system only, and the words of "What's new" are the same on every system. When
# GitHub does not say what has changed, all systems run. PULL is the number of the pull request, empty for main and by hand.
cd "$(dirname "$0")/.." || exit 1
linux='{"os":"ubuntu-22.04","name":"linux-x64","target":"x86_64-unknown-linux-gnu"}'
windows='{"os":"windows-latest","name":"windows-x64","target":"x86_64-pc-windows-msvc"}'
mac='{"os":"macos-latest","name":"macos-arm64","target":"aarch64-apple-darwin"}'
reach=$(sed -n '/&paths/,/pull_request:/s/^ *- //p' .github/workflows/update.yml |
	grep -vxF -e 'editor/linux/**' -e editor/news.toml -e tools/pack-editor.nsi | sed 's/\./\\./g; s/\*\*/.*/')
files=$([ -n "$PULL" ] && gh api --paginate "repos/$GITHUB_REPOSITORY/pulls/$PULL/files?per_page=100" --jq '.[] | .filename, (.previous_filename // empty)') || files=""
if [ -n "$reach" ] && [ -n "$files" ] && ! echo "$files" | grep -qxE -e "$reach"; then
	echo "No Mac: this changes nothing that goes another way there." >&2
	mac=""
fi
echo "systems=[$linux,$windows${mac:+,$mac}]"
