// The whole way from one packed editor to the next, with the real windows, on the system that this runs on. Started by
// .github/workflows/update.yml, which builds both for a test: they ask the server in here, and press their own buttons.
//   node tests/update/whole.mjs <folder with the files of the old one> <folder with those of the new one> <new version>
// It installs, starts and ends editors and opens windows, so it is nothing for the computer of a person.
import assert from 'node:assert/strict';
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { text } from 'node:stream/consumers';
import { setTimeout as wait } from 'node:timers/promises';
import { describe, serve } from './server.mjs';

assert.ok(process.env.CI, 'Only on a computer that nobody uses');
const [before, after, version] = process.argv.slice(2);
const system = process.platform, windows = system === 'win32', mac = system === 'darwin';
const exe = windows ? '.exe' : '';
const top = realpathSync.native(mkdtempSync(join(tmpdir(), 'bonekit-whole-')));
const step = (text) => console.log(`== ${text}`);
const run = (program, ...words) => execFileSync(program, words, { stdio: ['ignore', 'pipe', 'inherit'] }).toString().trim();
const file = (folder, end) => resolve(folder, readdirSync(folder).find((f) => /^bonekit-editor-/.test(f) && f.endsWith(end)) ?? assert.fail(`no ${end} in ${folder}`));
const old = /^version = "(.*)"/m.exec(readFileSync('editor/Cargo.toml', 'utf8'))[1];
const says = (editor) => run(editor, '--version').replace('bonekit-editor ', '');

const state = {};
const server = await serve(state);
function offer(end) {
	const files = { [file(after, end).split(/[\\/]/).at(-1)]: readFileSync(file(after, end)) };
	Object.assign(state, { files, text: describe(version, files), odd: null, slow: 0, asked: [] });
}

/** The processes of this editor, by its whole path. */
function running(editor) {
	if (windows) {
		const said = run('powershell', '-NoProfile', '-Command', `Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -eq '${editor}' } | ForEach-Object { $_.ProcessId }`);
		return said.split(/\s+/).filter(Boolean).map(Number);
	}
	const all = run('ps', '-axo', 'pid=,command=').split('\n').map((l) => /^\s*(\d+) (.*)$/.exec(l)).filter(Boolean);
	return all.filter(([, , line]) => line === editor || line.startsWith(`${editor} `)).map(([, id]) => Number(id));
}
async function end(editor) {
	for (const id of running(editor)) process.kill(id, 'SIGKILL');
	while (running(editor).length) await wait(100);
}
async function until(what, done, seconds = 120) {
	for (const from = Date.now(); !(await done()); await wait(250)) assert.ok(Date.now() - from < seconds * 1000, `not within ${seconds} s: ${what}`);
}

/** Settings of their own, with a character that has work in it which was never saved. */
function person(name) {
	const home = join(top, name), settings = join(home, 'editor'), character = join(home, 'my game', 'kirana');
	cpSync('characters/kirana', character, { recursive: true });
	mkdirSync(settings, { recursive: true });
	const kept = readFileSync(join(character, 'character.toml'), 'utf8').replace('[character]', '[character]\n# never saved');
	writeFileSync(join(character, 'character.unsaved.toml'), kept);
	const real = realpathSync(character);
	writeFileSync(join(settings, 'tabs.txt'), `open\t${real}\nview\t${real}\n`);
	writeFileSync(join(settings, 'size.txt'), '1.1');
	writeFileSync(join(settings, 'welcome.txt'), 'shown');
	writeFileSync(join(settings, 'version.txt'), old);
	const env = { ...process.env, BONEKIT_EDITOR_SETTINGS: settings, BONEKIT_AI_SETTINGS: join(home, 'ai'), BONEKIT_EDITOR_UPDATE: 'press' };
	return { settings, env, character: real, kept, ai: join(home, 'ai/update') };
}
const open = (editor, who) => spawn(editor, [], { env: who.env, stdio: ['ignore', 'inherit', 'inherit'] });
/** What bonekit-ai says about this copy. The server in here has to go on meanwhile. */
async function look(editor, settings) {
	const child = spawn(join(dirname(editor), `bonekit-ai${exe}`), ['update', 'look', editor], { env: { ...process.env, BONEKIT_AI_SETTINGS: join(top, settings) }, stdio: ['ignore', 'pipe', 'inherit'] });
	return JSON.parse(await text(child.stdout));
}

