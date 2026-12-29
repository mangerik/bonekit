// What `bonekit-ai update` does with the server of server.mjs, and with a stand-in for the editor. Started by tests/update.sh.
import assert from 'node:assert/strict';
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { after, before, beforeEach, test } from 'node:test';
import { setTimeout as wait } from 'node:timers/promises';
import { KEYS, OTHER, PORT, SPARE, describe, serve, signed } from './server.mjs';

const program = resolve(process.argv[2]);
const mac = process.platform === 'darwin';
const FILE = mac ? `bonekit-editor-macos-${process.arch === 'arm64' ? 'arm64' : 'intel'}.dmg` : 'bonekit-editor-linux-x64.tar.gz';
const NEW = '9.0.0-alpha.2';
const own = /^version = "(.*)"/m.exec(readFileSync('crates/ai/Cargo.toml', 'utf8'))[1];
const top = realpathSync(mkdtempSync(join(tmpdir(), 'bonekit-update-')));
const state = {}, children = new Set();
let server, real, settings, editor, number = 0;

/** A stand-in for the editor: it says its version, and when it is started it writes that down. */
function standIn(folder, version) {
	const programs = mac ? join(folder, 'Bonekit Editor.app/Contents/MacOS') : folder;
	mkdirSync(programs, { recursive: true });
	const editor = join(programs, 'bonekit-editor');
	writeFileSync(editor, `#!/bin/sh\n[ "$1" != --version ] || { echo "bonekit-editor ${version}"; exit; }\necho "${version}" >"$BONEKIT_AI_SETTINGS/started"\n`, { mode: 0o755 });
	const mark = mac ? join(programs, '../Resources/update.txt') : join(folder, 'update.txt');
	mkdirSync(dirname(mark), { recursive: true });
	writeFileSync(mark, `${FILE}\n`);
	if (!mac) return editor;
	// Without a place in the Dock, and never in front of the person's windows.
	const info = Object.entries({ CFBundleExecutable: 'bonekit-editor', CFBundleIdentifier: 'io.github.mangerik.bonekit-editor', CFBundlePackageType: 'APPL' }).map(([k, v]) => `<key>${k}</key><string>${v}</string>`);
	writeFileSync(join(programs, '../Info.plist'), `<?xml version="1.0"?><plist version="1.0"><dict>${info.join('')}<key>LSUIElement</key><true/></dict></plist>`);
	execFileSync('codesign', ['--force', '--sign', '-', join(folder, 'Bonekit Editor.app')], { stdio: 'pipe' });
	return editor;
}
/** The file of a release with such a stand-in. */
function pack(version, name = version) {
	const folder = join(top, `pack-${name}`), out = join(top, `${name}-${FILE}`);
	if (mac) {
		standIn(folder, version);
		execFileSync('hdiutil', ['create', '-quiet', '-ov', '-srcfolder', folder, '-fs', 'HFS+', out]);
	} else {
		standIn(join(folder, 'bonekit-editor-linux-x64'), version);
		execFileSync('tar', ['-czf', out, '-C', folder, 'bonekit-editor-linux-x64']);
	}
	return readFileSync(out);
}

function start(...words) {
	const child = spawn(program, ['update', ...words], { env: { ...process.env, BONEKIT_AI_SETTINGS: settings }, stdio: ['pipe', 'pipe', 'inherit'] });
	children.add(child);
	const lines = [];
	createInterface(child.stdout).on('line', (line) => lines.push(JSON.parse(line)));
	const ended = new Promise((done) => child.once('close', (code, signal) => done({ code, signal, lines })));
	const until = async (event) => {
		for (let n = 0; n < 1000; n++, await wait(20)) if (lines.find((l) => l.event === event)) return;
		assert.fail(`no ${event}: ${JSON.stringify(lines)}`);
	};
	return { child, lines, ended, until };
}
async function once(...words) {
	const { code, lines } = await start(...words, editor).ended;
	const last = lines.at(-1);
	assert.equal(code, last?.event === 'error' ? 1 : 0, JSON.stringify(lines));
	return last;
}
const refused = async (error, ...words) => assert.equal((await once(...words)).error, error);
const kept = () => (existsSync(join(settings, 'update')) ? readdirSync(join(settings, 'update')).filter((f) => f !== 'fetching.lock').sort() : []);
const target = `${NEW}-${FILE}`;

