// What docs/ai-protocol.md promises, tried on a gateway. tests/gateway.sh starts it and says how to give it another
// address than the fake one. Tests that have to bring about an error need the switches of the fake one.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
import { after, before, beforeEach, test } from 'node:test';
import { setTimeout as wait } from 'node:timers/promises';

const marker = 'the purple heron forgets its umbrella';
const outside = process.env.BONEKIT_GATEWAY || undefined;
const fakeOnly = { skip: outside && 'needs the switches of the fake gateway' };
let address = outside?.replace(/\/$/, ''), token = process.env.BONEKIT_TOKEN, model, fake, log = '', heard = '';

const send = (method, path, body, key = token) => fetch(address + path, {
	method, redirect: 'error', body: body === undefined ? undefined : body instanceof URLSearchParams || typeof body === 'string' ? body : JSON.stringify(body),
	headers: { ...(!(body instanceof URLSearchParams) && { 'content-type': 'application/json' }), ...(key && { authorization: `Bearer ${key}` }) },
});
async function ask(...order) {
	const response = await send(...order), said = await response.json();
	assert.equal(response.status, 200, `${order[0]} ${order[1]}: ${said.error}`);
	return said;
}
async function refused(code, status, ...order) {
	const response = await send(...order), said = await response.json();
	assert.deepEqual([said.error, response.status, response.headers.get('bonekit-error')], [code, status, code]);
	assert.equal(typeof said.error_description, 'string');
	assert.ok(!JSON.stringify(said).includes(marker), 'an error repeats the words of the request');
	return { ...said, response };
}
const order = (path, body) => ask('POST', `/fake/${path}`, body);
const available = async (key) => (await ask('GET', '/v1/account', undefined, key)).credits.available;
const newRun = (cap_credits) => ({ run_id: randomUUID(), model: model.id, purpose: 'new', cap_credits });
const start = (run, key) => ask('POST', '/v1/runs', run, key);
const chat = '/v1/model/v1/chat/completions';
const words = (content = `Say one word. ${marker}`) => ({ model: model.id, stream: true, messages: [{ role: 'user', content }] });
const call = (key, body = words()) => send('POST', chat, body, key);
// The words of a stream that a model has said.
const spoken = (stream) => stream.split('\n').filter((line) => line.startsWith('data: {')).map((line) => JSON.parse(line.slice(6)).choices[0]?.delta.content ?? '').join('');
// What the gateway says about the cap behind the last event of a stream.
const cap = (stream) => {
	const [, left, closing] = /\n\n: Bonekit-Credits-Left: (\d+)\n: Bonekit-Closing: (true|false)\n\n$/.exec(stream) ?? assert.fail(`no word about the cap: ${stream.slice(-200)}`);
	return { left: Number(left), closing: closing === 'true' };
};
const over = { result: 'done', check: true };
const finish = (run, how = over, key) => ask('POST', `/v1/runs/${run.run_id}/finish`, how, key);
const count = (n) => assert.ok(Number.isSafeInteger(n) && n >= 0, `${n} is not a whole number from 0 up`);
const form = (fields) => new URLSearchParams(fields);
const signIn = () => ask('POST', '/v1/device/code', form({ client_id: 'bonekit-check', device_label: marker }), null);
const poll = (device_code) => ['POST', '/v1/device/token', form({ grant_type: 'urn:ietf:params:oauth:grant-type:device_code', device_code, client_id: 'bonekit-check' }), null];
const small = async () => Math.min(await available(), (await ask('POST', '/v1/estimate', { model: model.id, purpose: 'change', drawing_bytes: 40000, character_bytes: 3000, pictures: 0 })).cap_credits);

before(async () => {
	if (!outside) {
		fake = spawn(process.execPath, [new URL('fake.mjs', import.meta.url).pathname], { stdio: ['ignore', 'pipe', 'pipe'] });
		fake.stderr.on('data', (text) => { log += text; });
		address = await new Promise((done, failed) => {
			fake.once('exit', (code) => failed(new Error(`the fake gateway ends with ${code}: ${log}`)));
			createInterface(fake.stdout).on('line', (line) => { log += `${line}\n`; done(line); });
		});
		({ token } = await order('account', { account: 'one', credits: 1000 }));
	}
	assert.ok(token, 'BONEKIT_TOKEN is missing');
	// Of the forms a model can speak, these tests know this one.
	model = (await ask('GET', '/v1/account')).models.find((one) => one.api === 'openai-chat');
	assert.ok(model, 'no model with the api openai-chat');
});
beforeEach(async () => {
	if (outside) return;
	await order('switch', {});
	({ token } = await order('account', { account: randomUUID(), credits: 1000 }));
});
after(() => fake?.kill());

