# faces.py: angry, laugh, sneeze and dizzy, and Show me the face. It is read into moves.py and uses its mouse, its keys and its words.
# facecat: a mascot. facehero: a character of a game. faceleaf: a drawing of one's own whose face is only drawn. facenew: the same, and nobody was here before. facesmall: in the smallest window.
# faceless: something without a face. facequick: a rich character, and a card that is pressed as soon as it is seen.
FOUR = 'Angry', 'Laugh', 'Sneeze', 'Dizzy'; bonekit = os.path.join(os.path.dirname(os.path.abspath(exe)), 'bonekit' + ('.exe' if win else ''))
def lines(before, after): now = after.splitlines(); return [l for l in before.splitlines() if l not in now]
def good(why):
    r = subprocess.run([bonekit, 'check', folder], capture_output=True, encoding='utf8'); says = (r.stdout + r.stderr).strip(); print('      check:', ' / '.join(says.splitlines())[:600], flush=True); ok(f'{why}: bonekit check takes the files', r.returncode == 0)
def to_wall(name): there('Add ' + name) or there('Show me the face') or wall()
def four(names=FOUR):
    for n in names:
        to_wall(n); before = both(); by_name('Add ' + n); time.sleep(1.2)
        for i in range(4): shot(f'{n}-{i}'); time.sleep(.25)
        now = saved(); new = [c for c in clips(now) if clips(now).count(c) > clips(before).count(c)]; ok(f'{n}: one press gives it {new}', new == [n.lower()]); gone = [lines(b, a) for b, a in zip(before, now)]; ok(f'{n}: every line that was there is still there {str(gone)[:300]}', gone == [[], []]); print('      the drawing', 'grew' if now[1] != before[1] else 'is as it was', len(before[1]), len(now[1]), flush=True); good(n)
        key('z', True); time.sleep(1); ok(f'{n}: one step back takes it out of both files, to the byte', saved() == before); key('z', True, True); time.sleep(1); ok(f'{n}: and one forward brings it back', saved() == now)
def asked():
    """From the wall to the drawing, and where each thing of the leaf lies on it."""
    for n in FOUR[:1]: ok('without a known face the four wait for one', not there(f'Add {n}'))
    by_name('Show me the face'); time.sleep(1.5); shot('show-1')
def on(sheet, a, b): r = place(sheet); s = min(r[2] * .88 / 320, r[3] * .88 / 380); return r[0] + r[2] / 2 + (a - 200) * s, r[1] + r[3] / 2 + (b - 220) * s
EYES, MOUTH = 'The drawing. Press the eyes', 'The drawing. Press the mouth'
def shows():
    wall(); shot('wall'); asked(); click(*on(EYES, 200, 340)); ok('the body is no eye', not there('There is only one')); shot('show-2'); click(*on(EYES, 176, 202)); ok('one eye', there('There is only one')); shot('show-3'); click(*on(EYES, 224, 202)); time.sleep(1); click(*on(MOUTH, 200, 238)); shot('show-4'); by_name('Done'); time.sleep(3); now = saved()
    ok('the eyes and the mouth are parts now', all(re.search(rb'(?m)^"?' + n + rb'"? = ', now[0]) for n in (b'eye_l', b'eye_r', b'mouth'))); good('the face'); ok('it is asked once', not there('Show me the face')); shot('shown'); return now
def back_and_forth():
    full = saved()
    for _ in range(40): key('z', True)
    time.sleep(1); shot('undone'); ok('all of it undone, to the byte', saved() == first)
    for _ in range(40): key('z', True, True)
    time.sleep(1); ok('all of it done again, to the byte', saved() == full); return full
def again(full, clip):
    close(); ok('it closes by its window', until(lambda: p.poll() is not None, 40)); start(); shot('open-again'); ok('opening changes nothing', both() == full)
    in_list(clip); time.sleep(1); by_name('Design'); time.sleep(1); by_name('Small'); now = saved(); ok('the movement can still be changed, and the drawing stays', now[0] != full[0] and now[1] == full[1]); good('changed'); shot('changed')
def keep():
    """Both files for the comparison with the player and with Godot, and what the packed program makes of them."""
    to = f'pictures/made-{what}'; shutil.copytree(folder, to, ignore=shutil.ignore_patterns('.*')); r = subprocess.run([bonekit, 'build', folder, '-o', f'{to}.bonekit'], capture_output=True, encoding='utf8'); ok('bonekit build', r.returncode == 0 and os.path.getsize(f'{to}.bonekit') > 500)
if what == 'facenew':
    for n in 'Skip for now', 'Got it':
        if there(n): by_name(n); time.sleep(2)
    shot('first')
if what in ('faceleaf', 'facenew', 'facesmall'): small and smallest(); shows(); four(FOUR if what == 'faceleaf' else ('Laugh', 'Sneeze')); again(back_and_forth(), 'laugh'); keep()
elif what == 'faceless':
    wall(); asked(); by_name('It has no face'); time.sleep(2); shot('faceless'); ok('the others still wait, and the way back stays', not there('Add Laugh') and there('Show me the face')); four(('Dizzy',)); again(back_and_forth(), 'dizzy'); keep()
elif what == 'facequick':
    by_name('Add a movement'); began = time.time(); r = place('Add Angry'); seen = time.time() - began; spot = middle(card('Add Angry')); hit(spot); pressed = time.time() - began; done = until(lambda: any(n.lower() == 'angry' for n, _ in all_()), 40); took = time.time() - began
    print(f'FOUND a rich character: the card is seen after {seen:.1f} s, pressed after {pressed:.1f} s, in which the trial itself turned the wheel {rolled} times, the movement is there after {took:.1f} s, counted from the moment when the wall was asked for', flush=True); ok('the press counted', done and until(lambda: clips(saved()) == clips(first) + ['angry'], 20)); now = both(); good('Angry'); shot('angry')
    other = os.path.abspath('work/by-command'); shutil.copytree(here + '/../characters/gupala', other); r = subprocess.run([bonekit, 'move', other, 'angry'], capture_output=True, encoding='utf8'); print('     ', (r.stdout + r.stderr).strip()); same = [open(f'{other}/{n}', 'rb').read() for n in ('character.toml', 'drawing.svg')] == list(now); ok('pressed early it is the same as with the command, to the byte', same)
    four(FOUR[1:]); again(back_and_forth(), 'laugh'); keep()
else:
    wall(); shot('wall'); ok('nobody is asked for a face that is known', not there('Show me the face')); four(); again(back_and_forth(), 'sneeze'); keep()
ends()
