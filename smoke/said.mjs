// said.mjs <site> <port>: serves a folder and writes down what its page says.
import { createServer } from 'node:http'; import { readFile } from 'node:fs/promises'; import { join, extname } from 'node:path';
const [site, port] = process.argv.slice(2), kinds = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm', '.css': 'text/css' };
createServer(async (q, a) => {
	const asked = q.url.split('?')[0], path = asked === '/' ? '/index.html' : asked;
	if (q.method === 'POST') { let t = ''; for await (const c of q) t += c; console.log('SAYS', q.headers['user-agent'].split(' ').slice(-2).join(' '), t); return a.end(); }
	try { const b = await readFile(join(site, path)); a.writeHead(200, { 'content-type': kinds[extname(path)] ?? 'application/octet-stream' }); a.end(b); console.log(200, path); } catch { a.writeHead(404); a.end(); console.log(404, path); }
}).listen(+port, '127.0.0.1');
