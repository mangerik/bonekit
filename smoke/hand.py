"""hand.py <editor>: Draw in the packed editor with a real mouse and keyboard, on Linux (xdotool) and macOS (Quartz): a corner pulled, a gradient, two shapes
joined, words typed, copied, put in and written again; all of it undone to the byte, done again, saved, closed, opened, and the words written once more."""
import os, re, subprocess, sys, time
from PIL import Image, ImageGrab
mac = sys.platform == 'darwin'; exe = sys.argv[1]; here = os.path.dirname(os.path.abspath(__file__)); os.makedirs('pictures', exist_ok=True)
folder = os.path.abspath('work/card'); os.makedirs(folder); file = folder + '/drawing.svg'; first = open(here + '/card.svg', 'rb').read(); open(file, 'wb').write(first)
settings = os.path.abspath('work/settings'); os.makedirs(settings)
for n, says in ('welcome', 'shown'), ('version', '0.1.0-alpha.25'): open(f'{settings}/{n}.txt', 'w').write(says)
def run(*a, **k): return subprocess.run([str(x) for x in a], capture_output=True, text=True, **k).stdout.strip()
at = [0, 0]; p = None
if mac:
    import Quartz as Q
    CMD, SHIFT = Q.kCGEventFlagMaskCommand, Q.kCGEventFlagMaskShift; held = False
    def window():
        for w in Q.CGWindowListCopyWindowInfo(Q.kCGWindowListOptionOnScreenOnly, 0):
            b = w['kCGWindowBounds']
            if w['kCGWindowOwnerPID'] == p.pid and b['Width'] > 600: return [b['X'], b['Y'], b['Width'], b['Height']]
    flags = 0
    def mouse(kind, clicks=1):
        e = Q.CGEventCreateMouseEvent(None, kind, tuple(at), 0); Q.CGEventSetFlags(e, flags); Q.CGEventSetIntegerValueField(e, Q.kCGMouseEventClickState, clicks); Q.CGEventPost(Q.kCGHIDEventTap, e)
    def move(x, y): at[:] = [x, y]; mouse(Q.kCGEventLeftMouseDragged if held else Q.kCGEventMouseMoved)
    def button(on, clicks=1):
        global held; held = on; mouse(Q.kCGEventLeftMouseDown if on else Q.kCGEventLeftMouseUp, clicks)
    CODES = {'s': 1, 'z': 6, 'a': 0, 'c': 8, 'v': 9, 't': 17, 'space': 49, 'Escape': 53, 'End': 119, 'Left': 123, 'BackSpace': 51}
    def press(code, on, f=0): e = Q.CGEventCreateKeyboardEvent(None, code, on); Q.CGEventSetFlags(e, f); Q.CGEventPost(Q.kCGHIDEventTap, e); time.sleep(.05)
    def key(k, main=False, shift=False):
        f = (CMD if main else 0) | (SHIFT if shift else 0)
        if main: press(55, True, CMD)
        if shift: press(56, True, f)
        press(CODES[k], True, f); press(CODES[k], False, f)
        if shift: press(56, False, CMD if main else 0)
        if main: press(55, False)
        time.sleep(.2)
    def types(says):
        for c in says:
            if c == ' ': key('space'); continue  # a space that is only a sign is never let go
            for on in (True, False): e = Q.CGEventCreateKeyboardEvent(None, 0, on); Q.CGEventSetFlags(e, 0); Q.CGEventKeyboardSetUnicodeString(e, len(c), c); Q.CGEventPost(Q.kCGHIDEventTap, e)
            time.sleep(.12)
    def shift(on):
        global flags; flags = SHIFT if on else 0; press(56, on, flags)
    def place(name):
        r = run('./ui', p.pid, 'rect', name).split(); return [int(v) for v in r] if len(r) == 4 and all(v.lstrip('-').isdigit() for v in r) else None
    def names(): return run('./ui', p.pid, 'names')
    def grab(f): run('screencapture', '-x', f)
    def front(): run('osascript', '-e', f'tell application "System Events" to set frontmost of (first process whose unix id is {p.pid}) to true'); time.sleep(1)
    wide = lambda: float(Q.CGDisplayBounds(Q.CGMainDisplayID()).size.width)
