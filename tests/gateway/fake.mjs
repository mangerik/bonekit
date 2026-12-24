// A gateway for tests that keeps to docs/ai-protocol.md. Accounts, credits and the maker of the models are made up and
// live in memory; it listens on 127.0.0.1 only and never connects to anything. Of the model APIs it speaks `openai-chat`,
// streamed.
//   node tests/gateway/fake.mjs [port]        prints its address, then one line for each request
// Orders that only this gateway knows, all POST with JSON:
//   /fake/account {"account", "credits"}      sets the credits of an account and gives {"token"} of a new device. "given" are
//                                             more of them, and so are the "credits" of a "plan" {"name", "ends_at", "renews"}
//   /fake/run     {"account", "model", "purpose", "result", "charged_credits", "hours_ago"}   adds a run of the
//                                             past, its time without milliseconds
//   /fake/approve {"user_code", "account"}    says yes to a sign-in, as the page in the browser does; /fake/deny says no
//   /fake/switch  {...}                       changes what is in `usual` below; {} goes back to it
import { createHash, randomBytes, randomUUID } from 'node:crypto';
import { createServer } from 'node:http';

const usual = {
	session: '', // or 'expired', 'revoked'
	paused: false, off: false,
	busy: false, retry_after: 1, // seconds
	service_limit: false, // the whole service has reached a limit of its own, so no new run begins. With retry_after too
	max_devices: Infinity, // how many an account has room for. /fake/approve is not heard when there is none
	maker: '', // or 'down', 'breaks'
	parallel_runs: 1, run_seconds: 5400, code_seconds: 600, interval: 5, max_bytes: 32e6,
	word_ms: 1, // between two words of the maker
	closing: 0.1, // the part of a cap that is kept for the last call
	page: 50, // runs in one answer of the list
	all_forms: false, // offers a model of each form, or with 'others' none of the usual one. It only names them, and does not speak them
	goes_to: ['Nobody'], // who gets the words, for every model
	lose_finish: false, // hears no order to end a run, and gives no answer to it
	no_account_id: false, // leaves it out, as a gateway may. Another account has another one
	tools: [], // [{"name", "arguments"}]: the maker calls these, one in each answer, before it says its words
};
let switches = usual;

const errors = {
	bad_request: [400, 'The request is not as the protocol says.'],
	model_not_offered: [400, 'This model is not on offer here.'],
	invalid_token: [401, 'This token is not known.'],
	session_expired: [401, 'This device was not used for a long time. Sign in again.'],
	session_revoked: [401, 'This device was signed out. Sign in again.'],
	not_enough_credits: [402, 'There are not enough credits for this run.'],
	cap_reached: [402, 'This run has used what was set aside for it.'],
	account_paused: [403, 'This account is paused.'],
	not_found: [404, 'There is nothing at this address.'],
	unknown_run: [404, 'This run is not known.'],
	run_finished: [409, 'This run is over.'],
	run_id_used: [409, 'This run_id belongs to another run.'],
	too_many_runs: [409, 'Another run is still going on.'],
	request_too_large: [413, 'The request is too large.'],
	too_many_requests: [429, 'Too many requests. Wait a moment.'],
	service_limit_reached: [429, 'The service has reached its limit for now. Try again later.'],
	model_unavailable: [502, 'The maker of the model does not answer.'],
	service_off: [503, 'The service is switched off at the moment.'],
	// RFC 8628 and RFC 6749.
	authorization_pending: [400, 'Nobody has said yes yet.'],
	slow_down: [400, 'Ask less often.'],
	access_denied: [400, 'The person said no.'],
	expired_token: [400, 'The code is too old.'],
	invalid_grant: [400, 'This code is not known.'],
	unsupported_grant_type: [400, 'This grant_type is not known.'],
};
class Refusal { constructor(code, more = {}) { Object.assign(this, { code, more }); } }
const refuse = (code, more) => { throw new Refusal(code, more); };
const need = (ok, code = 'bad_request', more) => { if (!ok) refuse(code, more); };
const whole = (n) => Number.isSafeInteger(n) && n >= 0;