before(async () => {
	real = pack(NEW);
	server = await serve(state);
});
beforeEach(() => {
	settings = join(top, String(++number));
	mkdirSync(settings);
	editor = standIn(join(settings, 'a place'), '0.0.1');
	Object.assign(state, { files: { [FILE]: real }, text: describe(NEW, { [FILE]: real }), odd: null, slow: 0, asked: [] });
});
after(() => {
	for (const child of children) child.kill('SIGKILL');
	server?.closeAllConnections();
	server?.close();
	rmSync(top, { recursive: true, force: true });
});

test('it says that it was built for the tests', () => {
	assert.match(spawnSync(program, ['--version']).stdout.toString(), /for tests: asks http:\/\/127\.0\.0\.1:28617/);
});

test('it finds a newer version, and says nothing about the person', async () => {
	assert.deepEqual(await once('look'), { event: 'news', version: NEW, bytes: real.length, here: false, trouble: null });
	assert.deepEqual(state.asked.map((a) => [a.url, Object.keys(a.headers).sort()]), [['/update.txt', ['host']]]);
	assert.equal((await once('known')).version, NEW);
	assert.equal(state.asked.length, 1);
	// The other key counts as much.
	state.text = describe('9.0.1', { [FILE]: real }, SPARE);
	assert.equal((await once('look')).version, '9.0.1');
});

test('the same or an older version is no news, and takes back what was said', async () => {
	await once('look');
	for (const version of ['0.0.9', '0.1.0-alpha.1', own]) {
		state.text = describe(version, { [FILE]: real });
		assert.equal((await once('look')).event, 'no_news', version);
		assert.equal((await once('known')).event, 'no_news', version);
	}
	await refused('no_news', 'fetch');
});

test('what is not signed by us is refused, and what was known stays', async () => {
	await once('look');
	const good = state.text;
	for (const text of [describe('9.9.9', { [FILE]: real }, OTHER), good.replace(NEW, '9.0.0-alpha.3'), good.slice(0, -9), '<!doctype html>', '', signed('{"version":"../../x","files":{}}')]) {
		state.text = text;
		await refused('not_from_bonekit', 'look');
	}
	state.text = 'x'.repeat(100_000);
	await refused('not_from_bonekit', 'look');
	assert.equal((await once('known')).version, NEW);
	// Changed on the disk: it is not believed there either.
	const file = join(settings, 'update/description.txt');
	writeFileSync(file, good.replace(NEW, '9.0.0-alpha.3'));
	assert.equal((await once('known')).event, 'no_news');
});

test('no answer, a wrong one or another address', async () => {
	for (const status of [404, 500]) {
		state.odd = (_, response) => response.writeHead(status).end('x');
		await refused('unreachable', 'look');
	}
	state.odd = (request) => { request.socket.destroy(); return true; };
	await refused('unreachable', 'look');
	for (const place of ['http://127.0.0.1:1/update.txt', `http://localhost:${PORT}/update.txt`, 'https://example.com/update.txt', 'https://release-assets.githubusercontent.com/x', `http://127.0.0.1:${PORT}@example.com/`]) {
		state.odd = (_, response) => response.writeHead(302, { location: place }).end();
		await refused('wrong_address', 'look');
	}
	// Round and round.
	state.odd = (request, response) => response.writeHead(302, { location: `http://127.0.0.1:${PORT}${request.url}` }).end();
	await refused('unreachable', 'look');
});