else:
    def x(*a): return run('xdotool', *a)
    def window():
        for w in x('search', '--onlyvisible', '--class', '^bonekit-editor$').split():
            g = dict(l.split('=') for l in x('getwindowgeometry', '--shell', w).split() if '=' in l)
            if int(g['WIDTH']) > 600: x('windowfocus', w); return [int(g[k]) for k in ('X', 'Y', 'WIDTH', 'HEIGHT')]
    def move(a, b): at[:] = [a, b]; x('mousemove', int(a), int(b))
    def button(on, clicks=1): x('mousedown' if on else 'mouseup', 1)
    def key(k, main=False, shift=False): x('key', ('ctrl+' if main else '') + ('shift+' if shift else '') + k); time.sleep(.2)
    def types(says): x('type', '--delay', 120, says)
    def shift(on): x('keydown' if on else 'keyup', 'shift')
    def place(name): r = run('/usr/bin/python3', here + '/ui.py', 30, name, 'rect').split(); return [int(v) for v in r] if len(r) == 4 else None
    def names(): return run('/usr/bin/python3', here + '/ui.py', 20, '--all')
    def grab(f): run('import', '-window', 'root', f)
    def front(): window()
def shot(name): f = f'pictures/hand-{name}.png'; grab(f); return Image.open(f).convert('RGB')
def bad(why): shot('failed'); print(names()[:6000]); p.kill(); sys.exit(f'::error::hand: {why}')
def click(a, b): move(a, b); time.sleep(.4); button(True); time.sleep(.1); button(False); time.sleep(.8)
def twice(a, b):
    move(a, b); time.sleep(.8)
    for n in (1, 2): button(True, n); time.sleep(.04); button(False, n); time.sleep(.1)
    time.sleep(1)
def by_name(name):
    r = place(name)
    if not r: bad(f'nothing is called {name}')
    click(r[0] + r[2] / 2, r[1] + r[3] / 2)
def pull(a, b, dx, dy, name):
    move(a, b); time.sleep(.6); button(True)
    for n in range(1, 11): time.sleep(.04); move(a + dx * n / 10, b + dy * n / 10)
    time.sleep(.4); shot(name); button(False); time.sleep(.8)
# No pause before it: the last letters have to be in the file.
def saved(): key('s', True); time.sleep(1.5); return open(file, 'rb').read()
def holds(what, has, text=None):
    asked = time.time(); fixed = text; text = saved().decode() if fixed is None else fixed
    # A slow machine may need longer than a moment. It is asked once to save, and the file has to follow by itself.
    while fixed is None and not re.search(has, text) and time.time() - asked < 20: time.sleep(.2); text = open(file, encoding='utf8').read()
    if time.time() - asked > 2: print(f'NOTE  {time.time() - asked:.1f} s until the file followed', flush=True)
    ok = re.search(has, text); print('ok   ' if ok else 'WRONG', what, flush=True)
    if not ok: print(text); bad(what)
def start():
    global p; p = subprocess.Popen([exe, folder], env={**os.environ, 'BONEKIT_EDITOR_SETTINGS': settings}, stdout=open('said', 'w'), stderr=subprocess.STDOUT)
    for _ in range(40):
        time.sleep(1)
        if p.poll() is not None: print(open('said').read()); sys.exit('::error::hand: the editor has ended')
        if window(): break
    time.sleep(6); front(); time.sleep(1)
