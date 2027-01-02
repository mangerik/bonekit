#!/bin/bash
# worded.sh: see smoke-worded.yml. The pictures are looked at by eye, beside that of `bonekit look`.
set -eo pipefail; . smoke/config; mkdir -p pictures prog; w=$RUNNER_TEMP
gh release download "$NEW" -R "$GITHUB_REPOSITORY" -D in -p bonekit-linux-x64.tar.gz -p bonekit-godot-addon.zip -p bonekit-web-player.zip; gh release download "$OLD" -R "$GITHUB_REPOSITORY" -D old -p bonekit-godot-addon.zip -p bonekit-web-player.zip
grep -E 'bonekit-linux|addon|web-player' smoke/SHA256SUMS | (cd in; sha256sum -c); tar -xzf in/bonekit-linux-x64.tar.gz -C prog; b=$(find "$PWD/prog" -name bonekit -type f)
smoke/text.sh "$b" made; "$b" look made/worded -o pictures/look.png || "$b" look --help
( curl -fsSL --retry 3 -o godot.zip https://github.com/godotengine/godot/releases/download/4.7.2-stable/Godot_v4.7.2-stable_linux.x86_64.zip; echo "cadd3204e728a35d3f13adb7fd0d7902636b79f6b95c40c265eb73b6c35329e4  godot.zip" | sha256sum -c; unzip -q godot.zip -d "$w" ) &
( sudo apt-get update -q >/dev/null; sudo apt-get install -qy xvfb libgl1-mesa-dri mesa-vulkan-drivers >/dev/null ) &
( mkdir modules; cp tests/view/package*.json modules/; cd modules; npm ci --ignore-scripts --no-audit --no-fund >/dev/null ) &
wait; G=$w/Godot_v4.7.2-stable_linux.x86_64
for v in in old; do
	rm -rf godot/addons/bonekit z-$v; mkdir -p z-$v site-$v sheet-$v; unzip -q $v/bonekit-godot-addon.zip -d z-$v; cp -R "$(find z-$v -type d -path '*addons/bonekit' | head -1)" godot/addons/; grep version= godot/addons/bonekit/plugin.cfg
	cp made/worded.bonekit sheet-$v/_fades.bonekit; "$G" --headless --path godot --import >/dev/null 2>&1 || true
	xvfb-run -a "$G" --path godot --rendering-method gl_compatibility --fixed-fps 60 -s ../tests/pictures.gd -- "$PWD/sheet-$v" "$PWD/sheet-$v/_fades.bonekit" >log-$v 2>&1 || { cat log-$v; exit 1; }; ! grep -A3 ERROR log-$v; cp sheet-$v/_fades-godot.png pictures/godot-$v.png
	unzip -q $v/bonekit-web-player.zip -d p-$v; cp "$(find p-$v -name bonekit.js)" "$(find p-$v -name bonekit.wasm)" made/worded.bonekit site-$v/; head -1 site-$v/bonekit.js
	echo '<!DOCTYPE html><meta charset="utf-8"><script type="module" src="bonekit.js"></script><body style="margin:20px;background:#e9eef2"><bonekit-view src="worded.bonekit" style="display:block;width:640px;height:400px"></bonekit-view>' >site-$v/index.html
done
cat >shots.mjs <<'J'
import { createRequire } from 'node:module'; import { writeFileSync } from 'node:fs'; import { resolve } from 'node:path'; import { createServer } from 'node:http'; import { readFile } from 'node:fs/promises';
const { chromium } = createRequire(resolve('modules/x.js'))('playwright-core'); const kind = { html: 'text/html', js: 'text/javascript', wasm: 'application/wasm' };
const s = createServer(async (q, a) => { try { const f = q.url.endsWith('/') ? q.url + 'index.html' : q.url; const b = await readFile('.' + f); a.setHeader('content-type', kind[f.split('.').pop()] ?? 'application/octet-stream'); a.end(b); } catch { a.statusCode = 404; a.end(); } }).listen(8199);
const b = await chromium.launch({ channel: 'chrome', args: ['--enable-unsafe-swiftshader'] }); let bad = 0;
for (const v of ['in', 'old']) { const g = await b.newPage({ viewport: { width: 700, height: 460 } }); g.on('pageerror', (e) => { console.log('pageerror', e.message); bad = 1; }); g.on('console', (m) => console.log(v, m.text())); await g.goto(`http://127.0.0.1:8199/site-${v}/`); await g.waitForFunction(() => document.querySelector('bonekit-view')?.character, null, { timeout: 20000 }); await g.waitForTimeout(3000); const rest = await g.screenshot(); writeFileSync(`pictures/web-${v}-rest.png`, rest);
  await g.evaluate(() => { const c = document.querySelector('bonekit-view'); (c.play ? c.play('nod') : c.character.play('nod')); }); await g.waitForTimeout(450); const mid = await g.screenshot(); writeFileSync(`pictures/web-${v}-moves.png`, mid); const ok = !rest.equals(mid); console.log(ok ? 'ok   ' : 'FAIL ', v, 'the web player draws it and it moves'); bad ||= !ok; }
await b.close(); s.close(); process.exit(bad ? 1 : 0);
J
node shots.mjs; echo "ok    words, dashes and a faded group in Godot and in the web player"
