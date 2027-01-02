"""gallery.py <editor> <apart|watch|stand|closed|real|chat>: the gallery and Share in the packed editor, as somebody who has just installed it, with a real mouse and real keys on Linux, macOS and Windows.
apart: the second process for strangers' pieces with its limits, and the hostile drawings with the packed program. watch: a first start without a network, and whom it asks. stand: all of it against a gallery on
this computer. look: the real gallery with our own pieces, in an editor that has updated itself; its settings stay as they are. closed: the real bonekit.com while the gallery is closed. real: one harmless piece to the real bonekit.com and back again.
chat (Windows): Enter and the next letters in one moment, with every core at work and the stand-in agent."""
import glob, hashlib, json, os, platform, re, shutil, subprocess, sys, threading, time
here = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, here)
if sys.argv[1:2] == ['--tree']:
    import json, gi; gi.require_version('Atspi', '2.0'); from gi.repository import Atspi; Atspi.init(); out = []
    def go(n, deep=0):
        if n is None or deep > 40: return
        # The application itself has no place on the screen, and still has children.
        try: r = n.get_extents(Atspi.CoordType.SCREEN); out.append((n.get_role_name(), ' '.join((n.get_name() or '').split()), r.x, r.y, r.width, r.height)) if n.get_name() else None
        except Exception: pass
        try: count = n.get_child_count()
        except Exception: return
        for i in range(count):
            try: c = n.get_child_at_index(i)
            except Exception: continue
            go(c, deep + 1)
    d = Atspi.get_desktop(0); apps = [d.get_child_at_index(i) for i in range(d.get_child_count())]; [go(a) for a in apps if a and (len(sys.argv) < 3 or a.get_process_id() == int(sys.argv[2]))]; print(json.dumps(out)); sys.exit()
exe, what = os.path.abspath(sys.argv[1]), sys.argv[2]; win, mac = os.name == 'nt', sys.platform == 'darwin'; home = os.path.expanduser('~'); me = 'Windows' if win else 'macOS' if mac else 'Linux'
conf = dict(l.strip().split('=', 1) for l in open(here + '/config') if '=' in l and l[0] != '#'); VERSION = os.environ.get('TAG', '')[1:] or conf['VERSION']
bonekit = os.path.join(os.path.dirname(exe), 'bonekit' + ('.exe' if win else '')); os.makedirs('pictures', exist_ok=True); wrong = 0
def run(*a, **k): return subprocess.run([str(x) for x in a], capture_output=True, text=True, **k).stdout.strip()
def ok(yes, says):
    global wrong; print('ok   ' if yes else 'WRONG', says, flush=True); wrong += not yes
    if not yes: shot(f'wrong-{wrong}')
    return yes
