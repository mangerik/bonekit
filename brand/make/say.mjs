// Reads a text that you want to publish and says what the rules of the kit have against it. Needs nothing but Node.
//   node make/say.mjs post.txt        or        echo "…" | node make/say.mjs
// It finds words, not meaning: a text without a finding still has to be true. Every fact is in words/FACTS.md.
import { readFileSync } from 'node:fs';

export function findings(text) {
	const { rules } = JSON.parse(readFileSync(new URL('../kit.json', import.meta.url), 'utf8'));
	return rules.filter((r) => r.find).flatMap((r) => {
		const [find, flags] = r.find.startsWith('cs:') ? [r.find.slice(3), 'g'] : [r.find, 'gi'];
		const hits = [...new Set([...text.matchAll(new RegExp(find, flags))].map((m) => m[0]))];
		return hits.length && !(r.unless && new RegExp(r.unless, 'i').test(text)) ? [{ rule: r.rule, hits, en: r.en }] : [];
	});
}
if (process.argv[1] && import.meta.url.endsWith(process.argv[1].split('/').pop())) {
	const found = findings(readFileSync(process.argv[2] ?? 0, 'utf8'));
	for (const f of found) console.log(`${f.rule}: ${f.hits.map((h) => `“${h}”`).join(', ')}\n  ${f.en}`);
	console.log(found.length ? `${found.length} to look at` : 'nothing found against the rules');
	process.exitCode = found.length ? 1 : 0;
}
