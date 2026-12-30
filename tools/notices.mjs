// Writes NOTICES.txt: the licences of everything that is linked into bonekit, bonekit-editor and bonekit-ai, on every
// system we build for. Reads the three lock files through cargo, and the texts out of the crates themselves.
// The player for web pages goes into the pages of others, so crates/web/NOTICES.txt has only what is in that.
// It ends with an error when a crate has a licence that is not in ALLOWED, or a text is missing.
//   node tools/notices.mjs           writes both files
//   node tools/notices.mjs --check   says whether they are still right, see tests/notices.sh
//   node tools/notices.mjs --of <Cargo.toml>...   prints the file for these programs instead, for the test
import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

// What we accept, best first: where a crate leaves the choice, the first one here is taken. All of them let anybody use,
// change and sell the work, and ask at most for their text to go along. Whoever adds one reads it first: a licence that
// asks for the source of the whole program (GPL, AGPL, LGPL) or of its own files (MPL) does not belong here.
const ALLOWED = [
  "MIT", "0BSD", "MIT-0", "ISC", "Zlib", "BSD-2-Clause", "BSD-3-Clause", "BSL-1.0", "Unlicense",
  "Apache-2.0 WITH LLVM-exception", "Apache-2.0", "Unicode-3.0",
  // For data only: the list of certificates in webpki-roots.
  "CDLA-Permissive-2.0",
];
const TARGETS = [
  "aarch64-apple-darwin", "x86_64-apple-darwin", "x86_64-pc-windows-gnu", "x86_64-pc-windows-msvc",
  "x86_64-unknown-linux-gnu", "x86_64-unknown-linux-musl",
];
const PROGRAMS = {
  file: "NOTICES.txt",
  manifests: ["crates/cli/Cargo.toml", "editor/Cargo.toml", "crates/ai/Cargo.toml"],
  targets: TARGETS,
  tools: ["rust", "musl", "mingw-w64"],
  about: `The licences of Bonekit and of what is inside its programs

This file is made by tools/notices.mjs and goes along with bonekit, bonekit-editor and bonekit-ai. Not every part is in every
program or on every system.`,
  itself: `Under the MIT licence or the Apache License 2.0, at your option. The first is here, the second is among the texts below. The example characters inside the programs,
Oren, Kirana, Gupala, Jalak and Naga, are under CC BY 4.0, https://creativecommons.org/licenses/by/4.0/:
"Bonekit example characters by mangerik". None of these gives a right to the name and the logo of Bonekit.

The letters and the icons of the editor have files of their own beside it: OFL.txt, LUCIDE.txt and LOBE-ICONS.txt.`,
  fonts: "crates/words/fonts/OFL.txt",
};
const PLAYER = {
  file: "crates/web/NOTICES.txt",
  manifests: ["crates/web/Cargo.toml"],
  targets: ["wasm32-unknown-unknown"],
  tools: ["rust", "dlmalloc"],
  about: `The licences of Bonekit's player for web pages and of what is inside it

This file is made by tools/notices.mjs and goes along with bonekit.js and bonekit.wasm.`,
  itself: `Under the MIT licence or the Apache License 2.0, at your option. The first is here, the second is at
https://www.apache.org/licenses/LICENSE-2.0. Neither gives a right to the name and the logo of Bonekit.`,
};

/** The licences to follow for an SPDX expression, or null when none that we accept is enough. */
function choose(expression) {
  const words = expression.replaceAll("/", " OR ").match(/[()]|[^\s()]+/g) ?? [];
  const cost = (ids) => Math.max(...ids.map((id) => ALLOWED.indexOf(id)));
  const one = () => {
    let id = words.shift();
    if (id === "(") {
      const inside = any();
      if (words.shift() !== ")") throw Error(`cannot read the licence "${expression}"`);
      return inside;
    }
    if (words[0] === "WITH") id += ` ${words.shift()} ${words.shift()}`;
    return ALLOWED.includes(id) ? [id] : null;
  };
  const all = () => {
    let found = one();
    while (words[0] === "AND") {
      words.shift();
      const next = one();
      found = found && next && [...new Set([...found, ...next])];
    }
    return found;
  };
  const any = () => {
    let best = all();
    while (words[0] === "OR") {
      words.shift();
      const next = all();
      if (next && (!best || cost(next) < cost(best))) best = next;
    }
    return best;
  };
  const found = any();
  if (words.length) throw Error(`cannot read the licence "${expression}"`);
  return found;
}

/** Every crate that is linked into the program of this manifest. What only builds or tests it is left out. */
function crates(manifest, targets) {
  const found = new Map();
  const cargo = (...args) => execFileSync("cargo", args, { encoding: "utf8", maxBuffer: 1 << 30, stdio: ["ignore", "pipe", "inherit"] });
  for (const target of targets) {
    // The one knows which crates are switched on, the other where they lie and what they say of themselves.
    const tree = cargo("tree", "--locked", "--manifest-path", manifest, "--target", target, "-e", "normal", "--prefix", "none", "-f", "{p}");
    const linked = new Set(tree.split("\n").map((line) => line.split(" ").slice(0, 2).join(" ")));
    const said = JSON.parse(cargo("metadata", "--locked", "--format-version", "1", "--filter-platform", target, "--manifest-path", manifest));
    for (const p of said.packages) if (linked.has(`${p.name} v${p.version}`)) found.set(p.id, p);
  }
  return found;
}