async function whole(name, editor, who = person(name)) {
	step(`${name}: from ${old} to ${version}`);
	assert.equal(says(editor), old);
	const code = new Promise((done) => open(editor, who).once('exit', done));
	assert.equal(await Promise.race([code, wait(240_000, 'no end', { ref: false })]), 0, 'the old editor ends well');
	await until('the new editor runs', () => running(editor).length === 1);
	assert.equal(says(editor), version);
	const told = join(who.settings, 'update', 'told.txt');
	await until('the new editor has read what came of it', () => !existsSync(told));
	await wait(8000);
	assert.equal(running(editor).length, 1, 'it runs on');
	assert.ok(/^open\t.*kirana\r?$/m.test(readFileSync(join(who.settings, 'tabs.txt'), 'utf8')), 'the tab');
	assert.equal(readFileSync(join(who.settings, 'size.txt'), 'utf8').trim(), '1.1');
	assert.equal(readFileSync(join(who.character, 'character.unsaved.toml'), 'utf8'), who.kept, 'the work that was not saved');
	assert.equal(readFileSync(join(who.settings, 'version.txt'), 'utf8').trim(), version, 'it tells what is new');
	picture(name);
	await end(editor);
	const left = existsSync(who.ai) ? readdirSync(who.ai) : [];
	assert.deepEqual(left.filter((f) => /bonekit-editor|unpacked/.test(f)), [], 'the download is gone');
	console.log(`${name}: OK`);
}
function picture(name) {
	mkdirSync('target/update', { recursive: true });
	const to = resolve(`target/update/${system}-${name}.png`);
	if (mac) spawnSync('screencapture', ['-x', to]);
	else if (windows) spawnSync('powershell', ['-NoProfile', '-Command', `Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $b=[Windows.Forms.SystemInformation]::VirtualScreen; $p=New-Object Drawing.Bitmap $b.Width,$b.Height; [Drawing.Graphics]::FromImage($p).CopyFromScreen($b.Location,[Drawing.Point]::Empty,$b.Size); $p.Save('${to}')`]);
	else spawnSync('import', ['-window', 'root', to]);
}
/** The editor is ended hard while it downloads, then the line is cut, and the third time it goes on to the end. */
async function cut(name, editor) {
	step(`${name}: a download that is broken off twice`);
	const who = person(`${name}-cut`);
	const has = () => {
		const part = existsSync(who.ai) && readdirSync(who.ai).find((f) => f.endsWith('.part'));
		return part ? statSync(join(who.ai, part)).size : 0;
	};
	state.slow = Math.ceil(Object.values(state.files)[0].length / 60);
	const first = open(editor, who);
	await until('the download runs', () => has() > 0);
	await wait(1000);
	first.kill('SIGKILL');
	await end(editor);
	await wait(1000);
	const kept = has();
	assert.ok(kept > 0, 'what was there is kept');
	const second = spawn(editor, [], { env: who.env, stdio: ['ignore', 'inherit', 'pipe'] });
	const why = text(second.stderr);
	const code = new Promise((done) => second.once('exit', done));
	await until('it goes on', () => has() > kept);
	server.closeAllConnections();
	assert.equal(await code, 3, 'it stops');
	assert.match(await why, /the update: No internet/);
	assert.equal(says(editor), old);
	state.slow = 0;
	await whole(`${name}-cut`, editor, who);
	assert.ok(state.asked.some((a) => a.headers.range), 'it went on where it had stopped');
}

/** Two windows: neither installs. */
async function twice(name, editor) {
	step(`${name}: opened twice`);
	const who = person(`${name}-twice`);
	// This one presses nothing.
	const { BONEKIT_EDITOR_UPDATE: _, ...env } = who.env;
	open(editor, { env });
	await wait(6000);
	open(editor, who);
	const done = () => existsSync(who.ai) && readdirSync(who.ai).some((f) => /\.(dmg|exe|gz|deb)$/.test(f));
	await until('it is downloaded', done);
	// Then SmartScreen would ask about the installer.
	if (windows) assert.throws(() => readFileSync(join(who.ai, `${readdirSync(who.ai).find((f) => f.endsWith('.exe'))}:Zone.Identifier`)), { code: 'ENOENT' }, 'nothing marks it as a file from the internet');
	await wait(10000);
	assert.equal(running(editor).length, 2, 'both still run');
	assert.equal(says(editor), old);
	await end(editor);
}

