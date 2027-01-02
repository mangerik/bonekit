// safari.mjs <address> <picture>: the page in the program Safari itself, over its own driver. Says what WebGL it has, whether the switch is drawn, and whether a click switches it.
import { spawn, execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
const [address, picture] = process.argv.slice(2), wait = (ms) => new Promise((done) => setTimeout(done, ms));
const driver = spawn('safaridriver', ['-p', '4455'], { stdio: 'inherit' }); await wait(2000);
const ask = async (method, path, body) => { const r = await fetch(`http://127.0.0.1:4455${path}`, { method, body: body && JSON.stringify(body) }); const v = (await r.json()).value; if (v?.error) throw new Error(`${path}: ${v.error}: ${v.message}`); return v; };
let failed = 0; const expect = (ok, what, detail) => { console.log(`${ok ? 'ok   ' : 'FAIL '} Safari: ${what}${ok ? '' : `: ${JSON.stringify(detail)}`}`); if (!ok) failed++; };
try {
	const made = await ask('POST', '/session', { capabilities: { alwaysMatch: { browserName: 'safari' } } }), s = `/session/${made.sessionId}`;
	console.log('Safari', made.capabilities.browserVersion);
	const run = (script) => ask('POST', `${s}/execute/sync`, { script, args: [] });
	const shot = async (name) => writeFileSync(`${picture}-safari-${name}.png`, Buffer.from(await ask('GET', `${s}/screenshot`), 'base64'));
	await ask('POST', `${s}/url`, { url: address });
	const look = `const v = document.querySelector('bonekit-view'), g = document.createElement('canvas').getContext('webgl2'), d = g?.getExtension('WEBGL_debug_renderer_info');
		return { view: !!v, character: !!v?.character, state: v?.character?.state, visible: document.visibilityState, webgl2: !!g, renderer: g && g.getParameter(d ? d.UNMASKED_RENDERER_WEBGL : g.RENDERER), lost: g?.isContextLost(), box: v?.getBoundingClientRect(), checked: document.querySelector('input')?.checked, opacity: getComputedStyle(document.querySelector('input')).opacity };`;
	for (const t of [2, 8, 15]) { await wait(t === 2 ? 2000 : t === 8 ? 6000 : 7000); console.log(`after ${t} s`, JSON.stringify(await run(look))); }
	await shot('off'); const off = await ask('GET', `${s}/screenshot`), at = (await run(look)).box;
	if (at) await ask('POST', `${s}/actions`, { actions: [{ type: 'pointer', id: 'm', parameters: { pointerType: 'mouse' }, actions: [{ type: 'pointerMove', duration: 0, x: Math.round(at.x + at.width / 2), y: Math.round(at.y + at.height / 2) }, { type: 'pointerDown', button: 0 }, { type: 'pause', duration: 80 }, { type: 'pointerUp', button: 0 }, { type: 'pause', duration: 60 }, { type: 'pointerMove', duration: 0, x: 3, y: 3 }] }] });
	await wait(2500); const now = await run(look); await shot('on'); console.log(JSON.stringify(now));
	expect(now.character, 'the drawing has loaded', now); expect(now.checked, 'a click switches it on', now); expect(await ask('GET', `${s}/screenshot`) !== off, 'and the page looks different');
	// What is really painted: more than black, white and grey.
	try { execFileSync('screencapture', ['-x', `${picture}-safari-screen.png`]); } catch {}
	await ask('DELETE', s);
} catch (e) { console.log('FAIL ', e.message); failed++; } finally { driver.kill(); }
process.exit(failed ? 1 : 0);
