// The playable demo, its buttons, and the films. Loads nothing from other sites.
const stage = document.querySelector('#stage');
const canvas = stage.querySelector('canvas');
const start = stage.querySelector('.start button');
const problem = stage.querySelector('[role=alert]');
const panel = stage.querySelector('fieldset');
const game = new URL('play/index', document.currentScript.src).href;

// --- out of view -------------------------------------------------------------

// The game asks for each frame with requestAnimationFrame. Out of view its request waits, and so does the whole game.
const frame = requestAnimationFrame.bind(window);
let inView = true;
let waiting = [];
window.requestAnimationFrame = (step) => (inView ? frame(step) : waiting.push(step));
new IntersectionObserver((seen) => {
	inView = seen.at(-1).isIntersecting;
	if (inView) waiting.splice(0).forEach((step) => frame(step));
}).observe(canvas);

// --- starting ----------------------------------------------------------------

start.addEventListener('click', async () => {
	start.disabled = true;
	problem.textContent = '';
	const label = start.querySelector('span');
	const before = label.innerHTML;
	const show = (part) => {
		start.style.setProperty('--done', part);
		label.textContent = `${start.dataset.loading} ${Math.round(part * 100)}%`;
	};
	show(0);
	try {
		if (typeof Engine === 'undefined') await script(`${game}.js`);
		if (Engine.getMissingFeatures({ threads: false }).length) throw new Error(start.dataset.old);
		fit();
		new ResizeObserver(fit).observe(canvas);
		const sizes = { [`${game}.wasm`]: Number(stage.dataset.wasm), [`${game}.pck`]: Number(stage.dataset.pck) };
		const total = sizes[`${game}.wasm`] + sizes[`${game}.pck`];
		await new Engine({
			canvas,
			executable: game,
			mainPack: `${game}.pck`,
			fileSizes: sizes,
			canvasResizePolicy: 0,
			focusCanvas: false,
			persistentPaths: [],
			args: ['--audio-driver', 'Dummy', '--', '--page', ...(calm ? ['--calm'] : [])],
			onProgress: (now) => show(Math.min(1, now / total)),
		}).startGame();
		// Two frames later the first picture of the game is on the canvas.
		frame(() => frame(() => {
			stage.classList.add('playing');
			panel.disabled = false;
			canvas.tabIndex = 0;
			canvas.focus({ preventScroll: true });
			if (panel.getBoundingClientRect().bottom > innerHeight) panel.scrollIntoView({ block: 'end' });
		}));
	} catch (error) {
		console.error(error);
		problem.textContent = error.message === start.dataset.old ? error.message : start.dataset.failed;
		label.innerHTML = before;
		start.style.setProperty('--done', 0);
		start.disabled = false;
	}
});

function script(src) {
	return new Promise((done, failed) => {
		const tag = document.createElement('script');
		tag.src = src;
		tag.onload = done;
		tag.onerror = () => { tag.remove(); failed(new Error(`${src} does not load`)); };
		document.head.append(tag);
	});
}

// shortcut: at most two pixels of the canvas per pixel of the page, to spare phones; raise it when phones are measured.
function fit() {
	const scale = Math.min(2, devicePixelRatio);
	canvas.width = Math.round(canvas.clientWidth * scale);
	canvas.height = Math.round(canvas.clientHeight * scale);
}

// --- keys and buttons --------------------------------------------------------

// Visitors who asked their system for less motion get it here too.
const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
panel.querySelector('[data-code=KeyM]').setAttribute('aria-pressed', calm);

// Every button stands for a key and sends that key to the game, so both ways do the same.
const buttons = [...panel.querySelectorAll('button')];
const own = panel.querySelector('[data-code=KeyB]');
const run = panel.querySelector('[data-code=ShiftLeft]');

function send(button, down) {
	button.classList.toggle('down', down);
	const { code, key } = button.dataset;
	canvas.dispatchEvent(new KeyboardEvent(down ? 'keydown' : 'keyup', { code, key, bubbles: false, cancelable: true }));
	if (down) chosen(code);
}

// What a key has switched: the character that is played, or a setting.

function chosen(code) {
	const setting = panel.querySelector(`[data-toggle][data-code=${code}]`);
	setting?.setAttribute('aria-pressed', setting.getAttribute('aria-pressed') !== 'true');
	const who = panel.querySelector(`.cast [data-code=${code}]`);
	if (!who) return;
	for (const b of panel.querySelectorAll('.cast button')) b.setAttribute('aria-pressed', b === who);
	own.querySelector('span').textContent = who.dataset.own || own.dataset.none;
	own.setAttribute('aria-disabled', !who.dataset.own);
}

for (const button of buttons) {
	// The keyboard stays with the game when the mouse presses a button.
	button.addEventListener('mousedown', (e) => e.preventDefault());
	button.addEventListener('contextmenu', (e) => e.preventDefault());
	if (button === run) {
		// Stays down until it is pressed again. Not on click: a second finger gets none while the first holds an arrow.
		const turn = () => send(run, !run.classList.contains('down'));
		run.addEventListener('pointerdown', (e) => { if (e.button === 0) turn(); });
		run.addEventListener('click', (e) => { if (!e.detail) turn(); });
		continue;
	}
	button.addEventListener('pointerdown', (e) => { if (e.button === 0) send(button, true); });
	for (const end of ['pointerup', 'pointercancel', 'pointerleave', 'lostpointercapture']) {
		button.addEventListener(end, () => { if (button.classList.contains('down')) send(button, false); });
	}
	// Enter and the space bar press a button without a pointer.
	button.addEventListener('click', (e) => {
		if (e.detail) return;
		send(button, true);
		setTimeout(send, 150, button, false);
	});
}

// The real keys light up their buttons. Tab goes on through the page; the game would keep it.
addEventListener('keydown', (e) => {
	if (e.code === 'Tab') e.stopImmediatePropagation();
}, true);
for (const type of ['keydown', 'keyup']) {
	canvas.addEventListener(type, (e) => {
		if (!e.isTrusted) return;
		const button = buttons.find((b) => b.dataset.code === e.code.replace('ShiftRight', 'ShiftLeft'));
		button?.classList.toggle('down', type === 'keydown');
		if (button && type === 'keydown' && !e.repeat) chosen(e.code);
	});
}
// The game lets go of every key when it loses the keyboard.
canvas.addEventListener('blur', () => buttons.forEach((b) => b.classList.contains('down') && send(b, false)));
stage.querySelector('.view').addEventListener('click', () => canvas.focus({ preventScroll: true }));

// --- films -------------------------------------------------------------------

// They play while in view, unless the visitor asked for less motion. The controls always work.
if (!calm) {
	const watcher = new IntersectionObserver((seen) => {
		for (const { target, isIntersecting } of seen) isIntersecting ? target.play().catch(() => {}) : target.pause();
	}, { threshold: 0.5 });
	for (const film of document.querySelectorAll('video')) watcher.observe(film);
}
