# chat.py: the chat of alpha.24 with the stand-in agents. It is read into gallery.py and uses its mouse, its keys and its orders.
# only: a wish for one clip. half: work that was cut off. taken: Take the file, then Take back. ai: the limit, no credits and a long chat with the packed
# bonekit-ai and the fake gateway of the repository. rest: half an hour without a word. ends: how soon a message about one clip ends. welcome: the two ways to an agent.
import urllib.request
try: import tomllib
except ImportError: import tomli as tomllib
SAY = ('Say what should change', 'What should change here')
def part(n): return not os.environ.get('PART') or str(n) in os.environ['PART']
def exact(name): return next((t for t in tree() if t[1] == name and t[4] > 0), None)
def tell(words): press(*SAY); types(words); enter()
def aged():
    """While the editor is closed: every conversation was used last an hour earlier."""
    t = read(settings + '/chat.txt'); new = re.sub(r'(?m)^(last\t[^\t]*\t)(\d+)', lambda m: m[1] + str(int(m[2]) - 3600), t); ok(new != t, 'the editor remembers when a conversation was used last'); open(settings + '/chat.txt', 'w', encoding='utf8', newline='').write(new)
def both(f): return [read(f'{f}/{n}') for n in ('character.toml', 'drawing.svg')]
def clip_of(text, name): m = re.search(r'(?m)^\[(?:clip\.)?' + name + r'\]\n(?:(?!\[).*\n?)*', text); return re.sub(r'(\n\s*(#.*)?)+$', '', m.group(0)) if m else None
def beside(name, text=None):
    f = f'{home}/Bonekit/{name}'
    if text is None: os.path.exists(f) and os.remove(f)
    else: open(f, 'w', encoding='utf8', newline='').write(text)
def heard(f=None):
    f = f or home + '/Bonekit/heard.jsonl'; return [json.loads(l) for l in open(f, encoding='utf8') if l.endswith('\n')] if os.path.exists(f) else []
def prompts(f=None): return [''.join(c.get('text', '') + '\n' for c in m['params']['prompt']) for m in heard(f) if m.get('method') == 'session/prompt']
def shows(way): print(f'      {way}:', [t[1][:150] for t in tree() if re.search(r'change|Change|finish|Keep|Take|back|cut off|Done|Stop|began|begins|credit|nly|agent', t[1])][:40], flush=True)
def hero(name):
    f = f'{home}/Bonekit/{name}'; shutil.copytree('characters/kirana', f); return f
def takes(f, way): r = subprocess.run([bonekit, 'check', f], capture_output=True, text=True); return ok(r.returncode == 0, f'{way}: bonekit check takes the files' + ('' if r.returncode == 0 else ' ' + (r.stdout + r.stderr)[:500]))
def same_data(a, b): return tomllib.loads(a) == tomllib.loads(b)
HURT = '[0.26, [50, 6,', '[0.26, [-90, 6,'
def red(f):
    """What a good agent makes of "red in attack": the packed recolor in a copy. And the same with another clip changed too, and with the whole drawing red."""
    g = f + '-good'; shutil.copytree(f, g); r = subprocess.run([bonekit, 'recolor', g, '#E8303A', '--clip', 'attack'], capture_output=True, text=True, encoding='utf8'); print('     ', (r.stdout + r.stderr).strip()[:600], flush=True); ok(r.returncode == 0, 'bonekit recolor makes attack red'); good = both(g)
    assert good[0].count(HURT[0]) == 1; more = [good[0].replace(*HURT), good[1]]; every = [good[0], good[1]]
    for s in '#6B3F86', '#4C2A66', '#40225A': every[1] = every[1].replace(s, '#20A040')
    assert every[1] != good[1]; return g.replace('/', os.sep), good, more, every
def writes(f, name, files):
    before = os.stat(f + '/character.toml').st_mtime_ns; order('write ' + made(name, files[1], files[0])); return ok(until(lambda: os.stat(f + '/character.toml').st_mtime_ns != before), f'{name}: the agent has written')
def ended(way, most=90): chat_tab(); order('end'); yes = until(lambda: exact('Take back') and not exact('Stop'), most); ok(yes, f'{way}: the message ends'); time.sleep(4); what != 'taken' and ok(not says('What you had saved before this message is gone'), f'{way}: no word of a loss that there was not'); anew()
def back(f, was, way): press('Take back'); ok(until(lambda: both(f) == was, 15), f'{way}: Take back, and both files are as before, to the byte')
def chat_tab(): press('Chat'); time.sleep(1)

