"""guide.py <bonekit> [<folder of recipes>]: the guide of the packed program, as a person and as an agent read it, and every example in it built and painted by the same program.
With a folder the texts come from there, to try this file before there is a program that has them."""
import json, os, re, shutil, subprocess, sys
b = os.path.abspath(sys.argv[1]); loose = sys.argv[2] if len(sys.argv) > 2 else None; loose = loose and os.path.abspath(loose); work = os.path.abspath('work-guide'); shutil.rmtree(work, True); os.makedirs(work); os.chdir(work); wrong = 0
RECIPES = 'wish face gesture walk strike leap character cut peek'.split(); TOPICS = 'drawing data movement example game mascot button take ui follow picture alive'.split()
def ok(says, yes, detail=''):
    global wrong; wrong += not yes; print('ok   ' if yes else 'WRONG', says, '' if yes else str(detail)[:1500], flush=True); return yes
def small():
    """What the tools of a small model read and hear: BONEKIT_SMALL_MODEL is what bonekit-ai sets for it, and the editor hands on."""
    said = {}
    for name in 'large', 'small':
        os.makedirs('thin-' + name); env = {k: v for k, v in os.environ.items() if k != 'BONEKIT_SMALL_MODEL'}; name == 'small' and env.update(BONEKIT_SMALL_MODEL='1')
        p = subprocess.Popen([b, 'mcp', 'thin-' + name], stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding='utf8', env=env); n = 0
        def ask(method, params):
            nonlocal n; n += 1; p.stdin.write(json.dumps({'jsonrpc': '2.0', 'id': n, 'method': method, 'params': params}) + '\n'); p.stdin.flush()
            while (a := json.loads(p.stdout.readline())).get('id') != n: pass
            return a['result']
        ask('initialize', {'protocolVersion': '2025-06-18', 'capabilities': {}, 'clientInfo': {'name': 'trial', 'version': '1'}}); p.stdin.write('{"jsonrpc":"2.0","method":"notifications/initialized"}\n'); p.stdin.flush()
        got = [ask('tools/call', {'name': 'guide', 'arguments': {'topic': t}})['content'][0]['text'] for t in ('wish', 'character', 'face')]; said[name] = got[1]
        ok(f'MCP, {name} model: wish and face are the same for both', got[0].rstrip().endswith(text['wish'].rstrip()) and same(got[2], text['face'])); p.stdin.close(); p.wait(20)
    ok('MCP, large model: the recipe of a character is that of the terminal', same(said['large'], text['character'])); ok('MCP, small model: it gets one of its own, with four edits', not same(said['small'], text['character']) and 'in four edits' in said['small'], said['small'][:300]); text['character-small'] = said['small']