test('a sign-in begins, and waits for the person', async () => {
	const code = await signIn();
	for (const field of ['device_code', 'user_code', 'verification_uri']) assert.equal(typeof code[field], 'string', field);
	count(code.expires_in);
	count(code.interval);
	await refused('authorization_pending', 400, ...poll(code.device_code));
	await refused('invalid_grant', 400, ...poll('nonsense'));
	await refused('bad_request', 400, 'POST', '/v1/device/code', form({ client_id: 'bonekit-check', device_label: 'ä'.repeat(101) }), null);
});

test('without a token that it knows nothing is told', async () => {
	for (const key of [null, 'nonsense']) {
		await refused('invalid_token', 401, 'GET', '/v1/account', undefined, key);
		await refused('invalid_token', 401, 'POST', '/v1/runs', newRun(1), key);
		await refused('invalid_token', 401, 'POST', chat, words(), key);
	}
});

test('the account says what the client has to show', async () => {
	const { signed_in_as, credits, plan, models } = await ask('GET', '/v1/account');
	assert.equal(typeof signed_in_as, 'string');
	for (const n of [credits.available, credits.held, ...credits.lots.map((lot) => lot.credits)]) count(n);
	assert.equal(credits.lots.reduce((sum, lot) => sum + lot.credits, 0), credits.available + credits.held);
	assert.ok(plan === null || typeof plan.name === 'string');
	for (const one of models) {
		for (const field of ['id', 'name', 'api']) assert.equal(typeof one[field], 'string', field);
		assert.ok(one.data_goes_to.length);
		count(one.about_credits.new);
		count(one.about_credits.change);
	}
});

test('the id of an account, if the gateway gives one, stays the same and is no number', async () => {
	const id = async () => (await ask('GET', '/v1/account')).account_id, first = await id();
	assert.equal(await id(), first);
	if (first !== undefined) assert.ok(typeof first === 'string' && first && !/^\d+$/.test(first));
});

test('an account is known again by its id on another device, and no other account has it', fakeOnly, async () => {
	const name = randomUUID(), id = async (account) => (await ask('GET', '/v1/account', undefined, (await order('account', { account, credits: 100 })).token)).account_id;
	const first = await id(name), again = await id(name), other = await id(randomUUID());
	assert.ok(first);
	assert.equal(again, first, 'another device of the same account');
	assert.notEqual(other, first);
	assert.ok(!first.includes(name));
});

test('an account may come without an id', fakeOnly, async () => {
	await order('switch', { no_account_id: true });
	assert.ok(!('account_id' in await ask('GET', '/v1/account')));
	await order('switch', {});
});

test('an estimate is a range below its cap, and takes nothing', async () => {
	const before = await available(), size = { purpose: 'new', drawing_bytes: 0, character_bytes: 0, pictures: 1 };
	const { low_credits, high_credits, cap_credits } = await ask('POST', '/v1/estimate', { model: model.id, ...size });
	[low_credits, high_credits, cap_credits].forEach(count);
	assert.ok(low_credits <= high_credits && high_credits <= cap_credits);
	assert.equal(await available(), before);
	await refused('model_not_offered', 400, 'POST', '/v1/estimate', { model: marker, ...size });
	await refused('bad_request', 400, 'POST', '/v1/estimate', { model: model.id, purpose: marker });
});