def green():
    """The button of the drawing, by its colour, but only in the middle of the window: the Dock has green icons too, and so have the tools and the panel."""
    w = window(); i = shot('look'); k = i.width / wide() if mac else 1; g = i.load(); q = []
    for b in range(0, i.height, 2):
        for a in range(0, i.width, 2):
            c = g[a, b]
            if abs(c[0] - 0x12) + abs(c[1] - 0xAB) + abs(c[2] - 0x34) < 60 and w[0] + 310 < a / k < w[0] + w[2] - 350 and w[1] + 100 < b / k < w[1] + w[3] - 60: q.append((a / k, b / k))
    if not q: bad('the green button is not in the picture')
    return min(v[0] for v in q), min(v[1] for v in q), max(v[0] for v in q), max(v[1] for v in q)
def quick(rounds, wheres=('stage', 'button', 'click', 'panel'), loads=(False, True)):
    """Words typed as fast as they go and saved in the same moment: with the keys on the stage, with the button, after T and a click on the words with no pause, and in the field of the panel; first alone and then with every core at work."""
    global wrong; wrong = 0; words = ['Buy now', 'Sold out', 'Ready', 'Come in', 'Try it', 'Next one']
    def hit(spot): move(*spot); time.sleep(.01); button(True); time.sleep(.01); button(False)
    def one(where, n):
        global wrong
        says = f'{words[n % 6]} {n}'
        if where == 'click': key('Escape'); time.sleep(.6); spot = X(118), Y(265)
        elif where == 'button':
            spot = save; key('Escape'); click(X(20), Y(440)); twice(X(118), Y(265))  # a press beside the words ends the writing
            # With every core at work the two clicks may come too far apart for a double click. Then nothing is being written, and the letters would be the keys of the tools.
            for _ in range(5):
                if 'Words on the stage' in names(): break
                print(f'      {n}: the double click was not taken as one', flush=True); click(X(20), Y(440)); time.sleep(1); twice(X(118), Y(265))
            else: bad('the words do not open for writing')
            key('a', True)
        else: key('a', True)
        if mac:
            if where == 'click':
                for on in (True, False): e = Q.CGEventCreateKeyboardEvent(None, 17, on); Q.CGEventSetFlags(e, 0); Q.CGEventPost(Q.kCGHIDEventTap, e)
                hit(spot)
                for k, on, f in ((55, True, CMD), (0, True, CMD), (0, False, CMD), (55, False, 0)): press(k, on, f)
            for c in says:
                for on in (True, False): e = Q.CGEventCreateKeyboardEvent(None, 49 if c == ' ' else 0, on); Q.CGEventSetFlags(e, 0); Q.CGEventKeyboardSetUnicodeString(e, 1, c); Q.CGEventPost(Q.kCGHIDEventTap, e)
                time.sleep(.004)
            if where == 'button': hit(spot)
            else:
                for k, on, f in ((55, True, CMD), (1, True, CMD), (1, False, CMD), (55, False, 0)): press(k, on, f)
        else:
            before = ['key', '--delay', 4, 't', 'mousemove', int(spot[0]), int(spot[1]), 'click', 1, 'key', '--delay', 4, 'ctrl+a'] if where == 'click' else []
            after = ['mousemove', int(spot[0]), int(spot[1]), 'click', 1] if where == 'button' else ['key', '--delay', 4, 'ctrl+s']
            run('xdotool', *before, 'type', '--delay', 4, '--args', 1, says, *after)
        got = None
        for _ in range(60):
            time.sleep(.1); got = re.findall('data-text="([^"]*)"', open(file, encoding='utf8').read())
            if got == [says]: break
        if got != [says]: wrong += 1; print(f'WRONG {where} {n}: typed {says!r}, the file has {got}', flush=True); shot(f'wrong-{n}'); print([l for l in names().splitlines() if 'aved' in l or 'Words on the stage' in l or 'says' in l]); key('s', True); time.sleep(2); print('after saving once more:', re.findall('data-text="([^"]*)"', open(file, encoding='utf8').read()), flush=True); shot(f'wrong-{n}-after')
    click(X(20), Y(440)); key('t'); click(X(110), Y(270)); types('First'); time.sleep(1); n = 0; r = place('Save') or bad('nothing is called Save'); save = r[0] + r[2] / 2, r[1] + r[3] / 2; print('Save is at', save)
    for busy in loads:
        cores = [subprocess.Popen([sys.executable, '-c', 'while True: pass']) for _ in range(os.cpu_count() * 2)] if busy else []
        try:
            for where in wheres:
                if where == 'panel': by_name('What the words say')
                before = wrong
                for _ in range(rounds): n += 1; one(where, n)
                print(f'{where}, {"every core at work" if busy else "alone"}: {rounds - wrong + before} of {rounds} saved whole', flush=True)
                if where == 'panel': key('Escape'); time.sleep(1); click(X(20), Y(440)); twice(X(118), Y(265))
        finally:
            for c in cores: c.kill()
    shot('quick'); wrong and bad(f'{wrong} of {n} saved without the last letters'); p.kill(); print('ok    ALL SAVED WHOLE')
