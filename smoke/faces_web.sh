#!/bin/bash
# faces_web.sh <bonekit>: angry, laugh, sneeze and dizzy of every example in Godot and in the player for web pages, by the rule of tests/README.md. In a clone whose player is built; GODOT is the program.
b=$1; X=$PWD; here=$(cd "$(dirname "$0")" && pwd); O=$X/out-faces; mkdir -p $O all; list=
# With raka, whose pictures are not kept.
for c in characters/{_mascot,kirana,oren,gupala,jalak,naga,raka} crates/moves/tests/faces/*; do n=_$(basename $c | tr -d _); cp -R $c all/$n; k=0; for m in angry laugh sneeze dizzy; do $b move all/$n $m >said 2>&1 && k=$((k+1)) || echo "     $n cannot $m: $(head -c 300 said | tr '\n' ' ')"; done; $b build all/$n -o $O/$n.bonekit >said 2>&1 || { cat said; echo "WRONG $n does not build"; exit 1; }; echo "ok    $n has $k of them"; list+="'$n', "; done
# The games of these are checked elsewhere; here it is every clip at four moments.
sed -i.was 's/if path.get_file() != "_fades.bonekit":.*/if false:/' tests/pictures.gd; sed -i.was "s/\[\.\.\.CAST, '_fades', '_ghost'\]/[${list%, }]/; s/if (id === '_fades') continue;.*/continue;/; s/await behaviour(stage);//" tests/player/check.js; git diff --stat -- tests
$GODOT --headless --path godot --import >log 2>&1; $GODOT --path godot --rendering-method gl_compatibility --fixed-fps 60 -s ../tests/pictures.gd -- $O $O/_*.bonekit 2>&1 | tail -5
cp $here/faces_web.mjs tests/; node tests/faces_web.mjs $O; r=$?; rm -f $O/_raka*; exit $r
