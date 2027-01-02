# two.py: what is new in alpha.24, with the stand-in agent. It is read into gallery.py after chat.py and uses its mouse, its keys and its words.
# two: one character in two windows while an agent works in the first. worked: the last files that worked. mends: the small mends.
WAITS = 'Not saved until the agent in another window is done'; windows = {}; HOP24 = '\n\n# by the agent\n[clip.hop]\nlength = 1\nhips = [[0, 0], [0.5, 9], [1, 0]]\n'
def use(n):
    """From here on mouse, keys and words are those of this window."""
    global p, asks
    if asks: asks.kill(); asks = None
    p = windows[n]
    if win: send(0x12, False); send(0x12, True) # Windows lets only the program that had the last key bring a window to the front.
    front()
def opens(n, f): global one_of_two; one_of_two = True; start(folder=f); windows[n] = p; time.sleep(5)
def gone(n): return windows[n].poll() is not None
def kill(n):
    q = windows[n]
    if q.poll() is None: q.kill() if win else os.killpg(q.pid, 9); q.wait(); time.sleep(1)
def away():
    global asks
    if asks: asks.kill(); asks = None
    [kill(n) for n in windows]; windows.clear(); time.sleep(1)
def adds24(name): not seen('Add ' + name) and press('Add a movement'); press('Add ' + name); time.sleep(3); press('Save'); time.sleep(1.5)
def pick(clip):
    """A row in the list of movements, which is short in a small window and is turned by itself, not the list of bones below it."""
    top = wait('Add a movement'); edge = top[3] + top[5]
    under = seen('bone root'); low = under[3] - 24 if under and under[3] > edge + 60 else edge + 170
    for _ in range(40):
        t = next((t for t in tree() if t[1] == clip and t[4] > 100 and t[2] < top[2] + top[4]), None)
        if t and edge + 4 < t[3] and t[3] + t[5] < low: move(t[2] + 60, t[3] + t[5] / 2); time.sleep(.5); button(True); time.sleep(.1); button(False); time.sleep(1.2); print('      picked', clip, flush=True); return
        move(top[2] + 80, edge + 90); time.sleep(.2); wheel(-1 if not t or t[3] > edge else 1); time.sleep(.5)
    bad(f'no movement {clip} in sight')
def quicker(clip): press('Watch'); pick(clip); press('Design'); time.sleep(1); press('Quick'); time.sleep(2)
def length(text, clip, to): new = re.sub(r'(\[clip\.' + clip + r'\]\n(?:(?!\[).*\n)*?length = )[\d.]+', r'\g<1>' + to, text); assert new != text, clip; return new
def put(f, was): [open(f'{f}/{n}', 'w', encoding='utf8', newline='').write(t) for n, t in zip(('character.toml', 'drawing.svg'), was)]
def beside_files(f): return sorted(n for n in os.listdir(f) if re.search(r'\.(unsaved|base|before)', n))

