// serve.mjs <port>: this folder on 127.0.0.1. Python's own server makes macOS ask whether it may use the local network.
import { createServer } from 'node:http'; import { readFile } from 'node:fs/promises'; import { extname, join, normalize } from 'node:path';
const kinds = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm' };
createServer(async (q, a) => { const p = normalize(new URL(q.url, 'http://x').pathname), f = p.endsWith('/') ? p + 'index.html' : p;
	try { const b = await readFile(join(process.cwd(), f)); a.writeHead(200, { 'content-type': kinds[extname(f)] ?? 'application/octet-stream' }); a.end(b); } catch { a.writeHead(404); a.end(); } }).listen(+process.argv[2], '127.0.0.1');
