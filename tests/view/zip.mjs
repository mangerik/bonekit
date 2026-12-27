// Uses the example in the file that a person fetches for a web page, as it was unpacked: that nothing is missing in it, that
// Pip moves and answers a click, and what the page says when it was opened from the disk.
//   node zip.mjs <chromium, webkit or firefox> <the repository>     started by tests/web-player.sh
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import * as playwright from 'playwright-core';

const [name, root] = [process.argv[2], resolve(process.argv[3])];
const { serve, wait } = await import(pathToFileURL(join(root, 'tests/browser.mjs')));
const top = join(root, 'target/view/unpacked'), folder = join(top, 'bonekit-web-player');
const pictures = join(root, 'target/view/pictures');
mkdirSync(pictures, { recursive: true });
let failed = 0;
const expect = (ok, what, detail) => {
	console.log(`${ok ? 'ok   ' : 'FAIL '} ${name}: ${what}${ok ? '' : `: ${JSON.stringify(detail)}`}`);
	if (!ok) failed++;
};

const files = readdirSync(folder).sort(), read = (file) => readFileSync(join(folder, file), 'utf8');
expect(readdirSync(top).length === 1 && files.join() === 'LICENSE-APACHE,LICENSE-MIT,NOTICES.txt,README.txt,bonekit.js,bonekit.wasm,index.html,pip.bonekit', 'everything is in one folder, and nothing else', files);
const version = /^version = "(.*)"$/m.exec(readFileSync(join(root, 'Cargo.toml'), 'utf8'))[1];
const first = read('bonekit.js').split('\n', 1)[0];
expect(first === `// Bonekit ${version}`, 'the player names the version of the release', first);
expect(read('README.txt').startsWith(`Bonekit ${version},`) && !read('README.txt').includes('@'), 'so does the README', read('README.txt').split('\n', 1)[0]);

const server = await serve({ '/': folder });
// As in check.mjs.
const card = { linux: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'], darwin: ['--use-angle=metal'] }[process.platform] ?? [];
const browser = await playwright[name].launch({ args: name === 'chromium' ? card : [], headless: !process.env.WINDOW, firefoxUserPrefs: { 'webgl.force-enabled': true } });
const page = await browser.newPage({ viewport: { width: 700, height: 560 } });
const away = [];
page.on('request', (r) => { if (!r.url().startsWith(server.address)) away.push(r.url()); });
page.on('pageerror', (e) => expect(false, 'no script fails', e.message));
await page.goto(server.address);
const state = () => page.evaluate(() => document.querySelector('bonekit-view').character?.state);
const until = async (wanted) => { for (let i = 0; i < 300 && await state() !== wanted; i++) await wait(50); return state(); };
expect(await until('idle') === 'idle', 'Pip is there', await state());
const picture = () => page.locator('bonekit-view').screenshot();
// Nobody has touched him: he breathes and blinks.
const [before] = [await picture(), await wait(700)];
const after = await picture();
expect(before.length > 5000 && !before.equals(after), 'and moves by himself', [before.length, after.length]);
await page.getByRole('button', { name: 'Cheer, Pip!' }).click();
expect(await until('cheer') === 'cheer', 'he answers a click', await state());
await wait(400);
writeFileSync(join(pictures, `zip-${name}.png`), await page.screenshot());
expect(await until('idle') === 'idle', 'and stands again', await state());
expect(!await page.locator('#disk').isVisible(), 'the page says nothing about the disk');
expect(away.length === 0, 'nothing comes from elsewhere', away);

const opened = await browser.newPage();
await opened.goto(pathToFileURL(join(folder, 'index.html')).href);
expect(await opened.locator('#disk').isVisible(), 'opened from the disk, the page says how to serve the folder');
await browser.close();
server.close();
process.exit(failed ? 1 : 0);