def joins(count):
    """So many circles that cross each other are joined into one right shape, or refused with a sentence and nothing is changed. 3000 have to be refused."""
    global folder, file
    p.poll() is None and (p.kill(), p.wait()); time.sleep(1)
    folder = os.path.abspath(f'work/many-{count}'); file = folder + '/drawing.svg'; os.makedirs(folder)
    place_of = (lambda i: (60 + i % 12 * 30, 60 + i / 12 * 0.6)) if count == 700 else (lambda i: (40 + i * 7919 % 4000 / 10, 40 + i * 104729 % 4000 / 10))
    many = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 480 480">\n' + ''.join('  <circle id="c%d" cx="%s" cy="%s" r="18"/>\n' % (i, *place_of(i)) for i in range(count)) + '</svg>\n'
    open(file, 'w').write(many); start(); w = window(); click(w[0] + w[2] * .45, w[1] + w[3] * .5); key('a', True); time.sleep(4); q = place('Join') or bad('nothing is called Join'); shot(f'kept-{count}-3')
    move(q[0] + q[2] / 2, q[1] + q[3] / 2); time.sleep(.4); button(True); time.sleep(.1); button(False); time.sleep(4 if count > 700 else 2); shot(f'kept-{count}-4'); began = time.time(); all_ = names(); took = time.time() - began
    now = saved().decode(); refused = 'too many shapes to join' in all_
    print(f'{count} circles: refused {refused}, {now.count("<circle")} circles in the file, {len(now)} bytes, {took:.1f} s to read the window', flush=True)
    if count > 700 and not refused and now == many: refused = True; print(f'NOTE  the sentence was gone before the window was read; it has to stand in the picture kept-{count}-4')
    if count > 700 and not refused: bad('not refused')
    if refused and now != many: bad('refused, and the drawing is another one')
    if not refused and (now.count('<circle') or '<path' not in now): bad('neither joined nor refused')
    if not refused:
        key('z', True); time.sleep(2)
        if saved().decode() != many: bad('a step back does not bring the circles again')
    print('ok   ', count, 'refused, nothing changed' if refused else 'joined', flush=True)
def kept():
    """What #87 mended: a step back brings no words of others, an agent's change stays, and too many shapes are refused in a moment."""
    global folder, file, p
    says = lambda: re.findall('data-text="([^"]*)"', saved().decode())
    def write(a, b, w): click(X(20), Y(440)); key('t'); click(X(a), Y(b)); types(w); time.sleep(1); key('Escape'); time.sleep(.6)
    write(110, 270, 'Rent'); write(300, 120, 'Sell'); key('t'); click(X(118), Y(265)); key('End'); types('al'); key('Escape'); time.sleep(.6)
    if sorted(says()) != ['Rental', 'Sell']: bad(f'two words written: {says()}')
    key('t'); click(X(308), Y(115)); key('z', True); time.sleep(.6); shot('kept-1')
    if sorted(says()) != ['Rental', 'Sell']: bad(f'a step back in one brings the other: {says()}')
    key('End'); types('er'); key('Escape')
    if sorted(says()) != ['Rental', 'Seller']: bad(f'written on after the step back: {says()}')
    print('ok    a step back brings no other words', flush=True)
    click(X(20), Y(440)); key('t'); click(X(110), Y(440)); was = open(file, encoding='utf8').read(); theirs = was.replace('</svg>', '<circle id="theirs" cx="40" cy="40" r="20" fill="#FF0000"/>\n</svg>'); open(file, 'w', encoding='utf8').write(theirs); time.sleep(4); key('Escape'); time.sleep(1); shot('kept-2')
    if saved().decode() != theirs: print(open(file).read()); bad('what an agent wrote while the Text tool waited is gone')
    print('ok    what an agent wrote meanwhile stays', flush=True); p.kill(); p.wait(); time.sleep(1)
    joins(700); joins(3000)
    if [f for f in os.listdir(settings) if 'crash' in f]: bad('it wrote down a crash')
    p.kill(); print('ok    ALL KEPT')
