#!/usr/bin/env python3
"""updatetxt.py <update.txt> <folder with the public files> <reader> <scratch> [the file for this system]: whether the public alpha.24 takes this update.txt for these files,
and nothing that differs from it in one byte. <reader> is bonekit-ai out of the public files of alpha.24."""
import hashlib, json, os, shutil, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
text, files, reader, top = sys.argv[1:5]; V = '0.1.0-alpha.25'; F = (sys.argv[5:] or ['bonekit-editor-macos-arm64.dmg'])[0]; mac, win = F.endswith('.dmg'), F.endswith('.exe')
good = open(text, 'rb').read(); said = json.loads(good.split(b'\n', 2)[2]); bad = 0
def ok(yes, what):
    global bad; print('ok   ' if yes else 'FAIL ', what); bad += not yes
NAMES = ['macos-arm64.dmg', 'macos-intel.dmg', 'windows-x64-setup.exe', 'linux-x64.deb', 'linux-x64.tar.gz']
ok(said['version'] == V and sorted(said['files']) == sorted('bonekit-editor-' + n for n in NAMES), 'it names alpha.25 and the five files of the editor')
sums = dict(reversed(l.split()) for l in open(files + '/SHA256SUMS'))
for n, e in said['files'].items():
    b = open(f'{files}/{n}', 'rb').read(); ok(e == {'bytes': len(b), 'sha256': hashlib.sha256(b).hexdigest()} and sums[n] == e['sha256'], f'{n}: {len(b)} bytes, {e["sha256"][:12]}, as in SHA256SUMS')
version = subprocess.run([reader, '--version'], capture_output=True, text=True).stdout.strip(); ok(version == 'bonekit-ai 0.1.0-alpha.24', f'the reader is {version}, without a word of a test')
app = f'{top}/Bonekit Editor.app/Contents'; os.makedirs(app + '/MacOS'); os.makedirs(app + '/Resources'); editor = app + '/MacOS/bonekit-editor' + ('.exe' if win else ''); shutil.copy(reader, editor)
open(app + ('/Resources/update.txt' if mac else '/MacOS/update.txt'), 'w').write(F + '\n')
def ask(name, words, what='known', dmg=None, said_=b''):
    d = f'{top}/{name}'; os.makedirs(d + '/update'); open(d + '/update/description.txt', 'wb').write(words)
    if dmg is not None: open(f'{d}/update/{V}-{F}', 'wb').write(dmg)
    r = subprocess.run([reader, 'update', what, editor] + ([d + '/tell'] if what == 'install' else []), input=said_, capture_output=True, env={**(os.environ if win else {'HOME': top, 'PATH': '/usr/bin:/bin:/usr/sbin:/sbin', 'TMPDIR': top}), 'BONEKIT_AI_SETTINGS': d})
    shutil.rmtree(d, ignore_errors=True); return [json.loads(l) for l in r.stdout.decode().splitlines()]
dmg = open(f'{files}/{F}', 'rb').read()
a = ask('good', good)[-1]; print(a); ok(a['event'] == 'news' and a['version'] == V and a['bytes'] == len(dmg) and not a['here'] and a['trouble'] is None, 'it is accepted: alpha.25 is news')
ok(ask('here', good, dmg=dmg)[-1]['here'] is True, 'the public file fits it')
i = len(dmg) // 2; other = dmg[:i] + bytes([dmg[i] ^ 1]) + dmg[i + 1:]
ok(ask('other', good, dmg=other)[-1]['here'] is False, 'the file with one changed bit does not'); a = ask('other-install', good, 'install', other)[-1]; ok(a.get('error') == 'wrong_file', f'and is not installed: {a.get("error")}')
# Without the word go nothing is replaced and nothing is started. The .deb would be installed by the system at once.
if not F.endswith('.deb'): a = ask('install', good, 'install', dmg); print(a); ok(a[-1]['event'] == 'ready' and a[-1]['version'] == V, 'ready to install' + (': the public file is unpacked, is signed by our team and notarised, and starts' if mac else ''))
ok(sorted(os.listdir(top)) == ['Bonekit Editor.app'] or not [n for n in os.listdir(top) if 'new.app' in n], 'nothing is left lying beside the app')
def flip(i): return i, ask(f'flip-{i}', good[:i] + bytes([good[i] ^ 1]) + good[i + 1:])[-1]['event']
with ThreadPoolExecutor(4) as pool: taken = [i for i, e in pool.map(flip, range(len(good))) if e != 'no_news']
# A bit of a letter in the signature can be the same letter as a capital one: that is the same number.
real = [i for i in taken if good[i:i + 1].lower() != bytes([good[i] ^ 1]).lower()]
ok(not real, f'one changed bit at each of the {len(good)} bytes: refused {len(good) - len(taken)} times, taken at {taken}')
for name, words in [('cut', good[:-1]), ('longer', good + b' '), ('empty', b''), ('page', b'<!doctype html>')]: ok(ask(name, words)[-1]['event'] == 'no_news', f'{name}: refused')
sys.exit(bad > 0)
