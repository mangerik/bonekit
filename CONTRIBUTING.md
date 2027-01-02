# Contributing to Bonekit

Thank you for wanting to help. This page says how to build Bonekit, how to check a change and how to send it.

Questions, ideas and bug reports go to the [issues](https://github.com/mangerik/bonekit/issues). For a bigger change, open an issue first, so nobody does work that cannot be merged. A weakness that could harm users goes through the private route in [SECURITY.md](SECURITY.md), not through an issue.

Everybody who takes part follows the [code of conduct](CODE_OF_CONDUCT.md).

## What you need

| Tool | Version | For |
|---|---|---|
| [Rust](https://rustup.rs) | 1.89 or newer; 1.95 for the editor | The program, `crates/`, and the editor, `editor/` |
| [Godot](https://godotengine.org/download) | 4.7 or newer; the automatic checks use 4.7.2 | The addon, the demo and the checks in `tests/` |
| [Node](https://nodejs.org), and Chrome for the player | 22 or newer | The checks of the player for web pages and of `bonekit mcp` |
| FFmpeg, on Linux only | with `libx264` | The tests that save films |
| A Unix shell | | The scripts in `tests/`. On Windows, Git Bash or WSL |

The scripts look for Godot in `/opt/homebrew/bin/godot`. Set `GODOT` if yours is elsewhere:

```sh
export GODOT=/path/to/godot
```

The scripts are easy on your computer: Godot runs one at a time, and cargo uses four jobs. On a strong machine, `BONEKIT_JOBS` lets Godot and cargo each do more at once:

```sh
BONEKIT_JOBS=8 tests/check.sh
```

It counts for the scripts only. For a `cargo` command that you type yourself, use `-j 4`.

## Build

```sh
git clone https://github.com/mangerik/bonekit.git
cd bonekit
cargo build --release              # the program is target/release/bonekit
cargo install --path crates/cli    # or install your own bonekit
```

Where everything is: see [Working on Bonekit](README.md#working-on-bonekit) in the README.

## Check a change

A pull request runs the commands below as far as it touches what they check, on Linux and Windows, and all of them have to pass. Only most of the tests that open the window of the editor do not run on Windows yet, as the top of `tests/editor-on-windows.sh` says. Run the commands before you send it. A change to documents alone starts nothing, except to the guide and the skill, because the program contains them and the example scripts of the guide are run in Godot.

The tests of the editor are shared out among several computers there. `tests/editor-part.sh` deals out the list of all tests, so a new one needs nothing, and a check at the end fails when one did not run or ran twice. The run on `main` after a merge is short when the pull request has tried the same commit, see `.github/already.sh`.

**macOS is not checked on GitHub for a pull request**, but for the update of the editor, only for a version tag or when a maintainer starts a workflow by hand. Whoever merges runs every command below on a Mac first.

On macOS, Linux and Windows:

```sh
cargo fmt --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

On Linux, the official clients of the Model Context Protocol talk to `bonekit mcp`, which needs Node and downloads them once:

```sh
tests/mcp.sh                  # ends in MCP OK
```

```sh
tests/acp.sh                  # the chat of the editor talks to an agent on the official library of the Agent Client Protocol, ends in ACP OK
```

```sh
tests/gateway.sh              # holds the fake gateway of the tests against docs/ai-protocol.md, ends in GATEWAY OK
tests/ai.sh                   # checks crates/ai and lets it work with that gateway, ends in AI OK
tests/update.sh               # lets it look for a new version of the editor, fetch it and install it, with a server on this computer, and refuse what is wrong, ends in UPDATE OK
tests/ai-agent.sh             # only on macOS: lets the real opencode work with that gateway, in a sandbox, ends in AI AGENT OK. Downloads it once, 114 MB
tests/ai-editor.sh            # lets the editor work with bonekit-ai, that gateway and a stand-in for the agent, and paints every state, ends in AI EDITOR OK
```

The editor has a Cargo workspace of its own, so the same three commands run once more inside `editor/`. So has the Rust core for Godot: `cargo fmt --check` and `cargo clippy --release --locked -- -D warnings` inside `crates/godot/`, which needs Rust 1.94. Its tests use the real window without a screen and leave pictures of it in `editor/target/pictures/`. On Linux they need a Vulkan driver, for example the package `mesa-vulkan-drivers`.

On Linux with Godot:

```sh
tests/check.sh                # builds every character twice and drives it in Godot, ends in ALL OK; runs tests/runtime.sh
git fetch origin tag prototype-v2
tests/reference.sh            # makes the reference data again from that tag, ends in REFERENCE OK
tests/compare.sh --pictures   # compares numbers and pictures with the reference, ends in RUST OK
tests/pictures.sh             # compares what bonekit look and the editor paint with what Godot paints
tests/core.sh --pictures      # builds the Rust core for Godot and holds it against the runtime in GDScript, ends in CORE OK
tests/player.sh               # does the same with the player for web pages, and plays on its demo page, ends in PLAYER OK
```

Without Godot and without a window:

```sh
tests/view.sh                 # uses <bonekit-view>, and each of the finished components, in the engines of Chrome, Safari and Firefox, ends in VIEW OK. Downloads Playwright and its browsers once
tools/pack-player.sh          # packs the player for web pages into dist/bonekit-web-player.zip
tests/web-player.sh           # unpacks that file and uses the example in it in the same engines, ends in WEB PLAYER OK
```

`tests/compare.sh --pictures`, `tests/core.sh --pictures`, `tests/pictures.sh` and `tests/player.sh` open a window and need a display. On a machine without one, put `xvfb-run -a` in front. Without `--pictures` it compares only the numbers and needs no window. All of these scripts also run on a Mac. The player is built for the browser, which needs `rustup target add wasm32-unknown-unknown` once. `tests/player.sh --safari` opens the same check in Safari.

After a change to the skill, the server or `look`, a maintainer lets a fresh agent make a character from one sentence, in an empty folder on a Mac. `tests/agent.sh` runs the agent whose command it is given, counts, and plays the result in Godot and on the demo page. It costs money and a person has to look at the pictures, so no other script starts it. Before the first run, `tests/agent-user-make.sh` makes a macOS user of its own for the agent, once, with `sudo`, so that it reaches nothing of yours; `tests/agent-user-remove.sh` takes it away again, and `tests/agent-user.sh` tries both without changing your Mac.

The downloads for every system are built only for a version tag, or by hand: `gh workflow run release.yml --ref <branch>`. `tools/installers.sh` makes the same files on one Mac, and can sign those for macOS, as the top of `tools/pack-editor.sh` says; `tests/signing.sh` tries that without a certificate and ends in SIGNING OK. `tools/installers.sh` packs no program that holds a path of the computer that built it, and `tools/build-player.sh` makes no such player; `tests/installers.sh` tries both and ends in INSTALLERS OK. `tests/linux-package.sh`, on an Ubuntu or a Debian, does the same with both files of the editor for Linux and ends in LINUX PACKAGE OK, and `tests/linux-install.sh` installs the real ones in Docker and starts the editor. `NOTICES.txt` lies in each of them. After a change to the way they are packed, a maintainer starts it once.

The editor [updates itself](docs/guide.md#new-versions) from a small signed file that names the version, its files, their sizes and their checksums. `tools/update.mjs` writes it, last of all, when the files for macOS are signed; its top says how. The key is not in this repository. `crates/ai/src/update.rs` holds the public half of it and that of a spare one, and says what is refused. `.github/workflows/update.yml` goes the whole way on every system, from one packed editor to the next, against a server on the same computer: a build for that is made with the variables of `tests/update/build.sh`, and trusts a key that is worth nothing.

## Rules that the checks enforce

- **The same input gives the same bytes, on every system.** Do not call `sin`, `cos`, `powf` and the like from the standard library; use the crate `libm`. Clippy refuses the others, see `clippy.toml`.
- **The built examples are in git.** If your change alters what a character builds into, build it again and commit the result: `bonekit build characters/kirana -o godot/characters`. `tests/check.sh` fails while `godot/characters/` is old.
- **Every runtime behaves alike.** [docs/runtime-spec.md](docs/runtime-spec.md) says what a character does in a game, and `tests/runtime/` holds what the addon makes of it. `cargo test` holds `crates/play` against the same files, and `tests/core.sh` the same crate inside Godot, `crates/godot`. Who changes the behaviour on purpose changes the specification, the addon and `crates/play` in the same pull request, runs `tests/runtime.sh --write`, and commits what it writes.
- **Godot and the editor move alike.** `tests/play/` does the same for single clips. Run `tests/play.sh` after a change to the addon or to an example character, and commit what it writes.
- **`bonekit look` sees the same on every system.** `tests/look.txt` holds its words and a checksum of its pictures. After a change that is meant, also to an example character, look at the pictures, run `BONEKIT_WRITE=1 cargo test -p bonekit-cli -p bonekit-hints`, and commit what it writes. It holds two films of `tests/films/` as well, which `make.py` there draws. The same command writes `tests/bytes.txt`, checksums of the built templates against which the editor is tested, `tests/check.txt`, what `bonekit check` says to people about every character here and about one mistake or hint of each kind, and `crates/hints/src/examples.txt`, by which `bonekit check` recognises a drawing that was taken from an example. After a change to its painter run `tests/pictures.sh`.
- **The guide is part of the program.** `bonekit guide` prints `skills/bonekit/SKILL.md`, the recipes in `skills/bonekit/recipes/` and parts of `docs/guide.md`, cut out by their headings. `cargo test` fails when such a heading is gone, when the skill names a command that does not exist, or when it grows past 1,000 words or a recipe past 800. After a change to the look of an example, `tools/examples.sh` paints `skills/bonekit/examples.png` again.
- **No network and no other programs.** `clippy.toml` forbids both in everything that ships, because `bonekit mcp` works for agents. Tests may, and say so at their top. `crates/ai` is a program of its own that speaks [docs/ai-protocol.md](docs/ai-protocol.md) over the network and looks for new versions of the editor; it has its own `Cargo.lock`, so that no network library gets into the others. Two files have an exception: `editor/src/acp.rs` starts the agent that the person has chosen for the chat, and `bonekit` to cut films, and `editor/src/movie/encoder/other.rs` starts `ffmpeg` on Linux to make a film.
- **No test talks to a real agent.** The tests of the chat use `editor/examples/stand_in.rs`, which needs no account, and `editor/.cargo/config.toml` hides the agents of your computer from them. What the editor allows an agent to do is in `judge` in `editor/src/acp.rs`; a change to it needs a case in the test beside it.
- **No test touches the passwords of the person who runs it.** `bonekit-ai` keeps its token in the Keychain, the Credential Manager or the Secret Service. With `BONEKIT_AI_SETTINGS` it uses a folder instead, and `tests/ai/check.mjs` never starts it without. The one test of the real place is started by hand, see `crates/ai/src/store.rs`.
- **A film comes from strangers.** Nothing in `crates/cli/src/mp4.rs` and `film.rs` believes a number of the file before it fits, and everything has a limit. A test damages the films of `tests/films/` in some hundred ways; each has to end in a sheet or in a sentence.
- **The examples get no hints.** They are the standard, so a hint of `bonekit check` about one of them is a false alarm, and `cargo test` fails.
- **`crates/play` has no engine in it.** It builds for the browser too. `crates/file` reads the character file for it, and is a crate of its own because the player builds it for size and the rest for speed. `crates/web` is only what a page needs to call it, and `bonekit.js` beside it paints. A change to either runs `tests/player.sh` and `tests/view.sh`. Both files together may have 165 KB with gzip, which `tools/build-player.sh` checks. After a change to how it paints, `tests/view/measure.mjs` measures 40 of them on one page.
- **The reference stays.** `tests/reference/` and the limits in [tests/README.md](tests/README.md) say how close a character has to be to the prototype. A change that needs another reference or a wider limit has to say why, in its own pull request.

- **The licences go along.** `NOTICES.txt` holds those of every library in the programs, and `crates/web/NOTICES.txt` those in the player for web pages. After a change to a `Cargo.lock` run `node tools/notices.mjs` and commit what it writes. `tests/notices.sh` fails while one of them is old, and when a library has a licence that is not on the list at the top of that script; it ends in NOTICES OK.

## Rules that people enforce

- **One topic for each pull request.** Small ones are reviewed sooner.
- **A test with every fix.** A fix for reading SVG or for the meshes comes with a small drawing or test that fails without it. Test drawings are in `tests/drawings/`.
- **A new example character needs its movements recorded.** Put its folder in `characters/` and build it into `godot/characters/`. Then run `tests/runtime.sh --write` and `tests/play.sh`, and commit what they write to `tests/runtime/` and `tests/play/`. Without these files `tests/check.sh` fails; with them it checks the character like the others. A character that you make for your own game needs none of this.
- **Keep the script interface and the file format stable.** Open an issue before you change a function or signal of the character, or anything in [docs/format.md](docs/format.md) (Indonesian). A change to the file format is written down there, and old files must still load.
- **Documents follow the code.** If the way to use Bonekit changes, update `README.md`, `docs/guide.md` and `docs/features.md`, and their Indonesian versions `README.id.md` and `docs/id/`. If you do not write Indonesian, say so in the pull request and a maintainer does it.
- **No numbers without a measurement.** A claim about speed names the device, the renderer and how it was measured.
- **Plain English.** Messages of the program, comments and documents use short sentences and common words, because many readers use a translator.

## Send it

1. Fork the repository and make a branch from `main`.
2. Make the change, with its test and its documents.
3. Run the checks above.
4. Write commit messages in English that say what the change does, for example `Read the SVG files that drawing programs save`.
5. Open a pull request against `main` and fill in the template.

The history of `main` is one line without merge commits. Rebase your branch on `main` when it has moved; a maintainer merges it when every check is green and the review is done.

A maintainer can merge several with one round of checks: `tools/merge.sh 91 93 94` puts them on top of each other in this order, tries them together, and moves `main` forward when all is green. When it is not, `main` stays, and the script says which one began it.

## Licence

Bonekit is under either of the Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)) or the MIT licence ([LICENSE-MIT](LICENSE-MIT)), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in Bonekit by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

Send only work that is yours to give. The example characters are not under the licence of the code: Oren, Kirana, Gupala, Jalak and Naga are under CC BY 4.0, and a change to them is shared under the same licence. Raka is an example only, all rights reserved. See [characters/LICENSE.md](characters/LICENSE.md).
