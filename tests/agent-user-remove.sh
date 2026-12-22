#!/bin/sh
# Takes away what tests/agent-user-make.sh has made: the rule for sudo, the user, its group and its folder. With sudo. It
# says what it will do and asks first, and may be run again. It runs as root and reads nothing from the folder it lies in.
PATH=/usr/bin:/bin:/usr/sbin:/sbin
export PATH
umask 077
NAME=_bonekit_agent
MARK="Agent under test of Bonekit"
PLACE=/private/var/bonekit-agent
RULE=/private/etc/sudoers.d/bonekit-agent
stop() { echo "STOPPED: $1"; exit 1; }
value() { dscl . -read "$1" "$2" 2>/dev/null | sed "1s/^$2://" | tr '\n' ' ' | sed 's/^ *//; s/ *$//'; }
there() { dscl . -read "$1" RecordName >/dev/null 2>&1; }

[ "$(id -u)" = 0 ] || stop "this needs an administrator. Start it with sudo"
for record in "/Users/$NAME" "/Groups/$NAME"; do
	there "$record" && [ "$(value "$record" RealName)" != "$MARK" ] && [ -n "$(value "$record" UniqueID)$(value "$record" PrimaryGroupID)" ] && stop "$record is not from tests/agent-user-make.sh"
done
[ -L "$RULE" ] || { [ -e "$RULE" ] && ! grep -qxF "# $MARK" "$RULE"; } && stop "$RULE is not from tests/agent-user-make.sh"
[ -L "$PLACE" ] || { [ -e "$PLACE" ] && [ "$(stat -f %u "$PLACE")" != 0 ]; } && stop "$PLACE is not from tests/agent-user-make.sh"
id="$(value "/Users/$NAME" UniqueID)"
case "$id" in '' | 4[5-9][0-9]) ;; *) stop "$NAME has the number $id, which tests/agent-user-make.sh does not give" ;; esac

cat <<-TEXT
	This takes away what tests/agent-user-make.sh has made on this Mac:

	  1. The rule for sudo, $RULE
	  2. Every program that still runs as the user $NAME, and its folder for temporary files
	  3. The folder $PLACE, with everything in it
	  4. The user $NAME and the group $NAME

	It changes nothing else. The results of the runs lie in the folders that were given to tests/agent.sh, and stay.

TEXT
printf 'Go on? Type yes: '
read -r answer
[ "$answer" = yes ] || stop "nothing was changed"

rm -f "$RULE" || stop "$RULE could not be taken away"
if [ -n "$id" ]; then
	for turn in 1 2 3 4 5; do
		pkill -9 -U "$id" || break
		sleep 1
	done
	pgrep -U "$id" >/dev/null && stop "programs of $NAME do not end. The rule is gone. Run this again"
	# macOS makes one folder for each user there, /private/var/folders/<two letters>/<letters>.
	find /private/var/folders -mindepth 2 -maxdepth 2 -type d -user "$id" -exec rm -rf {} +
fi
rm -rf "$PLACE" || stop "$PLACE could not be taken away"
for record in "/Users/$NAME" "/Groups/$NAME"; do
	there "$record" && { dscl . -delete "$record" || stop "macOS did not delete $record. Run this again"; }
done
dscacheutil -flushcache
echo
echo "AGENT USER GONE"