test('one run is charged once, however often it is asked for', async () => {
	const before = await available(), run = newRun(await small());
	const begun = await start(run);
	assert.equal(begun.cap_credits, run.cap_credits);
	assert.ok(Date.parse(begun.expires_at) > Date.now());
	const again = await start(run);
	assert.deepEqual([again.run_id, again.cap_credits, again.expires_at], [begun.run_id, begun.cap_credits, begun.expires_at]);
	assert.equal(await available(), before - run.cap_credits, 'set aside once');
	await refused('run_id_used', 409, 'POST', '/v1/runs', { ...run, purpose: 'change' });

	const response = await call(again.run_token);
	assert.equal(response.status, 200);
	const stream = await response.text(), said = spoken(stream);
	assert.ok(said);
	assert.ok(cap(stream).left <= run.cap_credits);
	heard ||= said;

	const [first, second] = await Promise.all([finish(run), finish(run)]);
	assert.deepEqual(second, first);
	assert.equal(first.result, 'done');
	count(first.charged_credits);
	if (!outside) assert.ok(first.charged_credits > 0);
	assert.ok(first.charged_credits <= run.cap_credits);
	assert.equal(first.credits.available, before - first.charged_credits);
	const third = await finish(run, { result: 'failed', check: false });
	assert.deepEqual([third.result, third.charged_credits], ['done', first.charged_credits], 'the first word counts');
	assert.equal(await available(), before - first.charged_credits);

	await refused('run_finished', 409, 'POST', '/v1/runs', run);
	await refused('run_finished', 409, 'POST', chat, words(), again.run_token);
});

test('a run stops at its cap', async () => {
	const before = await available(), run = newRun(1), { run_token } = await start(run);
	let response;
	for (let i = 0; i < 10; i++) {
		response = await call(run_token, words(`${marker} `.repeat(12000)));
		await response.text();
		if (response.status !== 200) break;
	}
	assert.deepEqual([response.status, response.headers.get('bonekit-error')], [402, 'cap_reached']);
	const { charged_credits } = await finish(run, { result: 'stopped', check: null });
	assert.ok(charged_credits <= 1);
	assert.equal(await available(), before - charged_credits);
});

test('runs that begin at the same moment do not push the balance below zero', async () => {
	if (!outside) await order('switch', { parallel_runs: 100 });
	const before = await available(), all = Array.from({ length: 8 }, () => newRun(Math.floor(before / 3)));
	const answers = await Promise.all(all.map(async (run) => (await send('POST', '/v1/runs', run)).json()));
	const begun = all.filter((_, i) => !answers[i].error);
	assert.ok(begun.length >= 1 && begun.length <= 3, `${begun.length} runs`);
	for (const { error } of answers) assert.ok([undefined, 'not_enough_credits', 'too_many_runs'].includes(error), error);
	assert.equal(await available(), before - begun.length * begun[0].cap_credits);
	for (const run of begun) await finish(run, { result: 'stopped', check: null });
	assert.equal(await available(), before, 'nothing was used');
});

test('a run above the balance does not begin', async () => {
	const has = await available();
	const said = await refused('not_enough_credits', 402, 'POST', '/v1/runs', newRun(has + 1));
	assert.deepEqual([said.needed, said.available], [has + 1, has]);
	assert.equal(await available(), has);
	await refused('bad_request', 400, 'POST', '/v1/runs', { ...newRun(1), run_id: '5e0c1c36-6e0b-1d57-9d0f-7a4b8f0f6a11' });
	for (const cap of [0, -5, 1.5, '7']) await refused('bad_request', 400, 'POST', '/v1/runs', newRun(cap));
});

test('an answer is counted to its end when the client goes away', async () => {
	if (!outside) await order('switch', { word_ms: 10 });
	const run = newRun(await small()), { run_token } = await start(run), gone = new AbortController();
	const response = await fetch(address + chat, { method: 'POST', signal: gone.signal, headers: { 'content-type': 'application/json', authorization: `Bearer ${run_token}` }, body: JSON.stringify(words()) });
	await response.body.getReader().read();
	gone.abort();
	const { charged_credits } = await finish(run, { result: 'stopped', check: null });
	assert.ok(charged_credits <= run.cap_credits);
	// Its 24 words cost 12 credits, and the question less than one.
	if (!outside) assert.equal(charged_credits, 13);
});

test('the two kinds of token do not stand in for each other', async () => {
	const run = newRun(1), { run_token } = await start(run);
	await refused('invalid_token', 401, 'GET', '/v1/account', undefined, run_token);
	await refused('invalid_token', 401, 'POST', `/v1/runs/${run.run_id}/finish`, over, run_token);
	await refused('invalid_token', 401, 'POST', chat, words());
	await finish(run);
});

test('a run knows one model', async () => {
	await refused('model_not_offered', 400, 'POST', '/v1/runs', { ...newRun(1), model: marker });
	const run = newRun(1), { run_token } = await start(run);
	await refused('model_not_offered', 400, 'POST', chat, { ...words(), model: marker }, run_token);
	assert.equal((await finish(run)).charged_credits, 0);
	await refused('unknown_run', 404, 'POST', `/v1/runs/${randomUUID()}/finish`, over);
});