def only():
    at_hand(); f = hero('kirana-only'); was = both(f); g, good, more, every = red(f); start(folder=f); time.sleep(6); slow = re.sub(r'(\[attack\]\nlength = )[\d.]+', r'\g<1>1.75', was[0]); assert slow != was[0]; plain = [slow.replace(*HURT), was[1]]
    if part(1): # It hears once that another clip has changed, and mends it.
        beside('answer', g); n = len(prompts()); tell('Grow red in attack'); writes(f, 'more-1', more); ended('1'); shot('1-mended'); said = prompts()[n:]
        ok(len(said) == 2 and 'these clips look different now too: hurt.' in said[1], f'1: the agent hears once which other clip has changed: {[s[-700:][:260] for s in said[1:]]}'); ok(both(f) == good and not says('Also changed'), '1: it has mended that, and the card says nothing of it'); takes(f, '1'); chat_tab(); back(f, was, '1')
    if part(2): # It leaves it. The card names them, one press keeps only what was meant, and that can be undone, saved, closed and opened.
        beside('answer', 'That is how it should be.'); tell('Grow attack slower'); writes(f, 'more-2', plain); ended('2'); chat_tab(); until(lambda: says('Also changed'), 20); shot('2-also'); shows('2'); row = [t[1] for t in tree() if 'Also changed' in t[1]]
        ok(says('Also changed hurt') or row and exact('hurt'), f'2: the card names the other clip: {row}'); ok(not any('attack' in r for r in row), '2: and not the one that was meant'); ok(both(f) == plain, '2: nothing is changed without a press')
        press('Keep only attack'); ok(until(lambda: both(f) != plain, 15), '2: Keep only attack writes the files'); time.sleep(3); kept = both(f); shot('2-only'); ok(same_data(kept[0], slow) and kept[1] == was[1], '2: hurt is as before, and attack is slower'); ok(not says('Also changed'), '2: and the card says nothing more of it'); takes(f, '2')
        press('Undo'); time.sleep(2); press('Save'); ok(until(lambda: both(f) == plain, 10), '2: one step back, and both are changed again'); press('Redo'); time.sleep(2); press('Save'); ok(until(lambda: both(f) == kept, 10), '2: and one forward')
        close(); ok(until(lambda: p.poll() is not None, 40), '2: it closes'); end(); ok(both(f) == kept, '2: nothing has changed by closing'); start(folder=f); time.sleep(5); shot('2-opened'); ok(both(f) == kept and not says('Two versions'), '2: opened again it is the same'); end(); [open(f'{f}/{n}', 'w', encoding='utf8', newline='').write(t) for n, t in zip(('character.toml', 'drawing.svg'), was)]; start(folder=f); time.sleep(6)
    if part(3): # Take back after it was named, and Bring it back.
        beside('answer', 'That is how it should be.'); tell('Grow red in attack'); writes(f, 'more-3', more); ended('3'); chat_tab(); until(lambda: says('Also changed'), 20); back(f, was, '3'); press('Bring it back'); ok(until(lambda: both(f) == more, 15), '3: Bring it back, to the byte'); shot('3-again'); back(f, was, '3 once more')
    if part(4): # The drawing itself has another colour: every clip shows it. Keep only asks the agent where the two cannot be told apart, or does it alone.
        beside('answer', 'That is how it should be.'); tell('Grow red in attack'); writes(f, 'every-4', every); ended('4'); chat_tab(); ok(until(lambda: says('Also changed'), 30), '4: another colour everywhere is named'); shot('4-also'); shows('4'); beside('answer', g); n = len(prompts()); press('Keep only attack'); time.sleep(3); asked = len(prompts()) > n or says('Only attack was meant')
        if asked: print('FOUND 4: the agent is asked to do it'); order('end'); time.sleep(8); anew()
        else: print('FOUND 4: the editor does it alone'); ok(same_data(both(f)[0], good[0]) and '#20A040' not in both(f)[1], '4: the old colour is back in every other clip')
        shot('4-only'); takes(f, '4'); end(); [open(f'{f}/{n}', 'w', encoding='utf8', newline='').write(t) for n, t in zip(('character.toml', 'drawing.svg'), was)]; start(folder=f); time.sleep(6)
    if part(5): # The whole character was meant: nobody is bothered, and the word for the editor is never seen.
        beside('answer', 'EVERYWHERE'); tell('Grow attack and all the others green'); writes(f, 'every-5', every); ended('5'); chat_tab(); time.sleep(8); shot('5-everywhere'); ok(not says('Also changed') and not says('EVERYWHERE'), '5: a wish for the whole character bothers nobody'); ok(both(f) == every, '5: and stays'); back(f, was, '5')
    if part(6): # What the person saves meanwhile is no change of the agent.
        beside('answer', 'That is how it should be.'); tell('Grow red in attack'); press('Add a movement'); press('Add Nod'); time.sleep(3); press('Save'); ok(until(lambda: '[clip.nod]' in both(f)[0], 10), '6: a movement is saved while the agent works'); nod = clip_of(both(f)[0], 'nod'); writes(f, 'good-6', good); ended('6'); chat_tab(); time.sleep(8); shot('6-saved'); shows('6')
        ok(not says('Also changed'), '6: the movement of the person is not named as a change of the agent'); ok(clip_of(both(f)[0], 'nod') == nod, '6: and it is in the file'); press('Take back'); time.sleep(4); seen('Take all of it back') and print('FOUND 6: it asks first'); ok(clip_of(both(f)[0], 'nod') == nod, '6: Take back leaves it'); shot('6-back')
    if part(7): # Red in attack, and hurt is changed as well. The editor does it alone, or asks the agent and says so.
        end(); [open(f'{f}/{n}', 'w', encoding='utf8', newline='').write(t) for n, t in zip(('character.toml', 'drawing.svg'), was)]; start(folder=f); time.sleep(6)
        beside('answer', 'That is how it should be.'); tell('Grow red in attack'); writes(f, 'more-7', more); ended('7'); chat_tab(); ok(until(lambda: says('Also changed hurt'), 30), '7: the card names the other clip'); n = len(prompts()); press('Keep only attack'); time.sleep(6); asked = len(prompts()) > n; print('FOUND 7: ' + ('the agent is asked to do it' if asked else 'the editor does it alone')); ok(both(f) == more and says('Only attack was meant to change. Make hurt look as before again.') if asked else same_data(both(f)[0], good[0]), '7: hurt is as before, or the chat shows what the agent is asked and nothing is written by then'); takes(f, '7'); shot('7-only'); shows('7')
    if part(7): # The same with one part that is red: the editor does it alone.
        end(); [open(f'{f}/{n}', 'w', encoding='utf8', newline='').write(t) for n, t in zip(('character.toml', 'drawing.svg'), was)]; h = f + '-staff'; shutil.copytree(f, h); subprocess.run([bonekit, 'recolor', h, '#E8303A', '--clip', 'attack', '--part', 'staff'], capture_output=True); staff = both(h); assert staff != was; start(folder=f); time.sleep(6); anew()
        beside('answer', 'That is how it should be.'); tell('Grow the staff red in attack'); writes(f, 'staff-7', [staff[0].replace(*HURT), staff[1]]); ended('7, staff'); ok(until(lambda: says('Also changed hurt'), 30), '7, staff: the card names the other clip'); n = len(prompts()); press('Keep only attack'); time.sleep(6); shot('7-staff'); ok(len(prompts()) == n and same_data(both(f)[0], staff[0]), '7, staff: the editor does it alone, hurt is as before, and the staff is red in attack'); takes(f, '7, staff')
    if part(8): # A Take back while the agent works on the next message lasts.
        end(); [open(f'{f}/{n}', 'w', encoding='utf8', newline='').write(t) for n, t in zip(('character.toml', 'drawing.svg'), was)]; start(folder=f); time.sleep(6); anew(); beside('answer', 'That is how it should be.'); tell('Grow attack slower'); writes(f, 'slow-8', [slow, was[1]]); ended('8'); tell('Grow hurt further'); press('Chat'); press('Take back'); ok(until(lambda: both(f) == was, 15), '8: taken back while the agent works, to the byte'); bent = [was[0].replace(*HURT), was[1]]; writes(f, 'bent-8', bent); ended('8, second'); time.sleep(4); shot('8-cards'); shows('8')
        ok(both(f) == bent, '8: only the second change is in the file'); ok(not says('Also changed'), '8: and the card does not speak of the first'); press('Take back'); time.sleep(3); ok(both(f) == was, '8: Take back of the second does not bring the first again')
    if part(9): # A question about another clip says nothing about the card of an older message.
        end(); [open(f'{f}/{n}', 'w', encoding='utf8', newline='').write(t) for n, t in zip(('character.toml', 'drawing.svg'), was)]; start(folder=f); time.sleep(6); anew(); tell('Grow attack slower'); writes(f, 'slow-9', [slow, was[1]]); ended('9'); n = len(prompts()); tell('why does hurt look so stiff'); ok(until(lambda: len(prompts()) > n and not exact('Stop'), 30), '9: a question is answered'); time.sleep(10); shot('9-question'); shows('9'); ok(not says('Also changed') and not says('Keep only'), '9: the card of the message before stays as it was'); ok(both(f) == [slow, was[1]], '9: and so do the files')
    if part(0): # Keep only while the agent has written for the next message: it does something, or it stays and says why.
        end(); [open(f'{f}/{n}', 'w', encoding='utf8', newline='').write(t) for n, t in zip(('character.toml', 'drawing.svg'), was)]; start(folder=f); time.sleep(6); anew(); beside('answer', 'That is how it should be.'); tell('Grow attack slower'); writes(f, 'both-0', plain); ended('0'); until(lambda: says('Also changed'), 20); tell('Grow more'); more0 = [plain[0].rstrip() + '\n\n[clip.hop]\nlength = 0.5\nhips = [[0, 0], [0.25, 9], [0.5, 0]]\n', was[1]]; writes(f, 'more-0', more0); time.sleep(3); there = exact('Keep only attack')
        if there: press('Keep only attack'); time.sleep(4); shot('0-pressed'); shows('0'); ok(exact('Keep only attack') or both(f) != more0 or says('Only attack was meant'), '0: the press does something, or the button stays')
        else: print('FOUND 0: the button is not there while the agent works')
        order('end'); time.sleep(5)
    end(); no_crash()

