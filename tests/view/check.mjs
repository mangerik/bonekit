// Checks <bonekit-view>, the player as one line of HTML, in the engines of Chrome, Safari and Firefox: that it answers a
// mouse, a finger and the keyboard, and that the button around it stays a button whatever happens.
//   node check.mjs <chromium, webkit or firefox> <the repository>     started by tests/view.sh
// PLAYER names another folder with the player. A finger that scrolls can only be made in Chrome.
import { mkdirSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { gzipSync } from 'node:zlib';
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
	// What files have answered by themselves, and who has greeted, each with the clip.
	Object.assign(window, { did: [], greeted: [] });
	document.addEventListener('load', (e) => {
		const view = e.target;
		if (view.localName !== 'bonekit-view') return;
		const who = view.character, { react } = who;
		who.react = function (event) { const yes = react.call(this, event); if (yes) event === 'seen' ? greeted.push(`#${view.id || view.parentNode.id} ${this.state}`) : did.push(`${event} ${this.state}`); return yes; };
	}, true);
};

async function open(options = {}, file = 'index.html') {
	const context = await browser.newContext({ viewport: { width: 900, height: 700 }, ...options });
	const page = await context.newPage();
	const asked = [];
	page.on('request', (r) => asked.push(new URL(r.url()).pathname));
	page.on('pageerror', (e) => expect(false, 'no script fails', e.message));
	await page.addInitScript(spy);
	await page.goto(`${server.address}tests/${file}`);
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

	// What is drawn for a page asks for frames only while something in it moves.
	async still() {
		for (const one of ['light', 'loader']) {
			const bytes = readFileSync(join(root, `target/view/made/${one}.bonekit`));
			const small = gzipSync(bytes, { level: 9 }).length;
			expect(bytes.length <= 50_000 && small <= 15_000, `the template of a ${one} is small`, [bytes.length, small]);
		}
		const { page, played, close } = await open({}, 'still.html');
		const frames = (ms = 500) => page.evaluate(async (ms) => {
			const before = window.frames;
			await new Promise((done) => setTimeout(done, ms));
			return window.frames - before;
		}, ms);
		const paint = () => page.evaluate(() => {
			const canvas = document.querySelector('#switch bonekit-view').shadowRoot.querySelector('canvas');
			const data = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data;
			return [canvas.width, data.reduce((all, n) => (all * 31 + n) >>> 0, 7)];
		});
		await wait(500);
		expect(await frames(1000) === 0, 'a drawing that stays still asks for no frame');
		const [wide, high] = await page.evaluate(() => { const b = document.querySelector('#switch bonekit-view').getBoundingClientRect(); return [b.width, b.height]; });
		expect(Math.abs(wide / high - 240 / 128) < 0.02, 'its box gives the element its proportions', [wide, high]);

		await paint();
		await wait(300);
		const before = await paint();
		await page.mouse.move(...await middle(page, '#switch'));
		const moving = await frames(200);
		expect(moving > 0, 'a mouse wakes it', moving);
		await page.mouse.move(5, 5);
		await wait(1000);
		const [after, again] = [await frames(), await paint()];
		expect(after === 0 && same(before, again), 'after the mouse has left it is as before, and still', [after, before, again]);
		for (const [what, order] of [['size', () => { document.querySelector('#switch bonekit-view').character.size *= 1; }], ['faceTowards', () => { document.querySelector('#switch bonekit-view').character.faceTowards(-1); }], ['hitStop', () => { document.querySelector('#switch bonekit-view').character.hitStop(); }], ['place', () => { document.querySelector('#switch bonekit-view').character.place(0, 0); }]]) {
			const woken = await page.evaluate(`(async () => { const n = frames; (${order})(); await new Promise((done) => setTimeout(done, 100)); return frames - n; })()`);
			await wait(500);
			const rests = await frames(200);
			expect(woken > 0 && rests === 0, `${what} wakes it for a moment`, [woken, rests]);
		}
		await page.evaluate(() => document.querySelector('#switch bonekit-view').character.faceTowards(1));
		await wait(500);

		// The graphics card comes back empty, and nobody else would ask for a new picture.
		await page.evaluate(async () => {
			const card = cards[0].getExtension('WEBGL_lose_context');
			const heard = (what) => new Promise((done) => cards[0].canvas.addEventListener(what, done, { once: true }));
			const lost = heard('webglcontextlost');
			card.loseContext();
			await lost;
			await new Promise((done) => setTimeout(done, 100));
			const c = document.querySelector('#switch bonekit-view').shadowRoot.querySelector('canvas');
			c.getContext('2d').clearRect(0, 0, c.width, c.height);
			const back = heard('webglcontextrestored');
			card.restoreContext();
			await back;
		});
		await wait(1000);
		expect(same(before, await paint()) && await frames() === 0, 'a graphics card that comes back paints it once more', [before, await paint()]);
		if (name === 'chromium') {
			const chrome = await page.context().newCDPSession(page);
			// Another density alone is not told to the page when it is only pretended, so the window changes with it.
			await chrome.send('Emulation.setDeviceMetricsOverride', { width: 890, height: 700, deviceScaleFactor: 2, mobile: false });
			await wait(500);
			const [sharp] = await paint();
			expect(Math.abs(sharp - 2 * before[0]) <= 2 && await frames() === 0, 'a sharper screen gets a sharper picture', [before[0], sharp]);
		}

		// The loader further down moves by itself, but not for those who asked for less motion.
		await page.evaluate(() => scrollTo(0, 9000));
		const loads = await frames();
		await page.emulateMedia({ reducedMotion: 'reduce' });
		await wait(500);
		const calm = await frames();
		await page.emulateMedia({ reducedMotion: 'no-preference' });
		await wait(200);
		const anew = await frames();
		expect(loads > 0 && calm === 0 && anew > 0, 'a loader moves by itself, and is still with reduced motion', [loads, calm, anew]);
		// It fell asleep, and while nobody saw it the setting changed.
		await page.emulateMedia({ reducedMotion: 'reduce' });
		await wait(500);
		await page.evaluate(() => scrollTo(0, 0));
		await wait(200);
		await page.emulateMedia({ reducedMotion: 'no-preference' });
		await wait(200);
		await page.evaluate(() => scrollTo(0, 9000));
		await wait(200);
		const seen = await frames();
		expect(seen > 0, 'what changed while it was out of view shows when it comes back', seen);
		await page.screenshot({ path: join(pictures, `${name}-loader.png`) });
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
		// Wiped, so that only a new painting can bring the picture back.
		await page.evaluate(() => { const c = document.querySelector('#send bonekit-view').shadowRoot.querySelector('canvas'); c.getContext('2d').clearRect(0, 0, c.width, c.height); });
		await page.evaluate(async () => {
			const back = new Promise((done) => cards[0].canvas.addEventListener('webglcontextrestored', done, { once: true }));
			card.restoreContext();
			await back;
		});
		await wait(1500);
		await wait(200);
		expect(before === during && asked === 0 && pressed === 1 && before === await shot(), 'a lost graphics card leaves the picture and the button, and the picture moves again when the card is back', [before, during, asked, pressed, await shot()]);
		await played();
		await close();
	},

	// What lasts, read from where the squares of tests/view/states.mjs are painted.
	async states() {
		const { page, close } = await open({}, 'states.html');
		await page.evaluate(() => {
			window.names = ['hover', 'focus', 'press', 'on', 'busy', 'disabled', 'listening'];
			// The states that are seen whole. One that is on its way comes with a question mark.
			window.seen = (what) => {
				const at = document.querySelector(what), view = at.localName === 'bonekit-view' ? at : at.querySelector('bonekit-view');
				const canvas = view.shadowRoot.querySelector('canvas'), paper = canvas.getContext('2d');
				const box = view.getBoundingClientRect(), on = canvas.getBoundingClientRect(), k = canvas.width / on.width;
				const ink = (x, y) => paper.getImageData(Math.round((box.x + x - on.x) * k), Math.round((box.y + y - on.y) * k), 1, 1).data[3] > 127;
				return names.flatMap((name, i) => {
					const [up, low] = [ink(20 * i + 10, 4), ink(20 * i + 10, 56)];
					return low ? [name] : up ? [] : [`${name}?`];
				}).join(' ');
			};
		});
		const seen = (what) => page.evaluate((what) => window.seen(what), what);
		// After the fade, and one that is late gets its time on a slow computer.
		const shows = async (what, wanted, says, before) => {
			await before?.();
			await page.waitForFunction(([what, wanted]) => window.seen(what) === wanted, [what, wanted], { timeout: 4000 }).catch(() => {});
			await wait(150);
			const now = await seen(what);
			expect(now === wanted, `${says}: ${wanted || 'nothing'} is seen`, now);
		};
		const away = () => page.mouse.move(5, 5);
		const over = async (what) => page.mouse.move(...await middle(page, `${what} bonekit-view`));
		const change = (body) => () => page.evaluate(body);

		await shows('#b', '', 'at the beginning');
		await shows('#b', 'hover', 'a mouse is over it', () => over('#b'));
		await wait(700);
		await shows('#b', 'hover', 'and stays there');
		await shows('#b', 'hover press', 'pressed', () => page.mouse.down());
		await shows('#b', 'hover', 'let go, the hover is still there', () => page.mouse.up());
		await wait(500);
		const quiet = await page.evaluate(async () => { const n = frames; await new Promise((done) => setTimeout(done, 500)); return frames - n; });
		expect(quiet === 0, 'states that hold ask for no frame', quiet);
		await page.mouse.down();
		await shows('#b', '', 'leaving while pressed ends both', away);
		await page.mouse.up();

		await shows('#b', 'on', 'the page says aria-pressed', change(() => document.querySelector('#b').setAttribute('aria-pressed', 'true')));
		await shows('#b', 'on busy', 'and aria-busy', change(() => document.querySelector('#b').setAttribute('aria-busy', 'true')));
		await shows('#b', 'busy', 'aria-pressed goes', change(() => document.querySelector('#b').setAttribute('aria-pressed', 'false')));
		await shows('#b', '', 'aria-busy goes', change(() => document.querySelector('#b').removeAttribute('aria-busy')));
		await shows('#b', 'on', 'aria-checked', change(() => document.querySelector('#b').setAttribute('aria-checked', 'true')));
		await shows('#b', '', 'aria-checked goes', change(() => document.querySelector('#b').removeAttribute('aria-checked')));
		await over('#b');
		await shows('#b', 'disabled', 'disabled under the mouse', change(() => { document.querySelector('#b').disabled = true; }));
		await shows('#b', 'hover', 'and usable again there', change(() => { document.querySelector('#b').disabled = false; }));
		await shows('#b', 'disabled', 'aria-disabled', change(() => document.querySelector('#b').setAttribute('aria-disabled', 'true')));
		await away();
		await shows('#b', '', 'usable again after the mouse has left', change(() => document.querySelector('#b').removeAttribute('aria-disabled')));

		await page.evaluate(() => document.activeElement.blur());
		const tab = name === 'webkit' && process.platform === 'darwin' ? 'Alt+Tab' : 'Tab';
		await page.evaluate(() => { document.querySelector('#b').tabIndex = 0; getSelection().removeAllRanges(); });
		await page.evaluate(() => { const first = document.createElement('button'); first.id = 'first'; document.body.prepend(first); first.focus(); });
		await shows('#b', 'focus', 'Tab leads there', () => page.keyboard.press(tab));
		await shows('#b', 'focus press', 'the space key holds it down', () => page.keyboard.down('Space'));
		await shows('#b', 'focus', 'and lets go', () => page.keyboard.up('Space'));
		await shows('#b', 'focus', 'Enter leaves nothing behind', () => page.keyboard.press('Enter'));
		await shows('#b', '', 'Tab leads on', () => page.keyboard.press(tab));

		// A checkbox whose label holds the picture.
		await page.evaluate(() => { document.querySelector('#first').remove(); window.toggled = 0; document.querySelector('#c').addEventListener('change', () => window.toggled++); });
		await page.evaluate(() => document.activeElement.blur());
		await shows('#l', 'hover', 'over a label', () => over('#l'));
		await shows('#l', 'hover on', 'clicked, its checkbox is on', async () => { await page.mouse.down(); await page.mouse.up(); });
		await away();
		await shows('#l', 'on', 'and stays on');
		await shows('#l', '', 'the form is put back', () => page.click('[type=reset]'));
		await shows('#l', 'on', 'a script checks it and says so', change(() => { const c = document.querySelector('#c'); c.checked = true; c.dispatchEvent(new Event('change', { bubbles: true })); }));
		await shows('#l', 'on disabled', 'its fieldset is disabled', change(() => { document.querySelector('fieldset').disabled = true; }));
		await page.evaluate(() => { document.querySelector('fieldset').disabled = false; });
		await shows('#r1', 'on', 'a radio button that is checked in the page');
		await page.click('#r2 bonekit-view');
		await away();
		await shows('#r1', '', 'another one of its group takes over');
		await shows('#r2', 'on', 'and that is on');
		await page.focus('#a');
		await page.evaluate(() => document.querySelector('#a').dispatchEvent(new KeyboardEvent('keydown', { key: ' ', bubbles: true })));
		await wait(300);
		expect(!(await seen('#a')).includes('press'), 'the space key scrolls on a link and does not press it', await seen('#a'));

		// What the page says.
		const answers = await page.evaluate(() => { const v = document.querySelector('#v'); return [v.set('listening', true), v.set('nothing', true), v.set('hover', true)]; });
		expect(same(answers, [true, false, true]), 'set says whether the file has the state', answers);
		await shows('#v', 'hover listening', 'the page sets two');
		await shows('#v', 'listening', 'and takes one back', change(() => document.querySelector('#v').set('hover', false)));
		await shows('#v', 'listening', 'removed and put back', change(async () => {
			const v = document.querySelector('#v'), at = v.parentNode;
			v.remove();
			await new Promise((done) => setTimeout(done, 100));
			at.append(v);
			await new Promise((done) => v.addEventListener('load', done, { once: true }));
		}));
		const early = await page.evaluate(async () => {
			const add = async (name, prepare) => {
				const [button, view] = [document.createElement('button'), document.createElement('bonekit-view')];
				button.id = name;
				view.className = 'all';
				view.setAttribute('src', '/made/all.bonekit');
				const said = prepare(button, view);
				button.append(view);
				document.body.append(button);
				await new Promise((done) => view.addEventListener('load', done, { once: true }));
				// The first picture, before any frame.
				await new Promise((done) => { const look = () => (view.shadowRoot.querySelector('canvas').width ? done() : setTimeout(look, 0)); look(); });
				return [said, window.seen(`#${name}`)];
			};
			return [await add('e1', (button, view) => view.set('listening', true)), await add('e2', (button) => { button.setAttribute('aria-checked', 'true'); })];
		});
		expect(same(early, [[false, 'listening'], [null, 'on']]), 'what is on before the file is there is whole in the first picture', early);
		// Taken out of a button that a mouse holds down, and put into one where there is none.
		await over('#b');
		await page.mouse.down();
		await wait(300);
		await page.evaluate(() => document.querySelector('#e1').append(document.querySelector('#b bonekit-view')));
		await wait(400);
		const moved = await page.evaluate(() => { document.querySelector('#e1 bonekit-view').remove(); return seen('#e1'); });
		await page.mouse.up();
		expect(moved === '', 'in another button it forgets the mouse of the first', moved);

		// Frames only for what goes on, and none of it with reduced motion.
		await page.evaluate(() => { document.querySelector('#w').scrollIntoView(); });
		await away();
		const count = () => page.evaluate(async () => { await new Promise((done) => setTimeout(done, 400)); const n = frames; await new Promise((done) => setTimeout(done, 400)); return frames - n; });
		const before = await count();
		await page.evaluate(() => document.querySelector('#w').setAttribute('aria-busy', 'true'));
		const during = await count();
		await page.emulateMedia({ reducedMotion: 'reduce' });
		const calm = await count();
		await page.emulateMedia({ reducedMotion: 'no-preference' });
		const again = await count();
		await page.evaluate(() => document.querySelector('#w').setAttribute('aria-busy', 'false'));
		const after = await count();
		expect(before === 0 && during > 5 && calm === 0 && again > 5 && after === 0, 'a state that goes on asks for frames only while it is on, and none with reduced motion', [before, during, calm, again, after]);
		await page.emulateMedia({ reducedMotion: 'reduce' });
		await wait(200);
		const steps = await page.evaluate(async () => {
			const all = new Set();
			document.querySelector('#v').set('listening', false);
			// Frames that do not come together with the ticks.
			const raf = requestAnimationFrame;
			let n = 0;
			window.requestAnimationFrame = (step) => raf((now) => step(now + 9 * (n++ % 2)));
			for (const frames of [5, 6, 5, 6, 5, 6, 20]) {
				document.querySelector('#v').set('busy', frames !== 6);
				for (let i = 0; i < frames; i++) { await new Promise(requestAnimationFrame); all.add(window.seen('#v')); }
			}
			return [...all, window.seen('#v')];
		});
		expect(steps.at(-1) === 'busy' && steps.every((s) => !s.includes('?')), 'with reduced motion a state is seen without a way there', steps);
		await close();
	},

	async fingers() {
		const { page, close } = await open({ hasTouch: true }, 'states.html');
		const on = () => page.evaluate(() => { const who = document.querySelector('#b bonekit-view').character; return who.kind.states.filter((_, i) => who.lasting(i)).join(' '); });
		await page.evaluate(() => {
			const { prototype } = document.querySelector('bonekit-view').character.constructor;
			const { set } = prototype, held = new WeakMap();
			prototype.set = function (state, yes = true) { const now = held.get(this) ?? held.set(this, new Set()).get(this); now[yes ? 'add' : 'delete'](state); (window.said ??= []).push([...now].join(' ')); return set.call(this, state, yes); };
			prototype.lasting = function (i) { return held.get(this)?.has(this.kind.states[i]) ?? false; };
		});
		await page.touchscreen.tap(...await middle(page, '#b bonekit-view'));
		await wait(200);
		const said = await page.evaluate(() => [...new Set(window.said)]);
		expect(said.includes('press') && !said.some((s) => s.includes('hover')) && await on() === '', 'a finger presses and is never over it', [said, await on()]);
		await close();
	},

	// What a file answers by itself, with a mouse, the keyboard and what a page does.
	async reactions() {
		const { page, clicks, close } = await open({}, 'reactions.html');
		const now = () => page.evaluate(() => did.splice(0));
		const did = async (wanted, says, more = true) => heard(now, wanted, says, more);
		// Firefox has the page further down by the end, where a mouse would miss what is above.
		const at = async (what) => { const view = `${what} bonekit-view, bonekit-view${what}`; await page.locator(view).scrollIntoViewIfNeeded(); return middle(page, view); };
		const to = async (what) => page.mouse.move(...await at(what));
		const press = async (ms) => { await page.mouse.down(); await wait(ms); await page.mouse.up(); };
		await wait(200);
		await now();

		await to('#b');
		await press(0);
		await wait(600);
		await press(0);
		await did(['click one', 'click two'], 'clicks play the clips of click in turn', await clicks() === 2);
		await wait(600);
		await page.mouse.dblclick(...await at('#b'));
		await did(['click one', 'click two', 'double_click twice'], 'a double click is two clicks and then its own answer', await clicks() === 4);
		await page.evaluate(() => played.splice(0));
		await press(700);
		await wait(50);
		await did(['hold long'], 'a long press plays hold, and neither a release nor a click follows', await clicks() === 4 && same(await page.evaluate(() => played), []));
		await press(0);
		await did(['click one'], 'the click after that is one again', await clicks() === 5);
		await press(300);
		await did(['click two'], 'a short press is a click', await clicks() === 6);
		await wait(600);
		const [x, y] = await at('#b');
		const drag = async (far) => { await page.mouse.move(x, y); await page.mouse.down(); await wait(100); await page.mouse.move(x + far, y, { steps: 3 }); await wait(600); await page.mouse.up(); };
		await drag(18);
		await did(['click one'], 'a press that moves too far is no hold, and still a click', await clicks() === 7);
		await drag(6);
		await did(['hold long'], 'a hand that is not quite still holds as well', await clicks() === 7);
		await page.mouse.move(x, y);
		await page.mouse.down();
		await wait(100);
		await page.mouse.move(5, 5);
		await wait(600);
		await page.mouse.up();
		await did([], 'a press that leaves is neither', await clicks() === 7);
		await page.mouse.move(x, y);
		await page.mouse.down({ button: 'right' });
		await wait(700);
		await page.mouse.up({ button: 'right' });
		await did([], 'the right button is neither', await clicks() === 7);
		await page.keyboard.press('Escape');
		// Held, and then the page clicks by a script before the finger is gone.
		await page.mouse.down();
		await wait(700);
		await page.evaluate(() => document.querySelector('#b').click());
		await page.mouse.up();
		await wait(50);
		await did(['hold long', 'click two'], 'a click of a script is never taken away', await clicks() === 8);
		// The second press of a double click is long.
		await wait(600);
		await page.mouse.down();
		await page.mouse.up();
		await page.mouse.down({ clickCount: 2 });
		await wait(700);
		await page.mouse.up({ clickCount: 2 });
		await wait(50);
		await did(['click one', 'hold long'], 'a second press that is long is a hold and no double click', await clicks() === 9);

		await page.focus('#b');
		await page.keyboard.press('Enter');
		await page.keyboard.down('Space');
		await wait(700);
		await page.keyboard.up('Space');
		await did(['click two', 'click one'], 'Enter and space are clicks, however long', await clicks() === 11);
		const answers = await page.evaluate(() => { const v = document.querySelector('#v'); return ['hold', 'nothing', 'seen', 'seen'].map((what) => v.react(what)); });
		await did(['hold long'], 'a page gives another way to what the file answers', same(answers, [true, false, false, false]));
		await wait(1500);
		expect(await page.evaluate(() => new Promise((done) => {
			const v = document.querySelector('#v');
			v.addEventListener('clip_completed', (e) => done(e.detail), { once: true });
			v.react('hold');
			setTimeout(done, 4000);
		})) === 'long', 'and it plays there also when nothing has moved for a while');
		await now();

		await to('#a');
		await press(700);
		await wait(100);
		const still = !page.url().endsWith('#there');
		await press(0);
		await wait(100);
		await did(['hold long', 'click one'], 'a link leads nowhere after a long press, and on after a click', still && page.url().endsWith('#there'));
		await to('#l');
		await press(700);
		await wait(50);
		const off = await page.evaluate(() => document.querySelector('#c').checked);
		await press(0);
		await did(['hold long', 'click one'], 'a checkbox is not switched by a long press on its label, and is by a click', !off && await page.evaluate(() => document.querySelector('#c').checked));

		await page.click('#n bonekit-view');
		await page.click('#e bonekit-view');
		await page.click('#o bonekit-view');
		await did([], 'an attribute goes before the file, an empty one says nothing, and without either the clip of that name plays', same(await page.evaluate(() => played.splice(0).filter((c) => c !== 'release')), ['two', 'click']));
		await to('#o');
		const before = await clicks();
		await press(700);
		expect(await clicks() === before + 1, 'without an answer to hold a long press stays a click of the page');

		// Right after a long press, one that says it is of a mouse, and one of the mouse somewhere else.
		await to('#b');
		const until = await clicks();
		await press(700);
		await page.evaluate(() => { for (const [what, bubbles] of [['#v', true], ['#b', false]]) document.querySelector(what).dispatchEvent(new MouseEvent('click', { bubbles, detail: 1 })); });
		await page.mouse.click(...await at('#v'));
		await wait(50);
		await did(['hold long', 'click one', 'click two', 'click two'], 'after a long press only its own click is taken away', await clicks() === until);
		// A label somewhere else brings a click without a press. It comes long after the finger has gone.
		await page.evaluate(() => { const label = document.createElement('label'); label.id = 'far'; label.htmlFor = 'b'; label.textContent = 'B'; document.body.prepend(label); });
		await to('#b');
		await press(700);
		await wait(600);
		await page.click('#far');
		await wait(50);
		await did(['hold long', 'click one'], 'and only right after it', await clicks() === until + 1);

		await page.evaluate(() => document.querySelector('#b').setAttribute('aria-disabled', 'true'));
		await page.mouse.dblclick(...await at('#b'));
		await press(700);
		await did([], 'out of use it answers nothing');
		await page.evaluate(() => document.querySelector('#b').removeAttribute('aria-disabled'));
		await page.mouse.down();
		await wait(200);
		await page.evaluate(() => { document.querySelector('#b').disabled = true; });
		await wait(500);
		await page.mouse.up();
		await did([], 'nor when it goes out of use during a long press');
		await page.evaluate(() => { document.querySelector('#b').disabled = false; });
		await page.mouse.down();
		await wait(200);
		await page.evaluate(() => document.querySelector('#b bonekit-view').remove());
		await wait(500);
		await page.mouse.up();
		await wait(50);
		await did([], 'taken away during a long press it answers nothing');
		await to('#n');
		await page.mouse.down();
		await wait(100);
		await page.evaluate(() => { const other = document.createElement('button'); document.body.append(other); other.append(document.querySelector('#n bonekit-view')); });
		await wait(700);
		await page.mouse.up();
		await wait(50);
		await did([], 'put into another button during a long press it answers nothing');
		await close();
	},

	// What the page hears of the clips.
	async news() {
		const { page, close } = await open({}, 'reactions.html');
		await wait(700);
		const hear = () => page.evaluate(async () => {
			const v = document.querySelector('#v'), all = [];
			const names = ['clip_mark', 'clip_completed', 'clip_cut'];
			const note = (e) => all.push(`${e.type} ${e.detail.clip ? `${e.detail.mark} ${e.detail.clip}` : e.detail}`);
			const outside = () => all.push('it bubbles');
			for (const name of names) { v.addEventListener(name, note); document.addEventListener(name, outside); }
			const until = (n) => new Promise((done, no) => { const from = performance.now(); const look = () => (all.length >= n ? done() : performance.now() - from > 5000 ? no(new Error(all.join())) : setTimeout(look, 10)); look(); });
			v.play('one');
			await until(3);
			v.play('one');
			await until(4);
			v.play('two');
			await until(6);
			for (const name of names) { v.removeEventListener(name, note); document.removeEventListener(name, outside); }
			return all;
		});
		const wanted = ['clip_mark tick one', 'clip_mark tock one', 'clip_completed one', 'clip_mark tick one', 'clip_cut one', 'clip_completed two'];
		const lively = await hear();
		await page.emulateMedia({ reducedMotion: 'reduce' });
		await wait(200);
		const calm = await hear();
		expect(same(lively, wanted) && same(calm, wanted), 'the element tells marks, ends and cuts in order, also with reduced motion', [lively, calm]);
		await close();
	},

	async seen() {
		const { page, close } = await open({}, 'reactions.html');
		await wait(700);
		// Everything that was in view before the file came has greeted, and what is out of use has not.
		const first = await page.evaluate(() => greeted.splice(0));
		expect(same(first.sort(), ['#a hello', '#b hello', '#e hello', '#l hello', '#n hello', '#o one', '#v hello']), 'what is in view before its file is there greets when it comes', first);
		const told = () => page.evaluate(() => greeted.splice(0));
		// So many pixels of an element come into view from below, and a moment for the browser to say so.
		const show = async (what, pixels) => {
			await page.evaluate(([what, pixels]) => scrollTo(0, scrollY + document.querySelector(what).getBoundingClientRect().top - innerHeight + pixels), [what, pixels]);
			await wait(250);
		};
		await show('#s', 70);
		const less = await told();
		await show('#s', 110);
		const half = await told();
		await show('#s', -50);
		await show('#s', 110);
		const back = await told();
		expect(same([less, half, back], [[], ['#s hello'], []]), 'seen is once, when half of it is in view', [less, half, back]);
		await show('#t', 110);
		const one = await told();
		await show('#t', 40);
		await show('#t', 110);
		const near = await told();
		await show('#t', -50);
		await show('#t', 110);
		const two = await told();
		expect(same([one, near, two], [['#t one'], [], ['#t two']]), 'with again it greets each time, after it was wholly out of view', [one, near, two]);
		await show('#t', 178);
		const put = (body) => page.evaluate(body).then(() => wait(400)).then(told);
		const kept = await put(async () => { for (const what of ['#s', '#t']) { const v = document.querySelector(what), at = v.parentNode; v.remove(); await new Promise((done) => setTimeout(done, 50)); at.append(v); } });
		expect(same(kept, ['#t one']), 'removed and put back, the first does not greet anew and the second does', kept);
		const moved = await put(() => { const [s, t] = ['#s', '#t'].map((w) => document.querySelector(w)); s.parentNode.append(t); });
		expect(same(moved, []), 'moved within the view nobody greets', moved);
		const other = await put(() => { document.querySelector('#s').setAttribute('src', '/made/again.bonekit'); });
		expect(same(other, ['#s one']), 'another file in its place greets by itself', other);
		await show('#d', 178);
		const silent = await told();
		await page.evaluate(() => { document.querySelector('#d').disabled = false; });
		await show('#d', -50);
		await show('#d', 178);
		const later = await told();
		expect(same([silent, later], [[], ['#d hello']]), 'out of use it does not greet, and may the next time', [silent, later]);
		await close();
	},

	// A finger. Only Chrome can be given a real one that stays or scrolls, the others get the events of one.
	async holding() {
		const { page, clicks, close } = await open({ hasTouch: true, viewport: { width: 390, height: 700 } }, 'reactions.html');
		const now = () => page.evaluate(() => did.splice(0));
		await wait(200);
		await now();
		await page.touchscreen.tap(...await middle(page, '#b'));
		await wait(100);
		await heard(now, ['click one'], 'a finger clicks', await clicks() === 1);
		if (name !== 'chromium') {
			const made = await page.evaluate(async () => {
				const b = document.querySelector('#b');
				const say = (type, x = 0, isPrimary = true) => b.dispatchEvent(new PointerEvent(type, { bubbles: type !== 'pointerleave', isPrimary, pointerType: 'touch', clientX: 50 + x, clientY: 50 }));
				const pause = (ms) => new Promise((done) => setTimeout(done, ms));
				const out = [];
				const after = async (...steps) => { for (const step of steps) typeof step === 'number' ? await pause(step) : say(...step); out.push(did.splice(0).join()); };
				await after(['pointerdown'], 650, ['pointerup'], ['pointerleave']);
				await after(['pointerdown'], 100, ['pointermove', 15], 550, ['pointerup'], ['pointerleave']);
				await after(['pointerdown'], 100, ['pointercancel'], 550);
				// A second finger neither begins a press anew nor ends one.
				await after(['pointerdown'], 300, ['pointerdown', 0, false], 280, ['pointercancel']);
				return out;
			});
			expect(same(made, ['hold long', '', '', 'hold long']), 'a finger holds, unless it moves or begins to scroll', made);
			return close();
		}
		const chrome = await page.context().newCDPSession(page);
		const finger = (type, ...touchPoints) => chrome.send('Input.dispatchTouchEvent', { type, touchPoints });
		await wait(600);
		const [x, y] = await middle(page, '#b');
		await finger('touchStart', { x, y });
		await wait(700);
		await finger('touchEnd');
		await wait(200);
		await heard(now, ['hold long'], 'a finger that stays holds, and no click follows', await clicks() === 1);
		// Low enough for the finger to stay on the screen.
		await page.evaluate(() => { document.body.style.paddingTop = '400px'; scrollTo(0, 0); });
		await wait(200);
		const [left, low] = await middle(page, '#b');
		await finger('touchStart', { x: left, y: low });
		for (let far = 20; far <= 300; far += 20) await finger('touchMove', { x: left, y: low - far });
		await wait(600);
		await finger('touchEnd');
		await page.waitForFunction(() => scrollY > 200, null, { timeout: 5000 }).catch(() => {});
		await heard(now, [], 'a finger that begins there and scrolls is no click and no hold', await page.evaluate(() => scrollY > 200) && await clicks() === 1);
		await close();
	},

	// The switch that the guide prints: one file, and a page that changes nothing but aria-checked.
	async light() {
		const context = await browser.newContext({ viewport: { width: 400, height: 200 } });
		const page = await context.newPage();
		page.on('pageerror', (e) => expect(false, 'no script of the switch fails', e.message));
		await page.goto(`${server.address}made/light.html`);
		await page.waitForFunction(() => document.querySelector('bonekit-view').character);
		await page.mouse.move(390, 190);
		// Where the knob is, from 0 at the left to 112 at the right.
		const knob = () => page.evaluate(() => {
			const who = document.querySelector('bonekit-view').character;
			// Its middle, 64 64 in the drawing, whose origin is at 120 128.
			const [a, c, e] = who.drawn.subarray(5 + 11 * who.pieces + 8 * (who.kind.bones.indexOf('knob') + 1));
			return a * (64 - 120) + c * (64 - 128) + e + 56;
		});
		const places = [];
		for (const [on, how] of [['true', () => page.keyboard.press('Space')], ['false', () => page.keyboard.press('Enter')], ['true', () => page.click('#light')], ['false', () => page.click('#light')]]) {
			await page.focus('#light');
			await how();
			await wait(900);
			places.push([await page.getAttribute('#light', 'aria-checked') === on, Math.round(await knob())]);
			await page.screenshot({ path: join(pictures, `${name}-light-${on === 'true' ? 'on' : 'off'}.png`) });
		}
		expect(same(places, [[true, 112], [true, 0], [true, 112], [true, 0]]), 'the printed switch goes on and off with keys and mouse, and stays there', places);
		// Twice within the way there: it turns round where it is.
		await page.evaluate(() => { const b = document.querySelector('#light'); b.click(); setTimeout(() => b.click(), 150); });
		await wait(170);
		const half = await knob();
		await wait(900);
		expect(half > 5 && half < 107 && Math.abs(await knob()) < 0.5, 'pressed again on the way it turns round', [half, await knob()]);
		await context.close();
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
