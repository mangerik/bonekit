// The place where an editor that was built for the tests looks for a newer version, with a key of its own that is worth
// nothing. No released program knows this key or this address. For check.mjs, and by itself:
//   node tests/update/server.mjs keys                       the two public keys, for BONEKIT_UPDATE_KEYS
//   node tests/update/server.mjs serve <folder> <version>   gives out the files in there as a release, until it is ended
import { createHash, createPrivateKey, createPublicKey, sign } from 'node:crypto';
import { readFileSync, readdirSync } from 'node:fs';
import { createServer } from 'node:http';
import { basename, join } from 'node:path';

export const PORT = 28617;
const key = (n) => createPrivateKey({ key: Buffer.concat([Buffer.from('302e020100300506032b657004220420', 'hex'), Buffer.alloc(32, n)]), format: 'der', type: 'pkcs8' });
const open = (key) => Buffer.from(createPublicKey(key).export({ format: 'jwk' }).x, 'base64url').toString('hex');
export const OURS = key(1), SPARE = key(2), OTHER = key(3);
export const KEYS = `${open(OURS)} ${open(SPARE)}`;

const FORM = 'bonekit-update 1\n';
export const signed = (body, by = OURS) => `${FORM}${sign(null, Buffer.from(FORM + body), by).toString('hex')}\n${body}`;
/** What tools/update.mjs writes. files: name to bytes. */
export function describe(version, files, by) {
	const each = Object.entries(files).map(([name, bytes]) => [name, { bytes: bytes.length, sha256: createHash('sha256').update(bytes).digest('hex') }]);
	return signed(`${JSON.stringify({ version, files: Object.fromEntries(each) }, null, '\t')}\n`, by);
}

/** `state.text` is the description, `state.files` what lies at the release. `state.odd(request, response)` can do it another way. */
export async function serve(state) {
	state.asked = [];
	const server = createServer((request, response) => {
		state.asked.push({ url: request.url, headers: request.headers });
		if (state.odd?.(request, response)) return;
		if (request.url === '/update.txt') return void response.end(state.text);
		const file = state.files?.[basename(request.url)];
		if (!file || !request.url.startsWith('/releases/v')) return void response.writeHead(404).end('nothing here');
		const from = Number(/^bytes=(\d+)-$/.exec(request.headers.range ?? '')?.[1] ?? 0);
		response.writeHead(from ? 206 : 200, { 'content-length': file.length - from });
		// Slowly, when it is asked for: bytes for each tenth of a second.
		if (!state.slow) return void response.end(file.subarray(from));
		let at = from;
		const piece = () => {
			if (response.destroyed) return;
			if (at >= file.length) return void response.end();
			response.write(file.subarray(at, (at += state.slow)));
			setTimeout(piece, 100);
		};
		piece();
	});
	await new Promise((done, failed) => server.once('error', failed).listen(PORT, '127.0.0.1', done));
	return server;
}

if (process.argv[1] && import.meta.filename === process.argv[1]) {
	const [what, folder, version] = process.argv.slice(2);
	if (what === 'keys') console.log(KEYS);
	else {
		const files = Object.fromEntries(readdirSync(folder).filter((f) => /^bonekit-editor-/.test(f)).map((f) => [f, readFileSync(join(folder, f))]));
		const state = { files, text: describe(version, files), slow: Number(process.env.SLOW ?? 0) };
		state.odd = (request) => void console.log(request.method, request.url);
		await serve(state);
		console.log(`${version} at ${PORT}: ${Object.keys(files).join(' ')}`);
	}
}
