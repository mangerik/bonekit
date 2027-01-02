"""stand_gallery.py: a gallery on this computer that speaks protocol.md, as far as the trials need it. `World` holds what it was asked and what it shows."""
import hashlib, http.server, json, threading
sha = lambda b: hashlib.sha256(b).hexdigest()
class World:
    def __init__(self): self.asked, self.sent, self.pieces, self.files, self.mood = [], {}, [], {}, None; self.lock = threading.Lock()
    def show(self, id, words, files):
        for f, b in files.items(): self.files[f'/gallery/v1/files/{id}/{f}'] = b
        self.pieces.append({'id': id, 'link': None, 'about': '', 'licence': 'CC-BY-4.0', 'by_bonekit': False, 'made_from': None, 'shown_at': '2026-12-31T05:20:00Z', **words, 'files': {f: {'bytes': len(b), 'sha256': sha(b)} for f, b in files.items()}})
    def list(self): return json.dumps({'version': 1, 'made_at': '2026-12-31T05:20:00Z', 'sharing': self.mood != 'closed', 'more': None, 'pieces': self.pieces}).encode()
def serve(world):
    class One(http.server.BaseHTTPRequestHandler):
        def log_message(self, *_): pass
        def say(self, status, body, **more):
            self.send_response(status); self.send_header('Content-Length', len(body))
            for k, v in more.items(): self.send_header(k.replace('_', '-'), v)
            self.end_headers(); self.wfile.write(body)
        def wrong(self, status, error): self.say(status, json.dumps({'error': error, 'error_description': 'What the server says.'}).encode(), Bonekit_Error='1')
        def any(self):
            body = self.rfile.read(int(self.headers.get('Content-Length') or 0)); w = world
            with w.lock:
                w.asked.append((f'{self.command} {self.path}', dict(self.headers), body.decode()))
                if not self.path.startswith('/api/'):
                    b = w.list() if self.path == '/gallery/v1/list.json' else w.files.get(self.path)
                    if b is None: return self.say(404, b'not here')
                    tag = f'"{sha(b)[:16]}"'; return self.say(304, b'', ETag=tag) if self.headers.get('If-None-Match') == tag else self.say(200, b, ETag=tag)
                id = self.path.removeprefix('/api/gallery/v1/pieces').strip('/')
                if self.command == 'POST' and not id:
                    if w.mood == 'closed': return self.wrong(503, 'closed')
                    said = json.loads(body); id = next((i for i, o in w.sent.items() if o['body']['key_hash'] == said['key_hash']), f'piece{len(w.sent):05}')
                    w.sent.setdefault(id, {'body': said, 'state': 'waiting', 'more': {}})
                else:
                    o = w.sent.get(id); key = (self.headers.get('Authorization') or '').removeprefix('Bearer ')
                    if not o or sha(key.encode()) != o['body']['key_hash']: return self.wrong(404, 'unknown')
                    if self.command == 'DELETE': o.update(state='taken_back', more={}); w.pieces[:] = [p for p in w.pieces if p['id'] != id]
                o = w.sent[id]; self.say(200, json.dumps({'id': id, 'state': o['state'], 'sent_at': '2026-12-31T05:20:00Z', **o['more']}).encode())
        do_GET = do_POST = do_DELETE = any
    s = http.server.ThreadingHTTPServer(('127.0.0.1', 0), One); threading.Thread(target=s.serve_forever, daemon=True).start(); return f'http://127.0.0.1:{s.server_port}'