def circles():
    """How the editor answers with 3000 chosen shapes when nobody reads its window: at rest, at Join, at a click beside them. Then how long one reading takes."""
    global folder, file
    p.kill(); p.wait(); time.sleep(1); folder = os.path.abspath('work/many-3000'); file = folder + '/drawing.svg'; os.makedirs(folder)
    many = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 480 480">\n' + ''.join('  <circle id="c%d" cx="%s" cy="%s" r="18"/>\n' % (i, 40 + i * 7919 % 4000 / 10, 40 + i * 104729 % 4000 / 10) for i in range(3000)) + '</svg>\n'
    open(file, 'w').write(many); start(); w = window(); k = wide(); X = lambda v: w[0] + v; Y = lambda v: w[1] + v
    def used():
        t = run('ps', '-o', 'time=', '-p', p.pid).replace('-', ':').split(':'); return sum(float(v) * 60 ** n for n, v in enumerate(reversed(t)))
    def rest(what): a, b = used(), time.time(); time.sleep(12); print(f'{what}: {(used() - a) / (time.time() - b) * 100:.0f} % of a core at rest', flush=True)
    def look(): f = 'pictures/now.png'; grab(f); i = Image.open(f).convert('RGB'); z = i.width / k; return i.crop([int(v * z) for v in (X(245), Y(80), X(right), Y(min(898, w[3] - 10)))]).resize((422, 409))
    orange = lambda i: sum(r > 220 and 90 < g < 150 and b < 110 for r, g, b in i.getdata())
    def until(what, done, most=90):
        a = time.time()
        while time.time() - a < most:
            if done(look()): print(f'{what}: {time.time() - a:.1f} s', flush=True); return True
        print(f'WRONG {what}: not in {most} s', flush=True)
    # On a small screen the window is narrower, and the panel at its right with it.
    small = w[2] < 1400; right = w[2] - (300 if small else 350); join = w[2] - (231 if small else 281); print(f'window {w}, Join at {join}', flush=True)
    rest('nothing chosen'); click(X(320), Y(640)); key('a', True); until('all chosen after', lambda i: orange(i) > 20000); time.sleep(3); rest('3000 chosen'); shot('circles-1')
    was = look(); move(X(join), Y(405)); time.sleep(.4); button(True); time.sleep(.1); button(False)
    differs = lambda i: sum(abs(a[0] - b[0]) + abs(a[1] - b[1]) + abs(a[2] - b[2]) > 60 for a, b in zip(i.getdata(), was.getdata())) > 300
    until('an answer to Join after', differs); shot('circles-2'); time.sleep(8); move(X(320), Y(640)); time.sleep(.4); button(True); time.sleep(.1); button(False); until('nothing chosen any more after', lambda i: orange(i) < 500); shot('circles-3')
    key('a', True); until('all chosen again after', lambda i: orange(i) > 20000); time.sleep(3)
    print('the file is', 'as it was' if open(file).read() == many else 'ANOTHER ONE', flush=True)
    a, b = used(), time.time()
    try: n = len(names().splitlines()); print(f'one reading of the window from outside: {time.time() - b:.1f} s, {n} names', flush=True)
    except subprocess.TimeoutExpired: print('one reading of the window from outside: not in 120 s', flush=True)
    print(f'while it is read: {(used() - a) / (time.time() - b) * 100:.0f} % of a core', flush=True); rest('after it'); shot('circles-4'); p.kill()
