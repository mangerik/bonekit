// Measures the demo page in a real Chrome window: download, time to the first frame, time between frames while playing,
// and whether it stands still while it is out of view.
//   tools/build-page.sh && node tests/measure-page.mjs [runs, 3 by default]
// Needs Node 22 or newer and Chrome. Leave the Mac alone while it runs, with the window in view: a covered window is
// not drawn. Chrome starts with an empty profile, and the server compresses like GitHub Pages does.
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { extname, join, normalize } from 'node:path';
import { gzipSync } from 'node:zlib';

const root = new URL('../target/page/', import.meta.url).pathname;
const chrome = process.env.CHROME ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.svg': 'image/svg+xml', '.webp': 'image/webp', '.mp4': 'video/mp4' };
const packed = {};
const server = createServer((request, response) => {
	let path = normalize(new URL(request.url, 'http://x').pathname);
	if (path.endsWith('/')) path += 'index.html';
	try {
		const type = types[extname(path)] ?? 'application/octet-stream';
		const zip = !/image\/webp|video/.test(type);
		const body = packed[path] ??= zip ? gzipSync(readFileSync(join(root, path))) : readFileSync(join(root, path));
		response.writeHead(200, { 'content-type': type, 'content-length': body.length, ...(zip && { 'content-encoding': 'gzip' }) }).end(body);
	} catch { response.writeHead(404).end(); }
}).listen(0, '127.0.0.1');
await new Promise((done) => server.once('listening', done));
const address = `http://127.0.0.1:${server.address().port}/`;
for (const file of ['index.js', 'index.wasm', 'index.pck']) await (await fetch(`${address}play/${file}`)).arrayBuffer();

const wait = (ms) => new Promise((done) => setTimeout(done, ms));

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

async function run(name, size, scale, mbit) {
	const profile = mkdtempSync(join(tmpdir(), 'bonekit-page-'));
	const browser = spawn(chrome, [`--user-data-dir=${profile}`, '--no-first-run', '--no-default-browser-check', '--disable-extensions',
		'--remote-debugging-port=0', '--window-position=0,0', `--window-size=${size}`, 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
	try {
		const port = await new Promise((done) => browser.stderr.on('data', (text) => { const at = /127\.0\.0\.1:(\d+)/.exec(text); if (at) done(at[1]); }));
		const tab = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === 'page');
		const socket = new WebSocket(tab.webSocketDebuggerUrl);
		await new Promise((done) => { socket.onopen = done; });
		const open = new Map();
		let id = 0, received = 0;
		const outside = new Set();
		socket.onmessage = ({ data }) => {
			const message = JSON.parse(data);
			open.get(message.id)?.(message.result);
			if (message.method === 'Network.loadingFinished') received += message.params.encodedDataLength;
			if (message.method === 'Network.requestWillBeSent' && !/^(data|blob):/.test(message.params.request.url) && !message.params.request.url.startsWith(address)) outside.add(message.params.request.url);
			if (message.method === 'Runtime.exceptionThrown') console.log('  EXCEPTION', message.params.exceptionDetails.text);
		};
		const call = (method, params = {}) => new Promise((done) => { open.set(++id, done); socket.send(JSON.stringify({ id, method, params })); });
		const read = async (expression) => (await call('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true, userGesture: true })).result.value;
		const key = (type, code, key, number) => call('Input.dispatchKeyEvent', { type, code, key, windowsVirtualKeyCode: number });
		await Promise.all([call('Network.enable'), call('Page.enable'), call('Runtime.enable')]);
		if (mbit) await call('Network.emulateNetworkConditions', { offline: false, latency: 50, downloadThroughput: mbit * 125000, uploadThroughput: mbit * 125000 });
		if (scale) await call('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: scale, mobile: true });
		await call('Page.addScriptToEvaluateOnNewDocument', { source: `(${watch})()` });
		await call('Page.navigate', { url: address });
		await wait(mbit ? 3000 : 1500);
		const before = received;
		const first = await read(`new Promise((done) => {
			const begin = performance.now();
			new MutationObserver(() => document.querySelector('.playing') && done(performance.now() - begin)).observe(document.querySelector('#stage'), { attributes: true });
			document.querySelector('.start button').click();
			setTimeout(done, 60000, NaN);
		})`);
		console.log(`${name}: page ${(before / 1e6).toFixed(2)} MB, demo ${((received - before) / 1e6).toFixed(2)} MB, first frame ${(first / 1000).toFixed(2)} s after the click${outside.size ? `, FROM OTHER SITES: ${[...outside]}` : ''}`);
		if (mbit || !first) return;
		// Twenty seconds of play: each character runs, jumps and attacks.
		await wait(1000);
		await read('frames_.length = 0');
		for (let who = 1; who <= 4; who++) {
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
		browser.kill();
		await new Promise((done) => browser.once('exit', done));
		rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
	}
}

for (let i = 0; i < Number(process.argv[2] ?? 3); i++) {
	await run('desktop', '1920,1080');
	await run('phone width', '600,1000', 3);
}
await run('desktop, 20 Mbit/s', '1920,1080', 0, 20);
server.close();