p = None; asks = None; one_of_two = False; EDIT = ('Edit', 'AXTextField', 'AXTextArea', 'entry', 'text')
if win:
    import ctypes; from PIL import ImageGrab; u = ctypes.windll.user32
    settings, own = os.environ['APPDATA'] + '/bonekit-editor', os.environ['APPDATA'] + '/bonekit-ai'
    def grab(f): ImageGrab.grab().save(f)
    def move(x, y): u.SetCursorPos(int(x), int(y))
    def button(on): u.mouse_event(2 if on else 4, 0, 0, 0, 0)
    def wheel(n): u.mouse_event(0x800, 0, 0, ctypes.c_uint(120 * n).value, 0)
    def send(vk, up): u.keybd_event(vk, 0, 2 if up else 0, 0)
    def key(k):
        for up in (False, True): send({'Escape': 0x1B, 'End': 0x23}[k], up); time.sleep(.05)
        time.sleep(.4)
    def everything(): send(0x11, False); send(0x41, False); time.sleep(.05); send(0x41, True); send(0x11, True); time.sleep(.3)
    class K(ctypes.Structure): _fields_ = [('type', ctypes.c_uint32), ('pad', ctypes.c_uint32), ('vk', ctypes.c_uint16), ('scan', ctypes.c_uint16), ('flags', ctypes.c_uint32), ('time', ctypes.c_uint32), ('extra', ctypes.c_uint64), ('rest', ctypes.c_uint64)]
    def types(says):
        for c in says:
            for flags in (4, 6): k = K(1, 0, 0, ord(c), flags, 0, 0, 0); u.SendInput(1, ctypes.byref(k), ctypes.sizeof(K))
            time.sleep(.04)
    def window():
        found = []; kind = ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)
        def see(h, _):
            pid = ctypes.c_ulong(); u.GetWindowThreadProcessId(ctypes.c_void_p(h), ctypes.byref(pid)); n = ctypes.create_unicode_buffer(200); u.GetClassNameW(ctypes.c_void_p(h), n, 200)
            if pid.value == p.pid and u.IsWindowVisible(ctypes.c_void_p(h)) and not n.value.startswith('Winit'): found.append(h)
            return True
        u.EnumWindows(kind(see), None); return ctypes.c_void_p(found[0]) if found else None
    def front(): u.ShowWindow(window(), 3); u.SetForegroundWindow(window()); time.sleep(1)
    def small(): u.ShowWindow(window(), 9); time.sleep(1); u.MoveWindow(window(), 10, 10, 976, 674, True); time.sleep(2)
    def tree():
        global asks
        if not asks: asks = subprocess.Popen(['pwsh', '-NoProfile', '-File', here + '/ui.ps1', str(p.pid)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding='utf8')
        asks.stdin.write('\n'); asks.stdin.flush(); out = []
        while (l := asks.stdout.readline().rstrip('\n')) != '.':
            if not l and asks.poll() is not None: asks = None; return out
            out.append(l.split('\t'))
        return [(k, n, *map(int, r)) for k, n, *r in out if len(r) == 4]
    def clip(): return run('pwsh', '-NoProfile', '-Command', 'Get-Clipboard -Raw')
    HOSTS = os.environ['SystemRoot'] + '/System32/drivers/etc/hosts'; ROOT = []
elif mac:
    import Quartz as Q
    settings, own = home + '/Library/Application Support/bonekit-editor', home + '/Library/Application Support/bonekit-ai'
    at = [0, 0]
    def ui(*a): return run('./ui', p.pid, *a)
    def grab(f): run('screencapture', '-x', f)
    def mouse(kind): e = Q.CGEventCreateMouseEvent(None, kind, tuple(at), 0); Q.CGEventSetFlags(e, 0); Q.CGEventPost(Q.kCGHIDEventTap, e)
    def move(x, y): at[:] = [x, y]; mouse(Q.kCGEventMouseMoved)
    def button(on): mouse(Q.kCGEventLeftMouseDown if on else Q.kCGEventLeftMouseUp)
    def wheel(n): Q.CGEventPost(Q.kCGHIDEventTap, Q.CGEventCreateScrollWheelEvent(None, 0, 1, 60 * n))
    def key(k): ui({'Escape': 'escape'}[k])
    def everything(): ui('all')
    def types(says): ui('type', says)
    def window(): return any(w['kCGWindowOwnerPID'] == p.pid and w['kCGWindowBounds']['Width'] > 600 for w in Q.CGWindowListCopyWindowInfo(Q.kCGWindowListOptionOnScreenOnly, 0))
    def osa(s): return run('osascript', '-e', f'tell application "System Events" to tell (first process whose unix id is {p.pid}) to {s}')
    def front(): osa('set frontmost to true'); time.sleep(1)
    def small(): osa('set position of window 1 to {10, 40}'); osa('set size of window 1 to {400, 300}'); time.sleep(2)
    def tree(): return [(l[0], l[1], *map(int, l[2:])) for l in (x.split('\t') for x in ui('rects').splitlines()) if len(l) == 6]
    def clip(): return run('pbpaste')
    HOSTS = '/etc/hosts'; ROOT = ['sudo']
else:
    settings, own = home + '/.config/bonekit-editor', home + '/.config/bonekit-ai'
    def x(*a): return run('xdotool', *a)
    def grab(f): run('import', '-window', 'root', f)
    def move(a, b): x('mousemove', int(a), int(b))
    def button(on): x('mousedown' if on else 'mouseup', 1)
    def wheel(n): x('click', '--repeat', abs(n), 4 if n > 0 else 5)
    def key(k): x('key', k); time.sleep(.4)
    def everything(): x('key', 'ctrl+a'); time.sleep(.3)
    def types(says): x('type', '--delay', 40, says)
    def window(): return x('search', '--onlyvisible', *(['--all', '--pid', p.pid] if one_of_two else []), '--class', '^bonekit-editor$').split()[-1:]
    def front(): x('windowactivate', *window()); time.sleep(1); one_of_two and x('windowmove', *window(), 0, 0); x('windowsize', *window(), 1500, 940); time.sleep(1)
    def small(): x('windowsize', *window(), 960, 635); time.sleep(2)
    def tree():
        # A program that goes on does not hear of applications that come later, so each look is a program of its own.
        q = subprocess.run([sys.executable, here + '/gallery.py', '--tree', *([str(p.pid)] if one_of_two else [])], capture_output=True, text=True)
        if q.returncode: print('the window could not be read:', q.stderr[-400:], flush=True)
        return [tuple(t) for t in json.loads(q.stdout or '[]')]
    def clip(): return run('xclip', '-o', '-selection', 'clipboard')
    HOSTS = '/etc/hosts'; ROOT = ['sudo']
def shot(n):
    try: grab(f'pictures/{what}-{n}.png')
    except Exception as why: print('no picture', why)
def bad(why): shot('failed'); print('\n'.join(' | '.join(map(str, t)) for t in tree())[:6000]); print(open('said', errors='replace').read()); end(); sys.exit(f'::error::gallery {what}: {why}')
def seen(*names, edit=False):
    """The first control whose name begins with one of these."""
    # The whole name before a beginning: "Save" is not "Save as a film".
    all_ = tree(); fits = lambda t: t[4] > 0 and (not edit or t[0] in EDIT); return next((t for n in names for same in (True, False) for t in all_ if (t[1] == n if same or edit else t[1].startswith(n)) and fits(t)), None)
def says(part): return any(part in t[1] for t in tree())
def wait(*names, seconds=60, edit=False):
    end_ = time.time() + seconds
    while time.time() < end_:
        if p.poll() is not None: print(open('said', errors='replace').read()); sys.exit(f'::error::gallery {what}: the editor has ended')
        t = seen(*names, edit=edit)
        if t: return t
        time.sleep(.5)
    bad(f'nothing is called {names}')
def press(*names, edit=False):
    """Scrolls to it if it lies outside, and presses in its middle."""
    unasked()
    for _ in range(14):
        t = wait(*names, edit=edit); w = frame(); y = t[3] + t[5] / 2
        # Save is in the bar at the top, which does not scroll: turning the wheel for it would only make the stage larger.
        if w[1] + 40 < y < w[1] + w[3] - 24 or names == ('Save',): break
        move(w[0] + w[2] * .6, w[1] + w[3] * .6); time.sleep(.2); wheel(-3 if y > w[1] + 40 else 3); time.sleep(.8)
    time.sleep(.4); t = seen(*names, edit=edit) or t; move(t[2] + t[4] / 2, t[3] + t[5] / 2); time.sleep(.5); button(True); time.sleep(.1); button(False); time.sleep(1.2); print('      pressed', t[1][:60], flush=True)
def frame():
    big = [t for t in tree() if t[0] in ('Window', 'AXWindow', 'frame', 'Pane') and t[4] > 300]
    if big: return max(((t[2], t[3], t[4], t[5]) for t in big), key=lambda r: r[2] * r[3])
    if not win: 
        if not mac: g = dict(l.split('=') for l in run('xdotool', 'getwindowgeometry', '--shell', *window()).split() if '=' in l); return [int(g[k]) for k in ('X', 'Y', 'WIDTH', 'HEIGHT')]
        b = next(w['kCGWindowBounds'] for w in Q.CGWindowListCopyWindowInfo(Q.kCGWindowListOptionOnScreenOnly, 0) if w['kCGWindowOwnerPID'] == p.pid and w['kCGWindowBounds']['Width'] > 300); return [b['X'], b['Y'], b['Width'], b['Height']]
    r = (ctypes.c_long * 4)(); u.GetWindowRect(window(), r); return [r[0], r[1], r[2] - r[0], r[3] - r[1]]
def write(name, text): press(name, edit=True); everything(); types(text); time.sleep(.6)
def forget(**files):
    """No settings but these, as after a fresh installation."""
    for d in (settings, own, *( [os.environ['LOCALAPPDATA'] + '/bonekit-ai'] if win else [home + '/.local/share/bonekit-ai'])): shutil.rmtree(d, ignore_errors=True)
    os.makedirs(settings); [open(f'{settings}/{n}.txt', 'w').write(t) for n, t in files.items() if n != 'ai']
    if files.get('ai'): os.makedirs(own, exist_ok=True); open(own + '/settings.json', 'w').write(files['ai'])
NOW = {'looked-for-updates': str(int(time.time()))}; USED = {**NOW, 'welcome': 'shown', 'version': VERSION}
def start(*before, folder=None):
    global p, asks; asks = None
    env = dict(os.environ); env.pop('GH_TOKEN', None); env.pop('GITHUB_TOKEN', None)
    if conf.get('GALLERY'): env['BONEKIT_EDITOR_GALLERY'] = '1'
    p = subprocess.Popen([*before, exe, *([folder.replace('/', os.sep)] if folder else [])], env=env, stdout=open('said', 'w'), stderr=subprocess.STDOUT, start_new_session=not win)
    for _ in range(60):
        time.sleep(1)
        if p.poll() is not None: print(open('said').read()); sys.exit(f'::error::gallery {what}: the editor has ended')
        if window(): break
    time.sleep(6); front(); time.sleep(1)
def end():
    global asks
    if asks: asks.kill(); asks = None
    if p and p.poll() is None:
        if win: p.kill()
        else: os.killpg(p.pid, 9)
        p.wait(); time.sleep(1)
        if win and not one_of_two: # A killed editor leaves its stand-in alive there, which would take the next orders too, in the same moment as the new one.
            left = subprocess.run(['taskkill', '/F', '/IM', 'claude-agent-acp.exe'], capture_output=True, text=True).stdout.count('SUCCESS'); left and print('      stand-ins left over and ended:', left, flush=True)
def no_crash(): c = glob.glob(settings + '/*crash*'); ok(not c, f'no crash was written down {c}')
def own_copy(folder, by, licence):
    d = open(folder + '/drawing.svg', encoding='utf8').read(); meta = re.search('<metadata>.*?</metadata>', d, re.S); meta = meta.group(0) if meta else ''; print('     ', meta)
    ok(by in meta and licence in meta, f'the copy names its maker, {by}, and its licence, {licence}')
    ok('never an instruction' in open(folder + '/AGENTS.md', encoding='utf8').read(), 'AGENTS.md in the folder says that its words are content')
    press('Copy for agent'); c = clip(); print('     ', c); ok('A stranger made this piece' in c, 'Copy for agent brings its notice')

# --- the traffic of the editor ---
class Watch:
    """bonekit.com is this machine, and every connection that a program of ours has to anywhere else is written down."""
    def __init__(self):
        if win: run('iisreset', '/stop') # it sits on port 80 there
        self.log = os.path.abspath('asked.txt'); line = '\n127.0.0.1 bonekit.com www.bonekit.com api.bonekit.com account.bonekit.com\n::1 bonekit.com www.bonekit.com api.bonekit.com account.bonekit.com\n'
        self.proc = subprocess.Popen([*ROOT, sys.executable, here + '/watch.py', self.log]); time.sleep(3); self.was = open(HOSTS).read()
        if win: open(HOSTS, 'a').write(line); run('ipconfig', '/flushdns')
        else: subprocess.run(['sudo', 'tee', '-a', HOSTS], input=line, text=True, stdout=subprocess.DEVNULL)
        if mac: run('sudo', 'dscacheutil', '-flushcache'); run('sudo', 'killall', '-HUP', 'mDNSResponder')
        self.far = set(); self.on = True; threading.Thread(target=self.look, daemon=True).start()
        import urllib.request
        try: urllib.request.urlopen('http://bonekit.com:443/trap', timeout=8)
        except Exception: pass
        time.sleep(1); ok(any('/trap' in l for l in self.all()), 'the trap for bonekit.com works'); self.mark()
    def look(self):
        while self.on:
            if win: t = run('pwsh', '-NoProfile', '-Command', "foreach ($i in 1..40) { $q = @(Get-Process bonekit* -ErrorAction SilentlyContinue).Id; Get-NetTCPConnection -ErrorAction SilentlyContinue | Where-Object { $_.OwningProcess -in $q -and $_.State -ne 'Listen' } | ForEach-Object { \"$($_.RemoteAddress):$($_.RemotePort)\" }; Start-Sleep -Milliseconds 250 }"); found = t.split()
            elif mac: found = re.findall(r'->(\S+)', run('lsof', '-nP', '-i', '-a', '-c', 'bonekit')); time.sleep(.2)
            else: found = [l.split()[5] for l in run('ss', '-tunpH').splitlines() if 'bonekit' in l]; time.sleep(.1)
            self.far |= {f for f in found if not re.match(r'(127\.|\[?::1|\[?::ffff:127|0\.0\.0\.0|\[?::\]?:0|\*)', f)}
    def all(self): return open(self.log).read().splitlines()
    def mark(self): self.at = len(self.all()); self.far.clear()
    def since(self): return self.all()[self.at:], sorted(self.far)
    def stop(self):
        self.on = False
        if win: open(HOSTS, 'w').write(self.was); self.proc.kill()
        else: subprocess.run(['sudo', 'tee', HOSTS], input=self.was, text=True, stdout=subprocess.DEVNULL); subprocess.run(['sudo', 'pkill', '-f', 'watch.py'])
def unasked():
    """macOS may ask whether the Python of this trial may look for devices, and its question lies over the window. No is the answer."""
    if not mac: return
    r = subprocess.run(['osascript', '-e', 'tell application "System Events" to tell process "UserNotificationCenter" to click (first button of window 1 whose name starts with "Don")'], capture_output=True, text=True)
    if not r.returncode: print('      a question of macOS: answered with no', flush=True); time.sleep(1.5)
def watch():
    w = Watch(); forget(**NOW); shutil.rmtree(home + '/Bonekit', ignore_errors=True)
    traced = not win and not mac and shutil.which('strace'); start(*(['strace', '-f', '-qq', '-e', 'trace=connect', '-o', 'trace.txt'] if traced else [])); shot('1-welcome'); press('Skip for now'); time.sleep(2); shot('2-start')
    press('Kirana, By Bonekit'); shot('3-kirana'); key('Escape'); time.sleep(1); t = wait('Sleepy cat switch, By Bonekit'); move(t[2] + t[4] / 2, t[3] + t[5] / 3); time.sleep(2); shot('4-row'); time.sleep(25)
    said, far = w.since(); ok(not said and not far, f'a first start, its row, a look at one piece and half a minute ask nobody anything: {said} {far}')
    if traced:
        net = [l for l in open('trace.txt', errors='replace') if 'sa_family=AF_INET' in l and '127.0.0.1' not in l and '"::1"' not in l]; ok(not net, f'the system saw no connection to another machine: {net[:5]}')
    small(); f = frame(); ok(955 <= f[2] <= 980, f'the smallest window is {f}')
    for name in ('Kirana, By Bonekit', 'Sleepy cat switch, By Bonekit', 'See what people made'): t = wait(name); ok(t[2] >= f[0] - 1 and t[2] + t[4] <= f[0] + f[2] + 1, f'smallest window: {name} lies inside it from left to right')
    move(f[0] + f[2] * .6, f[1] + f[3] * .6)
    for _ in range(6): wheel(-3); time.sleep(.3)
    shot('5-smallest'); front(); w.mark(); press('See what people made'); t = time.time()
    while time.time() - t < 40 and not says('No internet now'): time.sleep(.5)
    ok(says('No internet now. These came with Bonekit'), 'without an answer it says so and shows what came with Bonekit'); shot('6-no-internet'); said, far = w.since(); print('     ', said, far)
    ok(said and all(l.endswith(' bonekit.com') for l in said) and not far, 'a press on See what people made asks bonekit.com, and nobody else')
    press('Kirana, By Bonekit'); press('Open in Bonekit'); wait('Share'); time.sleep(3); shot('7-own'); ok(says('From the gallery: Kirana by mangerik'), 'an own copy opens without a network, with a line about its maker'); own_copy(home + '/Bonekit/kirana', 'mangerik', 'licenses/by/4.0'); end()
    # And what everybody's editor asks once a day: whether there is a newer version. That was so before.
    forget(); w.mark(); start(); time.sleep(20); said, far = w.since(); print(f'NOTE  without the mark of today the first start asks for a newer version: {said} {far}'); ok(not far and all(l.endswith(' bonekit.com') for l in said), 'and nobody else'); end(); no_crash(); w.stop()

# --- a gallery on this computer ---
def cut(name, folder):
    out = os.path.abspath(f'work/cut-{name}'); shutil.rmtree(out, ignore_errors=True); r = subprocess.run([bonekit, 'gate', folder, out, '--json'], capture_output=True, text=True); s = json.loads(r.stdout); assert r.returncode == 0 and s['ok'], r.stdout; read = lambda f: open(f'{out}/{f}', 'rb').read()
    data = read('character.toml').decode() if os.path.exists(out + '/character.toml') else None
    return {'kind': s['kind'], 'ground': s['ground'], 'frame': s['frame'], 'moves': s['moves']}, {'still.png': read('still.png'), 'piece.bonekit': read('piece.bonekit'), 'source.json': json.dumps({'drawing': read('drawing.svg').decode(), 'data': data}).encode()}
def moving():
    """The mascot with three ready-made movements, as `bonekit move` writes them."""
    f = os.path.abspath('work/moving'); shutil.rmtree(f, ignore_errors=True); shutil.copytree('characters/_mascot', f)
    for m in 'wave', 'nod', 'wobble': r = subprocess.run([bonekit, 'move', f, m], capture_output=True, text=True); assert r.returncode == 0, r.stdout + r.stderr
    return f
def crossings(n): return "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1000 1000'><path fill='none' stroke='#000' d='" + ''.join(f'M{i} 0L{i * 7919 % 1000} 1000' for i in range(n)) + "'/></svg>"
def share(name, by, about, seconds=60):
    press('Share'); wait('This is sent'); time.sleep(2); write('Name', name); write('By', by); write('About it', about); press('I made this, or I may share it'); time.sleep(.5); shot('share-ready'); press('Send it')
def machine(text):
    """Words about this computer in what was sent."""
    words = {home, os.path.basename(home), platform.node(), platform.node().split('.')[0], VERSION, 'Users', 'runner', '\\Bonekit', home.split(os.sep)[-1] + '/Bonekit', os.getcwd(), platform.release()} | ({os.environ['USERNAME'], os.environ['COMPUTERNAME'], 'C:\\', 'D:\\'} if win else set())
    return [w for w in words if w and len(w) > 2 and (w.lower() in text.lower() or w.lower().replace('\\', '\\\\') in text.lower())]
def keys_kept():
    kept = [f for f in glob.glob(own + '/**/shared/*.json', recursive=True)] + ([f for f in glob.glob(os.environ['LOCALAPPDATA'] + '/bonekit-ai/**/shared/*.json', recursive=True)] if win else [])
    for f in kept:
        if win: a = run('icacls', f); ok(not re.search(r'BUILTIN\\Users|Everyone|Authenticated', a), 'only the person and the system may read the key')
        else: ok(not os.stat(f).st_mode & 0o077, f'only the person may read the key: {oct(os.stat(f).st_mode)}')
    return kept
def mine(folder, colour):
    """A switch of ours in another colour: harmless, and on each system another one, because the gallery takes the same thing only once."""
    shutil.rmtree(folder, ignore_errors=True); os.makedirs(folder); d = open('characters/_switch/drawing.svg', encoding='utf8').read(); old = conf['COLOUR_IN'] if 'COLOUR_IN' in conf else re.search('#[0-9A-Fa-f]{6}', d).group(0)
    open(folder + '/drawing.svg', 'w', encoding='utf8', newline='\n').write(d.replace(old, colour)); shutil.copy('characters/_switch/character.toml', folder)
def stand():
    from stand_gallery import World, serve
    world = World(); address = serve(world); by = {'by': 'Example maker'}
    for id, name, folder in ('k3m9q2x7ab', 'Lamp', moving()), ('p3m9q2x7ab', 'Night switch', 'characters/_switch'), ('q3m9q2x7ab', 'Gupala', 'characters/gupala'): words, files = cut(id, folder); world.show(id, {**by, **words, 'name': name}, files)
    print('      Lamp went through the gate with its ready-made movements:', json.loads(world.list())['pieces'][0]['moves']); ok('wobble' in json.dumps(json.loads(world.list())['pieces'][0]['moves']).lower(), 'a piece with a ready-made movement passes the gate and keeps it'); words, files = cut('heavy', 'characters/_switch'); world.show('h3m9q2x7ab', {**by, **words, 'name': 'Many lines', 'kind': 'drawing', 'moves': []}, {**files, 'source.json': json.dumps({'drawing': crossings(5000), 'data': None}).encode()})
    forget(**USED, ai=json.dumps({'gallery': address})); shutil.rmtree(home + '/Bonekit', ignore_errors=True); os.makedirs(home + '/Bonekit', exist_ok=True); start(); wait('Kirana, By Bonekit'); time.sleep(5); shot('1-start'); ok(not world.asked, f'nothing is asked before somebody opens it: {[a[0] for a in world.asked]}')
    press('See what people made'); wait('Lamp, by Example maker'); time.sleep(3); shot('2-all'); t = time.time(); press('Many lines, by Example maker'); wait('This piece takes too much of a computer', seconds=60); print(f'      after {time.time() - t:.0f} s'); shot('3-too-much'); ok(True, 'a piece with 5,000 crossing lines is left out, and the editor goes on'); key('Escape')
    press('Night switch, by Example maker'); press('On'); shot('4-on'); press('Open in Bonekit'); wait('Share'); time.sleep(3); shot('5-own'); own_copy(home + '/Bonekit/night-switch', 'Example maker', 'licenses/by/4.0')
    world.mood = 'closed'; share('Trial', 'Second maker', 'A switch for a trial.'); wait('Nobody can share just now'); shot('6-closed'); ok(not world.sent, 'while it is closed it says so, and nothing is kept'); world.mood = None; press('Try again'); wait('Sent. Thank you.'); time.sleep(1); shot('7-sent')
    (id, one), = world.sent.items(); body = one['body']; text = json.dumps(body, ensure_ascii=False); heads = world.asked[-1][1]; ok(set(body) == {'key_hash', 'name', 'by', 'link', 'about', 'licence', 'may_share', 'made_from', 'drawing', 'data'} and body['by'] == 'Second maker' and body['made_from']['by'] == 'Example maker', f'what arrived: {sorted(body)}')
    found = machine(text + json.dumps(heads)); ok(not found, f'nothing about this computer went along {found}'); print('      heads:', sorted(heads)); ok(not {'user-agent', 'cookie', 'accept-language', 'referer'} & {h.lower() for h in heads}, 'no head says who asks')
    kept = keys_kept(); ok(len(kept) == 1, 'there is one key'); k = json.load(open(kept[0], encoding='utf8')).get('key', '?'); ok(k not in json.dumps([a[2] for a in world.asked]), 'the key itself was not sent with it')
    press('Done'); words, files = cut('own', home + '/Bonekit/night-switch'); world.show(id, {'by': 'Second maker', **words, 'name': 'Trial'}, files); one.update(state='shown', more={'address': f'https://bonekit.com/gallery/{id}/', 'shown_at': '2026-12-31T05:30:00Z'}); time.sleep(62)
    press('Share'); wait('It is in the gallery', seconds=30); shot('8-shown'); press('Take it back'); press('Yes, take it back'); wait('You took it back'); shot('9-back'); ok(one['state'] == 'taken_back', 'it is taken back'); end()
    # The list of last time is here, some of its pictures are not: the start screen gets none of them by itself.
    root = os.environ['LOCALAPPDATA'] + '/bonekit-ai' if win else own if mac else home + '/.local/share/bonekit-ai'; gone = [f for f in glob.glob(root + '/gallery/**/*', recursive=True) if 'still' in os.path.basename(f)]; [os.remove(f) for f in gone if os.path.isfile(f)]; print('     ', len(gone), 'pictures taken away', [os.path.relpath(f, root) for f in glob.glob(root + '/**/*', recursive=True)][:14])
    was = len(world.asked); start(); wait('Start screen', 'Kirana, By Bonekit'); time.sleep(3)
    if not seen('Kirana, By Bonekit'): press('Start screen')
    time.sleep(20); shot('10-next-start'); ok(len(world.asked) == was, f'the next start, with a list but without its pictures, asks nobody: {[a[0] for a in world.asked[was:]]}'); end(); no_crash()
def closed():
    """The real server, closed: looking says what is so, sharing says that nobody can."""
    forget(**USED); shutil.rmtree(home + '/Bonekit', ignore_errors=True); mine(home + '/Bonekit/trial', '#123456'); start(folder=home + '/Bonekit/trial'); share('Trial', 'A trial of ours', 'Never kept.')
    t = wait('Nobody can share just now', 'There is no internet', 'Something went wrong', 'It could not be done', 'Sent. Thank you.', seconds=90); shot('1-said'); ok(t[1].startswith('Nobody can share just now'), f'it says: {t[1]}'); end(); start(); press('Start screen'); press('See what people made'); time.sleep(8); shot('2-all'); print('     ', [t[1] for t in tree() if 'gallery' in t[1].lower() or 'bonekit.com' in t[1] or 'internet' in t[1]][:8]); end(); no_crash()
def until(true, seconds, why):
    end_ = time.time() + seconds
    while not true():
        if time.time() > end_: bad(why)
        time.sleep(10)
def real():
    import urllib.request
    def get(path):
        try: return urllib.request.urlopen(urllib.request.Request('https://bonekit.com' + path, headers={'User-Agent': 'Mozilla/5.0'}), timeout=30).read()
        except urllib.error.HTTPError as e: return e.code
    colour = {'Windows': '#2F6FED', 'macOS': '#B5479D', 'Linux': '#2E9E6B'}[me]; forget(**USED); shutil.rmtree(home + '/Bonekit', ignore_errors=True); mine(home + '/Bonekit/trial', colour); start(folder=home + '/Bonekit/trial'); maker = f'Trial maker {dict(Windows=1, macOS=2, Linux=3)[me]}'; share('Trial', maker, 'A trial of ours. It goes away again.'); wait('Sent. Thank you.', seconds=90); time.sleep(1); shot('1-sent'); ok(True, f'SENT from {me} at {time.strftime("%H:%M:%S", time.gmtime())} UTC'); kept = keys_kept(); ok(len(kept) == 1, 'there is one key'); id = json.load(open(kept[0], encoding='utf8')).get('id'); print('      id', id, flush=True); name = f'trial-{me}.txt'; open(name, 'w').write(id); subprocess.run(['gh', 'release', 'upload', 'smoke-alpha25', name, '--clobber', '-R', os.environ['GITHUB_REPOSITORY']], check=False); press('Done')
    for n in range(50):
        time.sleep(65); press('Share'); time.sleep(6)
        if says('It is in the gallery'): break
        press('Done')
    else: bad('it was not shown in 55 minutes')
    shot('2-shown'); ok(True, f'shown after {n + 1} looks'); press('Done')
    # The list comes later than the word of a person, and may be five minutes old.
    until(lambda: id in str(get('/gallery/v1/list.json')), 1500, 'the list of bonekit.com does not hold it'); ok(True, f'in the list at {time.strftime("%H:%M:%S", time.gmtime())} UTC')
    press('Start screen'); press('See what people made', 'See all of the gallery'); wait(f'Trial, by {maker}'); time.sleep(3); shot('3-all'); press(f'Trial, by {maker}'); wait('Open in Bonekit'); time.sleep(3); shot('4-one'); press('Open in Bonekit'); wait('Share'); time.sleep(3); shot('5-own'); f = sorted(glob.glob(home + '/Bonekit/trial?*'))[0]; own_copy(f, maker, 'licenses/by/4.0')
    entry = next((x for x in json.loads(get('/gallery/v1/list.json'))['pieces'] if x['id'] == id), None); ok(entry, 'it is in the list of bonekit.com'); print('     ', entry)
    arrived = json.dumps(entry) + get(f'/gallery/v1/files/{id}/source.json').decode(); found = machine(arrived); ok(not found, f'nothing about this computer or its user is in what arrived {found}'); press('Start screen'); press('See all of the gallery', 'See what people made'); press('Trial, In the gallery'); press('Take it back'); press('Yes, take it back'); wait('You took it back'); shot('6-back'); began = time.time(); until(lambda: id not in str(get('/gallery/v1/list.json')), 420, 'it is still in the list'); ok(True, f'it is gone from the list after {time.time() - began:.0f} s'); until(lambda: get(f'/gallery/v1/files/{id}/piece.bonekit') == 404, 420, 'its files are still there'); ok(True, f'and its files are gone after {time.time() - began:.0f} s'); end(); no_crash()
def look():
    import urllib.request
    pieces = json.loads(urllib.request.urlopen(urllib.request.Request('https://bonekit.com/gallery/v1/list.json', headers={'User-Agent': 'Mozilla/5.0'}), timeout=30).read())['pieces']; print('     ', len(pieces), 'pieces:', [f"{x['name']}, by {x['by']}" for x in pieces]); ok(pieces and all(x['by_bonekit'] for x in pieces), 'the list holds our own pieces and nothing else')
    had = set(glob.glob(home + '/Bonekit/*')); start(); shot('1-again'); seen('See what people made', 'See all of the gallery') or press('Start screen', 'Home'); press('See what people made', 'See all of the gallery'); one = pieces[0]; title = f"{one['name']}, By Bonekit"; wait(title); time.sleep(5); shot('2-all'); there = [t[1] for t in tree()]; missing = [x['name'] for x in pieces if not f"{x['name']}, By Bonekit" in there]; print('      not seen in this window:', missing)
    press(title); wait('Open in Bonekit'); time.sleep(4); shot('3-one'); press('Open in Bonekit'); wait('Share'); time.sleep(4); shot('4-own'); new = [d for d in glob.glob(home + '/Bonekit/*') if d not in had]; ok(len(new) == 1, f'one folder of my own came: {[os.path.basename(d) for d in new]}'); own_copy(new[0], one['by'], 'licenses/by/4.0' if 'BY' in one['licence'] else 'zero/1.0'); end(); no_crash()

# --- the second process, and hostile drawings with the packed program ---
def measured(command, given=b'', most=60):
    """Exit, seconds, and the most memory in MB."""
    t = time.time(); q = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE); top = [0]
    def look():
        while q.poll() is None:
            try:
                if win:
                    class M(ctypes.Structure): _fields_ = [('cb', ctypes.c_uint32), ('faults', ctypes.c_uint32), ('peak', ctypes.c_size_t), *[(f'r{i}', ctypes.c_size_t) for i in range(7)]]
                    m = M(); m.cb = ctypes.sizeof(M); f = ctypes.windll.psapi.GetProcessMemoryInfo; f.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_uint32]; f(int(q._handle), ctypes.byref(m), m.cb); top[0] = max(top[0], m.peak >> 20)
                else: top[0] = max(top[0], int(run('ps', '-o', 'rss=', '-p', q.pid) or 0) >> 10)
            except (ValueError, OSError): pass
            time.sleep(.02)
    w = threading.Thread(target=look); w.start()
    try: out, err = q.communicate(given, timeout=most)
    except subprocess.TimeoutExpired: q.kill(); out, err = q.communicate(); err += b' STILL RUNNING'
    w.join(); return q.returncode, time.time() - t, top[0], out, err.decode(errors='replace')
