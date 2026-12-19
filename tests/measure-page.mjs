// Measures the demo pages in a real Chrome window: download, time to the first frame, time between frames while playing,
// and whether it stands still while it is out of view.
//   tools/build-page.sh && tools/build-web-page.sh && node tests/measure-page.mjs [runs, 3 by default] [godot] [player]
// Measures both demo pages, the one with Godot and the one with the player, or only the one that is named.
// Needs Node 22 or newer and Chrome. Leave the Mac alone while it runs, with the window in view: a covered window is
// not drawn. Chrome starts with an empty profile, and the server compresses like GitHub Pages does.
import { chrome, serve, wait } from './browser.mjs';

const runs = Number(process.argv.find((a) => /^\d+$/.test(a)) ?? 3);
const server = await serve({ '/': new URL('../target/page/', import.meta.url).pathname });
const { address } = server;
// [name, address, the files that the server packs before it is asked]
const PAGES = {
	godot: ['', ['play/index.js', 'play/index.wasm', 'play/index.pck']],
	player: ['web/', ['player/bonekit.js', 'player/bonekit.wasm', ...['kirana', 'oren', 'gupala', 'jalak', 'naga', 'raka'].map((id) => `characters/${id}.bonekit`)]],
};
const chosen = Object.keys(PAGES).filter((name) => process.argv.includes(name));

// Runs in the page before its own scripts: keeps the length of every frame and the work in it.
const watch = () => {
	const raf = requestAnimationFrame.bind(window);
	window.frames_ = [];
	window.requestAnimationFrame = (step) => raf((now) => {
		const begin = performance.now();
		step(now);
		window.frames_.push([now, performance.now() - begin]);
	});
};