/** The step that changes files is ended hard at many moments. An editor has to start each time. */
async function broken(name, editor, install, again) {
	step(`${name}: ended hard in the middle`);
	const seen = new Set(), start = Date.now();
	assert.equal(await new Promise((done) => install().once('exit', done)), 0);
	const all = Date.now() - start;
	await again();
	// Most of them where it changes the files, near the end.
	for (const part of [0.05, 0.3, 0.6, 0.7, 0.75, 0.8, 0.84, 0.88, 0.91, 0.94, 0.97, 1]) {
		const child = install(), after = Math.round(all * part);
		const ended = new Promise((done) => child.once('exit', done));
		await wait(after);
		if (windows) spawnSync('taskkill', ['/F', '/T', '/PID', String(child.pid)]);
		else try { process.kill(-child.pid, 'SIGKILL'); } catch { /* it was quicker */ }
		await ended;
		const now = says(editor);
		console.log(`after ${after} of ${all} ms it is ${now}`);
		assert.ok([old, version].includes(now));
		seen.add(now);
		if (now === version) { await again(); assert.equal(says(editor), old); }
	}
	assert.ok(seen.has(old), 'it was in time at least once');
	assert.equal(await new Promise((done) => install().once('exit', done)), 0);
	assert.equal(says(editor), version, 'and a whole one works after that');
}

