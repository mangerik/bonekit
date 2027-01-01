![The sign of Bonekit, a white K whose upright is a bone on a black square, with the name beside it, and under both "Vector characters for Godot 4 and the web". In a sunny landscape with a volcano and palm trees the serpent Naga flicks its tongue, Oren the cat leaps, Raka swings his bell and Kirana strikes from the air at the stone giant Gupala, who raises his club while the white bird Jalak sits on his crown](docs/cover.webp)

# Bonekit

**English** · [Bahasa Indonesia](README.id.md)

Characters, mascots and UI that move, for the web and **Godot 4**. You draw one as SVG and mark its joints in one text file. One command turns them into one character file, which Godot treats as a scene that is ready to play: bones, animations, attacks and a script to control it.

Bonekit is free and open source: the program, the editor, the Godot addon and the player for web pages. It needs no account. Get it from the **[releases page](https://github.com/mangerik/bonekit/releases)**, or see it move on [bonekit.com](https://bonekit.com).

Follow [@bonekithq](https://x.com/bonekithq) on X, or write to [erik@bonekit.com](mailto:erik@bonekit.com).

![Kirana fights Gupala](docs/duel.webp)

## Features

| Feature | What it does |
|---|---|
| **Real vectors** | The drawing becomes polygon meshes with automatic outlines, sharp at any size |
| **Movements from the start** | Idle, walk, run, brake, jump, attack, hurt, fall and get up work at once, for bodies with two and with four legs, and in general poses for a skeleton you define yourself |
| **Feet that stay put** | Steps follow the distance covered, so feet do not slide over the ground |
| **Fighting** | Attacks standing, running and in the air, chains of attacks, a block and a stun, with a hit area that switches itself on |
| **Things that swing** | Hair, tails and cloth follow the body by themselves |
| **Living faces** | Blinks, glances, eyebrows and a mouth |
| **Made for games** | Sixteen functions and thirteen signals to control a character from a script |
| **Your drawing program** | Reads SVG from Inkscape, Figma and others, without editing the file by hand |
| **An editor** | A program of its own plays every movement without Godot. Draw on a blank canvas or in a character, and have your agent make the drawing move. Joints, poses, keys and timing are set by dragging, and the data file stays pleasant to write by hand |
| **Films to post** | *Film* in the editor saves a movement, or somebody using a button, as an MP4 film: upright, square or wide |
| **A gallery** | Take what others made and make it your own, or share yours. A person looks at every piece first. [How it works](docs/guide.md#the-gallery) |
| **A chat with your agent** | In the editor you say what should change, and the AI agent on your own computer does it. Every change is shown, and can be taken back |
| **Bonekit AI, if you want it** | The same chat for people without an agent of their own. It is paid and needs an account. [What it is](#bonekit-ai) |
| **See changes at once** | `bonekit watch` builds after every save, and Godot shows the new character by itself |
| **Pictures without Godot** | `bonekit look` paints every movement on one sheet, or one clip moment by moment, in less than half a second |
| **A movement from a film** | `bonekit look jump.mp4` cuts a film into moments with their seconds, so that an agent can imitate it |
| **Clear mistakes** | Every mistake names the file, the line and what would be right. Hints point at what looks like an oversight. The last good result stays |

The whole list is in **[docs/features.md](docs/features.md)**.

## Quick start

You need **[Godot 4.7](https://godotengine.org/download)** or newer. The commands below call it `godot`. On a Mac without that command, use `/Applications/Godot.app/Contents/MacOS/Godot` instead.

**To work in a window, take the editor.** It plays the characters without Godot, and builds them into your game. The project of your game needs the addon as well, see [step 3](#3-make-your-own-character-and-see-it-in-your-game).

| Computer | File on the [releases page](https://github.com/mangerik/bonekit/releases) |
|---|---|
| Mac with Apple silicon | `bonekit-editor-macos-arm64.dmg` |
| Mac with Intel, alpha | `bonekit-editor-macos-intel.dmg` |
| Windows, alpha | `bonekit-editor-windows-x64-setup.exe` |
| Ubuntu and Debian | `bonekit-editor-linux-x64.deb`. [How to install and remove it](docs/guide.md#the-editor-on-linux) |
| Other Linux | `bonekit-editor-linux-x64.tar.gz`. [How to install and remove it](docs/guide.md#the-editor-on-linux) |

**Windows and Macs with Intel are an alpha.** The files start on test machines. One person has opened the editor on a real computer with Windows 10; nobody has tried them on a real Mac with Intel yet. So expect rough edges and [tell us what breaks](https://github.com/mangerik/bonekit/issues). The Windows installer is not signed: Windows may say "Windows protected your PC"; choose *More info*, then *Run anyway*.

What the editor can do is in the [guide](docs/guide.md#the-editor). `SHA256SUMS` beside the files holds their checksums.

**For a web page,** take `bonekit-web-player.zip` as well, which the releases have from v0.1.0-alpha.8 on. It holds the player, ready to use, and an example page. [How to put a drawing into a page](docs/guide.md#putting-it-into-a-web-page).

**To work with commands,** follow these three steps. They start in the same folder, an empty one for example.

### 1. Get the program

Download the file for your computer and the Godot addon, `bonekit-godot-addon.zip`, from the **[releases page](https://github.com/mangerik/bonekit/releases)**:

| Computer | File |
|---|---|
| Mac with Apple silicon | `bonekit-macos-arm64.tar.gz` |
| Mac with Intel, alpha | `bonekit-macos-intel.tar.gz` |
| Windows, alpha | `bonekit-windows-x64.zip` |
| Linux | `bonekit-linux-x64.tar.gz` |

Or with the [GitHub CLI](https://cli.github.com), here for a Mac with Apple silicon:

```sh
gh release download v0.1.0-alpha.22 --repo mangerik/bonekit --pattern "bonekit-macos-arm64*" --pattern "*addon.zip"
```

The file holds one program, `bonekit`, which needs nothing else, and the licences of what is in it. Unpack it into a folder `bin` and let this terminal find it there:

```sh
mkdir bin
tar -xzf bonekit-macos-arm64.tar.gz -C bin
export PATH="$PWD/bin:$PATH"
bonekit --version
```

On Windows, in PowerShell: `Expand-Archive bonekit-windows-x64.zip bin`, then `$env:Path = "$PWD\bin;$env:Path"`. To have the program in every terminal, move it to a folder that is in your `PATH` for good.

The program for macOS is signed. If you downloaded it with a browser, macOS asks Apple about it at the first start, which needs the internet once.

### 2. Build an example and play with it

The examples and the demo are in this repository:

```sh
git clone https://github.com/mangerik/bonekit.git
cd bonekit
bonekit build characters/kirana -o godot/characters
godot --headless --path godot --import
godot --path godot
cd ..
```

Arrows walk, Shift runs, space jumps, X attacks, Tab takes the next character. The other keys are on the screen; closing the window ends the demo. The repository already holds the built examples, so your build changes nothing until you change the drawing.

### 3. Make your own character and see it in your game

This works in any Godot project. `mygame` stands for its folder, the one that holds `project.godot`.

1. Unpack the addon in the project, so that `mygame/addons/bonekit/` exists:

   ```sh
   mkdir -p mygame
   unzip bonekit-godot-addon.zip -d mygame
   ```
2. Switch the addon on, or Godot passes over `.bonekit` files in silence. In an existing project: open it in Godot, then Project > Project Settings > Plugins > **Bonekit**. For a new project, this makes an empty one with the addon switched on:

   ```sh
   cat > mygame/project.godot <<'END'
   config_version=5

   [editor_plugins]

   enabled=PackedStringArray("res://addons/bonekit/plugin.cfg")
   END
   ```
3. Make a character and build it into the project:

   ```sh
   bonekit new hero
   bonekit build hero -o mygame/characters
   ```

   `hero/` now holds `drawing.svg` and `character.toml`, and `mygame/characters/hero.bonekit` is the result. The short `AGENTS.md` beside them is for [AI agents](#with-an-ai-agent).
4. Look at it. Arrows, Shift, space and X move it:

   ```sh
   godot --headless --path mygame --import
   godot --path mygame res://addons/bonekit/preview.tscn
   ```

   Run the import after adding the addon, and after a build if you start the game itself without an open editor. The preview reads the newest file without it. The import never ends when `project.godot` is missing.
5. Let Bonekit build after every save. Start this, open the preview in a second terminal, and change a colour in `hero/drawing.svg`: the preview shows it about a second later. Ctrl+C stops it.

   ```sh
   bonekit watch hero -o mygame/characters
   ```
6. See every move without touching a key, or record it as a video:

   ```sh
   godot --path mygame res://addons/bonekit/preview.tscn -- --show
   godot --path mygame --write-movie "$PWD/moves.avi" --fixed-fps 60 res://addons/bonekit/preview.tscn -- --show
   ```

   For one sheet of pictures you need no Godot: `bonekit look hero -o hero.png`.
7. Use the character in your scenes. `hero.bonekit` is a scene like any other: drag it above a floor that has a collision shape and press play. The arrow keys work until your own script takes over.

How to draw a character, where the joints go and how to make an attack is in the **[guide](docs/guide.md)**.

## With an AI agent

An agent can draw a character and give it its movements. Everything it has to know is in the program, so it needs no copy of this repository: the way of working, the rules of both files, and pictures of what it made. Tell it once:

> Make a game character with the program `bonekit`: a fox with a scarf. Run `bonekit guide` first and follow it.

| The agent runs | and gets |
|---|---|
| `bonekit guide` | How a good character is made, step by step. `bonekit guide drawing` and six more topics have the details |
| `bonekit check hero` | Every mistake with its file, its line and what would be right, and hints about oversights. With `--json` as one object |
| `bonekit move hero wave` | A ready-made movement, fitted to the character |
| `bonekit recolor hero red --clip angry` | Another colour in one clip, and in no other |
| `bonekit look hero -o hero.png` | Every movement as a picture, and the same in words |
| `bonekit look hero --clip walk,run -o moves.png` | Up to four movements moment by moment on one sheet, and what `check` still hints at |
| `bonekit look jump.mp4 -o film.png` | Moments of your film with their seconds, to imitate a movement |

Agents that speak the Model Context Protocol (MCP) can also be connected, so that they find all of this by themselves and see the pictures at once. In the folder of your project, with [the program](#1-get-the-program) in your `PATH`:

| Program | What to do |
|---|---|
| Claude Code | `claude mcp add bonekit -- bonekit mcp` |
| opencode | `opencode mcp add bonekit -- bonekit mcp` |

Then say what you want: *Make a new character, a fox with a scarf.* The agent gets eight tools, `guide`, `new`, `check`, `look`, `move`, `recolor`, `text` and `build`. They work in this folder only, use no network and start no other program. `bonekit mcp --help` has the form that many other programs use.

[The editor](docs/guide.md#talking-with-your-agent) has a chat that does all of this by itself with the agent on your computer.

Without MCP it works with every agent that can run a command. In a folder made by `bonekit new` the agent finds the way to the guide by itself, because most agents read the `AGENTS.md` in it. The better an agent sees and draws, the better the character; one that cannot see pictures needs you to look at the result. The same text is in [skills/bonekit](skills/bonekit/SKILL.md), in the form that agents know as a skill.

## Bonekit AI

**You do not need it.** Bonekit AI is for people who have no AI agent of their own and want one that is ready in the chat of the editor. It is paid, with credits, and needs an account. If you already pay for an agent such as Claude Code or Codex, use that: the chat works with it in the same way, and no account with us is involved.

- **What is free stays free.** No feature of Bonekit moves behind a payment.
- **Where your words go.** With Bonekit AI, your words, your pictures, moments cut from your films and the files of the character pass through our server to the company that runs the AI model. We do not store them. What we do store is in the [privacy text](https://bonekit.com/bonekit-ai/privacy/).
- **What is open.** `bonekit-ai`, the program on your computer that speaks with our server, is in this repository under [crates/ai](crates/ai), and [its protocol](docs/ai-protocol.md) is written down. The server itself is not open.

What it costs is on [bonekit.com/pricing](https://bonekit.com/pricing/), and how it works in the [guide](docs/guide.md#bonekit-ai).

## Control it from a script

A script on the parent node, with the character as a child called `Hero`:

```gdscript
extends Node2D

@onready var hero: VectorCharacter = $Hero


func _ready() -> void:
	hero.hit.connect(func(_target: Node2D) -> void: hero.hit_stop())


func _physics_process(_dt: float) -> void:
	hero.move(Input.get_axis("ui_left", "ui_right"), Input.is_key_pressed(KEY_SHIFT))
	if Input.is_action_just_pressed("ui_accept"):
		hero.jump()
	if Input.is_key_pressed(KEY_X):
		hero.attack()
```

All functions and signals, and an example of a player against an enemy, are in the [guide](docs/guide.md#controlling-it-from-a-script).

## Example characters

| Oren | Kirana | Gupala | Raka |
|:---:|:---:|:---:|:---:|
| ![Oren runs](docs/media/v2-oren-lari.png) | ![Kirana attacks](docs/media/v2-kirana-serang.png) | ![Gupala attacks](docs/media/uji-gupala-serang.png) | ![Raka attacks on the run](docs/media/uji-lelembut-keris.png) |
| A cat, four legs | An adventurer, two legs | A temple guard, two legs and a big body | A fighter from the game Lelembut, two legs |

Two more stand on skeletons of their own:

| Jalak | Naga |
|:---:|:---:|
| ![Jalak flies up](docs/media/jalak.webp) | ![Naga breathes fire](docs/media/naga.webp) |
| A Bali starling, two short legs and wings | A serpent with a crown, no legs at all |

## Documentation

| Document | Content |
|---|---|
| [docs/guide.md](docs/guide.md) | The guide: making characters and using them |
| [docs/features.md](docs/features.md) | Everything it can do, and what is missing |
| [docs/format.md](docs/format.md) | The character file, for programs that read it (Indonesian) |
| [docs/runtime-spec.md](docs/runtime-spec.md) | What a character does in a game, for runtimes of other engines, with test data |

## Working on Bonekit

| Folder | Content |
|---|---|
| `characters/` | Sources of the examples: `drawing.svg` and `character.toml`. `_template` is what `bonekit new` copies, and `_mascot`, `_switch` and `_loader` what it copies with `--mascot`, `--switch` and `--loader` |
| `components/` | [Finished switches, sliders, loaders, icons and buttons](components/README.md) for web pages, which `bonekit new --from` copies |
| `crates/` | The program in Rust: `core` (library, and the built-in movements of each body type), `cli`, and `play`, the runtime without an engine: it does in a game what the addon does in Godot. `web` is the player for web pages; `tools/build-player.sh` builds it, and `tools/pack-player.sh` packs it as the releases have it |
| `crates/godot/` | `play` as a library for Godot, for games that want to save time. `tools/build-core.sh` builds it, [the guide](docs/guide.md#the-rust-core-for-many-characters-or-slow-devices) says when it is worth it. A Cargo workspace of its own |
| `crates/hints/` | What `bonekit check` points at beside mistakes. The editor says the same |
| `crates/moves/` | The ready-made movements, and how they are fitted to a body |
| `crates/words/` | The fonts for words in a drawing, and which form their letters have. The editor uses the same |
| `crates/ai/` | `bonekit-ai`, which signs in to Bonekit AI and starts its agent. The editor starts it, and only for people who choose Bonekit AI. A Cargo workspace of its own |
| `editor/` | The editor, also in Rust. A Cargo workspace of its own |
| `godot/` | Godot project with the addon, the demo and the built characters |
| `tests/` | Automatic checks, reference data of the prototype and the limits for it ([tests/README.md](tests/README.md)), and test drawings |
| `site/` | The demo page. `tools/build-page.sh` adds the player for web pages and the characters and writes the page to `target/page/`, without Godot. `site/godot/` is its version in Godot, to which the page links; `tools/build-godot-page.sh` builds it into `target/page/godot/`. `tools/page-media.sh` records the poster of that version and the films of Jalak and Naga again. `node tools/cover.mjs` makes the picture at the top of this page again from the built page |
| `skills/bonekit/` | What `bonekit guide` prints, and the picture of `bonekit look examples`. Both are built into the program |
| `tools/to_toml.gd` | Turns the old `character.cfg` into `character.toml` |
| `docs/` | Documents, with pictures in `docs/media/` |

Building the program needs [Rust](https://rustup.rs) 1.89 or newer:

```sh
cargo install --path crates/cli    # installs your own bonekit
cargo install --path editor        # installs your own bonekit-editor, needs Rust 1.95. Its chat uses the bonekit above
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test
tests/check.sh                     # behaviour of every character in Godot, ends in ALL OK
tests/compare.sh                   # compares the characters with the prototype
tests/pictures.sh                  # compares what bonekit look and the editor paint with what Godot paints
```

The scripts look for Godot in `/opt/homebrew/bin/godot`; set `GODOT` if it is elsewhere. They need a Unix shell.

How to send a change is in [CONTRIBUTING.md](CONTRIBUTING.md). Report a security weakness in private, see [SECURITY.md](SECURITY.md).

## Limits right now

- Tested on one fast Android phone only. Slower phones and iPhones have not been tried.
- New bones and parts, waves and effects are written in the data file, not in the editor.

## Licence

The code of Bonekit is under either of

- the Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)), or
- the MIT licence ([LICENSE-MIT](LICENSE-MIT)),

at your option. This covers the programs, among them the editor and `bonekit-ai`, the Godot addon and the starting characters in `characters/_template`, `characters/_mascot`, `characters/_switch` and `characters/_loader`, and the finished components in `components/`, which `bonekit new` copies.

The example characters are drawings, not code, and the licence above does not cover them:

- **Oren, Kirana, Gupala, Jalak and Naga** are free to use under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Credit them as "Bonekit example characters by mangerik".
- **Raka** is an example only, all rights reserved, because he is the player character of the game Lelembut. You may build and study him inside this repository, but not use him in your own work or pass him on.

[characters/LICENSE.md](characters/LICENSE.md) says which files each rule covers. Characters you make yourself are yours.

**The name and the logo** are not part of these licences. You may say that something is made with Bonekit without asking. Ask first before you use them on a changed version, on a hosted or paid service, or in the name of a product. [TRADEMARK.md](TRADEMARK.md) has the whole rule.

The programs contain libraries of other people. [NOTICES.txt](NOTICES.txt) holds their licences and lies in every download with a program. The player for web pages has [its own](crates/web/NOTICES.txt).

The letters of the editor are [Inter](https://rsms.me/inter/), cut down to what it needs, and those of the demo page [IBM Plex Sans](https://github.com/IBM/plex), both under the SIL Open Font License, see [editor/fonts/OFL.txt](editor/fonts/OFL.txt) and [site/fonts/OFL.txt](site/fonts/OFL.txt). The icons of both are from [Lucide](https://lucide.dev) under the ISC licence, see [editor/fonts/LUCIDE.txt](editor/fonts/LUCIDE.txt). The marks of the agents in the editor are from [Lobe Icons](https://github.com/lobehub/lobe-icons) under the MIT licence, see [editor/fonts/LOBE-ICONS.txt](editor/fonts/LOBE-ICONS.txt). They stay trademarks of their owners.

Films are read by [rust_h264](https://github.com/roticv/rust_h264) and [rust_h265](https://github.com/roticv/rust_h265), which are inside `bonekit`. Both are under the MIT licence or the Apache License 2.0, at your option, like Bonekit itself.

**H.264 and H.265 are patented in some countries**, whatever the licence of the code says. A free licence for a program gives no right to a patent of somebody else. We do not know whether a small free program like this one owes anything, or whether somebody who builds it into a product of their own does. This is no legal advice. If you build Bonekit into a product, ask somebody who knows this field.

---

Bonekit is independent and not affiliated with Rive.