def half():
    at_hand(); f = hero('kirana-half'); was = both(f); start(folder=f); time.sleep(6); broken = lambda: '[clip.half]' in both(f)[0]
    def card(way):
        ok(until(lambda: says('Not finished'), 60), f'{way}: the card says Not finished'); chat_tab(); shot(way + '-card'); shows(way); ok(says('The character cannot be built like this. Take it back, or let the agent finish.') and exact('Let it finish') and exact('Take back') and not exact('Keep'), f'{way}: it offers Take back and Let it finish, and no Keep'); ok(broken(), f'{way}: the files are the unfinished ones')
    if part(1): tell('halve wait'); ok(until(broken), 'hand: the agent is in the middle of a change'); press('Stop'); card('hand'); back(f, was, 'hand'); ok(not says('Not finished'), 'hand: and nothing is unfinished any more')
    if part(2): n = len(prompts()); tell('halve'); ok(until(lambda: says('It is whole now.'), 60), 'told: files that do not build are named to the agent, and it mends them'); time.sleep(4); ok(len(prompts()) == n + 2 and 'the files do not build now' in prompts()[-1], 'told: once, in the same message'); chat_tab(); shot('told'); ok(exact('Keep') and not says('Not finished') and not broken(), 'told: that is a result'); takes(f, 'told'); back(f, was, 'told')
    if part(3): beside('stubborn', ''); n = len(prompts()); tell('halve'); card('stubborn'); ok(len(prompts()) == n + 2, 'stubborn: the agent was told once, and not for ever'); beside('stubborn'); press('Let it finish'); ok(until(lambda: not broken(), 60) and until(lambda: exact('Keep'), 60), 'stubborn: Let it finish, and it is a result'); time.sleep(3); shot('finished'); takes(f, 'stubborn'); ok(not says('Not finished'), 'stubborn: one card for both'); back(f, was, 'stubborn, both messages')
    if part(4): tell('halve die'); card('die'); press('Let it finish'); ok(until(lambda: not broken(), 60) and until(lambda: exact('Keep'), 60), 'die: the agent is started again and finishes'); time.sleep(3); back(f, was, 'die')
    if part(5): # The person has saved a movement, and then the agent breaks off in the middle of an older file.
        anew(); tell('Grow'); press('Add a movement'); press('Add Nod'); time.sleep(3); press('Save'); ok(until(lambda: '[clip.nod]' in both(f)[0], 10), 'saved: a movement is saved while the agent works'); nod = clip_of(both(f)[0], 'nod'); press('Chat'); writes(f, 'half-old', [was[0].rstrip() + '\n\n[clip.half]\nbones = 1\n', was[1]]); time.sleep(2); shot('saved-broken'); shows('saved, broken'); press('Stop'); ok(until(lambda: says('Not finished'), 60), 'saved: the card says Not finished'); shot('saved-stopped'); shows('saved, stopped')
        now = both(f)[0]; print('FOUND saved: nod', clip_of(now, 'nod') is not None, 'half', '[clip.half]' in now, 'gone', says('is gone'), 'asks', bool(seen('Keep mine'))); press('Take back'); time.sleep(4); shot('saved-back'); shows('saved, back'); exact('Take all of it back') and print('FOUND saved: it asks first'); ok(clip_of(both(f)[0], 'nod') == nod or exact('Take all of it back'), 'saved: Take back leaves the movement of the person, or asks'); anew()
    if part(7): # A wish for everything that was cut off stays one after Let it finish.
        end(); [open(f'{f}/{n}', 'w', encoding='utf8', newline='').write(t) for n, t in zip(('character.toml', 'drawing.svg'), was)]; start(folder=f); time.sleep(6)
        anew(); tell('Grow her hair green in every clip'); press('Chat'); green = [was[0] + '\n[clip.half]\nbones = 1\n', was[1].replace('#6B3F86', '#20A040')]; assert green[1] != was[1]; writes(f, 'green-half', green); time.sleep(1); press('Stop'); ok(until(lambda: says('Not finished'), 60), 'all: the card says Not finished'); press('Let it finish'); ok(until(lambda: not broken(), 60) and until(lambda: exact('Keep'), 60), 'all: and it finishes'); time.sleep(12); shot('all-finished'); shows('all'); ok(not says('Also changed') and not says('Keep only'), 'all: the wish was for everything, and nobody is bothered'); ok('#20A040' in both(f)[1], 'all: it is green'); back(f, was, 'all'); anew()
    if part(8): # Somebody else saves a comment while the files do not build: still no result.
        tell('halve wait'); until(broken); press('Stop'); ok(until(lambda: says('Not finished'), 60), 'comment: the card says Not finished'); open(f + '/character.toml', 'a', newline='').write('# a word of somebody else\n'); time.sleep(6); chat_tab(); shot('comment'); shows('comment'); ok(says('Not finished') and not exact('Keep'), 'comment: another save does not make it a result'); exact('Take back') and press('Take back'); time.sleep(3)
    if part(9): # After a long rest the new agent does not begin: the words of the person are not lost.
        end(); shutil.rmtree(f); shutil.copytree('characters/kirana', f); start(folder=f); time.sleep(6); tell('remember that her cheeks are always yellow'); time.sleep(6); close(); until(lambda: p.poll() is not None, 40); end(); aged(); start(folder=f); time.sleep(8); press('Go on with the earlier conversation'); ok(until(lambda: says('I said this then.'), 60), 'start: the earlier conversation comes back')
        agent = home + '/.local/bin/claude-agent-acp' + ('.exe' if win else ''); os.replace(agent, agent + '.real'); open(agent, 'w').write('#!/bin/sh\nexit 3\n'); os.chmod(agent, 0o755); tell('hello again'); ok(until(lambda: says('This chat was long and has rested'), 60), 'start: the chat begins anew'); ok(until(lambda: exact('Try again'), 60), 'start: the agent does not begin, and the chat says so'); shot('start-failed'); shows('start'); n = len(prompts()); os.remove(agent); os.replace(agent + '.real', agent); press('Try again'); ok(until(lambda: len(prompts()) > n, 60), 'start: tried again'); last = prompts()[-1]; print('     ', last[:800]); ok('yellow' in last or any(m.get('method') == 'session/resume' for m in heard()[-6:]), 'start: with what the person had said'); time.sleep(3)
    if part(6): # Closed in the middle, and opened.
        end(); shutil.rmtree(f); shutil.copytree('characters/kirana', f); start(folder=f); time.sleep(6); tell('halve wait'); until(broken); press('Stop'); card('closed'); close(); time.sleep(4); shot('closed-asks'); shows('closing'); p.poll() is None and print('FOUND closed: it does not close at once'); end(); start(folder=f); time.sleep(6); shot('closed-opened'); print('FOUND opened with unfinished files:', [t[1][:160] for t in tree() if re.search('mistake|cannot|error|build|bone|half', t[1])][:8]); ok(p.poll() is None, 'closed: the editor opens files that do not build and lives')
    end(); no_crash()

