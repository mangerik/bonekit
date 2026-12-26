// Writes drawn things for check.mjs into the folder that is named: two with lasting states, and two that answer by themselves. In `all` each state moves a square
// of its own, so that a picture shows which of them are on. `busy` turns for as long as it is on.
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const names = ['hover', 'focus', 'press', 'on', 'busy', 'disabled', 'listening'];
const make = (name, parts, more) => {
	const folder = join(process.argv[2], name);
	mkdirSync(folder, { recursive: true });
	writeFileSync(join(folder, 'character.toml'), `[character]\nkind = "ui"\nbox = [0, 0, ${20 * parts.length}, 60]\n\n[parts]\n${parts.map((p, i) => `${p}_part = { at = [${20 * i + 10}, 10] }\n`).join('')}\n${more}`);
	writeFileSync(join(folder, 'drawing.svg'), `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${20 * parts.length} 60">${parts.map((p, i) => `<g id="${p}_part"><path d="M${20 * i + 2} 2 h16 v16 h-16 Z" fill="#000"/></g>`).join('')}</svg>`);
};
make('all', names, names.map((n) => `[state.${n}]\nfade = 0.1\n"${n}_part.pos" = [0, 40]\n`).join('') + '[clip.click]\nlength = 0.3\n"on_part.scale" = [[0.0, [1, 1]], [0.15, [1.2, 1.2]], [0.3, [1, 1]]]\n');
make('busy', ['busy'], '[state.busy]\nlength = 0.8\nbusy_part = [[0.0, 0, 1.0], [0.8, 360, 1.0]]\n');

// The second one greets every time, and answers nothing else.
const clip = (name, length, more = '') => `[clip.${name}]\nlength = ${length}\n${more}box_part = [[0.0, 0], [${length / 2}, 90], [${length}, 0]]\n\n`;
const clips = clip('one', 0.4, 'marks = [[0.1, "tick"], [0.4, "tock"]]\n') + clip('two', 0.4) + clip('twice', 0.4) + clip('long', 0.4) + clip('hello', 0.4) + clip('click', 0.4) + clip('release', 0.4);
make('acts', ['box'], `[on]\nclick = ["one", "two"]\ndouble_click = "twice"\nhold = "long"\nseen = "hello"\n\n${clips}`);
make('again', ['box'], `[on]\nseen = { clip = ["one", "two"], again = true }\n\n${clips}`);