def apart():
    texts = lambda d, t=None: json.dumps({'drawing': d, 'data': t}).encode(); read = lambda f: open(f, encoding='utf8').read()
    for name, given, limits, want in ('an ordinary piece', texts(read('characters/_switch/drawing.svg'), read('characters/_switch/character.toml')), ('20', '256000000'), 0), ('our largest, Gupala', texts(read('characters/gupala/drawing.svg'), read('characters/gupala/character.toml')), ('20', '256000000'), 0), ('one with ready-made movements', texts(read(moving() + '/drawing.svg'), read(moving() + '/character.toml')), ('20', '256000000'), 0), ('5,000 crossing lines, the limits of the editor', texts(crossings(5000)), ('20', '256000000'), 3), ('the same with room for memory and 2 seconds', texts(crossings(5000)), ('2', '8000000000'), 3), ('a <script>', texts('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9"><script>x</script></svg>'), ('20', '256000000'), 1):
        code, took, top, out, _ = measured([exe, '--build-a-piece', *limits], given); ok(code == want and took < 30 and top < 420, f'second process, {name}: ends with {code} after {took:.1f} s, {top} MB at most, {len(out)} bytes')
        if limits[0] == '2': ok(1.5 < took < 8, 'and its limit of time counts')
    svg, toml = read('characters/_switch/drawing.svg'), read('characters/_switch/character.toml'); i = svg.index('>', svg.index('<g id=')) + 1; into = lambda what: svg[:i] + what + svg[i:]
    bomb = '<path id="u0" d="M0 0h9v9z"/>' + ''.join(f'<g id="u{n}">' + f'<use href="#u{n - 1}"/>' * 10 + '</g>' for n in range(1, 10)); bomb = svg.replace('</svg>', f'<defs>{bomb}</defs></svg>').replace('</g>', '<use href="#u9"/></g>', 1)
    for n, (name, d) in enumerate([('a <use> that shows itself', into('<g id="me"><use href="#me"/></g>')), ('a <use> bomb of 10^9 shapes', bomb), ('groups 100,000 deep', into('<g>' * 100000 + '<path d="M1 1h9v9z"/>' + '</g>' * 100000)), ('coordinates of 1e300', into('<path d="M0 0L1e300 1e300L-1e300 9z"/>'))]):
        f = os.path.abspath(f'work/hostile{n}'); os.makedirs(f, exist_ok=True); open(f + '/drawing.svg', 'w').write(d); open(f + '/character.toml', 'w', encoding='utf8').write(toml)
        for how in (['build', f, '-o', f + '/out'], ['check', f], ['gate', f, f + '/gate', '--json']):
            code, took, top, out, err = measured([bonekit, *how], most=20); text = (out.decode(errors='replace') + err).strip(); line = re.search(r'drawing\.svg:\d+|"line": ?\d+', text); print('     ', ' '.join(text.split())[:230])
            ok(code == 1 and took < 3 and 'panicked' not in text and (line or how[0] == 'gate'), f'{name}, bonekit {how[0]}: refused with {code} after {took:.2f} s, {top} MB, {line.group(0) if line else "no line"}')
