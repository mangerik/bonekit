# What Bonekit can do

**English** · [Bahasa Indonesia](id/features.md)

Everything written here works today. Characters are built by the program `bonekit`, written in Rust, and played in Godot. `tests/check.sh` checks how they behave and `tests/compare.sh` compares them with the prototype. What does not exist yet is in a [section of its own](#what-is-missing).

How to use each feature is in the [guide](guide.md). Where the project is going is in [PRD.md](PRD.md) and [plan.md](plan.md) (Indonesian).

## Making characters

- **One command.** `bonekit build` reads `drawing.svg` and `character.toml` and writes one character file (`.bonekit`), which Godot imports as a scene.
- **One program, nothing to install.** Ready to download for macOS (Apple silicon and Intel), Windows and Linux, with checksums. The Godot addon is a zip that unpacks into a project.
- **Start from a template.** `bonekit new name` makes the smallest character that already has every movement. Four complete characters are there to learn from.
- **Your own drawing program.** A character is a plain SVG. Every named group in it becomes a part of the body, in whatever layer it lies. Exports of Inkscape and Figma build without editing them by hand; the form that Affinity exports has only been tested with an imitation.
- **One data file.** Joints, stacking order, legs, face and movements are text, so git can store and compare them.
- **Builds by itself.** `bonekit watch` builds again whenever the drawing or the data is saved. An open Godot editor and the preview load the result by themselves.
- **Clear mistakes.** A failed build names the file, the line and the part, bone or clip that is wrong. The old file stays. `bonekit check` only looks and writes nothing.
- **Quick.** One character takes 8 to 57 ms on a Mac with M2 Pro ([pengukuran.md](pengukuran.md), Indonesian).
- **The same result everywhere.** The same source always gives the same file, byte for byte, on macOS, Linux and Windows. CI checks it on every change.
- **An open format.** [format.md](format.md) (Indonesian) describes the character file. Nothing in it is specific to Godot.

Supported SVG: `path` with every command, also when it crosses itself, circles, ellipses, rectangles with or without round corners, polygons, lines, `use`, groups, every `transform` including `matrix()`, fills, strokes, transparency, cutting with `clipPath`, and straight and round gradients with `gradientTransform`. Styles may be attributes, `style` or simple CSS.

## Pictures

- **Real vectors.** The drawing becomes polygon meshes, not bitmaps. A character stays sharp when the camera comes close.
- **Automatic outlines.** The outline of each part is made from its silhouette, with the width and colour you choose.
- **Sticker outlines.** An extra line can go around the whole body only, without thicker lines between the parts.
- **Joints without a line.** The outline of one part can slip under another, so the two look like one piece.
- **Three ways to follow bones.** A part can be stiff (head, hat), bend along a chain of bones (tail, pigtail) or bend at set heights (arm, leg).
- **Drawings used twice.** The far arm and leg use the drawing of the near ones, shifted and tinted.
- **Smooth when small.** Characters that are shown small are built with wider edges, so they do not look jagged.
- **Size can change while the game runs.** Speed and steps follow.
- **Light to draw.** Neighbouring parts are merged into one mesh.

## Built-in movements

A new character has all of these at once, from the built-in poses of its body type. You write only what you want to change.

| Movement | |
|---|---|
| Idle | Breathes and blinks |
| Walk and run | Blended by the real speed |
| Brake | Shows when it stops or turns at speed |
| Jump | Five stages: crouch, rise, top, fall and land |
| Attack | Versions for standing, running and in the air |
| Hurt | A recoil, with a push you can set |
| Defeated | Falls and stays down |
| Get up | Stands up again after a defeat |

- **Two body types:** two legs and four legs.
- **Feet that stay put.** Steps are computed from the distance really covered. Feet do not slide at any speed.
- **Speed from the steps.** Walking and running speed come from the length of the step in the clip, so picture and movement always match.
- **Jumps you can set.** Strength and gravity are set per character, to match the height and length of a jump in your game.
- **Your own clips.** A new movement, such as a wave or a nod, goes into the data file and is played with `play()`.
- **Three ways to write a movement:** fixed values, keys with easing, and waves for what repeats, such as breathing and swinging.

## States

States change when a condition is met, not when an animation ends. There are two layers.

### Basic movement

A state machine with five states. Each change happens as soon as its condition holds.

| From | To | Condition |
|---|---|---|
| Idle | Walk | It moves on the ground |
| Walk | Idle | It stopped and is not jumping |
| Idle, walk, land | Crouch | A jump is asked for |
| Crouch | Air | The feet leave the ground |
| Idle, walk, land | Air | Off the ground for more than 0.08 seconds, for example over an edge |
| Air | Land | It touches the ground |
| Land | Walk | It moves and the landing is over |
| Land | Idle | The landing clip ends |

Inside walk, the clips walk, run and brake are blended by speed. Inside air, rise, top and fall are blended by vertical speed. Only one change waits for an animation to end: from land to idle.

### Actions

Attack, hurt, defeat, getting up and your own clips are started by the script of the game and play on top of the basic movement. An action changes only the parts of the body it writes. Legs and hips keep stepping, so one attack clip is enough for standing, walking and running.

What cuts what short:

| Action | Cuts short |
|---|---|
| Defeat | Every other action |
| Hurt | Attacks and your own clips |
| Attack | Your own clips |
| Jump and run | Not an attack: the legs follow the jump, the body finishes the strike |

`state()` gives the current state: `idle`, `walk`, `run`, `crouch`, `air`, `land`, `attack`, `hurt`, `defeated`, `get_up` or the name of your own clip. A signal tells when an action ends.

## Fighting

- **Attacks choose by themselves.** `attack()` uses the version for standing, running or the air.
- **Automatic hit area.** The hit box is on only in the span written in the attack clip, and is mirrored when the character faces left.
- **One strike, one hit.** Each target is reported once per attack.
- **Fast attacks.** `attack(true)` cuts a running attack short and starts anew, for games that attack faster than the clip.
- **Weight.** `hit_stop()` freezes the pose for a moment when a strike lands.
- **Separate physics layers.** `hit_mask` sets what can be hit, so characters can hit each other without blocking each other.
- **Weapons.** Always in the hand, or only during an attack.
- **Hurt, defeat and getting up.** `hurt()`, `defeat()` and `revive()`, each with a signal when it is over.

## What swings, and faces

- **Chains.** Hair, tails, ribbons and cloth follow the body, with stiffness, damping and a limit you can set.
- **Eyes.** The iris glances, the pupil grows and shrinks, lids close, and blinks come by themselves.
- **Eyebrows and mouth.** From angry to surprised, from closed to wide open.
- **Faces that turn.** Pieces of the face move by different depths, so the head seems to turn.
- **Special looks.** Gritted teeth or squeezed eyes can show only in certain clips.

## Reduced motion

- **One switch.** `reduced_motion` on a character, or `VectorCharacter.reduced_motion_everywhere` for the whole game, also while it runs. For players who are sensitive to motion and for weak devices.
- **Only what is not needed goes.** Hanging parts and the standing body hold still, nothing squashes or bobs, and there is no dust. Speeds, jumps, attacks and every signal keep their timing.
- **Lighter too.** It saves a tenth to a quarter of the script and animation time of a character.

## Effects

- **Pictures in turn.** Slashes and waves show at a set second of a clip.
- **A burst on impact** right where a strike connects.
- **Dust** when landing, running and braking.
- **A shadow** on the ground, made by itself.

## Script interface

A game controls a character through one node. Without a script it can be tried at once with the arrow keys, Shift, space and X.

| Function | Use |
|---|---|
| `move(direction, run)` | Moves, at part of the speed if `direction` is between 0 and 1 |
| `jump()` | Jumps |
| `attack(again)` | Attacks |
| `hurt(push)` | Is hit |
| `defeat()` and `revive()` | Falls and gets up |
| `play(name)` | Plays your own clip |
| `hit_stop(seconds)` | Freezes the pose for a moment |
| `face_towards(direction)` and `facing()` | Sets and reads where it faces |
| `state()` and `can_act()` | Reads its state and whether it may act |

| Signal | When |
|---|---|
| `attack_started`, `attack_finished` | Start and end of an attack |
| `hit_started`, `hit_ended` | Start and end of the span that can hit |
| `hit(target)` | A strike hits something |
| `hurt_finished` | The recoil is over |
| `defeat_finished`, `revived` | It lies still, it stands again |
| `clip_finished(name)` | Your own clip ended |
| `landed` | It touches the ground |
| `footstep(leg)` | A foot comes down, for the sound of steps |

In the Inspector: size, walking and running speed, strength of the jump, gravity, reduced motion, layers that can be hit, and all values of the face.

## Tools

- **Preview.** `addons/bonekit/preview.tscn` plays characters in any project and loads them again when their files change. With `--show` it plays every movement by itself, ready to be recorded.
- **Automatic checks.** `tests/check.sh` builds every character and runs more than 170 checks. New characters are checked without registering them.
- **Smoothness.** Every character attacks at once while the time per frame is measured.
- **Game conditions.** A scene runs a character at the screen size, speed and jump of a real game.
- **CI.** Every change is checked on GitHub, on macOS, Linux and Windows.

## Measured speed

On a Mac with M2 Pro and the Compatibility renderer. All numbers and how they were measured are in [pengukuran.md](pengukuran.md) (Indonesian). There are no numbers from a phone yet.

| What | Result |
|---|---|
| Drawing one character (Raka) | About 2.2 ms per frame |
| The four example characters at once, on the Mac itself | 0 to 3 frames above 33 ms per run |
| The four example characters at once, in Chrome | 60 frames per second, no frame above 25 ms |

## What is missing

| Feature | |
|---|---|
| Stun, combos and parries | No state or action for them yet |
| Visual editor | Characters are still made from SVG and a data file |
| Other bodies | Only two and four legs |
| Turning without a mirror | Turning round still mirrors the drawing, so left and right details swap |
| Other engines than Godot | Not yet |
| Tests on a phone | Not yet. Desktop browsers have been measured |

The order of work is in [plan.md](plan.md) (Indonesian).
