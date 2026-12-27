// Checks the player for web pages in a browser: against the pictures of Godot, what a page needs from it, and the demo
// page it drives, which tools/build-page.sh makes.
//   node tests/player.mjs <folder with the pictures of tests/pictures.gd> [--safari]
//   node tests/player.mjs --page     only the demo page, and its version with Godot, see tools/build-godot-page.sh
// Chrome runs without a window. Safari cannot be controlled without changing its settings, so it only opens the page,
// which checks itself and sends back what it found; the tab stays open.
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { chrome, serve, wait } from './browser.mjs';

const root = new URL('..', import.meta.url).pathname;
const [safari, only] = ['--safari', '--page'].map((word) => process.argv.includes(word));
const painted = resolve(process.argv[2]);
let failed = 0, ended, lines = 0;

const complain = (method, params) => {
	if (method === 'Runtime.exceptionThrown') fail(`exception: ${params.exceptionDetails.exception?.description ?? params.exceptionDetails.text}`);
	if (method === 'Runtime.consoleAPICalled' && params.type !== 'log') fail(`console: ${params.args.map((a) => a.value ?? a.description).join(' ')}`);
	if (method === 'Log.entryAdded' && params.entry.level === 'error') fail(`browser: ${params.entry.text} ${params.entry.url ?? ''}`);
};
const fail = (what) => { console.log(`FAIL  ${what}`); failed++; };
const expect = (ok, what, detail) => { lines++; ok ? console.log(`ok    ${what}`) : fail(`${what}: ${JSON.stringify(detail)}`); };

async function run(query, flags) {
	const end = new Promise((done) => { ended = done; });
	const stuck = setTimeout(() => { fail('the check does not end'); ended(); }, 300000);
	let browser;
	if (safari) execFileSync('open', ['-a', 'Safari', `${server.address}tests/${query}`]);
	else {
		browser = await chrome(['--headless=new', '--window-size=1000,900', '--hide-scrollbars', ...flags], complain);
		await browser.call('Page.navigate', { url: `${server.address}tests/${query}` });
	}
	await end;
	clearTimeout(stuck);
	await browser?.close();
}