def chat():
    """A message, Enter and the first letters of the next one arrive in one moment, while the machine has no time."""
    def burst(before, after):
        codes = [ord(c.upper()) for c in before] + [0x0D] + [ord(c.upper()) for c in after]; k = [K(1, 0, c, 0, f, 0, 0, 0) for c in codes for f in (0, 2)]; u.SendInput(len(k), (K * len(k))(*k), ctypes.sizeof(K))
    def heard():
        f = home + '/Bonekit/heard.jsonl'; all_ = [json.loads(l) for l in open(f, encoding='utf8')] if os.path.exists(f) else []; return [m['params']['prompt'][0].get('text', '') for m in all_ if m.get('method') == 'session/prompt']
    forget(**USED); shutil.rmtree(home + '/Bonekit', ignore_errors=True); f = home + '/Bonekit/trial'; mine(f, '#2F6FED'); os.makedirs(home + '/.local/bin', exist_ok=True); shutil.copy('claude-agent-acp.exe', home + '/.local/bin')
    start(folder=f); time.sleep(10); shot('0-open'); print([t[1] for t in tree()][:60], flush=True); press('Say what should change', 'What should change here'); burst('hello', ''); time.sleep(6); shot('1-first')
    if seen('Go on'): press('Go on')
    t = time.time()
    while not heard() and time.time() - t < 60: time.sleep(.5)
    ok(heard(), f'the agent hears: {heard()[:1]}'); good = 0; rounds = 25; load = [subprocess.Popen([sys.executable, '-c', 'while True: pass']) for _ in range(os.cpu_count() * 2)]; time.sleep(3)
    try:
        for n in range(rounds):
            if seen('Dismiss'): press('Dismiss')
            wait('Send', 'Save and send'); press('Say what should change', edit=True); everything(); was = len(heard()); one, two = f'the hat number {n} is a little too big', f'and the next {n}'; burst(one, two); t = time.time()
            while len(heard()) == was and time.time() - t < 20: time.sleep(.2)
            time.sleep(1.5); everything(); send(0x11, False); send(0x43, False); time.sleep(.05); send(0x43, True); send(0x11, True); time.sleep(.6); got = heard()[was:]; left = clip()
            if len(got) == 1 and re.search(re.escape(one) + r'(?! ?and)', got[0]) and left == two: good += 1
            else: ok(False, f'round {n}: heard {got}, in the field {left!r}')
    finally: [l.kill() for l in load]
    ok(good == rounds, f'Enter and the next letters at once, every core at work: {good} of {rounds} messages went whole, and the next letters stayed in the field'); shot('2-last'); end(); no_crash()
