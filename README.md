# Bonekit

**English** · [Bahasa Indonesia](README.id.md)

Vector characters that move, for **Godot 4**. You draw a character as SVG and mark its joints in one text file. One command turns them into one character file, which Godot treats as a scene that is ready to play: bones, animations, attacks and a script to control it.

![Kirana fights Gupala](docs/duel.webp)

## Features

| Feature | What it does |
|---|---|
| **Real vectors** | The drawing becomes polygon meshes with automatic outlines, sharp at any size |
| **Movements from the start** | Idle, walk, run, brake, jump, attack, hurt, fall and get up work at once, for bodies with two and with four legs |
| **Feet that stay put** | Steps follow the distance covered, so feet do not slide over the ground |
| **Fighting** | Attacks standing, running and in the air, with a hit area that switches itself on |
| **Things that swing** | Hair, tails and cloth follow the body by themselves |
| **Living faces** | Blinks, glances, eyebrows and a mouth |
| **Made for games** | Twelve functions and eleven signals to control a character from a script |
| **Your drawing program** | Reads SVG from Inkscape, Figma and others, without editing the file by hand |
| **See changes at once** | `bonekit watch` builds after every save, and Godot shows the new character by itself |
| **Clear mistakes** | Every mistake names the file, the line and the part. The last good result stays |

The whole list is in **[docs/features.md](docs/features.md)**.

## Quick start

You need **[Godot 4.7](https://godotengine.org/download)** or newer. The commands below call it `godot`. On a Mac without that command, use `/Applications/Godot.app/Contents/MacOS/Godot` instead.

### 1. Get the program

Download the file for your computer from the **[releases page](https://github.com/mangerik/bonekit/releases)**:

| Computer | File |
|---|---|
| Mac with Apple silicon | `bonekit-macos-arm64.tar.gz` |
| Mac with Intel | `bonekit-macos-intel.tar.gz` |
| Windows | `bonekit-windows-x64.zip` |
| Linux | `bonekit-linux-x64.tar.gz` |

Unpack it. It holds one program, `bonekit`, and needs nothing else. Put it in a folder of your `PATH`, or write its whole path where the commands below say `bonekit`.

```sh
tar -xzf bonekit-macos-arm64.tar.gz
./bonekit --version
```

With the [GitHub CLI](https://cli.github.com), downloading is one command: `gh release download v0.1.0-alpha.2 --repo mangerik/bonekit --pattern "bonekit-macos-arm64*"`.

If macOS refuses to open a program that you downloaded with a browser, allow it once: `xattr -d com.apple.quarantine bonekit`.

### 2. Build an example and play with it

The examples and the demo are in this repository:

```sh
git clone https://github.com/mangerik/bonekit.git
cd bonekit
bonekit build characters/kirana -o godot/characters
godot --headless --path godot --import    # once after cloning, and after building without an open editor
godot --path godot                        # plays the demo
```

Arrows walk, Shift runs, space jumps, X attacks, Tab switches to the other character. The other keys are on the screen.

### 3. Make your own character and see it in your game

This works in any Godot project. `mygame` stands for its folder, the one that holds `project.godot`. If you have no project yet, make an empty one in Godot's Project Manager.

1. Download `bonekit-godot-addon.zip` from the same [releases page](https://github.com/mangerik/bonekit/releases) and unpack it in `mygame`, so that `mygame/addons/bonekit/` exists. Open the project in Godot and switch on **Bonekit** in Project > Project Settings > Plugins. Without it, Godot passes over `.bonekit` files in silence.

   The same without the editor, which also makes a project out of an empty folder: write this into `mygame/project.godot`, or add the last two lines to the file that is there.

   ```ini
   config_version=5

   [editor_plugins]

   enabled=PackedStringArray("res://addons/bonekit/plugin.cfg")
   ```
2. Make a character and build it into the project:

   ```sh
   bonekit new hero
   bonekit build hero -o mygame/characters
   ```

   `hero/` now holds `drawing.svg` and `character.toml`, and `mygame/characters/hero.bonekit` is the result.
3. Look at it. Arrows, Shift, space and X move it:

   ```sh
   godot --headless --path mygame --import    # once after adding the addon; never ends if project.godot is missing
   godot --path mygame res://addons/bonekit/preview.tscn
   ```
4. Leave the preview open and let Bonekit build after every save. Change a colour in `hero/drawing.svg`, and the preview shows it about a second later:

   ```sh
   bonekit watch hero -o mygame/characters
   ```
5. To see every move without touching a key, or to record it:

   ```sh
   godot --path mygame res://addons/bonekit/preview.tscn -- --show
   godot --path mygame --write-movie moves.avi --fixed-fps 60 res://addons/bonekit/preview.tscn -- --show
   ```
6. Use the character in your scenes. `hero.bonekit` is a scene like any other: drag it above a floor that has a collision shape and press play. The arrow keys work until your own script takes over.

How to draw a character, where the joints go and how to make an attack is in the **[guide](docs/guide.md)**.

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

Videos: [Kirana and Oren](docs/media/karakter-demo-v2.mp4) · [Gupala and the duel](docs/media/uji-gupala.mp4) · [Raka in a game](docs/media/uji-lelembut.mp4)

## Documentation

| Document | Content |
|---|---|
| [docs/guide.md](docs/guide.md) | The guide: making characters and using them |
| [docs/features.md](docs/features.md) | Everything it can do, and what is missing |
| [docs/format.md](docs/format.md) | The character file, for programs that read it (Indonesian) |
| [docs/PRD.md](docs/PRD.md), [docs/plan.md](docs/plan.md) | Goals and stages of the project (Indonesian) |
| [docs/pengukuran.md](docs/pengukuran.md) | Measured speed and how to repeat it (Indonesian) |

## Working on Bonekit

| Folder | Content |
|---|---|
| `characters/` | Sources of the examples: `drawing.svg` and `character.toml`. `_template` is what `bonekit new` copies |
| `crates/` | The program in Rust: `core` (library, and the built-in movements of each body type) and `cli` |
| `godot/` | Godot project with the addon, the demo and the built characters |
| `tests/` | Automatic checks, reference data of the prototype ([docs/acuan.md](docs/acuan.md), Indonesian) and test drawings |
| `tools/to_toml.gd` | Turns the old `character.cfg` into `character.toml` |
| `docs/` | Documents, with pictures and videos in `docs/media/` |
| `experiments/` | One-time trials, not part of the tool |

Building the program needs [Rust](https://rustup.rs) 1.88 or newer:

```sh
cargo install --path crates/cli    # installs your own bonekit
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test
tests/check.sh                     # behaviour of every character in Godot, ends in ALL OK
tests/compare.sh                   # compares the characters with the prototype
```

The scripts look for Godot in `/opt/homebrew/bin/godot`; set `GODOT` if it is elsewhere. They need a Unix shell.

## Limits right now

- Not tested on a phone.
- Only bodies with two and with four legs.
- No stun, combos or parries.
- No visual editor: characters are made from SVG and a data file.

---

This project was called Rive Alt before. Bonekit is independent and not affiliated with Rive.
