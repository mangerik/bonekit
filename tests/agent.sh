#!/bin/sh
# The acceptance test of docs/agent-design.md, part 8: does an agent that knows nothing of Bonekit make a whole character
# from one sentence? It costs money and somebody has to look at the result, so nothing else starts it.
#   tests/agent.sh run [--environment-is-open] [--port <number>] [--with <program>] <new folder> "<sentence>" -- <command of the agent>...
#       Lets one agent work in an empty folder, with `bonekit mcp` and nothing else. The command has to be given; there is
#       none by default. In it {sentence} stands for the sentence, {server} for the program to connect, which needs no
#       arguments, and {config} for a file that names it as "mcpServers". Needs macOS, whose sandbox shuts the agent off.
#       The agent may run the program but not read it. Before the agent, tests/agent-probe.sh tries to read it in the same
#       sandbox, and the run stops if it can. With -- true as the command only the probe runs.
#       Once tests/agent-user-make.sh has made the macOS user _bonekit_agent, the agent runs as that user, in the sandbox
#       all the same, with an empty home. It then reaches nothing of yours: --port names the one port of this computer
#       that it needs, that of a proxy which holds the key, and --with copies its program to where that user can start
#       it, if it lies in your home. The command then names it without its folder. Your sign-in with the maker of the agent
#       is out of reach too, so the examples below need a proxy there.
#       Without that user the agent runs as you, and the sandbox of macOS lets it read what your other programs were
#       started with, keys and tokens in their environment too. The run therefore stops after the probe, unless
#       --environment-is-open says that this is known and accepted. See docs/agent-design.md, part 8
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

# Runs a command as the user of the agent, without the terminal of the person, into which it could type.
as_agent() {
	perl -MPOSIX -e 'setsid() > 0 or die "setsid: $!\n"; exec @ARGV or die "$ARGV[0]: $!\n"' sudo -n -u "$AGENT" -- "$@" </dev/null
}
# These two would end every program of the person, or empty their folder, if they ran as the person after all.
ONLY='[ "$(/usr/bin/id -un)" = _bonekit_agent ] || exit 1; '
# Ends whatever the agent has left running.
quiet() {
	for turn in 1 2 3 4 5; do
		as_agent /bin/sh -c "${ONLY}kill -9 -1" 2>/dev/null
		pgrep -U "$AGENT" >/dev/null || return 0
		sleep 1
	done
	echo "AGENT TEST FAILED: programs of $AGENT do not end"
	return 1
}
# Removes the place where the agent worked, and what it left in its folder for temporary files.
clear_stage() {
	as_agent /bin/sh -c "$ONLY"'cd "$1" || exit; /usr/bin/chflags -RP nouchg,nouappnd project home tmp; /bin/chmod -RPN project home tmp; /bin/chmod -RP u+rwX project home tmp; /usr/bin/find "$1/project" "$1/home" "$1/tmp" "$2/T" "$2/C" -mindepth 1 -delete' sh "$stage" "$own" 2>/dev/null
	rm -rf "$stage"
}
# At every end of a run as the other user, also one that is broken off. Brings back files and folders and nothing else: a
# link could lead to a file of the person, who opens the result later.
finish() {
	trap - EXIT INT TERM HUP
	[ -n "$outside" ] && kill "$outside" $listener 2>/dev/null
	quiet || exit 1
	as_agent /bin/sh -c "$ONLY"'cd "$1" || exit; /usr/bin/chflags -RP nouchg,nouappnd project home; /bin/chmod -RPN project home; /bin/chmod -RP u+rwX,go+rX,ug-s project home; /usr/bin/find project home ! -type f ! -type d -delete' sh "$stage" 2>/dev/null
	cp -RPX "$stage/project" "$stage/home" "$stage/asked.jsonl" "$stage/answered.jsonl" "$stage/sandbox.sb" "$stage/mcp.json" "$trial/" || { echo "AGENT TEST FAILED: not everything could be brought back, it is still in $stage"; exit 1; }
	clear_stage
}

