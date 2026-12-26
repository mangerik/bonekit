// Checks <bonekit-view>, the player as one line of HTML, in the engines of Chrome, Safari and Firefox: that it answers a
// mouse, a finger and the keyboard, and that the button around it stays a button whatever happens.
//   node check.mjs <chromium, webkit or firefox> <the repository>     started by tests/view.sh
// PLAYER names another folder with the player. A finger that scrolls can only be made in Chrome.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';
import * as playwright from 'playwright-core';

const [name, root] = [process.argv[2], resolve(process.argv[3])];
const { serve, wait } = await import(join(root, 'tests/browser.mjs'));
const pictures = join(root, 'target/view/pictures');
mkdirSync(pictures, { recursive: true });
let failed = 0;
const expect = (ok, what, detail) => {
	console.log(`${ok ? 'ok   ' : 'FAIL '} ${name}: ${what}${ok ? '' : `: ${JSON.stringify(detail)}`}`);
	if (!ok) failed++;
};

const server = await serve({
	'/tests/': join(root, 'tests/view'),
	'/player/': resolve(process.env.PLAYER ?? join(root, 'target/player')),
	'/made/': join(root, 'target/view/made'),
});
// GitHub's machines have no graphics card. On a Mac, Chrome without a window uses it only when it is told to.
const card = { linux: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'], darwin: ['--use-angle=metal'] }[process.platform] ?? [];
const args = name === 'chromium' ? card : [];
// WINDOW=1 opens one: on Linux, Firefox has WebGL only with a screen, which xvfb-run pretends to have.
const browser = await playwright[name].launch({ args, headless: !process.env.WINDOW, firefoxUserPrefs: { 'webgl.force-enabled': true } });

// Runs in the page before everything else and writes down what happens.
const spy = () => {
	Object.assign(window, { played: [], clicks: 0, frames: 0, cards: [], held: null, warned: [] });
	const get = HTMLCanvasElement.prototype.getContext;
	HTMLCanvasElement.prototype.getContext = function (kind, ...more) {
		if (kind !== 'webgl2') return get.call(this, kind, ...more);
		const card = get.call(this, kind, ...more);
		cards.push(card);
		return card;
	};
	const raf = requestAnimationFrame.bind(window);
	window.requestAnimationFrame = (step) => {
		frames++;
		return raf((now) => (held ? held.push(step) : step(now)));
	};
	const warn = console.warn;
	console.warn = (...what) => { warned.push(String(what[0])); warn(...what); };
	addEventListener('click', (e) => { if (e.target.closest('button')) clicks++; });
};

async function open(options = {}) {
	const context = await browser.newContext({ viewport: { width: 900, height: 700 }, ...options });
	const page = await context.newPage();
	const asked = [];
	page.on('request', (r) => asked.push(new URL(r.url()).pathname));
	page.on('pageerror', (e) => expect(false, 'no script fails', e.message));
	await page.addInitScript(spy);
	await page.goto(`${server.address}tests/index.html`);
	await page.waitForFunction(() => [...document.querySelectorAll('bonekit-view')].every((v) => v.character && v.shadowRoot.querySelector('canvas').width))
		.catch(async () => { throw new Error(`the characters do not come: ${await page.evaluate(() => warned.join())}`); });
	await page.evaluate(() => {
		const { prototype } = document.querySelector('bonekit-view').character.constructor;
		const { play } = prototype;
		prototype.play = function (clip) { const yes = play.call(this, clip); if (yes) played.push(clip); return yes; };
	});
	return { page, asked, close: () => context.close(), played: () => page.evaluate(() => played.splice(0)), clicks: () => page.evaluate(() => clicks) };
}
const middle = async (page, what) => { const b = await page.locator(what).boundingBox(); return [b.x + b.width / 2, b.y + b.height / 2]; };
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
// What was played since the last time, against what should have been.
const heard = async (list, wanted, what, more = true) => { const now = await list(); expect(same(now, wanted) && more, what, [now, more]); };

const checks = {
	async mouse() {
		const { page, played, clicks, asked, close } = await open();
		// Where the canvas has something on it, against the element, in CSS pixels.
		const edges = await page.evaluate(() => {
			const view = document.querySelector('#send bonekit-view');
			const canvas = view.shadowRoot.querySelector('canvas');
			const { width, height } = canvas;
			const data = canvas.getContext('2d').getImageData(0, 0, width, height).data;
			let [x0, y0, x1, y1] = [width, height, 0, 0];
			for (let i = 3; i < data.length; i += 4) if (data[i] > 127) {
				const [x, y] = [((i - 3) / 4) % width, Math.floor((i - 3) / 4 / width)];
				[x0, y0, x1, y1] = [Math.min(x0, x), Math.min(y0, y), Math.max(x1, x + 1), Math.max(y1, y + 1)];
			}
			const [box, on] = [view.getBoundingClientRect(), canvas.getBoundingClientRect()];
			const each = on.width / width;
			return [on.x + x0 * each - box.x, on.y + y0 * each - box.y, on.x + x1 * each - box.right, on.y + y1 * each - box.bottom];
		});
		expect(edges.every((n) => Math.abs(n) <= 2), 'the drawing fills its element by itself', edges);
		expect(asked.filter((p) => p.endsWith('send.bonekit')).length === 1 && await page.evaluate(() => cards.length === 1), 'a file used twice is asked for once, and all share one graphics card', asked);
		await page.screenshot({ path: join(pictures, `${name}.png`) });

		const [x, y] = await middle(page, '#send');
		await page.mouse.move(x, y, { steps: 5 });
		await page.mouse.move(x + 60, y, { steps: 5 });
		await heard(played, ['hover'], 'a mouse that comes plays hover, once');
		await wait(200);
		await page.screenshot({ path: join(pictures, `${name}-hover.png`), clip: { x: 0, y: 0, width: 400, height: 140 } });
		await page.mouse.down();
		await heard(played, ['press'], 'pressing plays press');
		await page.mouse.up();
		await heard(played, ['release', 'click'], 'letting go plays release and click, and the page gets its click', await clicks() === 1);
		await page.mouse.down();
		await page.mouse.move(700, y, { steps: 3 });
		await page.mouse.up();
		await heard(played, ['press', 'release'], 'leaving while pressed is a release and no click', await clicks() === 1);
		await page.mouse.move(...await middle(page, '#pip'));
		await page.mouse.down();
		await page.mouse.up();
		await heard(played, ['nod', 'cheer'], 'alone it answers for itself, with the clips its attributes name, and a clip that is missing does nothing');
		await wait(500);
		await page.screenshot({ path: join(pictures, `${name}-cheer.png`) });
		await page.click('#link');
		expect((await played()).includes('click') && page.url().endsWith('#there'), 'a link still leads somewhere', page.url());
		await page.mouse.move(...await middle(page, '#send'));
		await page.mouse.wheel(0, 400);
		await wait(400);
		expect(await page.evaluate(() => scrollY > 100), 'the wheel scrolls the page from above the button');
		await close();
	},

	async keyboard() {
		const { page, played, clicks, close } = await open();
		// Safari goes to buttons only with Option, unless its settings say otherwise.
		await page.keyboard.press(name === 'webkit' && process.platform === 'darwin' ? 'Alt+Tab' : 'Tab');
		await heard(played, ['focus'], 'Tab plays focus', await page.evaluate(() => document.activeElement.id) === 'send');
		await page.keyboard.press('Enter');
		await page.keyboard.press('Space');
		await heard(played, ['click', 'click'], 'Enter and space play click, and the page gets both', await clicks() === 2);
		await page.evaluate(() => document.activeElement.blur());
		await page.click('#send');
		expect(!(await played()).includes('focus'), 'a mouse does not play focus');

		await page.evaluate(() => { document.querySelector('#send').disabled = true; });
		await page.locator('#send').click({ force: true });
		await page.evaluate(() => document.querySelector('#send bonekit-view').dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, isPrimary: true })));
		await page.evaluate(() => { const b = document.querySelector('#send'); b.disabled = false; b.setAttribute('aria-disabled', 'true'); });
		await page.mouse.move(5, 5);
		await page.locator('#send').click({ force: true });
		await heard(played, [], 'a disabled button plays nothing, whichever way it is disabled');
		// The page listens first here, because the picture comes later.
		await page.evaluate(() => {
			const [b, view] = [document.createElement('button'), document.querySelector('#send bonekit-view')];
			b.id = 'once';
			b.onclick = () => { b.disabled = true; };
			document.body.prepend(b);
			b.append(view);
		});
		await page.click('#once');
		await heard(played, ['hover', 'press', 'release', 'click'], 'a button that the page disables in its click still plays that click');

		const count = (role, what) => page.getByRole(role, { name: what, exact: true }).count();
		const hidden = await page.evaluate(() => [...document.querySelectorAll('bonekit-view')].every((v) => v.shadowRoot.querySelector('canvas').ariaHidden === 'true'));
		expect(hidden && await count('button', 'Send') === 1 && await count('img', 'Pip, a turnip') === 1, 'the canvas is hidden from screen readers, the button keeps its name and the mascot has one', hidden);
		const [silent, deaf] = await page.evaluate(() => {
			const add = (more) => { const v = document.createElement('bonekit-view'); if (more) v.setAttribute('label', ''); document.body.prepend(v); };
			const before = warned.length;
			add(true);
			const silent = warned.length - before;
			add(false);
			return [silent, warned.length - before];
		});
		expect(silent === 0 && deaf === 1, 'alone without a label it says so, and label="" marks decoration', [silent, deaf]);
		await close();
	},

	async touch() {
		const { page, played, clicks, close } = await open({ hasTouch: true, viewport: { width: 390, height: 700 } });
		await page.touchscreen.tap(...await middle(page, '#send'));
		await wait(100);
		await heard(played, ['press', 'release', 'click'], 'a finger plays press, release and click, and no hover', await clicks() === 1);
		const sideways = await page.evaluate(async () => {
			document.querySelector('#pip').style.cssText = 'float: right; margin: 0 -20px 0 0; height: 400px';
			await new Promise((done) => setTimeout(done, 200));
			return document.documentElement.scrollWidth - innerWidth;
		});
		expect(sideways <= 0, 'a canvas larger than its element does not make the page scroll sideways', sideways);
		if (name === 'chromium') {
			// Low enough for the finger to stay on the screen.
			await page.evaluate(() => { document.body.style.paddingTop = '400px'; scrollTo(0, 0); });
			const [x, y] = await middle(page, '#send');
			const chrome = await page.context().newCDPSession(page);
			const finger = (type, ...touchPoints) => chrome.send('Input.dispatchTouchEvent', { type, touchPoints });
			await finger('touchStart', { x, y });
			for (let far = 20; far <= 300; far += 20) await finger('touchMove', { x, y: y - far });
			await finger('touchEnd');
			await page.waitForFunction(() => scrollY > 200, null, { timeout: 5000 }).catch(() => {});
			await heard(played, ['press', 'release'], 'a finger that begins on the button scrolls the page, which is a release and no click', await page.evaluate(() => scrollY > 200) && await clicks() === 1);
		}
		await close();
	},

	async calm() {
		const { page, close } = await open();
		// How far the bones of the mascot move in a second.
		const moves = () => page.evaluate(async () => {
			const who = document.querySelector('#pip').character;
			const bones = () => { const from = 5 + 11 * who.pieces; return [...who.drawn.subarray(from, from + 8 * who.drawn[1])]; };
			const first = bones();
			let most = 0;
			for (let i = 0; i < 20; i++) {
				await new Promise((done) => setTimeout(done, 50));
				bones().forEach((n, k) => { most = Math.max(most, Math.abs(n - first[k])); });
			}
			return most;
		});
		const alive = await moves();
		await page.emulateMedia({ reducedMotion: 'reduce' });
		await wait(600);
		const still = await moves();
		await page.emulateMedia({ reducedMotion: 'no-preference' });
		await wait(300);
		const again = await moves();
		expect(alive > 0.5 && still < 0.01 && again > 0.5, 'it follows the setting for reduced motion, also when that changes', [alive, still, again]);
		await close();
	},

	async rest() {
		const { page, played, close } = await open();
		const frames = () => page.evaluate(async () => {
			await new Promise((done) => setTimeout(done, 200));
			const before = window.frames;
			await new Promise((done) => setTimeout(done, 500));
			return window.frames - before;
		});
		const near = await frames();
		await page.evaluate(() => scrollTo(0, 2500));
		const far = await frames();
		await page.evaluate(() => scrollTo(0, 0));
		const back = await frames();
		expect(near > 0 && far === 0 && back > 0, 'nobody asks for a frame while all are out of view', [near, far, back]);

		// A tab in the background gets no frames. Afterwards a clip goes on where it was.
		const state = await page.evaluate(async () => {
			const view = document.querySelector('#send bonekit-view');
			view.play('click');
			await new Promise((done) => setTimeout(done, 100));
			held = [];
			await new Promise((done) => setTimeout(done, 1500));
			const steps = held;
			held = null;
			steps.forEach((step) => step(performance.now()));
			return view.character.state;
		});
		expect(state === 'click', 'after a rest in the background a clip goes on where it was', state);

		const moved = await page.evaluate(async () => {
			const view = document.querySelector('#send bonekit-view'), who = view.character;
			document.querySelector('#link').append(view);
			await new Promise((done) => setTimeout(done, 100));
			return view.character === who;
		});
		await played();
		await page.click('#send', { position: { x: 5, y: 5 } });
		const left = await played();
		await page.click('#link');
		expect(moved && same(left, []) && (await played()).includes('click'), 'moved into another button it keeps its character and answers there', [moved, left]);

		const sizes = await page.evaluate(async () => {
			const pip = document.querySelector('#pip'), canvas = pip.shadowRoot.querySelector('canvas');
			const seen = [];
			// Until it changes, which takes a moment without a graphics card.
			const next = async () => {
				const was = canvas.width;
				for (let i = 0; i < 100 && canvas.width === was; i++) await new Promise((done) => setTimeout(done, 20));
				seen.push(canvas.width);
			};
			Object.defineProperty(window, 'devicePixelRatio', { value: 1, configurable: true });
			await next();
			pip.style.height = '100px';
			await next();
			Object.defineProperty(window, 'devicePixelRatio', { value: 2, configurable: true });
			await next();
			return seen;
		});
		expect(Math.abs(sizes[1] * 2 - sizes[0]) <= 2 && Math.abs(sizes[2] - sizes[0]) <= 2, 'the pixels follow the size of the element and the density of the screen', sizes);

		const swapped = await page.evaluate(async () => {
			const pip = document.querySelector('#pip'), canvas = pip.shadowRoot.querySelector('canvas');
			const was = pip.character;
			let empty = false;
			const look = setInterval(() => { empty ||= !canvas.width; }, 0);
			pip.setAttribute('src', '/made/send.bonekit');
			await new Promise((done) => pip.addEventListener('load', done, { once: true }));
			clearInterval(look);
			const now = pip.character.name;
			pip.setAttribute('src', '/made/nobody.bonekit');
			const wrong = await new Promise((done) => pip.addEventListener('error', (e) => done(e.message), { once: true }));
			return [was.name, now, empty, wrong.includes('404'), pip.character.name];
		});
		expect(same(swapped, ['_mascot', 'send', false, true, 'send']), 'another src takes its place without a gap, and one that is missing leaves it', swapped);

		const gone = await page.evaluate(async () => {
			const all = [...document.querySelectorAll('bonekit-view')];
			all.forEach((v) => v.remove());
			await new Promise((done) => setTimeout(done, 50));
			return all.every((v) => v.character === null);
		});
		expect(gone && await frames() === 0, 'removed, they let go of everything and ask for no frame');
		const anew = await page.evaluate(async () => {
			document.querySelector('#send').insertAdjacentHTML('afterbegin', '<bonekit-view class="wide" src="/made/send.bonekit"></bonekit-view>');
			const view = document.querySelector('#send bonekit-view');
			await new Promise((done) => view.addEventListener('load', done));
			return view.play('hover');
		});
		expect(anew && await frames() > 0, 'one that a script adds later lives as well', anew);
		await close();
	},

	async lost() {
		const { page, played, clicks, close } = await open();
		const shot = () => page.evaluate(() => {
			const canvas = document.querySelector('#send bonekit-view').shadowRoot.querySelector('canvas');
			return canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data.reduce((all, n) => (all * 31 + n) >>> 0, 7);
		});
		// Chrome takes a canvas off the graphics card once it was read, and rounds the colours of the next picture otherwise.
		await shot();
		await wait(500);
		const before = await shot();
		await page.evaluate(async () => {
			window.card = cards[0].getExtension('WEBGL_lose_context');
			const lost = new Promise((done) => cards[0].canvas.addEventListener('webglcontextlost', done, { once: true }));
			card.loseContext();
			await lost;
		});
		await wait(100);
		const [during, asked] = [await shot(), await page.evaluate(async () => { const n = frames; await new Promise((done) => setTimeout(done, 300)); return frames - n; })];
		await page.click('#send');
		const pressed = await clicks();
		await page.evaluate(async () => {
			const back = new Promise((done) => cards[0].canvas.addEventListener('webglcontextrestored', done, { once: true }));
			card.restoreContext();
			await back;
		});
		await wait(1500);
		// Wiped, so that only a new painting can bring the picture back.
		await page.evaluate(() => { const c = document.querySelector('#send bonekit-view').shadowRoot.querySelector('canvas'); c.getContext('2d').clearRect(0, 0, c.width, c.height); });
		await wait(200);
		expect(before === during && asked === 0 && pressed === 1 && before === await shot(), 'a lost graphics card leaves the picture and the button, and the picture moves again when the card is back', [before, during, asked, pressed, await shot()]);
		await played();
		await close();
	},

	// The page that the guide prints.
	async guide() {
		const page = await browser.newPage({ viewport: { width: 900, height: 700 } });
		page.on('pageerror', (e) => expect(false, 'no script of the guide fails', e.message));
		await page.goto(`${server.address}made/guide.html`);
		await page.waitForFunction(() => [...document.querySelectorAll('bonekit-view')].every((v) => v.character));
		const states = [];
		for (const what of ['#send', '#home', '#pip']) {
			await page.hover(what);
			states.push(await page.evaluate((what) => { const at = document.querySelector(what); return (at.character ?? at.firstElementChild.character).state; }, what));
		}
		await wait(200);
		await page.screenshot({ path: join(pictures, `${name}-guide.png`) });
		expect(same(states, ['hover', 'hover', 'nod']), 'the page printed in the guide answers a mouse', states);
		await page.close();
	},

	// Whatever is missing, the button is one.
	async without() {
		const cases = {
			'no player': [{}, { '**/bonekit.js': (r) => r.abort() }],
			'no program': [{}, { '**/bonekit.wasm': (r) => r.abort() }],
			'no file': [{}, { '**/*.bonekit': (r) => r.fulfill({ status: 404 }) }],
			'a file that is none': [{}, { '**/*.bonekit': (r) => r.fulfill({ body: 'nonsense' }) }],
			'a player that is not there yet': [{}, { '**/bonekit.js': () => {} }],
			'no WebGL': [{ blind: true }, {}],
		};
		for (const [what, [options, routes]] of Object.entries(cases)) {
			const context = await browser.newContext({ viewport: { width: 900, height: 700 } });
			const page = await context.newPage();
			await page.addInitScript(() => { window.clicks = 0; window.errors = 0; addEventListener('click', () => window.clicks++); addEventListener('error', (e) => { if (e.target.localName === 'bonekit-view') window.errors++; }, true); });
			if (options.blind) await page.addInitScript(() => { const get = HTMLCanvasElement.prototype.getContext; HTMLCanvasElement.prototype.getContext = function (kind, ...more) { return kind === 'webgl2' ? null : get.call(this, kind, ...more); }; });
			for (const [path, answer] of Object.entries(routes)) await page.route(path, answer);
			await page.goto(`${server.address}tests/index.html`, { waitUntil: 'commit' });
			await page.waitForSelector('#send');
			await wait(400);
			await page.click('#send');
			await page.focus('#send');
			await page.keyboard.press('Enter');
			const [clicks, errors] = await page.evaluate(() => [window.clicks, window.errors]);
			expect(clicks === 2 && (what.includes('player') || errors === 3), `with ${what} the button is a button`, [clicks, errors]);
			await context.close();
		}
	},
};

const only = process.argv.slice(4);
const queue = Object.entries(checks).filter(([what]) => !only.length || only.includes(what));
// All at once with a graphics card. Without one the processor paints, and they would wait for each other.
await Promise.all(Array.from({ length: process.platform === 'linux' ? 1 : queue.length }, async () => {
	while (queue.length) {
		const [what, check] = queue.shift();
		try { await check(); } catch (error) { expect(false, `${what} runs to its end`, error.message); }
	}
}));
await browser.close();
server.close();
console.log(failed ? `VIEW FAILED in ${name}: ${failed}` : `VIEW OK in ${name}`);
process.exit(failed ? 1 : 0);
