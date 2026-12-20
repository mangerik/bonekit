// Measures the demo page with the player in Chrome on an Android phone: time to the first character and to all six, and
// the frames while playing.
//   tools/build-page.sh && node tests/measure-phone-page.mjs [runs, 3 by default]
// Needs Node 22 or newer and adb. The page comes from this computer through the cable, so loading says nothing about a
// network. It drives itself and sends its numbers back, and nobody looks into Chrome from outside, because that would show
// the other tabs too. Its own tab closes at the end. Nothing is published. With more than one phone connected, name one in
// ANDROID_SERIAL.
import { execFileSync } from 'node:child_process';
import { cpSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { serve } from './browser.mjs';

const runs = Number(process.argv[2] ?? 3);
const root = new URL('../target/', import.meta.url).pathname;
const copy = `${root}phone-page/`;

// Runs in the page before its own scripts.
const measure = async (runs) => {
	const frames = [];
	const raf = requestAnimationFrame.bind(window);
	window.requestAnimationFrame = (step) => raf((now) => {
		const begin = performance.now();
		step(now);
		const took = performance.now() - begin;
		// The page has two stages, and both may draw in one frame.
		if (frames.at(-1)?.[0] === now) frames.at(-1)[1] += took;
		else frames.push([now, took]);
	});
	const wait = (ms) => new Promise((done) => setTimeout(done, ms));
	const send = (what) => fetch('/result', { method: 'POST', body: JSON.stringify(what) });
	const until = async (there) => { while (!await there()) await wait(5); return performance.now(); };
	const run = Number(new URLSearchParams(location.search).get('run'));
	await send({ opened: run });
	const first = await until(() => document.querySelector('.playing'));
	const { cast } = await import('/page.js');
	const all = await until(() => cast.size === 6);
	// Or the screen may go dark meanwhile.
	await navigator.wakeLock?.request('screen').catch(() => {});
	await wait(4000);
	const key = (type, code) => dispatchEvent(new KeyboardEvent(type, { code }));
	frames.length = 0;
	// Half a minute of play, as in measure-page.mjs: each character runs, jumps and attacks.
	for (let who = 1; who <= 6; who++) {
		for (const type of ['keydown', 'keyup']) key(type, `Digit${who}`);
		await wait(800);
		const way = who % 2 ? 'ArrowRight' : 'ArrowLeft';
		key('keydown', 'ShiftLeft');
		key('keydown', way);
		for (const code of ['KeyX', 'Space', 'KeyX']) {
			await wait(900);
			key('keydown', code);
			await wait(100);
			key('keyup', code);
		}
		key('keyup', way);
		key('keyup', 'ShiftLeft');
		await wait(1200);
	}
	const played = frames.slice();
	const canvas = document.querySelector('#stage canvas');
	const gl = document.createElement('canvas').getContext('webgl2');
	await send({
		run, first, all, frames: played, hidden: document.hidden, calm: matchMedia('(prefers-reduced-motion: reduce)').matches,
		about: `${navigator.userAgent.match(/Chrome\/[\d.]+/)}, page ${innerWidth}x${innerHeight} at ${devicePixelRatio}x, canvas ${canvas.width}x${canvas.height}, GPU ${gl.getParameter(gl.getExtension('WEBGL_debug_renderer_info').UNMASKED_RENDERER_WEBGL)}`,
	});
	// Never two pages in the history of this tab, or it may not close itself.
	if (run < runs) location.replace(`?run=${run + 1}`);
	else window.close();
};

rmSync(copy, { recursive: true, force: true });
cpSync(`${root}page/`, copy, { recursive: true, filter: (file) => file !== `${root}page/godot` });
const html = readFileSync(`${copy}index.html`, 'utf8');
writeFileSync(`${copy}index.html`, html.replace('<head>', `<head><script>(${measure})(${runs})</script>`));

let opened = false, ended;
const end = new Promise((done) => { ended = done; });
const server = await serve({ '/': copy }, (path, body) => {
	const got = JSON.parse(body);
	if (got.opened) { opened = true; return; }
	const order = (list) => list.sort((a, b) => a - b);
	const at = (list, part) => list[Math.min(list.length - 1, Math.floor(list.length * part))].toFixed(1);
	const gaps = order(got.frames.slice(1).map(([now], i) => now - got.frames[i][0]));
	const work = order(got.frames.map(([, ms]) => ms));
	const seconds = (got.frames.at(-1)[0] - got.frames[0][0]) / 1000;
	console.log(`run ${got.run}: first character ${(got.first / 1000).toFixed(2)} s after the page was asked for, all six ${(got.all / 1000).toFixed(2)} s${got.hidden ? ', HIDDEN' : ''}${got.calm ? ', WITH REDUCED MOTION' : ''}`);
	console.log(`  ${gaps.length} frames, ${(gaps.length / seconds).toFixed(1)} per second, median ${at(gaps, 0.5)} ms, 99% under ${at(gaps, 0.99)} ms, longest ${at(gaps, 1)} ms, over 12.5 ms: ${gaps.filter((g) => g > 12.5).length}, over 25 ms: ${gaps.filter((g) => g > 25).length}; work per frame: median ${at(work, 0.5)} ms, 99% under ${at(work, 0.99)} ms, longest ${at(work, 1)} ms`);
	console.log(`  ${got.about}`);
	if (got.run === runs) ended(true);
});
const port = new URL(server.address).port;
const adb = (...args) => execFileSync('adb', args, { encoding: 'utf8' });
adb('reverse', `tcp:${port}`, `tcp:${port}`);
try {
	adb('shell', 'am', 'start', '--user', '0', '-a', 'android.intent.action.VIEW', '-d', `http://localhost:${port}/?run=1`, '-p', 'com.android.chrome');
	setTimeout(() => opened || ended(false), 20000).unref();
	setTimeout(ended, runs * 90000, false).unref();
	if (!await end) {
		console.log(opened ? 'PAGE FAILED: no numbers came back' : 'PAGE FAILED: Chrome did not open the page; it may show something of its own first');
		process.exitCode = 1;
	}
} finally {
	adb('reverse', '--remove', `tcp:${port}`);
	server.close();
}
