// What `bonekit-ai` does with the fake gateway of tests/gateway/. Started by tests/ai.sh.
// With an archive of the agent it tries that one too, see agent.mjs.
// Between the two stands a relay that writes down what goes over the line, so that it can be compared.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { createServer, request as ask } from 'node:http';
import { networkInterfaces, tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { after, before, beforeEach, test } from 'node:test';
import { setTimeout as wait } from 'node:timers/promises';

const program = resolve(process.argv[2]);
const marker = 'the purple heron forgets its umbrella';
const archive = process.argv[3] && resolve(process.argv[3]);
const target = new URL('../../target/', import.meta.url).pathname;
mkdirSync(target, { recursive: true });
// A real agent works far away from this repository, and has nothing of the person above it.
const folder = realpathSync(mkdtempSync(archive ? join(tmpdir(), 'bonekit-ai-') : join(target, 'ai-test-')));
let fake, gateway, relay, address, printed = '', settings, number = 0;
const children = new Set();
// Every request that has gone to the gateway, and what the relay does with the next ones.
let sent = [], lose = () => false, change = null;
// What the last command has said about earlier runs, before its own line.
let settled = [];

const order = async (path, body) => (await fetch(`${gateway}/fake/${path}`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) })).json();

// Starts the program with settings of its own. Never without them: that would be the real place for passwords.
function start(...words) {
	const child = spawn(program, words, { env: { ...process.env, BONEKIT_AI_SETTINGS: settings }, stdio: ['pipe', 'pipe', 'pipe'] });
	children.add(child);
	const lines = [], waiting = [];
	for (const stream of [child.stdout, child.stderr]) stream.on('data', (text) => { printed += text; });
	createInterface(child.stdout).on('line', (line) => (waiting.length ? waiting.shift()(JSON.parse(line)) : lines.push(JSON.parse(line))));
	const ended = new Promise((done) => child.once('close', done));
	return {
		child, ended,
		next: () => (lines.length ? Promise.resolve(lines.shift()) : Promise.race([new Promise((done) => waiting.push(done)), wait(20000, undefined, { ref: false }).then(() => assert.fail(`no line from ${words}`))])),
		say: (line) => child.stdin.write(`${typeof line === 'string' ? line : JSON.stringify(line)}\n`),
	};
}
async function once(event, ...words) {
	const running = start(...words);
	let line = await running.next();
	for (settled = []; line.event === 'settled'; line = await running.next()) settled.push(line);
	assert.equal(line.event, event, JSON.stringify(line));
	assert.equal(await running.ended, event === 'error' ? 1 : 0);
	return line;
}
const refused = async (error, ...words) => assert.equal((await once('error', ...words)).error, error);
const available = async () => (await once('account', 'account')).credits.available;

async function signIn(account = `a${++number}`, credits = 1000) {
	const running = start('sign-in', '--label', 'a test');
	const code = await running.next();
	assert.equal(code.event, 'code', JSON.stringify(code));
	await order('account', { account, credits });
	await order('approve', { user_code: code.user_code, account });
	const done = await running.next();
	assert.equal(done.event, 'signed_in', JSON.stringify(done));
	assert.equal(await running.ended, 0);
	return done;
}
async function run(cap = 100, ...more) {
	const running = start('run', 'fake-small', 'new', '--cap', String(cap), ...more);
	const ready = await running.next();
	assert.equal(ready.event, 'ready', JSON.stringify(ready));
	const finish = async (result = 'done', check = true) => {
		running.say({ finish: result, check });
		const done = await running.next();
		assert.equal(await running.ended, done.event === 'error' ? 1 : 0);
		return done;
	};
	return { ...running, ...ready, finish };
}
const words = (more) => JSON.stringify({ model: 'fake-small', stream: true, messages: [{ role: 'user', content: marker }], ...more });
const call = ({ address, secret }, body = words(), headers = { authorization: `Bearer ${secret}` }) =>
	fetch(`${address}/v1/chat/completions`, { method: 'POST', signal: AbortSignal.timeout(20000), headers: { 'content-type': 'application/json', ...headers }, body });
