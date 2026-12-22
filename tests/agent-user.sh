#!/bin/sh
# Tries tests/agent-user-make.sh and tests/agent-user-remove.sh without an administrator, on a Mac that is only made up:
# copies of both, with their folders moved into a new empty one, and with stand-ins for dscl and the other programs that
# need root. Nothing of the real Mac is changed. What only the real one can show, the probe of tests/agent.sh run shows.
# Ends in AGENT USER OK
set -u
cd "$(dirname "$0")/.." || exit 1
T="$(cd "$(mktemp -d /tmp/bonekit-user.XXXXXX)" && pwd -P)" || exit 1
case "$T" in /private/tmp/bonekit-user.*) ;; *) echo "AGENT USER FAILED: no folder to work in"; exit 1 ;; esac
trap 'rm -rf "$T"' EXIT
fail() { echo "AGENT USER FAILED: $1"; [ -e "$T/out" ] && cat "$T/out"; exit 1; }
mkdir -p "$T/bin" "$T/records/Users/other" "$T/records/Groups/other" "$T/etc/sudoers.d" "$T/var/folders/aa/theirs" "$T/var/folders/aa/its"
echo 450 >"$T/records/Users/other/UniqueID"
echo 451 >"$T/records/Groups/other/PrimaryGroupID"
echo '#includedir /private/etc/sudoers.d' >"$T/etc/sudoers"
for script in make remove; do
	sed -e "s,^PATH=.*,PATH=$T/bin:/usr/bin:/bin:/usr/sbin:/sbin," -e "s,/private/var/,$T/var/,g" -e "s,/private/etc/,$T/etc/,g" "tests/agent-user-$script.sh" >"$T/$script" || exit 1
	grep -qE '/private/(var|etc)/' "$T/$script" && fail "a real folder is left in the copy"
done
stand_in() { { echo '#!/bin/sh'; echo "T='$T'"; cat; } >"$T/bin/$1" && chmod +x "$T/bin/$1"; }
stand_in dscl <<'END'
shift
what=$1 record=$T/records$2
case "$what" in
-create) mkdir -p "$record" && { [ $# = 2 ] || printf '%s\n' "$4" >"$record/$3"; } ;;
-read)
	[ -d "$record" ] || exit 56
	[ "$3" = RecordName ] && exit
	[ -f "$record/$3" ] || { echo "No such key: $3" >&2; exit 0; }
	case "$(cat "$record/$3")" in *' '*) printf '%s:\n %s\n' "$3" "$(cat "$record/$3")" ;; *) echo "$3: $(cat "$record/$3")" ;; esac
	;;