def taken():
    at_hand()
    for way in [w for i, w in enumerate(('before', 'between', 'after', 'all', 'none'), 1) if part(i)]:
        anew(); f = hero('kirana-' + way); start(folder=f); time.sleep(6); press('Add a movement'); press('Add Point'); time.sleep(3); press('Save'); ok(until(lambda: '[clip.point]' in both(f)[0], 10), way + ': there is a movement'); first = both(f); tell('Grow a point'); own = []
        def adds(name):
            not seen('Add ' + name) and press('Add a movement'); press('Add ' + name); time.sleep(3); press('Save'); n = name.lower(); ok(until(lambda: f'[clip.{n}]' in both(f)[0], 10), f'{way}: {name} is saved'); own.append((n, clip_of(both(f)[0], n)))
        if way in ('before', 'all'): adds('Nod')
        # The same thing changed by both.
        press('Watch'); layer('point'); press('Design'); time.sleep(1); press('Quick'); time.sleep(2); press('Save'); ok(until(lambda: clip_of(both(f)[0], 'point') != clip_of(first[0], 'point'), 10), way + ': the person has made it quicker'); mine = both(f); quick = clip_of(mine[0], 'point')
        if way in ('between', 'all'): adds('Sad' if way == 'between' else 'Cheer')
        theirs = re.sub(r'(\[clip\.point\]\n(?:(?!\[).*\n)*?length = )[\d.]+', r'\g<1>7.5', first[0]); assert theirs != first[0]; writes(f, 'theirs-' + way, [theirs, first[1]]); ok(until(lambda: seen('Keep mine')), way + ': the person is asked'); shot(way + '-question'); press("Take the agent's", 'Take the file'); time.sleep(3); ok('7.5' in clip_of(both(f)[0], 'point'), way + ': Take the file, and it is the one of the agent')
        print('FOUND', way, 'after Take the file:', {n: clip_of(both(f)[0], n) is not None for n, _ in own}); there = [o for o in own if clip_of(both(f)[0], o[0])]
        if way in ('after', 'all'): adds('Wobble'); there.append(own[-1])
        ended(way); had = both(f); chat_tab(); shot(way + '-card'); shows(way); press('Take back'); time.sleep(4); shot(way + '-back'); shows(way + ', back'); asks = exact('Take all of it back') is not None; now = both(f)
        if asks: print('FOUND', way, 'it asks first'); ok(now == had, way + ': nothing is taken before the answer')
        else:
            ok(clip_of(now[0], 'point') == quick, way + ': the quicker movement of the person is back, to the byte'); ok(all(clip_of(now[0], n) == t for n, t in own), f'{way}: and all that the person has saved: {[n for n, _ in own]}'); press('Bring it back'); ok(until(lambda: both(f) == had, 15), way + ': Bring it back, to the byte')
        takes(f, way); end()
    no_crash()

