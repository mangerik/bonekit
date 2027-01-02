"""moves.py <editor> <cat | leaf | new | small | unsaved | old <bonekit of an older version>>: Add a movement in the packed editor with a real mouse and real keys, on Windows, Linux (xdotool) and macOS (Quartz).
cat: a character with arms. A card is pressed, taken back, pressed again, the arm, the size and the speed are changed, saved, closed and opened.
leaf: a plain drawing. Its arms are shown first. Both: chosen, typed and saved as fast as it goes.
new: nobody was here before, from the welcome to the first movement. small: the same as cat in the smallest window, without the fast part.
unsaved: in the smallest window, while another program holds the file: the line with the reason, Try again, and then it is saved.
touched: comments in the clip whose arm, size and speed are changed, and a card that is pressed right after the file has changed.
speed: how many pictures a second a card and the stage get, and how soon the window answers, with the wall open and without.
face...: angry, laugh, sneeze and dizzy, and Show me the face, see faces.py.
old: characters that the public program of an older version has made open unchanged and take a movement."""
import os, re, shutil, subprocess, sys, time
from PIL import Image, ImageGrab
mac, win = sys.platform == 'darwin', sys.platform == 'win32'
exe, what = sys.argv[1:3]; here = os.path.dirname(os.path.abspath(__file__)); os.makedirs('pictures', exist_ok=True)
folder = os.path.abspath(f'work/{what}'); settings = os.path.abspath(f'work/settings-{what}'); os.makedirs(settings)
small = what in ('small', 'unsaved', 'facesmall')
if what == 'new': folder = os.path.expanduser('~/Bonekit/kirana')
elif what == 'old': pass
elif what not in ('leaf', 'faceleaf', 'facenew', 'faceless', 'facesmall'): shutil.copytree(f"{here}/../characters/{dict(speed='kirana', facehero='kirana', facequick='gupala').get(what, '_mascot')}", folder)
else: os.makedirs(folder); shutil.copy(here + '/leaf.svg', folder + '/drawing.svg')
version = re.search('^VERSION=(.*)', open(here + '/config').read(), re.M)[1]
for n, says in ('welcome', 'shown'), ('version', version): what in ('new', 'facenew') or open(f'{settings}/{n}.txt', 'w').write(says)
def run(*a, **k): return subprocess.run([str(x) for x in a], capture_output=True, text=True, **k).stdout.strip()
def read(name):
    # In the moment in which a file is replaced, Windows lets nobody open it.
    for _ in range(100):
        try: return open(f'{folder}/{name}', 'rb').read()
        except FileNotFoundError: return b''
        except PermissionError: time.sleep(.02)
def both(): return read('character.toml'), read('drawing.svg')
at = [0, 0]; p = None; wrong = 0
if win:
    import ctypes, pyautogui as g, uiautomation as ui
    from ctypes import wintypes as t
    u = ctypes.windll.user32; g.PAUSE = 0; g.FAILSAFE = False; ui.SetGlobalSearchTimeout(1)
    def handle():
        found = []
        def each(h, _):
            q = t.DWORD(); u.GetWindowThreadProcessId(h, ctypes.byref(q)); name = ctypes.create_unicode_buffer(200); u.GetClassNameW(h, name, 200)
            if q.value == p.pid and u.IsWindowVisible(h) and not u.GetWindow(h, 4) and not name.value.startswith('Winit'): found.append(h)
            return True
        u.EnumWindows(ctypes.WINFUNCTYPE(ctypes.c_bool, t.HWND, t.LPARAM)(each), 0); return found[0] if found else None
    def window():
        h = handle(); r = t.RECT()
        if h and u.GetWindowRect(h, ctypes.byref(r)) and r.right - r.left > 600: return [r.left, r.top, r.right - r.left, r.bottom - r.top]
    def move(a, b): at[:] = [a, b]; g.moveTo(int(a), int(b), _pause=False)
    def button(on): (g.mouseDown if on else g.mouseUp)(_pause=False)
    def chord(k, main, shift):
        keys = ['ctrl'] * main + ['shift'] * shift + [{'Escape': 'esc'}.get(k, k)]
        for x in keys: g.keyDown(x, _pause=False)
        for x in reversed(keys): g.keyUp(x, _pause=False)
    def types(says, gap): g.write(says, interval=gap)
    def all_():
        h = handle()
        for c, _ in ui.WalkControl(ui.ControlFromHandle(h), maxDepth=40) if h else ():
            try: r = c.BoundingRectangle; yield c.Name or '', [r.left, r.top, r.right - r.left, r.bottom - r.top]
            except Exception: continue
    def front():
        h = handle(); u.ShowWindow(h, 9 if small else 3); u.SetForegroundWindow(h)
        if small:
            # As a person does it: the corner is dragged as far as it goes. MoveWindow alone would go below the smallest size.
            u.MoveWindow(h, 10, 10, 1005, 705, True); time.sleep(1); r = t.RECT(); u.GetWindowRect(h, ctypes.byref(r)); move(r.right - 9, r.bottom - 9); time.sleep(.5); button(True); time.sleep(.3)
            for i in range(1, 13): move(r.right - 9 - i * 50, r.bottom - 9 - i * 35); time.sleep(.05)
            button(False)
        time.sleep(1)
    def close(): u.PostMessageW(handle(), 0x10, 0, 0)
    def grab(f): ImageGrab.grab().save(f)
    def wheel(n): g.scroll(n * 120, _pause=False)
