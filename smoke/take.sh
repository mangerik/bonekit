#!/bin/bash -e
# take.sh <program> <name>: takes a finished component, as the guide says it: a folder of one's own, build, check.
at="$RUNNER_TEMP/$2-take"; mkdir -p "$at"
"$1" new "$at/light" --from switch
for f in drawing.svg character.toml use.html drawn.css; do [ -s "$at/light/$f" ] || { echo "$f is missing"; exit 1; }; done
grep -q 'src="light.bonekit"' "$at/light/use.html" || { cat "$at/light/use.html"; exit 1; }
"$1" build "$at/light" -o "$at/site"
"$1" check "$at/light"
[ -s "$at/site/light.bonekit" ]
"$1" new "$at/switch" --from switch >/dev/null
"$1" build "$at/switch" -o "$at/site"
cmp "$at/site/switch.bonekit" components/switch/switch.bonekit
echo "the switch is byte for byte the one of the repository"
if "$1" new "$at/old" --from egg >"$at/said" 2>&1; then echo "--from egg was not refused"; exit 1; fi
cat "$at/said"
[ "$(wc -l <"$at/said" | tr -d ' ')" = 1 ] && grep -q '"egg" is gone\. "switch" does the same job: --from switch' "$at/said" || { echo "--from egg says something else"; exit 1; }
[ ! -e "$at/old" ] || { echo "--from egg made a folder"; exit 1; }