def run(*a): r = subprocess.run([b, *a], capture_output=True, encoding='utf8'); return r.returncode, r.stdout, r.stderr
def read(f): return open(f, encoding='utf8', newline='').read()
def write(f, t): open(f, 'w', encoding='utf8', newline='').write(t)
def same(a, c): return a.strip() == c.strip()
text = {}
if loose: text = {r: read(f'{loose}/{r}.md') for r in [*RECIPES, 'character-small']}
else:
    code, way, err = run('guide'); ok('bonekit guide gives the way of working', code == 0 and len(way) > 3000, err)
    for t in RECIPES + TOPICS: code, out, err = run('guide', t); text[t] = out; ok(f'bonekit guide {t}', code == 0 and len(out) > 400 and f'bonekit guide {t}' in way, (code, len(out), err))
    for r in RECIPES: ok(f'{r}: 200 to 1000 words', 200 <= len(text[r].split()) <= 1000, len(text[r].split()))
    code, out, err = run('guide', 'dragons'); ok('a topic that is not there is refused, and the recipes are named', code != 0 and all(r in out + err for r in RECIPES), out + err)
    # The same over MCP. What comes first says how to work, whatever was asked for, and only one time.
    for first in [None, *RECIPES, 'data']:
        os.makedirs('project', exist_ok=True); p = subprocess.Popen([b, 'mcp', 'project'], stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding='utf8'); n = 0
        def ask(method, params):
            global n; n += 1; p.stdin.write(json.dumps({'jsonrpc': '2.0', 'id': n, 'method': method, 'params': params}) + '\n'); p.stdin.flush()
            while (a := json.loads(p.stdout.readline())).get('id') != n: pass
            return a['result']
        def topic(t): a = ask('tools/call', {'name': 'guide', 'arguments': {'topic': t} if t else {}}); return a['isError'] if a.get('isError') else a['content'][0]['text']
        begun = ask('initialize', {'protocolVersion': '2025-06-18', 'capabilities': {}, 'clientInfo': {'name': 'trial', 'version': '1'}}); p.stdin.write('{"jsonrpc":"2.0","method":"notifications/initialized"}\n'); p.stdin.flush()
        if first is None:
            tools = {t['name']: t for t in ask('tools/list', {})['tools']}; names = tools['guide']['inputSchema']['properties']['topic']['enum']; ok('MCP: the tool names every recipe and topic', set(names) == set(RECIPES + TOPICS), names); ok('MCP: the first words say that the guide comes first', 'Call `guide` first' in begun.get('instructions', ''), begun)
            ok('MCP: without a topic, the way of working', same(topic(None), way)); got = {t: topic(t) for t in names}; ok('MCP: then each topic alone, as in the terminal', all(same(got[t], text[t]) for t in names), [t for t in names if not same(got[t], text[t])])
        else: one, two = topic(first), topic(first); ok(f'MCP: {first} at once comes behind the way of working, and the second time alone', one.startswith(way.rstrip()) and one.rstrip().endswith(text[first].rstrip()) and same(two, text[first]), (len(way), len(text[first]), len(one), len(two)))
        p.stdin.close(); p.wait(20)
    small()
# Every example, in the character that its recipe speaks of.
blocks = {r: re.findall(r'(?ms)^```(\w*)\n(.*?)^```', text[r]) for r in text if r not in TOPICS}; seen = set()
def block(r, i, kind): seen.add((r, i)); k, t = blocks[r][i]; assert k == kind, f'{r} {i} is {k}'; return t
def new(name, *more): code, out, err = run('new', name, *more); assert code == 0, out + err; return name
def sections(t):
    """What the file says, section by section; what stands before the first one goes with the name ''."""
    parts = re.split(r'(?m)^(?=\[)', t); return ([('', parts[0])] if parts[0].strip() else []) + [(re.match(r'\[([^]]+)\]', s)[1], s) for s in parts[1:]]
def data(f, t):
    """Each section in the place of the one with the same name, or at the end."""
    old = dict(sections(read(f + '/character.toml'))); old.update({k: s.rstrip() + '\n\n' for k, s in sections(t)}); write(f + '/character.toml', ''.join(s if s.endswith('\n') else s + '\n' for s in old.values()))
def lines(f, section, t):
    """More lines for a section, which begins if it is not there; each in the place of the one with the same key."""
    old = dict(sections(read(f + '/character.toml'))).get(section, f'[{section}]\n').rstrip() + '\n'; key = lambda l: l.split('=')[0].strip(); new_ = [key(l) for l in t.strip().splitlines()]
    data(f, ''.join(l + '\n' for l in old.splitlines() if key(l) not in new_ or l.startswith('[')) + t.strip() + '\n')
def groups(t): return [(m[1], m[0]) for m in re.finditer(r'(?ms)^<(?:g|path) id="(\w+)".*?(?:^</g>\n|</g>\n|/>\n)', t)]
def draw(f, t):
    """Shapes in the place of those with the same id, or at the end."""
    d = read(f + '/drawing.svg')
    for id, g in t:
        at = d.find(f'<g id="{id}"'); at = at if at >= 0 else None
        if at is not None:
            deep = 0
            for m in re.compile(r'<g\b[^>]*?(/?)>|</g>').finditer(d, at):
                deep += -1 if m[0] == '</g>' else not m[1]
                if not deep: d = d[:at] + g.strip() + d[m.end():]; break
        else: d = d[:d.rindex('</svg>')] + (g if g.startswith('<g') else f'<g id="{id}">{g.strip()}</g>\n'.replace(f'<path id="{id}"', '<path')) + d[d.rindex('</svg>'):]
    write(f + '/drawing.svg', d)