const text = (path) => readFileSync(path, "utf8").replaceAll("\r\n", "\n").replace(/[ \t]+$/gm, "").replace(/^\n+/, "").trimEnd();

/** The words in the name of a file with the text of only one licence. */
const NAMES = { MIT: /mit/i, "Apache-2.0": /apache/i, "Apache-2.0 WITH LLVM-exception": /apache/i, Zlib: /zlib/i, ISC: /isc/i };

/** The texts that a crate brings for these licences, and what it wants to be passed on beside them. */
function texts(crate, ids) {
  const folder = dirname(crate.manifest_path);
  const files = readdirSync(folder).filter((f) => /^(licen[sc]e|copying|copyright|notice|unlicense)/i.test(f) && !/\.(html|rs)$/i.test(f)).sort();
  const other = Object.values(NAMES).concat(/gpl|0bsd|unlicense/i);
  const wanted = files.filter((f) => {
    if (/^(notice|copyright)/i.test(f)) return true;
    if (ids.some((id) => NAMES[id]?.test(f))) return true;
    // A file with the name of another licence is one of those that we did not take.
    return !other.some((name) => name.test(f.replace(/^licen[sc]e/i, "")));
  });
  const only = wanted.length || ids.length > 1 ? wanted : files;
  return only.map((f) => text(join(folder, f)));
}

const mit = (who) => `${who}\n\n${text(join(root, "LICENSE-MIT")).replace(/^[\s\S]*?(?=Permission is hereby)/, "")}`;

function notices({ manifests, targets, tools, about, itself, fonts }) {
  const all = new Map();
  for (const manifest of manifests) for (const [id, crate] of crates(resolve(root, manifest), targets)) all.set(id, crate);
  const rows = [];
  const used = new Map();
  const wrong = [];
  const byName = (a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : a.version < b.version ? -1 : 1);
  for (const crate of [...all.values()].sort(byName)) {
    // Ours, whose licences stand at the top.
    if (crate.source === null && crate.name.startsWith("bonekit-")) continue;
    const name = `${crate.name} ${crate.version}`;
    const ids = crate.license && choose(crate.license);
    if (!ids) {
      wrong.push(`${name}: the licence "${crate.license}" is not on the list in tools/notices.mjs`);
      continue;
    }
    rows.push(`${name}: ${ids.join(" and ")}${crate.license === ids[0] ? "" : `, out of ${crate.license}`}`);
    let found = texts(crate, ids);
    if (!found.length) {
      // Its package has no text of a licence. So the usual one, with the names that it gives.
      const who = crate.authors.map((a) => a.replace(/\s*<.*>/, "")).join(", ") || `The authors of ${crate.name}`;
      if (ids.join() === "MIT") found = [mit(`Copyright (c) ${who} (${crate.repository})`)];
      else if (ids.join() === "Apache-2.0") found = [text(join(root, "LICENSE-APACHE"))];
      else if (ids.join() === "BSL-1.0") found = [text(join(root, "tools/notices/boost.txt"))];
      else wrong.push(`${name}: no text of its licence, ${ids.join(" and ")}`);
    }
    for (const one of found) used.set(one, [...(used.get(one) ?? []), name]);
  }
  if (wrong.length) throw Error(wrong.join("\n"));
  const line = "=".repeat(100);
  const parts = [
    `${about}

1. Bonekit itself
2. The libraries: ${rows.length} of them, each with the licence that we follow
3. What the tools that build it put in
4. The texts of the licences${fonts ? "\n5. The fonts for words in a drawing, with their licences" : ""}`,
    `1. Bonekit itself

${itself}

${text(join(root, "LICENSE-MIT"))}`,
    `2. The libraries\n\n${rows.join("\n")}`,
    `3. What the tools that build it put in\n\n${tools.map((f) => text(join(root, `tools/notices/${f}.txt`))).join("\n\n---\n\n")}`,
    `4. The texts of the licences`,
    ...[...used].map(([body, names]) => `Used by: ${names.join(", ")}\n\n${body}`),
    ...(fonts ? [`5. The fonts for words in a drawing, with their licences\n\n${text(join(root, fonts))}`] : []),
  ];
  return `${parts.join(`\n\n${line}\n\n`)}\n`;
}

const [how, ...of] = process.argv.slice(2);
try {
  if (how === "--of") process.stdout.write(notices({ ...PROGRAMS, manifests: of.map((path) => resolve(path)) }));
  else for (const program of [PROGRAMS, PLAYER]) {
    const made = notices(program), file = join(root, program.file);
    if (how !== "--check") writeFileSync(file, made);
    else if (made !== readFileSync(file, "utf8")) throw Error(`${program.file} is old. Run: node tools/notices.mjs`);
  }
} catch (e) {
  console.error(e.message);
  process.exit(1);
}