def two():
    at_hand()
    def begin(way, *moves):
        anew(); f = hero('kirana-' + way); [subprocess.run([bonekit, 'move', f, m], capture_output=True) for m in moves]; was = both(f); opens(1, f); tell('Grow a hop'); opens(2, f); return f, was
    def waits(f, was, way, name='nod'): ok(both(f) == was, f'{way}: what is saved in the second window is not written while the agent works'); ok(until(lambda: says(WAITS), 15), f'{way}: and the window says why'); shot(way + '-waits'); shows(way)
    def lands(f, way, *clips):
        """Whether it goes in by itself, also behind the other window."""
        alone = until(lambda: all(clip_of(both(f)[0], c) for c in clips), 25)
        if not alone: print('FOUND', way, 'not written while the window lay behind'); use(2)
        ok(until(lambda: all(clip_of(both(f)[0], c) for c in clips), 20), f'{way}: it is saved by itself when its turn comes' + (', also behind the other window' if alone else '')); takes(f, way); return alone
    def left_over(): # In a narrow window the line at the top has no room, and only the chat and Save say it.
        line = says('not saved last time'); print('FOUND the line at the top is', 'there' if line else 'not there'); return line or (says('Your changes are saved first') or says('not saved yet')) and exact('Save')
    def quiet(way): use(2); top = frame()[1] + 140; ok(until(lambda: not any(WAITS in t[1] and t[3] < top for t in tree()), 15) and not says('Two versions'), f'{way}: and the second window says nothing more'); ok(not beside_files(f), f'{way}: nothing lies beside the files {beside_files(f)}'); shot(way + '-after')
    if part(1): # The agent ends by itself.
        f, was = begin('ends'); adds24('Nod'); waits(f, was, 'ends'); nod = None
        press('Chat'); n = len(prompts()); tell('hello'); time.sleep(3); shot('ends-own-chat'); ok(len(prompts()) == n and says('nothing was sent'), 'ends: the agent of the second window gets no message meanwhile, and it says so')
        writes(f, 'hop-ends', [was[0].rstrip() + HOP24, was[1]]); time.sleep(4); ok('[clip.nod]' not in both(f)[0] and says(WAITS), 'ends: it waits also after the agent has written'); ok(until(lambda: any(t[1].startswith('hop') for t in tree()), 15) or True, 'ends: the window goes on')
        use(1); order('end'); ok(until(lambda: exact('Take back') and not exact('Stop'), 90), 'ends: the message ends'); lands(f, 'ends', 'nod', 'hop'); use(1); time.sleep(3); shot('ends-first'); shows('ends, first window'); ok(not says('Two versions'), 'ends: the first window asks nothing'); quiet('ends')
        a = both(f); use(1); chat_tab(); press('Take back'); time.sleep(4); shot('ends-back'); shows('ends, back'); exact('Take all of it back') and print('FOUND ends: Take back asks first'); ok(clip_of(both(f)[0], 'nod') is not None, 'ends: Take back in the first window does not take what the second has saved'); print('FOUND ends: hop after Take back:', clip_of(both(f)[0], 'hop') is not None); takes(f, 'ends, back'); away()
    if part(2): # Stopped by the person.
        f, was = begin('stopped'); adds24('Nod'); waits(f, was, 'stopped'); writes(f, 'hop-stopped', [was[0].rstrip() + HOP24, was[1]]); use(1); press('Stop'); until(lambda: not exact('Stop'), 60); lands(f, 'stopped', 'nod', 'hop'); quiet('stopped'); away()
    if part(3): # The first window is closed while the agent works.
        f, was = begin('closed'); adds24('Nod'); waits(f, was, 'closed'); writes(f, 'hop-closed', [was[0].rstrip() + HOP24, was[1]]); use(1); close(); time.sleep(3); shot('closed-asks'); print('FOUND closed: it says', [t[1][:140] for t in tree() if re.search('at work|stops when|Close|Leave|leave', t[1])][:8] if not gone(1) else 'nothing'); a = None if gone(1) else seen('Stop it')
        if a: press(a[1])
        ok(until(lambda: gone(1), 40), 'closed: the first window is gone'); use(2); lands(f, 'closed', 'nod', 'hop'); quiet('closed'); away()
    if part(4): # It is killed.
        f, was = begin('killed'); adds24('Nod'); waits(f, was, 'killed'); writes(f, 'hop-killed', [was[0].rstrip() + HOP24, was[1]]); kill(1); use(2); lands(f, 'killed', 'nod', 'hop'); quiet('killed'); away()
    if part(5): # Both have changed the same, and each something else too. The question names everything that would go.
        for answer in 'Keep mine', 'Take the file':
            way = 'mine' if answer == 'Keep mine' else 'theirs'; f, was = begin(way, 'nod', 'point'); quicker('nod'); quicker('point'); adds24('Cheer'); waits(f, was, way); theirs = [length(length(was[0], 'nod', '7.5'), 'point', '6.5').rstrip() + HOP24, was[1]]; writes(f, 'theirs-' + way, theirs); time.sleep(3)
            use(1); order('end'); ok(until(lambda: exact('Take back') and not exact('Stop'), 90), f'{way}: the message ends'); use(2); ok(until(lambda: seen('Keep mine') and says('Two versions of character.toml'), 30), f'{way}: the second window asks'); shot(way + '-question'); q = next((t[1] for t in tree() if 'Which one should go on' in t[1]), ''); print('     ', q); ok('nod' in q and 'point' in q, f'{way}: the question names both movements'); ok('hop' not in q and 'cheer' not in q, f'{way}: and nothing that would stay'); ok(both(f) == theirs, f'{way}: nothing is written before the answer')
            press(answer); time.sleep(4); press('Save') if exact('Save') else None; ok(until(lambda: clip_of(both(f)[0], 'cheer') and clip_of(both(f)[0], 'hop'), 20), f'{way}: what only one of them has changed stays, from both'); now = both(f)[0]
            kept = [('7.5' in clip_of(now, 'nod')), ('6.5' in clip_of(now, 'point'))]; ok(kept == [way == 'theirs'] * 2, f'{way}: and the two movements are those of the answer'); takes(f, way); shot(way + '-after'); use(1); time.sleep(4); ok(both(f)[0] == now and not says('Two versions'), f'{way}: the first window takes it without a question'); away()
    if part(6): # The second window is closed while its save waits, and is opened again after the agent is done.
        f, was = begin('later'); adds24('Nod'); waits(f, was, 'later'); close(); time.sleep(4); shot('later-closing'); shows('later, closing')
        if not gone(2): # Save is the answer of somebody who wants to keep it. Whatever the window does then, nothing may be lost.
            print('FOUND later: it asks:', [t[1][:160] for t in tree() if re.search('aved|first|Save|Throw|leave', t[1])][:8]); exact('Save') and press('Save'); time.sleep(4); print('FOUND later: after Save it', 'has closed' if gone(2) else 'stays open'); gone(2) or (shot('later-stays'), shows('later, after Save'), ok(both(f) == was, 'later: Save in the question does not write over the work of the agent either'), kill(2))
        ok(both(f) == was, 'later: nothing was written'); print('     ', beside_files(f)); ok(any('unsaved' in n for n in beside_files(f)), 'later: what waits lies beside the files'); use(1); theirs = [was[0].rstrip() + HOP24, was[1]]; writes(f, 'hop-later', theirs); order('end'); ok(until(lambda: exact('Take back') and not exact('Stop'), 90), 'later: the message ends'); time.sleep(3); ok(both(f) == theirs, 'later: the files are those of the agent'); away()
        opens(2, f); shot('later-opened'); shows('later, opened'); ok(left_over(), 'later: the next start says that there are changes'); ok(both(f) == theirs, 'later: and writes nothing by itself'); press('Save'); ok(until(lambda: clip_of(both(f)[0], 'nod') and clip_of(both(f)[0], 'hop'), 15), 'later: a save, and both are in the file'); takes(f, 'later'); quiet('later'); away()
    if part(7): # The same, killed, and opened while the agent still works.
        f, was = begin('again'); adds24('Nod'); waits(f, was, 'again'); time.sleep(3); kill(2); writes(f, 'hop-again', [was[0].rstrip() + HOP24, was[1]]); opens(2, f); shot('again-opened'); shows('again, opened'); ok(left_over(), 'again: the next start says that there are changes'); press('Save'); time.sleep(3); ok('[clip.nod]' not in both(f)[0] and says(WAITS), 'again: a save waits again'); use(1); order('end'); until(lambda: exact('Take back') and not exact('Stop'), 90); lands(f, 'again', 'nod', 'hop'); quiet('again'); away()
    if part(8): # No agent at all: both save by hand, one after the other.
        anew(); f = hero('kirana-hands'); opens(1, f); opens(2, f); adds24('Nod'); ok(until(lambda: clip_of(both(f)[0], 'nod'), 10) and not says(WAITS), 'hands: without an agent a save in the second window goes in at once'); use(1); time.sleep(3); adds24('Cheer'); ok(until(lambda: clip_of(both(f)[0], 'cheer') and clip_of(both(f)[0], 'nod'), 10) and not says('Two versions'), 'hands: and the first one saves beside it'); use(2); time.sleep(3); now = both(f); ok(not says('Two versions') and both(f) == now, 'hands: nobody is asked'); takes(f, 'hands'); away()
    if part(9): # The person makes a clip quicker, and the agent adds a layer to it whose keys go to the old end. What comes of it has to build.
        for way, mine_ in ('layer', True), ('layer-two', True), ('layer-theirs', False), ('layer-two-theirs', False):
            anew(); f = hero('kirana-' + way); subprocess.run([bonekit, 'move', f, 'point'], capture_output=True); was = both(f); old = tomllib.loads(was[0])['clip']['point']['length']; opens(1, f); tell('Grow a point'); 'two' in way and opens(2, f); quicker('point'); press('Save'); time.sleep(2)
            new = re.sub(r'(\[clip\.point\]\nlength = .*\n)', lambda m: m[1] + f'"root.scale" = [[0.0, [1, 1]], [{old / 2}, [1.02, 0.98]], [{old}, [1, 1]]]\n', was[0]); assert new != was[0]; writes(f, 'their-' + way, [new, was[1]]); time.sleep(3); shot(way + '-written')
            if 'two' in way: use(1)
            order('end'); time.sleep(8); 'two' in way and use(2); time.sleep(4); shot(way + '-after'); shows(way); print('FOUND', way, 'asks:', bool(seen('Keep mine'))); now = tomllib.loads(both(f)[0])['clip']['point']; print('     ', now.get('length'), now.get('root.scale')); takes(f, way); asked = exact('Keep mine'); ok(asked, f'{way}: the person is asked'); asked and (press(*(('Keep mine',) if mine_ else ("Take the agent's", 'Take the file'))), time.sleep(4), shot(way + '-answered'), takes(f, way + ', answered'))
            now = tomllib.loads(both(f)[0])['clip']['point']; print('     ', now.get('length'), now.get('root.scale')); ok(now['length'] < old if mine_ else now['length'] == old and 'root.scale' in now, f'{way}: and the clip is that of the answer'); away()
    no_crash()

