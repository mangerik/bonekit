// heard.mjs <heard.jsonl> <name>: what the stand-in agent was told first about the new component of this name.
import { readFileSync } from 'node:fs';
const [file, name] = process.argv.slice(2);
const all = readFileSync(file, 'utf8').trim().split('\n').map((l) => JSON.parse(l)).filter((m) => m.method === 'session/prompt');
const text = all[0]?.params.prompt.find((b) => b.type === 'text')?.text ?? '';
console.log(`${all.length} message to the agent, it begins:\n${text.slice(0, 700)}`);
const ok = all.length === 1 && text.startsWith(`hello, a switch with a snail\n\n[${name} is new`) && text.includes('kind = "ui"');
console.log(ok ? 'ok    the chat for the component started with the stand-in agent' : 'FAIL  the first message is another'); process.exit(ok ? 0 : 1);