# --- Bonekit AI: the packed bonekit-ai, the fake gateway, and the stand-in in the place of opencode. All of it in one folder; no password store is touched. ---
fake = None
def gateway(path, **body): return json.load(urllib.request.urlopen(urllib.request.Request(f'{fake}/fake/{path}', json.dumps(body).encode(), {'content-type': 'application/json'}), timeout=20))
def service(credits, name='trial', own_agent=True):
    """A fresh folder for Bonekit AI, signed in with so many credits, or not at all with None."""
    global fake
    if not fake: g = subprocess.Popen([os.environ.get('NODE') or shutil.which('node'), 'tests/gateway/fake.mjs'], stdout=subprocess.PIPE, text=True); fake = g.stdout.readline().strip(); threading.Thread(target=lambda: [None for _ in g.stdout], daemon=True).start(); print('      the gateway:', fake)
    d = f'{home}/ai-{name}'; agent = d + '/agent/opencode-2.6.6'; os.makedirs(agent); os.makedirs(d + '/agent/home'); shutil.copy('claude-agent-acp' + ('.exe' if win else ''), agent + '/opencode' + ('.exe' if win else '')); open(d + '/settings.json', 'w').write(json.dumps({'gateway': fake, 'credits_page': fake + '/credits'}))
    if credits is not None: open(d + '/token.json', 'w').write(json.dumps({'gateway': fake, 'token': gateway('account', account=name, credits=credits)['token']}))
    os.environ['BONEKIT_AI_SETTINGS'] = d.replace('/', os.sep); return d + '/agent/home/heard.jsonl'
