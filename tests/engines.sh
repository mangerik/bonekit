# engines <script in tests/view/> [chromium] [webkit] [firefox]: lets it check in the engines of Chrome, Safari and Firefox
# at once, in all three without a name. The scripts in tests/ read this file after they have gone to the top folder.
engines() {
	check="$1" && shift
	[ $# -gt 0 ] || set -- chromium webkit firefox
	mkdir -p target/view && cp tests/view/*.mjs tests/view/package*.json target/view/ && cd target/view || return 1
	# Runs no scripts of the packages.
	cmp -s package-lock.json node_modules/.for || { npm ci --ignore-scripts --no-audit --no-fund && cp package-lock.json node_modules/.for; } || return 1
	npx playwright-core install "$@" || return 1
	running=
	for engine; do node "$check" "$engine" ../.. & running="$running $!"; done
	failed=0
	for one in $running; do wait "$one" || failed=1; done
	return $failed
}