// Prices are credits for a million tokens, so tokens times price are millionths of a credit.
const usualModels = ['small', 'large'].map((size, i) => ({
	id: `fake-${size}`, name: `Fake ${size}`, api: 'openai-chat',
	about_credits: { new: 40 * (i + 1), change: 10 * (i + 1) },
	prices: { input: 10000 * (i + 1), cache_write: 10000 * (i + 1), cache_read: 1000 * (i + 1), output: 500000 * (i + 1) },
}));
const others = ['anthropic-messages', 'google-generate-content'].map((api, i) => ({
	...usualModels[i], id: `fake-other-${i + 1}`, name: `Fake other ${i + 1}`, api, detail: 'A model that says more about itself than its name',
}));
const models = () => (switches.all_forms ? [...(switches.all_forms === 'others' ? [] : usualModels), ...others] : usualModels).map((model) => ({ ...model, data_goes_to: switches.goes_to }));
const answer = 'The maker of this model does not exist, so it always says these same words, and it counts each of them as one token.'.split(' ');

const accounts = new Map(), sessions = new Map(), codes = new Map(), runs = new Map(), runTokens = new Map();
const secret = () => randomBytes(24).toString('base64url');
const openRuns = (account) => [...runs.values()].filter((run) => run.account === account && !run.settled);
const credits = (account) => {
	const held = openRuns(account).reduce((sum, run) => sum + run.cap_credits, 0);
	const lots = Object.entries(account.lots).filter(([, credits]) => credits);
	return { available: total(account) - held, held, lots: lots.map(([kind, credits]) => ({ kind, credits, expires_at: kind === 'plan' ? account.plan.ends_at : null })) };
};
const total = ({ lots }) => Object.values(lots).reduce((sum, n) => sum + n);
const offered = (id) => models().find((model) => model.id === id) ?? refuse('model_not_offered');

function signIn(name, label = null) {
	if (!accounts.has(name)) accounts.set(name, { name, id: randomUUID(), plan: null, lots: { plan: 0, given: 0, bought: 1000 } });
	const token = secret();
	sessions.set(token, { account: accounts.get(name), label, revoked: false });
	return token;
}

// Both kinds of token live and die with the device.
function session(known, request) {
	const found = known.get(/^Bearer (\S+)$/i.exec(request.headers.authorization)?.[1]) ?? refuse('invalid_token');
	need(!switches.session, `session_${switches.session}`);
	need(!(found.device ?? found).revoked, 'session_revoked');
	return found;
}

// Counts what the maker is still saying, then takes the credits. A second order to end the same run changes nothing.
const end = (run, result) => run.ending ??= (async () => {
	clearTimeout(run.timer);
	await Promise.all(run.calls);
	const charged = Math.min(run.cap_credits, Math.ceil(run.used / 1e6));
	let rest = charged;
	for (const [kind, credits] of Object.entries(run.account.lots)) {
		const taken = Math.min(rest, credits);
		run.account.lots[kind] -= taken;
		rest -= taken;
	}
	run.settled = { run_id: run.id, result, charged_credits: charged };
})();

const left = (run) => run.cap_credits * 1e6 - run.used;
// Whether a request of this size still gets a word without the part that is kept for the last call.
const beforeClosing = (run, asked) => left(run) - run.cap_credits * 1e6 * switches.closing - asked * run.model.prices.input;
const closing = (run, asked) => beforeClosing(run, asked) < run.model.prices.output;

