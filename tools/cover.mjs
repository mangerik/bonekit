// Makes the cover pictures again from the built demo page: its landscape and its characters, drawn by the player for web
// pages, with the sign and the letter of the page. Needs Node 22 or newer and Chrome.
//   tools/build-page.sh && node tools/cover.mjs
//   docs/cover.webp              2000 x 834, at the top of the READMEs
//   .github/social-preview.png   1280 x 640, for Settings > General > Social preview, where somebody has to upload it
import { existsSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { chrome, serve } from '../tests/browser.mjs';

const root = join(import.meta.dirname, '..');
const page = join(root, 'target/page');
// `world` is how many px of the world lie side by side, and `apart` stretches the places of the characters. GitHub may
// cut 40 px from every edge of the social preview.
const PICTURES = [
	{ file: 'docs/cover.webp', format: 'webp', quality: 88, width: 1000, height: 417, pixels: 2, world: 2760, apart: 1.16, sign: 76, edge: 36 },
	{ file: '.github/social-preview.png', format: 'png', width: 1280, height: 640, pixels: 1, world: 2370, apart: 1, sign: 100, edge: 56 },
];
const LINE = 'Vector characters for Godot 4 and the web';

// Runs in the page. Every character gets its orders anew, tick by tick, so the picture is the same each time.
async function draw({ width, height, world, apart, sign, edge }, line) {
	const { stage, backdrop } = await import(new URL('page.js', location));
	await document.fonts.load('600 1em "IBM Plex Sans Var"');
	stage.paused = true;
	[stage.ontick, stage.onframe, stage.reducedMotion] = [null, null, false];
	for (const who of [...stage.cast]) stage.remove(who);

	const style = new CSSStyleSheet();
	style.replaceSync(`
		body > :not(#stage), .panels, .view::before { display: none !important; }
		.view { position: fixed; inset: 0; min-height: 0; }
		.title { position: absolute; z-index: 1; left: ${edge}px; top: ${edge}px; display: grid; grid-template-columns: ${sign}px auto; align-items: center; column-gap: ${0.24 * sign}px; color: #17181b; white-space: nowrap; }
		.playing .view .title img { display: block; position: static; width: ${sign}px; height: ${sign}px; }
		.title b { font-size: ${0.96 * sign}px; font-weight: 600; line-height: 1; letter-spacing: -.02em; }
		.title p { grid-column: 1 / -1; max-width: none; margin-top: ${0.12 * sign}px; font-size: ${0.265 * sign}px; font-weight: 600; line-height: 1.2; }`);
	document.adoptedStyleSheets = [style];
	document.querySelector('.title')?.remove();
	const title = document.createElement('div');
	title.className = 'title';
	const icon = Object.assign(new Image(), { src: 'logo-square.svg' });
	await icon.decode();
	title.append(icon, Object.assign(document.createElement('b'), { textContent: 'Bonekit' }), Object.assign(document.createElement('p'), { textContent: line }));
	document.querySelector('.view').append(title);
	// The canvas gets its new size before the next picture, and the landscape is as sharp as the canvas is large.
	const settle = async () => { for (let i = 0; i < 3; i++) await new Promise(requestAnimationFrame); };
	await settle();
	await backdrop(true);

	// From back to front: who, where it is at the end, which way it looks, how many ticks it plays, its orders, and
	// how high the floor lies from which it jumps.
	const run = (from, then) => (who, tick) => { if (tick < from) who.move(1, true); then?.(who, tick - from); };
	const own = (who, tick) => { if (tick === 2) who.play(who.ownClips[0]); };
	const leap = (wait) => run(40, (who, tick) => { if (tick === 0) who.jump(); if (tick === wait) who.attack(); });
	const scene = [
		['gupala', 840, -1, 11, (who, tick) => { if (tick === 2) who.attack(); }],
		['raka', -150, 1, 20, own],
		['oren', -535, 1, 48, leap(10)],
		['naga', -840, 1, 24, own],
		['jalak', 570, 1, 74, (who, tick) => { who.move(1, true); if (tick === 40) who.jump(); }, 230],
		['kirana', 150, 1, 62, leap(12)],
	];
	for (const [id, x, facing, ticks, order, high = 0] of scene) {
		// Once to see how far it gets, and once so that it ends where it should, with its dust behind it.
		let start = 0;
		for (const last of [false, true]) {
			const who = await stage.add(new URL(`characters/${id}.bonekit`, location), { x: start, y: -high, facing, seed: 7 });
			// Raka is built small for a portrait game.
			who.size = Math.max(who.size, 0.8);
			for (let tick = 0; tick < ticks; tick++) {
				// Its shadow falls on the ground of all the others.
				stage.floor = tick < ticks - 1 ? -high : 0;
				order(who, tick);
				who.tick(stage.world);
			}
			if (last) break;
			start = x * apart - who.x;
			stage.remove(who);
		}
	}
	// Moves the sky, so that the sun stands free between Raka and Kirana. The second part of the sky is the one in the middle.
	const sky = stage.back.filter((part) => !part.depth);
	const [right, up] = [-1625 - sky[1].x, -1215 - sky[1].y];
	for (const part of sky) [part.x, part.y] = [part.x + right, part.y + up];
	const zoom = width / world;
	stage.view = { x: 0, y: 96 - height / zoom / 2, zoom };
	await settle();
	stage.paint();
}

if (!existsSync(page)) { console.log('COVER FAILED: run tools/build-page.sh first'); process.exit(1); }
const server = await serve({ '/': page });
let failed = false;
const { call, read, close } = await chrome(['--headless=new'], (method, params) => {
	if (method !== 'Runtime.exceptionThrown') return;
	console.log('COVER FAILED:', params.exceptionDetails.exception?.description ?? params.exceptionDetails.text);
	failed = true;
});
const size = ({ width, height, pixels }) => call('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: pixels, mobile: false });
await size(PICTURES[0]);
await call('Page.navigate', { url: server.address });
const ready = await read(`new Promise((done) => {
	const look = async () => { document.querySelector('.playing') && (await import(new URL('page.js', location))).cast.size === 6 ? done(true) : setTimeout(look, 50); };
	look();
	setTimeout(done, 60000, false);
})`);
if (!ready) { console.log('COVER FAILED: the page does not play'); failed = true; }
for (const picture of failed ? [] : PICTURES) {
	await size(picture);
	if (await read(`(${draw})(${JSON.stringify(picture)}, ${JSON.stringify(LINE)}).then(() => true)`) !== true) { failed = true; break; }
	const { data } = await call('Page.captureScreenshot', { format: picture.format, quality: picture.quality });
	const bytes = Buffer.from(data, 'base64');
	writeFileSync(join(root, picture.file), bytes);
	console.log(`${picture.file}: ${picture.width * picture.pixels} x ${picture.height * picture.pixels}, ${Math.round(bytes.length / 1000)} KB`);
}
await close();
server.close();
process.exit(failed ? 1 : 0);