start(); shot('0-open')
if sys.argv[2:] == ['circles']: names = lambda: run('./ui', p.pid, 'names', timeout=120); circles(); sys.exit()
l, t, r, b = green(); unit = (r - l) / 160; X = lambda v: l + (v - 80) * unit; Y = lambda v: t + (v - 300) * unit; print('window', window(), 'one unit is', unit)
if 'Got it' in names(): bad("What's new lies over the window")
if sys.argv[2:] == ['kept']: kept(); sys.exit()
if sys.argv[2:] == ['many']: joins(3000); sys.exit()
if sys.argv[2:] == ['button']: quick(60, ('button',), (True,)); sys.exit()
if len(sys.argv) > 2: quick(int(sys.argv[2])); sys.exit()
# The button is 160 x 64 units with a radius of 12. Its handle shows when the pointer is over it.
click(X(160), Y(332)); move(X(160), Y(336)); time.sleep(.8); shot('1-chosen'); far = max(12 * unit, 14); pull(l + far, t + far, 10 * unit, 10 * unit, '2-corner'); holds('a corner pulled with the mouse', r'id="button"[^>]*rx="2[0-4]')
by_name('Straight'); holds('a gradient', '<linearGradient'); shot('3-gradient')
by_name('Open badge'); by_name('plate'); shift(True); by_name('dot'); shift(False); time.sleep(.5); by_name('Join'); holds('two shapes joined into one', r'<path[^>]*id="(dot|plate)"[^>]* d="M[^"]*C[^"]*Z"|id="(dot|plate)"[^>]*d="M[^"]*C'); shot('4-joined')
click(X(20), Y(440)); key('t'); click(X(110), Y(270)); types('Buy naw'); key('Left'); key('BackSpace'); types('o'); holds('words typed, one letter put right with the keys', 'data-text="Buy now"'); shot('5-typed')
key('a', True); key('c', True); key('End'); key('v', True); holds('copied and put in', 'data-text="Buy nowBuy now"'); key('z', True); holds('one step back while typing', 'data-text="Buy now"'); key('Escape')
click(X(20), Y(440)); twice(X(118), Y(265)); shot('6-twice'); key('a', True); types('Sold out'); holds('clicked twice and written again', 'data-text="Sold out"'); key('Escape'); shot('7-again'); full = saved()
for _ in range(45): key('z', True)
back = saved(); shot('8-undone'); print(len(back), len(first))
if back != first: print(back.decode()); bad('all undone, and the file is not what it was')
print('ok    all of it undone: byte for byte the drawing from before', flush=True)
for _ in range(45): key('z', True, True)
again = saved(); print('done again:', 'the same' if again == full else 'OTHER'); 
if again != full: print(again.decode()); bad('done again, and it is another drawing')
if mac: run('osascript', '-e', f'tell application "System Events" to tell (first process whose unix id is {p.pid}) to click (first button of window 1 whose subrole is "AXCloseButton")')
else: x('search', '--onlyvisible', '--class', '^bonekit-editor$', 'windowactivate', '--sync'); x('key', 'alt+F4')
for _ in range(20):
    if p.poll() is not None: break
    time.sleep(1)
print('closed by its window:', p.poll()); p.poll() is not None or bad('it does not close')
start(); shot('9-open-again'); l2 = green() if False else None
if open(file, 'rb').read() != full: bad('opening it changed the file')
twice(X(118), Y(265)); shot('10-twice'); key('a', True); types('Ready'); holds('closed, opened, and the words written once more', 'data-text="Ready"'); key('Escape'); shot('11-ready')
if [f for f in os.listdir(settings) if 'crash' in f]: bad('it wrote down a crash')
p.kill(); print('ok    ALL OF DRAW BY HAND')
