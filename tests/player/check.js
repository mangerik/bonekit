// Runs in the browser, started by tests/player.mjs: paints what tests/pictures.gd painted in Godot, compares, and tries
// what a page needs from the player. Sends every result back to the script.
import { Stage } from '/player/bonekit.js';

const [WIDE, HIGH] = [540, 460];
// The rule and its limits are those of tests/README.md, as for the editor.
const STRANGE = 48, CELL_SHARE = 0.001, SHEET_SHARE = 0.0002;
const CAST = ['kirana', 'oren', 'gupala', 'raka', 'jalak', 'naga'];
const PUFFS = [[-120, -60, 0.3], [-40, -90, 0.7], [60, -60, 1.1]];     // as in tests/pictures.gd
const SIGNALS = ['attack_started', 'hit_started', 'hit', 'hit_ended', 'attack_finished', 'landed', 'footstep', 'clip_finished'];

const canvas = document.querySelector('#near');
const gl = canvas.getContext('webgl2', { alpha: true, antialias: false, depth: false, stencil: false, premultipliedAlpha: true });
const send = (path, body) => fetch(path, { method: 'POST', body });
const say = (line) => { document.querySelector('pre').append(line, '\n'); return send('/say', line); };
const expect = (ok, what, detail = '') => say(`${ok ? 'ok   ' : 'FAIL '} ${what}${ok ? '' : `: ${detail}`}`);
const wait = (ms) => new Promise((done) => setTimeout(done, ms));
const until = async (done) => { for (let i = 0; i < 200 && !done(); i++) await wait(20); return done(); };

const paper = (width, height, color = '#e9eef2') => {
	const made = new OffscreenCanvas(width, height).getContext('2d', { willReadFrequently: true });
	made.fillStyle = color;
	made.fillRect(0, 0, width, height);
	return made;
};

// Puts the pictures that `shots` paints next to each other, as in the file of Godot.
async function sheet(stage, shots) {
	const out = paper(4 * WIDE, HIGH * Math.ceil(shots.length / 4));
	shots.forEach((shoot, i) => {
		const cell = [WIDE * (i % 4), HIGH * Math.floor(i / 4)];
		out.fillStyle = shoot() ?? '#e9eef2';
		out.fillRect(...cell, WIDE, HIGH);
		out.drawImage(stage.canvas, ...cell);
	});
	return out;
}

async function godot(name) {
	const answer = await fetch(`/painted/${name}.png`);
	if (!answer.ok) return null;
	const image = await createImageBitmap(await answer.blob(), { colorSpaceConversion: 'none', premultiplyAlpha: 'none' });
	const out = paper(image.width, image.height);
	out.drawImage(image, 0, 0);
	return out;
}

// The share of strange pixels in all pictures, and in the worst one. And how many each picture has.
function difference(a, b, count) {
	const [width, height] = [a.canvas.width, a.canvas.height];
	if (b.canvas.width !== width || b.canvas.height !== height) return [1, 1, []];
	const [p, q] = [a, b].map((x) => x.getImageData(0, 0, width, height).data);
	const near = (one, i, other, j) => Math.abs(one[i] - other[j]) <= STRANGE && Math.abs(one[i + 1] - other[j + 1]) <= STRANGE && Math.abs(one[i + 2] - other[j + 2]) <= STRANGE;
	// An edge right between two pixels may fall to either side, and that is no difference.
	const missing = (one, other, i) => {
		for (let v = -width; v <= width; v += width) for (let u = -1; u <= 1; u++) if (near(one, i, other, i + 4 * (v + u))) return false;
		return true;
	};
	const cells = new Array(count).fill(0);
	for (let y = 1; y < height - 1; y++) {
		for (let x = 1; x < width - 1; x++) {
			const i = 4 * (y * width + x);
			if (near(p, i, q, i) || !(missing(p, q, i) || missing(q, p, i))) continue;
			const cell = Math.floor(y / HIGH) * 4 + Math.floor(x / WIDE);
			if (cell < count) cells[cell]++;
		}
	}
	return [cells.reduce((m, n) => m + n, 0) / (count * WIDE * HIGH), Math.max(...cells) / (WIDE * HIGH), cells];
}
const passes = ([all, worst]) => all <= SHEET_SHARE && worst <= CELL_SHARE;