const token = () => JSON.parse(readFileSync(join(settings, 'token.json'), 'utf8')).token;
const settle = (gateway) => { settings = join(folder, String(++number)); mkdirSync(settings); if (gateway) writeFileSync(join(settings, 'settings.json'), JSON.stringify({ gateway })); };

before(async () => {
	fake = spawn(process.execPath, [new URL('../gateway/fake.mjs', import.meta.url).pathname], { stdio: ['ignore', 'pipe', 'inherit'] });
	gateway = await new Promise((done) => createInterface(fake.stdout).once('line', done));
	fake.stdout.resume();
	relay = createServer(async (request, response) => {
		const parts = [];
		for await (const part of request) parts.push(part);
		const body = Buffer.concat(parts), one = { method: request.method, url: request.url, headers: request.headers, raw: request.rawHeaders, body: body.toString(), answer: [] };
		sent.push(one);
		if (change) return change(response);
		const on = ask(gateway + request.url, { method: request.method, headers: request.headers }, (answer) => {
			if (lose(one)) { answer.resume(); return request.socket.destroy(); }
			response.writeHead(answer.statusCode, answer.headers);
			answer.on('data', (piece) => { one.answer.push(piece); response.write(piece); });
			answer.on('end', () => response.end());
			answer.on('error', () => response.destroy());
		});
		on.on('error', () => response.destroy());
		on.end(body);
	}).listen(0, '127.0.0.1');
	await new Promise((done) => relay.once('listening', done));
	address = `http://127.0.0.1:${relay.address().port}`;
});
beforeEach(async () => {
	await order('switch', {});
	await order('switch', { interval: 1 });
	[sent, lose, change] = [[], () => false, null];
	settle(address);
});
after(() => {
	// After a test that has failed some may still wait for a line.
	for (const child of children) child.kill('SIGKILL');
	fake?.kill();
	relay?.closeAllConnections();
	relay?.close();
	// The folder that this test has made.
	rmSync(folder, { recursive: true, force: true });
});

test('without a gateway in the settings nothing is there yet', async () => {
	settle(null);
	for (const words of [['account'], ['sign-in'], ['sign-out'], ['usage'], ['run', 'fake-small', 'new', '--cap', '5']]) await refused('not_available', ...words);
	settle('http://gateway.example');
	await refused('bad_settings', 'account');
	assert.equal(sent.length, 0);
});

test('a sign-in is kept, used again, and ended', async () => {
	await refused('signed_out', 'account');
	const done = await signIn();
	assert.equal(done.kept_in, 'file');
	assert.match(done.note, /only you can read/);
	const kept = join(settings, 'token.json');
	if (process.platform !== 'win32') assert.equal(statSync(kept).mode & 0o777, 0o600);
	const { credits, device_label, models } = await once('account', 'account');
	assert.deepEqual([credits.available, device_label, models[0].id], [1000, 'a test', 'fake-small']);
	assert.equal(await available(), 1000);

	const old = token();
	assert.deepEqual(await once('signed_out', 'sign-out'), { event: 'signed_out', revoked: true, note: null });
	assert.ok(!existsSync(kept));
	assert.equal((await fetch(`${gateway}/v1/account`, { headers: { authorization: `Bearer ${old}` } })).headers.get('bonekit-error'), 'session_revoked');
	await refused('signed_out', 'account');
	await once('signed_out', 'sign-out');
});

test('a second sign-in ends the first', async () => {
	await signIn();
	const old = token();
	await signIn();
	assert.notEqual(token(), old);
	assert.equal((await fetch(`${gateway}/v1/account`, { headers: { authorization: `Bearer ${old}` } })).headers.get('bonekit-error'), 'session_revoked');
	assert.equal(await available(), 1000);
});