if (mac) {
	const place = join(top, 'Some Apps'), app = join(place, 'Bonekit Editor.app'), editor = join(app, 'Contents/MacOS/bonekit-editor');
	const image = file(before, '.dmg'), mount = join(top, 'mount');
	const put = () => {
		rmSync(place, { recursive: true, force: true });
		mkdirSync(place);
		mkdirSync(mount, { recursive: true });
		run('hdiutil', 'attach', '-quiet', '-nobrowse', '-readonly', '-mountpoint', mount, image);
		run('ditto', join(mount, 'Bonekit Editor.app'), app);
		run('hdiutil', 'detach', '-quiet', '-force', mount);
	};
	offer('.dmg');
	put();
	await whole('app', editor);
	put();
	await cut('app', editor);
	put();
	await twice('app', editor);
	step('out of the disk image it says what to do');
	mkdirSync(mount, { recursive: true });
	run('hdiutil', 'attach', '-quiet', '-nobrowse', '-readonly', '-mountpoint', mount, image);
	const said = await look(join(mount, 'Bonekit Editor.app/Contents/MacOS/bonekit-editor'), 'image');
	console.log(said.trouble);
	assert.match(said.trouble, /runs from the disk image/);
	run('hdiutil', 'detach', '-quiet', '-force', mount);
} else if (windows) {
	const editor = join(process.env.LOCALAPPDATA, 'Programs', 'Bonekit Editor', 'bonekit-editor.exe');
	const setup = file(before, '.exe'), next = file(after, '.exe');
	const put = (folder) => assert.equal(spawnSync(setup, folder ? ['/S', `/D=${folder}`] : ['/S'], { windowsVerbatimArguments: true }).status, 0);
	offer('.exe');
	put();
	await whole('setup', editor);
	const link = join(process.env.APPDATA, 'Microsoft/Windows/Start Menu/Programs/Bonekit Editor.lnk');
	assert.ok(existsSync(link));
	assert.deepEqual(readdirSync(dirname(editor)).filter((f) => /^bonekit-(new|old)/.test(f)), []);
	// A folder that the person has chosen, with a space in it and a file of their own.
	const own = join(top, 'my programs');
	mkdirSync(own);
	writeFileSync(join(own, 'mine.txt'), 'mine');
	put(own);
	await whole('own-folder', join(own, 'bonekit-editor.exe'));
	assert.equal(readFileSync(join(own, 'mine.txt'), 'utf8'), 'mine');
	put(own);
	await cut('own-folder', join(own, 'bonekit-editor.exe'));
	put(own);
	await twice('own-folder', join(own, 'bonekit-editor.exe'));
	step('a file that somebody holds: the old one stays');
	const held = join(own, 'bonekit-editor.exe');
	const holder = spawn('powershell', ['-NoProfile', '-Command', `$f=[IO.File]::Open('${held}','Open','Read','Read'); 'held'; Start-Sleep 60`], { stdio: ['ignore', 'pipe', 'inherit'] });
	await new Promise((done) => holder.stdout.once('data', done));
	const refused = spawnSync(next, ['/S', `/D=${own}`], { windowsVerbatimArguments: true });
	console.log('the installer ends with', refused.status);
	assert.notEqual(refused.status, 0);
	assert.equal(says(held), old);
	assert.deepEqual(readdirSync(own).filter((f) => /^bonekit-(new|old)/.test(f)), []);
	holder.kill();
	await wait(1000);
	step('a full disk: the old one stays');
	const script = join(top, 'disk.txt'), disk = join(top, 'small.vhd');
	const size = Math.ceil(['bonekit-editor.exe', 'bonekit.exe', 'bonekit-ai.exe'].reduce((n, f) => n + readFileSync(join(own, f)).length, 0) / 1e6 * 1.7) + 16;
	writeFileSync(script, `create vdisk file="${disk}" maximum=${size} type=fixed\r\nselect vdisk file="${disk}"\r\nattach vdisk\r\ncreate partition primary\r\nformat fs=ntfs quick label=small\r\nassign letter=X\r\n`);
	console.log(run('diskpart', '/s', script).split('\n').at(-1), size, 'MB');
	put('X:\\Bonekit');
	const full = spawnSync(next, ['/S', '/D=X:\\Bonekit'], { windowsVerbatimArguments: true });
	console.log('the installer ends with', full.status);
	assert.notEqual(full.status, 0);
	assert.equal(says('X:\\Bonekit\\bonekit-editor.exe'), old);
	assert.deepEqual(readdirSync('X:\\Bonekit').filter((f) => /^bonekit-(new|old)/.test(f)), []);
	writeFileSync(script, `select vdisk file="${disk}"\r\ndetach vdisk\r\n`);
	run('diskpart', '/s', script);
	await broken('setup', held, () => spawn(next, ['/S', `/D=${own}`], { windowsVerbatimArguments: true }), async () => put(own));
	step('and it can be removed');
	assert.equal(spawnSync(join(own, 'uninstall.exe'), ['/S', `_?=${own}`], { windowsVerbatimArguments: true }).status, 0);
	assert.deepEqual(readdirSync(own).filter((f) => f !== 'uninstall.exe'), ['mine.txt']);
} else {
	const home = join(top, 'home');
	mkdirSync(home);
	process.env.HOME = home;
	delete process.env.XDG_DATA_HOME;
	delete process.env.XDG_CONFIG_HOME;
	const unpack = (from, to) => { rmSync(to, { recursive: true, force: true }); mkdirSync(to, { recursive: true }); run('tar', '-xzf', file(from, '.tar.gz'), '-C', to); return join(to, 'bonekit-editor-linux-x64'); };
	const quiet = { stdio: 'ignore', detached: true };
	offer('.tar.gz');
	const alone = join(unpack(before, join(top, 'unpacked')), 'bonekit-editor');
	await whole('archive', alone);
	unpack(before, join(top, 'unpacked'));
	await cut('archive', alone);
	unpack(before, join(top, 'unpacked'));
	await twice('archive', alone);
	step('a folder that may not be written to: it says so, and nothing changes');
	chmodSync(dirname(alone), 0o500);
	const said = await look(alone, 'closed');
	assert.match(said.trouble, /may not change/);
	chmodSync(dirname(alone), 0o755);
	const first = unpack(before, join(top, 'first')), second = unpack(after, join(top, 'second'));
	const installed = join(home, '.local/lib/bonekit-editor/bonekit-editor');
	run(join(first, 'install.sh'));
	await whole('install.sh', installed);
	run(join(home, '.local/lib/bonekit-editor/uninstall.sh'));
	run(join(first, 'install.sh'));
	await broken('install.sh', installed, () => spawn(join(second, 'install.sh'), [], quiet), async () => run(join(first, 'install.sh')));
	run(join(home, '.local/lib/bonekit-editor/uninstall.sh'));
	assert.ok(!existsSync(installed));
	// The system asks for the password in a window. Here a rule of the system says yes.
	offer('.deb');
	const installedForAll = '/usr/lib/bonekit-editor/bonekit-editor';
	run('sudo', 'apt-get', 'install', '-qy', '--allow-downgrades', file(before, '.deb'));
	await whole('deb', installedForAll);
	assert.match(run('dpkg-query', '-W', '-f', '${Version}', 'bonekit-editor'), /^9\.0\.0~/);
}
server.closeAllConnections();
server.close();
rmSync(top, { recursive: true, force: true, maxRetries: 5 });
console.log(`WHOLE WAY OK on ${system}`);
