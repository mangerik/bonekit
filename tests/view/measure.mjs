// Measures 40 <bonekit-view> in 40 buttons on one page, then 10 mascots, then 40 that follow a pointer that moves, and then 40 that follow the page as it scrolls: the time between frames and the JavaScript in each, for 300 frames.
//   tests/view.sh && (cd target/view && node measure.mjs [chromium, webkit or firefox] [../..])
// Leave the computer alone while it runs. No window opens, so the time of the graphics card is not in it.
import { join, resolve } from 'node:path';
import * as playwright from 'playwright-core';

const [name, root] = [process.argv[2] ?? 'chromium', resolve(process.argv[3] ?? '../..')];
const { serve } = await import(join(root, 'tests/browser.mjs'));
const server = await serve({ '/tests/': join(root, 'tests/view'), '/player/': join(root, 'target/player'), '/made/': join(root, 'target/view/made') });
const browser = await playwright[name].launch({ args: name === 'chromium' && process.platform === 'darwin' ? ['--use-angle=metal'] : [] });
const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 });
await page.addInitScript(() => {
	const raf = requestAnimationFrame.bind(window);
	window.seen = [];
	window.requestAnimationFrame = (step) => raf((now) => {
		const begin = performance.now();
		step(now);
		seen.push([now, performance.now() - begin]);
	});
});
for (const [what, file, style] of [['40 buttons of 40 x 40', 'send', 'width: 40px; height: 40px'], ['10 mascots 200 high', 'pip', 'height: 200px'], ['40 that follow a pointer', 'eye', 'width: 40px; height: 40px'], ['40 that follow the scrolling', 'dial', 'width: 40px; height: 40px']]) {
	await page.goto(`${server.address}tests/index.html`);
	const [gaps, work] = await page.evaluate(async ([file, style]) => {
		document.body.replaceChildren();
		for (let i = 0; i < (file === 'pip' ? 10 : 40); i++) {
			const [button, view] = [document.createElement('button'), document.createElement('bonekit-view')];
			view.setAttribute('src', `/made/${file}.bonekit`);
			view.style.cssText = style;
			button.append(view);
			document.body.append(button);
		}
		const views = [...document.querySelectorAll('bonekit-view')];
		while (!views.every((v) => v.character)) await new Promise((done) => setTimeout(done, 20));
		await new Promise((done) => setTimeout(done, 1000));
		// As often as a fast mouse says where it is.
		let turn = 0;
		const mouse = file === 'eye' && setInterval(() => { turn += 0.05; dispatchEvent(new PointerEvent('pointermove', { clientX: 640 + 600 * Math.cos(turn), clientY: 400 + 390 * Math.sin(turn), pointerType: 'mouse' })); }, 4);
		// All of them stay in view while the page goes up and down.
		if (file === 'dial') document.body.style.padding = '900px 0';
		const wheel = file === 'dial' && setInterval(() => { turn += 0.01; scrollTo(0, 500 + 250 * Math.sin(turn)); }, 4);
		seen.length = 0;
		while (seen.length < 301) {
			if (!mouse && !wheel) views.forEach((v) => v.play(file === 'send' ? 'hover' : 'wave'));
			// Before the clip ends. A still one asks for no frame, and the pause would count as a late one.
			await new Promise((done) => setTimeout(done, 400));
		}
		clearInterval(mouse);
		clearInterval(wheel);
		const frames = seen.slice(0, 301);
		return [frames.slice(1).map(([now], i) => now - frames[i][0]), frames.map((f) => f[1])];
	}, [file, style]);
	const at = (list, part) => [...list].sort((a, b) => a - b)[Math.floor(part * (list.length - 1))].toFixed(1);
	const mean = (list) => list.reduce((a, b) => a + b) / list.length;
	console.log(`${name}, ${what}: ${(1000 / mean(gaps)).toFixed(0)} frames per second, ${gaps.filter((g) => g > 25).length} of 300 late; JavaScript ${mean(work).toFixed(2)} ms a frame, 95 of 100 below ${at(work, 0.95)}, most ${at(work, 1)}`);
}
console.log(`${name} paints with ${await page.evaluate(() => { const gl = document.createElement('canvas').getContext('webgl2'); return gl.getParameter(gl.getExtension('WEBGL_debug_renderer_info')?.UNMASKED_RENDERER_WEBGL ?? gl.RENDERER); })}`);
await browser.close();
server.close();