test('what is remembered belongs to an account, or to one sign-in where the gateway names none', async () => {
	const as = async (name) => { await signIn(name); const line = await once('account', 'account'); return line.remembered_as; };
	const [one, two] = [`a${++number}`, `a${++number}`], first = await as(one), other = await as(two);
	assert.match(first, /^[0-9a-f]{16}$/);
	assert.notEqual(other, first);
	assert.equal(await as(one), first, 'after signing out and in again');
	await order('switch', { no_account_id: true });
	const nameless = await as(one);
	assert.equal((await once('account', 'account')).remembered_as, nameless);
	assert.equal(new Set([first, nameless, await as(one)]).size, 3);
});

test('the page where credits are bought is a setting, and only a safe one counts', async () => {
	await signIn();
	assert.equal((await once('account', 'account')).credits_page, null);
	await refused('no_page', 'buy');
	const names = (credits_page) => writeFileSync(join(settings, 'settings.json'), JSON.stringify({ gateway: address, credits_page }));
	names('https://pages.example/credits');
	assert.equal((await once('account', 'account')).credits_page, 'https://pages.example/credits');
	sent = [];
	assert.deepEqual(await once('buy', 'buy'), { event: 'buy', credits_page: 'https://pages.example/credits' });
	assert.equal(sent.length, 0, 'nothing is asked of the gateway');
	names('file:///Applications');
	await refused('no_page', 'buy');
	names();
});

test('the name of a device is short enough for the gateway, or left out', async () => {
	for (const [label, kept] of [['ä'.repeat(150), 'ä'.repeat(100)], ['  ', null]]) {
		sent = [];
		const running = start('sign-in', '--label', label), { user_code } = await running.next();
		assert.equal(new URLSearchParams(sent[0].body).get('device_label'), kept);
		await order('approve', { user_code, account: 'named' });
		assert.equal((await running.next()).event, 'signed_in');
		assert.equal((await once('account', 'account')).device_label, kept);
	}
});

test('a person says no, or the code gets too old', async () => {
	const running = start('sign-in');
	const { user_code, verification_uri } = await running.next();
	assert.ok(verification_uri.startsWith('http://127.0.0.1:'));
	assert.ok(!sent[0].body.includes('device_label'));
	await order('deny', { user_code });
	assert.equal((await running.next()).error, 'access_denied');
	await order('switch', { code_seconds: 1 });
	const late = start('sign-in');
	await late.next();
	assert.equal((await late.next()).error, 'expired_token');
	change = (response) => response.writeHead(200, { 'content-type': 'application/json' }).end(JSON.stringify({ device_code: 'a', user_code: 'b', verification_uri: 'file:///Applications', expires_in: 9, interval: 1 }));
	await refused('bad_page', 'sign-in');
});

test('a person without room for another device can make some', async () => {
	const account = `a${++number}`, { token: first } = await order('account', { account, credits: 5 });
	await order('switch', { max_devices: 1 });
	const running = start('sign-in'), { user_code } = await running.next();
	await order('approve', { user_code, account });
	assert.deepEqual(await running.next(), { event: 'waiting', max_devices: 1 });
	await fetch(`${gateway}/v1/device/revoke`, { method: 'POST', headers: { authorization: `Bearer ${first}` } });
	assert.deepEqual(await running.next(), { event: 'waiting', max_devices: null }, 'said once each time that it changes');
	await order('approve', { user_code, account });
	assert.equal((await running.next()).event, 'signed_in');
});

test('a token that is over reaches the caller, and signing out clears it', async () => {
	await signIn();
	for (const session of ['revoked', 'expired']) {
		await order('switch', { session });
		await refused(`session_${session}`, 'account');
		await refused(`session_${session}`, 'run', 'fake-small', 'new', '--cap', '5');
	}
	assert.equal((await once('signed_out', 'sign-out')).revoked, true);
});

test('the token goes to no other gateway', async () => {
	await signIn();
	const secret = token();
	writeFileSync(join(settings, 'settings.json'), JSON.stringify({ gateway }));
	await refused('signed_out', 'account');
	writeFileSync(join(settings, 'settings.json'), JSON.stringify({ gateway: address }));
	// Nor along with a redirect.
	sent = [];
	change = (response) => response.writeHead(307, { location: `${address}/elsewhere` }).end();
	await refused('unreachable', 'account');
	assert.deepEqual(sent.map((one) => one.url), ['/v1/account']);
	assert.ok(!sent[0].url.includes(secret));
});

