#!/bin/sh
# Makes the macOS user as which tests/agent.sh lets an agent work, so that it reaches nothing of the person who starts
# it. An administrator runs it once, with sudo, and may run it again: what is there already stays. It says what it will
# do and asks first. tests/agent-user-remove.sh takes all of it away again. See docs/agent-design.md, part 8.
# It runs as root: it trusts nothing but the programs of macOS, and reads nothing from the folder that it lies in.
PATH=/usr/bin:/bin:/usr/sbin:/sbin
export PATH
umask 077
NAME=_bonekit_agent
MARK="Agent under test of Bonekit"
PLACE=/private/var/bonekit-agent
RULES=/private/etc/sudoers.d
RULE=$RULES/bonekit-agent
stop() { echo "STOPPED: $1"; exit 1; }
# One value of a user or a group, whether macOS prints it behind the name or below it.
value() { dscl . -read "$1" "$2" 2>/dev/null | sed "1s/^$2://" | tr '\n' ' ' | sed 's/^ *//; s/ *$//'; }
there() { dscl . -read "$1" RecordName >/dev/null 2>&1; }
set_to() { dscl . -create "$1" "$2" "$3" || stop "macOS did not take $2 of $1. Nothing is lost: run this again, or tests/agent-user-remove.sh"; }

[ "$(id -u)" = 0 ] || stop "this needs an administrator. Start it with sudo"
# The number of the person, not the name, goes into the rule: a name could mean something else there.
person=$SUDO_USER
number=$SUDO_UID
case "$number" in '' | *[!0-9]*) stop "start it with sudo, from the user who runs tests/agent.sh" ;; esac
[ "$number" -ge 501 ] && [ "$(id -u "$person" 2>/dev/null)" = "$number" ] || stop "start it with sudo, from the user who runs tests/agent.sh"

# Nothing of somebody else's under these names is touched. A record without a number is one that this script had only
# begun.
for record in "/Users/$NAME" "/Groups/$NAME"; do
	there "$record" && [ "$(value "$record" RealName)" != "$MARK" ] && [ -n "$(value "$record" UniqueID)$(value "$record" PrimaryGroupID)" ] && stop "there is $record already, and it is not from this script"
done
for path in "$PLACE" "$PLACE/home" "$PLACE/runs"; do
	[ -L "$path" ] || { [ -e "$path" ] && [ ! -d "$path" ]; } && stop "$path is not a folder"
done
[ -e "$PLACE" ] && [ "$(stat -f %u "$PLACE")" != 0 ] && stop "$PLACE is not from this script"
[ -L "$RULE" ] || { [ -e "$RULE" ] && ! grep -qxF "# $MARK" "$RULE"; } && stop "$RULE is not from this script"
[ -d "$RULES" ] && [ ! -L "$RULES" ] && grep -qE '^[#@]includedir[[:space:]]+(/private)?/etc/sudoers\.d/?[[:space:]]*$' /private/etc/sudoers || stop "sudo does not read $RULES on this Mac"

# The number that it has, or the first that no user and no group has.
id="$(value "/Users/$NAME" UniqueID)"
[ -n "$id" ] || id="$(value "/Groups/$NAME" PrimaryGroupID)"
if [ -z "$id" ]; then
	taken=" $({ dscl . -list /Users UniqueID; dscl . -list /Groups PrimaryGroupID; } | awk '{ print $NF }' | tr '\n' ' ') "
	id=450
	while case "$taken" in *" $id "*) true ;; *) false ;; esac; do id=$((id + 1)); done
fi
case "$id" in 4[5-9][0-9]) ;; *) stop "there is no free number for the user from 450 to 499" ;; esac

cat <<-TEXT
	This makes a place on this Mac where an agent can be tested without reaching anything of yours. It will:

	  1. Make the group $NAME and the user $NAME, both with the number $id. The user has no password, so
	     nobody can log in as it. It does not show in the login window, is no administrator, and is in no group of yours.
	  2. Make the folder $PLACE, with a home for that user, and a folder "runs" that belongs to $person.
	  3. Write one rule for sudo, in $RULE:
	     $person may start commands as $NAME without a password. Not as root, and not as anybody else.

	It changes nothing else: no other user, no other rule, not SSH, not the firewall, no setting of macOS.
	What is there already from an earlier time stays. tests/agent-user-remove.sh takes all of it away again.
	macOS may ask whether your terminal may administer this computer. Without that it cannot make the user.

TEXT
printf 'Go on? Type yes: '
read -r answer
[ "$answer" = yes ] || stop "nothing was changed"

# The mark comes first, so that a run that was broken off is known again.
for record in "/Groups/$NAME" "/Users/$NAME"; do
	there "$record" || dscl . -create "$record" || stop "macOS did not make $record. If it asked whether your terminal may administer this computer, allow it and run this again"
done
set_to "/Groups/$NAME" RealName "$MARK"
set_to "/Groups/$NAME" PrimaryGroupID "$id"
set_to "/Groups/$NAME" Password '*'
set_to "/Users/$NAME" RealName "$MARK"
set_to "/Users/$NAME" IsHidden 1
set_to "/Users/$NAME" Password '*'
set_to "/Users/$NAME" UserShell /usr/bin/false
set_to "/Users/$NAME" NFSHomeDirectory "$PLACE/home"
set_to "/Users/$NAME" PrimaryGroupID "$id"
set_to "/Users/$NAME" UniqueID "$id"
dscl . -delete "/Users/$NAME" AuthenticationAuthority 2>/dev/null
dscacheutil -flushcache
[ "$(id -u "$NAME")" = "$id" ] && [ "$(id -g "$NAME")" = "$id" ] || stop "macOS does not know the user yet. Run this again"
case " $(id -G "$NAME") " in *" 20 "* | *" 80 "*) stop "macOS put $NAME into the group staff or admin. The rule was not written. Run tests/agent-user-remove.sh" ;; esac

# The home belongs to root, so that the agent leaves nothing in it for later. Each run gets an empty one of its own.
mkdir -p "$PLACE/home" "$PLACE/runs" &&
	chown 0:0 "$PLACE" && chmod 755 "$PLACE" &&
	chown "0:$id" "$PLACE/home" && chmod 750 "$PLACE/home" &&
	chown "$number:$id" "$PLACE/runs" && chmod 750 "$PLACE/runs" || stop "the folders in $PLACE"

# Checked before sudo can see it: a file with a dot in its name is not read. A broken rule would shut everybody out.
new=$RULES/bonekit-agent.new
rm -f "$new"
printf '# %s\n# %s. Made by tests/agent-user-make.sh, taken away by tests/agent-user-remove.sh.\n#%s ALL=(%s) NOPASSWD: ALL\n' "$MARK" "$person may start commands as $NAME, and as nobody else" "$number" "$NAME" >"$new" &&
	chown 0:0 "$new" && chmod 440 "$new" && visudo -cqf "$new" && mv -f "$new" "$RULE" || { rm -f "$new"; stop "the rule for sudo is not right and was not written"; }
visudo -cq || { rm -f "$RULE"; stop "sudo does not take its rules with the new one, which was taken away again"; }

# As the person, and without the password that was typed for this script.
[ "$(cd / && sudo -n -u "#$number" sudo -k -n -u "$NAME" /usr/bin/id -un </dev/null)" = "$NAME" ] || stop "the user is there, but $person cannot start a command as it"
echo
echo "AGENT USER READY: $NAME, number $id. tests/agent.sh uses it from now on."