async function run(which, name, size, scale, mbit) {
	const [path, files] = PAGES[which];
	for (const file of files) await (await fetch(address + path + file)).arrayBuffer();
	let received = 0;
	const outside = new Set();
	const { call, read, close } = await chrome(['--window-position=0,0', `--window-size=${size}`], (method, params) => {
		if (method === 'Network.loadingFinished') received += params.encodedDataLength;
		if (method === 'Network.requestWillBeSent' && !/^(data|blob):/.test(params.request.url) && !params.request.url.startsWith(address)) outside.add(params.request.url);
		if (method === 'Runtime.exceptionThrown') console.log('  EXCEPTION', params.exceptionDetails.text);
	});
	try {
		const key = (type, code, key, number) => call('Input.dispatchKeyEvent', { type, code, key, windowsVirtualKeyCode: number });
		if (mbit) await call('Network.emulateNetworkConditions', { offline: false, latency: 50, downloadThroughput: mbit * 125000, uploadThroughput: mbit * 125000 });
		if (scale) await call('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: scale, mobile: true });
		await call('Page.addScriptToEvaluateOnNewDocument', { source: `(${watch})()` });
		await call('Page.navigate', { url: address + path });
		if (which === 'player') {
			// Starts by itself: counted from the moment the page is asked for.
			const first = await read(`new Promise((done) => {
				const look = () => (document.querySelector('.playing') ? done([performance.now(), performance.getEntriesByType('navigation')[0].domContentLoadedEventEnd]) : setTimeout(look, 5));
				look();
				setTimeout(done, 60000, [NaN]);
			})`);
			const early = received;
			await read(`new Promise((done) => { const look = async () => { const { cast } = await import('./page.js').catch(() => import('/web/page.js')); cast.size === 6 ? done() : setTimeout(look, 50); }; look(); setTimeout(done, 60000); })`);
			const all = await read('performance.now()');
			await wait(200);
			console.log(`${which}, ${name}: ${(early / 1e6).toFixed(2)} MB until the first frame, ${(first[0] / 1000).toFixed(2)} s after the page was asked for; all six ${(received / 1e6).toFixed(2)} MB, ${(all / 1000).toFixed(2)} s${outside.size ? `, FROM OTHER SITES: ${[...outside]}` : ''}`);
			if (mbit) return;
			await wait(3000);
		} else {
			await wait(mbit ? 3000 : 1500);
			const before = received;
			const first = await read(`new Promise((done) => {
				const begin = performance.now();
				new MutationObserver(() => document.querySelector('.playing') && done(performance.now() - begin)).observe(document.querySelector('#stage'), { attributes: true });
				document.querySelector('.start button').click();
				setTimeout(done, 60000, NaN);
			})`);
			console.log(`${which}, ${name}: page ${(before / 1e6).toFixed(2)} MB, demo ${((received - before) / 1e6).toFixed(2)} MB, first frame ${(first / 1000).toFixed(2)} s after the click${outside.size ? `, FROM OTHER SITES: ${[...outside]}` : ''}`);
			if (mbit || !first) return;
		}
		// Half a minute of play: each character runs, jumps and attacks.
		await wait(1000);
		await read('frames_.length = 0');
		for (let who = 1; who <= 6; who++) {
			for (const type of ['keyDown', 'keyUp']) await key(type, `Digit${who}`, `${who}`, 48 + who);
			await wait(800);
			const [code, number] = who % 2 ? ['ArrowRight', 39] : ['ArrowLeft', 37];
			await key('keyDown', 'ShiftLeft', 'Shift', 16);
			await key('keyDown', code, code, number);
			for (const [c, k, n] of [['KeyX', 'x', 88], ['Space', ' ', 32], ['KeyX', 'x', 88]]) {
				await wait(900);
				await key('keyDown', c, k, n);
				await wait(100);
				await key('keyUp', c, k, n);
			}
			await key('keyUp', code, code, number);
			await key('keyUp', 'ShiftLeft', 'Shift', 16);
			await wait(1200);
		}
		const frames = await read('frames_');
		// Out of view the demo stands still, and goes on when it is back.
		const during = async (top) => {
			await read(`scrollTo(0, ${top})`);
			await wait(500);
			await read('frames_.length = 0');
			await wait(1000);
			return read('frames_.length');
		};
		const [away, back] = [await during('document.body.scrollHeight'), await during(0)];
		if (away > 0 || back < 10) process.exitCode = 1;
		console.log(`  ${away > 0 || back < 10 ? 'FAIL' : 'ok'}: ${away} frames in a second out of view, ${back} back in view`);
		const order = (list) => list.sort((a, b) => a - b);
		const at = (list, part) => list[Math.min(list.length - 1, Math.floor(list.length * part))].toFixed(1);
		const gaps = order(frames.slice(1).map(([now], i) => now - frames[i][0]));
		const work = order(frames.map(([, ms]) => ms));
		const seconds = (frames.at(-1)[0] - frames[0][0]) / 1000;
		console.log(`  ${gaps.length} frames, ${(gaps.length / seconds).toFixed(1)} per second, 99% under ${at(gaps, 0.99)} ms, longest ${at(gaps, 1)} ms, over 25 ms: ${gaps.filter((g) => g > 25).length}; work per frame: median ${at(work, 0.5)} ms, 99% under ${at(work, 0.99)} ms`);
		console.log(`  ${await read(`(() => {
			const c = document.querySelector('canvas'), gl = document.createElement('canvas').getContext('webgl2');
			return navigator.userAgent.match(/Chrome\\/[\\d.]+/) + ', page ' + innerWidth + 'x' + innerHeight + ' at ' + devicePixelRatio + 'x, canvas ' + c.width + 'x' + c.height + ', GPU ' + gl.getParameter(gl.getExtension('WEBGL_debug_renderer_info').UNMASKED_RENDERER_WEBGL);
		})()`)}`);
	} finally {
		await close();
	}
}

for (const which of chosen.length ? chosen : Object.keys(PAGES)) {
	for (let i = 0; i < runs; i++) {
		await run(which, 'desktop', '1920,1080');
		await run(which, 'phone width', '600,1000', 3);
	}
	await run(which, 'desktop, 20 Mbit/s', '1920,1080', 0, 20);
}
server.close();
