# faces_agent.py: angry, laugh, sneeze and dizzy while the stand-in agent works, and in a second window. It is read into gallery.py after two.py.
# Each of them changes both files, so both files have to come through.
def faces():
    at_hand()
    def lost(mine, now): have = now.splitlines(); return [l.strip()[:90] for l in mine.splitlines() if l not in have]
    def drawn(text, was): have = set(re.findall(r'id="([^"]+)"', was[1])); return sorted(i for i in set(re.findall(r'id="([^"]+)"', text)) if i not in have)
    def begin(way): anew(); f = hero('kirana-' + way); was = both(f); start(folder=f); tell('Grow a hop'); return f, was
    def adds(name, save=True):
        seen('Add ' + name) or press('Add a movement'); press('Add ' + name); time.sleep(3); save and press('Save'); time.sleep(1.5)
    def quiet(way): ok(not says('Two versions'), f'{way}: nobody is asked')
    if part(1): # Saved while the agent works, which then writes older files.
        f, was = begin('laughs'); adds('Laugh'); ok(until(lambda: clip_of(both(f)[0], 'laugh')), 'laughs: saved while the agent works'); mine = both(f); new = lost(mine[1], was[1]); print('      drawn for it:', drawn(mine[1], was), len(new), 'lines'); ok(new, 'laughs: something is drawn for it'); takes(f, 'laughs, before')
        writes(f, 'laughs', [was[0].rstrip() + HOP24, was[1]]); time.sleep(4); now = both(f); shot('laughs'); ok(clip_of(now[0], 'laugh') == clip_of(mine[0], 'laugh') and clip_of(now[0], 'hop'), 'laughs: both clips are in the file'); ok(not lost(mine[1], now[1]), f'laughs: and everything that was drawn for it {lost(mine[1], now[1])[:4]}'); quiet('laughs'); takes(f, 'laughs')
        order('end'); time.sleep(6); ok(both(f) == now, 'laughs: the end of the message changes nothing'); close(); ok(until(lambda: p.poll() is not None, 40), 'laughs: it closes'); end()
    if part(2): # Not saved yet, and the agent has one of its own with this name.
        f, was = begin('sneezes'); adds('Sneeze', save=False); ok(both(f) == was, 'sneezes: nothing is written yet'); theirs = was[0].rstrip() + HOP24.replace('hop', 'sneeze'); writes(f, 'sneezes', [theirs, was[1]]); time.sleep(3); shot('sneezes'); quiet('sneezes'); order('end'); time.sleep(6); exact('Keep') and press('Keep'); press('Save'); ok(until(lambda: clip_of(both(f)[0], 'sneeze_2'), 15), 'sneezes: the one of the person has a number'); now = both(f); ok(clip_of(now[0], 'sneeze') == clip_of(theirs, 'sneeze'), 'sneezes: the one of the agent is as it was'); ok(lost(now[1], was[1]) and not lost(was[1], now[1]), f'sneezes: what is drawn for it came too {drawn(now[1], was)}'); takes(f, 'sneezes'); end()
    if part(3): # The agent draws as well.
        f, was = begin('angry'); adds('Angry'); ok(until(lambda: clip_of(both(f)[0], 'angry')), 'angry: saved while the agent works'); mine = both(f); i = was[1].rindex('</svg>'); DOT = '<path id="dot" d="M40 40h9v9z"/>\n'; writes(f, 'angry', [was[0], was[1][:i] + DOT + was[1][i:]]); time.sleep(4); now = both(f); shot('angry'); ok('id="dot"' in now[1] and not lost(mine[1], now[1]), f'angry: the dot of the agent and the face are both drawn {lost(mine[1], now[1])[:4]}'); ok(clip_of(now[0], 'angry') == clip_of(mine[0], 'angry'), 'angry: and the clip is there'); quiet('angry'); takes(f, 'angry'); order('end'); time.sleep(5); end()
    if part(4): # In a second window it waits, and both files go in together.
        anew(); f = hero('kirana-dizzy'); was = both(f); opens(1, f); tell('Grow a hop'); opens(2, f); adds('Dizzy'); ok(both(f) == was, 'dizzy: what is saved in the second window waits'); ok(until(lambda: says(WAITS), 15), 'dizzy: and the window says why'); shot('dizzy-waits')
        writes(f, 'dizzy', [was[0].rstrip() + HOP24, was[1]]); time.sleep(3); use(1); order('end'); t0 = time.time(); alone = until(lambda: clip_of(both(f)[0], 'dizzy'), 25); alone or (print('FOUND dizzy not written while the window lay behind', flush=True), use(2)); ok(until(lambda: clip_of(both(f)[0], 'dizzy'), 20), 'dizzy: it goes in by itself when the agent is done' + (', also behind the other window' if alone else '')); # As in two.py: on Ubuntu a window that is wholly covered is not painted, and so does not look.
        print(f'FOUND dizzy went in {time.time() - t0:.1f} s after the agent was told to end', flush=True); now = both(f); ok(clip_of(now[0], 'hop') and lost(now[1], was[1]), f'dizzy: with the work of the agent, and the stars are drawn {drawn(now[1], was)}'); takes(f, 'dizzy'); use(2); shot('dizzy-after'); quiet('dizzy'); away()
    no_crash()
