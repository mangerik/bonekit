// Makes the icons of the editor again from the logo on a black square: site/logo-square.svg, and site/icon.svg, where it
// fills more of the square and so holds at small sizes. Needs Node 22 or newer and Chrome.
//   node tools/logo.mjs
//   editor/icon/icon.png     512 x 512, for macOS, which wants a square with room around it; tools/pack-editor.sh packs it
//   editor/icon/window.png   256 x 256, for the window on Windows and Linux, where the square fills the picture
//   editor/icon/icon.ico     the same picture, for the program file on Windows
//   editor/linux/share/icons/  the same again, in every size that a desktop on Linux asks for
// site/logo.svg is the logo alone, in white, for a dark ground.
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { chrome } from '../tests/browser.mjs';

const root = join(import.meta.dirname, '..');
const { call, read, close } = await chrome(['--headless=new']);

// `room` is what stays free on each side.
async function paint(name, size, room) {
	const svg = readFileSync(join(root, 'site', name), 'utf8');
	await call('Emulation.setDeviceMetricsOverride', { width: size, height: size, deviceScaleFactor: 1, mobile: false });
	await call('Emulation.setDefaultBackgroundColorOverride', { color: { r: 0, g: 0, b: 0, a: 0 } });
	await read(`document.body.style.margin = 0, document.body.innerHTML = ${JSON.stringify(svg)},
		document.querySelector('svg').style.cssText = 'position: absolute; left: ${room}px; top: ${room}px; width: ${size - 2 * room}px',
		new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))`);
	return Buffer.from((await call('Page.captureScreenshot', { format: 'png' })).data, 'base64');
}

const write = (name, bytes) => { writeFileSync(join(root, 'editor/icon', name), bytes); console.log(`editor/icon/${name}: ${bytes.length} bytes`); };
write('icon.png', await paint('logo-square.svg', 512, 50));
const full = await paint('icon.svg', 256, 0);
write('window.png', full);
// One picture, 256 x 256 (written as 0), 32 bits, which begins after these 22 bytes.
const head = Buffer.alloc(22);
head.writeUInt16LE(1, 2);
head.writeUInt16LE(1, 4);
head.writeUInt16LE(1, 10);
head.writeUInt16LE(32, 12);
head.writeUInt32LE(full.length, 14);
head.writeUInt32LE(22, 18);
write('icon.ico', Buffer.concat([head, full]));
// Each size painted for itself, because a small one that is scaled down from a large one is blurred.
for (const size of [16, 22, 24, 32, 48, 64, 128, 256, 512, 'scalable']) {
	const vector = size === 'scalable';
	const folder = join(root, 'editor/linux/share/icons/hicolor', vector ? size : `${size}x${size}`, 'apps');
	mkdirSync(folder, { recursive: true });
	if (vector) copyFileSync(join(root, 'site/icon.svg'), join(folder, 'bonekit-editor.svg'));
	else writeFileSync(join(folder, 'bonekit-editor.png'), await paint('icon.svg', size, 0));
}
await close();
