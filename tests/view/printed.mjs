// Writes what docs/guide.md prints about <bonekit-view> into the folder that is named: the button, and the page with it.
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const root = new URL('../..', import.meta.url).pathname, out = process.argv[2];
const [toml, svg, html] = ['toml', 'svg', 'html'].map((kind) => {
	const [here, there] = [['guide.md', '### In a button or a link'], ['id/guide.md', '### Di dalam tombol atau tautan']].map(([file, title]) => {
		const part = readFileSync(join(root, 'docs', file), 'utf8').split(`\n${title}\n`)[1];
		return new RegExp(`\\\`\\\`\\\`${kind}\\n([^]*?)\\\`\\\`\\\``).exec(part)[1].replace(/^ {3}/gm, '');
	});
	if (here !== there) throw new Error(`the two guides print another ${kind}`);
	return here;
});
mkdirSync(join(out, 'send'), { recursive: true });
// With one more clip, for the check of letting go.
writeFileSync(join(out, 'send/character.toml'), `${toml}\n[clip.release]\nlength = 0.3\n"plate.scale" = [[0.0, [1, 1]], [0.1, [1.05, 1.12], 0.5], [0.3, [1, 1], -1.8]]\n`);
writeFileSync(join(out, 'send/drawing.svg'), svg);
writeFileSync(join(out, 'guide.html'), html);
for (const file of ['bonekit.js', 'bonekit.wasm']) copyFileSync(join(root, 'target/player', file), join(out, file));