def told_the_tools(small, file=None):
    """What the editor hands to the tools of Bonekit, started just so: a small model of Bonekit AI gets a recipe of its own for a character, an agent of the person the whole one."""
    m = next(m for m in reversed(heard(file)) if m.get('method') == 'session/new')['params']; t = m['mcpServers'][0]; given = {e['name']: e['value'] for e in t.get('env') or []}; way = 'a small model' if small else 'an agent of the person'
    ok(given == ({'BONEKIT_SMALL_MODEL': '1'} if small else {}), f'{way}: the editor hands on {given}'); q = subprocess.Popen([t['command'], *t['args']], cwd=m['cwd'], env={**{k: v for k, v in os.environ.items() if k != 'BONEKIT_SMALL_MODEL'}, **given}, stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding='utf8')
    for n, (method, params) in enumerate([('initialize', {'protocolVersion': '2025-06-18', 'capabilities': {}, 'clientInfo': {'name': 'trial', 'version': '1'}}), ('tools/call', {'name': 'guide', 'arguments': {'topic': 'character'}})]):
        q.stdin.write(json.dumps({'jsonrpc': '2.0', 'id': n, 'method': method, 'params': params}) + '\n'); q.stdin.flush()
        while (answer := json.loads(q.stdout.readline())).get('id') != n: pass
    q.stdin.close(); q.wait(20); text = answer['result']['content'][0]['text']; ok(('in four edits' in text, 'at least 150 and 50' in text) == (small, not small), f'{way}: and the tools give the recipe for it')
