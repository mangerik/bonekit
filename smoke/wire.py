#!/usr/bin/env python3
"""wire.py <update.txt> <new file> <reader> <editor>: looks, fetches and gets ready over the network of this machine. <reader> is built from the tag v0.1.0-alpha.23, and
only the address of the description and that of the releases are others. <editor> is the public alpha.23."""
import http.server, json, os, subprocess, sys, tempfile, threading
text, new, reader, editor = sys.argv[1:5]; name = os.path.basename(new); V = '0.1.0-alpha.24'; asked = []
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        asked.append((self.path, dict(self.headers))); b = {'/update.txt': text, f'/releases/v{V}/{name}': new}.get(self.path)
        if not b: self.send_error(404); return
        b = open(b, 'rb').read(); self.send_response(200); self.send_header('Content-Length', str(len(b))); self.end_headers(); self.wfile.write(b)
    def log_message(self, *a): pass
server = http.server.ThreadingHTTPServer(('127.0.0.1', 28617), H); threading.Thread(target=server.serve_forever, daemon=True).start()
d = tempfile.mkdtemp(); env = {**os.environ, 'BONEKIT_AI_SETTINGS': d}
def ask(what, *more): r = subprocess.run([reader, 'update', what, editor, *more], input=b'', capture_output=True, env=env); a = [json.loads(l) for l in r.stdout.decode().splitlines()]; print(what, a[-1]); return a[-1]
print(subprocess.run([reader, '--version'], capture_output=True, text=True).stdout.strip())
a = ask('look'); assert a['event'] == 'news' and a['version'] == V and a['trouble'] is None and a['bytes'] == os.path.getsize(new)
assert ask('fetch')['event'] == 'fetched'; assert open(f'{d}/update/{V}-{name}', 'rb').read() == open(new, 'rb').read()
if not name.endswith('.deb'): a = ask('install', d + '/tell'); assert a['event'] == 'ready' and a['version'] == V
print('ok    looked, fetched and made ready; asked for', [(p, h) for p, h in asked])
