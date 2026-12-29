// Writes the description of a release by which the editor finds out that there is a newer one, and signs it. See
// crates/ai/src/update.rs, which reads it.
//   BONEKIT_UPDATE_KEY=<file of the private key> node tools/update.mjs <folder with the files of the release> <version> <where to>
// It takes the files exactly as they lie there, so it comes last, after the files for macOS are signed. The key is an
// Ed25519 key in the form PKCS 8, PEM. Its public half has to be one of those that the editor knows.
import { createHash, createPrivateKey, createPublicKey, sign } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const FILES = ['macos-arm64.dmg', 'macos-intel.dmg', 'windows-x64-setup.exe', 'linux-x64.deb', 'linux-x64.tar.gz'].map((end) => `bonekit-editor-${end}`);
const [folder, version, to] = process.argv.slice(2);
const fail = (why) => { console.error(why); process.exit(1); };
if (!to || !process.env.BONEKIT_UPDATE_KEY) fail('BONEKIT_UPDATE_KEY=<private key> node tools/update.mjs <folder> <version> <where to>');
if (!/^\d+\.\d+\.\d+(-(alpha|beta|rc)\.\d+)?$/.test(version)) fail(`${version} is no version`);

const key = createPrivateKey(readFileSync(process.env.BONEKIT_UPDATE_KEY));
const open = Buffer.from(createPublicKey(key).export({ format: 'jwk' }).x, 'base64url').toString('hex');
// BONEKIT_UPDATE_KEYS is set where the editor was built with other keys, for a test.
const known = process.env.BONEKIT_UPDATE_KEYS ?? readFileSync(new URL('../crates/ai/src/update.rs', import.meta.url), 'utf8');
if (!known.includes(open)) fail('No editor knows this key.');

const files = {};
// Tests make a release for one system only.
for (const file of process.env.BONEKIT_UPDATE_FILES?.split(' ') ?? FILES) {
	const bytes = readFileSync(join(folder, file));
	files[file] = { bytes: bytes.length, sha256: createHash('sha256').update(bytes).digest('hex') };
}
const form = 'bonekit-update 1\n', body = `${JSON.stringify({ version, files }, null, '\t')}\n`;
writeFileSync(to, `${form}${sign(null, Buffer.from(form + body), key).toString('hex')}\n${body}`);
console.log(`${to}: ${version}, ${Object.keys(files).length} files`);