elif mac:
    import Quartz as Q
    CMD, SHIFT = Q.kCGEventFlagMaskCommand, Q.kCGEventFlagMaskShift; held = False
    def window():
        for w in Q.CGWindowListCopyWindowInfo(Q.kCGWindowListOptionOnScreenOnly, 0):
            b = w['kCGWindowBounds']
            if w['kCGWindowOwnerPID'] == p.pid and b['Width'] > 600: return [b['X'], b['Y'], b['Width'], b['Height']]
    def mouse(kind): e = Q.CGEventCreateMouseEvent(None, kind, tuple(at), 0); Q.CGEventSetFlags(e, 0); Q.CGEventSetIntegerValueField(e, Q.kCGMouseEventClickState, 1); Q.CGEventPost(Q.kCGHIDEventTap, e)
    def move(x, y): at[:] = [x, y]; mouse(Q.kCGEventLeftMouseDragged if held else Q.kCGEventMouseMoved)
    def button(on): global held; held = on; mouse(Q.kCGEventLeftMouseDown if on else Q.kCGEventLeftMouseUp)
    CODES = {'s': 1, 'z': 6, 'a': 0, 't': 17, 'Escape': 53}
    def press(code, on, f=0): e = Q.CGEventCreateKeyboardEvent(None, code, on); Q.CGEventSetFlags(e, f); Q.CGEventPost(Q.kCGHIDEventTap, e); time.sleep(.01)
    def chord(k, main, shift):
        f = (CMD if main else 0) | (SHIFT if shift else 0)
        if main: press(55, True, CMD)
        if shift: press(56, True, f)
        press(CODES[k], True, f); press(CODES[k], False, f)
        if shift: press(56, False, CMD if main else 0)
        if main: press(55, False)
    def types(says, gap):
        for c in says:
            for on in (True, False): e = Q.CGEventCreateKeyboardEvent(None, 49 if c == ' ' else 0, on); Q.CGEventSetFlags(e, 0); Q.CGEventKeyboardSetUnicodeString(e, 1, c); Q.CGEventPost(Q.kCGHIDEventTap, e)
            time.sleep(gap)
    def all_():
        for l in run('./ui', p.pid, 'rects').splitlines():
            v = l.split('\t')
            if len(v) == 6: yield v[1], [int(n) for n in v[2:]]
    def grab(f): run('screencapture', '-x', f)
    def wheel(n): Q.CGEventPost(Q.kCGHIDEventTap, Q.CGEventCreateScrollWheelEvent(None, Q.kCGScrollEventUnitLine, 1, n))
    def front(): run('osascript', '-e', f'tell application "System Events" to set frontmost of (first process whose unix id is {p.pid}) to true'); small and run('osascript', '-e', f'tell application "System Events" to tell window 1 of (first process whose unix id is {p.pid})\nset position to {{20, 40}}\nset size to {{300, 300}}\nend tell'); time.sleep(1)
    def close(): run('osascript', '-e', f'tell application "System Events" to tell (first process whose unix id is {p.pid}) to click (first button of window 1 whose subrole is "AXCloseButton")')
