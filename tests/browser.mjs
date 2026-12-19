// What the checks in a browser share: a small server that compresses like GitHub Pages does, and Chrome under control.
import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { extname, join, normalize } from 'node:path';
import { gzipSync } from 'node:zlib';

export const wait = (ms) => new Promise((done) => setTimeout(done, ms));

const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.wasm': 'application/wasm', '.svg': 'image/svg+xml', '.webp': 'image/webp', '.woff2': 'font/woff2', '.png': 'image/png', '.mp4': 'video/mp4' };

// `folders` maps the beginning of an address to a folder, the longest one first. `post` gets what a page sends back.
export async function serve(folders, post) {
	const packed = {};
	const server = createServer(async (request, response) => {
		let path = normalize(new URL(request.url, 'http://x').pathname);
		if (request.method === 'POST') {
			const parts = [];
			for await (const part of request) parts.push(part);
			post(path, Buffer.concat(parts));
			return response.writeHead(204).end();
		}
		if (path.endsWith('/')) path += 'index.html';
		try {
			const type = types[extname(path)] ?? 'application/octet-stream';
			const zip = !/image\/(webp|png)|font|video/.test(type);
			const start = Object.keys(folders).find((f) => path.startsWith(f));
			const read = () => readFileSync(join(folders[start], path.slice(start.length)));
			const body = packed[path] ??= zip ? gzipSync(read()) : read();
			response.writeHead(200, { 'content-type': type, 'content-length': body.length, ...(zip && { 'content-encoding': 'gzip' }) }).end(body);
		} catch { response.writeHead(404).end(); }
	}).listen(0, '127.0.0.1');
	await new Promise((done) => server.once('listening', done));
	return { address: `http://127.0.0.1:${server.address().port}/`, close: () => { server.closeAllConnections(); server.close(); } };
}

const places = [process.env.CHROME, '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', '/usr/bin/google-chrome', '/usr/bin/chromium'];

// Chrome with an empty profile and one tab. `on` gets its events.
export async function chrome(flags, on = () => {}) {
	const profile = mkdtempSync(join(tmpdir(), 'bonekit-page-'));
	const browser = spawn(places.find((p) => p && existsSync(p)), [`--user-data-dir=${profile}`, '--no-first-run', '--no-default-browser-check', '--disable-extensions',
		'--remote-debugging-port=0', ...flags, 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
	const close = async () => {
		const gone = browser.exitCode === null && new Promise((done) => browser.once('exit', done));
		browser.kill();
		await gone;
		rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
	};
	try {
		const port = await new Promise((done, failed) => {
			browser.stderr.on('data', (text) => { const at = /127\.0\.0\.1:(\d+)/.exec(text); if (at) done(at[1]); });
			browser.once('exit', (code) => failed(new Error(`Chrome ends with ${code}`)));
		});
		const tab = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === 'page');
		const socket = new WebSocket(tab.webSocketDebuggerUrl);
		await new Promise((done) => { socket.onopen = done; });
		const open = new Map();
		let id = 0;
		socket.onmessage = ({ data }) => {
			const message = JSON.parse(data);
			if (message.id) open.get(message.id)(message.result);
			else on(message.method, message.params);
		};
		const call = (method, params = {}) => new Promise((done) => { open.set(++id, done); socket.send(JSON.stringify({ id, method, params })); });
		const read = async (expression) => (await call('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true, userGesture: true })).result.value;
		await Promise.all([call('Network.enable'), call('Page.enable'), call('Runtime.enable')]);
		return { call, read, close };
	} catch (error) {
		await close();
		throw error;
	}
}
