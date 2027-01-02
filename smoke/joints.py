"""joints.py <component|left|keep> <editor> [folder]: Joints in the packed editor with a real mouse and real keys. Two joints are
dragged, the second one is undone, the first is saved; the editor is closed and opened again, and the arrow keys move the joint
from where it lies now. What counts is the file. `keep` takes the folder of a drawing that has begun to move."""
import os, re, subprocess, sys, time
try: import tomllib
except ImportError: import tomli as tomllib
from collections import deque
from PIL import Image, ImageChops
what, editor = sys.argv[1:3]; win, mac = os.name == 'nt', sys.platform == 'darwin'; name = f'joints-{what}'; home = os.path.expanduser('~'); os.makedirs('pictures', exist_ok=True)
def bad(why): shot('failed'); sys.exit(f'::error::{name}: {why}')
def run(*a): return subprocess.run([str(x) for x in a], capture_output=True, text=True).stdout.strip()
if win:
    import ctypes; from PIL import ImageGrab; u = ctypes.windll.user32
    def grab(f): ImageGrab.grab().save(f)
    def move(x, y): u.SetCursorPos(int(x), int(y))
    def button(down): u.mouse_event(2 if down else 4, 0, 0, 0, 0)
    CODES = {'3': 0x33, '4': 0x34, 's': 0x53, 'z': 0x5A, 'left': 0x25, 'up': 0x26, 'right': 0x27, 'down': 0x28}; HOLD = {'main': 0x11, 'shift': 0x10}
    def key(k, hold=None):
        more = 1 if k in ('left', 'up', 'right', 'down') else 0; front()
        if hold: u.keybd_event(HOLD[hold], 0, 0, 0)
        u.keybd_event(CODES[k], 0, more, 0); time.sleep(.05); u.keybd_event(CODES[k], 0, more | 2, 0)
        if hold: u.keybd_event(HOLD[hold], 0, 2, 0)
        time.sleep(.6)
    def window():
        found = []; kind = ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)
        def see(h, _):
            pid = ctypes.c_ulong(); u.GetWindowThreadProcessId(ctypes.c_void_p(h), ctypes.byref(pid))
            name = ctypes.create_unicode_buffer(200); u.GetClassNameW(ctypes.c_void_p(h), name, 200)
            if pid.value == p.pid and u.IsWindowVisible(ctypes.c_void_p(h)) and not name.value.startswith('Winit'): found.append(h)
            return True
        u.EnumWindows(kind(see), None); return ctypes.c_void_p(found[0]) if found else None
    def front():
        h = window()
        if u.GetForegroundWindow() != (h.value if h else 0): u.SetForegroundWindow(h); time.sleep(.3)
    def large(): u.ShowWindow(window(), 3); front()
    settings = os.environ['APPDATA'] + '/bonekit-editor'
elif mac:
    def ui(*a): return run('./ui', p.pid if 'p' in globals() else 0, *a)
    def grab(f): run('screencapture', '-x', f)
    def move(x, y): ui('move', x, y)
    def button(down): ui('down' if down else 'up')
    def key(k, hold=None): ui('chord', {'3': 20, '4': 21, 's': 1, 'z': 6, 'left': 123, 'right': 124, 'down': 125, 'up': 126}[k], hold or 'none', k); time.sleep(.4)
    def window(): return True
    def front(): run('osascript', '-e', f'tell application "System Events" to set frontmost of (first process whose unix id is {p.pid}) to true'); time.sleep(.5)
    large = front; settings = home + '/Library/Application Support/bonekit-editor'
else:
    def grab(f): run('import', '-window', 'root', f)
    def move(x, y): run('xdotool', 'mousemove', int(x), int(y))
    def button(down): run('xdotool', 'mousedown' if down else 'mouseup', 1)
    def key(k, hold=None): k = {'left': 'Left', 'right': 'Right', 'up': 'Up', 'down': 'Down'}.get(k, k); run('xdotool', 'key', {'main': 'ctrl+', 'shift': 'shift+', None: ''}[hold] + k); time.sleep(.4)
    def window(): return run('xdotool', 'search', '--onlyvisible', '--class', '^bonekit-editor$')
    def front(): run('xdotool', 'search', '--onlyvisible', '--class', '^bonekit-editor$', 'windowactivate')
    large = front; settings = home + '/.config/bonekit-editor'
def shot(n): f = f'pictures/{name}-{n}.png'; grab(f); return Image.open(f).convert('RGB')
def still(n):
    """Two pictures in a row have to be the same."""
    last = None
    for _ in range(25):
        now = shot(n)
        if last and not ImageChops.difference(last, now).getbbox(): return now
        last = now; time.sleep(1)
    bad('the window does not come to rest')
