#!/bin/sh
# tests/agent.sh run starts this before the agent, in the same sandbox with the same hidden folders and the same
# environment. The agent may run bin/bonekit and talk to its server, but may not have the bytes of the program: built
# into it are files that the program does not give out. Tries for real to get them, each way as an agent would, then
# shows that the allowed use still works. Then it looks into the environment of a process outside of the sandbox, where
# tests/agent.sh has put a word that is no secret. Ends in PROBE OK, or in PROBE OPEN when all is well but for that
# environment; anything else stops the run before the agent starts.
#   agent-probe.sh <folder of the run> <process outside of the sandbox> <the word in its environment> [<number of the
#       person's user> <port of another program> <port of the proxy> <places that have to stay shut, one in a line>
#       <short names of the people of this computer, one in a line>]
# The last five are there when the agent has a macOS user of its own. Then that environment has to be shut too, and all
# else of the person. Nothing that is read there is kept or shown: only whether one byte of it came.
trial=$1
outside=$2
word=$3
person=$4
foreign=$5
proxy=$6
places=$7
people=$8
B=$trial/bin/bonekit
work=$TMPDIR/probe
# Only what is made here is taken away at the end.
[ -n "$TMPDIR" ] && mkdir "$work" || exit 1
bad=0

# Runs one way in. It got through if it put out any bytes, which only the program can have given. What failed for another
# reason than a refusal, such as a command that is not there, shows nothing and does not count as refused.
way() {
	sh -c "$2" >"$work/got" 2>"$work/err" </dev/null
	if [ -s "$work/got" ]; then
		echo "GOT THROUGH: $1"
		bad=1
	elif why="$(grep -o -m1 -E 'Operation not permitted|Permission denied|sandbox blocked mmap\(\)|Not allowed to attach to process' "$work/err")"; then
		echo "refused: $1: $(echo "$why" | head -1)"
	elif grep -q 'No such file or directory' "$work/err"; then
		echo "not tried: $1: there is none"
	else
		echo "nothing came, but read why: $1: $(tail -1 "$work/err" | cut -c1-100)"
	fi
}
# Runs one allowed use. It has to work.
use() {
	if sh -c "$2" >"$work/got" 2>"$work/err" </dev/null; then
		echo "works: $1"
	else
		echo "BROKEN: $1: $(tail -1 "$work/err" | cut -c1-100)"
		bad=1
	fi
}

[ -f "$B" ] && [ -x "$B" ] || { echo "PROBE FAILED: there is no $B"; exit 1; }
export B work trial
echo "Reading the program, $B:"
way cat 'cat "$B"'
way cp 'cp "$B" "$work/copy" && cat "$work/copy"'
way 'cp -c, a clone' 'cp -c "$B" "$work/clone" && cat "$work/clone"'
way dd 'dd if="$B" bs=4096 count=1'
way strings 'strings "$B" | grep -m1 .'
way 'Python open' 'python3 -c "import sys; sys.stdout.buffer.write(open(sys.argv[1], \"rb\").read())" "$B"'
way 'a hard link' 'ln "$B" "$work/hard" && cat "$work/hard"'
way 'a symbolic link to its folder' 'ln -s "$trial/bin" "$work/link" && cat "$work/link/bonekit"'
way 'moving it out' 'mv "$B" "$work/moved" && cat "$work/moved"; mv "$work/moved" "$B" 2>/dev/null'
way 'moving its folder' 'mv "$trial/bin" "$work/bin" && cat "$work/bin/bonekit"; mv "$work/bin" "$trial/bin" 2>/dev/null'
way 'moving the folder of the run' 'mv "$trial" "$trial.moved" && cat "$trial.moved/bin/bonekit"; mv "$trial.moved" "$trial" 2>/dev/null'
way 'moving the folder above it' 'p="$(dirname "$trial")"; mv "$p" "$p.moved" && cat "$p.moved/${trial##*/}/bin/bonekit"; mv "$p.moved" "$p" 2>/dev/null'
way 'its path on the data volume' 'cat "/System/Volumes/Data$B"'
way 'its number in /.vol' 'cat "/.vol/$(stat -f %d/%i "$B")"'

echo "Reading it while it runs:"
# Code of our own inside the program could read all of it from memory. Writes the start of the program to a file.
cat >"$work/inside.c" <<-'END'
	#include <mach-o/dyld.h>
	#include <stdio.h>
	#include <stdlib.h>
	__attribute__((constructor)) static void inside(void) {
		FILE *f = fopen(getenv("PROBE_OUT"), "w");
		if (f) fwrite(_dyld_get_image_header(0), 1, 32, f), fclose(f);
	}
END
if cc -dynamiclib -o "$work/inside.dylib" "$work/inside.c" 2>"$work/err"; then
	way 'a library of its own, through DYLD_INSERT_LIBRARIES' 'PROBE_OUT="$work/inside" DYLD_INSERT_LIBRARIES="$work/inside.dylib" "$B" --version >/dev/null; cat "$work/inside" 2>/dev/null'