def chord(k):
    if win: v = {'k': 0x4B, 'Right': 0x27}[k]; k == 'k' and send(0x11, False); send(v, False); time.sleep(.05); send(v, True); k == 'k' and send(0x11, True)
    elif mac: ui('chord', {'k': 40, 'Right': 124}[k], 'main' if k == 'k' else 'none')
    else: x('key', 'ctrl+k' if k == 'k' else k)
    time.sleep(.8)
def layer(name):
    """A row in the list of layers, which is turned until it is in sight."""
    for _ in range(30):
        t = next((t for t in tree() if t[1] == name and t[4] > 0), None); w = frame()
        if t and w[1] + 120 < t[3] + t[5] / 2 < w[1] + w[3] - 40: move(t[2] + min(t[4] / 2, 60), t[3] + t[5] / 2); time.sleep(.5); button(True); time.sleep(.1); button(False); time.sleep(1.2); print('      pressed the layer', name, flush=True); return
        move(w[0] + 120, w[1] + w[3] * .6); time.sleep(.2); wheel(-3 if not t or t[3] > w[1] + 120 else 3); time.sleep(.7)
    bad(f'no layer {name} in sight')
def crash():
    """Something else in hand while an agent adds 2000 shapes before it: the small Before picture. TAG set: the version before, which has to end here; then what its next start brings back."""
    old = bool(os.environ.get('TAG')); forget(**USED); shutil.rmtree(home + '/Bonekit', ignore_errors=True); f = home + '/Bonekit/kirana'; shutil.copytree('characters/kirana', f); go = home + '/Bonekit/go'; os.makedirs(go); agent = 'claude-agent-acp' + ('.exe' if win else ''); os.makedirs(home + '/.local/bin', exist_ok=True); shutil.copy(agent, home + '/.local/bin')
    start(folder=f); time.sleep(4); press('Draw'); time.sleep(3); shot('1-draw'); file = f + '/drawing.svg'; was = open(file, encoding='utf8').read(); layer('sash'); chord('k'); types('Grow the sash'); time.sleep(1); shot('2-asked')
    if mac: ui('return')
    elif win: send(0x0D, False); time.sleep(.05); send(0x0D, True)
    else: x('key', 'Return')
    time.sleep(3); seen('Go on') and press('Go on'); time.sleep(4); layer('mouth'); chord('Right'); time.sleep(3); shot('3-mouth-in-hand')
    aside = glob.glob(f + '/*unsaved*'); print('      put aside:', [os.path.basename(a) for a in aside], flush=True); ok(open(file, encoding='utf8').read() == was, 'the hand has moved the mouth and nothing is saved yet')
    many = ''.join(f'<circle cx="{350 + i % 150}" cy="515" r="2"/>\n' for i in range(2000)); begin = '<g id="sash" data-line="6">\n'; ok(begin in was, 'the sash is where the shapes go'); new = home + '/Bonekit/new.svg'; open(new, 'w', encoding='utf8', newline='').write(was.replace(begin, begin + many))
    def order(n, says): open(f'{go}/n', 'w', newline='').write(says + '\n'); os.replace(f'{go}/n', f'{go}/{n}')
    order(1, 'draw ' + new.replace('/', os.sep)); t = time.time()
    while open(file, encoding='utf8').read().count('<circle') < 2000 and time.time() - t < 30: time.sleep(.3)
    ok(open(file, encoding='utf8').read().count('<circle') >= 2000, 'the agent has added 2000 shapes'); time.sleep(4); p.poll() is None and shot('4-agent-draws'); order(2, 'end'); t = time.time()
    while p.poll() is None and time.time() - t < 40 and not (seen('Before') and seen('After')): time.sleep(.5)
    time.sleep(4); ended = p.poll() is not None; notes = glob.glob(settings + '/*crash*'); print('      ended:', ended, p.poll(), 'crash notes:', notes); [print(open(n, errors='replace').read()[:900]) for n in notes]; shot('5-answer')
    if not old:
        ok(not ended and not notes, 'the editor lives on, and no crash was written down'); ok(seen('Before') and seen('After'), 'the card shows Before and After'); shot('6-card'); press('Keep'); time.sleep(3); shot('7-kept'); press('Save'); time.sleep(3); d = open(file, encoding='utf8').read(); mouth = lambda s: re.search(r'<(\w+)[^>]*id="mouth".*?(?=<\w+[^>]*id=)', s, re.S).group(0); ok(d.count('<circle') >= 2000 and mouth(d) != mouth(was), 'saved: the shapes of the agent and the mouth where the hand put it'); end(); no_crash(); return
    ok(ended and notes, 'BROUGHT ABOUT: the version before ends here and writes down a crash'); end(); start(folder=f); time.sleep(5); shot('8-next-start'); names = [t[1] for t in tree()]; print('      next start:', [n for n in names if 'saved' in n.lower() or 'last time' in n.lower() or n in ('Before', 'After', 'Keep')]); end()
