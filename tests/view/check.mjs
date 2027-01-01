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

const player = resolve(process.env.PLAYER ?? join(root, 'target/player'));
const server = await serve({
	'/tests/': join(root, 'tests/view'),
	'/player/': player,
	// The pages that the guide prints have it beside them: that is the same one.
	'/made/bonekit.js': join(player, 'bonekit.js'),
	'/made/bonekit.wasm': join(player, 'bonekit.wasm'),
	'/made/': join(root, 'target/view/made'),
});
// GitHub's machines have no graphics card. On a Mac, Chrome without a window uses it only when it is told to.
const card = { linux: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'], darwin: ['--use-angle=metal'] }[process.platform] ?? [];
const args = name === 'chromium' ? card : [];
// WINDOW=1 opens one: on Linux, Firefox has WebGL only with a screen, which xvfb-run pretends to have.
const browser = await playwright[name].launch({ args, headless: !process.env.WINDOW, firefoxUserPrefs: { 'webgl.force-enabled': true } });

// Runs in the page before everything else and writes down what happens.
const spy = () => {
	Object.assign(window, { played: [], clicks: 0, frames: 0, quick: 0, cards: [], held: null, warned: [] });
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
		// With `quick` as on a screen with 120 frames per second, where not every frame has a tick.
		return raf((now) => (held ? held.push(step) : step(quick ? quick += 1000 / 120 : now)));
	};
	// What the followers have at the whole window. Playwright listens there as well, without a signal.
	window.ears = [];
	const listen = window.addEventListener;
	window.addEventListener = function (name, what, options) { if (this === window && options?.signal && /^(pointer|touch|scroll|resize)/.test(name)) ears.push([name, options]); return listen.call(this, name, what, options); };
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

// The driver of a browser is late now and then: a press of a moment then lasts half a second for the page, and what should
// have arrived by now is still on its way. So nothing here is looked at once after a while. Where a check is about time, the
// time of the page stands still and goes on only when the check says so. Otherwise a check waits for what it asks about.
const drawn = (page) => page.evaluate(() => new Promise((done) => own.frame(() => own.frame(() => own.later(done)))));
const clock = async (page) => {
	await page.clock.install({ time: 0 });
	return {
		stop: () => page.clock.pauseAt(60_000),
		// What the browser tells in its own time, like a scroll, comes before.
		go: async (ms) => { await drawn(page); await page.clock.runFor(ms); },
	};
};
// Asks until the answer is good, for five seconds at most, and gives the last one.
const until = async (ask, good) => {
	const end = performance.now() + 5000;
	for (;;) { const now = await ask(); if (good(now) || performance.now() > end) return now; await wait(30); }
};
// Until nobody has asked for a frame for a while: then all have arrived.
const rested = async (page) => { await drawn(page); await until(() => page.evaluate(async () => { const n = frames; await new Promise((done) => own.later(done, 200)); return frames - n; }), (n) => n === 0); };
// A new page, and with `still` one whose time stands once it is told to stop.
async function begin(context, still) {
	// The frames and timers of the browser itself, whatever the time of the page is. The context keeps them before the clock takes them.
	await context.addInitScript(() => { window.own = { frame: requestAnimationFrame.bind(window), later: setTimeout.bind(window) }; });
	const page = await context.newPage();
	return { page, ...(still && await clock(page)) };
}

async function open(options = {}, file = 'index.html', from = browser, still = false) {
	const context = await from.newContext({ viewport: { width: 900, height: 700 }, ...options });
	const { page, stop, go } = await begin(context, still);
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
	await stop?.();
	return { page, asked, go, close: () => context.close(), played: () => page.evaluate(() => played.splice(0)), clicks: () => page.evaluate(() => clicks) };
}
const middle = async (page, what) => { const b = await page.locator(what).boundingBox(); return [b.x + b.width / 2, b.y + b.height / 2]; };
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
// What was played since the last time, against what should have been.
const heard = async (list, wanted, what, more = true) => { const now = []; await until(async () => now.push(...await list()), (n) => n >= wanted.length); expect(same(now, wanted) && more, what, [now, more]); };

// How far the square of follow.html has gone in an element, as the element itself sees it, and how far it should for a
// pointer at a place in the window. In units: 60 are the element.
const looking = () => {
	window.gone = (id) => {
		const view = document.getElementById(id), canvas = view.shadowRoot.querySelector('canvas');
		const { width, height } = canvas, data = canvas.getContext('2d').getImageData(0, 0, width, height).data;
		let [x, y, all] = [0, 0, 0];
		for (let i = 3; i < data.length; i += 4) { const p = (i - 3) / 4; x += data[i] * (p % width + 0.5); y += data[i] * (Math.floor(p / width) + 0.5); all += data[i]; }
		return [x / all / width * canvas.offsetWidth + canvas.offsetLeft, y / all / height * canvas.offsetHeight + canvas.offsetTop].map((n) => n * 60 / view.offsetWidth - 30);
	};
	window.should = (id, at) => {
		if (!at) return [0, 0];
		const b = document.getElementById(id).getBoundingClientRect();
		const [x, y] = [at[0] - b.x - b.width / 2, at[1] - b.y - b.height / 2].map((n) => n * 60 / b.width);
		// In the mirror right is left. The other is turned by a quarter, and half as large, which b.width knows.
		const [a, c] = ({ m: [-x, y], t: [y, -x] }[id] ?? [x, y]).map((n) => n / 120);
		const l = Math.hypot(a, c), k = 15 * (l < 1 ? 2 - l : 1 / l);
		return [a * k, c * k];
	};
	document.querySelector('#a').scrollIntoView({ block: 'center' });
};

// How far the four squares of `dial` have gone, from 0 to 1, and where the slider is.
const numbers = () => {
	window.dial = (id) => {
		const canvas = document.getElementById(id).shadowRoot.querySelector('canvas'), view = document.getElementById(id);
		const { width, height } = canvas, data = canvas.getContext('2d').getImageData(0, 0, width, height).data;
		return [0, 1, 2, 3].map((row) => {
			// The middle of what is painted in the middle of this row.
			const y = Math.round(((20 * row + 10) * view.offsetHeight / 80 - canvas.offsetTop) * height / canvas.offsetHeight);
			let [sum, all] = [0, 0];
			for (let x = 0; x < width; x++) { const a = data[4 * (y * width + x) + 3]; sum += a * (x + 0.5); all += a; }
			return Math.round(1000 * ((sum / all * canvas.offsetWidth / width + canvas.offsetLeft) * 100 / view.offsetWidth - 10) / 80) / 1000 + 0;
		});
	};
	window.painted = async (id) => { while (!document.getElementById(id)?.shadowRoot?.querySelector('canvas').width) await new Promise((done) => requestAnimationFrame(done)); };
	window.slider = () => { const s = document.querySelector('#slider'); return (s.value - s.min) / (s.max - s.min); };
};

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
		await page.evaluate(() => { window.wheels = 0; addEventListener('wheel', () => wheels++, { capture: true, passive: true }); });
		await page.mouse.wheel(0, 400);
		const wheeled = await until(() => page.evaluate(() => [scrollY, wheels]), ([y]) => y > 100);
		expect(wheeled[0] > 100, 'the wheel scrolls the page from above the button', wheeled);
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
		const alive = await until(moves, (n) => n > 0.5);
		await page.emulateMedia({ reducedMotion: 'reduce' });
		const still = await until(moves, (n) => n < 0.01);
		await page.emulateMedia({ reducedMotion: 'no-preference' });
		const again = await until(moves, (n) => n > 0.5);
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
		await rested(page);
		expect(await frames(1000) === 0, 'a drawing that stays still asks for no frame');
		const [wide, high] = await page.evaluate(() => { const b = document.querySelector('#switch bonekit-view').getBoundingClientRect(); return [b.width, b.height]; });
		expect(Math.abs(wide / high - 240 / 128) < 0.02, 'its box gives the element its proportions', [wide, high]);

		await paint();
		await rested(page);
		const before = await paint();
		const place = await middle(page, '#switch'), asked = await page.evaluate(() => window.frames);
		await page.mouse.move(...place);
		const moving = await until(() => page.evaluate((n) => window.frames - n, asked), (n) => n > 0);
		expect(moving > 0, 'a mouse wakes it', moving);
		await page.mouse.move(5, 5);
		await rested(page);
		const [after, again] = [await frames(), await paint()];
		expect(after === 0 && same(before, again), 'after the mouse has left it is as before, and still', [after, before, again]);
		for (const [what, order] of [['size', () => { document.querySelector('#switch bonekit-view').character.size *= 1; }], ['faceTowards', () => { document.querySelector('#switch bonekit-view').character.faceTowards(-1); }], ['hitStop', () => { document.querySelector('#switch bonekit-view').character.hitStop(); }], ['place', () => { document.querySelector('#switch bonekit-view').character.place(0, 0); }]]) {
			const woken = await page.evaluate(`(async () => { const n = frames; (${order})(); await new Promise((done) => setTimeout(done, 100)); return frames - n; })()`);
			await rested(page);
			const rests = await frames(200);
			expect(woken > 0 && rests === 0, `${what} wakes it for a moment`, [woken, rests]);
		}
		await page.evaluate(() => document.querySelector('#switch bonekit-view').character.faceTowards(1));
		await rested(page);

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
		const back = await until(paint, (now) => same(before, now));
		await rested(page);
		expect(same(before, back) && await frames() === 0, 'a graphics card that comes back paints it once more', [before, back]);
		if (name === 'chromium') {
			const chrome = await page.context().newCDPSession(page);
			// Another density alone is not told to the page when it is only pretended, so the window changes with it.
			await chrome.send('Emulation.setDeviceMetricsOverride', { width: 890, height: 700, deviceScaleFactor: 2, mobile: false });
			const [sharp] = await until(paint, ([wide]) => Math.abs(wide - 2 * before[0]) <= 2);
			await rested(page);
			expect(Math.abs(sharp - 2 * before[0]) <= 2 && await frames() === 0, 'a sharper screen gets a sharper picture', [before[0], sharp]);
		}

		// The loader further down moves by itself, but not for those who asked for less motion.
		await page.evaluate(() => scrollTo(0, 9000));
		const loads = await until(frames, (n) => n > 0);
		await page.emulateMedia({ reducedMotion: 'reduce' });
		const calm = await until(frames, (n) => n === 0);
		await page.emulateMedia({ reducedMotion: 'no-preference' });
		const anew = await until(frames, (n) => n > 0);
		expect(loads > 0 && calm === 0 && anew > 0, 'a loader moves by itself, and is still with reduced motion', [loads, calm, anew]);
		// It fell asleep, and while nobody saw it the setting changed.
		await page.emulateMedia({ reducedMotion: 'reduce' });
		await rested(page);
		await page.evaluate(() => scrollTo(0, 0));
		await rested(page);
		await page.emulateMedia({ reducedMotion: 'no-preference' });
		await drawn(page);
		await page.evaluate(() => scrollTo(0, 9000));
		const seen = await until(frames, (n) => n > 0);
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
		const after = await until(shot, (now) => now === before);
		expect(before === during && asked === 0 && pressed === 1 && before === after, 'a lost graphics card leaves the picture and the button, and the picture moves again when the card is back', [before, during, asked, pressed, after]);
		await played();
		await close();
	},

	// The whole graphics process of Chrome ends, as it does on Windows when Chrome starts for the first time. That is more than a
	// lost context: what was painted before is no longer copied. A browser of its own for each, because Chrome gives WebGL
	// to nobody when it happens twice within two minutes.
	async ended() {
		if (name !== 'chromium') return console.log(`--    ${name}: its graphics process cannot be ended here`);
		for (const [when, ms] of [['at the start', 0], ['later', 1500]]) {
			const own = await playwright.chromium.launch({ args, headless: !process.env.WINDOW });
			try {
				const { page } = await open({}, 'index.html', own);
				await wait(ms);
				await page.evaluate(() => { window.back = new Promise((done) => cards[0].canvas.addEventListener('webglcontextrestored', () => done(true), { once: true })); });
				await (await own.newBrowserCDPSession()).send('Browser.crashGpuProcess');
				const back = await page.evaluate(() => Promise.race([back, new Promise((done) => setTimeout(done, 15000, false))]));
				await wait(1000);
				const look = () => page.evaluate(() => [...document.querySelectorAll('bonekit-view')].map((view) => {
					const c = view.shadowRoot.querySelector('canvas'), data = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
					return [data.filter((n, i) => i % 4 === 3 && n).length, data.reduce((all, n) => (all * 31 + n) >>> 0, 7)];
				}));
				const one = await look();
				await wait(500);
				const two = await look();
				await page.screenshot({ path: join(pictures, `${name}-ended-${ms}.png`) });
				expect(back && two.every(([points]) => points > 100), `when the graphics process ends ${when}, every picture comes back`, [back, two]);
				expect(back && one[2][1] !== two[2][1], `and Pip moves again when it was ${when}`, [back, one[2], two[2]]);
			} finally { await own.close(); }
		}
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
		const { page, go, clicks, close } = await open({}, 'reactions.html', browser, true);
		const now = () => page.evaluate(() => did.splice(0));
		const did = async (wanted, says, more = true) => heard(now, wanted, says, more);
		// Firefox has the page further down by the end, where a mouse would miss what is above.
		const at = async (what) => { const view = `${what} bonekit-view, bonekit-view${what}`; await page.locator(view).scrollIntoViewIfNeeded(); return middle(page, view); };
		const to = async (what) => page.mouse.move(...await at(what));
		const press = async (ms) => { await page.mouse.down(); await go(ms); await page.mouse.up(); };
		await go(200);
		await now();

		await to('#b');
		await press(0);
		await go(600);
		await press(0);
		await did(['click one', 'click two'], 'clicks play the clips of click in turn', await clicks() === 2);
		await go(600);
		await page.mouse.dblclick(...await at('#b'));
		await did(['click one', 'click two', 'double_click twice'], 'a double click is two clicks and then its own answer', await clicks() === 4);
		await page.evaluate(() => played.splice(0));
		await press(700);
		await go(50);
		await did(['hold long'], 'a long press plays hold, and neither a release nor a click follows', await clicks() === 4 && same(await page.evaluate(() => played), []));
		await press(0);
		await did(['click one'], 'the click after that is one again', await clicks() === 5);
		await press(300);
		await did(['click two'], 'a short press is a click', await clicks() === 6);
		await go(600);
		const [x, y] = await at('#b');
		const drag = async (far) => { await page.mouse.move(x, y); await page.mouse.down(); await go(100); await page.mouse.move(x + far, y, { steps: 3 }); await go(600); await page.mouse.up(); };
		await drag(18);
		await did(['click one'], 'a press that moves too far is no hold, and still a click', await clicks() === 7);
		await drag(6);
		await did(['hold long'], 'a hand that is not quite still holds as well', await clicks() === 7);
		await page.mouse.move(x, y);
		await page.mouse.down();
		await go(100);
		await page.mouse.move(5, 5);
		await go(600);
		await page.mouse.up();
		await did([], 'a press that leaves is neither', await clicks() === 7);
		await page.mouse.move(x, y);
		await page.mouse.down({ button: 'right' });
		await go(700);
		await page.mouse.up({ button: 'right' });
		await did([], 'the right button is neither', await clicks() === 7);
		await page.keyboard.press('Escape');
		// Held, and then the page clicks by a script before the finger is gone.
		await page.mouse.down();
		await go(700);
		await page.evaluate(() => document.querySelector('#b').click());
		await page.mouse.up();
		await go(50);
		await did(['hold long', 'click two'], 'a click of a script is never taken away', await clicks() === 8);
		// The second press of a double click is long.
		await go(600);
		await page.mouse.down();
		await page.mouse.up();
		await page.mouse.down({ clickCount: 2 });
		await go(700);
		await page.mouse.up({ clickCount: 2 });
		await go(50);
		await did(['click one', 'hold long'], 'a second press that is long is a hold and no double click', await clicks() === 9);

		await page.focus('#b');
		await page.keyboard.press('Enter');
		await page.keyboard.down('Space');
		await go(700);
		await page.keyboard.up('Space');
		await did(['click two', 'click one'], 'Enter and space are clicks, however long', await clicks() === 11);
		const answers = await page.evaluate(() => { const v = document.querySelector('#v'); return ['hold', 'nothing', 'seen', 'seen'].map((what) => v.react(what)); });
		await did(['hold long'], 'a page gives another way to what the file answers', same(answers, [true, false, false, false]));
		await go(1500);
		await page.evaluate(() => {
			const v = document.querySelector('#v');
			v.addEventListener('clip_completed', (e) => { window.ended = e.detail; }, { once: true });
			v.react('hold');
		});
		await go(4000);
		expect(await page.evaluate(() => window.ended) === 'long', 'and it plays there also when nothing has moved for a while');
		await now();

		await to('#a');
		await press(700);
		await go(100);
		const there = () => page.evaluate(() => location.hash === '#there'), still = !await there();
		await press(0);
		await go(100);
		await did(['hold long', 'click one'], 'a link leads nowhere after a long press, and on after a click', still && await there());
		await to('#l');
		await press(700);
		await go(50);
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
		await go(50);
		await did(['hold long', 'click one', 'click two', 'click two'], 'after a long press only its own click is taken away', await clicks() === until);
		// A label somewhere else brings a click without a press. It comes long after the finger has gone.
		await page.evaluate(() => { const label = document.createElement('label'); label.id = 'far'; label.htmlFor = 'b'; label.textContent = 'B'; document.body.prepend(label); });
		await to('#b');
		await press(700);
		await go(600);
		await page.click('#far');
		await go(50);
		await did(['hold long', 'click one'], 'and only right after it', await clicks() === until + 1);

		await page.evaluate(() => document.querySelector('#b').setAttribute('aria-disabled', 'true'));
		await page.mouse.dblclick(...await at('#b'));
		await press(700);
		await did([], 'out of use it answers nothing');
		await page.evaluate(() => document.querySelector('#b').removeAttribute('aria-disabled'));
		await page.mouse.down();
		await go(200);
		await page.evaluate(() => { document.querySelector('#b').disabled = true; });
		await go(500);
		await page.mouse.up();
		await did([], 'nor when it goes out of use during a long press');
		await page.evaluate(() => { document.querySelector('#b').disabled = false; });
		await page.mouse.down();
		await go(200);
		await page.evaluate(() => document.querySelector('#b bonekit-view').remove());
		await go(500);
		await page.mouse.up();
		await go(50);
		await did([], 'taken away during a long press it answers nothing');
		await to('#n');
		await page.mouse.down();
		await go(100);
		await page.evaluate(() => { const other = document.createElement('button'); document.body.append(other); other.append(document.querySelector('#n bonekit-view')); });
		await go(700);
		await page.mouse.up();
		await go(50);
		await did([], 'put into another button during a long press it answers nothing');
		await close();
	},

	// The same with the time of the browser itself: its own timers say whether the answer comes when it should.
	async pressing() {
		const { page, close } = await open({}, 'reactions.html');
		await rested(page);
		await page.evaluate(() => {
			did.length = 0;
			document.querySelector('#b').addEventListener('pointerdown', () => { for (const ms of [450, 1000]) setTimeout(() => did.push(ms), ms); }, { once: true });
		});
		await page.mouse.move(...await middle(page, '#b bonekit-view'));
		await page.mouse.down();
		const now = await until(() => page.evaluate(() => did), (all) => all.includes(1000));
		await page.mouse.up();
		expect(same(now, [450, 'hold long', 1000]), 'the answer to a long press comes after half a second', now);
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
		const { page, go, clicks, close } = await open({ hasTouch: true, viewport: { width: 390, height: 700 } }, 'reactions.html', browser, true);
		const now = () => page.evaluate(() => did.splice(0));
		await go(200);
		await now();
		await page.touchscreen.tap(...await middle(page, '#b'));
		await go(100);
		await heard(now, ['click one'], 'a finger clicks', await clicks() === 1);
		if (name !== 'chromium') {
			const say = (step) => page.evaluate(([type, x = 0, isPrimary = true]) => document.querySelector('#b').dispatchEvent(new PointerEvent(type, { bubbles: type !== 'pointerleave', isPrimary, pointerType: 'touch', clientX: 50 + x, clientY: 50 })), step);
			const made = [];
			const after = async (...steps) => { for (const step of steps) await (typeof step === 'number' ? go(step) : say(step)); made.push((await now()).join()); };
			await after(['pointerdown'], 650, ['pointerup'], ['pointerleave']);
			await after(['pointerdown'], 100, ['pointermove', 15], 550, ['pointerup'], ['pointerleave']);
			await after(['pointerdown'], 100, ['pointercancel'], 550);
			// A second finger neither begins a press anew nor ends one.
			await after(['pointerdown'], 300, ['pointerdown', 0, false], 280, ['pointercancel']);
			expect(same(made, ['hold long', '', '', 'hold long']), 'a finger holds, unless it moves or begins to scroll', made);
			return close();
		}
		const chrome = await page.context().newCDPSession(page);
		const finger = (type, ...touchPoints) => chrome.send('Input.dispatchTouchEvent', { type, touchPoints });
		await go(600);
		const [x, y] = await middle(page, '#b');
		await finger('touchStart', { x, y });
		await go(700);
		await finger('touchEnd');
		await go(200);
		await heard(now, ['hold long'], 'a finger that stays holds, and no click follows', await clicks() === 1);
		// Low enough for the finger to stay on the screen.
		await page.evaluate(() => { document.body.style.paddingTop = '400px'; scrollTo(0, 0); });
		await go(200);
		const [left, low] = await middle(page, '#b');
		await finger('touchStart', { x: left, y: low });
		for (let far = 20; far <= 300; far += 20) await finger('touchMove', { x: left, y: low - far });
		await go(600);
		await finger('touchEnd');
		await page.waitForFunction(() => scrollY > 200, null, { timeout: 5000 }).catch(() => {});
		await heard(now, [], 'a finger that begins there and scrolls is no click and no hold', await page.evaluate(() => scrollY > 200) && await clicks() === 1);
		await close();
	},

	// The slider that the guide prints: what the finger holds is what it sees, and the keyboard and the progress bar work.
	async volume() {
		const context = await browser.newContext({ viewport: { width: 700, height: 200 } });
		const { page, stop, go } = await begin(context, true);
		page.on('pageerror', (e) => expect(false, 'no script of the slider fails', e.message));
		await page.goto(`${server.address}made/volume.html`);
		await page.waitForFunction(() => [...document.querySelectorAll('bonekit-view')].every((v) => v.character));
		await stop();
		// How far the middle of the knob, 24 24 in the drawing, is from the left of the element.
		const knob = (id) => page.evaluate((id) => {
			const who = document.querySelector(`[for=${id}]`).character;
			const [a, c, e] = who.drawn.subarray(5 + 11 * who.pieces + 8 * (who.kind.bones.indexOf('knob') + 1));
			return a * (24 - 120) + c * (24 - 48) + e + 120;
		}, id);
		await go(600);
		expect(Math.abs(await knob('volume') - 100.8) < 0.5 && Math.abs(await knob('loaded') - 100.8) < 0.5, 'the printed slider and the progress bar show 40 of 100', [await knob('volume'), await knob('loaded')]);
		const { x, y } = await page.locator('.slider').boundingBox();
		await page.mouse.move(x + await knob('volume'), y + 24);
		await page.mouse.down();
		const off = [];
		for (const to of [60, 130, 170, 205, 90]) { await page.mouse.move(x + to, y + 24, { steps: 6 }); await go(500); off.push(Math.abs(await knob('volume') - to)); }
		await page.mouse.up();
		expect(off.every((n) => n < 2), 'the printed knob is under the finger', off);
		await page.focus('#volume');
		await page.keyboard.press('End');
		await go(600);
		expect(Math.abs(await knob('volume') - 216) < 0.5, 'and the key End takes it to the end', await knob('volume'));
		await context.close();
	},

	// The switch that the guide prints: one file, and a page that changes nothing but aria-checked.
	async light() {
		const context = await browser.newContext({ viewport: { width: 400, height: 200 } });
		const { page, stop, go } = await begin(context, true);
		page.on('pageerror', (e) => expect(false, 'no script of the switch fails', e.message));
		await page.goto(`${server.address}made/light.html`);
		await page.waitForFunction(() => document.querySelector('bonekit-view').character);
		await stop();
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
			await go(900);
			places.push([await page.getAttribute('#light', 'aria-checked') === on, Math.round(await knob())]);
			await page.screenshot({ path: join(pictures, `${name}-light-${on === 'true' ? 'on' : 'off'}.png`) });
		}
		expect(same(places, [[true, 112], [true, 0], [true, 112], [true, 0]]), 'the printed switch goes on and off with keys and mouse, and stays there', places);
		// Twice within the way there: it turns round where it is.
		await page.evaluate(() => { document.querySelector('#light').click(); });
		await go(150);
		await page.evaluate(() => document.querySelector('#light').click());
		await go(20);
		const half = await knob();
		await go(900);
		expect(half > 5 && half < 107 && Math.abs(await knob()) < 0.5, 'pressed again on the way it turns round', [half, await knob()]);
		await context.close();
	},

	// Eyes that go after the pointer: a square that is painted where they look.
	async following() {
		const { page, go, close, clicks } = await open({}, 'follow.html', browser, true);
		await page.evaluate(looking);
		const all = ['a', 'c', 'm', 't', 'o', 'e'];
		// How far each has gone, against how far it should for a pointer there, or for none.
		const look = async (what, ids, at, more = true) => {
			const [is, wanted] = await page.evaluate(([ids, at]) => [ids.map(gone), ids.map((id) => should(id, at))], [ids, at]);
			expect(more && is.every((v, i) => v.every((n, j) => Math.abs(n - wanted[i][j]) < 1.2)), what, [is, wanted, more]);
		};
		const count = () => page.evaluate(() => frames), asked = async (ms) => { const n = await count(); await go(ms); return await count() - n; };
		await go(400);
		await look('without a pointer all look ahead', all, null);
		expect(same(await page.evaluate(() => ears.map(([name, options]) => [name, !!options?.passive])), ['pointermove', 'pointerdown', 'touchstart', 'touchmove', 'touchend', 'touchcancel', 'pointerout', 'scroll', 'resize'].map((name) => [name, true])), 'one listener of each kind for all of them, none of which can hold up the page', await page.evaluate(() => ears));

		const [x, y] = await middle(page, '#a');
		await page.mouse.move(5, 5);
		await page.mouse.move(880, y - 30, { steps: 4 });
		await go(450);
		await look('two of them go after a mouse anywhere on the page, and so does one in a mirror and one that is turned and small', ['a', 'c', 'm', 't'], [880, y - 30]);
		await look('one with follow="off" and one out of use do not', ['o', 'e'], null);
		const quiet = await asked(300);
		await go(600);
		await look('a mouse that rests is forgotten', all, null, quiet === 0);
		const after = await asked(300);
		expect(quiet === 0 && after === 0, 'nothing asks for a frame once all have arrived, before and after', [quiet, after]);

		await page.mouse.move(x + 6, y + 4);
		await page.mouse.move(x, y);
		await go(400);
		await look('on the very place it looks ahead', ['a'], [x, y]);
		await page.mouse.move(x + 50, y + 200);
		await go(400);
		await look('and near it not all the way', ['a'], [x + 50, y + 200]);
		// They have arrived and sleep before the page moves.
		await page.mouse.move(x, y + 60);
		await go(400);
		await page.evaluate(() => scrollBy(0, 160));
		await go(400);
		await look('after scrolling it looks where the pointer is by then', ['a', 'c', 'm', 't'], [x, y + 60], await page.evaluate(() => document.querySelector('#a').getBoundingClientRect().y) < y - 150);
		await page.evaluate(() => scrollBy(0, -160));
		await page.mouse.move(560, y + 90);
		await go(400);
		const was = await middle(page, '#a');
		// Not smaller than this: in a real window the pointer of the screen would be left outside, and that ends the following.
		await page.setViewportSize({ width: 760, height: 620 });
		await go(500);
		await look('and after the window has got another size', ['a', 'c', 'm', 't'], [560, y + 90], JSON.stringify(was) !== JSON.stringify(await middle(page, '#a')));
		await page.setViewportSize({ width: 900, height: 700 });
		await page.evaluate(() => { document.querySelector('#c').style.cssText = 'width: 45px; height: 45px'; document.documentElement.style.zoom = 1.3; document.querySelector('#a').scrollIntoView({ block: 'center' }); });
		const [zx, zy] = await middle(page, '#a');
		await page.mouse.move(zx - 80, zy + 30);
		await go(500);
		await look('and when the page is larger', ['a', 'm', 't'], [zx - 80, zy + 30]);
		await page.evaluate(() => { document.querySelector('#c').style.cssText = ''; document.documentElement.style.zoom = ''; document.querySelector('#a').scrollIntoView({ block: 'center' }); });

		await page.mouse.move(880, 20);
		await go(300);
		await page.evaluate(() => document.documentElement.dispatchEvent(new PointerEvent('pointerout', { bubbles: true, pointerType: 'mouse' })));
		await go(400);
		await look('it looks ahead when the pointer leaves the window', all, null);

		// The page chooses.
		const told = [5, 690];
		await page.evaluate(([x, y]) => { for (const id of ['a', 'o', 'e']) document.getElementById(id).lookAt(x, y); }, told);
		await page.mouse.move(880, 20);
		await go(1500);
		await look('a page that chooses goes before the pointer, also where that is off, and for as long as it likes', ['a', 'o'], told);
		await look('but not where it is out of use', ['e'], null);
		await page.evaluate(() => { quick = performance.now(); document.querySelector('#o').lookAt(700, 60); });
		await go(1500);
		await look('and on a quick screen', ['o'], [700, 60], await asked(300) === 0);
		await page.evaluate(() => { quick = 0; });
		await page.evaluate(() => { document.querySelector('#d').disabled = false; });
		await go(400);
		await look('and there from the moment it is not', ['e'], told);
		await page.evaluate(() => { document.querySelector('#d').disabled = true; });
		await go(400);
		await look('until it is again', ['e'], null);
		await page.mouse.move(870, 25);
		await page.evaluate(() => document.querySelector('#a').lookAhead());
		await page.evaluate(() => document.querySelector('#o').lookAhead());
		await go(400);
		await look('afterwards it is the pointer again', ['a'], [870, 25]);
		await look('or nothing', ['o'], null);
		await page.evaluate(() => { document.querySelector('#o').removeAttribute('follow'); document.querySelector('#c').setAttribute('follow', 'off'); });
		await page.mouse.move(880, 20);
		await go(400);
		await look('the attribute can be changed', ['o', 'a'], [880, 20]);
		await look('in both directions', ['c'], null);

		// Clicks and scrolling stay with the page.
		await page.evaluate(() => { document.querySelector('#d').disabled = true; });
		const from = await page.evaluate(() => scrollY);
		await page.click('#b');
		await page.mouse.wheel(0, 50);
		expect(await clicks() === 1 && await until(() => page.evaluate(() => scrollY), (y) => y !== from) !== from, 'clicks and scrolling stay with the page');

		// How many frames a pointer that moves asks for.
		const wake = async () => { const n = await count(); for (let i = 0; i < 10; i++) { await page.evaluate((i) => dispatchEvent(new PointerEvent('pointermove', { clientX: 40 * i, clientY: 9, pointerType: 'mouse' })), i); await go(20); } return await count() - n; };
		await page.emulateMedia({ reducedMotion: 'reduce' });
		await go(200);
		await page.mouse.move(20, 20);
		await go(200);
		const calm = await asked(200) + await wake();
		await look('with reduced motion nobody follows', all, null, calm === 0);
		await page.emulateMedia({ reducedMotion: 'no-preference' });

		// Nobody in view, and then nobody at all.
		await page.evaluate(() => scrollTo(0, 0));
		await go(400);
		const away = await wake();
		expect(away === 0, 'out of view a pointer that moves asks for no frame', away);
		const gone = await page.evaluate(async () => {
			const views = [...document.querySelectorAll('bonekit-view')], at = views[0].parentNode;
			for (const view of views) view.remove();
			const left = ears.filter(([, { signal }]) => !signal.aborted).length;
			await new Promise((done) => own.later(done, 100));
			at.append(views[0]);
			await new Promise((done) => views[0].addEventListener('load', done, { once: true }));
			return [left, ears.filter(([, { signal }]) => !signal.aborted).length];
		});
		expect(same(gone, [0, 9]), 'with the last of them the listeners go, and they come back with the next one', gone);
		await page.evaluate(() => document.querySelector('#a').scrollIntoView({ block: 'center' }));
		await page.mouse.move(700, 600);
		await go(500);
		await look('which follows again', ['a'], [700, 600]);
		await page.evaluate(() => document.querySelector('#a').setAttribute('follow', 'off'));
		await go(400);
		const off = await wake();
		await page.evaluate(() => { document.querySelector('#a').removeAttribute('follow'); document.querySelector('#b').disabled = true; });
		await go(400);
		const out = await wake();
		expect(off === 0 && out === 0, 'where nobody may follow a pointer that moves asks for no frame', [off, out]);
		await close();
	},

	// A finger counts while it touches. Only Chrome can be given a real one.
	async finger() {
		const { page, go, close } = await open({ hasTouch: true, viewport: { width: 390, height: 700 } }, 'follow.html', browser, true);
		await page.evaluate(looking);
		const chrome = name === 'chromium' ? await page.context().newCDPSession(page) : null;
		const touch = (type, ...at) => (chrome
			? chrome.send('Input.dispatchTouchEvent', { type: { touchstart: 'touchStart', touchmove: 'touchMove', touchend: 'touchEnd' }[type], touchPoints: at.map(([x, y]) => ({ x, y })) })
			: page.evaluate(([type, at]) => { const e = new Event(type, { bubbles: true }); e.touches = at.map(([clientX, clientY]) => ({ clientX, clientY })); document.body.dispatchEvent(e); }, [type, at]));
		const look = async (what, at, more = true) => { const [is, wanted] = await page.evaluate((at) => [gone('a'), should('a', at)], at); expect(more && is.every((n, j) => Math.abs(n - wanted[j]) < 1.2), what, [is, wanted, more]); };
		await touch('touchstart', [20, 600]);
		await go(400);
		await look('it looks at a finger that touches', [20, 600]);
		const from = await page.evaluate(() => scrollY);
		for (let i = 1; i <= 10; i++) { await touch('touchmove', [20 + i, 600 - 30 * i]); await go(20); }
		const down = !chrome || await until(() => page.evaluate(() => scrollY), (y) => y > from + 100) > from + 100;
		await go(400);
		await look('and goes after it, also while it scrolls the page', [30, 300], down);
		await touch('touchend');
		await go(500);
		await look('until it is gone', null);
		await close();
	},

	// Nobody clicks a progress bar, so the drawing that follows one answers itself, and once wherever it lies.
	async progress() {
		const { page, go, close } = await open({}, 'progress.html', browser, true);
		const now = () => page.evaluate(() => did.splice(0));
		const click = async (what, wanted, says) => {
			await page.mouse.click(...await middle(page, what));
			// A label clicks its control as well, and a second answer would come by now.
			await go(100);
			await heard(now, wanted, says);
		};
		await go(200);
		await now();
		await click('#beside', ['click one'], 'a drawing that follows a progress bar answers a click');
		await click('#one', ['click two'], 'and so does a click on the bar');
		await click('#labelled', ['click one'], 'in a label it answers once');
		await click('#two', ['click two'], 'and once when the bar in the label is clicked');
		await click('#under', ['click one'], 'and once when the bar lies over it');
		await click('#inside', ['click one'], 'and once in a button');
		await click('#slid', ['click one'], 'under a slider it answers once');
		await click('#off', [], 'what follows a bar that is out of use stays quiet');
		await click('#far', [], 'and a drawing beside a button does not say that the button was clicked');
		await go(600);
		await page.mouse.dblclick(...await middle(page, '#beside'));
		await go(100);
		await heard(now, ['click one', 'click two', 'double_click twice'], 'a double click on the drawing is answered as on a button');
		await page.mouse.down();
		await go(700);
		await page.mouse.up();
		await go(100);
		await heard(now, ['hold long'], 'and so is a long press, without a click after it');
		await close();
	},

	// Numbers from a slider, a progress bar, an attribute and a script.
	async values() {
		const { page, close } = await open({}, 'values.html');
		await page.evaluate(numbers);
		const near = async (what, id, wanted, more = true) => {
			const is = await page.evaluate((id) => dial(id), id);
			expect(more && wanted.every((n, i) => n === null || Math.abs(is[i] - n) < 0.015), what, [is, wanted, more]);
		};
		await near('a slider gives its number from the first picture on', 'a', [0.5, 0]);
		await near('and so does a progress bar', 'p', [0.75, 0]);
		await near('and an attribute', 'v', [0.25, 0]);
		expect(await page.evaluate(() => warned.length === 0), 'what belongs to a slider needs no label of its own', await page.evaluate(() => warned));

		// The slider is above the drawing, and a mouse that drags it has the square under it all the time.
		const along = async (page) => {
			const drag = await page.evaluate(() => { const b = document.querySelector('#slider').getBoundingClientRect(); return [b.x, b.y, b.width, b.height]; });
			return (n) => [drag[0] + 8 + n * (drag[2] - 16), drag[1] + drag[3] / 2];
		};
		const at = await along(page);
		await page.mouse.move(...at(0.5));
		await page.mouse.down();
		await page.mouse.move(...at(0.9), { steps: 30 });
		await page.mouse.up();
		await rested(page);
		const dragged = await page.evaluate(() => slider());
		await near('a mouse drags it', 'a', [dragged, 0], dragged > 0.85);
		// How far it is behind while the mouse goes on, one frame for each step.
		const still = await open({}, 'values.html', browser, true);
		await still.page.evaluate(numbers);
		const there = await along(still.page), behind = [];
		await still.page.mouse.move(...there(0.5));
		await still.page.mouse.down();
		for (let i = 0; i <= 30; i++) {
			await still.page.mouse.move(...there(0.5 + i / 75));
			await still.go(16);
			behind.push(await still.page.evaluate(() => slider() - dial('a')[0]));
		}
		await still.page.mouse.up();
		await still.close();
		expect(behind.slice(-12).every((n) => Math.abs(n) < 0.05), 'and the drawing stays under it', behind);
		// Two frames after the page has heard of it, however late that is.
		await page.evaluate(() => { window.soon = new Promise((done) => document.querySelector('#slider').addEventListener('input', () => requestAnimationFrame(() => requestAnimationFrame(() => done(dial('a')[0]))), { once: true })); });
		await page.mouse.click(...at(0.1));
		const soon = await page.evaluate(() => window.soon);
		await rested(page);
		const clicked = await page.evaluate(() => slider());
		await near('a click beside it is a jump, which is eased', 'a', [clicked, 0], clicked < 0.15 && soon > 0.3);
		await page.evaluate(() => { const s = document.querySelector('#slider'); s.blur(); s.focus({ focusVisible: true }); });
		await page.keyboard.press('End');
		await rested(page);
		await near('the keyboard moves it, and its state says that it has the focus', 'a', [1, 0, null, 1], await page.evaluate(() => document.activeElement.id === 'slider'));
		await page.keyboard.press('ArrowLeft');
		await rested(page);
		await near('by a single step', 'a', [0.98]);
		await page.evaluate(() => document.querySelector('#form').reset());
		await rested(page);
		await near('a form that is reset resets it', 'a', [0.5]);

		await page.evaluate(() => { document.querySelector('#progress').value = 1; document.querySelector('#v').setAttribute('value', 0.8); });
		await rested(page);
		await near('a progress bar that goes on takes it along', 'p', [0.25]);
		await near('and an attribute that changes', 'v', [0.8]);
		const said = await page.evaluate(() => {
			const v = document.querySelector('#v');
			const yes = [v.setValue('sun', 0.5), v.setValue('fill', 2), v.setValue('nothing', 1), v.setValue('fill', 'much')];
			return [...yes, v.getValue('sun'), v.getValue('fill'), v.getValue('nothing')];
		});
		await rested(page);
		await near('a script gives any value', 'v', [1, 0.5], same(said, [true, true, false, true, 0.5, 1, 0]));

		// Marks on the way up, and none on the way down.
		const marks = await page.evaluate(async () => {
			const v = document.querySelector('#v'), heard = [];
			v.addEventListener('clip_mark', (e) => heard.push(e.detail.clip));
			for (const n of [0, 1, 0]) { v.setValue('sun', n); await new Promise((done) => setTimeout(done, 200)); }
			return heard;
		});
		expect(same(marks, ['go_sun']), 'a mark is news on the way up only', marks);
		const asked = (ms) => page.evaluate(async (ms) => { const n = frames; await new Promise((done) => setTimeout(done, ms)); return frames - n; }, ms);
		await rested(page);
		const quiet = await asked(300);
		expect(quiet === 0, 'nothing asks for a frame once all have arrived', quiet);

		// Before its file, before its slider, and with another slider.
		const added = await page.evaluate(async () => {
			const form = document.querySelector('#form'), v = document.createElement('bonekit-view');
			Object.assign(v, { id: 'n', className: 'dial' });
			v.setAttribute('for', 'later');
			v.setAttribute('src', '/made/dial.bonekit');
			v.setValue('sun', 1);
			form.append(v);
			const later = document.createElement('input');
			Object.assign(later, { type: 'range', id: 'later', value: 75 });
			form.append(later);
			await new Promise((done) => v.addEventListener('load', done, { once: true }));
			await painted('n');
			const first = dial('n');
			v.setAttribute('for', 'slider');
			await new Promise((done) => setTimeout(done, 900));
			return [first, dial('n')].map((l) => l.slice(0, 2).map((n) => Math.round(100 * n)));
		});
		expect(same(added, [[75, 100], [50, 100]]), 'one that comes before its slider finds it, and changes to another', added);

		await page.emulateMedia({ reducedMotion: 'reduce' });
		await page.evaluate(() => { document.querySelector('#progress').value = 4; });
		const calm = await page.evaluate(() => new Promise((done) => { let i = 0; const next = () => (i++ < 6 ? requestAnimationFrame(next) : done(dial('p')[0])); next(); }));
		expect(calm === 1, 'with reduced motion the number is there at once', calm);
		await close();
	},

	// The way of a drawing through the window gives its number.
	async scrolling() {
		const { page, close } = await open({}, 'values.html');
		await page.evaluate(numbers);
		// The number that the place of an element in the window means, and the one that it shows.
		const both = (id) => page.evaluate((id) => { const b = document.getElementById(id).getBoundingClientRect(); return [(innerHeight - b.top) / (innerHeight + b.height), dial(id)[2]]; }, id);
		const goes = async (what, ids, more = true) => { const all = await Promise.all(ids.map(both)); expect(more && all.every(([a, b]) => Math.abs(a - b) < 0.02), what, [all, more]); };
		const to = (y) => page.evaluate((y) => scrollTo(0, y), y);
		const middle = await page.evaluate(() => { const b = document.querySelector('#s').getBoundingClientRect(); return b.y + scrollY + b.height / 2 - innerHeight / 2; });
		const shown = (id) => page.evaluate((id) => dial(id)[2], id);
		expect(await shown('top') === 0, 'at the top of the page the way begins at 0', await shown('top'));
		await to(middle);
		await rested(page);
		await goes('in the middle of the window it is half way, and one beside it as well', ['s', 's2'], Math.abs(await shown('s') - 0.5) < 0.015);
		for (const far of [-350, 300]) { await to(middle + far); await rested(page); await goes(`${far} px from there it is where its place says`, ['s', 's2']); }

		// The picture is with the page in every frame, one for each step.
		const still = await open({}, 'values.html', browser, true), tied = [];
		await still.page.evaluate(numbers);
		await still.page.evaluate((y) => scrollTo(0, y), middle - 400);
		await still.go(400);
		for (let i = 0; i < 60; i++) {
			await still.page.evaluate(() => scrollBy(0, 12));
			await still.go(16);
			tied.push(await still.page.evaluate(() => { const b = document.querySelector('#s').getBoundingClientRect(); return (innerHeight - b.top) / (innerHeight + b.height) - dial('s')[2]; }));
		}
		await still.close();
		expect(Math.max(...tied.slice(15).map(Math.abs)) < 0.045, 'while the page scrolls the picture is at most two frames behind', tied);

		// The page is never held up.
		await to(middle + 320);
		await rested(page);
		await page.mouse.move(400, 300);
		const from = await page.evaluate(() => scrollY);
		for (let i = 0; i < 8; i++) { await page.mouse.wheel(0, -90); await wait(12); }
		await rested(page);
		await goes('after a fast wheel too', ['s', 's2'], await page.evaluate(() => scrollY) < from - 300);
		await to(middle);
		await page.setViewportSize({ width: 800, height: 560 });
		await rested(page);
		await goes('and after the window has another size', ['s', 's2']);
		await page.setViewportSize({ width: 900, height: 700 });
		await page.evaluate(() => { document.querySelector('#s').style.cssText = 'width: 100px; height: 80px'; });
		await rested(page);
		await goes('and the element', ['s', 's2']);
		const heard = await page.evaluate(() => ears.map(([name, o]) => [name, !!o.passive]));
		expect(same(heard, [['scroll', true], ['resize', true]]), 'one listener of each kind for all, and none can hold up the page', heard);

		// In a box of its own.
		await page.evaluate(() => { const box = document.querySelector('#box'); box.scrollIntoView({ block: 'center' }); const v = document.querySelector('#b'); box.scrollTop = v.offsetTop - box.offsetTop + v.offsetHeight / 2 - box.clientHeight / 2; });
		await rested(page);
		const boxed = [await shown('b')];
		await page.evaluate(() => scrollBy(0, 60));
		await rested(page);
		boxed.push(await shown('b'));
		await page.evaluate(() => { document.querySelector('#box').scrollTop += 140; });
		await rested(page);
		boxed.push(await shown('b'));
		expect([0.5, 0.5, 0.75].every((n, i) => Math.abs(n - boxed[i]) < 0.015), 'in a box that scrolls the box counts, and not the page', boxed);

		// What moves it without a scroll: it grows itself, or something above it comes late. And a box inside a component.
		const boxedPlace = (id) => page.evaluate((id) => { const v = document.getElementById(id).getBoundingClientRect(), box = document.querySelector('#box'), b = box.getBoundingClientRect(); return [(b.top + box.clientTop + box.clientHeight - v.top) / (box.clientHeight + v.height), dial(id)[2]]; }, id);
		await page.evaluate(() => { document.querySelector('#b').style.cssText = 'width: 100px; height: 80px'; });
		await rested(page);
		const grown = await boxedPlace('b');
		expect(Math.abs(grown[0] - grown[1]) < 0.02 && Math.abs(grown[1] - boxed[2]) > 0.05, 'in a box it counts with its own new size', grown);
		await page.evaluate(() => { document.documentElement.style.overflowAnchor = 'none'; });
		await to(middle);
		await rested(page);
		const before = await shown('s');
		await page.evaluate(() => { document.querySelector('#form').style.paddingBottom = '150px'; });
		await rested(page);
		await goes('what comes late above it moves it on its way', ['s', 's2'], Math.abs(await shown('s') - before) > 0.1);
		await page.evaluate(() => {
			document.querySelector('#form').style.paddingBottom = '';
			const outside = document.createElement('div'), box = document.createElement('div'), view = document.createElement('bonekit-view');
			outside.id = 'part';
			box.style.cssText = 'height: 300px; overflow: auto';
			box.append(...['div', 'p', 'div'].map((name) => document.createElement(name)));
			for (const one of box.querySelectorAll('div')) one.style.height = '600px';
			view.style.cssText = 'display: block; width: 200px; height: 160px';
			view.setAttribute('label', 'Inside');
			view.setAttribute('src', '/made/dial.bonekit');
			box.children[1].append(view);
			outside.attachShadow({ mode: 'open' }).append(box);
			document.querySelector('#s').before(outside);
			window.inner = { box, view };
			box.scrollTop = 600;
			outside.scrollIntoView({ block: 'center' });
		});
		await page.waitForFunction(() => inner.view.character && inner.view.getValue('scroll') > 0, null, { timeout: 5000 }).catch(() => {});
		await rested(page);
		const inside = await page.evaluate(async () => {
			const seen = [inner.view.getValue('scroll')];
			inner.box.scrollTop -= 200;
			await new Promise((done) => setTimeout(done, 400));
			return [...seen, inner.view.getValue('scroll')];
		});
		expect(inside[0] > 0.5 && Math.abs(inside[0] - inside[1] - 200 / 460) < 0.02, 'in a box inside a component as well', inside);
		await page.evaluate(() => document.querySelector('#part').remove());

		await to(1e6);
		await rested(page);
		expect(await shown('end') === 1, 'at the end of the page the way ends at 1', await shown('end'));

		// The script takes over, nothing is in view, and nobody is left.
		const asked = () => page.evaluate(async () => { const n = frames; for (let i = 0; i < 8; i++) { scrollBy(0, i % 2 ? 5 : -5); await new Promise((done) => setTimeout(done, 20)); } return frames - n; });
		await to(middle - 1200);
		await rested(page);
		const away = await asked();
		await to(middle);
		await rested(page);
		await page.evaluate(() => { for (const id of ['s', 's2']) document.getElementById(id).setValue('scroll', 0.1); });
		await rested(page);
		const quiet = await asked();
		expect(away === 0 && quiet === 0 && Math.abs(await shown('s') - 0.1) < 0.015, 'out of view, and once a script has said the number, scrolling asks for no frame', [away, quiet, await shown('s')]);
		const left = await page.evaluate(() => { for (const v of document.querySelectorAll('bonekit-view')) v.remove(); return ears.filter(([, { signal }]) => !signal.aborted).length; });
		expect(left === 0, 'with the last of them the listeners go', left);
		await close();

		const calm = await open({ reducedMotion: 'reduce' }, 'values.html');
		await calm.page.evaluate(numbers);
		const rests = [];
		for (const y of [middle - 300, middle + 250]) { await calm.page.evaluate((y) => scrollTo(0, y), y); await rested(calm.page); rests.push(await calm.page.evaluate(() => dial('s')[2])); }
		expect(rests.every((n) => Math.abs(n - 0.5) < 0.01), 'with reduced motion it rests in the middle of its clip', rests);
		await calm.close();

		// A page that opens where it was left.
		const again = await open({}, 'values.html');
		await again.page.evaluate(() => { sessionStorage.at = document.querySelector('#s').getBoundingClientRect().top + scrollY - innerHeight / 5; sessionStorage.high = document.documentElement.scrollHeight; });
		await again.page.addInitScript(() => { history.scrollRestoration = 'manual'; const go = () => (document.scrollingElement?.scrollHeight === +sessionStorage.high ? scrollTo(0, +sessionStorage.at) : requestAnimationFrame(go)); go(); });
		await again.page.addInitScript(numbers);
		await again.page.addInitScript(() => { painted('s').then(() => { window.first = dial('s')[2]; }); });
		// The drawings come after the browser has put the page where it was.
		await again.page.route('**/dial.bonekit', async (r) => { await again.page.waitForFunction(() => scrollY > 0); await r.continue(); });
		await again.page.reload();
		await again.page.waitForFunction(() => window.first !== undefined);
		const opened = await again.page.evaluate(() => { const b = document.querySelector('#s').getBoundingClientRect(); return [first, (innerHeight - b.top) / (innerHeight + b.height)]; });
		expect(Math.abs(opened[0] - opened[1]) < 0.015 && opened[1] > 0.6 && opened[1] < 0.9, 'a page that opens in the middle begins there', opened);
		await again.close();
	},

	// A finger that scrolls the page over a drawing goes on scrolling, and one that drags the slider drags the drawing. Only Chrome can be given a real one.
	async swiping() {
		if (name !== 'chromium') return;
		const { page, close } = await open({ hasTouch: true, viewport: { width: 390, height: 700 } }, 'values.html');
		await page.evaluate(numbers);
		const chrome = await page.context().newCDPSession(page);
		const touch = (type, ...at) => chrome.send('Input.dispatchTouchEvent', { type, touchPoints: at.map(([x, y]) => ({ x, y })) });
		await page.evaluate(() => document.querySelector('#s').scrollIntoView({ block: 'center' }));
		await wait(600);
		const [x, y] = await middle(page, '#s'), from = await page.evaluate(() => [scrollY, dial('s')[2]]);
		await touch('touchStart', [x, y]);
		for (let i = 1; i <= 12; i++) { await touch('touchMove', [x, y - 15 * i]); await wait(16); }
		await touch('touchEnd');
		await wait(900);
		const now = await page.evaluate(() => [scrollY, dial('s')[2]]);
		expect(now[0] > from[0] + 120 && now[1] > from[1] + 0.12, 'a finger on the drawing scrolls the page, and the drawing goes along', [from, now]);
		await page.evaluate(() => document.querySelector('#slider').scrollIntoView({ block: 'center' }));
		await wait(300);
		const b = await page.locator('#slider').boundingBox();
		await touch('touchStart', [b.x + b.width / 2, b.y + 80]);
		for (let i = 1; i <= 12; i++) { await touch('touchMove', [b.x + b.width / 2 + 6 * i, b.y + 80]); await wait(16); }
		await touch('touchEnd');
		await wait(500);
		const pulled = await page.evaluate(() => [slider(), dial('a')[0]]);
		expect(pulled[0] > 0.8 && Math.abs(pulled[0] - pulled[1]) < 0.015, 'and a finger on the slider drags it', pulled);
		await close();
	},

	// The page that the guide prints.
	async guide() {
		const context = await browser.newContext({ viewport: { width: 900, height: 700 } });
		const { page, stop, go } = await begin(context, true);
		page.on('pageerror', (e) => expect(false, 'no script of the guide fails', e.message));
		await page.goto(`${server.address}made/guide.html`);
		await page.waitForFunction(() => [...document.querySelectorAll('bonekit-view')].every((v) => v.character));
		await stop();
		const states = [];
		for (const what of ['#send', '#home', '#pip']) {
			await page.hover(what);
			states.push(await page.evaluate((what) => { const at = document.querySelector(what); return (at.character ?? at.firstElementChild.character).state; }, what));
		}
		await go(200);
		await page.screenshot({ path: join(pictures, `${name}-guide.png`) });
		expect(same(states, ['hover', 'hover', 'nod']), 'the page printed in the guide answers a mouse', states);
		await context.close();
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
	// One picture is laid down, and not one shape on the other: where the blue square lies on the red one, no red shows.
	async fades() {
		const { page, close } = await open({}, 'fades.html');
		// The colour on the red square and on the blue one, each with how much of it is seen.
		await page.evaluate(() => {
			window.colours = (id) => {
				const view = document.getElementById(id), canvas = view.shadowRoot.querySelector('canvas');
				const at = (units) => ['Left', 'Top'].map((side, i) => Math.floor((units * view.offsetWidth / 60 - canvas[`offset${side}`]) * [canvas.width / canvas.offsetWidth, canvas.height / canvas.offsetHeight][i]));
				return [12, 30].map((units) => [...canvas.getContext('2d').getImageData(...at(units), 1, 1).data]);
			};
		});
		// A colour that is hardly seen is kept coarsely, so it may differ by more the less of it there is.
		const near = (a, b) => a.every((c, i) => Math.abs(c[3] - b[i][3]) <= 2 && (!b[i][3] || c.slice(0, 3).every((n, k) => Math.abs(n - b[i][k]) <= 3 + 300 / b[i][3])));
		// The page paints when it can, so it is given a moment to get there.
		const is = async (id, wanted, what) => { let now; for (let i = 0; i < 20 && !(now && near(now, wanted)); i++) { if (i) await wait(50); now = await page.evaluate((id) => colours(id), id); } expect(near(now, wanted), what, [now, wanted]); };
		const [red, blue] = [[255, 0, 0], [0, 0, 255]];
		for (const id of ['a', 'b', 'c']) await is(id, [[...red, 255], [...blue, 255]], `${id} is whole at the beginning`);
		// From the first picture on, for which its canvas has to be made.
		const onTheWay = await page.evaluate(() => new Promise((done) => {
			const all = [], see = () => { all.push(Math.min(...colours('a').map((c) => c[3]))); if (all.length < 30) requestAnimationFrame(see); else done(all); };
			document.getElementById('a').character.setValue('fog', 0.5);
			requestAnimationFrame(see);
		}));
		expect(onTheWay.every((seen) => seen >= 126) && onTheWay.at(-1) <= 130, 'no picture on the way to half of it is empty', onTheWay);
		for (const number of [0.5, 0.25, 0.9]) {
			const seen = Math.round(255 * (1 - number));
			await page.evaluate((n) => { for (const id of ['a', 'b']) document.getElementById(id).character.setValue('fog', n); }, number);
			for (const id of ['a', 'b']) await is(id, [[...red, seen], [...blue, seen]], `at ${number} ${id} is seen as one picture`);
		}
		await is('c', [[...red, 255], [...blue, 255]], 'the one beside them stays whole');
		await page.evaluate(() => { const { character } = document.getElementById('a'); character.setValue('fog', 0.5); character.set('thin', true); });
		await is('a', [[...red, 128], [128, 0, 128, 128]], 'what fades inside lets the red one through by half');
		await page.screenshot({ path: join(pictures, `${name}-fades.png`) });
		await page.evaluate(() => { const { character } = document.getElementById('a'); character.setValue('fog', 0); character.set('thin', false); character.set('gone', true); });
		await is('a', [[0, 0, 0, 0], [0, 0, 0, 0]], 'nothing is left of the one that has gone');
		await page.evaluate(() => document.getElementById('a').character.set('gone', false));
		await is('a', [[...red, 255], [...blue, 255]], 'and it comes back whole');
		await close();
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
