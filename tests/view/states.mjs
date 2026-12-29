// Writes drawn things for check.mjs into the folder that is named: two with lasting states, two that answer by themselves, and
// one that follows the pointer, one that goes with numbers, and one that fades. In `all` each state moves a square
// of its own, so that a picture shows which of them are on. `busy` turns for as long as it is on.
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const names = ['hover', 'focus', 'press', 'on', 'busy', 'disabled', 'listening'];
const put = (name, data, drawing) => {
	const folder = join(process.argv[2], name);
	mkdirSync(folder, { recursive: true });
	writeFileSync(join(folder, 'character.toml'), data);
	writeFileSync(join(folder, 'drawing.svg'), drawing);
};
const make = (name, parts, more) => put(name, `[character]\nkind = "ui"\nbox = [0, 0, ${20 * parts.length}, 60]\n\n[parts]\n${parts.map((p, i) => `${p}_part = { at = [${20 * i + 10}, 10] }\n`).join('')}\n${more}`,
	`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${20 * parts.length} 60">${parts.map((p, i) => `<g id="${p}_part"><path d="M${20 * i + 2} 2 h16 v16 h-16 Z" fill="#000"/></g>`).join('')}</svg>`);
make('all', names, names.map((n) => `[state.${n}]\nfade = 0.1\n"${n}_part.pos" = [0, 40]\n`).join('') + '[clip.click]\nlength = 0.3\n"on_part.scale" = [[0.0, [1, 1]], [0.15, [1.2, 1.2]], [0.3, [1, 1]]]\n');
make('busy', ['busy'], '[state.busy]\nlength = 0.8\nbusy_part = [[0.0, 0, 1.0], [0.8, 360, 1.0]]\n');

// The second one greets every time, and answers nothing else.
const clip = (name, length, more = '') => `[clip.${name}]\nlength = ${length}\n${more}box_part = [[0.0, 0], [${length / 2}, 90], [${length}, 0]]\n\n`;
const clips = clip('one', 0.4, 'marks = [[0.1, "tick"], [0.4, "tock"]]\n') + clip('two', 0.4) + clip('twice', 0.4) + clip('long', 0.4) + clip('hello', 0.4) + clip('click', 0.4) + clip('release', 0.4);
make('acts', ['box'], `[on]\nclick = ["one", "two"]\ndouble_click = "twice"\nhold = "long"\nseen = "hello"\n\n${clips}`);
make('again', ['box'], `[on]\nseen = { clip = ["one", "two"], again = true }\n\n${clips}`);

// A square in the middle that goes up to 15 of its 60 units towards the pointer, and forgets one that rests for a second. The clip turns it.
put('eye', '[character]\nkind = "ui"\nbox = [0, 0, 60, 60]\n\n[parts]\ndot = { at = [30, 30] }\n\n[follow]\n"dot.pos" = { most = 15, delay = 0.05 }\nreach = 120\nforget = 1\n\n[clip.click]\nlength = 0.3\ndot = [[0.0, 0], [0.15, 10], [0.3, 0]]\n',
	'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 60 60"><g id="dot"><path d="M6 6 h48 v48 h-48 Z" fill="#000"/></g></svg>');

// Three squares that go from left to right with a number: `fill` from a slider, `sun` from a script, `scroll` with the page.
// The fourth one comes while the slider has the focus.
const goes = (n, length) => `[clip.go_${n}]\nlength = ${length}\nmarks = [[${length / 2}, "half"]]\n"${n}.pos" = [[0, [0, 0], 1], [${length}, [80, 0]]]\n\n`;
put('dial', `[character]\nkind = "ui"\nbox = [0, 0, 100, 80]\n\n[parts]\n${['fill', 'sun', 'scroll', 'ring'].map((n, i) => `${n} = { at = [10, ${20 * i + 10}] }\n`).join('')}\n${goes('fill', 1)}${goes('sun', 2)}${goes('scroll', 0.5)}[value.fill]\nclip = "go_fill"\n\n[value.sun]\nclip = "go_sun"\nease = 0\n\n[value.scroll]\nclip = "go_scroll"\n\n[state.focus]\n"ring.pos" = [80, 0]\n`,
	`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 80">${['fill', 'sun', 'scroll', 'ring'].map((n, i) => `<g id="${n}"><path d="M2 ${20 * i + 2} h16 v16 h-16 Z" fill="#000"/></g>`).join('')}</svg>`);

// A red square with a blue one on it, on a bone. A number lets both fade, a state the blue one, and another one everything.
put('mist', '[character]\nkind = "ui"\nbox = [0, 0, 60, 60]\n\n[parts]\nred = { at = [30, 30], on = "both" }\nblue = { at = [30, 30], on = "both" }\n\n[bones]\nboth = ["root", [30, 30]]\n\n[clip.fog]\nlength = 1\n"both.opacity" = [[0, 1, 1], [1, 0]]\n\n[value.fog]\nclip = "fog"\nease = 0\n\n[state.thin]\nfade = 0.1\n"blue.opacity" = 0.5\n\n[state.gone]\nfade = 0.1\n"root.opacity" = 0\n',
	'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 60 60"><g id="red"><path d="M6 6 h48 v48 h-48 Z" fill="#ff0000"/></g><g id="blue"><path d="M18 18 h24 v24 h-24 Z" fill="#0000ff"/></g></svg>');
