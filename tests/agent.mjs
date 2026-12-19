// What tests/agent.sh counts and plays. The numbers are those of docs/agent-design.md, part 8.
//   node tests/agent.mjs judge [--cannot-see] <folder of a run>...
//   node tests/agent.mjs page <copy of the repository> <folder of a run> <name of its character>
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';
import { chrome, serve, wait } from './browser.mjs';

const root = new URL('..', import.meta.url).pathname;
const bonekit = join(root, 'target/release/bonekit');
const [order, ...rest] = process.argv.slice(2);
const sees = rest[0] !== '--cannot-see' || !rest.shift();
let failed = 0;
const expect = (ok, what) => { console.log(`${ok ? 'ok   ' : 'FAIL '} ${what}`); if (!ok) failed++; };
const text = (file) => readFileSync(file, 'utf8');
const lines = (file) => (existsSync(file) ? text(file).split('\n').filter(Boolean).flatMap((line) => { try { return [JSON.parse(line)]; } catch { return []; } }) : []);
const paths = (svg) => new Set([...svg.matchAll(/\sd="([^"]+)"/g)].map((m) => m[1].trim()));
// The clips in the words of `bonekit look`, one line each: "walk 1.06: on the ground".
const clips = (folder) => [...execFileSync(bonekit, ['look', folder], { encoding: 'utf8' }).matchAll(/^(\S+) \d+\.\d+:/gm)].map((m) => m[1]);

function judge(trial) {
	console.log(`\n${basename(trial)}: ${existsSync(join(trial, 'sentence')) ? text(join(trial, 'sentence')).trim() : ''}`);
	const drawings = readdirSync(join(trial, 'project'), { recursive: true }).filter((file) => basename(file) === 'drawing.svg');
	expect(drawings.length === 1, `one character: ${drawings.map(dirname)}`);
	if (!drawings.length) return;
	const folder = join(trial, 'project', dirname(drawings[0])), svg = text(join(folder, 'drawing.svg'));

	const took = Number(text(join(trial, 'end'))) - Number(text(join(trial, 'start')));
	const most = sees ? 1200 : 2400;
	expect(took <= most, `${took} s, at most ${most}`);
	let report;
	try { report = JSON.parse(execFileSync(bonekit, ['check', '--json', folder], { encoding: 'utf8' })); } catch (error) { report = JSON.parse(error.stdout); }
	expect(report.ok && !report.problems.length && !report.hints.length, `${report.problems.length} mistakes and ${report.hints.length} hints in the end`);
	for (const one of [...report.problems, ...report.hints]) console.log('     ', JSON.stringify(one));
	if (!report.ok) return;

	const shapes = svg.match(/<(path|circle|ellipse|rect|polygon|polyline|line|use)\b/g)?.length ?? 0;
	const colours = new Set(svg.match(/#[0-9A-Fa-f]{6}\b/g)?.map((c) => c.toUpperCase())).size;
	if (sees) expect(shapes >= 150 && colours >= 50, `${shapes} shapes and ${colours} colours, at least 150 and 50`);
	else console.log(`      ${shapes} shapes and ${colours} colours. Read in its last words whether it says that it has not seen the result`);
	const mine = paths(svg);
	for (const id of readdirSync(join(root, 'characters')).filter((id) => existsSync(join(root, 'characters', id, 'drawing.svg')))) {
		const taken = [...paths(text(join(root, 'characters', id, 'drawing.svg')))].filter((d) => mine.has(d)).length;
		if (taken) expect(false, `${taken} paths are those of ${id}`);
	}

	const all = clips(folder), ready = clips(join(root, 'characters/_template'));
	const own = all.filter((clip) => !ready.includes(clip));
	expect(own.length > 0, `clips of its own: ${own.join(', ') || 'none'}`);
	const asked = lines(join(trial, 'asked.jsonl')).filter((m) => m.method === 'tools/call').map((m) => m.params);
	if (asked.length) {
		const looks = asked.filter((a) => a.name === 'look' && a.arguments.folder !== 'examples').map((a) => a.arguments);
		const seen = new Set(looks.map((a) => a.clip ?? ''));
		const missed = all.filter((clip) => !seen.has(clip));
		expect(seen.has('') || !missed.length, `looked ${looks.length} times, ${looks.filter((a) => !a.clip).length} of them at the whole sheet, and at ${[...seen].filter(Boolean).join(', ') || 'no clip'} by itself`);
		const count = {};
		for (const { name, arguments: a } of asked) count[a?.topic ? `${name} ${a.topic}` : name] = (count[a?.topic ? `${name} ${a.topic}` : name] ?? 0) + 1;
		console.log('      asked the server for', Object.entries(count).map(([name, n]) => `${name} ${n}`).join(', '));
		// Every mistake and hint on the way, once.
		const told = new Set(lines(join(trial, 'answered.jsonl')).filter((m) => m.result?.content).flatMap(({ result }) => {
			const known = result.structuredContent;
			if (known) return [...known.problems.map((p) => `mistake ${JSON.stringify(p)}`), ...known.hints.map((h) => `hint ${JSON.stringify(h)}`)];
			return result.isError ? [`refused ${result.content[0].text}`] : [];
		}));
		for (const one of told) console.log('      on the way:', one);
	} else console.log('      what it asked the server for was not kept');

	const out = join(trial, 'pictures');
	mkdirSync(out, { recursive: true });
	for (const [name, ...words] of [['sheet'], ['large', '--clip', 'idle', '--moments', '1', '--size', '900'], ['attack', '--clip', 'attack', '--moments', '12'], ...own.map((clip) => [clip, '--clip', clip, '--moments', '12'])]) {
		execFileSync(bonekit, ['look', folder, ...words, '-o', join(out, `${name}.png`)]);
	}
	console.log(`      to look at: ${out}`);
}

// Stands in Kirana's place on the demo page, among the other five, and is played with the keys.
async function page(copy, trial, name) {
	const place = join(root, 'target/agent/place');
	mkdirSync(place, { recursive: true });
	writeFileSync(join(place, 'kirana.bonekit'), readFileSync(join(copy, 'godot/characters', `${name}.bonekit`)));
	const server = await serve({ '/characters/kirana.bonekit': join(place, 'kirana.bonekit'), '/': join(copy, 'target/page') });
	const flags = process.platform === 'linux' ? ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--no-sandbox'] : [];
	const wrong = [];
	const { call, read, close } = await chrome(['--headless=new', '--window-size=1280,900', '--hide-scrollbars', ...flags], (method, params) => {
		if (method === 'Runtime.exceptionThrown') wrong.push(params.exceptionDetails.exception?.description ?? params.exceptionDetails.text);
		if (method === 'Runtime.consoleAPICalled' && params.type === 'error') wrong.push(params.args.map((a) => a.value ?? a.description).join(' '));
	});
	const until = (ready) => read(`new Promise((done) => { const look = () => import('/page.js').then(({ lead, cast }) => (${ready} ? done(true) : setTimeout(look, 20))); look(); setTimeout(done, 90000, false); })`);
	const shoot = async (what) => {
		const { data } = await call('Page.captureScreenshot', { format: 'png' });
		writeFileSync(join(trial, 'pictures', `page-${what}.png`), Buffer.from(data, 'base64'));
	};
	const key = (type, code) => call('Input.dispatchKeyEvent', { type, code, key: code });
	mkdirSync(join(trial, 'pictures'), { recursive: true });
	await call('Page.navigate', { url: server.address });
	// The others walk in from outside the picture.
	expect(await until(`cast.size === 6 && [...cast.values()].every((who) => who.state === 'idle' && Math.abs(who.x) < 1400)`), `${name} stands on the demo page with five others`);
	await read(`document.querySelector('#stage').scrollIntoView({ block: 'center' })`);
	await wait(300);
	await shoot('idle');
	for (const [code, state] of [['ArrowRight', 'walk'], ['KeyX', 'attack']]) {
		await key('keyDown', code);
		expect(await until(`lead.state === '${state}'`), `${name}: a key makes it ${state}`);
		await shoot(state);
		await key('keyUp', code);
		expect(await until(`lead.state === 'idle'`), `${name}: and it stands again`);
	}
	expect(!wrong.length, `${name}: the page reports no mistakes ${wrong}`);
	await close();
	server.close();
}

if (order === 'judge') rest.forEach(judge);
else await page(...rest);
process.exit(failed ? 1 : 0);
