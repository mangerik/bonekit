// faces_web.mjs <folder>: the pictures of Godot in it against the player, in Chrome. See faces_web.sh.
import { writeFileSync } from 'node:fs'; import { join } from 'node:path'; import { chrome, serve } from './browser.mjs';
const root = new URL('..', import.meta.url).pathname, painted = process.argv[2]; let bad = 0, good = 0, ended; const end = new Promise((d) => { ended = d; });
const server = await serve({ '/player/': join(root, 'target/player'), '/painted/': painted, '/characters/': join(root, 'godot/characters'), '/tests/moments.json': join(root, 'tests/moments.json'), '/tests/': join(root, 'tests/player') }, (path, body) => {
	if (path === '/say') { console.log(`${body}`); if (`${body}`.startsWith('FAIL')) bad++; if (`${body}`.startsWith('ok')) good++; }
	if (path.startsWith('/save/')) writeFileSync(join(painted, path.slice(6).replace(/[^\w.-]/g, '')), body); if (path === '/end') ended(); });
const browser = await chrome(['--headless=new', '--window-size=1000,900', ...(process.platform === 'linux' ? ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--no-sandbox'] : [])], (m, p) => { if (m === 'Runtime.exceptionThrown') { bad++; console.log('FAIL ', JSON.stringify(p).slice(0, 500)); } });
await browser.call('Page.navigate', { url: `${server.address}tests/` }); const stuck = setTimeout(() => { bad++; console.log('FAIL  it does not end'); ended(); }, 600000); await end; clearTimeout(stuck); await browser.close(); server.close();
console.log(bad || good < 10 ? `WRONG ${bad} bad, ${good} good` : `ok    ALL OF faces in Godot and the player: ${good}`); process.exit(bad || good < 10 ? 1 : 0);
