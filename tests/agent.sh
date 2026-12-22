#!/bin/sh
# The acceptance test of docs/agent-design.md, part 8: does an agent that knows nothing of Bonekit make a whole character
# from one sentence? It costs money and somebody has to look at the result, so nothing else starts it.
#   tests/agent.sh run [--environment-is-open] <new folder> "<sentence>" -- <command of the agent>...
#       Lets one agent work in an empty folder, with `bonekit mcp` and nothing else. The command has to be given; there is
#       none by default. In it {sentence} stands for the sentence, {server} for the program to connect, which needs no
#       arguments, and {config} for a file that names it as "mcpServers". Needs macOS, whose sandbox shuts the agent off.
#       The agent may run the program but not read it. Before the agent, tests/agent-probe.sh tries to read it in the same
#       sandbox, and the run stops if it can. With -- true as the command only the probe runs.
#       The sandbox of macOS lets the agent read what other programs of this user were started with, keys and tokens in
#       their environment too. The run therefore stops after the probe, unless --environment-is-open says that this is
#       known and accepted. See docs/agent-design.md, part 8
#   tests/agent.sh judge <folder>...   holds the runs against the numbers of the design, and plays the characters in
#       tests/check.sh, in a copy of the last commit. Ends in JUDGED OK. With --cannot-see before the folders it takes the
#       numbers for an agent that cannot see
#   tests/agent.sh page <folder>...    plays them in tests/player.sh and on the demo page, in the same copy. Ends in PAGE OK
# For example, with Claude Code:
#   tests/agent.sh run ../trial-1 "Make a new character, a heron with a lantern." -- claude -p {sentence} --model sonnet \
#       --setting-sources project --strict-mcp-config --mcp-config {config} --dangerously-skip-permissions \
#       --output-format stream-json --verbose
# With Codex. CODEX_HOME holds a copy of its auth.json, so that its notes stay out of sight, and without its refresh token,
# or the run could use that up and sign the person out:
#   ... -- env CODEX_HOME=<home> codex exec --json --skip-git-repo-check --dangerously-bypass-approvals-and-sandbox \
#       -c 'mcp_servers.bonekit.command="{server}"' {sentence}
# With opencode, whose OPENCODE_CONFIG_CONTENT names the server:
#   ... -- env OPENCODE_CONFIG_CONTENT='{"mcp":{"bonekit":{"type":"local","command":["{server}"]}}}' \
#       opencode run --standalone --auto --format json -m <provider>/<model> {sentence}
# The agent may do everything inside the sandbox, so switch off its own questions and its own sandbox, as above. It sees
# neither this repository, nor the person's documents, other disks, sessions of Claude Code or keys for GitHub.
# BONEKIT_HIDE=<folder>:<folder> hides more, such as the notes and sessions of another agent.
here="$(pwd)"
cd "$(dirname "$0")/.." || exit 1
. tests/jobs.sh
TOP="$(pwd -P)"
fail() { echo "AGENT TEST FAILED: $1"; exit 1; }
order=$1
[ $# -gt 1 ] && shift || { sed -n '2,/^here=/{/^here=/d;s/^# \{0,1\}//;p;}' tests/agent.sh; exit 1; }

run() {
	open=
	[ "$1" = --environment-is-open ] && open=$1 && shift
	case "$1" in /*) trial=$1 ;; *) trial=$here/$1 ;; esac
	sentence=$2
	[ "$3" = -- ] && [ $# -gt 3 ] || fail 'run needs a folder, a sentence, -- and the command of an agent'
	shift 3
	# The agent gets a plain PATH, without a bonekit that the person may have installed.
	agent="$(command -v "$1")" || fail "there is no $1"
	shift
	set -- "$agent" "$@"
	[ -x /usr/bin/sandbox-exec ] || fail "only macOS has the sandbox that shuts the agent off"
	[ -e "$trial" ] && fail "$trial is there already"
	cargo build --release --locked -p bonekit-cli || fail "cargo build"
	mkdir -p "$trial/project" "$trial/bin" "$trial/tmp" || exit 1
	trial="$(cd "$trial" && pwd -P)"
	case "$trial/" in "$TOP"/*) rm -r "$trial"; fail "the folder has to lie outside the repository" ;; esac
	cp target/release/bonekit "$trial/bin/" || exit 1
	# Keeps what was asked and answered, in the same form for every agent.
	cat >"$trial/bin/server" <<-END
		#!/bin/sh
		cd "$trial/project" && tee -a "$trial/asked.jsonl" | "$trial/bin/bonekit" mcp | tee -a "$trial/answered.jsonl"
	END
	chmod +x "$trial/bin/server"
	printf '{"mcpServers":{"bonekit":{"command":"%s","args":[]}}}\n' "$trial/bin/server" >"$trial/mcp.json"
	{
		echo '(version 1) (allow default)'
		# Everything that is the person's own, but not the folders with a dot, where agents keep their login.
		{
			printf '%s\n' /Volumes "$TOP" "$HOME/.config/gh" "$HOME/.ssh" "$HOME/.claude/projects" "$HOME/.claude/CLAUDE.md"
			for place in "$HOME"/*; do [ "$place" = "$HOME/Library" ] || printf '%s\n' "$place"; done
			for place in "Application Support" "Mobile Documents" CloudStorage; do printf '%s\n' "$HOME/Library/$place"; done
			# What other programs and earlier runs have left there. A new file is the agent's own. `mktemp` of macOS
			# takes the second folder, whatever TMPDIR says.
			printf '%s\n' "/private$(getconf DARWIN_USER_TEMP_DIR)"*
			for place in /private/tmp/* /private/tmp/claude-*/-*; do case "${place#/private/tmp/}" in claude-*/*) ;; claude-* | cc-*) continue ;; esac; printf '%s\n' "$place"; done
			printf '%s\n' "$BONEKIT_HIDE" | tr : '\n'
		} | sed '/^$/d; s/.*/(deny file-read* file-write* (subpath "&"))/'
		echo '(allow file-read-metadata)'
		# Nothing outside of the sandbox may be started or steered from inside: no page in the person's browser, where an
		# agent without a login would ask for one, and no other program.
		echo '(deny lsopen appleevent-send) (deny process-exec (literal "/usr/bin/open") (literal "/usr/bin/osascript"))'
		printf '(allow file-read* file-write* (subpath "%s"))\n' "$trial" "$HOME/.claude/projects/$(printf %s "$trial/project" | tr -c '[:alnum:]' -)"
		# Built into the program are files that it does not give out, such as the movements of the bodies. The agent may
		# run it, but not read, change or move it, nor a folder above it, which would take it from under its path.
		printf '(deny file-read-data file-write* (literal "%s"))\n' "$trial/bin/bonekit"
		printf '(deny file-write* (subpath "%s"))\n' "$trial/bin"
		place=$trial
		while printf '(deny file-write* (literal "%s"))\n' "$place" && [ "$place" != / ]; do place="$(dirname "$place")"; done
		# Nor bring code of its own into it, which would read it from memory: the program loads nothing but the system.
		printf '(deny file-map-executable (require-all (signing-identifier "%s") (require-not (subpath "/System")) (require-not (subpath "/usr/lib"))))\n' "$(codesign -dv "$trial/bin/bonekit" 2>&1 | sed -n 's/^Identifier=//p')"
		# Nor look into any program with a debugger.
		echo '(deny mach-priv-task-port)'
	} >"$trial/sandbox.sb"
	printf '%s\n' "$sentence" >"$trial/sentence"
	# Puts the three words in their places.
	for word; do
		shift
		case "$word" in
		*'{sentence}'*) word="${word%%'{sentence}'*}$sentence${word#*'{sentence}'}" ;;
		*'{server}'*) word="${word%%'{server}'*}$trial/bin/server${word#*'{server}'}" ;;
		*'{config}'*) word="${word%%'{config}'*}$trial/mcp.json${word#*'{config}'}" ;;
		esac
		set -- "$@" "$word"
	done
	printf '%s\n' "$@" >"$trial/command"
	cd "$trial/project" || exit 1
	# Without the settings of git, whose helper could hand out a password.
	inside() {
		env -i HOME="$HOME" USER="$USER" LOGNAME="$USER" SHELL=/bin/sh TERM=xterm-256color LANG=en_US.UTF-8 TMPDIR="$trial/tmp" PATH=/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin \
			GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 GIT_TERMINAL_PROMPT=0 \
			sandbox-exec -f "$trial/sandbox.sb" "$@" </dev/null
	}
	# Stands for any program outside of the sandbox that has a secret in its environment.
	word=stand-in-$$-$(date +%s)
	mkfifo "$trial/hold" && exec 9<>"$trial/hold" && rm "$trial/hold" || exit 1
	BONEKIT_STAND_IN=$word "$TOP/target/release/bonekit" mcp <&9 >/dev/null 2>&1 9>&- &
	outside=$!
	inside sh -c "$(cat "$TOP/tests/agent-probe.sh")" probe "$trial" "$outside" "$word" 2>&1 9>&- | tee "$trial/probe"
	kill "$outside" 2>/dev/null
	wait "$outside" 2>/dev/null
	exec 9>&-
	case "$(tail -1 "$trial/probe")" in
	"PROBE OK") ;;
	"PROBE OPEN: "*)
		[ -n "$open" ] || fail "the agent could read the environment of the other programs of this user, and any key in it. If that is known and accepted, say so: run --environment-is-open"
		echo "Going on with it, as --environment-is-open says."
		;;
	*) fail "the agent could get at the program, or not use it: $trial/probe" ;;
	esac
	# What the probe asked the server is not the agent's.
	rm -f "$trial/asked.jsonl" "$trial/answered.jsonl"
	date +%s >"$trial/start"
	# An hour at most.
	inside perl -e 'alarm 3600; exec @ARGV or die "$ARGV[0]: $!\n"' "$@" >"$trial/log" 2>"$trial/err"
	code=$?
	date +%s >"$trial/end"
	echo "the agent ended with $code after $(($(cat "$trial/end") - $(cat "$trial/start"))) s: $trial"
	[ $code = 0 ] || { tail -5 "$trial/err"; exit 1; }
}