def blobs(i, match):
    """What hangs together in this colour, the largest first: how many pixels, and its edges."""
    w, h = i.size; d = i.load(); left = {(x, y) for y in range(h) for x in range(w) if match(*d[x, y])}; out = []
    while left:
        q = deque([left.pop()]); n, x0, y0, x1, y1 = 0, 9999, 9999, -1, -1
        while q:
            x, y = q.popleft(); n += 1; x0, y0, x1, y1 = min(x, x0), min(y, y0), max(x, x1), max(y, y1)
            for to in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
                if to in left: left.remove(to); q.append(to)
        out.append((n, x0, y0, x1 + 1, y1 + 1))
    return sorted(out, reverse=True)
def places(t):
    d = tomllib.loads(t); out = {k: v['at'] for k, v in d.get('parts', {}).items() if isinstance(v, dict) and 'at' in v and 'bone' not in v and 'bones' not in v}
    out.update({k: v[1] for k, v in d.get('bones', {}).items()}); return out
def text(): return open(toml, encoding='utf8').read()
root = os.getcwd(); folder = sys.argv[3] if what == 'keep' else f'{home}/Joints/{what}'; toml = f'{folder}/character.toml'
if what != 'keep':
    os.makedirs(folder, exist_ok=True); a = 'editor/tests/alive/dog'
    data, drawing = [open(f, encoding='utf8').read() for f in ((f'components/switch/character.toml', 'components/switch/drawing.svg') if what == 'component' else (a + '.toml', a + '-moves.svg'))]
    # Two dots in a colour that nobody uses say where every other place of the drawing is, as in editor/tests/kit/joints.rs.
    if what == 'component': x, y, w, h = tomllib.loads(data)['character']['box']; dots = [(x - .2 * w, y), (x - .1 * w, y + h)]; r = .05 * min(w, h); hang = '{}'
    else:
        all_ = places(data).values(); x0, y0, y1 = min(j[0] for j in all_), min(j[1] for j in all_), max(j[1] for j in all_); r = .03 * (y1 - y0); dots = [(x0 - 9 * r, y0), (x0 - 4 * r, y1)]; hang = '{ bone = "root" }'
    at = data.index('\n[parts]') + 1; end = data.find('\n[', at); end = len(data) if end < 0 else end + 1
    data = data[:end] + f'dot_a = {hang}\ndot_b = {hang}\n\n' + data[end:]
    drawing = drawing.replace('</svg>', ''.join(f'<g id="dot_{n}"><circle cx="{x}" cy="{y}" r="{r}" fill="#FF00FF"/></g>\n' for n, (x, y) in zip('ab', dots)) + '</svg>')
    open(toml, 'w', encoding='utf8', newline='\n').write(data); open(f'{folder}/drawing.svg', 'w', encoding='utf8', newline='\n').write(drawing)
os.makedirs(settings, exist_ok=True); open(settings + '/welcome.txt', 'w').write('shown'); open(settings + '/version.txt', 'w').write('0.1.0-alpha.24')
def start():
    global p; p = subprocess.Popen([editor, folder], stdout=open('said', 'w'), stderr=subprocess.STDOUT)
    for _ in range(40):
        time.sleep(1)
        if p.poll() is not None: print(open('said').read()); sys.exit('::error::the editor has ended')
        if window(): break
    time.sleep(4); large(); time.sleep(2); large(); move(5, 5); key('3' if what == 'left' else '4'); time.sleep(1)
def end():
    p.kill(); p.wait(); time.sleep(1)
def seen(i):
    """From the drawing to the screen: where a place is, and how many points one unit is, across with its sign."""
    k = i.size[0] / float(run('./ui', 0, 'wide')) if mac else 1
    if what == 'keep':
        s = open(f'{folder}/drawing.svg').read(); n = lambda tag, *of: [float(re.search(rf'<{tag} id="{tag2}"[^>]*? {o}="([-\d.]+)"', s)[1]) for tag2 in [{'ellipse': 'ellipse-1', 'rect': 'rectangle-1'}[tag]] for o in of]
        cx, cy, rx, ry = n('ellipse', 'cx', 'cy', 'rx', 'ry'); x, y, w, h = n('rect', 'x', 'y', 'width', 'height'); box = min(cx - rx, x), min(cy - ry, y), max(cx + rx, x + w), max(cy + ry, y + h)
        _, a, b, c, d = blobs(i, lambda r, g, b: abs(r - 0x63) < 4 and abs(g - 0x5B) < 4 and abs(b - 0xFF) < 4)[0]; one = (d - b) / (box[3] - box[1]) / k
        return lambda j: (a / k + (j[0] - box[0]) * one, b / k + (j[1] - box[1]) * one), one, one
    two = blobs(i, lambda r, g, b: r > 230 and g < 50 and b > 230)[:2]
    if len(two) < 2: bad('the dots are not in the picture')
    (ax, ay), (bx, by) = sorted((((x0 + x1) / 2 / k, (y0 + y1) / 2 / k) for _, x0, y0, x1, y1 in two), key=lambda q: q[1])
    down = (by - ay) / (dots[1][1] - dots[0][1]); across = down if bx > ax else -down
    return lambda j: (ax + (j[0] - dots[0][0]) * across, ay + (j[1] - dots[0][1]) * down), across, down