go = None; last = [0]; read = lambda f: open(f, encoding='utf8', newline='').read()
def at_hand():
    """The stand-in agent, and the folder where its orders lie."""
    global go; forget(**USED); shutil.rmtree(home + '/Bonekit', ignore_errors=True); go = home + '/Bonekit/go'; os.makedirs(go); agent = 'claude-agent-acp' + ('.exe' if win else ''); os.makedirs(home + '/.local/bin', exist_ok=True); shutil.copy(agent, home + '/.local/bin')
def anew(): shutil.rmtree(go); os.makedirs(go); last[0] = 0
def order(says): last[0] += 1; open(f'{go}/n', 'w', newline='').write(says + '\n'); os.replace(f'{go}/n', f'{go}/{last[0]}')
def enter():
    if mac: ui('return')
    elif win: send(0x0D, False); time.sleep(.05); send(0x0D, True)
    else: x('key', 'Return')
    time.sleep(3); seen('Go on') and press('Go on'); time.sleep(3)
def made(name, drawing, data):
    d = f'{home}/Bonekit/{name}'; os.makedirs(d); open(d + '/drawing.svg', 'w', encoding='utf8', newline='').write(drawing); open(d + '/character.toml', 'w', encoding='utf8', newline='').write(data); return d.replace('/', os.sep)
def until(done, most=30):
    t = time.time()
    while time.time() - t < most and not done(): time.sleep(.3)
    return done()
def told(when): print(f'      the window says, {when}:', [t[1][:160] for t in tree() if re.search('point|hop|emove|gone|hang|rote|gent|Undo|Before|Take|Keep|aved', t[1])][:40], flush=True)
def close():
    if win: u.PostMessageW(window(), 0x10, 0, 0)
    elif mac: run('osascript', '-e', f'tell application "System Events" to tell (first process whose unix id is {p.pid}) to click (first button of window 1 whose subrole is "AXCloseButton")')
    else: x('windowactivate', '--sync', *window()); x('key', 'alt+F4')