def own(name, toml, parts):
    os.makedirs(name); write(name + '/character.toml', toml); write(name + '/drawing.svg', '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 700 800">\n' + ''.join(f'<g id="{n}"><path fill="{c}" d="M{x} {y}H{x + w}V{y + h}H{x}Z"/></g>\n' for n, c, x, y, w, h in parts) + '</svg>\n'); return name
def good(says, f, *clips):
    code, out, err = run('check', f); yes = ok(f'{says}: bonekit check', code == 0, out + err); hints = [l for l in (out + err).splitlines() if 'hint' in l.lower()]; hints and print('      ', hints[:4])
    code, out, err = run('build', f, '-o', f + '.bonekit'); ok(f'{says}: bonekit build', code == 0 and os.path.getsize(f + '.bonekit') > 400, out + err)
    for c in clips: code, out, err = run('look', f, '--clip', c, '--moments', '4', '--size', '200', '-o', f'{f}-{c}.png'); ok(f'{says}: bonekit look shows {c}', code == 0 and os.path.getsize(f'{f}-{c}.png') > 500, out + err)
f = new('egg', '--mascot'); draw(f, groups(block('face', 0, 'svg'))); part = block('face', 1, 'toml')
lines(f, 'face_parts', re.search(r'`(frown = \{[^`]+\})`', text['face'])[1] + '\nlaugh = { at = [350, 550], depth = [6, 4] }'); lines(f, 'rest', '"frown.show" = 0\n"laugh.show" = 0'); lines(f, 'clip.sad', 'length = 2.0\n' + part)
code, out, err = run('recolor', f, '#7FA8D9', '--clip', 'sad'); ok('face: recolor goes before', code == 0, out + err); colour = block('face', 2, 'toml'); ok('face: the line of the example is one that recolor writes', colour.split('=')[0].strip() in read(f + '/character.toml')); lines(f, 'clip.sad', colour); data(f, block('face', 3, 'toml')); good('face', f, 'sad', 'won')
f = own('leaf', '[character]\nkind = "mascot"\norigin = [350, 700]\nshadow = [90, 12]\nink = "#123"\n\n[bones]\nroot = ["", [350, 700]]\nbody = ["root", [350, 600]]\nleaf = ["body", [350, 300]]\narm_l1 = ["body", [300, 400]]\narm_l2 = ["arm_l1", [300, 480]]\n\n[parts]\nleaf = { bone = "leaf" }\nbody = { bone = "body" }\narm_l = { bones = ["arm_l1", "arm_l2"], tip = [300, 560], blend = 18 }\n\n'.replace('#123', '#112233'), [('leaf', '#44AA44', 330, 180, 40, 130), ('body', '#77CC66', 280, 290, 140, 410), ('arm_l', '#559944', 285, 390, 30, 170)]); data(f, block('gesture', 0, 'toml')); good('gesture, the wave', f, 'wave')
f = new('dancer'); data(f, block('gesture', 1, 'toml')); good('gesture, the dance', f, 'dance')
f = new('walker'); data(f, block('walk', 0, 'toml')); good('walk', f, 'walk')
f = new('frog'); data(f, block('strike', 0, 'toml')); lines(f, 'bones', 'stick = ["an_h", [196, 480]]'); lines(f, 'parts', 'stick = { bone = "stick" }\nstick_back = { bone = "chest" }'); draw(f, [(n, f'<g id="{n}"><path fill="#885522" d="M190 {y}H202V{y + 200}H190Z"/></g>\n') for n, y in (('stick', 380), ('stick_back', 320))]); good('strike', f, 'attack')
f = new('fox'); lines(f, 'clip.leap', 'length = 1.7\n' + block('leap', 0, 'toml')); good('leap', f, 'leap')
f = new('knight-small'); draw(f, [(i, g) for i, g in groups(block('character-small', 2, 'svg'))]); one = block('character-small', 1, 'svg'); shade, g = one.split('<g id="body"'); d = read(f + '/drawing.svg'); d = d.replace('</svg>', '<defs>' + shade + '</defs>\n</svg>'); write(f + '/drawing.svg', d); draw(f, [('body', '<g id="body"' + g)])
draw(f, [(n, f'<g id="{n}"><path fill="#3A1B2E" d="M{x} {y}H{x + w}V{y + h}H{x}Z"/></g>\n') for n, x, y, w, h in (('brow_near', 160, 210, 52, 9), ('brow_far', 260, 210, 46, 9), ('smile', 230, 376, 44, 7), ('mouth', 236, 380, 40, 26))]); data(f, block('character-small', 0, 'toml')); data(f, block('character-small', 3, 'toml')); good('character for a small model', f, 'idle', 'walk', 'howl')
f = new('knight'); coat = block('character', 0, 'svg'); shade, g = coat.split('<g id="body"'); d = read(f + '/drawing.svg'); write(f + '/drawing.svg', d.replace('</svg>', '<defs>' + shade + '</defs>\n</svg>')); draw(f, [('body', '<g id="body"' + g)]); good('character', f, 'idle', 'walk')
f = own('pet', block('cut', 0, 'toml'), [('tail', '#AA7744', 90, 400, 110, 30), ('legs', '#885533', 250, 540, 100, 100), ('body', '#CC9955', 180, 320, 200, 250), ('head', '#DDAA66', 250, 160, 160, 170), ('joy', '#3A3A3C', 290, 230, 80, 12)]); good('cut, a mascot', f, 'idle', 'glad')
f = own('courier', block('cut', 1, 'toml'), [('leg_far', '#223355', 364, 440, 60, 302), ('leg_near', '#334477', 272, 440, 60, 302), ('body', '#CC4433', 250, 250, 200, 260), ('head', '#E0B090', 270, 80, 150, 190), ('load', '#AA8855', 200, 290, 190, 130)]); good('cut, a walker', f, 'idle', 'walk')
f = new('kirim', '--from', 'button'); d = read(f + '/drawing.svg'); d = re.sub(r'(?m)^<g id="body">.*\n', lambda m: block('peek', 0, 'svg'), d); assert 'id="ear"' in d, d; write(f + '/drawing.svg', d)
mine = block('peek', 1, 'toml'); write(f + '/character.toml', ''.join(t for k, t in sections(read(f + '/character.toml')) if k in ('', 'character', 'follow')).rstrip() + '\n\n' + mine); good('peek', f, 'state.hover', 'state.press', 'sent')
all_ = {(r, i) for r in blocks for i in range(len(blocks[r]))}; ok(f'every example was tried: {len(all_)}', all_ and seen == all_, sorted(all_ ^ seen))
# The commands that the guide names, each in a folder where its characters stand.
os.makedirs('stage'); os.chdir('stage'); new('hero'); new('pip', '--mascot'); run('move', 'hero', 'wave'); run('move', 'hero', 'nod'); run('move', 'hero', 'sad'); lines('hero', 'clip.angry', 'length = 1.0\nhead = [[0.0, 0], [0.5, 9], [1.0, 0]]'); shutil.copytree('hero', '../keep')
said = [c for t in [read(loose + '/SKILL.md') if loose else way] + [text[r] for r in blocks] for c in re.findall(r'`(bonekit [^`]+)`', t)]; tried = 0
import shlex
for c in dict.fromkeys(said):
    words = shlex.split(c)[1:]
    if len(words) < 2 or words[1][0] == '-' or words[0] in ('guide', 'mcp') or '<' in c or 'queen.png' in c: continue
    if words[0] == 'new': shutil.rmtree(words[1], True)
    code, out, err = run(*words); tried += 1; ok(f'the guide says: {c}', code == 0, out + err)
    if words[0] == 'new': shutil.rmtree('hero', True); shutil.copytree('../keep', 'hero')
ok(f'{tried} commands of the guide were tried', tried > 8)
print('ok    ALL OF guide' if not wrong else f'{wrong} WRONG'); sys.exit(wrong > 0)