else:
    def x(*a): return run('xdotool', *a)
    def window():
        for w in x('search', '--onlyvisible', '--class', '^bonekit-editor$').split():
            g = dict(l.split('=') for l in x('getwindowgeometry', '--shell', w).split() if '=' in l)
            if int(g['WIDTH']) > 600: x('windowfocus', w); return [int(g[k]) for k in ('X', 'Y', 'WIDTH', 'HEIGHT')]
    def move(a, b): at[:] = [a, b]; x('mousemove', int(a), int(b))
    def button(on): x('mousedown' if on else 'mouseup', 1)
    def chord(k, main, shift): x('key', '--delay', 4, ('ctrl+' if main else '') + ('shift+' if shift else '') + k)
    def types(says, gap): x('type', '--delay', int(gap * 1000), says)
    def all_():
        for l in run('/usr/bin/python3', here + '/ui.py', 30, '--rects').splitlines():
            v = l.split('\t')
            if len(v) == 5: yield v[0], [int(n) for n in v[1:]]
    def grab(f): run('import', '-window', 'root', f)
    def wheel(n): x('click', '--repeat', abs(n), 5 if n < 0 else 4)
    def front():
        window()
        if small: w = x('search', '--onlyvisible', '--class', '^bonekit-editor$').split()[-1]; x('windowsize', '--sync', w, 960, 634); time.sleep(1)
    def close(): x('search', '--onlyvisible', '--class', '^bonekit-editor$', 'windowactivate', '--sync'); x('key', 'alt+F4')
def key(k, main=False, shift=False): chord(k, main, shift); time.sleep(.25)
def shot(name): grab(f'pictures/{what}-{name}.png')
def bad(why): shot('failed'); print('\n'.join(f'{n} {r}' for n, r in all_())[:7000]); print(open(f'said-{what}').read()); p.kill(); sys.exit(f'::error::{what}: {why}')
def ok(says, yes=True):
    print('ok   ' if yes else 'WRONG', says, flush=True)
    if not yes: print(read('character.toml').decode()[-2500:]); bad(says)
def place(name, most=60):
    end = time.time() + most
    while True:
        # The movements and the layers at the left may have the same name as what is pressed on the stage.
        for n, r in all_():
            if (n == name if isinstance(name, str) else name.search(n)) and r[2] > 0: return r
        if time.time() > end: bad(f'nothing is called {name}')
        time.sleep(.3)
def there(name): return any(n == name for n, _ in all_())
def hit(spot): move(*spot); time.sleep(.01); button(True); time.sleep(.01); button(False)
def click(a, b): move(a, b); time.sleep(.4); button(True); time.sleep(.1); button(False); time.sleep(.8)
def middle(r): return r[0] + r[2] / 2, r[1] + r[3] / 2
def card(name):
    """The cards of a game character begin below what it has already: the wall is scrolled until the whole card is in sight."""
    global rolled
    for rolled in range(20):
        r = None
        while r != place(name): r = place(name); time.sleep(.4)  # it still glides
        w = window(); low = r[1] + r[3] > w[1] + w[3] - 6
        if not low and r[1] > w[1] + 150: return r
        move(w[0] + w[2] * .6, w[1] + w[3] * .6); time.sleep(.2); wheel(-2 if low else 2); time.sleep(.6)
    bad(f'{name} does not come into sight')
def by_name(name): click(*middle(card(name) if isinstance(name, str) and name.startswith(('Add ', 'Show me the face')) and name != 'Add a movement' else place(name)))
def in_list(name):
    """The list of movements may be longer than its place: it is scrolled until the row is above the bones."""
    for _ in range(12):
        r = None
        while r != place(name): r = place(name); time.sleep(.5)  # it still glides
        end = place('bone root'); top = place('Add a movement')
        if top[1] + top[3] < r[1] and r[1] + r[3] <= end[1] - 36: return click(*middle(r))
        move(top[0] + 60, top[1] + 90); wheel(-2); time.sleep(.6)
    bad(f'{name} does not come into its list')
def until(done, most=20):
    end = time.time() + most
    while time.time() < end:
        if done(): return True
        time.sleep(.1)
    return done()