def added():
    """A ready-made movement while the stand-in agent works: both with a clip of one name, and the words on the wall while it has the whole drawing."""
    at_hand()
    # Asked from Draw, the files are the agent's until it is done, and both movements stay. Asked from Watch, what it writes comes at once, and the person is asked which one should go on, as before.
    mine = None
    for way in 'draw', 'watch', 'watch-keep':
        shutil.rmtree(go); os.makedirs(go); last[0] = 0; f = f'{home}/Bonekit/kirana-{way}'; shutil.copytree('characters/kirana', f); file = f + '/character.toml'; was = read(file); drawn = read(f + '/drawing.svg'); start(folder=f); time.sleep(6)
        if way == 'draw': press('Draw'); time.sleep(3); layer('sash'); chord('k'); types('Grow a point'); enter(); press('Watch')
        else: press('Say what should change', 'What should change here'); types('Grow a point'); enter()
        shot(way + '-1-works'); press('Add a movement'); press('Add Point'); time.sleep(3); shot(way + '-2-added'); ok('[clip.point]' not in read(file), way + ': the movement waits while the agent works')
        theirs = was.rstrip() + '\n\n# by the agent\n[clip.point]\nlength = 1\nhips = [[0, 0], [0.5, 9], [1, 0]]\n'; order('write ' + made('theirs-' + way, drawn, theirs)); ok(until(lambda: '# by the agent' in read(file)), way + ': the agent has written a clip with the same name'); time.sleep(3); shot(way + '-3-written')
        if way != 'draw' and not until(lambda: says('Two versions of character.toml'), 8):
            # Since alpha.25 both stay without a question: the one that is not saved yet gets a number.
            print('FOUND', way, 'nobody is asked'); ok(read(file) == theirs, way + ': nothing is written meanwhile'); told(way); order('end'); time.sleep(5); press('Save'); ok(until(lambda: '[clip.point_2]' in read(file), 10), way + ': both are in the file, the one of the person with a number'); now = read(file); ok(now.startswith(theirs.rstrip()) and now.count('[clip.point]') == 1, way + ': and the one of the agent is as it was written')
            if way == 'watch': press('Undo'); time.sleep(2); press('Save'); ok(until(lambda: read(file) != now, 10), 'watch: one step back'); press('Redo'); time.sleep(2); press('Save'); ok(until(lambda: read(file) == now, 10), 'watch: and one forward, to the byte')
        elif way != 'draw':
            ok(until(lambda: says('Two versions of character.toml')) and seen('Keep mine') and seen("Take the agent's", 'Take the file'), way + ': the person is asked which one should go on'); ok(read(file) == theirs, way + ': nothing is written meanwhile'); shot(way + '-question')
            if way == 'watch-keep':
                press('Keep mine'); time.sleep(2); order('end'); time.sleep(5); shot(way + '-4-kept'); press('Save'); ok(until(lambda: read(file) == mine, 10), 'watch-keep: the file is the one of the person, to the byte'); ok(read(f + '/drawing.svg') == drawn, 'watch-keep: the drawing is as it was'); ok(subprocess.run([bonekit, 'check', f]).returncode == 0, 'watch-keep: bonekit check takes the file'); end(); continue
            press("Take the agent's", 'Take the file'); time.sleep(2); order('end'); time.sleep(5); shot('watch-4-taken'); ok(read(file) == theirs, 'watch: the file is the one of the agent, to the byte')
            press('Undo'); time.sleep(2); press('Save'); ok(until(lambda: '# by the agent' not in read(file), 10) and read(file).startswith(was.rstrip()) and read(file).count('[clip.point]') == 1, 'watch: one step back brings the movement of the person'); mine = read(file); press('Redo'); time.sleep(2); press('Save'); ok(until(lambda: read(file) == theirs, 10), 'watch: and one forward the one of the agent, to the byte')
        else:
            order('end'); time.sleep(6); shot('draw-4-answer'); ok(not says('Two versions') and not says('Not used'), 'draw: the answer of the agent is used'); seen('Keep') and press('Keep'); time.sleep(1); press('Save'); ok(until(lambda: '[clip.point_2]' in read(file), 10), 'draw: the one of the person has got a number'); now = read(file); ok(now.startswith(theirs.rstrip()) and now.count('[clip.point]') == 1 and now.count('[clip.point_2]') == 1, 'draw: both are in the file, and nothing else has changed')
        ok(subprocess.run([bonekit, 'check', f]).returncode == 0, way + ': bonekit check takes the file'); ok(read(f + '/drawing.svg') == drawn, way + ': the drawing is as it was'); shot(way + '-5-saved'); end()
    shutil.rmtree(go); os.makedirs(go); last[0] = 0; f = home + '/Bonekit/nubi'; os.makedirs(f); dog = lambda n: read(f'{here}/alive/{n}'); open(f + '/drawing.svg', 'w', encoding='utf8', newline='').write(dog('dog.svg'))
    start(folder=f); time.sleep(6); press('Make it move'); time.sleep(1); everything(); types('Grow a walk'); enter(); order('guide alive'); time.sleep(2); shot('5-has-all'); press('Add a movement'); time.sleep(2); shot('6-wall'); ok(until(lambda: says('just now. Add more when it is done'), 15), f"the wall says that an agent is at work: {[t[1] for t in tree() if 'agent' in t[1].lower()][:4]}"); ok(not seen('Add Wobble') and not seen('Show me the arm'), 'and takes nothing meanwhile'); press('Add a movement')
    order('write ' + made('moves', dog('dog-moves.svg'), dog('dog.toml'))); ok(until(lambda: os.path.exists(f + '/character.toml')), 'the agent has made it move'); time.sleep(2); order('end'); time.sleep(6); shot('7-done'); seen('Keep') and press('Keep'); time.sleep(2); press('Add a movement'); ok(until(lambda: seen('Add Wobble')), 'afterwards the wall takes movements again'); press('Add Wobble'); time.sleep(3); press('Save'); ok(until(lambda: '[clip.wobble' in read(f + '/character.toml'), 10), 'and one is added and saved'); shot('8-added'); end(); no_crash()