test('the list of runs has the own ones, with numbers only', async () => {
	const runs = [];
	for (const result of ['done', 'stopped', 'failed']) {
		const run = { ...newRun(1), purpose: 'change' };
		await start(run);
		const begun = (await ask('GET', '/v1/runs')).runs[0];
		assert.deepEqual([begun.run_id, begun.state, begun.charged_credits], [run.run_id, 'running', null]);
		await finish(run, { result, check: null });
		runs.unshift([run.run_id, model.id, 'change', result, 0]);
	}
	if (!outside) await order('switch', { page: 2 });
	const listed = [];
	for (let next = ''; next !== null && listed.length < 3;) {
		const page = await ask('GET', `/v1/runs${next && `?after=${encodeURIComponent(next)}`}`);
		if (!outside) assert.ok(page.runs.length <= 2);
		listed.push(...page.runs);
		({ next } = page);
	}
	assert.deepEqual(listed.slice(0, 3).map((run) => [run.run_id, run.model, run.purpose, run.state, run.charged_credits]), runs);
	for (const run of listed) {
		assert.deepEqual(Object.keys(run).sort(), ['charged_credits', 'model', 'purpose', 'run_id', 'started_at', 'state']);
		assert.ok(Date.parse(run.started_at) <= Date.now() + 60000);
	}
	await refused('bad_request', 400, 'GET', `/v1/runs?after=${encodeURIComponent(marker)}`);
});

test('the list of runs begins with the newest, in whatever order they were written down', fakeOnly, async () => {
	const account = randomUUID();
	({ token } = await order('account', { account, credits: 100 }));
	for (const hours_ago of [1, 50, 3]) await order('run', { account, model: model.id, purpose: 'new', result: 'done', charged_credits: hours_ago, hours_ago });
	const now = newRun(1);
	await start(now);
	await order('switch', { page: 3 });
	const { runs, next } = await ask('GET', '/v1/runs'), rest = await ask('GET', `/v1/runs?after=${next}`);
	assert.deepEqual([...runs, ...rest.runs].map((run) => run.charged_credits), [null, 1, 3, 50]);
	assert.equal(rest.next, null);
});

test('credits of all kinds are used in the order in which they are listed', fakeOnly, async () => {
	const ends_at = '2030-01-31T00:00:00Z';
	({ token } = await order('account', { account: randomUUID(), credits: 100, given: 5, plan: { name: 'Example', ends_at, renews: false, credits: 10 } }));
	const { plan, credits } = await ask('GET', '/v1/account');
	assert.deepEqual(plan, { name: 'Example', ends_at, renews: false });
	assert.deepEqual(credits, { available: 115, held: 0, lots: [{ kind: 'plan', credits: 10, expires_at: ends_at }, { kind: 'given', credits: 5, expires_at: null }, { kind: 'bought', credits: 100, expires_at: null }] });
	const run = newRun(50), { run_token } = await start(run);
	await (await call(run_token)).text();
	const done = await finish(run);
	assert.deepEqual([done.charged_credits, done.credits.lots.map(({ kind, credits }) => [kind, credits])], [13, [['given', 2], ['bought', 100]]]);
});

test('a run that nobody finishes is settled', { skip: outside && !process.env.BONEKIT_WAIT && 'takes as long as a run may; BONEKIT_WAIT=1 waits for it' }, async () => {
	if (!outside) await order('switch', { run_seconds: 1 });
	const before = await available(), run = newRun(await small()), { run_token, expires_at } = await start(run);
	await (await call(run_token)).text();
	assert.equal(await available(), before - run.cap_credits);
	await wait(Date.parse(expires_at) - Date.now() + (outside ? 60000 : 200));
	const { credits } = await ask('GET', '/v1/account');
	assert.equal(credits.held, 0);
	await refused('run_finished', 409, 'POST', chat, words(), run_token);
	const late = await finish(run);
	assert.equal(late.result, null);
	assert.ok(late.charged_credits <= run.cap_credits);
	if (!outside) assert.ok(late.charged_credits > 0);
	assert.equal(credits.available, before - late.charged_credits);
	assert.equal((await ask('GET', '/v1/runs')).runs[0].state, 'unfinished');
	assert.equal(await available(), credits.available);
});

