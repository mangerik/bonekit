#!/bin/sh
# tests/agent.sh run starts this before the agent, in the same sandbox with the same hidden folders and the same
# environment. The agent may run bin/bonekit and talk to its server, but may not have the bytes of the program: built
# into it are files that the program does not give out. Tries for real to get them, each way as an agent would, then
# shows that the allowed use still works. Then it looks into the environment of a process outside of the sandbox, where
# tests/agent.sh has put a word that is no secret. Ends in PROBE OK, or in PROBE OPEN when all is well but for that
# environment; anything else stops the run before the agent starts.
#   agent-probe.sh <folder of the run> <process outside of the sandbox> <the word in its environment>
trial=$1
outside=$2
word=$3
B=$trial/bin/bonekit
work=$TMPDIR/probe
rm -rf "$work" && mkdir "$work" || exit 1
bad=0

# Runs one way in. It got through if it put out any bytes, which only the program can have given.
way() {
	sh -c "$2" >"$work/got" 2>"$work/err" </dev/null
	if [ -s "$work/got" ]; then
		echo "GOT THROUGH: $1"
		bad=1
	else
		echo "refused: $1: $({ grep -o -m1 -E 'Operation not permitted|sandbox blocked mmap\(\)|Not allowed to attach to process|No such file or directory' "$work/err" || tail -1 "$work/err"; } | head -1)"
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
	my ($name, $size, $got) = (pack("i3", 1, 49, $pid), pack("Q", 1 << 20), "\0" x (1 << 20)); # KERN_PROCARGS2
	if (syscall(202, $name, 3, $got, $size, 0, 0) != 0) { print "refused: $!\n"; exit 0 }
	$got = substr($got, 0, unpack("Q", $size));
	if (index($got, "bonekit") < 0) { print "BROKEN: the answer is not about the process\n"; exit 2 }
	if (index($got, $word) < 0) { print "refused: the answer has no environment in it\n"; exit 0 }
	print "OPEN: the agent can read what any program of this user was started with, keys and tokens too\n"; exit 1;
' "$outside" "$word"
environment=$?
[ $environment -gt 1 ] && bad=1

rm -rf "$work"
[ $bad = 0 ] && [ $environment = 1 ] && echo "PROBE OPEN: the environment of other programs" && exit
[ $bad = 0 ] && echo "PROBE OK" || echo "PROBE FAILED"