def small_model(): wait('Agent:'); press('Agent:'); press('Fake small'); ok(until(lambda: says('About 5 to 15 credits'), 40), 'Bonekit AI says what a message costs')
def ai():
    at_hand()
    for n, credits, way in (1, 1240, 'limit'), (2, 20, 'credits'):
        if not part(n): continue
        service(credits, way); f = hero('kirana-' + way); was = both(f); start(folder=f); time.sleep(8); small_model(); tell('halve waste the rest of it'); ok(until(lambda: says('Not finished'), 90), f'{way}: the card says Not finished'); chat_tab(); shot(way + '-card'); shows(way); ok(exact('Let it finish') and exact('Take back') and not exact('Keep'), f'{way}: Take back and Let it finish, and no Keep'); ok('[clip.half]' in both(f)[0], f'{way}: the files are the unfinished ones')
        press('Let it finish'); time.sleep(12); shot(way + '-finish'); shows(way + ', Let it finish'); whole = '[clip.half]' not in both(f)[0]; print('FOUND', way, 'finished:', whole); ok(whole if way == 'limit' else not exact('Keep') or whole, f'{way}: ' + ('it finishes' if whole else 'without credits it is not shown as a result')); whole and takes(f, way); back(f, was, way); end()
    if part(3):
        file = service(1240, 'long'); f = hero('kirana-long'); start(folder=f); time.sleep(8); small_model(); tell('remember that her cheeks are always yellow'); ok(until(lambda: says('Done in '), 60), 'long: a message is answered'); told_the_tools(True, file); close(); ok(until(lambda: p.poll() is not None, 40), 'long: it closes'); end()
        start(folder=f); time.sleep(8); press('Go on with the earlier conversation'); until(lambda: says('I said this then.'), 60); until(lambda: says('About 5 to 15 credits'), 40); tell('hello, still the same'); ok(until(lambda: says('Done in '), 60) and not says('has rested') and 'begins anew' not in prompts(file)[-1], 'long: opened again at once it goes on as it was'); close(); until(lambda: p.poll() is not None, 40); end(); aged()
        start(folder=f); time.sleep(8); press('Go on with the earlier conversation'); ok(until(lambda: says('I said this then.'), 60), 'long: the earlier conversation comes back'); shot('long-earlier'); ok(says('remember that her cheeks are always yellow'), 'long: with the words of the person'); until(lambda: says('About 5 to 15 credits'), 40); tell('hello again'); ok(until(lambda: says('This chat was long and has rested'), 60), 'long: the chat says that it began anew'); time.sleep(4); shot('long-anew'); shows('long')
        last = prompts(file)[-1]; print('     ', last[:1500]); ok('Person: remember that her cheeks are always yellow' in last and 'hello again' in last, 'long: the summary has the words of the person, and the new ones stand behind it'); tell('hello once more'); time.sleep(8); ok('begins anew' not in prompts(file)[-1], 'long: the next message has no summary'); close(); until(lambda: p.poll() is not None, 40); end()
        old = '[What this run may cost is almost used up, and there is one more call. Leave both files whole: finish or undo what is half done. Then say in one or two sentences what is done and what is not.]' # As alpha.23 has told it to the agent.
        open(file, 'a', encoding='utf8', newline='').write(json.dumps({'method': 'session/prompt', 'params': {'prompt': [{'type': 'text', 'text': old}]}}) + '\n')
        start(folder=f); time.sleep(8); press('Go on with the earlier conversation'); until(lambda: says('I said this then.'), 60); time.sleep(2); shot('long-third'); ok(not says('[What this run may cost'), 'long: words that the editor of alpha.23 had said are not those of the person'); ok(says('hello again') and not says('[From the Bonekit editor'), 'long: read once more it has the words of the person, and not those of the editor'); end()
    no_crash()
def rest():
    """Half an hour without a word, for real. 1: a chat whose agent says that it is long. 2: one of an agent that does not say it, which goes on for ever."""
    at_hand(); f = hero('kirana-rest'); start(folder=f); time.sleep(6)
    if part(1): tell('remember that her cheeks are always yellow'); time.sleep(6); close(); until(lambda: p.poll() is not None, 40); end(); start(folder=f); time.sleep(8); press('Go on with the earlier conversation'); ok(until(lambda: says('I said this then.'), 60), 'the earlier conversation comes back')
    else: tell('hello, her cheeks are always yellow')
    for n in range(2, 18): tell(f'hello {n}')
    ok(len(prompts()) == 17 and not says('has rested') and 'begins anew' not in prompts()[-1], f'a chat in use goes on: {len(prompts())} messages, and no summary'); t = time.time()
    while time.time() - t < 31 * 60: time.sleep(60); print('.', end='', flush=True)
    tell('hello after the rest'); last = (time.sleep(8), prompts()[-1])[1]; print('     ', last[:1800]); shot('anew')
    if part(1): ok(until(lambda: says('This chat was long and has rested'), 60), 'after half an hour the chat says that it begins anew'); ok('Person: remember that her cheeks are always yellow' in last and 'Person: hello 17' in last, 'the summary has the first and the last words of the person'); tell('hello at once'); ok('begins anew' not in prompts()[-1], 'and the next message has none')
    else: ok(not says('has rested') and 'begins anew' not in last, 'an agent that does not say how long its chat is keeps it')
    end(); no_crash()