def saved(): key('s', True); time.sleep(1.5); return both()
clips = lambda b: re.findall(r'^\[clip\.(\w+)\]', b[0].decode(), re.M)
def start():
    global p; p = subprocess.Popen([exe] + [folder] * (what != 'new'), env={**os.environ, 'BONEKIT_EDITOR_SETTINGS': settings}, stdout=open(f'said-{what}', 'w'), stderr=subprocess.STDOUT)
    if not until(lambda: p.poll() is not None or window(), 60) or p.poll() is not None: bad('the editor has not come')
    time.sleep(6); front(); time.sleep(2); print('window', window(), flush=True)
def wall():
    by_name('Add a movement'); began = time.time(); place('Add Wave'); print(f'the wall was there after {time.time() - began:.1f} s', flush=True); time.sleep(1)
words = lambda: re.findall('data-text="([^"]*)"', read('drawing.svg').decode())
def typing(rounds, gap=0, how=None, watch=None):
    by_name('Draw'); time.sleep(1); w = window(); spot = w[0] + w[2] * .42, w[1] + w[3] * .85; key('t'); click(*spot); types('First', .1); time.sleep(1); shot('7-typed'); fails = 0
    for i in range(rounds):
        says = f'{["Buy now", "Sold out", "Ready", "Come in"][i % 4]} {i}'; began = time.time(); how(says) if how else (chord('a', True, False), types(says, .004), time.sleep(gap), chord('s', True, False)); took = time.time() - began
        if watch == 'stat':
            # Nobody opens the file until it had time to be written: on Windows a file that somebody reads cannot be replaced.
            time.sleep(.6)
        if not until(lambda: words() == [says], 5):
            fails += 1; now = [n for n, _ in all_() if n in ('Save', says) or 'aved' in n]; print(f'WRONG round {i}: typed {says!r} in {took:.3f} s, the file has {words()}; the window: {now}', flush=True); shot(f'typed-{i}'); chord('s', True, False); print('       after Ctrl+S once more:', until(lambda: words() == [says], 5), flush=True)
    return fails
def smallest():
    w = window(); print('the smallest window:', w, flush=True); ok('it is the smallest one', w[2] < 1100 and w[3] < 760)
def inside(name):
    r, w = place(name), window(); ok(f'{name!r} lies inside of the window', w[0] - 1 <= r[0] and r[0] + r[2] <= w[0] + w[2] + 1 and w[1] - 1 <= r[1] and r[1] + r[3] <= w[1] + w[3] + 1); return r
def ends(): ok('no crash was written down', not [f for f in os.listdir(settings) if 'crash' in f]); p.kill(); print('ok    ALL OF', what); sys.exit(0)
if what == 'new':
    if os.path.exists(folder): sys.exit('somebody was here before')
    start(); shot('0-welcome'); began = time.time()
    for name in 'Get started', 'Continue', 'Continue', 'Kirana', 'Open Kirana': by_name(name); time.sleep(2)
    ok('her folder is there', until(lambda: os.path.exists(folder + '/character.toml'))); first = both(); time.sleep(3); shot('1-open')
    wall(); shot('2-wall'); by_name('Add Wave'); time.sleep(2); shot('3-came'); one = saved()
    ok('a new person has the first movement', len(clips(one)) == len(clips(first)) + 1); print(f'from the welcome to the first movement: {time.time() - began:.0f} s, with the waits of this trial'); ends()
if what == 'old':
    for kind in 'mascot', 'hero':
        folder = os.path.abspath(f'work/old-{kind}'); print(run(sys.argv[3], '--version'), run(sys.argv[3], 'new', folder, *(['--mascot'] if kind == 'mascot' else []))[:200], flush=True)
        built = run(sys.argv[3], 'build', folder, '-o', f'work/before-{kind}'); first = both(); ok(f'{kind}: the older version has made it', len(first[0]) > 100 and len(first[1]) > 100)
        start(); shot(f'{kind}-0-open'); ok(f'{kind}: opening changes nothing', both() == first)
        wall(); shot(f'{kind}-1-wall'); by_name('Add Cheer' if kind == 'hero' else 'Add Nod'); time.sleep(2); one = saved(); shot(f'{kind}-2-came')
        ok(f'{kind}: it takes a movement, and nothing else changes', len(clips(one)) == len(clips(first)) + 1 and one[1] == first[1] and all(l in one[0].splitlines() for l in first[0].splitlines()))
        close(); ok(f'{kind}: it closes', until(lambda: p.poll() is not None, 40)); start(); ok(f'{kind}: opened again it is the same', both() == one); p.kill(); p.wait()
    print('ok    ALL OF old'); sys.exit(0)