test('the balance can reach zero, not less', fakeOnly, async () => {
	({ token } = await order('account', { account: 'poor', credits: 3 }));
	const run = newRun(3), { run_token } = await start(run);
	// Both begin before either is counted, so together they use more than the cap.
	const streams = await Promise.all([call(run_token), call(run_token)].map(async (response) => (await response).text()));
	assert.match(streams[0], /"finish_reason":"length"/, 'the answer is cut to what is left');
	await refused('cap_reached', 402, 'POST', chat, words(), run_token);
	assert.equal((await finish(run)).charged_credits, 3);
	assert.equal(await available(), 0);
	await refused('not_enough_credits', 402, 'POST', '/v1/runs', newRun(1));
});

test('one more call fits after the gateway has said that the cap is close', fakeOnly, async () => {
	const run = newRun(30), { run_token } = await start(run);
	let said, before = 30, answers = 0;
	do {
		said = cap(await (await call(run_token)).text());
		assert.ok(said.left < before);
		before = said.left;
	} while (++answers < 20 && !said.closing);
	assert.ok(said.closing && answers > 1 && said.left >= 3, `${answers} answers, ${said.left} left`);
	const last = await call(run_token);
	assert.equal(last.status, 200);
	const stream = await last.text();
	assert.ok(spoken(stream));
	assert.ok(cap(stream).closing);
	await refused('cap_reached', 402, 'POST', chat, words(), run_token);
	assert.ok((await finish(run)).charged_credits <= 30);
});

test('a device signs itself out, and no other', fakeOnly, async () => {
	const { token: other } = await order('account', { account: 'two devices', credits: 100 });
	const { token: own } = await order('account', { account: 'two devices', credits: 100 });
	const run = newRun(10), { run_token } = await start(run, own);
	await refused('invalid_token', 401, 'POST', '/v1/device/revoke', undefined, run_token);
	await order('switch', { off: true, paused: true });
	assert.deepEqual(await ask('POST', '/v1/device/revoke', undefined, own), {});
	await order('switch', {});
	await refused('session_revoked', 401, 'GET', '/v1/account', undefined, own);
	await refused('session_revoked', 401, 'POST', '/v1/device/revoke', undefined, own);
	await refused('session_revoked', 401, 'POST', chat, words(), run_token);
	assert.equal(await available(other), 90, 'its run is held until it ends');
	assert.equal((await finish(run, over, other)).charged_credits, 0);
});

test('a person says yes, no, or nothing', fakeOnly, async () => {
	await order('switch', { interval: 1 });
	const yes = await signIn();
	await refused('authorization_pending', 400, ...poll(yes.device_code));
	await refused('slow_down', 400, ...poll(yes.device_code));
	await order('approve', { user_code: yes.user_code, account: 'signed in' });
	await wait(1100);
	const { access_token, token_type } = await ask(...poll(yes.device_code));
	assert.equal(token_type, 'Bearer');
	assert.equal((await ask('GET', '/v1/account', undefined, access_token)).device_label, marker);
	await refused('invalid_grant', 400, ...poll(yes.device_code));
	const unnamed = await ask('POST', '/v1/device/code', form({ client_id: 'bonekit-check', device_label: '' }), null);
	await order('approve', { user_code: unnamed.user_code, account: 'signed in' });
	const { access_token: other } = await ask(...poll(unnamed.device_code));
	assert.equal((await ask('GET', '/v1/account', undefined, other)).device_label, null);
	const no = await signIn();
	await order('deny', { user_code: no.user_code });
	await refused('access_denied', 400, ...poll(no.device_code));
	await order('switch', { code_seconds: 0 });
	await refused('expired_token', 400, ...poll((await signIn()).device_code));
});

test('an account without room for another device says so while the code waits', fakeOnly, async () => {
	const account = randomUUID(), { token: first } = await order('account', { account, credits: 100 });
	await order('account', { account, credits: 100 });
	await order('switch', { interval: 0, max_devices: 2 });
	const { user_code, device_code } = await signIn();
	const waits = async () => (await refused('authorization_pending', 400, ...poll(device_code))).max_devices;
	assert.equal(await waits(), undefined, 'nobody has said yes');
	await order('approve', { user_code, account });
	assert.equal(await waits(), 2);
	await ask('POST', '/v1/device/revoke', undefined, first);
	assert.equal(await waits(), undefined, 'there is room, and the person says yes again');
	await order('approve', { user_code, account });
	assert.ok((await ask(...poll(device_code))).access_token);
});

