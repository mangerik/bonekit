"""tools.py <bonekit>: `bonekit move` and the tool `move` of `bonekit mcp`, from the packed program."""
import json, os, shutil, subprocess, sys
b = os.path.abspath(sys.argv[1]); here = os.path.dirname(os.path.abspath(__file__)); work = os.path.abspath('work-tools'); shutil.rmtree(work, True); os.makedirs(work); wrong = 0
def ok(says, yes, detail=''):
    global wrong; wrong += not yes; print('ok   ' if yes else 'WRONG', says, '' if yes else detail, flush=True)
def run(*a): r = subprocess.run([b, *a], capture_output=True, encoding='utf8'); return r.returncode, r.stdout + r.stderr
def read(f): return open(f'{f}/character.toml', 'rb').read()
print(run('--version')[1].strip())
bodies = {}
for name, of in ('pip', '_mascot'), ('hero', 'kirana'), ('leaf', None):
    f = bodies[name] = f'{work}/{name} ñ'
    if of: shutil.copytree(f'{here}/../characters/{of}', f)
    else: os.makedirs(f); shutil.copy(here + '/leaf-armed.svg', f + '/drawing.svg'); shutil.copy(here + '/leaf.toml', f + '/character.toml')
    first = read(f); code, said = run('move', f); ok(f'{name}: the list', code == 0 and 'wave' in said and read(f) == first, said); print(said)
    for more in [], ['--arm', 'left', '--size', 'big', '--speed', 'quick']:
        before = read(f); code, said = run('move', f, 'wave', *more); now = read(f)
        ok(f'{name}: wave {" ".join(more)}', code == 0 and now != before and now.count(b'[clip.wave') == before.count(b'[clip.wave') + 1, said)
    ok(f'{name}: the first wave stays as it was', before.strip() in now, 'changed')
    code, said = run('check', f); ok(f'{name}: bonekit check', code == 0, said)
    code, said = run('build', f, '-o', f'{work}/{name}.bonekit'); ok(f'{name}: bonekit build', code == 0 and os.path.getsize(f'{work}/{name}.bonekit') > 500, said)
before = read(bodies['leaf']); code, said = run('move', bodies['leaf'], 'nod'); ok('a plain drawing cannot nod, says so, and nothing is written', code != 0 and len(said) > 20 and read(bodies['leaf']) == before, said); print('    ', said.strip())
code, said = run('move', bodies['pip'], 'wave', '--arm', 'third'); ok('a wrong arm is refused', code != 0 and 'left' in said, said)
# Another colour in one clip, and every other clip looks as before, to the byte of its picture.
def both(f): return read(f), open(f'{f}/drawing.svg', 'rb').read()
def look(f, clip): to = f'{work}/look.png'; code, said = run('look', f, '--clip', clip, '--size', '240', '-o', to); return open(to, 'rb').read() if code == 0 else said
def one_red(f, clip, others, how, do):
    names = [clip, *others]; was = {c: look(f, c) for c in names}; yes, said = do(); now = {c: look(f, c) for c in names}
    ok(f'{how}: {clip} looks different', yes and now[clip] != was[clip], said); ok(f'{how}: {", ".join(others)} look as before', all(type(was[c]) is bytes and now[c] == was[c] for c in others), [c for c in others if now[c] != was[c]]); code, said = run('check', f); ok(f'{how}: bonekit check', code == 0, said)
for name, clip, others in ('pip', 'wave', ['idle', 'wave2']), ('hero', 'attack', ['idle', 'walk', 'hurt', 'wave']), ('leaf', 'wave', ['idle']):
    f = bodies[name]; have = [o for o in others if type(look(f, o)) is bytes]; one_red(f, clip, have, f'recolor {name}', lambda: (lambda r: (r[0] == 0, r[1]))(run('recolor', f, '#E8303A', '--clip', clip))); before = both(f)
    run('recolor', f, '#E8303A', '--clip', clip); ok(f'recolor {name}: said again it changes nothing', both(f) == before)
    for bad in [['#E8303A', '--clip', 'not there'], ['reddish', '--clip', clip], ['#E8303A']]: code, said = run('recolor', f, *bad); ok(f'recolor {name} {" ".join(bad)}: refused, and nothing is written', code != 0 and both(f) == before, said)
# Angry, laugh, sneeze and dizzy draw what the face does not have. Nothing else may change by it, and a face that nobody knows is no reason to write anything.
def four(name, f, others):
    for m in 'angry', 'laugh', 'sneeze', 'dizzy':
        was = {c: look(f, c) for c in others}; before = both(f); code, said = run('move', f, m); now = both(f); ok(f'{name}: {m}', code == 0 and now[0].count(b'[clip.' + m.encode() + b']') == 1, said); ok(f'{name}: {m} leaves every line that was there', all(l in n.splitlines() for b, n in zip(before, now) for l in b.splitlines()))
        ok(f'{name}: after {m} the others look as before', all(type(was[c]) is bytes and look(f, c) == was[c] for c in others), [c for c in others if look(f, c) != was[c]]); code, said = run('check', f); ok(f'{name}: bonekit check after {m}', code == 0, said)
    drawn = both(f)[1]; code, said = run('move', f, 'laugh', '--speed', 'quick'); ok(f'{name}: a second laugh takes the mouth that is there', code == 0 and both(f)[1] == drawn, said); code, said = run('build', f, '-o', f'{work}/faces.bonekit'); ok(f'{name}: bonekit build with all four', code == 0, said)