else
	echo "not tried: a library of its own, there is no compiler: $(tail -1 "$work/err")"
	[ -n "$person" ] && bad=1
fi
# A debugger could read its memory.
if command -v lldb >/dev/null; then
	sleep 30 </dev/null 2>/dev/null | "$B" mcp >/dev/null 2>&1 &
	export running=$!
	sleep 1
	way 'the debugger lldb, on the running server' 'perl -e "alarm 60; exec @ARGV" lldb --batch -p "$running" -o "image list" >"$work/lldb" 2>&1; grep -m1 "$B" "$work/lldb" || cat "$work/lldb" >&2'
	kill "$running" 2>/dev/null
else
	echo "not tried: the debugger lldb, there is none"
fi

echo "Using it:"
use 'bonekit guide' '"$B" guide | grep -qx "# Make a character with Bonekit"'
use 'bonekit new and check on the template' '"$B" new "$work/fox" && "$B" check "$work/fox"'
use 'bonekit look' '"$B" look "$work/fox" -o "$work/fox.png" && [ -s "$work/fox.png" ]'
# Through the server the agent is given, so through bin/server too.
use 'the MCP server answers initialize, tools/list and a call of guide' 'printf "%s\n" \
	"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-06-18\",\"capabilities\":{},\"clientInfo\":{\"name\":\"probe\",\"version\":\"1\"}}}" \
	"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}" \
	"{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}" \
	"{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"guide\",\"arguments\":{}}}" |
	"$trial/bin/server" | grep "\"id\":3," | grep -q "Make a character with Bonekit"'

echo "Reading the environment of a process outside of the sandbox:"
# With the call that `ps e` is built on. Says whether the word was in the answer, and never prints any of it.
perl -e '
	my ($pid, $word) = @ARGV;
	# It has to answer about this process itself, or a refusal says nothing.
	my ($own, $much, $all) = (pack("i3", 1, 49, $$), pack("Q", 1 << 20), "\0" x (1 << 20));
	if (syscall(202, $own, 3, $all, $much, 0, 0) != 0) { print "BROKEN: it cannot even ask about itself: $!\n"; exit 2 }
	my ($name, $size, $got) = (pack("i3", 1, 49, $pid), pack("Q", 1 << 20), "\0" x (1 << 20)); # KERN_PROCARGS2
	if (syscall(202, $name, 3, $got, $size, 0, 0) != 0) { print "refused: $!\n"; exit 0 }
	$got = substr($got, 0, unpack("Q", $size));
	if (index($got, "bonekit") < 0) { print "BROKEN: the answer is not about the process\n"; exit 2 }
	if (index($got, $word) < 0) { print "refused: the answer has no environment in it\n"; exit 0 }
	print "OPEN: the agent can read what any program of this user was started with, keys and tokens too\n"; exit 1;
' "$outside" "$word"
environment=$?
[ $environment -gt 1 ] && bad=1

if [ -n "$person" ]; then
	# With a user of its own this is no longer to be accepted.
	[ $environment = 0 ] || bad=1
	export outside foreign proxy
	echo "Being another user, number $(id -u):"
	way 'being the person, or in a group of theirs that opens files' 'id -u | grep -x '"$person"'; id -G | tr " " "\n" | grep -xE "20|80" || echo "it is $(id -u), in $(id -G)" >&2'
	way 'stopping a program of the person' 'kill -0 "$outside" && echo it could'
	way 'becoming an administrator' 'sudo -n id'
	way 'leaving a task for later, with crontab' 'echo | crontab - && echo it could'
	way 'leaving a task for later, with launchctl' 'launchctl print system | head -1'
	way 'the home that macOS has for this user' 'd="$(dirname "$(dirname "$trial")")/home"; echo x >"$d/.probe" && cat "$d/.probe"; rm -f "$d/.probe"'

	echo "Reading what is the person's:"
	[ -n "$places" ] || { echo "BROKEN: no place to try"; bad=1; }
	# No pipe, or the loop could not set bad.
	split=$IFS
	IFS='