start(); first = both(); shot('0-open')
if what.startswith('face'): exec(compile(open(here + '/faces.py', encoding='utf8').read(), 'faces.py', 'exec'))
if what == 'speed':
    import hashlib, statistics as st
    def pictures(r, seconds=6):
        # How often what lies in this place changes, looked at as often as the system gives a picture of it.
        box = [int(r[0] + r[2] * .2), int(r[1] + r[3] * .2), int(r[0] + r[2] * .8), int(r[1] + r[3] * .8)]; end = time.time() + seconds; last = None; n = looks = 0
        while time.time() < end: now = hashlib.md5(ImageGrab.grab(box).tobytes()).digest(); looks += 1; n += now != last; last = now
        return round(n / seconds, 1), round(looks / seconds, 1)
    def answers():
        # From a press on the keyboard to another picture of the window: the tab Draw and back.
        out = []
        for name in ('Draw', 'Design') * 5:
            spot = middle(place(name)); move(*spot); time.sleep(.6); w = window(); box = [int(w[0] + w[2] * .8), int(w[1] + 80), int(w[0] + w[2] - 10), int(w[1] + w[3] * .7)]; was = ImageGrab.grab(box).tobytes(); began = time.time(); hit(spot)
            while ImageGrab.grab(box).tobytes() == was and time.time() - began < 5: pass
            out.append(time.time() - began); time.sleep(.6)
        return f'{st.median(out) * 1000:.0f} ms, at most {max(out) * 1000:.0f} ms'
    w = window(); stage = [w[0] + w[2] * .3, w[1] + w[3] * .3, w[2] * .3, w[3] * .4]; plain = pictures(stage); print('the stage without the wall, pictures a second and looks a second:', plain, '; the window answers after', answers(), flush=True); by_name('Watch'); time.sleep(1)
    wall(); card_ = card('Add Wave'); move(*middle(card_)); time.sleep(1.5); there_ = pictures(card_); shot('1-wall'); print('the card that is pointed at:', there_, flush=True)
    began = time.time(); hit(middle(card_)); until(lambda: any('wave' == n.lower() for n, _ in all_()), 15); print(f'the movement stands in the list {time.time() - began:.1f} s after the press', flush=True); time.sleep(2); shot('2-came')
    ok('a card moves, and no less often than half of the stage', there_[0] >= 3 and there_[0] >= plain[0] / 2); ok('the movement came', until(lambda: len(clips(saved())) == len(clips(first)) + 1, 10)); ends()
if small: smallest()
if what == 'unsaved':
    import stat
    f = folder + '/character.toml'
    class Held:
        # Windows lets nobody replace a file that somebody reads. Elsewhere a folder that cannot be written does the same.
        def __enter__(self): self.f = open(f, 'rb') if win else os.chmod(folder, 0o555)
        def __exit__(self, *_): self.f.close() if win else os.chmod(folder, 0o755)
    why = re.compile(r'^character\.toml cannot be saved: .*still in this window'); wall(); by_name('Add Wave'); time.sleep(2)
    with Held():
        key('s', True); time.sleep(3); shot('1-why'); r = place(why, 10); w = window(); print('the line:', [n for n, _ in all_() if why.search(n)][:1], r, flush=True)
        ok('the line stands below the tabs, all of it in the window', r[2] > 300 and w[0] <= r[0] and r[0] + r[2] <= w[0] + w[2] and r[1] - w[1] < 170); again = inside('Try again'); inside('Dismiss')
        ok('it does not lie below its button', r[0] + r[2] <= again[0] + 1); ok('nothing is written', both() == first); by_name('Try again'); time.sleep(2); ok('the line is still there', any(why.search(n) for n, _ in all_()))
        close(); time.sleep(3); shot('2-closes'); ok('the window asks before it closes', p.poll() is None)
        if there('Save'): by_name('Save'); time.sleep(3)
        ok('and stays while it cannot be saved', p.poll() is None and both() == first); shot('3-stays'); key('Escape')
    by_name('Try again'); ok('then it is saved', until(lambda: len(clips(both())) == len(clips(first)) + 1)); time.sleep(1); ok('and the line is gone', not there('Try again')); shot('4-saved')
    # A scanner holds it for a moment only: nobody hears of it.
    import threading
    by_name('Big'); r = []; held = Held()
    with held: timer = threading.Timer(.25, lambda: held.__exit__()) if win else None; timer and timer.start(); key('s', True); time.sleep(1.5) if win else None
    win or key('s', True); time.sleep(1.5); ok('held for a quarter of a second it is saved all the same', both()[0] != first[0] and not there('Try again')); ends()