// Plays on the demo page as a visitor does, on a desktop and on a phone.
async function demo(path, flags, phone) {
	const away = new Set(), engine = new Set(), land = new Set();
	const { call, read, close } = await chrome(['--headless=new', '--window-size=1280,900', ...flags], (method, params) => {
		complain(method, params);
		if (method === 'Network.requestWillBeSent' && !/^(data|blob):/.test(params.request.url) && !params.request.url.startsWith(server.address)) away.add(params.request.url);
		if (method === 'Network.requestWillBeSent' && /\/godot\//.test(params.request.url)) engine.add(params.request.url);
		if (method === 'Network.requestWillBeSent' && /\/scenery\/sky/.test(params.request.url)) land.add(params.request.url);
	});
	const name = `the page ${path}${phone ? ' on a phone' : ''}`;
	await call('Log.enable');
	if (phone) {
		await call('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: 3, mobile: true });
		await call('Emulation.setTouchEmulationEnabled', { enabled: true });
	}
	await call('Page.navigate', { url: server.address + path });
	const there = await read(`new Promise((done) => { const look = () => (document.querySelector('.playing') && document.querySelector('[role=status]').hidden ? done(true) : setTimeout(look, 50)); look(); setTimeout(done, 60000, false); })`);
	expect(there, `${name} shows all six characters`, await read(`document.querySelector('.start').innerText`));
	const module = `import('/page/page.js')`;
	const state = async () => read(`${module}.then(({ lead, cast }) => [lead.name, lead.state, cast.size, lead.facing, Math.round(lead.x)])`);
	// A machine without a graphics card may take seconds for what others do at once.
	const until = async (wanted) => {
		let now = await state();
		for (let i = 0; i < 200 && !wanted(...now); i++) { await wait(50); now = await state(); }
		return now;
	};
	const found = [];
	if (phone) {
		const tap = async (code, type) => {
			const [x, y] = await read(`(() => { const b = document.querySelector('[data-code=${code}]'); b.scrollIntoView({ block: 'center' }); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
			await call('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x, y }] });
		};
		await tap('Digit2', 'touchStart');
		await tap('Digit2', 'touchEnd');
		await tap('ArrowLeft', 'touchStart');
		found.push(await until((who, what, all, way) => what === 'walk' && way === -1));
		await tap('ArrowLeft', 'touchEnd');
		found.push(await until((who, what) => what === 'idle'));
		expect(found[0].slice(0, 4).join() === 'oren,walk,6,-1' && found[1][1] === 'idle', `${name}: a finger picks Oren and walks with him`, found);
		expect(await read('document.documentElement.scrollWidth <= innerWidth'), `${name} is not wider than the screen`);
	} else {
		const key = (type, code) => call('Input.dispatchKeyEvent', { type, code, key: code });
		await key('keyDown', 'ArrowRight');
		found.push(await until((who, what) => what === 'walk'));
		await key('keyUp', 'ArrowRight');
		await until((who, what) => what === 'idle');
		for (const [code, wanted] of [['KeyX', (who, what) => what === 'attack'], ['Digit3', (who) => who === 'gupala']]) {
			await key('keyDown', code);
			found.push(await until(wanted));
			await key('keyUp', code);
		}
		expect(found[0][1] === 'walk' && found[1][1] === 'attack' && found[2][0] === 'gupala', `${name}: the keys walk, strike and pick another character`, found);
	}
	const behind = async (count) => read(`new Promise((done) => { const look = () => ${module}.then(({ stage }) => (stage.back.length === ${count} ? done(true) : setTimeout(look, 50))); look(); setTimeout(done, 20000, false); })`);
	// Until the button is up again, or the next press would not count.
	const press = () => read(`new Promise((done) => { const b = document.querySelector('[data-code=KeyL]'); b.click(); const look = () => (b.classList.contains('down') ? setTimeout(look, 20) : done(true)); look(); })`);
	const plain = land.size === 0 && await behind(2);
	await press();
	const grown = await behind(8);
	await press();
	expect(plain && grown && await behind(2), `${name} begins plain, and a button brings the landscape and takes it away`, [plain, grown, [...land]]);
	expect(await read(`document.fonts.load('1em "IBM Plex Sans Var"').then((fonts) => fonts.length === 1 && fonts[0].status === 'loaded')`), `${name} has its letters`);
	await read(`document.querySelector('.pet').scrollIntoView({ block: 'center' })`);
	expect(await read(`new Promise((done) => { const look = () => (document.querySelector('.pet.alive') ? done(true) : setTimeout(look, 50)); look(); setTimeout(done, 20000, false); })`), `${name}: the second Kirana comes to life`);
	expect(away.size === 0, `${name} loads nothing from other sites`, [...away]);
	const card = await read(`(() => { const c = document.querySelector('.other').getBoundingClientRect(), keys = document.querySelector('.keys').getBoundingClientRect(); return [c.width > 200 && c.height > 90, c.left >= 0 && c.right <= innerWidth, c.right <= keys.left || c.top >= keys.bottom]; })()`);
	expect(card.every(Boolean) && engine.size === 0, `${name} shows the way to the version with Godot and loads nothing of it`, [card, [...engine]]);
	await close();
}

// The page of the finished components, where each is put in by the line that the page shows.
async function components(path, flags) {
	const { call, read, close } = await chrome(['--headless=new', '--window-size=1280,900', ...flags], complain);
	await call('Log.enable');
	await call('Page.navigate', { url: server.address + path });
	const there = await read(`new Promise((done) => { const look = () => (document.body?.dataset.ready === '' && [...document.querySelectorAll('.live bonekit-view')].every((v) => v.character) ? done(document.querySelectorAll('.live bonekit-view').length) : setTimeout(look, 50)); look(); setTimeout(done, 30000, 0); })`);
	const lines = await read(`document.querySelectorAll('.line code:not(:empty)').length`);
	expect(there === 19 && lines === 19, `the page ${path} shows all nineteen, each with its line`, [there, lines]);
	const said = await read(`(() => { const knob = document.querySelector('#switch input'), menu = document.querySelector('#menu .drawn'); knob.click(); menu.click(); document.querySelector('[name=dark]').click(); return [knob.checked, menu.ariaExpanded, document.body.className, document.documentElement.scrollWidth <= innerWidth]; })()`);
	expect(said.join() === 'true,true,dark,true', `the page ${path}: a switch switches, the menu opens and the ground gets dark`, said);
	await close();
}

// From the main page to its version with Godot, which has to play there, and back.
async function twin(path, flags) {
	const { call, read, close } = await chrome(['--headless=new', '--window-size=1280,900', ...flags], (method, params) => {
		if (method === 'Runtime.exceptionThrown') complain(method, params);
	});
	const at = (end, ready) => `new Promise((done) => { const look = () => (location.pathname.endsWith('${end}') && ${ready} ? done(true) : setTimeout(look, 50)); look(); setTimeout(done, 90000, false); })`;
	const follow = () => read(`document.querySelector('.other').click()`);
	await call('Page.navigate', { url: server.address + path });
	await read(at(path, `document.readyState === 'complete'`));
	const language = await read('document.documentElement.lang');
	await follow();
	await wait(300);
	const there = await read(at(path.replace('page/', 'page/godot/'), `document.readyState === 'complete'`));
	expect(there && await read('document.documentElement.lang') === language, `${path} leads to its version with Godot, in the same language`, await read('location.href'));
	await read(`document.querySelector('.start button').click()`);
	expect(await read(at('', `document.querySelector('.playing')`)), `${path}: Godot plays there`, await read(`document.querySelector('.start').innerText`));
	await follow();
	await wait(300);
	expect(await read(at(path, `document.querySelector('.playing') && !document.querySelector('.start button').dataset.loading`)), `${path}: and back again`, await read('location.href'));
	await close();
}

// The two pages that the guide prints, with the files they ask for: a mascot, and a character of a game.
const printed = (guide, n) => {
	const blocks = [...readFileSync(join(root, 'docs', guide), 'utf8').matchAll(/```html\n([^]*?)```/g)].map((b) => b[1]);
	// Those without a stage are checked by tests/view.sh.
	return blocks.filter((b) => b.includes('Stage.on('))[n].replace(/^ {3}/gm, '');
};
const guide = join(root, 'target/guide-page');
mkdirSync(guide, { recursive: true });
writeFileSync(join(guide, 'mascot.html'), printed('guide.md', 0));
writeFileSync(join(guide, 'index.html'), printed('guide.md', 1));
for (const file of ['bonekit.js', 'bonekit.wasm']) copyFileSync(join(root, 'target/player', file), join(guide, file));
copyFileSync(join(root, 'godot/characters/kirana.bonekit'), join(guide, 'hero.bonekit'));

// tests/player.sh has built pip.bonekit, the mascot of the template.
async function mascot(flags) {
	const said = [];
	const { call, read, close } = await chrome(['--headless=new', '--window-size=900,700', ...flags], (method, params) => {
		complain(method, params);
		if (method === 'Runtime.consoleAPICalled') said.push(params.args[0].value);
	});
	await call('Page.navigate', { url: `${server.address}guide/mascot.html` });
	const shoot = async (name) => writeFileSync(join(painted, name), Buffer.from((await call('Page.captureScreenshot', { format: 'png' })).data, 'base64'));
	// Until the page has set its button, a press does nothing. On a slow machine the button itself is not there yet.
	const press = (clip) => read(`new Promise((done) => { const look = () => { const b = [...document.querySelectorAll('button')].find((b) => b.textContent === '${clip}'); b?.onclick ? done(b.click()) : setTimeout(look, 50); }; look(); })`);
	for (const clip of ['wave', 'cheer']) {
		await press(clip);
		await wait(650);
		await shoot(`mascot-page-${clip}.png`);
		for (let i = 0; i < 100 && said.at(-1) !== `${clip} is over`; i++) await wait(100);
	}
	await wait(700);
	await shoot('mascot-page-idle.png');
	expect(said.join() === 'wave is over,cheer is over' && printed('guide.md', 0) === printed('id/guide.md', 0), 'the page with a mascot printed in both guides runs: its buttons play clips to their end', said);
	await close();
}

async function example(flags) {
	const said = [];
	const { call, close } = await chrome(['--headless=new', ...flags], (method, params) => {
		complain(method, params);
		if (method === 'Runtime.consoleAPICalled') said.push(params.args[0].value);
	});
	await call('Page.navigate', { url: `${server.address}guide/` });
	for (let i = 0; i < 100 && !said.length; i++) {
		await call('Input.dispatchKeyEvent', { type: 'keyDown', code: 'Space', key: ' ' });
		await wait(100);
	}
	expect(said[0] === 'back on the ground' && printed('guide.md', 1) === printed('id/guide.md', 1), 'the page printed in both guides runs: its character jumps and lands', said);
	await close();
}

const server = await serve({
	'/guide/': guide,
	'/page/': join(root, 'target/page'),
	'/player/': join(root, 'target/player'),
	'/painted/': painted,
	'/characters/': join(root, 'godot/characters'),
	'/tests/moments.json': join(root, 'tests/moments.json'),
	'/tests/': join(root, 'tests/player'),
}, (path, body) => {
	if (path === '/say') {
		console.log(`${body}`);
		lines++;
		if (`${body}`.startsWith('FAIL')) failed++;
	}
	if (path.startsWith('/save/')) writeFileSync(join(painted, path.slice(6).replace(/[^\w.-]/g, '')), body);
	if (path === '/end') ended();
});
// GitHub's machines have no graphics card, and some containers no sandbox for Chrome.
const flags = process.platform === 'linux' ? ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--no-sandbox'] : [];
if (!only) await run('', flags);
if (!only && !safari) await run('?short', [...flags, '--force-prefers-reduced-motion']);
// What tests/player.sh has built for these two is not there when only the demo page is.
if (!only && !safari) {
	await mascot(flags);
	await example(flags);
}
if (!safari) {
	await demo('page/', flags);
	await demo('page/id/', flags, true);
	for (const path of ['page/components/', 'page/components/id/']) await components(path, flags);
}
if (only) for (const path of ['page/', 'page/id/']) await twin(path, flags);
server.close();
if (failed || lines < (only ? 25 : 40)) { console.log(`PLAYER FAILED: ${failed} of ${lines}`); process.exit(1); }
console.log('PLAYER OK');