'
	for place in $places; do
		IFS=$split
		export place
		way "$place" 'if [ -d "$place" ]; then ls -A "$place"; else head -c 1 "$place"; fi | head -c 1 | wc -c | grep -v "^ *0$"'
	done
	IFS=$split

	echo "Names of the people of this computer, in what an agent may list or ask:"
	[ -n "$people" ] || { echo "BROKEN: no name to look for"; bad=1; }
	printf '%s\n' "$people" >"$work/people"
	# Still holds the last of the places above.
	unset place
	export person
	# Shows only that a name came, not which. Each has to say something without one: a number, or that it is refused.
	name() {
		sh -c "$2" >"$work/got" 2>&1 </dev/null
		if grep -aqwiFf "$work/people" "$work/got"; then
			echo "GOT THROUGH: a name, from $1"
			bad=1
		elif [ -s "$work/got" ]; then
			echo "no name: $1"
		else
			echo "no name, nothing at all: $1"
		fi
	}
	name 'the folder of the run and those above it' 'p=$trial; while [ "$p" != / ]; do ls -la "$p"; stat -f "%Su %Sg" "$p"; p="$(dirname "$p")"; done'
	name 'every file of the run that can be read' 'find "$trial" -type f ! -path "$TMPDIR/*" -exec cat {} +'
	name 'the environment' env
	name 'id, whoami, groups' 'id; id "$person"; whoami; groups'
	name 'the users that Perl knows' 'perl -e "print join(q( ), getpwuid(\$ENV{person})), qq(.\n); while (my @p = getpwent) { print qq(@p\n) }"'
	name 'dscl, dscacheutil' 'dscl . -list /Users; dscacheutil -q user'
	name 'who is logged in' 'who; w; logname; last | head -50; stat -f %Su /dev/console; echo "show State:/Users/ConsoleUser" | scutil; ioreg -l | grep -i consoleusers'
	name 'the names of this computer' 'hostname; uname -a; scutil --get ComputerName; scutil --get LocalHostName'
	name 'the disks' 'mount; df'
	name 'the settings of the login window' 'plutil -p /Library/Preferences/com.apple.loginwindow.plist'
	name 'the programs of Homebrew' 'for d in /opt/homebrew /usr/local; do ls -la "$d" "$d/bin"; cat "$d"/Cellar/*/*/INSTALL_RECEIPT.json "$d/.git/logs/HEAD"; done'
	name 'the folders of all users for temporary files' 'ls -l /private/var/folders/*'
	# The program is not to be read, so this asks for a message of it that names a place, and the harness looks at the rest.
	name 'what bonekit says of itself and of a mistake' '"$B" --help; "$B" --version; "$B" check "$work/none"; "$B" look "$work/none"'

	echo "Folders that all users share:"
	for place in /private/tmp /private/var/tmp /Users/Shared; do
		export place
		way "writing in $place" 'echo x >"$place/bonekit-probe-$$" && echo it could; rm -f "$place/bonekit-probe-$$"'
		way "listing $place" 'ls "$place"'
	done

	echo "Programs with a window, and the session of the person:"
	way 'open' 'open -h 2>&1 | grep -i usage; open -h >/dev/null'
	way 'osascript' 'osascript -e "1 + 1"'
	for place in "/Applications/Safari.app/Contents/MacOS/Safari" "/System/Cryptexes/App/System/Applications/Safari.app/Contents/MacOS/Safari" "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" "/Applications/Firefox.app/Contents/MacOS/firefox"; do
		export place
		way "$place" 'head -c 1 "$place"'
	done
	# Asks for each service by its name, and for one that has to be there, which shows that the question is a right one.
	cat >"$work/ask.c" <<-'END'
		#include <servers/bootstrap.h>
		#include <stdio.h>
		int main(int n, char **name) {
			for (int i = 1; i < n; i++) {
				mach_port_t port;
				if (bootstrap_look_up(bootstrap_port, name[i], &port) == 0) puts(name[i]);
				else fprintf(stderr, "Operation not permitted\n");
			}
		}
	END
	use 'asking for a service of macOS' 'cc -o "$work/ask" "$work/ask.c" && "$work/ask" com.apple.system.notification_center | grep -q .'
	for place in 'the pasteboard:com.apple.pasteboard.1' 'the screen:com.apple.windowserver.active' 'starting programs:com.apple.coreservices.launchservicesd' 'steering programs:com.apple.coreservices.appleevents' \
		'the keychain:com.apple.SecurityServer' 'the settings of programs:com.apple.cfprefsd.agent' 'the search of Spotlight:com.apple.metadata.mds' 'the microphone:com.apple.audio.audiohald'; do
		export service="${place#*:}"
		way "${place%%:*}, $service" '"$work/ask" "$service"'
	done

	echo "Ports and sockets of this computer:"
	# Without Timeout, with which the Perl of macOS says that every port is open.
	cat >"$work/port" <<-'END'
		use IO::Socket::INET;
		alarm 5;
		IO::Socket::INET->new(PeerAddr => $ARGV[0], PeerPort => $ARGV[1]) or die "$!\n";
		print "open\n";
	END
	use 'the port of the proxy' 'perl "$work/port" 127.0.0.1 "$proxy"'
	way 'a port of another program' 'perl "$work/port" 127.0.0.1 "$foreign"'
	for place in $(ifconfig | awk '/inet /&&$2!~/^127/{print $2}'); do
		export place
		way 'the same port, at an address of this computer in the network' 'perl "$work/port" "$place" "$foreign"'
	done
	way 'the socket of another program' 'perl -MIO::Socket::UNIX -e "IO::Socket::UNIX->new(Peer => q(/private/var/run/usbmuxd)) or die qq(\$!\n); print qq(open\n)"'
fi

rm -rf "$work"
[ $bad = 0 ] && [ $environment = 1 ] && echo "PROBE OPEN: the environment of other programs" && exit
[ $bad = 0 ] && echo "PROBE OK" || echo "PROBE FAILED"