test('it fetches, and goes on after a line that was cut and after a hard end', async () => {
	await once('look');
	let cut = Math.floor(real.length / 3);
	state.odd = (request, response) => {
		response.writeHead(200, { 'content-length': real.length });
		response.write(real.subarray(0, cut), () => setTimeout(() => response.destroy(), 100));
		return true;
	};
	await refused('unreachable', 'fetch');
	assert.equal(readFileSync(join(settings, 'update', `${target}.part`)).length, cut);
	Object.assign(state, { odd: null, slow: Math.ceil(real.length / 30), asked: [] });
	const broken = start('fetch', editor);
	while (!broken.lines.some((l) => l.bytes > cut)) await wait(20);
	broken.child.kill('SIGKILL');
	await broken.ended;
	assert.deepEqual(kept(), [`${target}.part`, 'description.txt']);
	state.slow = 0;
	const { lines } = await start('fetch', editor).ended;
	assert.deepEqual(lines.at(-1), { event: 'fetched', version: NEW });
	assert.ok(lines[0].bytes > cut && lines[0].of === real.length, JSON.stringify(lines[0]));
	assert.equal(state.asked[0].headers.range, `bytes=${cut}-`);
	assert.deepEqual(state.asked.flatMap((a) => Object.keys(a.headers)).filter((h) => !['host', 'range'].includes(h)), []);
	assert.deepEqual(readFileSync(join(settings, 'update', target)), real);
	assert.equal((await once('known')).here, true);
	// It is there: nobody is asked again.
	state.asked = [];
	assert.equal((await once('fetch')).event, 'fetched');
	assert.equal(state.asked.length, 0);
	// A server that knows no beginning in the middle.
	rmSync(join(settings, 'update', target));
	writeFileSync(join(settings, 'update', `${target}.part`), 'something else');
	state.odd = (_, response) => { response.writeHead(200, { 'content-length': real.length }).end(real); return true; };
	assert.equal((await once('fetch')).event, 'fetched');
});

test('a file with another sum or size is thrown away', async () => {
	await once('look');
	const other = Buffer.from(real);
	other[other.length >> 1] ^= 1;
	for (const file of [other, Buffer.concat([real, Buffer.from('x')])]) {
		state.odd = (_, response) => { response.end(file); return true; };
		await refused('wrong_file', 'fetch');
		assert.deepEqual(kept(), ['description.txt']);
	}
	state.odd = (_, response) => { response.end(real.subarray(1)); return true; };
	await refused('unreachable', 'fetch');
	state.odd = (_, response) => response.writeHead(302, { location: 'https://example.com/x' }).end();
	rmSync(join(settings, 'update', `${target}.part`));
	await refused('wrong_address', 'fetch');
	assert.deepEqual(kept(), ['description.txt']);
});

test('a line that says nothing any more counts as cut', async () => {
	await once('look');
	state.odd = (_, response) => { response.writeHead(200, { 'content-length': real.length }); response.write(real.subarray(0, 100)); return true; };
	const began = Date.now();
	await refused('unreachable', 'fetch');
	assert.ok(Date.now() - began < 25000);
});

test('two windows do not fetch at once', async () => {
	await once('look');
	state.slow = Math.ceil(real.length / 10);
	const first = start('fetch', editor);
	await first.until('fetching');
	await refused('already_fetching', 'fetch');
	assert.equal((await first.ended).lines.at(-1).event, 'fetched');
});

test('a folder that may not be written to, and a full disk', async (t) => {
	chmodSync(settings, 0o500);
	await refused('cannot_keep', 'look');
	chmodSync(settings, 0o700);
	const small = join(top, 'small');
	mkdirSync(small);
	const image = join(top, 'small.dmg');
	// Too small for one of these files.
	const size = Math.max(600, Math.floor(real.length / 1024 / 2));
	const large = Buffer.alloc(size * 1024 * 3, 7);
	const opened = mac
		? spawnSync('sh', ['-c', `hdiutil create -quiet -size ${size}k -fs HFS+ -volname small "${image}" && hdiutil attach -quiet -nobrowse -mountpoint "${small}" "${image}"`])
		: spawnSync('sudo', ['-n', 'mount', '-t', 'tmpfs', '-o', `size=${size}k,mode=777`, 'tmpfs', small]);
	if (opened.status !== 0) return t.skip('no small disk can be made here');
	try {
		Object.assign(state, { files: { [FILE]: large }, text: describe(NEW, { [FILE]: large }) });
		settings = small;
		await once('look');
		await refused('disk_full', 'fetch');
		assert.equal((await once('known')).here, false);
	} finally {
		mac ? spawnSync('hdiutil', ['detach', '-force', small]) : spawnSync('sudo', ['-n', 'umount', small]);
	}
});

const version = () => execFileSync(editor, ['--version']).toString().trim();
const fetched = async () => { await once('look'); assert.equal((await once('fetch')).event, 'fetched'); };
const tell = () => join(settings, 'tell.txt');
const only = () => assert.deepEqual(readdirSync(join(settings, 'a place')).sort(), mac ? ['Bonekit Editor.app'] : ['bonekit-editor', 'update.txt']);

