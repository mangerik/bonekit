// The demo of this page: six characters on a plain stage or in a landscape, their keys and buttons, the Kirana further down, and the films.
import { Stage } from './player/bonekit.js';

const page = (file) => new URL(file, import.meta.url);
const still = matchMedia('(prefers-reduced-motion: reduce)');

// --- the stage ---------------------------------------------------------------

const box = document.querySelector('#stage');
const canvas = box.querySelector('canvas');
const panel = box.querySelector('fieldset');
const start = box.querySelector('.start');
const [status, again, problem] = ['[role=status]', 'button', '[role=alert]'].map((q) => start.querySelector(q));

// Where each one belongs, as on the picture in the README. The first is the one to play with, and the first to come.
const CAST = { kirana: 0, oren: -560, jalak: 430, gupala: 1330, naga: -1130, raka: 830 };
// In the order of their buttons.
const KEYS = ['kirana', 'oren', 'gupala', 'jalak', 'naga', 'raka'];
// [file, x, height of its upper edge, depth, every so many px, mirrored]. The landscape of the demo in Godot. A wide
// window looks past the sky, where its mirror image goes on.
const LAND = [['sky', -3840, -1095, 0, 0, true], ['sky', -1440, -1095, 0, 0], ['sky', 960, -1095, 0, 0, true], ['mountain', -1240, -690, 0.12, 1920], ['terrace', -900, -350, 0.28, 1920], ['village', -1080, -580, 0.5, 1920], ['ground', 0, -60, 1, 1920]];
// The ground of the plain stage: a line, with small strokes under it, or nobody would see that it moves.
const FLOOR = ['floor', 0, -1, 1, 240];
const POST = { x: 2150, width: 70, height: 300 };

export const cast = new Map();
export let stage, lead;
let post, close = 0;     // how far the close-up is
let plain, land;         // what stands behind and in front of the cast
const goals = new Map();
const down = new Set();

async function open() {
	[problem.textContent, again.hidden, status.hidden] = ['', true, false];
	try {
		stage ??= await Stage.on(canvas, { wasm: page('player/bonekit.wasm') });
		lead = await add('kirana');
		let floor;
		[post, floor] = await Promise.all([picture('target', { x: POST.x, pivot: [110, 360] }), scenery(FLOOR)]);
		plain = { back: [floor, post], front: [] };
		show(plain);
		moveCamera(1);
		[stage.ontick, stage.onframe] = [rules, camera];
		box.classList.add('playing');
		panel.disabled = false;
		for (const id of Object.keys(CAST).slice(1)) if (!cast.has(id)) await add(id);
	} catch (error) {
		console.error(error);
		const old = !document.createElement('canvas').getContext('webgl2') || typeof WebAssembly === 'undefined';
		[problem.textContent, again.hidden] = [old ? problem.dataset.old : problem.dataset.failed, old];
	}
	status.hidden = true;
}

// Off the stage until `show` puts it there.
async function picture(file, more) {
	// As sharp as the stage is large on this screen.
	const sharp = Math.max(1, Math.min(2, canvas.height / 1080));
	const made = await stage.addPicture(page(`scenery/${file}.svg`), { sharp, ...more });
	for (const side of ['back', 'front']) stage[side] = stage[side].filter((p) => p !== made);
	return made;
}
const scenery = ([file, x, y, depth, every, flip]) => picture(file, { x, y, depth, every, flip });

function show({ back, front }) { [stage.back, stage.front] = [[...back], [...front]]; }

// Comes from the server when somebody wants to see it, and not before.
export async function backdrop(on) {
	sky.setAttribute('aria-pressed', on);
	try {
		if (on) {
			land ??= Promise.all([Promise.all(LAND.map(scenery)), picture('front', { y: -14, every: 1920 })]);
			const [back, front] = await land;
			if (sky.getAttribute('aria-pressed') === 'true') show({ back: [...back, post], front: [front] });
		} else show(plain);
		box.classList.toggle('sky', sky.getAttribute('aria-pressed') === 'true');
	} catch (error) {
		console.error(error);
		land = undefined;
		sky.setAttribute('aria-pressed', false);
	}
}

async function add(id) {
	const at = CAST[id];
	const who = await stage.add(page(`characters/${id}.bonekit`), { x: at, facing: at > 0 ? -1 : 1 });
	// Raka is built small for a portrait game.
	who.size = Math.max(who.size, 0.8);
	who.addEventListener('hit', ({ detail: what }) => struck(who, what));
	cast.set(id, who);
	if (id === 'kirana') return who;
	stage.cast.unshift(stage.cast.pop());
	if (!stage.reducedMotion) {
		// Walks in from outside the picture.
		who.place(at + Math.sign(at) * 1700);
		goals.set(who, at);
	}
	return who;
}

