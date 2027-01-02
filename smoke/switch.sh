#!/bin/bash -e
# switch.sh <program> <name>: the new part of `bonekit new`. Before 0.1.0-alpha.6 it has to be refused.
. smoke/config; at="$RUNNER_TEMP/$2-new"; mkdir -p "$at"
if [ -z "$SWITCH" ]; then
	if "$1" new "$at/light" --switch >/dev/null 2>&1; then echo "an old program knows --switch"; exit 1; fi
	echo "this version does not know --switch, as expected"; exit
fi
for what in switch loader; do
	"$1" new "$at/$what" "--$what"
	"$1" build "$at/$what" -o "$at/out"
	"$1" check "$at/$what"
done
"$1" build characters/_switch -o "$at/out"
[ "$( (sha256sum "$at/out/_switch.bonekit" 2>/dev/null || shasum -a 256 "$at/out/_switch.bonekit") | cut -d' ' -f1 | tr -d '\\')" = "$SWITCH" ]
echo "the switch has the same bytes as the one built on the Mac: $SWITCH"