// A plain model of the cache of Claude's maker. It keeps, for five minutes, all that stood before each mark of a request, and
// reads back the longest beginning of a later request that is the same. The form counts: the result of a tool as a list is
// not the same as that text alone. The numbers of the paid run of 24 December 2026 look like that. The first message of the
// person changed its form there too, and was read all the same.
// shortcut: the real one looks back only 20 places from a mark and leaves out what is short; add it when a test needs that.
const kept = new Map();
function cached(model, { tools = [], messages }) {
	const plain = (value) => JSON.stringify(value, (name, one) => (name === 'cache_control' ? undefined : one));
	const places = [
		...tools.map((tool) => [plain(tool), tool.cache_control]),
		...messages.flatMap(({ role, content, tool_calls, ...more }) => {
			const parts = typeof content === 'string' && role !== 'tool' ? [{ type: 'text', text: content }] : [content ?? []].flat();
			return [...parts, ...(tool_calls ?? [])].map((part) => [plain([role, more, Array.isArray(content) || role !== 'tool' ? [part] : part]), part.cache_control]);
		}),
	];
	const now = Date.now(), marked = [];
	let before = model, size = 0, read = 0, whole = 0;
	for (const [text, mark] of places) {
		before = createHash('sha256').update(before).update(text).digest('hex');
		size += Buffer.byteLength(text);
		if (now - (kept.get(before) ?? -Infinity) < 300000) read = size;
		if (mark) { marked.push(before); whole = size; }
	}
	for (const one of marked) kept.set(one, now);
	// Without a mark it reads nothing.
	if (!whole) return { cache_write: 0, cache_read: 0 };
	const tokens = (bytes) => Math.floor(bytes / 4);
	return { cache_write: Math.max(0, tokens(whole) - tokens(read)), cache_read: tokens(read) };
}