const hit = { x: 150 };
const orders = {
	move: (who, d, run) => who.move(d, !!run), jump: (who) => who.jump(), play: (who, clip) => who.play(clip), attack: (who) => who.attack(), block: (who, off) => who.block(!off), stun: (who, s) => who.stun(s),
	hurt: (who, x, y) => who.hurt(x, y), defeat: (who) => who.defeat(), face: (who, d) => who.faceTowards(d), calm: (who, on) => who.calm(!!on), touch: (who, at) => who.touch(hit, at),
};

// The same place and size in a picture as in tests/pictures.gd.
function look(stage, { box: [low, high], size }, x = 0, y = 0) {
	const [l, t, r, b] = [Math.min(0, low[0]), Math.min(0, low[1]), Math.max(0, high[0]), Math.max(0, high[1])].map((n) => n * size);
	const zoom = Math.min(WIDE * 0.66 / (r - l), HIGH * 0.66 / (b - t));
	stage.view = { x: x + (WIDE / 2 - WIDE * 0.47 + (l + r) / 2 * zoom) / zoom, y: y + (HIGH / 2 - HIGH * 0.93) / zoom, zoom };
}

async function pictures(stage, moments) {
	for (const id of [...CAST, '_fades', '_ghost']) {
		const url = `/${CAST.includes(id) ? 'characters' : 'painted'}/${id}.bonekit`;
		const who = await stage.add(url);
		look(stage, who.kind);
		const clips = who.kind.clips.map((c, i) => [c, i]).sort(([a], [b]) => (a.name < b.name ? -1 : 1));
		const stills = clips.flatMap(([c, i]) => [0, 1, 2, 3].map((n) => () => { who.still(i, c.length * n / 3); stage.show(); }));
		const there = await godot(`${id}-godot`);
		const compare = async (what, count, here, other) => {
			const [all, worst, cells] = difference(other, here, count);
			await expect(passes([all, worst]), `${id}: ${count} ${what}, ${(all * 100).toFixed(4)}% of all pixels differ (${SHEET_SHARE * 100}% allowed), at most ${(worst * 100).toFixed(3)}% of one (${CELL_SHARE * 100}% allowed)`,
				`strange pixels in picture ${cells.map((n, i) => [n, i + 1]).filter(([n]) => n > 50).sort(([a], [b]) => b - a).slice(0, 8).map(([n, i]) => `${i}: ${n}`).join(', ')}`);
		};
		if (!there) { await expect(false, `${id}: Godot has painted it`, 'run tests/pictures.sh'); continue; }
		const here = await sheet(stage, stills);
		await compare('poses', stills.length, here, there);
		await send(`/save/${id}-web.png`, await here.canvas.convertToBlob());
		stage.remove(who);

		if (id === '_fades') continue;     // a mascot, which has no game
		// What only a game has: slashes, sparks, the shadow of a jump, facing left, reduced motion, and last the dust.
		const play = async (spoil = () => {}) => {
			const shots = [];
			let last;
			for (const m of moments) {
				const one = await stage.add(url, { seed: 1 });
				stage.cast.pop();
				let tick = 0;
				for (const at of m.looks) shots.push(() => {
					stage.cast = [one];
					while (tick < at) {
						tick++;
						for (const [when, order, ...what] of m.orders) if (when === tick) orders[order](one, ...what);
						if (m.touch && tick >= m.touch[0] && tick <= m.touch[1]) orders.touch(one, m.touch[2]);
						stage.tick();
					}
					look(stage, one.kind, one.x, one.y);
					one.draw(1);
					one.drawn[2] = 0;     // its puffs fly by chance
					spoil(one);
					stage.show();
					last = one;
				});
			}
			shots.push(() => {
				const at = [last.x, last.y];
				last.pieces = 0;
				last.drawn = new Float32Array([0, 1, PUFFS.length, ...at, 1, 0, 0, 0, 0, 1, 0, 0, ...PUFFS.flatMap(([x, y, scale]) => [at[0] + x, at[1] + y, scale])]);
				spoil(last);
				stage.show();
				return '#4a2c42';
			});
			const game = await sheet(stage, shots);
			stage.cast = [];
			return [game, shots.length];
		};
		const [game, count] = await play();
		const played = await godot(`${id}-game`);
		await compare('moments of a game', count, game, played);
		await send(`/save/${id}-webgame.png`, await game.canvas.convertToBlob());

		// The comparison has to notice what is wrong, or its limits mean nothing.
		if (id !== 'kirana') continue;
		const spoiled = async (change) => {
			const bad = await stage.add(url);
			look(stage, bad.kind);
			change(bad);
			const out = await sheet(stage, clips.flatMap(([c, i]) => [0, 1, 2, 3].map((n) => () => { bad.still(i, c.length * n / 3); change(bad); stage.show(); })));
			stage.remove(bad);
			return difference(there, out, stills.length);
		};
		const eyeless = await spoiled((bad) => { for (let i = 0; i < bad.pieces; i++) if (bad.drawn[6 + 11 * i] === 2) bad.drawn[7 + 11 * i] = 0; });
		await expect(!passes(eyeless), 'noticed: an eye is gone', eyeless);
		const low = await spoiled((bad) => { for (let i = 0; i < bad.pieces; i++) bad.drawn[13 + 11 * i] += 6 * bad.size; });
		await expect(!passes(low), 'noticed: 6 units too low', low);
		const effects = who.kind.shapes.length - 20;
		const [plain] = await play((one) => { for (let i = 0; i < one.pieces; i++) if (one.drawn[5 + 11 * i] >= effects) one.drawn[7 + 11 * i] = 0; });
		const without = difference(played, plain, count);
		await expect(!passes(without), 'noticed: no slash and no sparks', without);
		const [clean] = await play((one) => { one.drawn[2] = 0; });
		const dusty = difference(played, clean, count);
		await expect(!passes(dusty), 'noticed: no dust', dusty);
	}
}