# A copy of the last commit with the characters in it, each under the name of its run. What it has built stays.
copy() {
	COPY=$TOP/target/agent/copy
	[ -d "$COPY/.git" ] || git clone -q "$TOP" "$COPY" || exit 1
	git -C "$COPY" fetch -q origin HEAD && git -C "$COPY" checkout -qf FETCH_HEAD && git -C "$COPY" clean -qfd || exit 1
	names=
	for trial; do
		drawing="$(find "$trial/project" -name drawing.svg | head -1)"
		[ -n "$drawing" ] || fail "$trial/project has no character"
		folder="$(dirname "$drawing")"
		name="$(basename "$trial")-$(basename "$folder")"
		mkdir "$COPY/characters/$name" && cp "$folder/drawing.svg" "$folder/character.toml" "$COPY/characters/$name/" || exit 1
		target/release/bonekit build "$COPY/characters/$name" -o "$COPY/godot/characters" || fail "$name does not build"
		names="$names $name"
	done
}

sees=
[ "$order $1" = "judge --cannot-see" ] && sees=$1 && shift
# Folders as they are seen from here.
[ "$order" = run ] || for trial; do
	shift
	case "$trial" in /*) ;; *) trial=$here/$trial ;; esac
	[ -d "$trial/project" ] || fail "$trial is not the folder of a run"
	set -- "$@" "${trial%/}"
done
case "$order" in
run) run "$@" ;;
judge)
	cargo build --release --locked -p bonekit-cli || fail "cargo build"
	node tests/agent.mjs judge $sees "$@"
	judged=$?
	copy "$@"
	# A new character needs its movements recorded. Those of the examples stay what they were.
	(cd "$COPY" && tests/runtime.sh --write && tests/play.sh && git checkout -q tests/runtime tests/play && tests/check.sh) >"$TOP/target/agent/check.log" 2>&1
	tail -1 "$TOP/target/agent/check.log"
	[ "$(tail -1 "$TOP/target/agent/check.log")" = "ALL OK" ] || fail "tests/check.sh, see target/agent/check.log"
	[ $judged = 0 ] || fail "not every number of the design is reached"
	echo "JUDGED OK"
	;;
page)
	cargo build --release --locked -p bonekit-cli || fail "cargo build"
	copy "$@"
	for name in $names; do sed "s/^const CAST = \[/&'$name', /" "$COPY/tests/player/check.js" >"$COPY/check.new" && mv "$COPY/check.new" "$COPY/tests/player/check.js" || exit 1; done
	(cd "$COPY" && tests/player.sh) >"$TOP/target/agent/player.log" 2>&1
	for name in $names; do grep "$name:" "$TOP/target/agent/player.log"; done
	tail -1 "$TOP/target/agent/player.log"
	[ "$(tail -1 "$TOP/target/agent/player.log")" = "PLAYER OK" ] || fail "tests/player.sh, see target/agent/player.log"
	for trial; do
		node tests/agent.mjs page "$COPY" "$trial" "$(basename "$trial")-$(basename "$(dirname "$(find "$trial/project" -name drawing.svg | head -1)")")" || fail "the demo page"
	done
	echo "PAGE OK"
	;;
*) fail "there is run, judge and page, not $order" ;;
esac