test('signing out without an answer forgets the token, and says so', async () => {
	await signIn();
	change = (response) => response.destroy();
	const { revoked, note } = await once('signed_out', 'sign-out');
	assert.equal(revoked, false);
	assert.match(note, /page of your account/);
	assert.ok(!existsSync(join(settings, 'token.json')));
});

test('a stream reaches the agent byte for byte, while it is written', async () => {
	await signIn();
	await order('switch', { word_ms: 40 });
	const one = await run();
	assert.match(one.address, /^http:\/\/127\.0\.0\.1:\d+$/);
	const began = Date.now(), body = words({ temperature: 0.5 }), response = await call(one, body, { authorization: `Bearer ${one.secret}`, accept: 'text/event-stream', 'anthropic-version': 'x', 'x-about-this-computer': marker });
	assert.equal(response.status, 200);
	assert.equal(response.headers.get('content-type'), 'text/event-stream');
	const pieces = [];
	let first;
	for await (const piece of response.body) { first ??= Date.now() - began; pieces.push(piece); }
	const took = Date.now() - began;
	assert.ok(first < took / 2, `the first piece after ${first} ms of ${took}`);
	const up = sent.at(-1);
	assert.deepEqual(Buffer.concat(pieces), Buffer.concat(up.answer));
	assert.match(Buffer.concat(pieces).toString(), /Bonekit-Closing: false\n\n$/);
	assert.equal(up.url, '/v1/model/v1/chat/completions');
	assert.equal(up.body, body);
	// Nothing else about the agent or this computer goes along.
	assert.deepEqual(Object.keys(up.headers).filter((name) => name !== 'connection').sort(), ['accept', 'anthropic-version', 'authorization', 'content-length', 'content-type', 'host']);
	assert.ok(!up.headers.authorization.includes(one.secret));
	const { event, status, error, credits_left, closing } = await one.next();
	assert.deepEqual([event, status, error, credits_left, closing], ['call', 200, null, 87, false]);
	const done = await one.finish();
	assert.deepEqual([done.event, done.result, done.charged_credits, done.credits.available], ['finished', 'done', 13, 987]);
	await assert.rejects(call(one), 'the address is gone with the run');
	const { runs, next } = await once('usage', 'usage');
	assert.deepEqual([runs.length, runs[0].run_id, runs[0].state, runs[0].charged_credits, next], [1, one.run_id, 'done', 13, null]);
});

test('the local address answers nobody without the secret', async () => {
	await signIn();
	const one = await run();
	sent = [];
	for (const headers of [{}, { authorization: 'Bearer ' }, { authorization: `Bearer ${one.secret.slice(1)}` }, { authorization: `Bearer ${one.secret}0` }, { authorization: one.secret }, { 'x-api-key': 'nonsense' }, { 'x-key': one.secret }, { cookie: one.secret }]) {
		const response = await call(one, words(), headers);
		assert.deepEqual([response.status, response.headers.get('bonekit-error'), (await response.json()).error], [401, 'wrong_secret', 'wrong_secret'], JSON.stringify(headers));
	}
	assert.equal(sent.length, 0, 'nothing has reached the gateway');
	// The places for a key of the three forms.
	for (const headers of [{ authorization: `Bearer ${one.secret}` }, { 'x-api-key': one.secret }, { 'x-goog-api-key': one.secret }]) {
		const response = await call(one, words(), headers);
		assert.equal(response.status, 200);
		await response.text();
		assert.ok(!sent.at(-1).raw.join().includes(one.secret));
	}
	assert.equal((await fetch(one.address, { headers: { 'x-api-key': one.secret } })).status, 405);
	const port = Number(new URL(one.address).port);
	for (const { address, family, internal } of Object.values(networkInterfaces()).flat()) {
		// Refused, and not only silent: that would show nothing.
		if (!internal && family === 'IPv4') await assert.rejects(fetch(`http://${address}:${port}/`, { signal: AbortSignal.timeout(2000) }), ({ cause }) => cause?.code === 'ECONNREFUSED', `it may answer at ${address}`);
	}
	await one.finish('stopped', null);
});