const calls = {
	'POST /v1/device/code'({ form, address }) {
		need(form.get('client_id') && [...form.get('device_label') ?? ''].length <= 100);
		const device_code = secret(), user_code = randomBytes(4).toString('hex').toUpperCase().replace(/^.{4}/, '$&-');
		codes.set(device_code, { user_code, label: form.get('device_label') || null, ends: Date.now() + switches.code_seconds * 1000 });
		return { device_code, user_code, verification_uri: `${address}/activate`, expires_in: switches.code_seconds, interval: switches.interval };
	},
	'POST /v1/device/token'({ form }) {
		need(form.get('grant_type') === 'urn:ietf:params:oauth:grant-type:device_code', 'unsupported_grant_type');
		const code = codes.get(form.get('device_code')) ?? refuse('invalid_grant');
		need(Date.now() < code.ends, 'expired_token');
		need(!code.denied, 'access_denied');
		const early = Date.now() - (code.asked ?? 0) < switches.interval * 1000;
		code.asked = Date.now();
		need(!early, 'slow_down');
		need(code.account, 'authorization_pending', code.wanted && !hasRoom(code.wanted) ? { max_devices: switches.max_devices } : {});
		codes.delete(form.get('device_code'));
		return { access_token: signIn(code.account, code.label), token_type: 'Bearer' };
	},
	'POST /v1/device/revoke'({ request }) {
		session(sessions, request).revoked = true;
		return {};
	},
	'GET /v1/account'({ request }) {
		const { account, label } = session(sessions, request);
		return { signed_in_as: `${account.name[0]}…@example.com`, ...(!switches.no_account_id && { account_id: account.id }), device_label: label, credits: credits(account), plan: account.plan, models: models() };
	},
	'POST /v1/estimate'({ request, body }) {
		session(sessions, request);
		usable();
		need(['new', 'change'].includes(body.purpose) && [body.drawing_bytes, body.character_bytes, body.pictures].every(whole));
		const about = offered(body.model).about_credits[body.purpose];
		return { low_credits: about / 2, high_credits: about * 1.5, cap_credits: about * 2 };
	},
	'POST /v1/runs'({ request, body, note }) {
		const device = session(sessions, request), { account } = device;
		const { run_id: id, model, purpose, cap_credits } = body;
		need(/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(id) && ['new', 'change'].includes(purpose) && whole(cap_credits) && cap_credits > 0);
		note.run = id;
		let run = runs.get(id);
		if (run) {
			need(run.account === account && run.model.id === model && run.purpose === purpose && run.cap_credits === cap_credits, 'run_id_used');
			need(!run.ending, 'run_finished');
		} else {
			usable();
			need(!switches.service_limit, 'service_limit_reached');
			const chosen = offered(model), { available } = credits(account);
			need(cap_credits <= available, 'not_enough_credits', { needed: cap_credits, available });
			need(openRuns(account).length < switches.parallel_runs, 'too_many_runs');
			run = { id, account, device, model: chosen, purpose, cap_credits, token: secret(), used: 0, calls: [], started_at: new Date().toISOString(), expires_at: new Date(Date.now() + switches.run_seconds * 1000).toISOString() };
			run.timer = setTimeout(() => end(run, null), switches.run_seconds * 1000);
			runs.set(id, run);
			runTokens.set(run.token, run);
		}
		note.model = run.model.id;
		return { run_id: id, run_token: run.token, expires_at: run.expires_at, cap_credits };
	},
	'GET /v1/runs'({ request, query }) {
		const { account } = session(sessions, request), after = query.get('after');
		const all = [...runs.values()].filter((run) => run.account === account).reverse().sort((a, b) => Date.parse(b.started_at) - Date.parse(a.started_at));
		const from = after === null ? 0 : all.findIndex((run) => run.id === after) + 1;
		need(after === null || from);
		const page = all.slice(from, from + switches.page);
		return {
			runs: page.map(({ id, started_at, model, purpose, settled }) => ({
				run_id: id, started_at, model: model.id, purpose, state: settled ? settled.result ?? 'unfinished' : 'running', charged_credits: settled?.charged_credits ?? null,
			})),
			next: from + page.length < all.length ? page.at(-1).id : null,
		};
	},
	async 'POST /v1/runs/{id}/finish'({ request, body, id, note }) {
		const { account } = session(sessions, request);
		const run = runs.get(id);
		need(run?.account === account, 'unknown_run');
		need(['done', 'stopped', 'failed'].includes(body.result) && [true, false, null].includes(body.check));
		note.run = id;
		await end(run, body.result);
		return { ...run.settled, credits: credits(account) };
	},
	'POST /v1/model/v1/chat/completions'({ request, body, size, response, note }) {
		const run = session(runTokens, request);
		note.run = run.id;
		need(!run.ending, 'run_finished');
		usable();
		need(body.model === run.model.id, 'model_not_offered');
		need(run.model.api === 'openai-chat');
		note.model = run.model.id;
		need(Array.isArray(body.messages) && body.stream === true);
		const { input, output, cache_write: writes, cache_read: reads } = run.model.prices, asked = Math.ceil(size / 4);
		const words = Math.floor((closing(run, asked) ? left(run) - asked * input : beforeClosing(run, asked)) / output);
		need(words > 0, 'cap_reached', { cap_credits: run.cap_credits });
		need(switches.maker !== 'down', 'model_unavailable');
		const { cache_write, cache_read } = cached(run.model.id, body), fresh = Math.max(0, asked - cache_write - cache_read);
		const call = (async () => {
			response.writeHead(200, { 'content-type': 'text/event-stream', 'cache-control': 'no-store' });
			const tool = body.tools?.length ? switches.tools.shift() : undefined;
			const said = tool ? [] : answer.slice(0, Math.min(words, body.max_completion_tokens ?? body.max_tokens ?? Infinity));
			// The client may be gone. The maker is heard to the end all the same, because its numbers come last.
			const say = (more) => response.write(`data: ${JSON.stringify({ id: 'fake', object: 'chat.completion.chunk', created: 0, model: 'made-up', ...more })}\n\n`);
			for (const [i, word] of said.entries()) {
				say({ choices: [{ index: 0, delta: { content: i ? ` ${word}` : word }, finish_reason: null }] });
				await new Promise((done) => setTimeout(done, switches.word_ms));
				if (switches.maker === 'breaks') return response.destroy();
			}
			if (tool) say({ choices: [{ index: 0, delta: { tool_calls: [{ index: 0, id: `call-${switches.tools.length}`, type: 'function', function: { name: tool.name, arguments: JSON.stringify(tool.arguments) } }] }, finish_reason: null }] });
			say({ choices: [{ index: 0, delta: {}, finish_reason: tool ? 'tool_calls' : said.length < answer.length ? 'length' : 'stop' }] });
			say({ choices: [], usage: { prompt_tokens: asked, completion_tokens: said.length, total_tokens: asked + said.length, prompt_tokens_details: { cached_tokens: cache_read, cache_write_tokens: cache_write } } });
			run.used += fresh * input + cache_write * writes + cache_read * reads + said.length * output;
			response.end(`data: [DONE]\n\n: Bonekit-Credits-Left: ${Math.max(0, Math.floor(left(run) / 1e6))}\n: Bonekit-Closing: ${closing(run, asked)}\n\n`);
			Object.assign(note, { input: fresh, cache_write, cache_read, output: said.length });
		})();
		run.calls.push(call);
		return call;
	},
	'POST /fake/account'({ body: { account, credits, given = 0, plan } }) {
		const { credits: monthly = 0, ...about } = plan ?? {};
		need(account && [credits, given, monthly].every(whole));
		const token = signIn(account);
		// In the order in which they are used.
		Object.assign(accounts.get(account), { plan: plan ? about : null, lots: { plan: monthly, given, bought: credits } });
		return { token };
	},
	'POST /fake/run'({ body: { account, model, purpose, result, charged_credits, hours_ago } }) {
		const id = randomUUID();
		runs.set(id, { id, account: accounts.get(account), model: offered(model), purpose, started_at: new Date(Date.now() - hours_ago * 36e5).toISOString().replace(/\.\d+/, ''), ending: true, settled: { result, charged_credits } });
		return {};
	},
	'POST /fake/approve': ({ body }) => { waiting(body)[hasRoom(body.account) ? 'account' : 'wanted'] = body.account; return {}; },
	'POST /fake/deny': ({ body }) => { waiting(body).denied = true; return {}; },
	'POST /fake/switch': ({ body }) => (switches = Object.keys(body).length ? { ...switches, ...body } : usual),
};
const usable = () => { need(!switches.paused, 'account_paused'); need(!switches.off, 'service_off'); };
const hasRoom = (name) => [...sessions.values()].filter((device) => device.account.name === name && !device.revoked).length < switches.max_devices;
const waiting = (body) => [...codes.values()].find((code) => code.user_code === body.user_code) ?? refuse('not_found');