-list) for one in "$record"/*; do [ -f "$one/$3" ] && echo "$(basename "$one")   $(cat "$one/$3")"; done ;;
-delete) if [ $# = 2 ]; then rm -r "$record"; else rm "$record/$3"; fi ;;
esac
END
stand_in id <<'END'
its=$T/records/Users/_bonekit_agent
case "$*" in
-u) echo "${FAKE_ROOT-0}" ;;
"-u _bonekit_agent") cat "$its/UniqueID" ;;
"-G _bonekit_agent") echo "$(cat "$its/UniqueID") ${FAKE_GROUP-61}" ;;
"-g _bonekit_agent") cat "$its/PrimaryGroupID" ;;
"-u somebody") echo 501 ;;
*) exit 1 ;;
esac
END
# Root owns what the scripts ask about.
echo 'echo 0' | stand_in stat
# Alone it looks at the rules of the whole Mac. The rule itself is checked by the real one.
stand_in visudo <<'END'
[ $# = 1 ] && exit "${FAKE_BROKEN-0}"
exec /usr/sbin/visudo "$@"
END
stand_in sudo <<'END'
grep -qx '#501 ALL=(_bonekit_agent) NOPASSWD: ALL' "$T/etc/sudoers.d/bonekit-agent" && echo _bonekit_agent
END
stand_in find <<'END'
[ "$*" = "$T/var/folders -mindepth 2 -maxdepth 2 -type d -user 452 -exec rm -rf {} +" ] && rm -r "$T/var/folders/aa/its"
END
for one in chown dscacheutil; do echo true | stand_in $one; done
for one in pkill pgrep; do echo false | stand_in $one; done
state() { (cd "$T" && { /usr/bin/find records etc var | sort; /usr/bin/find records etc -type f | sort | xargs cat; } | shasum); }
# go <script> <answer> <what its last line has to say>
go() { echo "$2" | SUDO_USER=somebody SUDO_UID=501 sh "$T/$1" >"$T/out" 2>&1; tail -1 "$T/out" | grep -qF -- "$3" || fail "$1 did not end in: $3"; }
# stays <what is tried> <script> <what its last line has to say>: it has to stop, and change nothing
stays() { before="$(state)"; go "$2" yes "$3"; [ "$before" = "$(state)" ] || fail "$1 changed something"; echo "ok    $1"; }

first="$(state)"
go make no "nothing was changed"
[ "$first" = "$(state)" ] || fail "make changed something without a yes"
echo "ok    without a yes nothing is changed"
export FAKE_ROOT=501
stays "without an administrator" make "needs an administrator"
unset FAKE_ROOT
its=$T/records/Users/_bonekit_agent
rule=$T/etc/sudoers.d/bonekit-agent
mkdir "$its" && echo 499 >"$its/UniqueID"
stays "a user of that name from somebody else, make" make "not from this script"
stays "a user of that name from somebody else, remove" remove "not from tests/agent-user-make.sh"
rm "$its/UniqueID"
go make yes "AGENT USER READY: _bonekit_agent, number 452"
echo "ok    makes the user after a broken-off start, with the first number that no user and no group has"
[ "$(cat "$its/Password") $(cat "$its/IsHidden") $(cat "$its/UserShell")" = '* 1 /usr/bin/false' ] || fail "the user could log in, or shows"
[ "$(sed '/^# /d' "$rule")" = '#501 ALL=(_bonekit_agent) NOPASSWD: ALL' ] && [ "$(ls "$T/etc/sudoers.d")" = bonekit-agent ] || fail "it is not the one rule"
[ "$(/usr/bin/stat -f %Sp "$T/var/bonekit-agent" "$T/var/bonekit-agent/home" "$T/var/bonekit-agent/runs" "$rule" | tr "\n" " ")" = "drwxr-xr-x drwxr-x--- drwxr-x--- -r--r----- " ] || fail "the rights of the folders or of the rule"
echo "ok    no password, not shown, one rule, the rights"
made="$(state)"
go make yes "AGENT USER READY: _bonekit_agent, number 452"
[ "$made" = "$(state)" ] || fail "the second time changed something"
echo "ok    the second time changes nothing"
export FAKE_BROKEN=1
go make yes "taken away again"
[ -z "$(ls "$T/etc/sudoers.d")" ] || fail "a rule that sudo does not take was left"
unset FAKE_BROKEN
echo "ok    a rule that sudo does not take is taken away again"
rm -r "$its"
export FAKE_GROUP=80
go make yes "Run tests/agent-user-remove.sh"
[ -z "$(ls "$T/etc/sudoers.d")" ] || fail "an administrator got the rule"
unset FAKE_GROUP
echo "ok    no rule for a user that macOS makes an administrator"
go make yes "AGENT USER READY"
go remove yes "AGENT USER GONE"
[ -e "$T/var/folders/aa/its" ] && fail "its folder for temporary files is left"
mkdir "$T/var/folders/aa/its"
[ "$first" = "$(state)" ] || fail "remove left something, or took too much"
go remove yes "AGENT USER GONE"
[ "$first" = "$(state)" ] || fail "remove, the second time, changed something"
echo "ok    remove leaves all as it was, also the second time"
echo '#501 ALL=(ALL) ALL' >"$rule"
stays "a rule from somebody else, make" make "not from this script"
stays "a rule from somebody else, remove" remove "not from tests/agent-user-make.sh"
rm "$rule"
ln -s "$T/etc" "$T/var/bonekit-agent"
stays "a link in place of the folder, make" make "is not a folder"
stays "a link in place of the folder, remove" remove "not from tests/agent-user-make.sh"
echo "AGENT USER OK"