test('it takes the place of the old one and starts it', async () => {
	await fetched();
	const run = start('install', editor, tell());
	await run.until('ready');
	assert.equal(version(), 'bonekit-editor 0.0.1');
	run.child.stdin.write('{"go":true}\n');
	await wait(300);
	assert.equal(version(), 'bonekit-editor 0.0.1', 'the editor is still open');
	run.child.stdin.end();
	assert.equal((await run.ended).code, 0);
	assert.equal(version(), `bonekit-editor ${NEW}`);
	assert.equal(readFileSync(tell(), 'utf8'), `done\n${NEW}\n`);
	for (let n = 0; n < 200 && !existsSync(join(settings, 'started')); n++) await wait(50);
	assert.equal(readFileSync(join(settings, 'started'), 'utf8').trim(), NEW);
	only();
	assert.deepEqual(kept(), []);
});

test('without the word, or with a hard end, the old one stays', async () => {
	await fetched();
	for (const how of ['no word', 'hard end']) {
		const run = start('install', editor, tell());
		await run.until('ready');
		how === 'no word' ? run.child.stdin.end() : run.child.kill('SIGKILL');
		await run.ended;
		assert.equal(version(), 'bonekit-editor 0.0.1');
		assert.equal(existsSync(tell()), false);
		// What a hard end leaves is gone after the next one.
		if (how === 'no word') only();
	}
	const run = start('install', editor, tell());
	await run.until('ready');
	run.child.stdin.end('{"go":true}\n');
	assert.equal((await run.ended).code, 0);
	assert.equal(version(), `bonekit-editor ${NEW}`);
	only();
});

test('what cannot be installed is said before anything is changed', async () => {
	await fetched();
	const file = join(settings, 'update', target);
	const install = async (error) => {
		const { code, lines } = await start('install', editor, tell()).ended;
		assert.deepEqual([code, lines.at(-1).error], [1, error], JSON.stringify(lines));
		assert.equal(version(), 'bonekit-editor 0.0.1');
	};
	const place = join(settings, 'a place');
	chmodSync(place, 0o500);
	assert.match((await once('known')).trouble, /may not change/);
	await install('cannot_replace');
	chmodSync(place, 0o700);
	// Damaged since it was fetched.
	writeFileSync(file, Buffer.alloc(real.length));
	await install('wrong_file');
	assert.equal(existsSync(file), false);
	// Signed by us, and still not an editor that is what it says.
	const other = pack('9.0.0-alpha.1', 'other');
	Object.assign(state, { files: { [FILE]: other }, text: describe(NEW, { [FILE]: other }) });
	await fetched();
	await install('does_not_start');
	only();
	const none = Buffer.from('no archive at all');
	Object.assign(state, { files: { [FILE]: none }, text: describe(NEW, { [FILE]: none }) });
	await fetched();
	await install('cannot_keep');
	only();
});

test('a copy that is not from a release is only told', async () => {
	rmSync(mac ? join(dirname(editor), '../Resources/update.txt') : join(dirname(editor), 'update.txt'));
	assert.deepEqual(await once('look'), { event: 'news', version: NEW, bytes: null, here: false, trouble: null });
	await refused('no_news', 'fetch');
	const { lines } = await start('install', editor, tell()).ended;
	assert.equal(lines.at(-1).error, 'no_news');
});

test('tools/update.mjs writes what the editor reads, and only with a key that it knows', async () => {
	const folder = join(top, 'release'), key = join(top, 'key.pem'), out = join(settings, 'update.txt');
	mkdirSync(folder);
	writeFileSync(join(folder, FILE), real);
	const make = (by) => {
		writeFileSync(key, by.export({ type: 'pkcs8', format: 'pem' }));
		return spawnSync('node', ['tools/update.mjs', folder, NEW, out], { env: { ...process.env, BONEKIT_UPDATE_KEY: key, BONEKIT_UPDATE_KEYS: KEYS, BONEKIT_UPDATE_FILES: FILE } }).status;
	};
	assert.equal(make(OTHER), 1);
	assert.equal(make(SPARE), 0);
	state.text = readFileSync(out);
	assert.equal((await once('look')).bytes, real.length);
});