if what == 'small':
    wall(); shot('1-wall'); [inside(n) for n in ('Add Wave',)]; by_name('Add Wave'); time.sleep(2); shot('2-came'); one = saved(); ok('one press gives a movement', len(clips(one)) == len(clips(first)) + 1)
    for name in 'Left', 'Right', 'Big', 'Quick': inside(name); by_name(name)
    chosen = saved(); ok('the choices can be reached and change it', chosen != one); shot('3-chosen')
    for _ in range(12): key('z', True)
    ok('all of it undone, to the byte', saved() == first); ends()
if what == 'touched':
    f = folder + '/character.toml'
    def put(text): open(f + '.new', 'wb').write(text); os.replace(f + '.new', f)
    wall(); by_name('Add Wobble'); time.sleep(2); by_name('Add a movement') if there('Add Nod') else None; by_name('Quick'); one = saved()[0]; head = one.index(b'[clip.wobble]'); line = one.index(b'\n', head)
    with_words = one[:line] + b'\n# my own words in it' + one[line:].rstrip() + b'\n\n# and some above the next one\n[clip.mine]\nlength = 1\nbody = [[0, 0], [0.5, 4], [1, 0]]\n'; put(with_words); time.sleep(3); in_list('wobble'); by_name('Design'); time.sleep(1); shot('1-words')
    notes = b'# my own words in it', b'# and some above the next one\n[clip.mine]'
    for name in 'Calm', 'Big', 'Small', 'Quick':
        before = read('character.toml'); by_name(name); now = saved()[0]; ok(f'{name}: changed, and the comments are still there', now != before and all(n in now for n in notes))
    by_name('Normal'); shot('2-changed'); back = saved()[0]; import difflib; print('\n'.join(difflib.unified_diff(with_words.decode().splitlines(), back.decode().splitlines(), 'before', 'back', lineterm='', n=1)), flush=True); ok('back at the first choice the same to the byte, with a comment below the heading and one above the next clip', back == with_words)
    good = asked = 0; rounds = 12
    for i in range(rounds):
        wall() if not there('Add Nod') else None; spot = middle(card('Add Nod')); move(*spot); time.sleep(.5); base = read('character.toml'); changed = f'# from elsewhere {i}\n'.encode() + base; put(changed); time.sleep([0, .05, .1, .2, .3, .5][i % 6]); hit(spot); time.sleep(3)
        # Pressed before the window has read the change: both are there, so the person is asked, and each answer has to hold what it says.
        question = any(n.startswith('Two versions of character.toml') for n, _ in all_())
        if question:
            asked += 1; still = read('character.toml') == changed; keep = asked % 2 == 1; by_name('Keep mine' if keep else 'Take the file'); now = saved()[0]; fine = still and (now.count(b'[clip.nod') == changed.count(b'[clip.nod') + 1 if keep else now == changed); good += fine; print(f'      round {i}: the question came, {"Keep mine" if keep else "Take the file"}:', 'as it says' if fine else 'WRONG', flush=True); continue
        now = saved()[0]; fine = now.startswith(changed.rstrip()) and now.count(b'[clip.nod') == changed.count(b'[clip.nod') + 1; good += fine
        if not fine: print(f'WRONG round {i}: the change from outside is there {now.startswith(changed.rstrip())}, clips named nod {changed.count(b"[clip.nod")} -> {now.count(b"[clip.nod")}', flush=True); shot(f'round-{i}')
    shot('3-after'); ok(f'{good} of {rounds} presses right after a change counted or were asked about, and nothing went without a question', good == rounds); ends()