async function read(request) {
	const parts = [];
	let size = 0;
	for await (const part of request) if ((size += part.length) <= switches.max_bytes) parts.push(part);
	need(size <= switches.max_bytes, 'request_too_large', { max_bytes: switches.max_bytes });
	const text = Buffer.concat(parts).toString();
	if (/^application\/x-www-form-urlencoded/.test(request.headers['content-type'])) return { size, form: new URLSearchParams(text), body: {} };
	let body = {};
	try { if (text) body = JSON.parse(text); } catch { refuse('bad_request'); }
	need(body && typeof body === 'object');
	return { size, form: new URLSearchParams(), body };
}

const server = createServer(async (request, response) => {
	const began = Date.now(), note = {};
	const reply = (status, body, headers) => response.writeHead(status, { 'content-type': 'application/json', 'cache-control': 'no-store', ...headers }).end(JSON.stringify(body));
	// Only names that this program knows get into the log, never the address as it was asked for.
	const [path, words] = request.url.split('?'), query = new URLSearchParams(words);
	const [, id] = /^\/v1\/runs\/([0-9a-f-]{36})\/finish$/.exec(path) ?? [];
	const order = `${request.method} ${id ? '/v1/runs/{id}/finish' : path}`;
	const known = Object.hasOwn(calls, order);
	try {
		const sent = await read(request);
		need(known, 'not_found');
		if (switches.lose_finish && id) return request.socket.destroy();
		need(!switches.busy || order.includes('/fake/'), 'too_many_requests');
		const said = await calls[order]({ ...sent, request, response, note, id, query, address: `http://127.0.0.1:${server.address().port}` });
		if (said) reply(200, said);
	} catch (error) {
		// The words of any other error may quote the request, so only its kind is told.
		note.error = error instanceof Refusal ? error.code : error.name;
		const [status, error_description] = errors[note.error] ?? [500, 'Something is wrong in the gateway.'];
		if (response.headersSent) response.destroy();
		else reply(status, { error: errors[note.error] ? note.error : 'internal', error_description, ...error.more },
			{ 'bonekit-error': errors[note.error] ? note.error : 'internal', ...(errors[note.error]?.[0] === 429 && { 'retry-after': String(switches.retry_after) }) });
	}
	console.log(new Date().toISOString(), known ? order : 'unknown', response.statusCode, `${Date.now() - began}ms`, ...Object.entries(note).map(([key, value]) => `${key}=${value}`));
});
server.listen(Number(process.argv[2] ?? 0), '127.0.0.1', () => console.log(`http://127.0.0.1:${server.address().port}`));
