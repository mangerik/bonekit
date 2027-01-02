// pip.mjs <address> <channel> <picture>: opens the example of the player as a person does, and clicks Pip.
import { chromium } from 'playwright-core';
import { writeFileSync } from 'node:fs';
const [address, channel, picture] = process.argv.slice(2);
let failed = 0;
const expect = (ok, what, detail) => { console.log(`${ok ? 'ok   ' : 'FAIL '} ${channel}: ${what}${ok ? '' : `: ${JSON.stringify(detail)}`}`); if (!ok) failed++; };
const wait = (ms) => new Promise((done) => setTimeout(done, ms));
const browser = await chromium.launch({ channel, args: ['--enable-unsafe-swiftshader'] });
const page = await browser.newPage({ viewport: { width: 700, height: 560 } });
console.log(channel, browser.version());
page.on('response', (r) => console.log(' ', r.status(), r.url().replace(address, '/'), r.headers()['content-type']));
page.on('console', (m) => console.log('  console:', m.text()));
page.on('pageerror', (e) => expect(false, 'no script fails', e.message));
// At its first start Chrome loses its graphics process within a second, and gives a new one a second later. Written down, so that the log says whether it was so.
await page.addInitScript(() => {
	window.told = []; const get = HTMLCanvasElement.prototype.getContext;
	HTMLCanvasElement.prototype.getContext = function (kind, ...more) { if (kind === 'webgl2') for (const w of ['webglcontextlost', 'webglcontextrestored']) this.addEventListener(w, () => told.push(`${w.slice(12)} after ${Math.round(performance.now())} ms`)); return get.call(this, kind, ...more); };
});
await page.goto(address);
const state = () => page.evaluate(() => document.querySelector('bonekit-view').character?.state);
const until = async (wanted) => { for (let i = 0; i < 400 && await state() !== wanted; i++) await wait(50); return state(); };
expect(await until('idle') === 'idle', 'Pip is there', await state());
const shot = () => page.locator('bonekit-view').screenshot();
await wait(4000); console.log('  WebGL:', (await page.evaluate(() => told.join(', '))) || 'never lost');
const before = await shot(); await wait(900); const after = await shot();
expect(before.length > 5000 && !before.equals(after), 'and moves by himself', [before.length, after.length]);
writeFileSync(picture.replace('.png', '-before.png'), await page.screenshot());
await page.getByRole('button', { name: 'Cheer, Pip!' }).click();
expect(await until('cheer') === 'cheer', 'he answers a click', await state());
await wait(400);
writeFileSync(picture, await page.screenshot());
expect(await until('idle') === 'idle', 'and stands again', await state());
expect(!await page.locator('#disk').isVisible(), 'the page says nothing about the disk');
await browser.close();
process.exit(failed ? 1 : 0);
