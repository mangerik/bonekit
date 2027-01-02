// page.mjs <address> <picture> <folder with playwright-core> [<channel or engine>...]: the page that the editor wrote, in a browser: the switch
// is drawn, a click and the space key switch it, and the real control says so.
import { createRequire } from 'node:module';
import { writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
const [address, picture, modules, ...browsers] = process.argv.slice(2);
const playwright = createRequire(join(resolve(modules), 'x.js'))('playwright-core');
let failed = 0; const wait = (ms) => new Promise((done) => setTimeout(done, ms));
for (const name of browsers) {
	const expect = (ok, what, detail) => { console.log(`${ok ? 'ok   ' : 'FAIL '} ${name}: ${what}${ok ? '' : `: ${JSON.stringify(detail)}`}`); if (!ok) failed++; };
	const engine = playwright[name], args = ['--enable-unsafe-swiftshader'];
	const browser = await (engine ? engine.launch({ args: name === 'chromium' ? args : [], firefoxUserPrefs: { 'webgl.force-enabled': true } }) : playwright.chromium.launch({ channel: name, args }));
	console.log(name, browser.version());
	const page = await browser.newPage({ viewport: { width: 640, height: 420 }, deviceScaleFactor: 2 });
	page.on('response', (r) => { console.log(' ', r.status(), r.url().replace(address, '/'), r.headers()['content-type']); if (r.status() !== 200 && !r.url().endsWith('favicon.ico')) expect(false, 'every file is there', r.url()); });
	page.on('pageerror', (e) => expect(false, 'no script fails', e.message));
	await page.goto(address);
	await page.waitForFunction(() => document.querySelector('bonekit-view')?.character, null, { timeout: 20000 });
	// Chrome on a machine without a graphics card may lose WebGL once at its first start.
	await wait(4000); await page.mouse.move(2, 2);
	const box = page.locator('input[type="checkbox"]'), drawn = page.locator('.drawn'), look = () => drawn.screenshot();
	const shot = async (when) => writeFileSync(`${picture}-${name}-${when}.png`, await page.screenshot());
	const off = await look(); await shot('off');
	expect(!await box.isChecked(), 'the switch is off');
	// The real control lies unseen over the drawing, so the mouse goes to the place and not to an element.
	const at = await drawn.locator('bonekit-view').boundingBox(); await page.mouse.click(at.x + at.width / 2, at.y + at.height / 2); await page.mouse.move(2, 2); await wait(1800);
	expect(await box.isChecked(), 'a click on the drawing switches it on');
	expect(!(await look()).equals(off), 'and the drawing shows it'); await shot('on');
	if (process.env.COLOUR) {
		const many = await page.evaluate(async ([png, colour]) => {
			const p = new Image(); p.src = `data:image/png;base64,${png}`; await p.decode();
			const c = document.createElement('canvas'); [c.width, c.height] = [p.width, p.height]; const g = c.getContext('2d'); g.drawImage(p, 0, 0);
			const d = g.getImageData(0, 0, p.width, p.height).data, w = [1, 3, 5].map((i) => parseInt(colour.slice(i, i + 2), 16)); let n = 0;
			for (let i = 0; i < d.length; i += 4) if (w.every((v, k) => Math.abs(v - d[i + k]) < 6)) n++;
			return n;
		}, [(await look()).toString('base64'), process.env.COLOUR]);
		console.log(`  ${many} points of the drawing are ${process.env.COLOUR}`); expect(many > 500, 'the colour that was chosen in the editor is in the page', many);
	}
	await box.focus(); await page.keyboard.press('Space'); await wait(300);
	expect(!await box.isChecked(), 'the space key switches it off');
	expect(!await page.locator('#disk').isVisible(), 'the page says nothing about the disk');
	await browser.close();
}
process.exit(failed ? 1 : 0);
