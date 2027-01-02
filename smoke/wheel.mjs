// wheel.mjs <root of the code> <first> <more>: from the turn of the wheel to the first move of the page in Firefox, with the player of alpha.23, that of alpha.24, and none. Each start is a browser of its own, as each group of check.mjs is.
import { createRequire } from 'node:module'; import { mkdirSync, writeFileSync } from 'node:fs'; import { join, resolve } from 'node:path';
const root = resolve(process.argv[2]), first = process.argv[3], more = +process.argv[4]; const playwright = createRequire(join(root, 'target/view/x.js'))('playwright-core'); const { serve, wait } = await import(join(root, 'tests/browser.mjs'));
const none = join(root, '../none'); mkdirSync(none, { recursive: true }); writeFileSync(join(none, 'bonekit.js'), '// no player\n');
const folder = { p20: join(root, '../p20/bonekit-web-player'), p21: join(root, '../p21/bonekit-web-player'), none };
const middle = async (page, what) => { const b = await page.locator(what).boundingBox(); return [b.x + b.width / 2, b.y + b.height / 2]; };
async function one(kind, n) {
	const server = await serve({ '/tests/': join(root, 'tests/view'), '/player/': folder[kind], '/made/': join(root, 'target/view/made') }); const t0 = Date.now();
	const browser = await playwright.firefox.launch({ headless: !process.env.WINDOW, firefoxUserPrefs: { 'webgl.force-enabled': true } }); const up = Date.now() - t0;
	const page = await (await browser.newContext({ viewport: { width: 900, height: 700 } })).newPage();
	await page.addInitScript(() => { window.told = {}; const t = () => performance.timeOrigin + performance.now(); window.late = 0; let last = t(); const beat = () => { const now = t(); if (told.armed && now - last > late) late = now - last; last = now; setTimeout(beat, 5); }; beat();
		addEventListener('wheel', () => { told.wheel ??= t(); }, { capture: true, passive: true });
		window.arm = () => { told = { armed: t(), from: scrollY }; late = 0; const look = () => { if (told.moved === undefined && scrollY !== told.from) told.moved = t(); if (scrollY > 100) { told.enough = t(); return; } setTimeout(look, 2); }; look(); }; });
	await page.goto(`${server.address}tests/index.html`);
	if (kind !== 'none') await page.waitForFunction(() => [...document.querySelectorAll('bonekit-view')].every((v) => v.character && v.shadowRoot.querySelector('canvas').width)); else await wait(800);
	// What the group does before the wheel, in short.
	for (let i = 0; i < 4; i++) { await page.mouse.move(...await middle(page, '#send')); await wait(200); await page.mouse.down(); await page.mouse.up(); await wait(200); await page.mouse.move(5, 5); await wait(200); }
	await page.screenshot(); await page.click('#link'); await page.mouse.move(...await middle(page, '#send'));
	await page.evaluate(() => arm()); const call = Date.now(); await page.mouse.wheel(0, 400); const back = Date.now(); await wait(400); const verdict = await page.evaluate(() => scrollY > 100), looked = Date.now();
	await wait(3000); const r = await page.evaluate(() => ({ ...told, late, end: scrollY, height: document.documentElement.scrollHeight })); await browser.close(); server.close();
	const ms = (v) => v === undefined ? 'never' : Math.round(v - call); console.log(`WHEEL ${n === 0 ? 'first' : 'later'} ${kind}: check would say ${verdict ? 'good' : 'BAD'}; browser up after ${up} ms; the call came back after ${back - call}, the page heard the wheel after ${ms(r.wheel)}, moved after ${ms(r.moved)}, was past 100 px after ${ms(r.enough)}, was looked at after ${looked - call}; longest pause of the page ${Math.round(r.late)}; from ${r.from} to ${r.end} of ${r.height}`);
}
const rest = []; while (rest.length < more) rest.push(...['p20', 'p21', 'none'].sort(() => Math.random() - .5));
let n = 0; for (const kind of [first, ...rest]) { try { await one(kind, n); } catch (e) { console.log(`WHEEL ${n === 0 ? 'first' : 'later'} ${kind}: ERROR ${String(e.message).split('\n')[0]}`); } n++; } process.exit(0);
