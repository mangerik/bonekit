// Lets the official clients of the Model Context Protocol talk to `bonekit mcp`, so that its reading of the specification
// is not checked by itself alone. tests/mcp.sh starts this.
//   node check.mjs <bonekit> <an empty folder>
import { existsSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { Client } from '@modelcontextprotocol/client';
import { SkillsClient } from '@modelcontextprotocol/client/ext/skills';
import { StdioClientTransport } from '@modelcontextprotocol/client/stdio';
import { Client as OlderClient } from '@modelcontextprotocol/sdk/client/index.js';
import { StdioClientTransport as OlderTransport } from '@modelcontextprotocol/sdk/client/stdio.js';

const [command, project] = process.argv.slice(2);
let failed = 0;
const expect = (ok, what, detail) => {
	console.log(ok ? `ok    ${what}` : `FAIL  ${what}: ${JSON.stringify(detail)}`);
	if (!ok) failed++;
};

// What both can do, through the client's own checks of every answer.
async function tools(client, who) {
	expect(client.getServerVersion()?.name === 'bonekit', `${who}: learns who answers`, client.getServerVersion());
	expect(client.getInstructions()?.includes('Call `guide` first'), `${who}: gets the instructions`, client.getInstructions());
	const listed = (await client.listTools()).tools.map((tool) => tool.name);
	expect(listed.join() === 'guide,new,check,look,move,recolor,text,build', `${who}: sees eight tools`, listed);
	const call = (name, args = {}) => client.callTool({ name, arguments: args });
	const folder = `${who.split(' ')[0]}/hero`;
	const guide = await call('guide');
	expect(guide.content[0].text.startsWith('# Make a character'), `${who}: reads the guide`, guide);
	expect(!(await call('new', { folder })).isError, `${who}: makes a character`);
	const check = await call('check', { folder });
	expect(check.structuredContent?.ok === true, `${who}: checks it`, check);
	const look = await call('look', { folder, clip: 'walk', moments: 2 });
	expect(look.content[1]?.type === 'image' && look.content[1].data.length > 1000, `${who}: sees it walk`, look.content[0]);
	const build = await call('build', { folder, into: 'game' });
	expect(!build.isError && existsSync(join(project, 'game/hero.bonekit')), `${who}: builds it`, build);
	const outside = await call('check', { folder: '../..' });
	expect(outside.isError && outside.content[0].text.includes('outside the project'), `${who}: stays in the project`, outside);
	const { resources } = await client.listResources();
	expect(resources.length === 2, `${who}: finds the files of the skill`, resources);
	const refused = await client.callTool({ name: 'shell', arguments: {} }).then((r) => r.isError, () => true);
	expect(refused, `${who}: is refused a tool that does not exist`);
	await client.close();
}

mkdirSync(project, { recursive: true });
const server = { command, args: ['mcp'], cwd: project };
const me = { name: 'bonekit-test', version: '1.0.0' };

const modern = new Client(me, { versionNegotiation: { mode: { pin: '2026-07-28' } } });
await modern.connect(new StdioClientTransport(server));
expect(modern.getNegotiatedProtocolVersion() === '2026-07-28', 'modern client: speaks 2026-07-28', modern.getNegotiatedProtocolVersion());
// Reads every file of the skill and compares size, checksum and the lines at its top with what the server says of them.
const skills = new SkillsClient(modern);
const { skills: [skill] } = await skills.list();
const main = await skills.read(skill);
expect(main.frontmatter?.name === 'bonekit' && main.body.includes('# Make a character'), 'modern client: verifies the skill', main.frontmatter);
await skills.read(skill, 'examples.png').then(
	() => expect(true, 'modern client: verifies its picture'),
	(e) => expect(false, 'modern client: verifies its picture', String(e)),
);
await tools(modern, 'modern client');

// Asks first and goes back to the handshake if need be, as programs do that know both.
const careful = new Client(me, { versionNegotiation: { mode: 'auto' } });
await careful.connect(new StdioClientTransport(server));
expect(careful.getNegotiatedProtocolVersion() === '2026-07-28', 'careful client: finds 2026-07-28', careful.getNegotiatedProtocolVersion());
await careful.close();

const older = new OlderClient(me);
await older.connect(new OlderTransport(server));
await tools(older, 'older client');

console.log(failed ? `${failed} FAILED` : 'MCP OK');
process.exit(failed ? 1 : 0);