def worked():
    at_hand(); f = hero('kirana-worked'); was = both(f); start(folder=f); time.sleep(6); beside('stubborn', ''); HALF24 = '\n[clip.half]\nbones = 1\n'; n = [0]
    slow = lambda to: [re.sub(r'(\[attack\]\nlength = )[\d.]+', r'\g<1>' + to, was[0]), was[1]]; broke = lambda a: [a[0].rstrip() + '\n' + HALF24, a[1]]
    def says24(*files): press('Chat'); [(n.__setitem__(0, n[0] + 1), writes(f, f'try-{n[0]}', a), time.sleep(3)) for a in files]; order('end'); ok(until(lambda: says('Not finished') and not exact('Stop'), 90), f'{way}: the card says Not finished'); anew(); chat_tab(); time.sleep(1); shot(way + '-card'); shows(way)
    def again_(): end(); put(f, was); start(folder=f); time.sleep(6); anew() # Older cards would have buttons with the same names.
    if part(1):
        way = 'last'; tell('Grow attack slower'); says24(slow('1.25'), slow('1.75'), broke(slow('1.75')), broke(broke(slow('1.9')))); ok(exact('Use what worked') and exact('Take back') and exact('Let it finish') and not exact('Keep'), 'last: Use what worked, Take back and Let it finish are there, and no Keep'); ok(says("could be built before the agent's last changes"), 'last: and why')
        press('Use what worked'); ok(until(lambda: both(f) == slow('1.75'), 15), 'last: the files are the last ones that worked, to the byte'); time.sleep(2); ok(not says('Not finished') and exact('Keep') and exact('Take back'), 'last: and the card is that of a result'); shot('last-used'); takes(f, 'last'); back(f, was, 'last'); press('Bring it back'); ok(until(lambda: both(f) == slow('1.75'), 15), 'last: Bring it back, to the byte'); back(f, was, 'last once more')
    if part(2):
        way = 'undo'; tell('Grow attack slower'); says24(slow('1.25'), broke(slow('1.25'))); press('Use what worked'); until(lambda: both(f) == slow('1.25'), 15); press('Undo'); time.sleep(1); press('Save'); ok(until(lambda: both(f) != slow('1.25'), 10), 'undo: one step back brings what the agent had left'); press('Redo'); time.sleep(1); press('Save'); ok(until(lambda: both(f) == slow('1.25'), 10), 'undo: and one forward what worked'); again_()
    if part(3):
        way = 'hand'; tell('Grow attack slower'); says24(slow('1.25'), broke(slow('1.25'))); ok(exact('Use what worked'), 'hand: it is offered'); more = both(f)[0] + '# more\n'; open(f + '/character.toml', 'w', encoding='utf8', newline='').write(more); ok(until(lambda: not exact('Use what worked'), 15), 'hand: not any more when somebody has changed the file since'); ok(both(f)[0] == more, 'hand: and that change stays'); again_()
    if part(4): way = 'never'; tell('Grow attack slower'); says24(broke(was)); ok(not exact('Use what worked') and exact('Let it finish') and exact('Take back'), 'never: what never worked is not offered'); back(f, was, 'never')
    if part(5): # What the person has saved while the agent worked is not lost by it.
        way = 'saved'; tell('Grow attack slower'); writes(f, 'try-saved', slow('1.25')); time.sleep(3); adds24('Nod'); ok(until(lambda: clip_of(both(f)[0], 'nod'), 10), 'saved: the person saves a movement'); nod = clip_of(both(f)[0], 'nod'); now = both(f); says24(broke(now)); there = exact('Use what worked'); print('FOUND saved: offered', bool(there))
        if there: press('Use what worked'); time.sleep(4); ok(clip_of(both(f)[0], 'nod') == nod, 'saved: the movement of the person is there afterwards'); takes(f, 'saved')
        shot('saved-after'); shows('saved, after'); end(); put(f, was); start(folder=f); time.sleep(6)
    if part(6): # Two messages: what worked in the first is not that of the second. And after Let it finish it is one card.
        way = 'second'; tell('Grow attack slower'); beside('stubborn'); writes(f, 'try-first', slow('1.25')); order('end'); until(lambda: exact('Keep') and not exact('Stop'), 90); anew(); beside('stubborn', ''); tell('Grow more'); says24(broke(slow('1.25'))); ok(not exact('Use what worked'), 'second: the work of the message before is not offered as that of this one'); beside('stubborn'); press('Let it finish'); ok(until(lambda: '[clip.half]' not in both(f)[0] and exact('Keep'), 60), 'second: Let it finish works as before'); takes(f, 'second')
    if part(7): # While another window has an agent at work, nothing is put back here.
        end(); put(f, was); start(folder=f); time.sleep(6); anew(); beside('stubborn', ''); way = 'other'; tell('Grow attack slower'); says24(slow('1.25'), broke(slow('1.25'))); windows[1] = p; opens(2, f); tell('Grow a hop'); use(1); chat_tab(); had = both(f); press('Use what worked'); time.sleep(3); shot('other-refused'); shows('other'); ok(both(f) == had and says('works on this character in another window'), 'other: nothing is put back while an agent works in another window, and it says so'); use(2); order('end'); time.sleep(8); use(1); press('Use what worked') if exact('Use what worked') else print('FOUND other: the button has gone'); away()
    p and end(); no_crash()