// What a game does when a strike lands.
function struck(by, what) {
	by.hitStop(0.06);
	if (what === post) {
		if (!stage.reducedMotion) post.hit = { time: 0, way: by.facing };
		return;
	}
	goals.delete(what);
	if (what.hurt(260 * by.facing, -60)) what.faceTowards(-by.facing);
}

const overlap = (a, b) => a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
const body = (who) => ({ x: who.x - 60 * who.size, y: who.y - 260 * who.size, width: 120 * who.size, height: 260 * who.size });

function rules() {
	const on = (code) => down.has(code);
	lead.move(on('ArrowRight') - on('ArrowLeft'), on('ShiftLeft'));
	for (const [who, goal] of goals) {
		const way = goal - who.x;
		const there = Math.abs(way) < 25;
		who.move(there ? 0 : Math.sign(way), Math.abs(way) > 700);
		if (!there || who.speed.x) continue;
		who.faceTowards(-goal);
		goals.delete(who);
	}
	const area = lead.hitArea;
	if (area) {
		if (overlap(area, { x: post.x - POST.width / 2, y: -POST.height, width: POST.width, height: POST.height })) lead.touch(post, post.x);
		for (const who of cast.values()) if (who !== lead && !who.down && overlap(area, body(who))) lead.touch(who, who.x);
	}
	// Out of the picture, so nobody sees it move ahead of a runner.
	if (Math.abs(post.x - lead.x) > 2300) post.x = lead.x + 2200 * lead.facing;
}

const ease = (speed, dt) => 1 - Math.exp(-speed * dt);
const look = { x: 0, y: 0 };

function camera(dt) {
	const near = down.has('KeyZ') ? 1 : 0;
	close = stage.reducedMotion ? near : close + (near - close) * ease(5, dt);
	if (post.hit) {
		// Swings out like a spring.
		post.hit.time += dt;
		const { time, way } = post.hit;
		post.angle = 0.5 * way * Math.exp(-4.5 * time) * Math.cos(19 * time);
		if (time > 1.5) [post.hit, post.angle] = [null, 0];
	}
	moveCamera(dt);
}

// A tall picture shows less of the sides, not smaller characters.
function moveCamera(dt) {
	const speed = lead.speed.x;
	const { x, y } = lead.shown;
	const all = dt === 1 ? 1 : 0;
	look.x += (x + 60 * lead.facing * Math.min(1, canvas.clientWidth / 900) + 0.12 * speed - look.x) * (all || ease(3 + Math.abs(speed) / 90, dt));
	look.y += (-410 + 0.6 * y - look.y) * (all || ease(13, dt));
	const zoom = 1.06 * canvas.clientHeight / 1080;
	const times = 3.4 ** close;
	const part = (1 - 1 / times) / (1 - 1 / 3.4);
	const eye = lead.eye;
	stage.view = { x: look.x + (eye.x + 38 * lead.size * lead.facing - look.x) * part, y: look.y + (eye.y + 18 * lead.size - look.y) * part, zoom: zoom * times };
}

// --- keys and buttons --------------------------------------------------------

const buttons = [...panel.querySelectorAll('button')];
const own = panel.querySelector('[data-code=KeyB]');
const calm = panel.querySelector('[data-code=KeyM]');
const run = panel.querySelector('[data-code=ShiftLeft]');
const sky = panel.querySelector('[data-code=KeyL]');
calm.setAttribute('aria-pressed', still.matches);
still.addEventListener('change', () => calm.setAttribute('aria-pressed', stage?.reducedMotion ?? still.matches));

const doing = {
	Space: () => lead.jump(),
	KeyX: () => lead.attack(),
	KeyG: () => lead.block(),
	KeyT: () => lead.stun(),
	KeyC: () => lead.hurt(-260 * lead.facing),
	KeyV: () => (lead.down ? lead.revive() : lead.defeat()),
	KeyB: () => lead.ownClips.length && lead.play(lead.ownClips[0]),
	KeyM: () => {
		stage.reducedMotion = !stage.reducedMotion;
		calm.setAttribute('aria-pressed', stage.reducedMotion);
	},
	KeyL: () => backdrop(sky.getAttribute('aria-pressed') !== 'true'),
};

function press(code, on) {
	const button = buttons.find((b) => b.dataset.code === code);
	if (!button || panel.disabled) return;
	button.classList.toggle('down', on);
	if (on === down.has(code)) return;
	on ? down.add(code) : down.delete(code);
	if (code === 'KeyG' && !on) lead.block(false);
	if (!on) return;
	doing[code]?.();
	const who = cast.get(KEYS[Number(/^Digit(\d)$/.exec(code)?.[1]) - 1]);
	if (who) take(who);
}