test('the errors of the gateway reach the agent and the caller', async () => {
	await signIn();
	await refused('not_enough_credits', 'run', 'fake-small', 'new', '--cap', '1001');
	await refused('model_not_offered', 'estimate', 'another', 'new');
	const { low_credits, cap_credits } = await once('estimate', 'estimate', 'fake-small', 'change', '--drawing', '40000', '--character', '3000', '--pictures', '1');
	assert.ok(low_credits < cap_credits);
	assert.deepEqual(JSON.parse(sent.at(-1).body), { model: 'fake-small', purpose: 'change', drawing_bytes: 40000, character_bytes: 3000, pictures: 1 });
	assert.equal(readdirSync(join(settings, 'runs')).length, 0, 'a run that did not begin is not written down');

	const one = await run(30);
	const meets = async (error, status, body) => {
		const response = await call(one, body), told = await response.json(), line = await one.next();
		assert.deepEqual([response.status, response.headers.get('bonekit-error'), told.error], [status, error, error]);
		assert.deepEqual([line.event, line.status, line.error], ['call', status, error]);
		return response;
	};
	await meets('model_not_offered', 400, words({ model: marker }));
	for (const [more, error, status] of [[{ maker: 'down' }, 'model_unavailable', 502], [{ off: true }, 'service_off', 503], [{ paused: true }, 'account_paused', 403], [{ max_bytes: 10 }, 'request_too_large', 413], [{ busy: true }, 'too_many_requests', 429]]) {
		await order('switch', more);
		const response = await meets(error, status);
		if (status === 429) assert.equal(response.headers.get('retry-after'), '1');
		await order('switch', {});
	}
	change = (response) => response.destroy();
	assert.equal((await call(one)).headers.get('bonekit-error'), 'unreachable');
	assert.equal((await one.next()).error, 'unreachable');
	change = null;

	let line;
	do {
		await (await call(one)).text();
		line = await one.next();
	} while (!line.closing);
	assert.ok(line.credits_left > 0);
	const last = await call(one);
	assert.equal(last.status, 200);
	await last.text();
	assert.equal((await one.next()).status, 200);
	await meets('cap_reached', 402);
	assert.ok((await one.finish('stopped', null)).charged_credits <= 30);
});

test('a stream that breaks off breaks off for the agent too', async () => {
	await signIn();
	const one = await run();
	await order('switch', { maker: 'breaks' });
	await assert.rejects(async () => (await call(one)).text());
	assert.equal((await one.next()).error, 'broken_off');
	assert.equal((await one.finish('failed', false)).charged_credits, 0);
});

test('an answer that gets lost does not begin or charge a run twice', async () => {
	await signIn();
	const lost = new Set();
	lose = ({ url }) => /\/(runs|finish)$/.test(url) && !lost.has(url) && lost.add(url);
	const one = await run();
	assert.equal(sent.filter(({ url }) => url === '/v1/runs').length, 2);
	await (await call(one)).text();
	await one.next();
	one.say(marker);
	assert.equal((await one.next()).error, 'bad_order');
	assert.equal((await one.finish()).charged_credits, 13);
	assert.equal(sent.filter(({ url }) => url.endsWith('/finish')).length, 2);
	assert.equal(await available(), 987);
	assert.equal(readdirSync(join(settings, 'runs')).length, 0);
});

