// Writes what docs/guide.md prints about <bonekit-view> into the folder that is named: the button and the page with it, and
// the switch that is on, with its page.
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const root = new URL('../..', import.meta.url).pathname, out = process.argv[2];
// The first block of a kind that has `piece` in it, below a title of the English and of the Indonesian guide.
const printed = (english, indonesian, kind, piece = '') => {
	const [here, there] = [['guide.md', english], ['id/guide.md', indonesian]].map(([file, title]) => {
		const part = readFileSync(join(root, 'docs', file), 'utf8').split(`\n${title}\n`)[1];
		const blocks = [...part.matchAll(new RegExp(`\`\`\`${kind}\\n([^]*?)\`\`\``, 'g'))].map((b) => b[1].replace(/^ {3}/gm, ''));
		return blocks.find((b) => b.includes(piece));
	});
	if (!here || here !== there) throw new Error(`the two guides print another ${kind}`);
	return here;
};
const [toml, svg, html] = ['toml', 'svg', 'html'].map((kind) => printed('### In a button or a link', '### Di dalam tombol atau tautan', kind));
const [on, light] = [['toml', '[rest]'], ['html', '']].map((what) => printed('## A drawn switch, a loader, an icon', '## Sakelar, penanda muat, dan ikon bergambar', ...what));
mkdirSync(join(out, 'send'), { recursive: true });
// With one more clip, for the check of letting go.
writeFileSync(join(out, 'send/character.toml'), `${toml}\n[clip.release]\nlength = 0.3\n"plane.scale" = [[0.0, [1, 1]], [0.1, [1.1, 1.1], 0.5], [0.3, [1, 1], -1.8]]\n`);
writeFileSync(join(out, 'send/drawing.svg'), svg);
writeFileSync(join(out, 'guide.html'), html);
mkdirSync(join(out, 'light-on'), { recursive: true });
const off = readFileSync(join(root, 'characters/_switch/character.toml'), 'utf8');
writeFileSync(join(out, 'light-on/character.toml'), off.slice(0, off.indexOf('[rest]')) + on);
copyFileSync(join(root, 'characters/_switch/drawing.svg'), join(out, 'light-on/drawing.svg'));
writeFileSync(join(out, 'light.html'), light);
for (const file of ['bonekit.js', 'bonekit.wasm']) copyFileSync(join(root, 'target/player', file), join(out, file));