function take(who) {
	lead.move(0);
	lead.block(false);
	lead = who;
	goals.delete(who);
	// Whoever was left far behind waits just outside the picture.
	const far = 0.5 * canvas.clientWidth / stage.view.zoom + 300;
	if (Math.abs(who.x - look.x) > far) who.place(look.x + far * Math.sign(who.x - look.x));
	stage.cast.push(...stage.cast.splice(stage.cast.indexOf(who), 1));
	const button = buttons.find((b) => b.dataset.code === `Digit${KEYS.indexOf([...cast].find(([, c]) => c === who)[0]) + 1}`);
	for (const b of panel.querySelectorAll('.cast button')) b.setAttribute('aria-pressed', b === button);
	own.querySelector('span').textContent = button.dataset.own || own.dataset.none;
	own.setAttribute('aria-disabled', !button.dataset.own);
}

for (const button of buttons) {
	const { code } = button.dataset;
	// The keyboard stays where it is when the mouse presses a button.
	button.addEventListener('mousedown', (e) => e.preventDefault());
	button.addEventListener('contextmenu', (e) => e.preventDefault());
	if (button === run) {
		// Stays down until it is pressed again. Not on click: a second finger gets none while the first holds an arrow.
		const turn = () => press(code, !down.has(code));
		run.addEventListener('pointerdown', (e) => { if (e.button === 0) turn(); });
		run.addEventListener('click', (e) => { if (!e.detail) turn(); });
		continue;
	}
	button.addEventListener('pointerdown', (e) => { if (e.button === 0) press(code, true); });
	for (const end of ['pointerup', 'pointercancel', 'pointerleave']) button.addEventListener(end, () => press(code, false));
	// Enter and the space bar press a button without a pointer.
	button.addEventListener('click', (e) => {
		if (e.detail) return;
		press(code, true);
		setTimeout(press, 150, code, false);
	});
}

// The keys work on the stage, and from the start, when nothing else has the keyboard.
const ours = () => document.activeElement === canvas || (document.activeElement === document.body && box.getBoundingClientRect().bottom > 0);
for (const type of ['keydown', 'keyup']) {
	addEventListener(type, (e) => {
		const code = e.code.replace('ShiftRight', 'ShiftLeft');
		if (e.ctrlKey || e.metaKey || e.altKey || (type === 'keydown' && !ours())) return;
		if (!buttons.some((b) => b.dataset.code === code)) return;
		if (type === 'keydown' && /^(Space|Arrow)/.test(code)) e.preventDefault();
		if (!e.repeat) press(code, type === 'keydown');
	});
}
addEventListener('blur', () => [...down].forEach((code) => press(code, false)));

// A tap on a character picks it.
canvas.addEventListener('click', (e) => {
	if (panel.disabled) return;
	const { left, top, width, height } = canvas.getBoundingClientRect();
	const at = { x: stage.view.x + (e.clientX - left - width / 2) / stage.view.zoom, y: stage.view.y + (e.clientY - top - height / 2) / stage.view.zoom };
	const inside = [...stage.cast].reverse().find((who) => {
		const [[l, t], [r, b]] = who.kind.box;
		const [x, y] = [(at.x - who.x) * who.facing / who.size, (at.y - who.y) / who.size];
		return x > l && x < r && y > t && y < b;
	});
	if (inside && inside !== lead) take(inside);
});

again.addEventListener('click', open);
open();

// --- Kirana further down -----------------------------------------------------

// Comes to life when somebody scrolls towards her.
new IntersectionObserver(async (seen, watcher) => {
	if (!seen.at(-1).isIntersecting) return;
	watcher.disconnect();
	const hero = document.querySelector('#hero');
	const pet = document.querySelector('.pet');
	try {
		const home = await Stage.on(hero, { wasm: page('player/bonekit.wasm') });
		const kirana = await home.add(page('characters/kirana.bonekit'));
		home.onframe = () => { home.view = { x: 20, y: -265, zoom: hero.clientHeight / 640 }; };
		const orders = { wave: () => kirana.play('wave'), jump: () => kirana.jump(), attack: () => kirana.attack() };
		for (const button of pet.querySelectorAll('button')) button.addEventListener('click', () => orders[button.dataset.do]());
		for (const type of ['pointermove', 'pointerdown']) addEventListener(type, (e) => {
			const { left, width } = hero.getBoundingClientRect();
			const way = e.clientX - left - width / 2;
			if (Math.abs(way) > 40 && kirana.state === 'idle') kirana.faceTowards(way);
		});
		pet.classList.add('alive');
	} catch (error) { console.error(error); }
}, { rootMargin: '600px' }).observe(document.querySelector('.pet'));

// --- films -------------------------------------------------------------------

// They play while in view, unless the visitor asked for less motion. The controls always work.
if (!still.matches) {
	const watcher = new IntersectionObserver((seen) => {
		for (const { target, isIntersecting } of seen) isIntersecting ? target.play().catch(() => {}) : target.pause();
	}, { threshold: 0.5 });
	for (const film of document.querySelectorAll('video')) watcher.observe(film);
}