test('a run is not forgotten when its answer gets lost and the next one is a refusal', async () => {
	await signIn();
	const runs = join(settings, 'runs'), begin = ['run', 'fake-small', 'new', '--cap', '100'];
	const states = async () => (await once('usage', 'usage')).runs.map(({ state }) => state);
	const refusal = (code, error) => (response) => { change = null; response.writeHead(code, { 'content-type': 'application/json', 'bonekit-error': error }).end(JSON.stringify({ error, error_description: 'No.' })); };
	// The run has begun, and only the second answer arrives.
	const loseFirst = (then) => { lose = ({ url }) => { if (url !== '/v1/runs') return false; lose = () => false; then(); return true; }; };
	loseFirst(() => { change = refusal(500, 'internal'); });
	await refused('internal', ...begin);
	assert.deepEqual([await states(), readdirSync(runs)], [['failed'], []], 'the run is finished at once');

	// Now the gateway refuses to finish it too, so it stays written down until the next start.
	loseFirst(() => order('switch', { busy: true }));
	await refused('too_many_requests', ...begin);
	assert.equal(readdirSync(runs).length, 1);
	await order('switch', {});
	assert.deepEqual(await states(), ['running', 'failed']);
	assert.equal(await available(), 1000);
	assert.deepEqual([await states(), readdirSync(runs)], [['failed', 'failed'], []]);
});

test('a command says how long to wait', async () => {
	await signIn();
	await order('switch', { busy: true, retry_after: 40000 });
	for (const words of [['account'], ['usage'], ['estimate', 'fake-small', 'new'], ['run', 'fake-small', 'new', '--cap', '5'], ['sign-in']]) {
		const { error, retry_after } = await once('error', ...words);
		assert.deepEqual([error, retry_after], ['too_many_requests', 40000], words[0]);
	}
	await order('switch', { busy: false, service_limit: true });
	const full = await once('error', 'run', 'fake-small', 'new', '--cap', '5');
	assert.deepEqual([full.error, full.retry_after], ['service_limit_reached', 40000]);
	assert.equal(readdirSync(join(settings, 'runs')).length, 0, 'it has not begun');
	await order('switch', { service_limit: false });
	const one = await run();
	await order('switch', { busy: true });
	await (await call(one)).text();
	const line = await one.next();
	assert.deepEqual([line.event, line.error, line.retry_after], ['call', 'too_many_requests', 40000]);
	await order('switch', { busy: false });
	await (await call(one)).text();
	assert.equal((await one.next()).retry_after, null);
	await one.finish();

	// While it waits for a yes it asks no earlier, and gives up at once if the code would be too old by then.
	await order('switch', { interval: 1, retry_after: 3 });
	const waits = start('sign-in');
	const { user_code } = await waits.next();
	await order('switch', { busy: true });
	const asked = () => sent.filter(({ url }) => url === '/v1/device/token').length, before = asked();
	while (asked() === before) await wait(20);
	const since = Date.now();
	await order('switch', { busy: false });
	await order('approve', { user_code, account: 'late' });
	while (asked() === before + 1) await wait(20);
	assert.ok(Date.now() - since > 2500, `asked again after ${Date.now() - since} ms`);
	assert.equal((await waits.next()).event, 'signed_in');
	await order('switch', { retry_after: 40000 });
	const late = start('sign-in');
	await late.next();
	await order('switch', { busy: true });
	const { error, retry_after } = await late.next();
	assert.deepEqual([error, retry_after], ['too_many_requests', 40000]);
});

test('a run whose program or editor goes away is finished', async () => {
	await signIn();
	const left = await run();
	left.child.stdin.end();
	assert.deepEqual(((line) => [line.event, line.result])(await left.next()), ['finished', 'failed']);

	const killed = await run();
	assert.equal(await available(), 900, 'another start leaves a run alone that is going on');
	await refused('run_in_progress', 'sign-out');
	killed.child.kill('SIGKILL');
	await killed.ended;
	assert.deepEqual(readdirSync(join(settings, 'runs')), [killed.run_id]);
	assert.equal(await available(), 1000);
	assert.equal(readdirSync(join(settings, 'runs')).length, 0);
});

