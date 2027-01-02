# What Bonekit can do

**English** · [Bahasa Indonesia](id/features.md)

Everything written here works today. Characters are built by the program `bonekit`, written in Rust, and played in Godot. `tests/check.sh` checks how they behave and `tests/compare.sh` compares them with the prototype. What does not exist yet is in a [section of its own](#what-is-missing).

How to use each feature is in the [guide](guide.md).

## Making characters

- **One command.** `bonekit build` reads `drawing.svg` and `character.toml` and writes one character file (`.bonekit`), which Godot imports as a scene.
- **One program, nothing to install.** Ready to download for macOS, Windows and Linux, with checksums. The files for Windows and for Macs with Intel are an alpha: they start on test machines. One person has opened the editor on a real computer with Windows 10; nobody has tried them on a real Mac with Intel yet. The Godot addon is a zip that unpacks into a project.
- **Start from a template.** `bonekit new name` makes the smallest character that already has every movement. Six complete characters are there to learn from.
- **Or a mascot.** `bonekit new name --mascot` makes a character that only stands and plays clips by name: it idles, and has the clips that suit it. It is for a web page, an app, a menu or a brand, and is asked for nothing that only a game needs. It plays in the web player and in Godot, where it stands wherever it is put. The editor shows only what it has, and an agent is told that it is one. [How it differs](guide.md#a-mascot).
- **A mascot after a picture.** `bonekit new name --mascot --picture queen.png` traces a PNG with flat colours into shapes, so the mascot begins as the picture itself. An agent then cuts it into parts, and `bonekit look --picture` shows both side by side and says in how many of 100 places they look the same. The editor does it when a picture goes along with a new mascot. Photos and painted pictures are not traced. [How it goes](guide.md#after-a-picture).
- **Your own drawing program.** A character is a plain SVG. Every named group in it becomes a part of the body, in whatever layer it lies. Exports of Inkscape and Figma build without editing them by hand; the form that Affinity exports has only been tested with an imitation.
- **One data file.** Joints, stacking order, legs, face and movements are text, so git can store and compare them.
- **Builds by itself.** `bonekit watch` builds again whenever the drawing or the data is saved. An open Godot editor and the preview load the result by themselves.
- **Pictures without Godot.** `bonekit look` paints every clip on one sheet, up to four clips moment by moment, or one moment large with its joints named, and says the same in words, with the hints of `bonekit check`. No window and no graphics card are needed. [How to use it](guide.md#looking-at-it).
- **A movement from a film.** `bonekit look` also cuts an `.mp4` or `.mov` film into moments with their seconds, on one sheet, so that an agent or a person can imitate it. It reads H.264 and H.265 by itself, without another program, and the film stays on your computer. It is imitation by eye, not an exact copy. [How to use it](guide.md#a-movement-from-a-film).
- **Made for AI agents too.** `bonekit guide` gives an agent the way of working, the style of the examples and the rules of both files, out of the program itself. `bonekit new` leaves a pointer to it in the new folder. Any agent that can run a command can use it. [How it works](guide.md#with-an-ai-agent).
- **Words that can be changed.** `bonekit text` writes words into a drawing in one of eight fonts. They are shapes, so every page and game shows them without the font, and they can still be written again: another text, size or font, with their place, their colour and their movement kept. [How it works](guide.md#words-in-a-drawing).
- **Connects to agents.** `bonekit mcp` is a server for the Model Context Protocol with eight tools. It works in one project folder, without network. The official clients for the protocol of today and the one before it are tested with it.
- **Clear mistakes.** A failed build names the file, the line and the part, bone or clip that is wrong. It says what would be right: the name that is near, or a line to copy. The old file stays. `bonekit check` only looks and writes nothing.
- **Hints.** `bonekit check` also points at what can be built and still looks like an oversight: a limb deep in the ground, a part that comes off the body during a clip, a clip in which nothing moves, a part across its bones, large flat shapes, or paths of an example. [The list](guide.md#mistakes-and-hints).
- **For programs too.** `--json` gives mistakes and hints of `check` and `build` as one object. Every hint has a code, its clip and its parts, and the object counts the shapes and colours of the drawing and of each part.
- **Quick.** One character takes 8 to 57 ms on a Mac with M2 Pro.
- **The same result everywhere.** The same source always gives the same file, byte for byte, on macOS, Linux and Windows. Tests hold every system to the same files.
- **An open format.** [format.md](format.md) (Indonesian) describes the character file. Nothing in it is specific to Godot.
- **Open behaviour.** [runtime-spec.md](runtime-spec.md) describes what a character does in a game: how clips blend, what cuts what, how feet step, every signal. Test data for all six examples comes with it, in plain text, for a runtime in any language.
- **A runtime without an engine.** `crates/play`, in Rust, takes orders and the answers of a world, and gives back what to draw and what happened. It passes all the test data.
- **Characters in web pages.** A player of 160 KB plays a character on a canvas, without Godot: the same orders, the same signals, the same pictures, the face and the dust included. It follows the setting for reduced motion and rests out of view. From v0.1.0-alpha.8 on it is ready to download, `bonekit-web-player.zip`, with an example page; nobody needs Rust for it. [How to use it](guide.md#putting-it-into-a-web-page).
- **Finished ones to take.** New, and may still change: nineteen drawn things, flat and without outlines: switches, a checkbox, a slider that is a long dog, progress, loaders, icons and a button. At rest they are ordinary; touched, they are somebody for about a second. `bonekit new light --from switch` makes a folder of your own and prints the line of HTML. Inside is a real checkbox, slider, progress bar or button, so keyboard, forms and screen readers go on working. Every colour stands once at the top of the drawing, for you or an agent to change. Each has at most 50 KB, 15 KB with gzip. [How to take one](guide.md#finished-ones-to-take).
- **Or a drawn thing for a page.** New, and may still change: `bonekit new name --switch` or `--loader` begins a switch or a loader in a file of about 28 KB, 8 KB with gzip. It is still until something happens, and while it is still the player asks for no frame. It has a box that fits the page and no bones to write. A plain button is better made with CSS. [How to make one](guide.md#a-drawn-switch-a-loader-an-icon).
- **In a button, with one line of HTML.** New, and may still change: `<bonekit-view src="send.bonekit">` inside an ordinary button or link plays a clip on hover, press, focus and click, for mouse, finger and keyboard. The button stays one of the page, also when the file is missing. Any number on a page share one WebGL context. [How to use it](guide.md#in-a-button-or-a-link).
- **States that last.** New, and may still change: `[state.hover]` holds for as long as the mouse is there, `[state.on]` makes a switch one file that is on or off, and a mascot is "listening" or "busy" for as long as the page says so. Several can be true at once, each fades in and out, and one that holds still costs nothing. In a button of a page six of them follow the button by themselves; every other name is switched by the page or by a script in Godot. [How to use them](guide.md#states-that-last).
- **Reactions in the file.** New, and may still change: `[on]` names the clip that answers a click, a double click, a long press and coming into view, or several that take turns. The page needs no script for it. It hears when a clip is over, when one was cut short, and when it passes a mark, such as the moment for a sound; Godot gets the same as signals. [How to use them](guide.md#reactions-in-the-file).
- **Follows the pointer.** New, and may still change: with the one line `[follow]` the eyes of a mascot go after the mouse or the finger, then its head, then its body, and after a while without movement it looks ahead again. A drawn thing leans with the parts that you name. How far and how quickly stands in the file, and clips and states go on over it. A page or a game may choose the point itself, in Godot for every character with eyes. [How to use it](guide.md#follow-the-pointer).
- **Follows a number.** New, and may still change: `[value.name]` moves a drawing through a clip with a number from 0 to 1. A real slider or progress bar gives it, so the keyboard and a screen reader go on working, or the scrolling of the page, or a script. It is right under the finger, and a number that jumps is eased. [How to use it](guide.md#follow-a-number).

Supported SVG: `path` with every command, also when it crosses itself, circles, ellipses, rectangles with or without round corners, polygons, lines, `use`, groups, every `transform` including `matrix()`, fills, strokes, also behind the fill, dashes, transparency, cutting with `clipPath`, and straight and round gradients with `gradientTransform`. Styles may be attributes, `style` or simple CSS.

## Pictures

- **Real vectors.** The drawing becomes polygon meshes, not bitmaps. A character stays sharp when the camera comes close.
- **Automatic outlines.** The outline of each part is made from its silhouette, with the width and colour you choose.
- **Sticker outlines.** An extra line can go around the whole body only, without thicker lines between the parts.
- **Joints without a line.** The outline of one part can slip under another, so the two look like one piece.
- **Three ways to follow bones.** A part can be stiff (head, hat), bend along a chain of bones (tail, pigtail) or bend at set heights (arm, leg).
- **Drawings used twice.** The far arm and leg use the drawing of the near ones, shifted and tinted.
- **Smooth when small.** Characters that are shown small are built with wider edges, so they do not look jagged.
- **Left stays left.** Turning round mirrors the drawing, but you can name what keeps its side: a scar, a letter, or the hand that holds the weapon, with the arm that strikes.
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
| Block | A guard that is held |
| Stun | Reels for as long as you say |
| Hurt | A recoil, with a push you can set |
| Defeated | Falls and stays down |
| Get up | Stands up again after a defeat |

- **Two body types:** two legs and four legs.
- **Or your own skeleton.** Any bones, with any names and any number of legs, also none. Only `root` and a trunk are required. The whole body breathes, walks, jumps, strikes, falls and gets up by general poses, and you write what only your creature has, such as wings. Examples: a bird and a serpent.
- **Feet that stay put.** Steps are computed from the distance really covered. Feet do not slide at any speed.
- **Speed from the steps.** Walking and running speed come from the length of the step in the clip, so picture and movement always match.
- **Jumps you can set.** Strength and gravity are set per character, to match the height and length of a jump in your game.
- **Your own clips.** A new movement, such as a wave or a nod, goes into the data file and is played with `play()`.
- **Ready-made movements.** `bonekit move` writes a wave, a nod, a shake of the head, a pointing arm, a cheer, thinking, sad, asleep, surprised, angry, laughing, a sneeze, dizzy, a pop, a wobble or a shake into the data file, fitted to the joints of your character. The mouths and eyes that a feeling needs are drawn for its own face. One without arms waves with a wing, a paw or its head, and what a body cannot make is not offered. Each is an ordinary clip from then on. [How it works](guide.md#ready-made-movements).
- **Another colour in one clip.** `bonekit recolor` lets a character get red when it is angry, and back. Every other clip stays as it is. Its shades go with it, outlines, eyes and cheeks stay. [How it works](guide.md#another-colour-in-one-clip).
- **Three ways to write a movement:** fixed values, keys with easing, and waves for what repeats, such as breathing and swinging.
- **Parts can fade.** New, and may still change: `"star.opacity" = [[0.0, 1], [0.2, 0]]` lets a part, a bone with everything on it, an eye or the whole character come and go slowly, in clips, in states and along a number. It fades as one picture, so the skull does not show through the face, and it looks the same in the editor, on a page and in Godot. A file that uses it needs a player and an addon of the same version or newer. [How to write it](guide.md#clips).

## States

States change when a condition is met, not when an animation ends. There are two layers.

### Basic movement

A state machine with five states. Each change happens as soon as its condition holds and the blend of the change before is over, which takes at most 0.3 seconds.

| From | To | Condition |
|---|---|---|
| Idle | Walk | It moves on the ground |
| Walk | Idle | On the ground it stopped and is not jumping, or it cannot act: stunned, hurt or defeated |
| Idle, walk, land | Crouch | A jump is asked for |
| Crouch | Air | The feet leave the ground |
| Crouch | Walk, idle | A hit, a stun or a defeat called the jump off |
| Idle, walk, land | Air | Off the ground for more than 0.08 seconds, for example over an edge |
| Air | Land | It touches the ground |
| Land | Walk | It moves and the landing is over |
| Land | Idle | The landing clip ends |

Inside walk, the clips walk, run and brake are blended by speed. Inside air, rise, top and fall are blended by vertical speed. Only one change waits for an animation to end: from land to idle.

### Actions

Attack, block, stun, hurt, defeat, getting up and your own clips are started by the script of the game and play on top of the basic movement. An action changes only the parts of the body it writes. Legs and hips keep stepping, so one attack clip is enough for standing, walking and running.

What cuts what short is one ladder. Whatever stands higher cuts short what stands below it, never the other way round:

| Action | Cuts short | Lasts |
|---|---|---|
| Defeat | Everything below | Until `revive()`, which gets it up again |
| Hurt | Stun, attack, block, your own clips | As long as its clip |
| Stun | Attack, block, your own clips | As many seconds as the game says |
| Attack | Block, your own clips | As long as its clip, or until the next strike of the chain |
| Block | Your own clips | As long as it is held |
| Your own clips | Nothing | As long as the clip |

Stun and block are conditions, not single moves: when a hit or an attack has passed and they still hold, they show again. Jumping and running stand outside the ladder and cut nothing: the legs follow the jump, the body finishes the strike.

`state()` gives the current state: `idle`, `walk`, `run`, `crouch`, `air`, `land`, `attack`, `block`, `stun`, `hurt`, `defeated`, `get_up` or the name of your own clip. A signal tells when an action ends.

## Fighting

- **Attacks choose by themselves.** `attack()` uses the version for standing, running or the air.
- **Chains of attacks.** Strikes that follow each other when `attack()` is called again at the right moment. You add them by writing `[attack2]`, `[attack3]` and so on, and each clip says when the next press counts.
- **Block.** `block()` raises the guard for as long as it is held, also while walking. A hit from the front then does not hurt: it only pushes a little and sends the signal `blocked`.
- **Stun.** `stun(seconds)` makes a character reel and unable to act for that long.
- **Automatic hit area.** The hit box is on only in the span written in the attack clip, and is mirrored when the character faces left.
- **One strike, one hit.** Each target is reported once per attack: a body or an area of any kind, also one that never moves, such as a crate.
- **Fast attacks.** `attack(true)` cuts a running attack short and starts anew, for games that attack faster than the clip.
- **Weight.** `hit_stop()` freezes the pose for a moment when a strike lands.
- **Separate physics layers.** `hit_mask` sets what can be hit, so characters can hit each other without blocking each other, and a floor in a layer of its own is not hit.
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
| `attack(again)` | Attacks, or goes on with the chain |
| `strike()` | Reads which strike of the chain is running |
| `block(on)` | Raises and lowers the guard |
| `stun(seconds)` | Stuns |
| `hurt(push)` | Is hit. `false` if it did not hurt, because it was blocked |
| `defeat()` and `revive()` | Falls and gets up |
| `play(name)` | Plays your own clip |
| `react(event)` | Plays what the file of a mascot or a drawn thing answers to `click`, `double_click`, `hold` or `seen` |
| `look_to(point)` and `look_ahead()` | Its eyes and head go after a point of the world, and look ahead again |
| `set_value(name, number)` and `get_value(name)` | Gives a value of a mascot or a drawn thing its number from 0 to 1, and reads it |
| `hit_stop(seconds)` | Freezes the pose for a moment |
| `face_towards(direction)` and `facing()` | Sets and reads where it faces |
| `state()` and `can_act()` | Reads its state and whether it may act |
| `own_clips()` | Lists your own clips |

| Signal | When |
|---|---|
| `attack_started`, `attack_finished` | Start and end of an attack |
| `hit_started`, `hit_ended` | Start and end of the span that can hit |
| `hit(target)` | A strike hits a body or an area |
| `hurt_finished` | The recoil is over |
| `blocked` | A hit met the block |
| `stun_finished` | The stun is over |
| `defeat_finished`, `revived` | It lies still, it stands again |
| `clip_finished(name)` | Your own clip ended |
| `clip_completed(name)`, `clip_cut(name)` | Your own clip played to its end, or was cut short |
| `clip_mark(mark, clip)` | Your own clip passed a mark |
| `landed` | It touches the ground |
| `footstep(leg)` | A foot comes down, for the sound of steps |

In the Inspector: size, walking and running speed, strength of the jump, gravity, reduced motion, layers that can be hit, and all values of the face.

## Tools

- **Editor.** A program of its own for macOS, Windows and Linux that plays every clip of a character without Godot: slow motion, single frames, zoom, bones, facing left, and the keys of each clip. It loads again when a file changes and shows mistakes with their line. Checks on every change hold its picture equal to what Godot draws.
- **The editor on Linux.** It runs on X11 and on Wayland. Ubuntu and Debian: the .deb. Install it with `sudo apt install ./bonekit-editor-linux-x64.deb`, then open Bonekit Editor from the application menu. Other Linux: the .tar.gz. Unpack it and start install.sh, without sudo. [What it needs](guide.md#the-editor-on-linux).
- **A welcome.** The first start of the editor is greeted by five example characters, alive: they run in, jump, sing and breathe fire, look at the pointer, and answer when they are pressed. In five short steps you set what suits you, connect your agent, and open an example or begin your own. Agents on your computer come first; the others wait behind one line. A small window has an arrangement of its own. The welcome can be skipped at every step and [seen again](guide.md#the-welcome).
- **A blank canvas.** One click on the start screen, and you draw: with a pen, a pencil, rectangles, ellipses, lines and polygons. Words are typed on the canvas in one of eight fonts, and a double click writes them again. Every shape can be changed at its points, also one from Inkscape, Figma or Affinity, and is moved, sized and turned by hand or by number, with layers, fill and stroke, gradients, round corners, each by itself if you like, opacity, line ends, dashes, and undo. Several are brought into one line and get even gaps with one press, or become one shape: joined, cut out of each other, or what they share. The same mode is there for every character, mascot and component. The result is a normal `drawing.svg`, in which only the shapes you touch change. An SVG or a flat PNG can be opened as a copy. [How it works](guide.md#drawing-in-the-editor).
- **Ask for one part, and go on drawing.** Choose the tail, write *fluffier*, and your own agent draws only that while you work on everything else. The answer stands at the part, before and after, to keep or to take back, and nothing that you drew meanwhile is lost. [How it works](guide.md#drawing-in-the-editor).
- **Make a drawing move.** Press *Make it move* below what you drew, and say how: *make it walk*, *let it wave*. Your own agent finds out what it is, a game character, a mascot or a UI component, and makes it move on the canvas in about two minutes. At rest it looks as you drew it; if more than a hundredth of it does not, the editor says so and shows where. *Take back* gives you the drawing alone again. [How it works](guide.md#drawing-in-the-editor).
- **UI components in the editor.** All nineteen are on the start screen and live under the pointer. A click makes one yours, and *Make your own* has your agent draw one from your words. On the stage you hover, press, switch and pull it with the mouse, on light and dark, and choose its colours there, with undo. *Put it in a web page* writes a folder that works, with the player in it, and opens it in the browser. [How it goes](guide.md#ui-components-in-the-editor).
- **All characters at a glance.** The editor begins with the characters in a folder, each on a small stage whose colour sets it off, with what they are and how many bones and moves they have. They walk while the pointer is on them. New ones appear by themselves.
- **One accent.** In the editor the button that matters most, what is on and what you have in hand are orange, and nothing else is. Words and thin lines have a lighter step of it, so that they can be read on the dark ground.
- **Report a problem.** The editor shows exactly what goes along, you can change it, and it opens the form on GitHub or an e-mail for you. It sends nothing itself. After a crash the next start offers a report once, and a window that cannot be opened [says why](guide.md#reporting-a-problem).
- **A tab for each character.** Several characters are open in one window, each with its own selection, moment, history and conversation. An agent goes on behind another tab, and its tab shows when it works, asks something or is done. What is not saved has a dot, and closing asks first. With many tabs the row scrolls, and its end shows when one out of sight needs you. The next start opens the same tabs. [How they work](guide.md#several-characters-at-once).
- **Settings.** One place to connect the agents on your computer, check whether they answer, and disconnect them, and for the size of the window's contents, motion, the stage, chosen by its picture, folders, builds and all keys. Every page uses the width of the window. [What is there](guide.md#settings).
- **Updates itself.** When there is a newer version, a small button says so. One click downloads it while you go on drawing, and a dachshund grows as the download does. *Install now* keeps your work, also what is not saved, and opens the same characters again. Only what Bonekit has signed is accepted. It asks bonekit.com once a day for one small file, sends nothing about you, and can be switched off. After the update, *What's new* says once what the new version brought and what you have to do. [What is asked, and how each system does it](guide.md#new-versions).
- **Joints by hand.** In the editor the joints, feet, tips and bending heights are dragged over the drawing, and the limb swings meanwhile, so a wrong joint is seen at once. Saving changes only these numbers in `character.toml`, with undo, and can build into the game.
- **Poses by hand.** Pick a clip and a second, turn bones, put feet down, move the body and set the face. It becomes keys in `character.toml`; waves keep swinging, and a built-in movement turns into a line of the file.
- **A movement with one press.** *Add a movement* shows your own character on a wall, playing every ready-made movement that it can make. One press gives it one, also a plain drawing that nothing was said about yet. If its arms are not known, you press them once on the drawing, and its face as well. [How it works](guide.md#adding-a-movement).
- **Timing by hand.** The movement of a clip lies below the character in rows. Keys are moved, copied and removed there, the way to a key is chosen from four shapes or bent, and the length of a clip and the time in which it hits are dragged. New clips start with a name and one pose. The values can also be seen and pulled as curves.
- **Everything has its number.** A tree of all bones, rulers in the units of the drawing, the box an attack hits and the box that touches walls on the stage, and the turn, time and place of what is in hand, to type or to drag.
- **Films to post.** *Film* at the top right of the editor saves a movement as an MP4 film, upright, square or wide, with 60 or 30 pictures a second, a background of your choice, and an end that goes over into the beginning. Several movements flow into one film. If you like, the figure fades in at the beginning and out at the end, also out of focus. Of a drawn switch, a button or a mascot it films how somebody uses it, with a pointer. The film is made on your computer by the encoder of macOS or Windows; Linux needs the program `ffmpeg` for it. [How to save one](guide.md#saving-a-film).
- **A gallery.** On the start screen you take a piece, by us or by somebody else, and open it as a copy of your own that names its maker. *Share* sends yours: the drawing, its parts and moves, and what you wrote, nothing else. A person looks at it before anybody sees it. You choose the licence, and can take it back. It asks bonekit.com only when you open the gallery or a piece, share, look how your piece stands, take it back or report one, and at most once a day by itself if you switch that on. [How it works](guide.md#the-gallery).
- **A chat with your own agent.** At the right of the editor you say what should change, and the AI agent that is installed on your computer does it, in the folder of the character. An agent in the chat is told to work only on the character that is open. If another one appears in its folder or beside it, the editor says so. Its steps, the moments it looked at and what it changed stand there in plain words, and one press takes a change back. A new chat offers sentences to begin with that fit the character, and the agent, its model and whether it may ask for commands stand in the field, where they can be changed. Small pointers show where it works: parts are drawn on the stage and on the canvas, first the line and then the colour, keys are set on the timeline, and a pose moves to its new place. The field on the start screen begins a new one from a sentence: the stage is empty at first, and each part appears there as it is written. Pictures go along, such as a sketch of the character, and films, for a movement to imitate: two handles choose the part, and only moments of it go out. The editor shows exactly what is sent. Another day the conversation goes on where it stopped, and where an agent offers several models you choose one. For this Bonekit holds no keys, runs no model and needs no account. Claude Code, Codex and opencode work as their makers install them, with the sign-in that they have and nothing else to set up; others that speak the Agent Client Protocol are started in the same way. [How it works](guide.md#talking-with-your-agent).
- **Bonekit AI, if you want it.** The same chat for people without an agent of their own. It is paid, needs an account, and shows before each run what it may cost at most. Everything else works without it. [How it works](guide.md#bonekit-ai).
- **Working with another agent.** *Copy for agent* puts what you point at on the clipboard as one line: clip, second, limb, value and line of the file. What another program changes is marked until you take something in hand. [How it works](guide.md#working-with-another-agent).
- **Two runtimes for Godot.** The one in GDScript runs wherever Godot runs. The [Rust core](guide.md#the-rust-core-for-many-characters-or-slow-devices) is a library for macOS, Linux, Windows and 64-bit Android that you build yourself, for games with many characters. It does the same in less time, and where it is missing GDScript takes over.
- **Preview.** `addons/bonekit/preview.tscn` plays characters in any project and loads them again when their files change. With `--show` it plays every movement by itself, ready to be recorded.
- **Automatic checks.** `tests/check.sh` builds every character and runs more than 300 checks. A new character is checked like the others once its movements are recorded.
- **Smoothness.** Every character attacks at once while the time per frame is measured.
- **Game conditions.** A scene runs a character at the screen size, speed and jump of a real game.
- **CI.** Every change of the program is checked on GitHub on Linux and Windows, and on macOS before a release.

## Measured speed

On a Mac with M2 Pro and the Compatibility renderer. The numbers from a phone come from a Samsung Galaxy S23, a phone of the upper class. None has been measured in the middle class.

| What | Result |
|---|---|
| Drawing one character (Raka) | About 2.2 ms per frame |
| The four example characters at once, on the Mac itself | 0 to 3 frames above 33 ms per run |
| A character in the Rust runtime, without drawing | 0.001 to 0.005 ms per tick. The addon takes 0.06 to 0.21 ms, physics of Godot included |
| Four characters that attack without a pause in Godot, per tick at 60 per second, without drawing | 3.3 ms with the runtime in GDScript, 1.2 ms with the [Rust core](guide.md#the-rust-core-for-many-characters-or-slow-devices) |
| All six the same way | 4.7 ms and 1.9 ms |
| The four example characters at once, in Chrome | 60 frames per second, no frame above 25 ms |
| One example character in an Android app, on the phone's 120 Hz | 120 frames per second |
| Four at once in an Android app | 60 frames per second when the game asks for 60, no frame above 25 ms. Without a limit 110 to 115, and 92 to 93 on a warm phone, so they do not reach 120 |
| All six at once in an Android app | 60 frames per second when the game asks for 60. Without a limit 114 to 116 |
| The six characters of the demo page, in Chrome on the phone | 60 frames per second |

## What is missing

| Feature | |
|---|---|
| New bones and parts in the editor | They are added in the data file, like the points of the eyes, waves and effects. The editor shows them at once |
| A state machine to draw, in the editor: the states, and what leads from one to the next | Planned, not begun |
| Text, layout and scripts in the file | Not planned. Text and layout stay with the page or the game |
| Other engines than Godot and the browser | Not yet. The runtime in Rust that they will stand on is there |
| The Rust core as a download, on the web, on iOS, and tried on a phone and on Windows | Not yet |
| Tests on a phone of the middle class, and on an iPhone | Not yet. One fast Android phone has been measured |