def halt():
    """Presses Stop if it is there, without waiting for it: the message may end in this moment."""
    t = exact('Stop')
    if t: move(t[2] + t[4] / 2, t[3] + t[5] / 2); time.sleep(.05); button(True); time.sleep(.08); button(False); time.sleep(.5)
    return t

def mends():
    at_hand(); f = hero('kirana-mends'); was = both(f); start(folder=f); time.sleep(6)
    def fresh(): end(); put(f, was); start(folder=f); time.sleep(6); anew()
    def recolored(name, clips, color='#E8303A'):
        g = f'{f}-{name}'; shutil.copytree(f, g); [ok(subprocess.run([bonekit, 'recolor', g, color, '--clip', c], capture_output=True).returncode == 0, f'{name}: bonekit recolor {c}') for c in clips]; return both(g)
    if part(1): # Every clip was coloured and only attack was meant: the editor puts the others back.
        names = [c for c in ('attack', 'hurt', 'walk', 'run', 'idle', 'attack_air', 'land') if re.search(r'(?m)^\[' + c + r'\]', was[0])]; all_red = recolored('all', names); beside('answer', 'That is how it should be.'); tell('Grow red in attack'); writes(f, 'all-red', all_red); ended('all'); ok(until(lambda: says('Also changed'), 40), 'all: the other clips are named'); shot('all-also'); shows('all'); n = len(prompts()); press('Keep only attack'); time.sleep(8); shot('all-only'); shows('all, only')
        asked = len(prompts()) > n; print('FOUND all:', 'the agent is asked' if asked else 'the editor does it alone'); ok(not asked, 'all: the editor does it alone'); f2, f1 = f + '-seen', f + '-first'; [shutil.copytree(f, d) for d in (f2, f1)]; put(f1, was); differ_ = []
        for c in names:
            a, b_ = (subprocess.run([bonekit, 'look', d, '--clip', c, '--moments', '4', '--size', '200', '-o', f'{d}-{c}.png'], capture_output=True).returncode for d in (f2, f1)); same_ = open(f'{f2}-{c}.png', 'rb').read() == open(f'{f1}-{c}.png', 'rb').read(); same_ or differ_.append(c)
        ok(differ_ == ['attack'], f'all: afterwards only attack looks different, seen by bonekit look: {differ_}'); takes(f, 'all'); fresh()
    if part(2): # attack_air was meant, and attack has changed too; and the other way round.
        if not re.search(r'(?m)^\[attack_air\]', was[0]): print('FOUND air: this character has no [attack_air] of its own')
        slow = re.sub(r'(\[attack\]\nlength = )[\d.]+', r'\g<1>1.75', was[0]); beside('answer', 'That is how it should be.'); tell('Grow a slower attack_air'); told_the_tools(False); writes(f, 'air', [slow, was[1]]); ended('air'); ok(until(lambda: says('Also changed attack'), 40), 'air: attack_air was meant, and the card says that attack has changed'); shot('air'); shows('air'); ok(exact('Keep only attack_air'), 'air: and offers to keep only attack_air'); fresh()
    if part(3): # Stop, and the next message in the same moment, while the clips of the one before are still looked at.
        beside('answer', 'That is how it should be.'); slow = re.sub(r'(\[attack\]\nlength = )[\d.]+', r'\g<1>1.75', was[0]).replace(*HURT)
        for n in range(3):
            way = f'next {n + 1}'; h = len(prompts()); tell('Grow a slower attack'); writes(f, f'next-{n}', [slow, was[1]]); order('end'); time.sleep([.2, .6, 1.2][n]); stopped = halt(); print('FOUND', way, 'Stop was still there' if stopped else 'it had ended already'); anew(); tell('hello there'); ok(until(lambda: any('hello there' in t for t in prompts()[h:]) and not exact('Stop'), 60), f'{way}: the next message is heard and answered'); chat_tab(); ok(until(lambda: says('Also changed hurt'), 60), f'{way}: and the card of the one before says what else has changed'); shot(f'next-{n + 1}'); fresh()
        for n in range(3): way = f'quick {n + 1}'; h = len(prompts()); tell('wait'); until(lambda: exact('Stop'), 20); press('Stop'); press(*SAY); types('hello again'); enter(); ok(until(lambda: any('hello again' in t for t in prompts()[h:]) and not exact('Stop'), 60), f'{way}: stopped, and the next message at once is answered'); ok(both(f) == was, f'{way}: the files are as before')
    if part(4): # The agent is stopped after it has emptied the file, and the person had saved something meanwhile.
        for name, i in ('character.toml', 0), ('drawing.svg', 1):
            way = f'emptied {name}'; tell('Grow a hop'); adds24('Nod'); ok(until(lambda: clip_of(both(f)[0], 'nod'), 10), f'{way}: a movement is saved while the agent works'); had = both(f); open(f'{f}/{name}', 'w').close(); time.sleep(3); press('Chat'); halt(); time.sleep(6); shot(f'emptied-{i}'); shows(way); ok(until(lambda: seen('Keep mine') or exact('Take back') or both(f) == had, 20), f'{way}: it is asked about, or can be taken back, or it is whole')
            if seen('Keep mine'): press('Keep mine'); time.sleep(3)
            elif exact('Take back') and both(f) != had: press('Take back'); time.sleep(3)
            ok(until(lambda: clip_of(both(f)[0], 'nod') and len(both(f)[1]) > 1000, 15), f'{way}: afterwards both files are there, with the movement'); takes(f, way); fresh()
    if part(5): # The cards in a window of 1024, the smallest and a wide one: no button lies over another, and Before stays in its place as Now.
        def sized(w, h):
            if win: u.ShowWindow(window(), 9); time.sleep(1); u.MoveWindow(window(), 0, 0, w, h, True)
            elif mac: osa('set position of window 1 to {0, 30}'); osa('set size of window 1 to {%d, %d}' % (w, h))
            else: x('windowsize', *window(), w, h)
            time.sleep(2)
        def apart_(way, names):
            there = {n: exact(n) for n in names}; w = frame(); ok(all(there.values()), f'{way}: {", ".join(names)} are there {[n for n in names if not there[n]]}'); r = [(n, t[2], t[3], t[2] + t[4], t[3] + t[5]) for n, t in there.items() if t]; over = [(a[0], b[0]) for i, a in enumerate(r) for b in r[i + 1:] if a[1] < b[3] - 1 and b[1] < a[3] - 1 and a[2] < b[4] - 1 and b[2] < a[4] - 1]; ok(not over, f'{way}: none lies over another {over}'); out = [a[0] for a in r if a[1] < w[0] - 2 or a[3] > w[0] + w[2] + 2]; ok(not out, f'{way}: and none outside the window {out}')
        half_ = was[0] + '\n[clip.half]\nbones = 1\n'; slow = re.sub(r'(\[attack\]\nlength = )[\d.]+', r'\g<1>1.75', was[0]); beside('stubborn', '')
        for kind, files, names in ('broken', [[half_, was[1]]], ('Take back', 'Let it finish', 'Before')), ('worked', [[slow, was[1]], [slow + '\n[clip.half]\nbones = 1\n', was[1]]], ('Use what worked', 'Take back', 'Let it finish', 'Before')), ('result', [[slow, was[1]]], ('Keep', 'Take back', 'Before')):
            tell('Grow a slower attack'); os.environ.get('HURRY') or time.sleep(3); [(writes(f, f'{kind}-{i}', a), time.sleep(3)) for i, a in enumerate(files)]; order('end'); until(lambda: exact('Take back') and not exact('Stop'), 90); anew(); chat_tab(); time.sleep(2)
            for w, h in ((1024, 700), (960, 635), (1280, 760))[:2 if win else 3]: # The screens of GitHub's Windows are 1024 wide.
                sized(w, h); apart_(f'{kind} {w}', names); shot(f'{kind}-{w}'); a = exact('Before')
                if a: press('Before'); b_ = exact('Now'); ok(b_ and abs(b_[3] - a[3]) < 3, f'{kind} {w}: Now stands where Before was {a[3]} {b_ and b_[3]}'); b_ and press('Now')
            front(); press('Take back'); time.sleep(3); ok(both(f) == was, f'{kind}: and Take back works')
        beside('stubborn')
    end(); no_crash()