test('a run that is finished later keeps its result', async () => {
	await signIn();
	const runs = join(settings, 'runs'), last = async () => (await once('usage', 'usage')).runs[0].state;
	for (const [result, check] of [['stopped', null], ['done', true]]) {
		const one = await run();
		await (await call(one)).text();
		await one.next();
		await order('switch', { lose_finish: true });
		assert.equal((await one.finish(result, check)).error, 'unreachable');
		assert.deepEqual([await last(), readdirSync(runs)], ['running', [one.run_id]]);
		await once('account', 'account');
		assert.deepEqual([settled, readdirSync(runs)], [[], [one.run_id]], 'nothing is said as long as nobody answers');
		await order('switch', { lose_finish: false });
		sent = [];
		const { credits } = await once('account', 'account');
		assert.deepEqual(settled.map((line) => [line.run_id, line.result, line.charged_credits, line.credits.available]), [[one.run_id, result, 13, credits.available]]);
		assert.deepEqual(JSON.parse(sent.find(({ url }) => url.endsWith('/finish')).body), { result, check });
		assert.deepEqual([await last(), readdirSync(runs)], [result, []]);
	}
	// The program is ended while it waits for the answer.
	await order('switch', { lose_finish: true });
	const one = await run();
	one.say({ finish: 'stopped', check: null });
	while (!sent.some(({ url }) => url.includes(one.run_id))) await wait(20);
	one.child.kill('SIGKILL');
	await one.ended;
	await order('switch', { lose_finish: false });
	await once('signed_out', 'sign-out');
	assert.deepEqual(settled.map(({ result }) => result), ['stopped'], 'signing out says it too');
});

test('a model that the agent cannot speak with is not on offer', async () => {
	await signIn();
	const ids = async () => (await once('account', 'account')).models.map(({ id }) => id);
	const usual = await ids();
	assert.deepEqual(usual, ['fake-small', 'fake-large']);
	await order('switch', { all_forms: true });
	assert.deepEqual(await ids(), usual);
	await order('switch', { all_forms: 'others' });
	assert.deepEqual(await ids(), []);
});

test('an agent that is not the one Bonekit knows is thrown away', async () => {
	settle(null);
	writeFileSync(join(settings, 'settings.json'), JSON.stringify({ gateway: address, agent_from: `${address}/files` }));
	change = (response) => response.writeHead(200).end('something else');
	await refused('wrong_agent', 'agent');
	assert.match(sent[0].url, /^\/files\/opencode-[a-z0-9-]+\.(zip|tar\.gz)$/);
	assert.deepEqual(readdirSync(join(settings, 'agent')), ['fetching.lock']);
	change = (response) => response.writeHead(404).end();
	await refused('agent_unreachable', 'agent');
	writeFileSync(join(settings, 'settings.json'), JSON.stringify({ gateway: address, agent_from: 'http://files.example' }));
	await refused('bad_settings', 'agent');
	change = null;
	await signIn();
	assert.equal((await run()).agent, null);
});

if (archive) (await import('./agent.mjs')).default({
	archive, folder, order, run, signIn, start, address: () => address, settings: () => settings, sent: () => sent,
	answer: (with_) => { change = with_; },
});

// The last one: it looks at what all of the tests above have made the program print.
test('no words, tokens or secrets are printed or left in a file', async () => {
	await signIn();
	const one = await run();
	const said = await (await call(one)).text();
	const [, run_token] = sent.at(-1).headers.authorization.split(' ');
	assert.ok(said.includes('exist') && run_token);
	await one.next();
	const begun = Buffer.concat(sent.find(({ url }) => url === '/v1/device/code').answer).toString();
	for (const text of [marker, 'does not exist', '"content"', token(), run_token, JSON.parse(begun).device_code]) assert.ok(!printed.includes(text), `printed: ${text}`);
	for (const file of readdirSync(folder, { recursive: true, withFileTypes: true }).filter((entry) => entry.isFile())) {
		const text = readFileSync(join(file.parentPath, file.name), 'utf8');
		for (const words of [marker, run_token, one.secret]) assert.ok(!text.includes(words), `${file.name} contains: ${words}`);
	}
	await one.finish();
});
