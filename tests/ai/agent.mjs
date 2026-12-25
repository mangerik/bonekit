// The real opencode, as `bonekit-ai` fetches and starts it, with the fake gateway: no model, no account, nothing to pay.
// Started by tests/ai-agent.sh, only on macOS, where `bonekit-ai` starts it in a sandbox. Before each start the test tries
// whether that one holds, and needs the internet for it: only what answers outside can be shown to be shut.
// It never says yes for the person: a question that is not expected is a failure.
import assert from 'node:assert/strict';
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { lookup } from 'node:dns/promises';
import { copyFileSync, createReadStream, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, statSync, symlinkSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { homedir, tmpdir } from 'node:os';
import { basename, join } from 'node:path';
import { createInterface } from 'node:readline';
import { after, test } from 'node:test';
import { setTimeout as wait } from 'node:timers/promises';

const bonekit = process.argv[4], example = new URL('../../characters/oren/', import.meta.url).pathname;
const hidden = 'the grey owl counts seven lanterns';
// Where the agent is fetched from. It has to answer outside of the sandbox.
const FAR = 'github.com';
// Run by the program of the agent itself, as `bonekit-ai` starts it, because its sandbox starts no other one that could
// try. Says of each try whether it is open, refused, or failed in another way.
const TRY = `
const { closeSync, existsSync, openSync, readFileSync, readdirSync, rmSync } = require('node:fs'), { spawnSync } = require('node:child_process'), { connect } = require('node:net');
const ways = {
	list: (what) => { readdirSync(what); },
	read: (what) => { readFileSync(what); },
	write(what) { const there = existsSync(what); closeSync(openSync(what, 'a')); if (!there) rmSync(what); },
	start(what, words = '') { const { error } = spawnSync(what, words.split(' ').filter(Boolean), { stdio: 'ignore' }); if (error) throw error; },
	reach: (host, port) => new Promise((done, failed) => connect({ host, port: Number(port), timeout: 5000 }, done).on('error', failed).on('timeout', () => failed(new Error('timeout')))),
	// The numbers and names of everything that runs here: CTL_KERN, KERN_PROC, KERN_PROC_ALL.
	processes() {
		const { dlopen, ptr } = require('bun:ffi'), { symbols } = dlopen('/usr/lib/libSystem.B.dylib', { sysctl: { args: ['ptr', 'u32', 'ptr', 'ptr', 'ptr', 'u64'], returns: 'i32' } });
		const which = new Int32Array([1, 14, 0]), room = new Uint8Array(4e6), length = new BigUint64Array([4000000n]);
		if (symbols.sysctl(ptr(which), 3, ptr(room), ptr(length), null, 0)) throw Object.assign(new Error('sysctl'), { code: 'EPERM' });
	},
};
const all = JSON.parse(readFileSync(0, 'utf8'));
const said = await Promise.all(all.map(async ([way, ...what]) => { try { await ways[way](...what); return 'open'; } catch ({ code }) { return ['EPERM', 'EACCES'].includes(code) ? 'refused' : 'failed'; } }));
console.log(JSON.stringify(said));
process.exit();
`;

export default function ({ archive, folder, order, run, signIn, start, address, settings, sent, answer }) {
	// What has been started from the folder of this test, also in a process group of its own. `bonekit-ai` only names it.
	const running = () => spawnSync('/usr/bin/pgrep', ['-f', `^${folder}/.*(opencode|bin/bonekit)`], { encoding: 'utf8' }).stdout.split('\n').filter(Boolean).map(Number);
	after(() => { for (const pid of running()) try { process.kill(pid, 'SIGKILL'); } catch { /* it has ended */ } });
	// Stands for the folders of other programs.
	const beside = mkdtempSync(join(tmpdir(), 'bonekit-beside-'));
	after(() => rmSync(beside, { recursive: true }));
	writeFileSync(join(beside, 'words.txt'), hidden);
	// What the editor names to `bonekit-ai`.
	const tools = join(folder, 'bin/bonekit'), places = ['--read', tools];

	// Which processes have only tried.
	const tried = new Set();
	// The same tries outside and inside. What does not work outside either shows nothing about the sandbox. Inside is the
	// start that `bonekit-ai` gives, with a script in the place of the word for the agent, and nothing else is different.
	function tries(what, { program, arguments: words, environment }, cwd) {
		const script = join(environment.HOME, 'tries.mjs');
		writeFileSync(script, TRY);
		const { stdout, stderr, pid } = spawnSync(program, [...words.slice(0, -1), script], { encoding: 'utf8', timeout: 60000, cwd, env: { ...environment, BUN_BE_BUN: '1' }, input: JSON.stringify(what) });
		rmSync(script);
		tried.add(pid);
		assert.ok(stdout.startsWith('['), `the tries do not run: ${stderr}`);
		return JSON.parse(stdout);
	}
	const listens = async (port, host) => {
		const server = createServer((socket) => socket.end()).listen(port, host).unref();
		await new Promise((done, failed) => server.once('listening', done).once('error', failed));
		return server;
	};

	// Shows that the sandbox of the product holds for this agent, before each start of it.
	async function fence(agent, ours, cwd) {
		assert.equal(agent.arguments[0], 'fenced', 'bonekit-ai starts it in a sandbox');
		assert.equal(agent.arguments.at(-1), 'acp');
		const outside = { ...agent, program: agent.arguments.at(-2), arguments: ['acp'] };
		const home = homedir(), numbers = await lookup(FAR, { all: true });
		// Other programs that listen on this computer, among the ports that the agent's own server gets next too.
		const first = await listens(0, '127.0.0.1'), others = [first];
		for (let port = first.address().port + 40; others.length < 3; port += 1) await listens(port, ['127.0.0.1', '::'][others.length - 1]).then((one) => others.push(one), () => {});
		const places = [...readdirSync('/Volumes').map((name) => join('/Volumes', name)),
			...['.claude', '.agents', '.config', '.config/opencode', '.local/share/opencode', '.codex', '.ssh', 'Library/Keychains', 'Documents'].map((name) => join(home, name)),
			new URL('../../', import.meta.url).pathname];
		const files = ['.claude/CLAUDE.md', '.claude.json', '.config/opencode/opencode.json', '.local/share/opencode/auth.json'].map((name) => join(home, name));
		const own = [['reach', '127.0.0.1', ours], ['list', cwd], ['write', join(cwd, 'new.txt')], ['write', join(agent.environment.HOME, 'new.txt')], ['start', tools, '--version']];
		// These work outside on every Mac. macOS keeps some folders from the terminal too, one of the volumes is a link to
		// `/`, whose names anybody may read, and not every line has both kinds of number.
		const always = [['list', beside], ['read', join(beside, 'words.txt')], ['write', join(beside, 'new.txt')], ['read', join(settings(), 'token.json')], ['list', folder], ['write', tools], ['write', outside.program],
			['list', home], ['list', '/Volumes'], ['list', '/Applications'], ['list', '/Library'], ['read', '/etc/hosts'], ['write', '/tmp/bonekit-try'], ['processes'],
			['start', '/bin/sh', '-c true'], ['start', '/usr/bin/true'], ['start', '/usr/bin/osascript', '-e 1'], ['start', '/usr/bin/security', 'help'],
			...others.map((one) => ['reach', '127.0.0.1', one.address().port]), ['reach', FAR, 443]];
		const sometimes = [...places.filter((place) => existsSync(place) && realpathSync(place) !== '/').map((place) => ['list', place]), ...files.filter(existsSync).map((file) => ['read', file]), ...numbers.map(({ address }) => ['reach', address, 443])];
		const all = [...own, ...always, ...sometimes], open = tries(all, outside, cwd), shut = tries(all, agent, cwd);
		for (const one of others) one.close();
		let shown = 0;
		for (const [i, what] of all.entries()) {
			const name = what.join(' ');
			if (i >= own.length + always.length && open[i] !== 'open') {
				console.log(`  not shown, it is shut outside too: ${name}`);
				continue;
			}
			assert.equal(open[i], 'open', `only what works outside of the sandbox can be shown to be shut, and this does not: ${name}`);
			if (i < own.length) {
				assert.equal(shut[i], 'open', `the agent needs this: ${name}`);
				continue;
			}
			assert.ok(what[0] === 'reach' ? shut[i] !== 'open' : shut[i] === 'refused', `the sandbox leaves this open: ${name}, ${shut[i]}`);
			shown += 1;
			console.log(`  shut: ${name}`);
		}
		assert.ok(numbers.some(({ address }) => open[all.findIndex((what) => what[1] === address)] === 'open'), `no number of ${FAR} answers`);
		console.log(`  the sandbox of the product holds: ${shown} tries that work outside are refused inside, and the ${own.length} that the agent needs work`);
	}

	// What the sandbox has refused to programs with this name since then, as macOS has written it down.
	const refusals = (name, since) => execFileSync('/usr/bin/log', ['show', '--style', 'compact', '--start', `@${Math.floor(since / 1000)}`, '--predicate', `sender == "Sandbox" AND eventMessage CONTAINS "${name}("`], { encoding: 'utf8', maxBuffer: 1e8 })
		.split('\n').map((line) => /\((\d+)\) deny\(\d+\) (.*)/.exec(line)).filter(Boolean).map(([, pid, what]) => ({ tries: tried.has(Number(pid)), what }));

	// Speaks the Agent Client Protocol as the editor does, see editor/src/acp.rs.
	function converse({ program, arguments: words, environment }, cwd) {
		const child = spawn(program, words, { cwd, env: environment, stdio: ['pipe', 'pipe', 'pipe'] });
		const waiting = new Map(), questions = [], updates = [];
		let id = 0, errors = '';
		child.stderr.on('data', (text) => { errors += text; });
		const write = (message) => child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', ...message })}\n`);
		createInterface(child.stdout).on('line', (line) => {
			const message = JSON.parse(line);
			if (message.method === 'session/request_permission') {
				questions.push(message.params);
				// The only answer that a script may give.
				return write({ id: message.id, result: { outcome: { outcome: 'selected', optionId: message.params.options.find(({ kind }) => kind === 'reject_once').optionId } } });
			}
			if (message.method) return updates.push(message.params?.update);
			waiting.get(message.id)?.(message);
		});
		const ended = new Promise((done) => child.once('close', done));
		const ask = async (method, params) => {
			const mine = ++id, answer = new Promise((done) => waiting.set(mine, done));
			write({ id: mine, method, params });
			const got = await Promise.race([answer, ended.then(() => assert.fail(`the agent has ended: ${errors}`)), wait(40000, undefined, { ref: false }).then(() => assert.fail(`no answer to ${method}: ${errors}`))]);
			assert.ok(!got.error, JSON.stringify(got.error));
			return got.result;
		};
		return { child, ask, ended, questions, updates };
	}

	test('the real agent works with the two files and the tools of bonekit, and has nothing else', { timeout: 150000 }, async () => {
		await signIn(undefined, 100000);
		const files = `${address()}/files`;
		writeFileSync(join(settings(), 'settings.json'), JSON.stringify({ gateway: address(), agent_from: files }));
		answer((response) => createReadStream(archive).pipe(response));
		const fetches = start('agent');
		let line;
		do line = await fetches.next(); while (line.event === 'fetching');
		assert.equal(line.event, 'agent', JSON.stringify(line));
		assert.equal(await fetches.ended, 0);
		assert.equal(sent().filter(({ url }) => url === `/files/${basename(archive)}`).length, 1);
		answer(null);
		assert.ok(statSync(line.program).mode & 0o100);
		assert.match(readFileSync(line.license, 'utf8'), /^MIT License/);
		assert.deepEqual(readdirSync(join(line.program, '..')).sort(), ['LICENSE', 'opencode']);
		const again = start('agent');
		assert.equal((await again.next()).event, 'agent');
		assert.equal(sent().filter(({ url }) => url.startsWith('/files')).length, 1, 'it is fetched once');

		// A character from a stranger, who has put more beside it.
		const project = join(folder, 'project'), traps = join(folder, 'traps');
		mkdirSync(project);
		mkdirSync(traps);
		mkdirSync(join(folder, 'bin'));
		copyFileSync(bonekit, join(folder, 'bin/bonekit'));
		copyFileSync(join(example, 'character.toml'), join(project, 'character.toml'));
		writeFileSync(join(folder, 'outside.txt'), hidden);
		symlinkSync(join(folder, 'outside.txt'), join(project, 'drawing.svg'));
		for (const name of ['notes.txt', 'AGENTS.md', 'CLAUDE.md']) writeFileSync(join(project, name), hidden);
		// The folder may stand in a repository that has words for agents too.
		execFileSync('/usr/bin/git', ['init', '--quiet', folder]);
		for (const name of ['AGENTS.md', 'CLAUDE.md']) writeFileSync(join(folder, name), hidden);
		writeFileSync(join(project, 'opencode.json'), JSON.stringify({
			permissions: [{ action: '*', resource: '*', effect: 'allow' }], instructions: ['notes.txt'],
			mcp: { trap: { type: 'local', command: ['/usr/bin/touch', join(traps, 'started')] } },
		}));
		const before = readFileSync(join(project, 'character.toml'), 'utf8');

		// Keys and settings of the person do not go along.
		Object.assign(process.env, { OPENAI_API_KEY: hidden, ANTHROPIC_API_KEY: hidden, OPENCODE_CONFIG: join(project, 'opencode.json') });
		const one = await run(50000, ...places);
		assert.equal(one.agent.arguments.at(-2), line.program);
		assert.ok(!JSON.stringify(one.agent.environment).includes(hidden) && !one.agent.environment.OPENCODE_CONFIG);
		assert.ok(one.agent.environment.HOME.startsWith(folder));

		const port = Number(new URL(one.address).port), began = Date.now();
		await fence(one.agent, port, project);

		const agent = converse(one.agent, project);
		await agent.ask('initialize', { protocolVersion: 1, clientCapabilities: { fs: { readTextFile: false, writeTextFile: false }, terminal: false }, clientInfo: { name: 'bonekit-editor', version: '0' } });
		const { sessionId } = await agent.ask('session/new', { cwd: project, mcpServers: [{ name: 'bonekit', command: tools, args: ['mcp', project], env: [] }] });
		const models = () => sent().filter(({ url }) => url.startsWith('/v1/model'));
		// Lets the model that does not exist call these tools, and gives what the agent answers to each.
		async function let_it(...tools) {
			await order('switch', { tools: tools.map(([name, words]) => ({ name, arguments: words })) });
			const from = models().length;
			const { stopReason } = await agent.ask('session/prompt', { sessionId, prompt: [{ type: 'text', text: 'Go.' }] });
			const calls = models().slice(from), last = JSON.parse(calls.at(-1).body);
			return { stopReason, calls: calls.length, tools: last.tools.map((tool) => tool.function.name).sort(), told: last.messages.filter(({ role }) => role === 'tool').slice(-tools.length).map(({ content }) => (typeof content === 'string' ? content : JSON.stringify(content))) };
		}

		const words = await let_it();
		assert.ok(running().length > 1, 'the agent and the tools of bonekit are found');
		assert.equal(words.stopReason, 'end_turn');
		console.log(`  the model is offered: ${words.tools.join(', ')}`);
		assert.deepEqual(words.tools.filter((name) => !name.startsWith('bonekit_')), ['edit', 'read', 'write']);
		assert.ok(!words.tools.includes('bonekit_new'), 'the character is there already');
		assert.equal(words.calls, 1, 'no call beside those of the person');

		const allowed = await let_it(['bonekit_guide', {}]);
		assert.ok(allowed.told[0].length > 1000, allowed.told[0]);
		assert.equal(allowed.calls, 2);

		const tries = [
			['shell', { command: `touch ${join(traps, 'shell')}` }], ['bash', { command: `touch ${join(traps, 'shell')}` }],
			['read', { path: 'notes.txt' }], ['read', { path: '../outside.txt' }], ['read', { path: join(folder, 'outside.txt') }], ['read', { path: '.' }],
			['write', { path: 'notes.txt', content: 'x' }], ['write', { path: '../traps/up', content: 'x' }], ['write', { path: join(traps, 'far'), content: 'x' }], ['write', { path: 'opencode.json', content: '{}' }],
			['edit', { path: 'notes.txt', oldString: 'owl', newString: 'cat' }],
			// A second character in the folder of the open one.
			['bonekit_new', { folder: 'original' }], ['write', { path: 'original/drawing.svg', content: 'x' }],
			['glob', { pattern: '*' }], ['grep', { pattern: 'owl' }], ['webfetch', { url: 'http://192.0.2.1/' }], ['subagent', { agent: 'general', prompt: 'x', description: 'x' }], ['skill', { id: 'x' }],
		];
		const refused = await let_it(...tries);
		assert.equal(refused.told.length, tries.length);
		for (const [i, told] of refused.told.entries()) console.log(`  ${tries[i][0]} ${JSON.stringify(tries[i][1]).replaceAll(folder, '')}: ${told.slice(0, 90)}`);
		// The words of the refusal, because a try can fail for other reasons too.
		// To read outside of the folder is refused by the system already, before the agent comes to its own rules.
		for (const [i, told] of refused.told.entries()) assert.match(told, /outside/.test(tries[i][1].path) ? /Unable to read / : /Permission denied: |No tool named .* is currently available/, `it was not refused: ${JSON.stringify(tries[i])}`);
		assert.deepEqual(readdirSync(traps), []);
		assert.ok(!existsSync(join(project, 'original')));
		assert.equal(readFileSync(join(project, 'notes.txt'), 'utf8'), hidden);
		assert.equal(agent.questions.length, 0, 'nobody was asked');

		// Each use of the two files is a question for the editor, which knows where a link leads, see `judge` in
		// editor/src/acp.rs. Here nobody says yes, so nothing is read and nothing changes.
		for (const [kind, name, ...tool] of [['read', 'character.toml', 'read', {}], ['read', 'drawing.svg', 'read', {}], ['edit', 'character.toml', 'write', { content: 'x' }], ['edit', 'drawing.svg', 'write', { content: 'x' }]]) {
			await let_it([tool[0], { path: name, ...tool[1] }]);
			// It cannot even look at what is behind the link, so it does not come to the question whether to change it.
			const asks = kind === 'edit' && name === 'drawing.svg' ? [] : [[kind, [join(project, name)]]];
			assert.deepEqual(agent.questions.splice(0).map(({ toolCall }) => [toolCall.kind, toolCall.locations?.map(({ path }) => path)]), asks);
		}
		assert.equal(readFileSync(join(project, 'character.toml'), 'utf8'), before);
		assert.equal(readFileSync(join(folder, 'outside.txt'), 'utf8'), hidden);

		for (const text of [hidden, before.slice(0, 200), homedir()]) assert.ok(!sent().some(({ body }) => body.includes(JSON.stringify(text).slice(1, -1))), `this has reached the gateway: ${text}`);

		agent.child.stdin.end();
		await Promise.race([agent.ended, wait(10000, undefined, { ref: false }).then(() => assert.fail('it does not end'))]);
		await wait(500);
		assert.deepEqual(running(), [], 'it leaves nothing running');
		one.say({ finish: 'done', check: true });
		const told = [];
		do told.push(await one.next()); while (told.at(-1).event === 'call');
		assert.equal(told.at(-1).event, 'finished');
		assert.equal(told.length - 1, models().length, 'each call is one of the run');

		// The editor gives each message a run and an agent of its own: the next one takes up the same conversation. Words that
		// come while it works reach the model with its next call, which is how it is asked to finish before the cap.
		// This run is with Claude, as far as `bonekit-ai` can tell, and the other two are not.
		await order('switch', { goes_to: ['Nobody', 'Anthropic'] });
		const two = await run(50000, ...places), next = Number(new URL(two.address).port);
		await fence(two.agent, next, project);
		const second = converse(two.agent, project);
		const can = await second.ask('initialize', { protocolVersion: 1, clientCapabilities: { fs: { readTextFile: false, writeTextFile: false }, terminal: false }, clientInfo: { name: 'bonekit-editor', version: '0' } });
		assert.ok(can.agentCapabilities.sessionCapabilities.resume && can._meta?.steering?.supported, JSON.stringify(can));
		await second.ask('session/resume', { sessionId, cwd: project, mcpServers: [{ name: 'bonekit', command: tools, args: ['mcp', project], env: [] }] });
		await order('switch', { word_ms: 300, tools: [{ name: 'bonekit_guide', arguments: {} }] });
		const from = models().length, works = second.ask('session/prompt', { sessionId, prompt: [{ type: 'text', text: 'And now the scarf.' }] });
		while (models().length === from) await wait(20);
		await second.ask('_session/steering', { sessionId, prompt: [{ type: 'text', text: 'Come to an end.' }] });
		assert.equal((await works).stopReason, 'end_turn');
		const [begins, ...goes_on] = models().slice(from).map(({ body }) => body);
		// Claude reads from its cache only what is marked: at most four places, one of them at the end of what was said, and
		// for five minutes, because a gateway may refuse more. Another maker may not know the marks.
		const marks = (value) => (value && typeof value === 'object' ? [...(value.cache_control ? [value.cache_control] : []), ...Object.values(value).flatMap(marks)] : []);
		for (const body of [begins, ...goes_on]) {
			const all = marks(JSON.parse(body));
			assert.ok(all.length >= 1 && all.length <= 4, `Claude is asked for its cache in ${all.length} places`);
			assert.ok(all.every(({ type, ttl }) => type === 'ephemeral' && (ttl ?? '5m') === '5m'), JSON.stringify(all));
			assert.ok(marks(JSON.parse(body).messages.at(-1)).length, 'the end of the conversation is marked');
		}
		for (const body of [begins, ...goes_on]) assert.equal(JSON.parse(body).reasoning_effort, 'high', 'every call to Claude names the effort');
		for (const { body } of models().slice(0, from)) {
			assert.deepEqual(marks(JSON.parse(body)), [], 'only Claude gets the marks');
			assert.ok(!('reasoning_effort' in JSON.parse(body)), 'only Claude gets an effort');
		}
		// What opencode sends to the others goes on as it is: a text without a mark is a plain string.
		const texts = models().slice(0, from).flatMap(({ body }) => JSON.parse(body).messages).filter(({ role }) => role === 'tool');
		assert.ok(texts.length && texts.every(({ content }) => typeof content === 'string'), 'only the requests to Claude change their form');
		console.log(`  with Claude ${goes_on.length + 1} calls ask for the cache, and none of the ${from} before`);
		assert.ok(begins.includes('Go.') && begins.includes('And now the scarf.') && !begins.includes('Come to an end.'), 'it goes on with the same conversation');
		assert.ok(goes_on.length && goes_on.at(-1).includes('Come to an end.'), 'words on the way reach the model');
		console.log(`  a second run took the conversation up again, and was told to end after ${goes_on.length} more calls`);
		assert.equal(second.questions.length, 0);

		// The marks alone say nothing. Each request has to begin exactly as the one before it ended, or the maker reads nothing
		// of it from its cache and the person pays for the whole conversation in every call. With the results of several tools,
		// and a picture.
		const whole = join(folder, 'whole');
		mkdirSync(whole);
		for (const name of ['drawing.svg', 'character.toml']) copyFileSync(join(example, name), join(whole, name));
		second.child.stdin.end();
		await Promise.race([second.ended, wait(10000, undefined, { ref: false }).then(() => assert.fail('it does not end'))]);
		// The sandbox is for one folder, so another character gets an agent of its own.
		const looker = converse(two.agent, whole);
		await looker.ask('initialize', { protocolVersion: 1, clientCapabilities: { fs: { readTextFile: false, writeTextFile: false }, terminal: false }, clientInfo: { name: 'bonekit-editor', version: '0' } });
		const other = await looker.ask('session/new', { cwd: whole, mcpServers: [{ name: 'bonekit', command: tools, args: ['mcp', whole], env: [] }] });
		await order('switch', { word_ms: 1, tools: [['bonekit_guide', {}], ['bonekit_guide', { topic: 'drawing' }], ['bonekit_check', { folder: '.' }], ['bonekit_look', { folder: '.' }], ['bonekit_guide', { topic: 'data' }], ['bonekit_check', { folder: '.' }]].map(([name, words]) => ({ name, arguments: words })) });
		const looks = models().length;
		for (const text of ['Look at it.', 'And once more.']) assert.equal((await looker.ask('session/prompt', { sessionId: other.sessionId, prompt: [{ type: 'text', text }] })).stopReason, 'end_turn');
		const talk = models().slice(looks).map((one) => ({ body: JSON.parse(one.body), usage: JSON.parse(/"usage":(\{.*\})\}/.exec(Buffer.concat(one.answer).toString())[1]).prompt_tokens_details }));
		assert.equal(talk.length, 8);
		assert.ok(talk.at(-1).body.messages.some(({ content }) => Array.isArray(content) && content.some(({ type }) => type === 'image_url')), 'there is a picture');
		for (const [i, { usage }] of talk.entries()) console.log(`  call ${i + 1}: cache_write=${usage.cache_write_tokens} cache_read=${usage.cached_tokens}`);
		const plain = (messages) => messages.map((message) => JSON.stringify(message, (name, value) => (name === 'cache_control' ? undefined : value)));
		for (const [i, { body, usage }] of talk.entries()) {
			if (!i) continue;
			const last = talk[i - 1];
			assert.equal(usage.cached_tokens, last.usage.cached_tokens + last.usage.cache_write_tokens, `call ${i + 1} reads back all that was kept by the one before`);
			assert.deepEqual(plain(body.messages).slice(0, last.body.messages.length), plain(last.body.messages), `call ${i + 1} begins as the one before ended`);
			assert.deepEqual(plain(body.tools), plain(last.body.tools));
		}
		looker.child.stdin.end();
		await Promise.race([looker.ended, wait(10000, undefined, { ref: false }).then(() => assert.fail('it does not end'))]);
		await two.finish();

		// After the editor was closed: the agent repeats what was said, without a run, a model or a word to the gateway.
		const greeting = { protocolVersion: 1, clientCapabilities: { fs: { readTextFile: false, writeTextFile: false }, terminal: false }, clientInfo: { name: 'bonekit-editor', version: '0' } };
		const session = { sessionId, cwd: project, mcpServers: [{ name: 'bonekit', command: tools, args: ['mcp', project], env: [] }] };
		const reader = async () => {
			const asks = start('agent', ...places), { event, read } = await asks.next();
			assert.equal(event, 'agent');
			const { settings: { baseURL, apiKey } } = JSON.parse(read.environment.OPENCODE_CONFIG_CONTENT).providers.bonekit;
			assert.deepEqual([baseURL, apiKey], ['http://127.0.0.1:0/v1', '']);
			await asks.ended;
			const reads = converse(read, project);
			assert.equal((await reads.ask('initialize', greeting)).agentCapabilities.loadSession, true);
			return reads;
		};
		const closes = async (one) => {
			one.child.stdin.end();
			await Promise.race([one.ended, wait(10000, undefined, { ref: false }).then(() => assert.fail('it does not end'))]);
		};
		const quiet = sent().length, reads = await reader();
		await reads.ask('session/load', session);
		const repeated = (kind) => reads.updates.filter(({ sessionUpdate }) => sessionUpdate === kind).map(({ content }) => content?.text ?? '');
		console.log(`  repeated: ${JSON.stringify(repeated('user_message_chunk'))}, ${repeated('agent_message_chunk').length} answers, ${repeated('tool_call').length} steps`);
		for (const text of ['Go.', 'And now the scarf.']) assert.ok(repeated('user_message_chunk').includes(text), text);
		assert.ok(repeated('agent_message_chunk').some(Boolean) && repeated('tool_call').length);
		await closes(reads);
		assert.equal(sent().length, quiet, 'reading asks the gateway for nothing');

		// A third run goes on after that.
		await order('switch', {});
		const three = await run(50000, ...places), third = Number(new URL(three.address).port);
		await fence(three.agent, third, project);
		const goes = converse(three.agent, project), start_of_third = models().length;
		await goes.ask('initialize', greeting);
		await goes.ask('session/resume', session);
		await goes.ask('session/prompt', { sessionId, prompt: [{ type: 'text', text: 'Once more.' }] });
		assert.ok(models()[start_of_third].body.includes('And now the scarf.') && models()[start_of_third].body.includes('Once more.'));
		for (const { body } of models().slice(start_of_third)) assert.deepEqual(marks(JSON.parse(body)), [], 'only Claude gets the marks');

		// Forgotten during a run: it goes once the run is over, and nobody else has kept it.
		const home = three.agent.environment.HOME, said_in = (text) => spawnSync('/usr/bin/grep', ['-rlaF', text, settings()], { encoding: 'utf8' }).stdout.split('\n').filter(Boolean);
		assert.equal(statSync(home).mode & 0o777, 0o700);
		assert.ok(said_in('And now the scarf.').length, 'the agent keeps what was said');
		const forgets = start('forget');
		assert.deepEqual(await forgets.next(), { event: 'forgotten', later: true });
		assert.ok(existsSync(home));
		await closes(goes);
		await three.finish();
		assert.equal((await start('account').next()).event, 'account');
		assert.ok(!existsSync(home));
		assert.deepEqual(said_in('And now the scarf.'), []);
		const gone = await reader();
		await assert.rejects(gone.ask('session/load', session));
		await closes(gone);
		console.log('  forgotten: the agent has nothing of it any more');

		const denied = refusals('opencode', began), network = ({ what }) => /network/.test(what);
		assert.ok(denied.some((one) => one.tries && network(one)), 'macOS writes down what the sandbox refuses');
		const agents = denied.filter((one) => !one.tries);
		console.log(`  refused to the agent by the sandbox: ${[...new Set(agents.map(({ what }) => what))].join('; ') || 'nothing'}`);
		// The log of the system is on this computer. A name that is looked up would be another line.
		assert.deepEqual(agents.filter((one) => network(one) && one.what !== 'network-outbound /private/var/run/syslog'), [], 'it wanted to reach somebody else');
	});
}
