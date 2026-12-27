// Puts every component of components/ on its card, as the line of HTML in its use.html says, and shows that line.
const { files } = document.body.dataset;
const wait = (ms) => new Promise((done) => setTimeout(done, ms));

// What goes on in a page while something loads.
const work = {
	async progress(host) {
		const ring = host.querySelector('progress');
		for (let n = 0; n <= 100; n += 4) { ring.value = n; await wait(90); }
	},
	loader: done,
	dots: done,
	refresh: busy,
	button: busy,
};
async function done(host) { const view = host.querySelector('bonekit-view'); view.set('done', true); await wait(2200); view.set('done', false); }
async function busy(host) { host.ariaBusy = 'true'; await wait(4000); host.ariaBusy = null; }

await Promise.all([...document.querySelectorAll('article')].map(async (card) => {
	const name = card.id, { word, say, act } = card.dataset;
	let line = (await (await fetch(`${files}${name}.html`)).text()).trim();
	if (word) line = line.replace(word, say);
	const made = new DOMParser().parseFromString(line, 'text/html').body.firstElementChild;
	const view = made.querySelector('bonekit-view');
	view.setAttribute('src', files + view.getAttribute('src'));
	// This page forbids scripts inside the HTML, so it does what they say by itself.
	view.removeAttribute('onerror');
	made.removeAttribute('onclick');
	const live = document.createElement('div');
	live.className = 'live';
	live.append(document.adoptNode(made));
	view.addEventListener('error', () => { if (made.localName === 'label') view.remove(); });
	if (name === 'play') made.addEventListener('click', () => { made.ariaPressed = made.ariaPressed !== 'true'; });
	if (name === 'menu') made.addEventListener('click', () => { const open = made.ariaExpanded !== 'true'; made.ariaExpanded = open; view.set('open', open); });
	if (act) {
		const button = document.createElement('button');
		button.type = 'button';
		button.textContent = act;
		button.addEventListener('click', async () => { button.disabled = true; await work[name](made); button.disabled = false; });
		live.append(button);
	}
	card.prepend(live);
	const box = card.querySelector('.line');
	box.querySelector('code').textContent = line;
	const copy = box.querySelector('button');
	copy.addEventListener('click', async () => {
		const { textContent } = copy;
		try { await navigator.clipboard.writeText(line); copy.textContent = copy.dataset.done; } catch { getSelection().selectAllChildren(box.querySelector('code')); return; }
		await wait(1500);
		copy.textContent = textContent;
	});
}));

const change = {
	dark: (on) => document.body.classList.toggle('dark', on),
	small: (on) => document.body.classList.toggle('small-ones', on),
	off: (on) => { for (const it of document.querySelectorAll('.live .drawn')) (it.control ?? it).toggleAttribute('disabled', on && it.control?.localName !== 'progress'); },
};
for (const box of document.querySelectorAll('.ground input')) {
	const show = () => change[box.name](box.checked);
	box.addEventListener('change', show);
	show();
}
document.body.dataset.ready = '';
