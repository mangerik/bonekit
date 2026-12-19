// An agent without an AI on the official library of the Agent Client Protocol, so that the editor's reading of it is not
// checked by the editor alone. The library refuses every message that does not fit its schema. tests/acp.sh starts this.
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { Readable, Writable } from 'node:stream';
import { agent, methods, ndJsonStream } from '@agentclientprotocol/sdk';

let folder, mode = 'auto', stop;
const done = { stopReason: 'end_turn' };

const app = agent()
	.onRequest(methods.agent.initialize, () => ({
		protocolVersion: 1,
		agentCapabilities: { sessionCapabilities: { systemPrompt: {} } },
		agentInfo: { name: 'official', version: '1' },
	}))
	.onRequest(methods.agent.session.new, ({ params }) => {
		folder = params.cwd;
		const [server] = params.mcpServers;
		if (server.name !== 'bonekit' || server.args[1] !== folder || params.systemPrompt.mode !== 'append') throw new Error('what is this session?');
		const availableModes = [{ id: 'default', name: 'Asks' }, { id: 'auto', name: 'Does not ask' }];
		return { sessionId: 's1', modes: { currentModeId: mode, availableModes } };
	})
	.onRequest(methods.agent.session.setMode, ({ params }) => {
		mode = params.modeId;
		return {};
	})
	.onNotification(methods.agent.session.cancel, () => stop?.())
	.onRequest(methods.agent.session.prompt, async ({ params, client }) => {
		const tell = (update) => client.notify(methods.client.session.update, { sessionId: 's1', update });
		const say = (text) => tell({ sessionUpdate: 'agent_message_chunk', content: { type: 'text', text } });
		if (mode !== 'default') return say('You forgot the mode.').then(() => done);
		if (params.prompt[0].text.startsWith('wait')) {
			await new Promise((ok) => (stop = ok));
			return { stopReason: 'cancelled' };
		}
		const path = join(folder, 'character.toml');
		const call = { toolCallId: 't1', title: 'Edit character.toml', kind: 'edit', locations: [{ path }] };
		await tell({ sessionUpdate: 'tool_call', status: 'pending', ...call });
		const options = [{ optionId: 'y', name: 'Yes', kind: 'allow_once' }, { optionId: 'n', name: 'No', kind: 'reject_once' }];
		const { outcome } = await client.request(methods.client.session.requestPermission, { sessionId: 's1', toolCall: call, options });
		if (outcome.optionId !== 'y') return say(`I may not: ${JSON.stringify(outcome)}`).then(() => done);
		writeFileSync(path, `${readFileSync(path, 'utf8')}\n[clip.nod]\nhead = [[0.0, 0.0], [0.5, 12.0], [1.0, 0.0]]\nlength = 1.0\n`);
		await tell({ sessionUpdate: 'tool_call_update', toolCallId: 't1', status: 'completed' });
		await say('Now it nods.');
		return done;
	});

app.connect(ndJsonStream(Writable.toWeb(process.stdout), Readable.toWeb(process.stdin)));