def drag(a, by):
    move(a[0] - 3, a[1] - 3); time.sleep(.2); move(*a); time.sleep(.5); button(True)
    for n in range(1, 9): time.sleep(.05); move(a[0] + by[0] * n / 8, a[1] + by[1] * n / 8)
    time.sleep(.15); button(False); time.sleep(1)
def changed(old, new): return [(a, b) for a, b in zip(old.splitlines(), new.splitlines()) if a != b]
def saved(old):
    for n in range(20):
        time.sleep(.5); new = text()
        if new != old: return new
        if n in (6, 12): key('s', 'main')
    bad('nothing is saved')
one, two = {'component': ('eyes', 'lit'), 'left': ('ear_b', 'tail_b'), 'keep': ('hat', 'body')}[what]
start(); i = still('1-opened'); at, across, down = seen(i); old = text(); was = places(old)
if os.environ.get('CLICK'):
    # Does a mere click on a joint keep it chosen? Then the arrow keys move it.
    move(*at(was[one])); time.sleep(.6); button(True); time.sleep(.12); button(False); time.sleep(1); still('2-clicked')
    for _ in range(3): key('right')
    key('s', 'main'); time.sleep(3); end(); print(f'CLICK {"keeps it" if text() != old else "lets it go"}'); sys.exit()
print(f'one unit is {across:.3f} across and {down:.3f} down, {one} at {at(was[one])}')
if (what == 'left') != (across < 0): bad('it does not stand the way it should')
drag(at(was[one]), (32, -16)); first = still('2-one-dragged'); drag(at(was[two]), (-24, 20)); second = still('3-both-dragged')
if not ImageChops.difference(i, first).getbbox() or not ImageChops.difference(first, second).getbbox(): bad('a drag shows nothing')
if text() != old: bad('it was saved without being asked')
key('z', 'main'); still('4-one-undone'); key('s', 'main'); new = saved(old); lines = changed(old, new); now = places(new); print(lines)
if len(lines) != 1 or not re.match(rf'{one} = ', lines[0][1]) or new.count('\n') != old.count('\n'): bad('another line than that of the joint has changed')
for n, by in ((0, 32 / across), (1, -16 / down)):
    if abs(now[one][n] - was[one][n] - by) > 1.5 + 2 / abs(down): bad(f'{one} went from {was[one]} to {now[one]}, wanted {by}')
print(f'ok    {name}: two joints dragged, the second one undone, the first one saved: {was[one]} to {now[one]}')
end(); start(); i = still('5-opened-again'); at, across, down = seen(i)
if text() != new: bad('opening it changed the file')
drag(at(now[one]), (-20, 12)); still('6-dragged-again'); key('s', 'main'); mid = saved(new); then = places(mid)
if len(changed(new, mid)) != 1 or then[one] == now[one]: bad('it cannot be dragged from its new place')
new, now = mid, then
# A mere click keeps it in hand, new in alpha.23: before, it let go, and the arrow keys did nothing.
q = at(now[one]); move(*q); time.sleep(.6); button(True); time.sleep(.12); button(False); time.sleep(1); still('6-clicked')
for k, hold in (('right', None), ('right', None), ('right', None), ('down', None), ('up', 'shift')): key(k, hold)
still('7-arrows'); key('s', 'main'); last = saved(new); lines = changed(new, last); is_ = places(last)[one]; print(lines); side = 1 if across > 0 else -1
wanted = [now[one][0] + 3 * side, now[one][1] - 9]
if len(lines) != 1 or [round(v, 3) for v in is_] != [round(v, 3) for v in wanted]: bad(f'the arrow keys moved {one} from {now[one]} to {is_}, wanted {wanted}')
key('z', 'main'); time.sleep(1)
if p.poll() is not None: bad('the editor has ended')
if [f for f in os.listdir(settings) if 'crash' in f]: bad('it wrote down a crash')
end(); print(f'ok    {name}: opened again it lies where it was let go, and the arrow keys go the way they point on the screen{" on a drawing that faces left" if side < 0 else ""}: {now[one]} to {is_}')