// What a page needs besides the right pictures.
async function behaviour(stage) {
	const who = await stage.add('/characters/kirana.bonekit', { x: 10 });
	const heard = [];
	for (const name of SIGNALS) who.addEventListener(name, (e) => heard.push(e.detail === null ? name : `${name} ${e.detail === hit ? 'it' : e.detail}`));
	const play = (ticks) => { for (let i = 0; i < ticks; i++) { stage.tick(); if (who.hitArea) who.touch(hit, who.x + 150); } };
	play(20);
	await expect(who.state === 'idle' && who.onFloor && who.canAct && who.x === 10, 'a character stands on the floor', `${who.state} ${who.x} ${who.y}`);
	heard.length = 0;
	const asked = [who.attack(), who.attack()];
	play(60);
	await expect(asked.join() === 'true,false' && heard.join() === 'attack_started,hit_started,hit it,hit_ended,attack_finished', 'an attack answers and sends its signals in order, with what it hit', heard);
	heard.length = 0;
	who.move(-1, true);
	play(60);
	await expect(who.state === 'run' && who.facing === -1 && who.speed.x < -700 && heard.some((h) => /^footstep l[nf]$/.test(h)), 'it runs to the left and steps', `${who.state} ${who.speed.x} ${heard}`);
	who.move(0);
	play(60);
	heard.length = 0;
	const waves = who.play(who.ownClips[0]);
	play(130);
	await expect(who.ownClips.join() === 'wave,test' && waves && !who.play('dance') && heard.join() === 'clip_finished wave', 'it plays its own clips and no other', heard);
	who.addEventListener('attack_finished', () => who.hurt(), { once: true });
	who.attack();
	play(50);
	await expect(who.state === 'hurt', 'an order given inside a signal counts', who.state);
	who.defeat();
	play(100);
	const down = who.down && !who.attack();
	who.revive();
	play(100);
	await expect(down && who.canAct, 'it falls, does nothing, and gets up', who.state);

	// The graphics card goes and comes back.
	const picture = () => { who.still(0, 0); stage.show(); const out = paper(WIDE, HIGH); out.drawImage(canvas, 0, 0); return out.getImageData(0, 0, WIDE, HIGH).data; };
	look(stage, who.kind);
	const before = picture();
	const card = gl.getExtension('WEBGL_lose_context');
	const [lost, back] = ['webglcontextlost', 'webglcontextrestored'].map((name) => new Promise((done) => canvas.addEventListener(name, done, { once: true })));
	card.loseContext();
	await lost;
	await wait(50);
	card.restoreContext();
	await back;
	const after = picture();
	await expect(before.some((n, i) => n !== before[i % 4]) && before.every((n, i) => n === after[i]), 'the same picture after the graphics card was lost and given back');

	// Out of view it stands still, and goes on where it was.
	let pictures = 0, ticks = 0;
	stage.onframe = () => pictures++;
	stage.ontick = () => ticks++;
	stage.paused = false;
	await until(() => pictures > 5);
	const inView = pictures > 5;
	scrollTo(0, document.body.scrollHeight);
	await wait(300);
	[pictures, ticks] = [0, 0];
	await wait(500);
	const away = [pictures, ticks];
	scrollTo(0, 0);
	await until(() => pictures > 5);
	await expect(inView && away.join() === '0,0' && pictures > 5 && ticks < 30, 'it stands still out of view and goes on in view', `${inView} ${away} ${pictures} ${ticks}`);
	stage.paused = true;

	const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
	await expect(stage.reducedMotion === calm, `it follows the setting of the system for reduced motion, which is ${calm ? 'on' : 'off'}`, stage.reducedMotion);
	stage.reducedMotion = true;
	who.jump();
	let dust = 0;
	for (let i = 0; i < 120; i++) { stage.tick(); who.draw(1); dust = Math.max(dust, who.drawn[2]); }
	stage.reducedMotion = false;
	who.jump();
	let puffs = 0;
	for (let i = 0; i < 120; i++) { stage.tick(); who.draw(1); puffs = Math.max(puffs, who.drawn[2]); }
	stage.reducedMotion = null;
	await expect(dust === 0 && puffs >= 6, 'a landing raises dust, and none with reduced motion', `${dust} ${puffs}`);

	// A mascot, high above the floor.
	const pip = await stage.add('/guide/pip.bonekit', { x: -500, y: -120 });
	const told = [];
	for (const name of SIGNALS) pip.addEventListener(name, (e) => told.push(e.detail === null ? name : `${name} ${e.detail}`));
	const idles = () => pip.state === 'idle' && pip.x === -500 && pip.y === -120 && pip.canAct && !pip.down;
	play(30);
	const stood = idles() && pip.mascot && !who.mascot;
	pip.move(1, true); pip.jump(); pip.block(); pip.stun(1); pip.defeat();
	const refused = !pip.attack() && !pip.hurt(300, -300) && !pip.play('walk');
	play(60);
	await expect(stood && refused && idles() && !told.length, 'a mascot stands where it was placed and takes no order of a game', `${pip.state} ${pip.x} ${pip.y} ${told}`);
	const plays = pip.play('cheer');
	play(20);
	const cheers = pip.state === 'cheer';
	play(100);
	await expect(plays && cheers && idles() && told.join() === 'clip_finished cheer' && pip.ownClips.join() === 'wave,cheer,nod,talk', 'it plays a clip by name and is idle again', `${pip.state} ${told} ${pip.ownClips}`);
	pip.remove();

	let why = '';
	await stage.add('/tests/check.js').catch((error) => { why = error.message; });
	await expect(/is not a Bonekit character file/.test(why), 'a file that is no character is refused with the reason', why);
	const others = await Promise.all(CAST.map((id, i) => stage.add(`/characters/${id}.bonekit`, { x: 300 * i })));
	stage.view = { x: 750, y: -150, zoom: 0.3 };
	const start = performance.now();
	for (let i = 0; i < 120; i++) { stage.tick(); stage.paint(); }
	gl.finish();
	await say(`      seven characters take ${((performance.now() - start) / 120).toFixed(2)} ms a tick and picture on ${gl.getParameter(gl.getExtension('WEBGL_debug_renderer_info')?.UNMASKED_RENDERER_WEBGL ?? gl.RENDERER)}`);
	others.forEach((o) => o.remove());
	await expect(gl.getError() === 0 && stage.cast.length === 1, 'WebGL has nothing to complain about', gl.getError());
	stage.close();
	const anew = await Stage.on(canvas, { wasm: '/player/bonekit.wasm', pixels: 1 });
	const again = await anew.add('/characters/kirana.bonekit');
	anew.tick();
	anew.paint();
	await expect(stage.cast.length === 0 && again.kind === who.kind && gl.getError() === 0, 'the stage closes and opens again, with the character file it has');
	anew.close();
}

try {
	const stage = await Stage.on(canvas, { wasm: '/player/bonekit.wasm', pixels: 1 });
	stage.paused = true;
	await say(`      ${navigator.userAgent}`);
	if (!location.search.includes('short')) await pictures(stage, await (await fetch('/tests/moments.json')).json());
	await behaviour(stage);
} catch (error) {
	await expect(false, 'the check runs to its end', error.stack);
}
await send('/end', '');