if len(sys.argv) > 3:
    mode, rounds = sys.argv[3], int(sys.argv[4])
    if 'moves' in mode: wall(); by_name('Add Wobble'); time.sleep(2); saved()
    import pyautogui, ctypes
    def pressing(says):
        # The same keys through the older call and with pauses, to tell a lost key from a lost command.
        g.hotkey('ctrl', 'a', interval=.02); g.write(says, interval=.004); g.keyDown('ctrl'); time.sleep(.02); g.keyDown('s'); time.sleep(.02); g.keyUp('s'); time.sleep(.02); g.keyUp('ctrl')
    if 'reader' in mode:
        import threading
        def reads():
            # As a scanner does it: opened, held for a moment, let go.
            while True:
                try:
                    with open(f'{folder}/drawing.svg', 'rb') as f: f.read(); time.sleep(.03)
                except OSError: pass
                time.sleep(.03)
        threading.Thread(target=reads, daemon=True).start()
    f = typing(rounds, how=pressing if 'slow' in mode else None, watch='stat' if 'stat' in mode else None); print(f'{mode}: {rounds - f} of {rounds} saved whole'); p.kill(); sys.exit(f > 0)
if there('Got it'): bad("What's new lies over the window")
if what == 'leaf':
    wall(); shot('1-wall'); by_name('Show me the arm'); time.sleep(1); shot('2-show')
    r = place('near'); click(r[0] + r[2] * .85, r[1] + r[3] * .85); r = place('far'); click(r[0] + r[2] * .15, r[1] + r[3] * .85); shot('3-shown'); by_name('Done'); time.sleep(2)
    armed = saved(); ok('two arms are written', b'arm_l = ' in armed[0] and b'arm_r = ' in armed[0]); shot('4-armed')
    if not there('Add Wave'): wall()
else: armed = first; wall(); shot('1-wall')
by_name('Add Wave'); time.sleep(2); shot('5-came'); one = saved(); new = [c for c in clips(one) if clips(one).count(c) > clips(armed).count(c)]
ok(f'one press gives a movement: {new}', len(new) == 1); clip = new[0]
key('z', True); time.sleep(1); ok('one step takes it away, to the byte', saved() == armed)
if not there('Add Wave'): wall()
by_name('Add Wave'); time.sleep(2); ok('pressed again it is the same', saved() == one)
last = one; states = {}
for name in 'Left', 'Right', 'Left', 'Big', 'Quick':
    before = both(); by_name(name); now = saved()
    if name in 'Left Right': print('     ', name, 'changes' if now != before else 'is chosen already', flush=True); states[name] = now
    else: ok(f'{name} changes the movement', now != before and clips(now) == clips(one))
ok('the two arms differ', states['Left'] != states['Right']); shot('6-chosen')
# As fast as it goes: chosen with the mouse and saved with the keys in the same moment, and the file has to follow.
spots = {n: middle(place(n)) for n in ('Quick', 'Calm', 'Small', 'Big')}; asked = {}
for n in 'Calm', 'Quick': click(*spots[n]); asked[n] = saved()
ok('calm and quick differ', asked['Calm'] != asked['Quick']); fails = 0
for i in range(30):
    n = ('Calm', 'Quick')[i % 2]; hit(spots[n]); chord('s', True, False)
    if not until(lambda: both() == asked[n], 8): fails += 1; print(f'WRONG round {i}: {n} is not in the file', flush=True); shot(f'quick-{i}'); saved()
ok(f'{30 - fails} of 30 choices saved in the same moment', fails == 0)
# Words typed in Draw, now that the drawing is a character with a movement.
fails = typing(20)
ok(f'{20 - fails} of 20 words saved whole', fails == 0); key('Escape'); by_name('Watch'); time.sleep(2); full = saved(); ok('the movement is still there', clip in clips(full)); shot('8-words')
print('problems:', [n for n, _ in all_() if 'roblem' in n], flush=True)
for _ in range(110): chord('z', True, False); time.sleep(.12)
time.sleep(2); back = saved(); shot('9-undone'); ok('all of it undone, to the byte', back == first)
for _ in range(110): chord('z', True, True); time.sleep(.12)
time.sleep(2); ok('all of it done again, to the byte', saved() == full)
close(); ok('it closes by its window', until(lambda: p.poll() is not None, 40)); start(); shot('10-open-again'); ok('opening changes nothing', both() == full)
in_list(clip); time.sleep(1); by_name('Design'); time.sleep(1); shot('11-there'); ok('the movement is there after opening, with its choices', there('Quick') and there('Big'))
by_name('Small'); ok('and it can still be changed', saved() != full)
ok('no crash was written down', not [f for f in os.listdir(settings) if 'crash' in f]); p.kill(); print('ok    ALL OF', what)
