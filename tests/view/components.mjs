// Uses every finished component of components/ as a person does, all of them in one form, each by the line of its use.html:
// with the mouse, a finger and only the keyboard. The form is sent and reset.
//   node components.mjs <chromium, webkit or firefox> <the repository>     started by tests/view.sh
import { mkdirSync, readdirSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { gzipSync } from 'node:zlib';
import * as playwright from 'playwright-core';

const [name, root] = [process.argv[2], resolve(process.argv[3])];
const { serve, wait } = await import(join(root, 'tests/browser.mjs'));
const from = join(root, 'components'), pictures = join(root, 'target/view/pictures');
mkdirSync(pictures, { recursive: true });
let failed = 0;
const expect = (ok, what, detail) => {
	console.log(`${ok ? 'ok   ' : 'FAIL '} ${name}: ${what}${ok ? '' : `: ${JSON.stringify(detail)}`}`);
	if (!ok) failed++;
};
const same = (a, b, what) => expect(JSON.stringify(a) === JSON.stringify(b), what, [a, b]);

const names = readdirSync(from, { withFileTypes: true }).filter((f) => f.isDirectory()).map((f) => f.name);
const heavy = names.map((one) => [one, gzipSync(readFileSync(join(from, one, `${one}.bonekit`)), { level: 9 }).length]).filter(([, size]) => size > 15000);
same(heavy, [], 'every file has at most 15 KB with gzip');
const lines = names.map((one) => `<p id="_${one}">${readFileSync(join(from, one, 'use.html'), 'utf8').replace('src="', `src="${one}/`)}</p>`);
const text = `<!DOCTYPE html><html lang="en"><meta charset="utf-8"><title>Components</title><link rel="stylesheet" href="drawn.css">
<script type="module" src="/player/bonekit.js"></script><style>form { columns: 2; font: 16px sans-serif; } p { margin: 0 0 14px; break-inside: avoid; }</style>
<form onsubmit="event.preventDefault(); sent = [...new FormData(this)].join(' ')">${lines.join('\n')}<button type="reset">Reset</button></form>`;

const server = await serve({ '/components/': from, '/player/': join(root, 'target/player') });
const card = { linux: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'], darwin: ['--use-angle=metal'] }[process.platform] ?? [];
const browser = await playwright[name].launch({ args: name === 'chromium' ? card : [], headless: !process.env.WINDOW, firefoxUserPrefs: { 'webgl.force-enabled': true } });

async function open(options = {}, before) {
	const context = await browser.newContext({ viewport: { width: 900, height: 1000 }, ...options });
	const page = await context.newPage();
	page.setDefaultTimeout(8000);
	page.on('pageerror', (e) => expect(false, 'no script fails', e.message));
	await page.route('**/components/all.html', (r) => r.fulfill({ contentType: 'text/html', body: text }));
	await before?.(page);
	await page.goto(`${server.address}components/all.html`);
	if (!before) await page.waitForFunction(() => [...document.querySelectorAll('bonekit-view')].every((v) => v.character && v.shadowRoot.querySelector('canvas').width));
	await page.evaluate(() => {
		window.view = (one) => document.querySelector(`#_${one} bonekit-view`);
		window.real = (one) => document.querySelector(`#_${one} :is(input, progress, button)`);
	});
	return { page, close: () => context.close() };
}
const middle = async (page, one) => { const b = await page.locator(`#_${one} bonekit-view`).boundingBox(); return [b.x + b.width / 2, b.y + b.height / 2, b]; };
const switches = ['checkbox', 'heart', 'night', 'star', 'switch'];
const buttons = ['bell', 'bin', 'button', 'copy', 'download', 'menu', 'play', 'refresh', 'search', 'send'];
// A picture of what an element shows now, to see whether it changed.
const look = (page, one) => page.evaluate((one) => view(one).shadowRoot.querySelector('canvas').toDataURL(), one);
// The eyes look at the pointer, so two pictures are never quite the same. How many of a thousand points of two such pictures differ so much that somebody sees it.
const apart = (page, a, b) => page.evaluate(async (both) => {
	const [p, q] = await Promise.all(both.map(async (src) => {
		const image = new Image();
		image.src = src;
		await image.decode();
		const paper = new OffscreenCanvas(image.width, image.height).getContext('2d');
		paper.drawImage(image, 0, 0);
		return paper.getImageData(0, 0, image.width, image.height).data;
	}));
	let n = 0;
	for (let i = 0; i < p.length; i += 4) if ([0, 1, 2, 3].some((k) => Math.abs(p[i + k] - q[i + k]) > 48)) n++;
	return 4000 * n / p.length;
}, [a, b]);
const checked = (page) => page.evaluate((all) => all.map((one) => real(one).checked), switches);

const checks = {
	async mouse() {
		const { page, close } = await open();
		await page.screenshot({ path: join(pictures, `${name}-components.png`) });
		const small = await page.evaluate((names) => names.map((one) => [one, real(one).closest('.drawn').getBoundingClientRect()]).filter(([, b]) => b.width < 44 || b.height < 44), names);
		same(small, [], 'every one has at least 44 px for a finger');
		// Somebody stands behind the button and looks over it.
		const beside = await page.evaluate((names) => names.filter((one) => {
			const [a, b] = [view(one), real(one)].map((e) => e.getBoundingClientRect());
			return a.x < b.x - 1 || a.y < b.y - 1 || a.right > b.right + 1 || a.bottom > b.bottom + 1;
		}), names.filter((one) => one !== 'button'));
		same(beside, [], 'the real control covers its drawing');
		const off = {};
		for (const one of switches) {
			off[one] = await look(page, one);
			await page.mouse.click(...(await middle(page, one)).slice(0, 2));
		}
		await page.mouse.move(2, 2);
		await wait(1600);
		same(await checked(page), switches.map(() => true), 'a click on the drawing switches it on');
		for (const one of switches) { const n = await apart(page, await look(page, one), off[one]); expect(n > 80, `${one} shows that it is on`, n); }
		await page.screenshot({ path: join(pictures, `${name}-components-on.png`) });
		for (const one of ['slider']) {
			const [, y, b] = await middle(page, one);
			// The drawn thumb goes from 26 to 294 of 320.
			const at = (n) => b.x + b.width * (26 + 268 * n) / 320;
			await page.mouse.move(at(0.4), y);
			await page.mouse.down();
			await page.mouse.move(at(0.6), y, { steps: 4 });
			const [half, down] = await page.evaluate((one) => [+real(one).value, real(one).matches(':active')], one);
			await page.mouse.move(at(1), y, { steps: 4 });
			await page.mouse.up();
			const value = await page.evaluate((one) => [+real(one).value, view(one).getValue('position')], one);
			expect(Math.abs(half - 60) <= 1 && down && value[0] === 100 && value[1] === 1, `${one} goes with the mouse that drags it`, [half, down, value]);
		}
		for (const one of buttons) {
			const before = await look(page, one);
			await page.mouse.click(...(await middle(page, one)).slice(0, 2));
			await wait(250);
			expect(await look(page, one) !== before, `${one} answers a click`);
		}
		same(await page.evaluate(() => [real('menu').getAttribute('aria-expanded'), real('play').getAttribute('aria-pressed')]), ['true', 'true'], 'the menu says that it is open, and play that it plays');
		same(await page.evaluate(() => window.sent), 'agree,on like,on night,on amount,100 star,on switch,on', 'send sends the form with what was chosen');
		await page.click('[type=reset]');
		await page.mouse.move(2, 2);
		await wait(1600);
		same(await checked(page), switches.map(() => false), 'the form is reset');
		same(await page.evaluate(() => [real('slider').value, Math.round(100 * view('slider').getValue('position'))]), ['40', 40], 'and so is a slider with its drawing');
		for (const one of switches) { const n = await apart(page, await look(page, one), off[one]); expect(n < 40, `${one} shows that it is off again`, n); }
		await close();
	},

	async keyboard() {
		const { page, close } = await open();
		const seen = [];
		// Safari goes to a button only with Option and the tab key.
		const tab = name === 'webkit' ? 'Alt+Tab' : 'Tab';
		const order = names.filter((one) => !['dots', 'loader', 'progress'].includes(one));
		for (const one of order) {
			await page.keyboard.press(tab);
			seen.push(await page.evaluate(() => {
				const at = document.activeElement, box = at.localName === 'button' ? at : at.parentNode.querySelector('bonekit-view');
				const style = getComputedStyle(box);
				return at.closest('p')?.id.slice(1) + (style.outlineStyle === 'solid' && parseFloat(style.outlineWidth) >= 3 ? '' : ' without a ring');
			}));
			if (switches.includes(one) || one === 'bell') await page.keyboard.press('Space');
			if (one === 'menu') await page.keyboard.press('Enter');
			if (one === 'slider') for (const key of ['ArrowRight', 'ArrowRight']) await page.keyboard.press(key);
		}
		same(seen, order, 'the tab key goes to each, and a ring is around it');
		same(await checked(page), switches.map(() => true), 'the space key switches it');
		same(await page.evaluate(() => [real('slider').value, real('menu').getAttribute('aria-expanded')]), ['42', 'true'], 'arrows move a slider, Enter opens the menu');
		await close();
	},

	async finger() {
		if (name === 'firefox') return console.log('--    firefox: a finger cannot be made here');
		const { page, close } = await open({ hasTouch: true, viewport: { width: 390, height: 844 } });
		await page.evaluate(() => { document.forms[0].style.columns = 1; });
		for (const one of switches) await page.locator(`#_${one} bonekit-view`).tap({ force: true });
		same(await checked(page), switches.map(() => true), 'a finger switches it');
		await page.locator('#_menu bonekit-view').tap({ force: true });
		same(await page.evaluate(() => real('menu').getAttribute('aria-expanded')), 'true', 'a finger opens the menu');
		if (name === 'chromium') {
			await page.locator('#_slider').scrollIntoViewIfNeeded();
			const [, y, b] = await middle(page, 'slider'), touch = await page.context().newCDPSession(page);
			const send = (type, n) => touch.send('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x: b.x + b.width * (26 + 268 * n) / 320, y }] });
			await send('touchStart', 0.4);
			for (const n of [0.5, 0.6, 0.7, 0.8]) await send('touchMove', n);
			await send('touchEnd');
			const value = await page.evaluate(() => +real('slider').value);
			expect(Math.abs(value - 80) <= 1, 'a finger drags a slider', value);
		}
		await close();
	},

	async disabled() {
		const { page, close } = await open();
		await page.evaluate(() => { for (const it of document.querySelectorAll('.drawn')) (it.control ?? it).setAttribute('disabled', ''); });
		for (const one of [...switches, 'menu']) await page.mouse.click(...(await middle(page, one)).slice(0, 2));
		same(await checked(page), switches.map(() => false), 'what is disabled stays as it is');
		same(await page.evaluate(() => real('menu').getAttribute('aria-expanded')), 'false', 'a disabled button too');
		const faint = await page.evaluate(() => ['switch', 'slider', 'button'].map((one) => getComputedStyle(real(one).closest('.drawn')).opacity));
		same(faint, ['0.45', '0.45', '0.45'], 'and is faint');
		await page.screenshot({ path: join(pictures, `${name}-components-disabled.png`) });
		await close();
	},

	async calm() {
		const { page, close } = await open({ reducedMotion: 'reduce' });
		await wait(300);
		const before = await Promise.all(['loader', 'dots'].map((one) => look(page, one)));
		await wait(500);
		same(await Promise.all(['loader', 'dots'].map((one) => look(page, one))), before, 'with reduced motion a loader stands still');
		await page.mouse.click(...(await middle(page, 'switch')).slice(0, 2));
		await page.mouse.move(2, 2);
		await wait(150);
		const now = await look(page, 'switch');
		await wait(700);
		expect(await look(page, 'switch') === now, 'and a switch is there at once');
		await close();
	},

	// The roles, names and states that a screen reader is told. In Chrome out of the browser itself.
	async told() {
		const { page, close } = await open();
		await page.click('#_switch input');
		const wanted = {
			bell: 'button Notifications', bin: 'button Delete', button: 'button Order again', checkbox: 'checkbox I agree false', copy: 'button Copy', dots: 'progressbar Loading',
			download: 'button Download', heart: 'checkbox Like false', loader: 'progressbar Loading', menu: 'button Menu', night: 'switch Dark page false', play: 'button Play',
			progress: 'progressbar Uploading 0', refresh: 'button Refresh', search: 'button Search', send: 'button Send', slider: 'slider Amount 40', star: 'checkbox Favourite false',
			switch: 'switch Show tips true',
		};
		if (name === 'chromium') {
			const tree = await page.context().newCDPSession(page);
			const { nodes } = await tree.send('Accessibility.getFullAXTree');
			const said = nodes.filter((n) => !n.ignored && /^(button|switch|slider|checkbox|progressbar|ProgressIndicator|image|img|canvas)$/i.test(n.role?.value) && n.name?.value !== 'Reset').map((n) => {
				const state = n.properties?.find((p) => p.name === 'checked')?.value.value ?? n.value?.value ?? '';
				return `${n.role.value.replace('ProgressIndicator', 'progressbar')} ${n.name?.value} ${state}`.trim();
			});
			same(said.sort(), names.map((one) => wanted[one]).sort(), 'the tree of the browser has each once, with its name and state');
		} else {
			for (const [one, all] of Object.entries(wanted)) {
				const [role, ...words] = all.replace(/ (true|false|\d+)$/, '').split(' ');
				const found = await page.locator(`#_${one}`).getByRole(role, { name: words.join(' '), exact: true }).count();
				if (found !== 1) expect(false, `${one} is a ${role} called ${words.join(' ')}`, found);
			}
			expect(true, 'each has its role and its name');
		}
		await close();
	},

	// Whatever is missing, there is a control to be seen.
	async without() {
		const blind = (page) => page.addInitScript(() => { const get = HTMLCanvasElement.prototype.getContext; HTMLCanvasElement.prototype.getContext = function (kind, ...more) { return kind === 'webgl2' ? null : get.call(this, kind, ...more); }; });
		const lost = (page) => page.addInitScript(() => { const get = HTMLCanvasElement.prototype.getContext; HTMLCanvasElement.prototype.getContext = function (kind, ...more) { const made = get.call(this, kind, ...more); if (kind === 'webgl2') made?.getExtension('WEBGL_lose_context').loseContext(); return made; }; });
		for (const [what, before] of Object.entries({ 'no player': (page) => page.route('**/bonekit.js', (r) => r.abort()), 'no file': (page) => page.route('**/*.bonekit', (r) => r.fulfill({ status: 404 })), 'no WebGL': blind, 'WebGL lost from the start': lost })) {
			const { page, close } = await open({}, before);
			await wait(700);
			// It could come back, so the player waits for a moment.
			if (before === lost) await page.waitForFunction(() => !document.querySelector('.drawn > bonekit-view'), null, { timeout: 15000 }).catch(() => {});
			await page.locator('#_switch input').click();
			const seen = await page.evaluate((all) => all.map((one) => getComputedStyle(real(one)).opacity), [...switches, 'slider', 'progress', 'loader']);
			expect(seen.every((n) => n === '1') && await page.evaluate(() => real('switch').checked), `with ${what} the real control is seen and works`, seen);
			// By its thumb, which is where the value is: Safari shows none without a size.
			const b = await page.locator('#_slider input').boundingBox();
			await page.locator('#_slider').screenshot({ path: join(pictures, `${name}-components-${what.replaceAll(' ', '-')}.png`) });
			await page.mouse.move(b.x + b.width * 0.41, b.y + b.height / 2);
			await page.mouse.down();
			await page.mouse.move(b.x + b.width * 0.8, b.y + b.height / 2, { steps: 4 });
			await page.mouse.up();
			const value = await page.evaluate(() => +real('slider').value);
			// Not quite 80, because half a thumb is left over at each end, and each browser has its own.
			expect(Math.abs(value - 80) <= 10, `with ${what} the real slider is dragged`, value);
			await close();
		}
	},

	async contrast() {
		const { page, close } = await open({ forcedColors: 'active', colorScheme: 'dark' });
		await page.focus('#_switch input');
		await page.keyboard.press('Space');
		const seen = await page.evaluate(() => [matchMedia('(forced-colors: active)').matches, getComputedStyle(view('switch')).outlineStyle, getComputedStyle(real('button'), '::before').borderTopStyle]);
		if (seen[0]) same(seen.slice(1), ['solid', 'solid'], 'with the forced colours of the system the ring and the border are there');
		await page.screenshot({ path: join(pictures, `${name}-components-forced.png`) });
		await close();
	},
};

const queue = Object.entries(checks);
await Promise.all(Array.from({ length: process.platform === 'linux' ? 1 : 3 }, async () => {
	while (queue.length) {
		const [what, check] = queue.shift();
		try { await check(); } catch (error) { expect(false, `${what} runs to its end`, error.message); }
	}
}));
await browser.close();
server.close();
console.log(failed ? `COMPONENTS FAILED in ${name}: ${failed}` : `COMPONENTS OK in ${name}`);
process.exit(failed ? 1 : 0);