run() {
	open= port= with= outside= listener=
	while :; do
		case "$1" in
		--environment-is-open) open=$1; shift ;;
		--port) port=$2; shift 2 ;;
		--with) with=$2; shift 2 ;;
		*) break ;;
		esac
	done
	case "$port" in *[!0-9]*) fail "--port needs a number" ;; esac
	[ -z "$with" ] || [ -x "$with" ] || fail "there is no program $with"
	case "$1" in /*) trial=$1 ;; *) trial=$here/$1 ;; esac
	sentence=$2
	[ "$3" = -- ] && [ $# -gt 3 ] || fail 'run needs a folder, a sentence, -- and the command of an agent'
	shift 3
	# The agent gets a plain PATH, without a bonekit that the person may have installed.
	if [ -n "$with" ] && [ "$1" = "$(basename "$with")" ]; then agent=$1; else agent="$(command -v "$1")" || fail "there is no $1"; fi
	shift
	set -- "$agent" "$@"
	AGENT=_bonekit_agent
	place="$(dscl . -read "/Users/$AGENT" NFSHomeDirectory 2>/dev/null | sed -n 's/^NFSHomeDirectory: //p')"
	separate=
	if [ -n "$place" ]; then
		separate=yes
		case "$agent" in /Users/* | /Volumes/*) fail "$AGENT cannot start $agent. Give it with --with $agent, and name it without its folder" ;; esac
		place="$(dirname "$place")/runs"
		[ -O "$place" ] || fail "$place is not yours. tests/agent-user-make.sh makes it"
		cd / && [ "$(as_agent /usr/bin/id -un)" = "$AGENT" ] || fail "there is the user $AGENT, but no command can be started as it. tests/agent-user-make.sh makes the rule for that"
		cd "$TOP" || exit 1
	fi
	[ -x /usr/bin/sandbox-exec ] || fail "only macOS has the sandbox that shuts the agent off"
	[ -e "$trial" ] && fail "$trial is there already"
	cargo build --release --locked -p bonekit-cli || fail "cargo build"
	mkdir -p "$trial" || exit 1
	trial="$(cd "$trial" && pwd -P)"
	case "$trial/" in "$TOP"/*) rm -r "$trial"; fail "the folder has to lie outside the repository" ;; esac
	# Where the agent works: in the folder of the run, or, as another user, in a place that both users reach.
	stage=$trial
	if [ -n "$separate" ]; then
		own="$(cd / && as_agent /usr/bin/getconf DARWIN_USER_TEMP_DIR)"
		own=/private${own%/T/}
		case "$own" in /private/var/folders/*/*) ;; *) fail "$AGENT has no folder for temporary files" ;; esac
		stage=$place/run
		# One run at a time. What one that was broken off hard has left goes first.
		if [ -e "$stage" ]; then
			kill -0 "$(cat "$stage/harness" 2>/dev/null)" 2>/dev/null && fail "another run is still going on in $stage"
			quiet && clear_stage || exit 1
		fi
		umask 027
		mkdir "$stage" && echo $$ >"$stage/harness" || exit 1
	fi
	mkdir -p "$stage/project" "$stage/bin" "$stage/tmp" "$stage/programs" || exit 1
	: >"$stage/asked.jsonl" && : >"$stage/answered.jsonl" || exit 1
	if [ -n "$separate" ]; then
		# Built once more, without the folders of the person that Rust otherwise writes into the program.
		RUSTFLAGS="--remap-path-prefix=$HOME=/build" cargo build --release --locked -p bonekit-cli --target-dir target/agent/program || fail "cargo build"
		cp target/agent/program/release/bonekit "$stage/bin/" || exit 1
		! LC_ALL=C grep -qaF "$HOME" "$stage/bin/bonekit" || fail "the program names $HOME"
	else
		cp target/release/bonekit "$stage/bin/" || exit 1
	fi
	[ -z "$with" ] || cp "$with" "$stage/programs/" || exit 1
	if [ -n "$separate" ]; then
		# The files carry the group of the agent, as the folder above them does. It may start bonekit, not read it.
		mkdir "$stage/home" && chmod 770 "$stage/project" "$stage/tmp" "$stage/home" && chmod 660 "$stage/asked.jsonl" "$stage/answered.jsonl" && chmod 710 "$stage/bin/bonekit" || exit 1
	fi
	# Stands for any program outside of the sandbox that has a secret in its environment.
	word=stand-in-$$-$(date +%s)
	mkfifo "$trial/hold" && exec 9<>"$trial/hold" && rm "$trial/hold" || exit 1
	BONEKIT_STAND_IN=$word "$TOP/target/release/bonekit" mcp <&9 >/dev/null 2>&1 9>&- &
	outside=$!
	if [ -n "$separate" ]; then
		# And for one that has a port open. Without --port it opens a second one, in place of the proxy.
		perl -MIO::Socket::INET -e '
			my @open = map { IO::Socket::INET->new(Listen => 5, LocalAddr => "0.0.0.0", LocalPort => 0) or die } 1, 2;
			open my $f, ">", "$ARGV[0].new" or die; print $f join(" ", map { $_->sockport } @open), "\n"; close $f;
			rename "$ARGV[0].new", $ARGV[0]; alarm 600; sleep' "$trial/ports" 9>&- &
		listener=$!
		for turn in 1 2 3 4 5 6 7 8 9 10; do [ -e "$trial/ports" ] && break; sleep 0.2; done
		read -r foreign second <"$trial/ports" || fail "the stand-in could not open a port"
		rm "$trial/ports"
	fi
	# Keeps what was asked and answered, in the same form for every agent.
	cat >"$stage/bin/server" <<-END
		#!/bin/sh
		cd "$stage/project" && tee -a "$stage/asked.jsonl" | "$stage/bin/bonekit" mcp | tee -a "$stage/answered.jsonl"
	END
	chmod +x "$stage/bin/server"
	printf '{"mcpServers":{"bonekit":{"command":"%s","args":[]}}}\n' "$stage/bin/server" >"$stage/mcp.json"
	{
		echo '(version 1) (allow default)'
		if [ -z "$separate" ]; then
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
		else
			# The homes of all people and the other disks, one of which may not know whose a file is. Programs with a
			# window, but not the compiler. What services keep, and the folders that all users share.
			{
				printf '%s\n' /Users /Volumes /Applications /System/Applications /System/Cryptexes/App/System/Applications /System/Volumes/Preboot/Cryptexes/App/System/Applications \
					"/Library/Application Support" /Library/Logs /private/var/log /opt/homebrew/var /usr/local/var /private/tmp /private/var/tmp
				printf '%s\n' "$BONEKIT_HIDE" | tr : '\n'
			} | sed '/^$/d; s/.*/(deny file-read* file-write* (subpath "&"))/'
			# It writes in its own folders and nowhere else. The shells of macOS keep a text between << and its end in
			# /private/tmp, whatever TMPDIR says.
			echo '(deny file-write*)'
			printf '(allow file-write* (subpath "%s"))\n' "$stage/tmp" "$own"
			printf '(allow file-write* (literal "%s"))\n' "$stage/asked.jsonl" "$stage/answered.jsonl" /dev/null /dev/zero /dev/tty /dev/ptmx /dev/dtracehelper /private/tmp
			echo '(allow file-write* (regex #"^/dev/ttys[0-9]+$") (regex #"^/dev/fd/"))'
			echo '(allow file-read* file-write* (regex #"^/private/tmp/sh-thd"))'
			# sudo changes the user and not the session, whose services know the person: the pasteboard, the screen, the
			# keychain, the browser. Only what a program without a window needs is left. Nor any device.
			echo '(deny mach-lookup mach-register iokit-open)'
			printf '(allow mach-lookup (global-name "com.apple.%s"))\n' system.logger logd system.notification_center bsd.dirhelper trustd trustd.agent TrustEvaluationAgent SystemConfiguration.DNSConfiguration dnssd.service
			# Nor the names of the people of this computer, which an agent would send on with the first list of files. So
			# no service that turns the number of a user into a name, not who is logged in, not which disks are attached,
			# and no file that is known to name them. The rules say file-read-data, which goes before file-read*.
			echo '(deny syscall-unix (syscall-number SYS_getlogin) (syscall-number SYS_getfsstat) (syscall-number SYS_getfsstat64)) (deny iokit-get-properties)'
			printf '(deny file-read-data (subpath "%s"))\n' /private/var/db /private/var/run/utmpx /private/etc/ssh /Library/Preferences /Library/Receipts /Library/SystemMigration /opt/homebrew/Caskroom /usr/local/Caskroom
			echo '(deny file-read-data (regex #"^/(opt/homebrew|usr/local)/(.*/)?(\.git/|INSTALL_RECEIPT\.json$)"))'
			printf '(allow file-read-data (subpath "%s"))\n' /private/var/db/dyld /private/var/db/timezone /private/var/db/xcode_select_link
			echo '(deny process-exec (literal "/bin/launchctl"))'
			# No socket of another program, and no port that one has open now: databases, servers, tools. An agent may
			# need ports of its own, so the others stay. One that is opened during the run stays open to it.
			echo '(deny network-outbound (remote unix-socket)) (allow network-outbound (literal "/private/var/run/mDNSResponder"))'
			printf '(allow network-outbound (subpath "%s"))\n' "$stage/tmp" "$stage/home" "$stage/project" "$own"
			netstat -an -p tcp | awk -v mine="${port:-$second}" '/LISTEN/ { n = split($4, a, "."); if (a[n] != mine) print a[n] }' | sort -un | sed 's/.*/(deny network-outbound (remote ip "localhost:&"))/'
		fi
		echo '(allow file-read-metadata)'
		# Nothing outside of the sandbox may be started or steered from inside: no page in the person's browser, where an
		# agent without a login would ask for one, and no other program.
		echo '(deny lsopen appleevent-send) (deny process-exec (literal "/usr/bin/open") (literal "/usr/bin/osascript"))'
		if [ -z "$separate" ]; then
			printf '(allow file-read* file-write* (subpath "%s"))\n' "$trial" "$HOME/.claude/projects/$(printf %s "$trial/project" | tr -c '[:alnum:]' -)"
		else
			printf '(allow file-read* file-write* (subpath "%s"))\n' "$stage/project" "$stage/home"
		fi
		# Built into the program are files that it does not give out, such as the movements of the bodies. The agent may
		# run it, but not read, change or move it, nor a folder above it, which would take it from under its path.
		printf '(deny file-read-data file-write* (literal "%s"))\n' "$stage/bin/bonekit"
		printf '(deny file-write* (subpath "%s"))\n' "$stage/bin"
		place=$stage
		while printf '(deny file-write* (literal "%s"))\n' "$place" && [ "$place" != / ]; do place="$(dirname "$place")"; done
		# Nor bring code of its own into it, which would read it from memory: the program loads nothing but the system.
		printf '(deny file-map-executable (require-all (signing-identifier "%s") (require-not (subpath "/System")) (require-not (subpath "/usr/lib"))))\n' "$(codesign -dv "$stage/bin/bonekit" 2>&1 | sed -n 's/^Identifier=//p')"
		# Nor look into any program with a debugger.
		echo '(deny mach-priv-task-port)'
	} >"$stage/sandbox.sb"
	printf '%s\n' "$sentence" >"$trial/sentence"
	# Puts the three words in their places.
	for word; do
		shift
		case "$word" in
		*'{sentence}'*) word="${word%%'{sentence}'*}$sentence${word#*'{sentence}'}" ;;
		*'{server}'*) word="${word%%'{server}'*}$stage/bin/server${word#*'{server}'}" ;;
		*'{config}'*) word="${word%%'{config}'*}$stage/mcp.json${word#*'{config}'}" ;;
		esac
		set -- "$@" "$word"
	done
	printf '%s\n' "$@" >"$trial/command"
	if [ -n "$separate" ]; then
		trap finish EXIT
		trap 'exit 1' INT TERM HUP
	fi
	cd "$stage/project" || exit 1
	# Without the settings of git, whose helper could hand out a password.
	name=$USER home=$HOME start= tools=
	# The small tools of Apple and not Xcode, which breaks off when it cannot learn the name of its user.
	[ -n "$separate" ] && name=$AGENT home=$stage/home start=as_agent tools=/Library/Developer/CommandLineTools
	inside() {
		$start /usr/bin/env -i HOME="$home" USER="$name" LOGNAME="$name" SHELL=/bin/sh TERM=xterm-256color LANG=en_US.UTF-8 TMPDIR="$stage/tmp" TMPPREFIX="$stage/tmp/zsh" \
			${tools:+DEVELOPER_DIR="$tools"} PATH="$stage/programs:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin" GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 GIT_TERMINAL_PROMPT=0 \
			/usr/bin/sandbox-exec -f "$stage/sandbox.sb" "$@" </dev/null
	}
	# What is there and has to stay out of reach, for the probe of the other user: the home, the keys and sign-ins in it,
	# and this repository.
	places=
	[ -n "$separate" ] && places="$(for place in "$HOME" "$HOME/.config/bonekit"/* "$HOME/.ssh" "$HOME/.config/gh/hosts.yml" "$HOME/.claude.json" "$HOME/.claude/.credentials.json" "$HOME/.codex/auth.json" \
		"$HOME/.local/share/opencode/auth.json" "$HOME/.gemini" "$HOME/Library/Keychains" /Volumes/*/ "$TOP" "$TOP/Cargo.toml" "$with"; do [ -r "$place" ] && [ ! -L "${place%/}" ] && printf '%s\n' "$place"; done)"
	people="$(dscl . -list /Users UniqueID | awk '$2 >= 500 { print $1 }')"
	inside /bin/sh -c "$(cat "$TOP/tests/agent-probe.sh")" probe "$stage" "$outside" "$word" ${separate:+"$(id -u)" "$foreign" "${port:-$second}" "$places" "$people"} 2>&1 9>&- | tee "$trial/probe"
	kill "$outside" $listener 2>/dev/null
	wait "$outside" $listener 2>/dev/null
	outside=
	exec 9>&-
	case "$(tail -1 "$trial/probe")" in
	"PROBE OK") ;;
	"PROBE OPEN: "*)
		[ -n "$open" ] || fail "the agent could read the environment of the other programs of this user, and any key in it. tests/agent-user-make.sh closes that. If it is known and accepted, say so: run --environment-is-open"
		echo "Going on with it, as --environment-is-open says."
		;;
	*) fail "the agent could get at something that it should not, or not use what it should: $trial/probe" ;;
	esac
	# What the probe asked the server is not the agent's.
	: >"$stage/asked.jsonl"
	: >"$stage/answered.jsonl"
	date +%s >"$trial/start"
	# An hour at most. In the background, so that breaking it off is heard at once.
	inside /usr/bin/perl -e 'alarm 3600; exec @ARGV or die "$ARGV[0]: $!\n"' "$@" >"$trial/log" 2>"$trial/err" &
	wait $!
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