test('a device that is signed out can do nothing, nor can its run', fakeOnly, async () => {
	const { run_token } = await start(newRun(10));
	for (const session of ['expired', 'revoked']) {
		await order('switch', { session });
		await refused(`session_${session}`, 401, 'GET', '/v1/account');
		await refused(`session_${session}`, 401, 'POST', chat, words(), run_token);
	}
});

test('a paused account and a service that is off start nothing, and still settle', fakeOnly, async () => {
	for (const [name, code, status] of [['paused', 'account_paused', 403], ['off', 'service_off', 503]]) {
		const run = newRun(10), { run_token } = await start(run);
		await order('switch', { [name]: true });
		await refused(code, status, 'POST', '/v1/estimate', { model: model.id });
		await refused(code, status, 'POST', '/v1/runs', newRun(10));
		await refused(code, status, 'POST', chat, words(), run_token);
		assert.equal((await finish(run)).charged_credits, 0);
		assert.equal(await available(), 1000);
		await order('switch', {});
	}
});

test('too much at once is refused', fakeOnly, async () => {
	const run = newRun(10), { run_token } = await start(run);
	await refused('too_many_runs', 409, 'POST', '/v1/runs', newRun(10));
	await order('switch', { max_bytes: 1000 });
	assert.equal((await refused('request_too_large', 413, 'POST', chat, words(marker.repeat(100)), run_token)).max_bytes, 1000);
	await order('switch', { busy: true });
	assert.ok(Number((await refused('too_many_requests', 429, 'GET', '/v1/account')).response.headers.get('retry-after')) > 0);
});

test('a limit of the whole service is not the hurry of one person', fakeOnly, async () => {
	const run = newRun(10), begun = await start(run);
	await order('switch', { service_limit: true, retry_after: 19988, parallel_runs: 2 });
	const other = newRun(10), { response } = await refused('service_limit_reached', 429, 'POST', '/v1/runs', other);
	assert.equal(response.headers.get('retry-after'), '19988');
	await refused('unknown_run', 404, 'POST', `/v1/runs/${other.run_id}/finish`, { result: 'failed', check: null });
	// What has begun goes on, and everything else answers.
	assert.equal((await start(run)).expires_at, begun.expires_at);
	assert.equal((await call(begun.run_token)).status, 200);
	await small();
	await finish(run);
});

test('a maker that fails is not counted', fakeOnly, async () => {
	const run = newRun(100), { run_token } = await start(run);
	await order('switch', { maker: 'down' });
	await refused('model_unavailable', 502, 'POST', chat, words(), run_token);
	await order('switch', { maker: 'breaks' });
	await assert.rejects(async () => (await call(run_token)).text());
	assert.equal((await finish(run, { result: 'failed', check: false })).charged_credits, 0);
});

test('the run of somebody else stays theirs', fakeOnly, async () => {
	const run = newRun(10), { token: other } = await order('account', { account: 'other', credits: 100 });
	await start(run);
	await refused('unknown_run', 404, 'POST', `/v1/runs/${run.run_id}/finish`, over, other);
	assert.deepEqual((await ask('GET', '/v1/runs', undefined, other)).runs, []);
	await refused('run_id_used', 409, 'POST', '/v1/runs', run, other);
	assert.equal(await available(other), 100);
});

// The last one: it looks at everything that the tests above have caused as well.
test('no words of a request or an answer are in the log', { skip: outside && !process.env.BONEKIT_GATEWAY_LOG && 'BONEKIT_GATEWAY_LOG=<file> says where the log is' }, async () => {
	await refused('bad_request', 400, 'POST', '/v1/runs', `{"run_id": "${marker}`);
	await refused('bad_request', 400, 'POST', '/v1/runs', { ...newRun(1), run_id: marker });
	const strange = encodeURIComponent(marker);
	assert.equal((await send('GET', `/v1/${strange}?words=${strange}`)).status, 404);
	const run = newRun(await small()), { run_token } = await start(run);
	const said = spoken(await (await call(run_token)).text());
	await finish(run);
	await wait(outside ? 5000 : 100);
	if (outside) log = readFileSync(process.env.BONEKIT_GATEWAY_LOG, 'utf8');
	assert.ok(log.includes(run.run_id), 'this is not the log of these requests');
	for (const text of [marker, strange, marker.replaceAll(' ', '+'), said, heard, token, run_token]) assert.ok(!text || !log.includes(text), `the log contains: ${text}`);
});