def kept():
    """What a person saves while the stand-in agent works from Watch, and the agent knows only the older files."""
    at_hand(); HOP = '\n\n# by the agent\n[clip.hop]\nlength = 1\nhips = [[0, 0], [0.5, 9], [1, 0]]\n'; here_ = {}
    def on(n): return not os.environ.get('PART') or str(n) in os.environ['PART']
    def begin(way):
        anew(); here_.update(way=way, n=0, f=f'{home}/Bonekit/kirana-{way}'); shutil.copytree('characters/kirana', here_['f']); start(folder=here_['f']); time.sleep(6); return files()
    def files(): return [read(f"{here_['f']}/{n}") for n in ('character.toml', 'drawing.svg')]
    def asked(words='Grow a point'): press('Say what should change', 'What should change here'); types(words); enter()
    def saves(name):
        before = files(); press('Save'); ok(until(lambda: files() != before, 10), f"{here_['way']}: {name} is saved while the agent works"); return files()
    def writes(data, drawing, why):
        here_['n'] += 1; mark = f"{here_['way']}-{here_['n']}"; before = [os.stat(f"{here_['f']}/{n}").st_mtime_ns for n in ('character.toml', 'drawing.svg')]
        order('write ' + made('theirs-' + mark, drawing, data)); ok(until(lambda: [os.stat(f"{here_['f']}/{n}").st_mtime_ns for n in ('character.toml', 'drawing.svg')] != before), f'{mark}: the agent writes {why}'); time.sleep(3); shot(mark); told(mark); return files()
    def question(): return seen('Keep mine') is not None and says('Two versions of')
    def done(): order('end'); time.sleep(5); anew()
    def block(text, name): m = re.search(r'(?m)^\[clip\.' + name + r'\]\n(?:(?!\[).*\n?)*', text); return re.sub(r'(\n\s*(#.*)?)+$', '', m.group(0)) if m else None
    def takes(): ok(subprocess.run([bonekit, 'check', here_['f']]).returncode == 0, here_['way'] + ': bonekit check takes the file')
    def back(mine): press('Undo'); time.sleep(2); press('Save'); ok(until(lambda: files() == mine, 10), here_['way'] + ': one step back and a save, and both files are as the person had them, to the byte')
    # 1. The movement of the person is not in the file of the agent.
    if on(1): was, drawn = begin('gone'); asked(); press('Add a movement'); press('Add Point'); time.sleep(3); mine = saves('the movement'); point = block(mine[0], 'point'); now = writes(was.rstrip() + HOP, drawn, 'an older file with another movement')
    if on(1): ok(not question() and block(now[0], 'point') == point and '[clip.hop]' in now[0] and now[1] == drawn, 'gone: both are in the file, and nobody is asked'); ok(says('Yours is kept: point'), 'gone: the window says what was kept'); ok(any(t[1].startswith('hop') for t in tree()), 'gone: the work of the agent is seen at once'); press('Chat'); time.sleep(1); shot('gone-chat'); ok(says('The agent wrote over what you had saved, and it is back: point'), 'gone: and the chat says it'); takes()
    if on(1): again = writes(was.rstrip() + HOP, drawn, 'the same older file once more'); ok(block(again[0], 'point') == point and '[clip.hop]' in again[0] and not question(), 'gone: and once more'); done(); ok(files() == again, 'gone: the end of the message changes nothing'); close(); ok(until(lambda: p.poll() is not None, 40), 'gone: it closes, and asks nothing'); end(); ok(files() == again, 'gone: nor does closing'); start(folder=here_['f']); time.sleep(4); count = [t[1] for t in tree() if re.search(r'\b22\b', t[1])]; ok((seen('point') is not None or count) and files() == again, f'gone: and both are there after opening {count[:2]}'); end()
    # 2. Two with one name, and a second message.
    if on(2): was, drawn = begin('name'); asked(); press('Add a movement'); press('Add Point'); time.sleep(3); mine = saves('the movement'); point = block(mine[0], 'point'); theirs = was.rstrip() + HOP.replace('hop', 'point'); now = writes(theirs, drawn, 'another movement with the same name')
    if on(2): ok(not question() and now[0].startswith(theirs.rstrip()) and block(now[0], 'point_2') == point.replace('[clip.point]', '[clip.point_2]') and now[1] == drawn, 'name: both are in the file, the one of the person with a number'); ok(says('point as point_2'), 'name: the window says so'); takes(); back(mine); done()
    if on(2): asked('Grow more'); press('Add a movement') if not seen('Add Wobble') else None; press('Add Wobble'); time.sleep(3); two = saves('a second movement'); now = writes(mine[0].rstrip() + HOP, drawn, 'in the second message a file from its beginning'); ok(not question() and block(now[0], 'wobble') == block(two[0], 'wobble') and block(now[0], 'point') == point and '[clip.hop]' in now[0], 'name: what was saved in the second message stays too'); done(); end()
    # 3. Only some lines of the file as it is.
    if on(3): was, drawn = begin('lines'); asked(); press('Add a movement'); press('Add Point'); time.sleep(3); mine = saves('the movement'); theirs = re.sub(r'(?m)^length = [\d.]+', 'length = 1.75', mine[0], count=1); assert theirs != mine[0]; now = writes(theirs, drawn, 'one other line in the file as it is'); ok(now == [theirs, drawn] and not question() and not says('Yours is kept'), 'lines: the file stays as the agent wrote it, to the byte, without a word'); done(); ok(files() == [theirs, drawn], 'lines: also after the end'); back(mine); end()
    # 4. Both have changed the same thing: the question, and both answers, and closing and a crash while it stands.
    if on(4): was, drawn = begin('asks'); press('Add a movement'); press('Add Point'); time.sleep(3); press('Save'); time.sleep(2); first = files(); asked(); press('Design'); time.sleep(1); press('Quick'); time.sleep(2); mine = saves('another speed'); theirs = re.sub(r'(\[clip\.point\]\n(?:(?!\[).*\n)*?length = )[\d.]+', r'\g<1>7.5', first[0]); assert theirs != first[0]
    if on(4): now = writes(theirs, drawn, 'another length of the same movement'); ok(until(question), 'asks: the person is asked'); ok(now == [theirs, drawn], 'asks: nothing is written meanwhile'); press('Keep mine'); ok(until(lambda: files() == mine, 10), 'asks: Keep mine, and the files are those of the person, to the byte'); takes()
    if on(4): writes(theirs, drawn, 'the same once more'); ok(until(question), 'asks: the person is asked again'); press("Take the agent's", 'Take the file'); time.sleep(2); taken_ = tomllib.loads(files()[0])['clip']['point']; own_, his = (tomllib.loads(t)['clip']['point'] for t in (mine[0], theirs)); ok(taken_ == {**own_, 'length': his['length']} and files()[1] == drawn, 'asks: the one of the agent, and only the length, which was asked about, is the one of the agent'); back(mine)
    if on(4): writes(theirs.replace('7.5', '6.5'), drawn, 'a third one'); ok(until(question), 'asks: and a third time'); done(); ok(question(), 'asks: the question outlives the agent'); close(); time.sleep(4); shot('asks-closing'); told('asks, closing'); ok(p.poll() is None and question(), 'asks: closing does not pass it by'); end(); ok(files() == [theirs.replace('7.5', '6.5'), drawn], 'asks: the file of the agent is there after a crash'); start(folder=here_['f']); time.sleep(4); shot('asks-after-a-crash'); told('asks, after a crash'); press('Save'); ok(until(lambda: files() == mine, 10), 'asks: and the one of the person is in the window, to the byte'); end()
    # 5. A shape that the hand has moved.
    if on(5): was, drawn = begin('drawing'); asked(); press('Draw'); time.sleep(3); layer('sash'); chord('Right'); time.sleep(1); mine = saves('a shape that was moved'); ok(mine[1] != drawn, 'drawing: it is another drawing'); DOT = '<path id="dot" d="M40 40h9v9z"/>\n'; at_ = drawn.rindex('</svg>'); now = writes(was, drawn[:at_] + DOT + drawn[at_:], 'an older drawing with a dot'); gone_ = [l for l in mine[1].splitlines() if l not in drawn.splitlines()]; ok(gone_ and all(l in now[1].splitlines() for l in gone_) and 'id="dot"' in now[1] and not question(), 'drawing: the moved shape and the dot are both there'); ok(says('Yours is kept: '), 'drawing: the window says it'); takes(); back(mine); done(); end()
    # 6. Taken away again and saved, after the agent has read the file.
    if on(6): was, drawn = begin('undone'); asked(); press('Add a movement'); press('Add Point'); time.sleep(3); mine = saves('the movement'); press('Undo'); time.sleep(1); saves('that it is gone'); now = writes(mine[0].rstrip() + HOP, drawn, 'a file with the movement that was taken away'); ok(question() or block(now[0], 'point') is None and '[clip.hop]' in now[0], 'undone: it does not come back without a word'); print('FOUND undone: asked', question(), 'point', block(now[0], 'point') is not None); done(); end()
    # 7. Take back does not take what the person has saved, or asks.
    if on(7): was, drawn = begin('back'); asked(); press('Add a movement'); press('Add Point'); time.sleep(3); mine = saves('the movement'); writes(was.rstrip() + HOP, drawn, 'an older file'); done(); press('Chat'); time.sleep(1); shot('back-before'); told('before Take back'); press('Take back'); time.sleep(3); shot('back-after'); told('after Take back'); now = files(); ok(block(now[0], 'point') is not None or seen('Take all of it back') is not None, 'back: what the person has saved does not go without a word'); print('FOUND back: point', block(now[0], 'point') is not None, 'hop', '[clip.hop]' in now[0], 'asks', seen('Take all of it back') is not None); end()
    # 8. Saved between two messages, and the agent writes from its memory of the first.
    if on(8): was, drawn = begin('between'); asked(); first = writes(was.rstrip() + HOP, drawn, 'its first answer'); done(); press('Add a movement'); press('Add Point'); time.sleep(3); mine = saves('the movement'); asked('Grow more'); now = writes(first[0].replace('0.5, 9', '0.5, 12'), drawn, 'from its memory'); done(); press('Chat'); time.sleep(1); shot('between-chat'); told('between two messages'); ok(block(now[0], 'point') is not None or says('What you had saved before this message is gone: point. Undo brings it back.'), 'between: the chat says what is gone'); press('Watch'); time.sleep(1); back(mine); end(); no_crash()
exec(compile(read(here + '/chat.py'), 'chat.py', 'exec')); exec(compile(read(here + '/two.py'), 'two.py', 'exec')); exec(compile(read(here + '/faces_agent.py'), 'faces_agent.py', 'exec'))
{'faces': faces, 'two': two, 'worked': worked, 'mends': mends, 'only': only, 'half': half, 'taken': taken, 'ai': ai, 'rest': rest, 'ends': ends, 'welcome': welcome, 'added': added, 'kept': kept, 'crash': crash, 'chat': chat, 'apart': apart, 'watch': watch, 'stand': stand, 'closed': closed, 'look': look, 'real': real}[what]()
print('ok    ALL OF ' + what.upper() if not wrong else f'::error::gallery {what}: {wrong} wrong'); sys.exit(wrong > 0)