for name, of, others in ('face pip', '_mascot', ['idle', 'wave']), ('face hero', 'kirana', ['idle', 'walk', 'attack', 'hurt']): f = f'{work}/{name}'; shutil.copytree(f'{here}/../characters/{of}', f); four(name, f, others)
f = bodies['leaf']; before = both(f)
for m in 'angry', 'laugh', 'sneeze': code, said = run('move', f, m); ok(f'a face that nobody knows: {m} is refused, says why, and nothing is written', code != 0 and 'face' in said and both(f) == before, said)
print('    ', said.strip()); code, said = run('move', f, 'dizzy'); ok('and it gets dizzy', code == 0 and b'[clip.dizzy]' in both(f)[0], said); print('    ', said.strip())
# A part that somebody has made by hand and named like those of recolor stays. And a shape that is used twice is red twice, or it is said.
def egg(name, parts, art, keys='', rest=''):
    f = f'{work}/{name}'; os.makedirs(f); open(f + '/character.toml', 'w', newline='').write('[character]\nkind = "mascot"\norigin = [350, 700]\nshadow = [120, 12]\nink = "#0E1730"\n\n[bones]\nroot = ["", [350, 700]]\nhead = ["root", [350, 470]]\n\n[parts]\nbody = { bone = "root" }\n' + parts + '\n[clip.angry]\nlength = 2.0\nhead = [[0.0, 0], [0.4, -12], [2.0, 0]]\n' + keys + rest)
    open(f + '/drawing.svg', 'w', newline='').write('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 700 800">\n<g id="body"><path d="M350 180C480 180 540 330 540 470C540 620 460 700 350 700C240 700 160 620 160 470C160 330 220 180 350 180Z" fill="#2A56FF"/></g>\n' + art + '\n</svg>\n'); code, said = run('check', f); ok(f'{name}: it builds', code == 0, said); return f
f = egg('by-hand', 'horn = { bone = "head" }\nhorn_angry = { bone = "head" }\n', '<g id="horn"><path d="M300 180L350 90L400 180Z" fill="#FFD04D"/></g>\n<g id="horn_angry"><path id="flames_by_hand" d="M250 180L350 10L450 180L400 60L300 60Z" fill="#FF8800"/></g>', '"horn_angry.opacity" = [[0.0, 0], [0.5, 1], [1.5, 1], [2.0, 0]]\n', '\n[rest]\n"horn_angry.opacity" = 0\n')
code, said = run('recolor', f, '#E8303A', '--clip', 'angry'); data, art = both(f); ok('recolor leaves a part that was made by hand', b'flames_by_hand' in art and b'horn_angry = ' in data and b'"horn_angry.opacity" = [[' in data, said); print('    ', said.strip()[:500])
f = egg('used-twice', 'ear_l = { bone = "head" }\near_r = { bone = "head" }\n', '<g id="ear_l"><path id="ear_shape" d="M200 250L220 120L280 220Z" fill="#2A56FF"/></g>\n<g id="ear_r"><use href="#ear_shape" x="200"/></g>')
code, said = run('recolor', f, '#E8303A', '--clip', 'angry'); ok('a shape that is used twice: both are red, or it says which one is not', code != 0 or 'ear_r' in said, said); print('    ', said.strip()[:500]); code, said = run('check', f); ok('used-twice: bonekit check', code == 0, said)
# The same over MCP, as an agent does it. Nobody thinks here: these are the messages themselves.
f = bodies['pip']; p = subprocess.Popen([b, 'mcp', f], stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding='utf8'); n = 0
def ask(method, params):
    global n; n += 1; p.stdin.write(json.dumps({'jsonrpc': '2.0', 'id': n, 'method': method, 'params': params}) + '\n'); p.stdin.flush()
    while True:
        a = json.loads(p.stdout.readline())
        if a.get('id') == n: return a
ask('initialize', {'protocolVersion': '2025-06-18', 'capabilities': {}, 'clientInfo': {'name': 'trial', 'version': '1'}}); p.stdin.write('{"jsonrpc":"2.0","method":"notifications/initialized"}\n'); p.stdin.flush()
tools = {t['name']: t for t in ask('tools/list', {})['result']['tools']}; ok('the tool move is there', 'move' in tools, list(tools)); print('     tools:', *tools); print('    ', json.dumps(tools.get('move', {}).get('inputSchema'))[:900])
before = read(f); a = ask('tools/call', {'name': 'move', 'arguments': {'folder': f}}); ok('it lists what there is and writes nothing', not a['result'].get('isError') and 'nod' in json.dumps(a) and read(f) == before, str(a)[:800])
a = ask('tools/call', {'name': 'move', 'arguments': {'folder': f, 'movement': 'cheer', 'size': 'small'}}); ok('it writes a cheer', not a['result'].get('isError') and read(f) != before and b'[clip.cheer' in read(f), str(a)[:800])
before = read(f); a = ask('tools/call', {'name': 'move', 'arguments': {'folder': f, 'movement': 'fly'}}); ok('a movement that does not exist is refused', ('error' in a or a['result'].get('isError')) and read(f) == before, str(a)[:800])
clip = 'cheer'; first = both(f); one_red(f, clip, ['idle', 'wave'], 'the tool recolor', lambda: (lambda a: (not a['result'].get('isError'), str(a)[:800]))(ask('tools/call', {'name': 'recolor', 'arguments': {'folder': f, 'color': '#20A040', 'clip': clip}}))); ok('the tool recolor wrote', both(f) != first)
before = both(f); a = ask('tools/call', {'name': 'recolor', 'arguments': {'folder': f, 'color': '#20A040', 'clip': 'fly'}}); ok('the tool recolor refuses a clip that is not there', ('error' in a or a['result'].get('isError')) and both(f) == before, str(a)[:800])
p.stdin.close(); p.wait(20); print('ok    ALL OF tools' if not wrong else f'{wrong} WRONG'); sys.exit(wrong > 0)