def ends():
    """How soon a message about one clip ends, with every clip that the character can have, and how long the window stands still meanwhile."""
    at_hand(); f = hero('kirana-ends')
    for m in 'wave nod shake_head point cheer think sad sleep surprised pop_in wobble wrong'.split(): subprocess.run([bonekit, 'move', f, m], capture_output=True)
    was = both(f); clips = len(re.findall(r'(?m)^length = ', was[0])); g, good, more, every = red(f); start(folder=f); time.sleep(8); print('      clips and states:', clips)
    if mac:
        seen('Pause') and press('Pause'); t = time.time(); new = tree(); a = time.time(); old = [(l[0], l[1], *map(int, l[2:])) for l in (x.split('\t') for x in ui('rects-old').splitlines()) if len(l) == 6]; print(f'      one look takes {a - t:.1f} s, the old way {time.time() - a:.1f} s'); same = lambda l: [t for t in l if ' s' not in t[1]]; ok(same(new) == same(old), f'both ways of reading the window say the same: {len(new)} and {len(old)}'); set(same(new)) ^ set(same(old)) and print('     ', list(set(same(new)) ^ set(same(old)))[:10])
    worst = [0.0]; on = [True]
    def watch_it():
        h = window() if win else None
        while on[0]:
            t = time.time()
            if win: r = ctypes.c_size_t(); u.SendMessageTimeoutW(h, 0, 0, 0, 0, 20000, ctypes.byref(r))
            else: tree()
            worst[0] = max(worst[0], time.time() - t); time.sleep(.05)
    # shortcut: only Windows is asked for how long the window stands still; elsewhere only the whole time counts.
    for way, words in ('no clip meant', 'Grow'), ('one clip meant', 'Grow red in attack'):
        beside('answer', 'That is how it should be.'); tell(words); writes(f, 'ends-' + way[:2], more); time.sleep(6)
        if win: on[0] = True; worst[0] = 0; w = threading.Thread(target=watch_it); w.start(); time.sleep(8); quiet = worst[0]; worst[0] = 0
        t = time.time(); order('end')
        last_ = t
        while time.time() - t < 120:
            began = time.time(); names = [x[1] for x in tree() if x[4] > 0]
            if 'Keep' in names and 'Stop' not in names: break
            last_ = began; time.sleep(.2)
        took = (last_ if mac else time.time()) - t; print(f'      between {last_ - t:.1f} s and {time.time() - t:.1f} s')
        if win: time.sleep(4); on[0] = False; w.join(); print(f'      {way}: the window stood still for {worst[0]:.2f} s at most, and {quiet:.2f} s before the end')
        print(f'MEASURED {way}: {took:.1f} s from the last word to the card'); ok(took < 30, f'{way}: the message ends in less than 30 s'); win and ok(worst[0] < max(2, 3 * quiet), f'{way}: the window goes on meanwhile'); time.sleep(6); shot('ends-' + way[:2]); anew(); chat_tab(); back(f, was, way)
    end(); no_crash()
def welcome():
    """The first start of somebody who has an agent of their own, with Bonekit AI on offer below it."""
    at_hand(); service(None, 'welcome'); forget(**NOW); start(); wait('Get started'); time.sleep(4); shot('1'); press('Get started'); time.sleep(2); press('Continue'); time.sleep(3); shot('2'); press('Continue') if not seen('Bonekit AI. Needs an account') else None; time.sleep(3); shot('3-agents'); a, b = seen('Claude Code'), seen('Bonekit AI. Needs an account'); print('     ', [t[:6] for t in tree() if 'Claude' in t[1] or 'Bonekit AI' in t[1]])
    ok(a and b and a[3] < b[3], 'the agent of the person stands above Bonekit AI'); ok(b and a and a[3] + a[5] <= b[3] + 1, 'and the two cards do not lie over each other'); small(); time.sleep(2); shot('4-smallest'); ok(seen('Claude Code') and seen('Bonekit AI. Needs an account'), 'both are there in the smallest window'); front(); press('Continue'); time.sleep(3); shot('5-cards'); ok(seen(conf['CARD'].strip('"')) and seen('Your own character'), 'the last step has its two cards'); press('Your own character'); time.sleep(3); shot('6-own'); ok(says('Describe your character'), 'a press leads to a character of one\'s own'); end(); no_crash()
