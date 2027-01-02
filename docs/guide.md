# The Bonekit guide

**English** · [Bahasa Indonesia](id/guide.md)

One character folder, with an SVG drawing and a data file, is built by one command into one character file. Godot treats it as a scene that is ready for a game: bones, the movements idle, walk, run, brake, jump, attack, hurt, fall and get up, a script to control it and a hit area. Everything is polygon mesh, so it stays sharp at any zoom.

How to install the program and the addon is in the [README](../README.md#quick-start). As there, `hero` is the folder of your character and `mygame` the folder of your Godot project, with the addon in it. To try the commands on the examples in this repository, take `characters/kirana` for `hero` and `godot` for `mygame`.

Examples to learn from, all in `characters/`: `kirana` (two legs, face, weapon, effects), `gupala` (two legs, big body, a club that is always held), `raka` (two legs, shown small in a portrait game, wide stance), `oren` (four legs), and on [skeletons of their own](#a-skeleton-of-your-own) `jalak` (a bird) and `naga` (no legs). The smallest one that still has every movement is the template of `bonekit new`.

## Making a new character

These are the steps for a character of a game. One that only stands and plays clips, as on a web page, is [a mascot](#a-mascot), and a drawn switch or loader is [a thing of its own](#a-drawn-switch-a-loader-an-icon).

1. Make a folder: `bonekit new hero` (two legs, no face). For a face, weapon, effects and things that swing, copy `characters/kirana` instead. For four legs, copy `characters/oren`. The name of the folder is the name of the character: letters, digits, `_` and `-`, no spaces.
2. Redraw `drawing.svg`. The character faces **right**, in three-quarter view.
3. Fill in `character.toml`: joints in `[bones]`, feet in `[legs]`, the stacking order in `[parts]`, and a face if it has one.
4. Build: `bonekit build hero -o mygame/characters`. The result is `mygame/characters/hero.bonekit`.
5. If it prints `error:`, read the file, the line and the name of the part, fix it and build again. Several mistakes can show at once. The old file stays as long as there is a mistake. `bonekit check hero` also gives [hints](#mistakes-and-hints).
6. Look at every movement, `bonekit look hero -o hero.png` (see [Looking at it](#looking-at-it)), and change the poses. Every movement already works from the built-in poses of the body type; your own poses give it style.
7. The attack needs the most work of its own: weapon, poses and a slash effect (see [Attacks](#attacks)).

## A mascot

A mascot stands or floats somewhere and plays clips. It idles, and it has the clips that you give it. It does not walk, jump or fight, and it has no body for physics. It is made for a web page, an app, the menu of a game or a brand. Make one with:

```sh
bonekit new pip --mascot
```

That is a small turnip with a face, leaves that swing, and four gestures: wave, cheer, nod and talk. They belong to the turnip, which has two arms. **Another character gets other clips**, by what it has and who it is: one without arms does not wave, and one that floats does not stand. Remove what does not fit, see [Moves that fit it](#moves-that-fit-it). If there is a picture of the mascot, begin with [the picture](#after-a-picture) and not with the turnip. One line in `character.toml` makes it a mascot. Without it a character is one for a game:

```toml
[character]
kind = "mascot"
origin = [240, 700]
shadow = [110, 13]
```

Drawing, joints, parts, face, chains and effects are the same as for any other character. This is different:

| | In a mascot |
|---|---|
| `body` | May be left out. Then the skeleton is [one of your own](#a-skeleton-of-your-own): `root`, a trunk on it, and whatever you like |
| `collision`, `jump_speed`, `gravity`, `dust` | Not there |
| `[legs]` | Only if the feet shall hold their place while the body bends: `bones`, `ball` and `bend`, and nothing about steps. Without legs, draw the feet as a part on `root` |
| Clips | `[idle]`, and your own as `[clip.name]`, which [`[on]`](#reactions-in-the-file) can call. `[walk]`, `[land]`, `[attack]` and all others of a game are refused |
| Where it looks | It may look at whoever looks at it, and with the one line [`[follow]`](#follow-the-pointer) it looks at the mouse. A character for a game faces right |

**Its clips.** Breathing, glancing and blinking come with `[idle]`; write there what else it does while it waits. Every gesture is a [clip of your own](#your-own-clips). What a good one needs:

- It begins and ends in the pose in which the mascot stands, so it comes out of the idle and goes back into it without a jerk. `fade_in` and `fade_out` soften what is left.
- The face does half of the work: brows, lids, `lid_bend = 1.0` for laughing eyes, the mouth. An arm alone looks like a sign.
- Something leads and something follows: first the head, then the arm, then what hangs.
- It leaves the ground with `"root.pos"`. The shadow stays below.
- For talking, open and close `mouth` a few times in a second or two. Play the clip again whenever it has ended, for as long as it speaks.

`bonekit look pip -o pip.png` shows the idle and every clip once.

**On a web page.** Build the mascot with `bonekit build pip -o site`, and put the two files of the [player](#putting-it-into-a-web-page) beside it, `bonekit.js` and `bonekit.wasm`. They are in `bonekit-web-player.zip` on the [releases page](https://github.com/mangerik/bonekit/releases), from v0.1.0-alpha.8 on. This page shows it, and each button plays a clip:

   ```html
   <!DOCTYPE html>
   <meta charset="utf-8">
   <style>canvas { display: block; width: 100%; height: 70vh; }</style>
   <canvas id="mascot"></canvas>
   <button>wave</button> <button>cheer</button> <button>nod</button> <button>talk</button>
   <script type="module">
   	import { Stage } from './bonekit.js';
   
   	const canvas = document.querySelector('#mascot');
   	const stage = await Stage.on(canvas);
   	const pip = await stage.add('pip.bonekit');
   	stage.onframe = () => { stage.view = { x: 0, y: -360, zoom: canvas.clientHeight / 900 }; };
   
   	for (const button of document.querySelectorAll('button')) button.onclick = () => pip.play(button.textContent);
   	pip.addEventListener('clip_finished', (e) => console.log(`${e.detail} is over`));
   </script>
   ```

`play("wave")` says whether it plays. A clip that is played while another one runs takes its place. When it is over, the mascot stands idle again and sends `clip_finished`. `ownClips` lists the names. `faceTowards(-1)`, `place(x, y)`, `size` and `stage.reducedMotion` work as for every character. Whatever belongs to a game, such as `move()`, does nothing.

`clip_completed` and `clip_cut` say which of the two it was.

**Two looks are possible.** Rich, as the characters of the games, with an outline, light and shadow: `bonekit guide` says how. Or flat, as the [drawn things of a page](#a-drawn-switch-a-loader-an-icon), a few shapes without an outline. Take the one that fits the page or the brand, and hold it through the whole mascot. For the flat one the hint `flat` of `bonekit check` does not count.

**In Godot** it is the same node as every character, `VectorCharacter`: `pip.play(&"wave")`, the signal `clip_finished`, `own_clips()`. It stands where you put it, falls nowhere and runs into nothing, and it goes along when you move the node.

**In the [editor](#the-editor)** the list at the left shows what a mascot has: *Standing*, with its idle, and *Clips*, with its own. Everything that belongs to a game is gone: moving while a clip plays, the hit area and the box that touches walls. The field on the start screen asks whether it is for a game, a mascot or a UI component.

In a web page a mascot can answer hover, press, focus and click without a script, see [In a button or a link](#in-a-button-or-a-link). Better still, its file says so itself: [`[on]`](#reactions-in-the-file) names the clips that answer a click, a double click, a long press and coming into view, and [`[follow]`](#follow-the-pointer) lets its eyes, head and body go after the pointer. [`[value.scroll]`](#follow-a-number) moves it on as the page scrolls. What should last, such as listening or being busy, is [a state](#states-that-last) that the page switches: `pip.set('listening', true)`; `bonekit guide ui` has all about them.

## Finished ones to take

**New, and may still change.** Nineteen drawn things for a web page, finished: take one, put its line into your page, and change its colours if you like. At rest each is an ordinary switch, bell or bin. When somebody touches it, it is somebody for about a second. They lie in [`components/`](../components/README.md), and the demo page shows them all, each with its line.

| `--from` | What it is |
|---|---|
| `switch`, `night` | Switches: the knob gets legs and runs over; a sun rolls over and becomes the moon |
| `checkbox` | Two eyes look at you and become the tick |
| `heart`, `star` | Icons that are on or off: two bump together and are a heart; a star does a star jump |
| `slider` | A long dog, whose ears swing |
| `progress` | Two eyes watch the ring close |
| `loader`, `dots` | Loaders: a line walks like an inchworm; three dots play leapfrog |
| `menu`, `search`, `send`, `bell`, `bin`, `copy`, `download`, `refresh`, `play` | Icons: three lines that are a mouth, a magnifier that is an eye, a plane that flies a tick, a bell with somebody under it, a bin whose stripes are eyes, a sheet that looks over at the other, a tray that smiles, an arrow after its own tail, two bars that dance |
| `button` | A button with words, and somebody who looks over its edge |

The sixteen of v0.1.0-alpha.8, among them `egg` and `owl`, are gone. `--from egg` says which one does the same job. What you took from them stays yours and goes on working.

**In the [editor](#ui-components-in-the-editor)** all of them stand on the start screen: press one, try it, and one button puts it into a web page that works. **In a terminal** it is this:

```sh
bonekit new light --from switch  # a folder of your own, with the drawing, the line and the style sheet
bonekit build light -o site      # makes site/light.bonekit
cp light/drawn.css site/
```

`bonekit.js` and `bonekit.wasm`, the [player](#putting-it-into-a-web-page), have to lie in `site/` as well. They are in `bonekit-web-player.zip` on the [releases page](https://github.com/mangerik/bonekit/releases), from v0.1.0-alpha.8 on. Then this is the whole page:

   ```html
   <!DOCTYPE html>
   <meta charset="utf-8">
   <link rel="stylesheet" href="drawn.css">
   <script type="module" src="bonekit.js"></script>

   <label class="drawn"><input type="checkbox" role="switch" name="light"><bonekit-view src="light.bonekit" onerror="this.remove()"></bonekit-view> Show tips</label>
   ```

The last line is the one of the component, and lies in `light/use.html`. Change its words, its `name` and its `id` to yours; the `for` of `slider` and `progress` has to be the same as the `id`. The other lines stand once in a page, however many components it has.

**Inside is the real thing:** a checkbox, a slider, a `<progress>` or a button, unseen over its drawing. So the keyboard, a form that is sent or reset and a screen reader work as they always do, and your script reads `checked` and `value` and hears `change`. Where the drawing cannot come, the real one is seen instead. A page whose Content-Security-Policy forbids `onerror` in the HTML needs `addEventListener('error', …)` for that.

| | What the page does |
|---|---|
| `switch`, `night`, `checkbox`, `heart`, `star` | Nothing. Read `checked`; `checked` in the HTML lets it begin on |
| `slider` | Nothing. A script that sets `value` sends `input` after it |
| `progress` | Sets `value` of the `<progress>` |
| `loader`, `dots` | When it has loaded: `view.set('done', true)`, which makes it a tick. After about a second it takes the whole label away |
| `menu` | Its line switches `aria-expanded` and the state `open`; your script shows the menu |
| `play` | Its line switches `aria-pressed`; your script plays and pauses |
| `copy`, `download`, `send` | Your script does the work at the `click`. Whoever wants to wait for the moment of the picture hears `clip_mark` |
| `refresh`, `button` | `aria-busy="true"` on the button lets it go on until you take it away |
| Any of them | `disabled` on the control or the button |

**The size** is one line of CSS, `.drawn { --drawn-high: 64px }`, and for a slider `--drawn-wide`. Without it they are 40 px high, a switch 32 and a slider 280 wide. `--button` is the colour of `button`. Below 44 px a finger misses it, so the style sheet keeps at least that much around it. They are drawn for up to about twice their size in the page, on a sharp screen.

**Other colours.** Every colour stands once in `<style>` at the top of `drawing.svg`, under the name of what it colours, such as `.on` or `.knob`. Change them, build again, and look: `bonekit look light -o light.png`. Or say it to an agent that can run commands:

> Give the switch in `light/` the colours of our page: dark blue while it is on. Run `bonekit guide take` first.

One file does for a light and a dark page: each of these colours stands out by at least 3 : 1 on `#FFFFFF`, `#F4F4F5`, `#17181B` and `#232529`. [The table below](#a-drawn-switch-a-loader-an-icon) has them. Look at yours on both grounds.

**Another movement or drawing** is a change to the same two files, as [the next section](#a-drawn-switch-a-loader-an-icon) says. The licence of all of them is that of the program, MIT OR Apache-2.0: use, change and sell them; no credit in the page is needed.

## A drawn switch, a loader, an icon

**New, and may still change.** `kind = "ui"` is for a drawn thing in a web page: a switch, a loader, an icon that acts. It is still until something happens. Nothing breathes, there is no ground and no shadow, and the file is small.

**A plain button is made with CSS**, not with Bonekit: one that changes its colour, grows a little or moves an icon. Bonekit is for a character in the button, a drawn switch, a loader, an icon that acts, a mascot.

```sh
bonekit new light --switch      # a knob that rolls over and opens as a flower
bonekit new loading --loader    # a sprout that is watered until it flowers
```

Begin an icon with one of the two as well, or with the nearest [finished one](#finished-ones-to-take). Draw your own thing over it: both are ours, and `bonekit check` says so for as long as their paths are there. This is all that such a file needs to say about its parts:

```toml
[character]
kind = "ui"
box = [0, 0, 240, 128]

[parts]
track = {}
knob = { at = [64, 64] }
face = { on = "knob" }
```

| | |
|---|---|
| `box` | Left, top, width and height in the drawing: what fills the element of the page. A clip may reach past it |
| `pixels` | Only for one that is shown large: how many pixels its longer side gets on the screen at most. Without it 400, which is 200 CSS pixels on a sharp screen. Shown larger, round shapes get corners; a higher number keeps them round and makes the file larger |
| `at` | The point that a part turns and grows round. A part without it does not move by itself. Then `knob = 20` turns it, `"knob.pos"` moves it and `"knob.scale"` makes it larger or smaller, see [Clips](#clips) |
| `on` | The part that it goes along with |

`[bones]` is only needed for a part that bends, and works as in [a skeleton of your own](#a-skeleton-of-your-own); `root` is there already, in the middle of the box. `body`, `origin`, `shadow`, `collision`, `[legs]`, `[facing_left]` and `dust` are not there. The face, `[chains]` and the [clips of your own](#your-own-clips) are those of every character, but nothing blinks or glances unless you write it.

**How it looks: an ordinary thing at rest, somebody when it answers, an ordinary thing again.** Nobody may see at rest that it can do more. These rules are for `kind = "ui"`; characters of games and mascots have their own.

| | |
|---|---|
| Shape | Circles, pills, squares with round corners, straight sides with round corners. Two to five of them at rest; if one can be left out, leave it out |
| Outline | None: no `data-line`, and no line of another colour round a shape |
| Colour | One flat colour for each thing. A second one for somebody who comes out of it, or for "done". No gradient, shine, blush or shadow |
| Size | 120 x 120 with 12 free on each side, a switch 216 x 112. Lines 11 thick where they stand alone, 13 to 18 where they are the whole drawing |
| At rest | It passes as an icon of a product, without a face |
| Face | Only in the answer: two round white eyes with a dark pupil, on white only the pupils. A white eye lies wholly on one of these colours: where it reaches past the shape, a white page swallows it. No mouth, unless the mouth does something |
| Idea | One, made of what is there already: the stripes of a bin are its eyes, the two eyes of a checkbox become the tick, the tray of a download is a smile. If somebody brings an icon, keep its shapes, its line and its colours, and look for the idea in its pieces |
| Time | What the click means is seen within 0.2 seconds, and all of it is over in about one. Press 0.06, come 0.12 to 0.18 with the easing 0.5 to 105 to 125 percent, settle twice 0.14 with -1.8 |

Colours that do for a light and a dark page: `#F04A1D` ember, `#635BFF` iris, `#0B9D6C` jade for on and done, `#E8356D` rose, `#858A94` stone for off. `#17181B` and white lie only on top of them. If the person names other colours or another style, theirs count.

Look at it in the size of the page: `bonekit look light --size 200 -o light.png`. `bonekit look examples -o examples.png` shows the finished ones below the characters. What is not there yet has the scale `[0, 0]` in `[idle]`. Or `[rest]` hides it with `"eyes.show" = 0`, and a clip or a state shows it with 1; in `[idle]` there is no `show`. What shall come or go slowly has `"eyes.opacity"`, from 0 to 1, and that also in `[idle]`.

**A line that grows and keeps its round ends** is a dot on two bones, because a scale would flatten the ends. Draw the dot with its two halves a hair apart, put the joints 0.6 apart round its middle, and let the second bone pull:

```toml
# <path id="line" d="M29.8 54 H30.2 A6 6 0 0 1 30.2 66 H29.8 A6 6 0 0 1 29.8 54Z"/>
[parts]
line = { bones = ["from", "to"], tip = [30.6, 60], blend = 0.2 }

[bones]
from = ["root", [29.4, 60]]
to = ["from", [30, 60]]

[clip.draw]
length = 0.4
from = 45                                             # which way it goes
"to.pos" = [[0.0, [0, 0]], [0.2, [50, 0], 0.5]]       # how long it gets
```

**Small files.** The templates have about 28 KB, 8 KB with gzip. Points, colours and keys take the room. Shown larger than 100 px, set `pixels` to four times the size in the page.

**Still means still.** While nothing in it moves, the player asks for no frame. A file whose `[idle]` moves, such as a loader, is painted for as long as it is in view.

**A loader** goes round in `[idle]`, whose end has to meet its beginning. When the page has what it waited for, `view.play('done')` ends it. With [reduced motion](#reduced-motion) `[idle]` stands still at its first moment, so say "Loading" in words as well.

**What follows** a number, such as a slider, a ring that fills or a scene that scrolls, or the pointer, has its own lines in the file: [Follow the pointer](#follow-the-pointer) and [Follow a number](#follow-a-number), `bonekit guide follow`.

**What it says decides which control it becomes,** in the [editor](#ui-components-in-the-editor) and in the line that the editor writes for your page. Begin with the row that fits, and leave out the states of the others:

| Control | What the file has |
|---|---|
| Switch, checkbox, icon that is on or off | `[state.on]`, with `hover` and `press` |
| Slider | A `[value.name]`, with `hover` and `press`. The box is wide, 320 x 64 |
| Progress | A `[value.name]`, without `hover` and `press` |
| Button with an icon | `hover`, `press` or a `click` in `[on]`, and no `on`. All of it is drawn, and no words |
| Button with words | The same with `box = [0, 0, 120, 72]`: draw only somebody who comes up behind its upper edge, at y = 72. The page draws the button and its words. In the editor they are typed at the lower left of the stage; until then they are the name |
| Button that stays pressed, such as play and pause | `hover` and `press`, and one state with a name of its own, such as `playing` |
| Loader | None of these, and no `click`, for nobody presses a loader. It goes round in `[idle]`, and `[state.done]`, which the page switches on, ends it |

**A switch, on and off,** is one file: `[state.on]` is how it looks for as long as it is on, see [States that last](#states-that-last). The template has one, and rolls there and back by itself. Build it beside the [player](#putting-it-into-a-web-page), the two files in `bonekit-web-player.zip`: `bonekit build light -o site`. The switch is a `<button>`, so it works with the keyboard and says its state, and the page only has to change `aria-checked`:

   ```html
   <!DOCTYPE html>
   <meta charset="utf-8">
   <script type="module" src="bonekit.js"></script>
   <style>
   	#light { padding: 0; border: 0; background: none; }
   	#light bonekit-view { width: 90px; height: 48px; }
   </style>
   <button id="light" role="switch" aria-checked="false" aria-label="Light"><bonekit-view src="light.bonekit"></bonekit-view></button>
   <script>
   	const light = document.querySelector('#light');
   	light.onclick = () => light.setAttribute('aria-checked', light.getAttribute('aria-checked') !== 'true');
   </script>
   ```

### States that last

**New, and may still change.** A clip plays once and is over. A state holds for as long as something is true: the mouse is there, the switch is on, a mascot listens. It is for `kind = "ui"` and for a mascot, not for a character of a game. What stands in it is what a clip has: a value that it keeps, keys or waves.

```toml
[state.on]
fade = 0.42
"knob.pos" = [112, 0]
"awake.show" = 1

[state.hover]
"knob.scale" = [1.09, 1.09]

[state.listening]
fade = 0.3
length = 1.6
head = { base = 6, sin = [[3, 1]] }
```

| | |
|---|---|
| `fade` | Seconds until it is seen whole, and until it is gone. 0.15 without it, and 0 for at once. A state that ends on the way goes back from where it is |
| `length` | Seconds of its keys or waves, 1.0 without it. A value that is kept needs none |
| `loop = false` | Runs once and stays at its end. Without it, it begins again and again, so its end has to meet its beginning |

**Several at once.** Every state that is on is seen. Where two of them move the same, such as `"knob.scale"`, the one written later in the file wins; a clip goes over all of them, and after it they are there again. So write `[state.press]` after `[state.hover]`: whoever presses with a mouse is over it as well.

**What a button switches by itself.** `<bonekit-view>` in a button, a link or the `<label>` of a checkbox follows it, also when the page changes it later:

| State | Is on while |
|---|---|
| `hover` | a mouse or a pen is over it. Never by a finger |
| `focus` | the browser shows the focus, `:focus-visible` |
| `press` | a mouse, a finger or the space key holds it down |
| `on` | it has `aria-checked="true"`, `aria-pressed="true"` or is a checked checkbox |
| `busy` | it has `aria-busy="true"` |
| `disabled` | it is `disabled` or `aria-disabled="true"`. Then `hover` and `press` are off |

**Every other name is yours,** and the page says when it is true: `view.set('listening', true)`, and later `view.set('listening', false)`. That may come before the file is there. It says no if the file has no such state. It is the same for a [character on a stage](#putting-it-into-a-web-page), `pip.set('listening', true)`, and in Godot, `pip.set("listening", true)` or `pip.set_state(&"listening", true)`. In both of these nothing is switched by itself, `hover` neither. A script that changes `checkbox.checked` tells nobody; let it send `change` after that.

**`[state.hover]` or `[clip.hover]`?** The state for what should be seen for as long as the mouse is there, and again after a press. The clip for a gesture when it comes, such as a nod, after which it is as before. A file can have both, and one that has only the clip is as it was.

**With [reduced motion](#reduced-motion)** a state is still seen, but it is there at once and stands still. **It costs nothing** while it only holds something: the player asks for frames on the way there and back, and for as long as keys or waves go on.

**Looking at it.** The sheet of `bonekit look light` has every state once, and `bonekit look light --clip state.on -o on.png` shows how it comes, holds and goes. `bonekit check` hints at a state with nothing in it, at one that another always covers, and at a name such as `hovered` that no button switches. A file with states needs the player and the addon of the same version of Bonekit or a newer one; an older one says that it cannot read it.

### Reactions in the file

**New, and may still change.** `[on]` says which clip answers what a person does. It is for a mascot and for `kind = "ui"`, not for a character of a game. The page needs no script and no attribute for it:

```toml
[on]
click = ["cheer", "nod"]      # one the first time, the other the next time, and so on
double_click = "wave"
hold = "talk"
seen = "wave"                 # or { clip = "wave", again = true }
```

| | Answered in a web page when |
|---|---|
| `click` | it is clicked, or Enter or space is pressed on the button around it. It is the page's own `click` |
| `double_click` | it is clicked twice quickly. Both clicks come first and are answered too, so this clip takes the place of theirs |
| `hold` | it is pressed for half a second without moving more than 10 px |
| `seen` | at least half of it is in view: once, or with `again = true` each time that it comes back after it was wholly out of view |

Each is one clip, or a list that takes turns, always in the same order. The clips are [your own](#your-own-clips), `[clip.name]`. They play over the [states](#states-that-last), which are there again afterwards. A button that is disabled answers nothing. With [reduced motion](#reduced-motion) a reaction is shown as calmly as every other clip.

**Which one wins.** An attribute such as `click="cheer"` on the element, for this one place in the page; `click=""` answers nothing there. Then `[on]`. Then a clip that is simply called `click`. Use `[on]` for new files: the drawing brings its answers along, and the clips keep names that say what they show. Hover, press, release and focus stay with [the names and attributes](#in-a-button-or-a-link).

**The page keeps every click, key and scroll, with one exception:** the click right after a long press that `[on]` answered does not reach the page, or a long press on a link would open it. A press that moves on, or a finger that begins on the element and scrolls the page, is no click and no hold.

**A long press needs another way.** Nobody can do it with the keyboard, and few find it. Whatever only `hold` shows should be decoration, or have a button of its own: `button.onclick = () => view.react('hold')`. A finger that rests on a link also opens the menu of the phone, so use a button for `hold`, with `-webkit-touch-callout: none; user-select: none` in its CSS. `touch-action: manipulation` keeps a double tap from enlarging the page.

**Marks.** A clip can name moments, for a sound or for whatever the page does just then:

```toml
[clip.cheer]
length = 1.6
marks = [[0.48, "jump"], [0.74, "land"]]
```

**News.** For every clip of its own the element sends, and in Godot the character:

| Web | Godot | When |
|---|---|---|
| `clip_mark`, `e.detail` is `{ mark, clip }` | `clip_mark(mark, clip)` | the clip passes a mark |
| `clip_completed`, `e.detail` is the clip | `clip_completed(name)` | it played to its end |
| `clip_cut`, the same | `clip_cut(name)` | something took its place before its end |

`view.addEventListener('clip_mark', (e) => play(e.detail.mark))`. With reduced motion the news comes just the same. Out of view a clip stands still, and its news waits with it. `clip_finished` of a character still comes after both, whether the clip ended or was cut.

**In Godot, and on a stage,** nobody clicks by itself: your game says `pip.react(&"click")`, and a page with a `Stage` says `pip.react('click')`. The answer is no if the file has none.

**Checking it.** `bonekit check` finds a clip that does not exist, a reaction without a clip and a mark outside its clip. `bonekit look` says in words what is answered and where the marks are. A file with `[on]` or marks needs the player and the addon of the same version of Bonekit or a newer one; an older one says that it cannot read it. The editor keeps both and plays the clips, but it cannot try the reactions yet.

### Follow the pointer

**New, and may still change.** `[follow]` lets a mascot look at the mouse, and a drawn thing lean towards it. For a mascot with a face the one line is enough:

```toml
[follow]
```

Its eyes go first, then the head tilts and comes along, and last the body leans a little. When the pointer rests for 2.5 seconds or leaves the page, it looks ahead again. Change what does not fit it:

```toml
[follow]
eyes = 0.8                              # 1 is as far as the eyes can look
head = { most = 9, delay = 0.25 }       # degrees, and how many seconds it is behind
"head.pos" = [8, 5]                     # how far it moves, sideways and up or down
body = 0                                # stays where it is
reach = 900                             # from here on it goes no further, in units of the drawing
forget = 4                              # seconds without movement until it looks ahead again
```

| | Without a word about it |
|---|---|
| `eyes` | 1, and 0.12 seconds behind. 1 is all of their [`eye_travel`](#what-is-in-charactertoml) |
| The bone of the face | 6 degrees, 0.3 seconds behind, and its `.pos` a little over 1 percent of the height |
| The trunk, the first bone on `root` | 2.5 degrees, 0.55 seconds behind |
| `reach` | Twice the height of the eyes above the ground |
| `forget` | 2.5 |

**One number** for a turn is for a point at the side: the part leans towards it. `[a, b]` adds `b` degrees for a point below, and takes them away for one above. For `eyes` and for `.pos` one number counts in both directions. A number below 0 leans away.

**A drawn thing** has no face, so it says what follows: any part or bone with a point of its own. This flower bends towards the mouse, the stem slower than the head:

```toml
[follow]
stem = { most = 8, delay = 0.4 }
flower = { most = 12, delay = 0.2 }
"flower.pos" = [6, 4]
```

**It goes on under everything else.** A clip or a state that turns the head turns it from where it is by then, and afterwards it still looks at you. Only the eyes cannot do two things: a clip or a state that moves `look` has them for as long as it shows. What hangs on the head, as hair and leaves in `[chains]`, swings along.

**In a web page** `<bonekit-view>` does it by itself: after a mouse or a pen anywhere on the page, and after a finger while it touches. It never holds up a click or the scrolling. `follow="off"` on the element switches it off there. A button that is disabled does not look, and with [reduced motion](#reduced-motion) nobody does. When all have arrived and the pointer rests, a drawn thing asks for no frame.

**Another point than the pointer.** A page says `view.lookAt(x, y)`, with x and y as in `clientX` and `clientY`, for example at the field that is being filled in, and `view.lookAhead()` ends it. On a `Stage` and in Godot nobody looks at the pointer by itself; there the point is one of the world:

```gdscript
func _process(_delta):
	$Pip.look_to(get_global_mouse_position())
```

`$Pip.look_ahead()` ends it. `look_to()` and `lookAt()` also work for a character of a game that has eyes, without `[follow]` and without building it again: its eyes go after the point and its head nods. If its file was imported by an older addon, select it in Godot once and press *Reimport*, or `look_to()` answers `false`. `[follow]` itself is only for a mascot and for `kind = "ui"`.

**Checking it.** `bonekit look pip --clip follow -o follow.png` shows it in eight directions. `bonekit check` finds a part that does not exist or has no point of its own, eyes that cannot move, and what goes further than its joint. A file with `[follow]` needs the player and the addon of the same version of Bonekit or a newer one; an older one says that it cannot read it.

**It should help nobody to find something.** Who uses a finger or the keyboard sees little of it, so it is decoration.

### Follow a number

**New, and may still change.** `[value.name]` moves through a clip with a number from 0 to 1: a slider that somebody drags, progress that fills, a scene that goes on as the page scrolls. It is for `kind = "ui"` and for a mascot:

```toml
[value.scroll]
clip = "drive"       # its first moment is 0, its last one 1
```

| | |
|---|---|
| `clip` | One of [your own clips](#your-own-clips). Its length does not matter |
| `ease` | Seconds that a number which jumps takes until it has nearly arrived, 0.15 without it. A number that keeps coming, as under a finger, is followed at once. 0 never eases |
| `still` | The number that it stays at with [reduced motion](#reduced-motion), whatever it is given |

**A slider or a progress bar** stays a real one, and `for` names it: the drawing shows its number. So the keyboard, a screen reader and the form go on working. This is all of `volume/character.toml`. The 1 behind the last keys lets them go evenly, as the number does:

```toml
[character]
kind = "ui"
box = [0, 0, 240, 48]

[parts]
track = {}
fill = { at = [24, 24] }
knob = { at = [24, 24] }

[clip.slide]
length = 1.0
"knob.pos" = [[0.0, [0, 0]], [1.0, [192, 0], 1.0]]
"fill.scale" = [[0.0, [0, 1]], [1.0, [1, 1], 1.0]]

[value.volume]
clip = "slide"

[state.focus]
"knob.scale" = [1.12, 1.12]

[state.press]
"knob.scale" = [1.2, 1.2]
```

And `volume/drawing.svg`:

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 48">
  <g id="track"><path d="M24 16 H216 C227 16 227 32 216 32 H24 C13 32 13 16 24 16 Z" fill="#C9D6DB"/><path d="M24 16 C13 16 13 32 24 32 Z" fill="#E4572E"/></g>
  <g id="fill"><path d="M24 16 H216 V32 H24 Z" fill="#E4572E"/></g>
  <g id="knob"><circle cx="24" cy="24" r="18" fill="#E4572E"/><circle cx="24" cy="24" r="8" fill="#FFFFFF"/></g>
</svg>
```

Build it beside the [player](#putting-it-into-a-web-page). The slider lies unseen over its drawing. Its thumb is as wide as the drawn one, here 48 pixels, so the finger holds what it sees:

   ```html
   <!DOCTYPE html>
   <meta charset="utf-8">
   <script type="module" src="bonekit.js"></script>
   <style>
   	.slider { position: relative; display: inline-block; }
   	.slider bonekit-view { width: 240px; height: 48px; }
   	.slider input { position: absolute; inset: 0; width: 100%; height: 100%; margin: 0; opacity: 0; appearance: none; }
   	.slider input::-webkit-slider-thumb { appearance: none; width: 48px; height: 48px; }
   	.slider input::-moz-range-thumb { width: 48px; height: 48px; border: 0; }
   </style>
   <span class="slider"><bonekit-view for="volume" src="volume.bonekit"></bonekit-view><input id="volume" type="range" value="40" aria-label="Volume"></span>

   <progress id="loaded" max="100" value="40" aria-label="Loaded"></progress>
   <bonekit-view for="loaded" src="volume.bonekit"></bonekit-view>
   ```

The number goes to the first value of the file that is not called `scroll`. The [states](#states-that-last) `focus`, `press`, `hover` and `disabled` follow the slider too. A script that changes `volume.value` tells nobody, so let it send `input` after that; a `<progress>` is noticed by itself. A click on a drawing that follows a `<progress>` plays what the file says about `click`, as nobody clicks the bar. A drawing beside a slider or a button answers only when that one is clicked; let it answer itself with `view.onclick = () => view.react('click')`. Without a slider an attribute gives the number, `value="0.4"`, or a script, for every value of the file: `view.setValue('volume', 0.4)`, also before the file is there, and `view.getValue('volume')`.

**With the scrolling** goes every value that is called `scroll`, without a word in the page:

```html
<bonekit-view src="hill.bonekit" label="A train drives over a hill"></bonekit-view>
```

It is 0 when the upper edge of the element comes in at the bottom of the window, 0.5 when it is in the middle and 1 when its lower edge leaves at the top. At the beginning and at the end of a page, where it cannot scroll that far, the way is shorter, so that every scene begins at 0 and ends at 1. In a box that scrolls, the box counts. Let what matters happen between 0.25 and 0.75. The player never holds up the scrolling, and a finger that begins on the drawing scrolls the page.

With reduced motion a slider and a progress bar go on showing their number, at once. `scroll` does not move: it stays at 0.5, or where its `still` says. Choose what tells most.

**Under everything else.** What its clip moves belongs to the value, and `idle` does not move it. A state or a clip that plays goes over it for as long as it lasts, so let each move something of its own; `bonekit check` says where they meet. A [mark](#reactions-in-the-file) of its clip is sent each time that the number goes up past it.

**In Godot, and on a stage,** the game gives the number: `$Bar.set_value(&"volume", 0.4)`, and `bar.setValue('volume', 0.4)` for a `Stage`.

**Looking at it.** `bonekit look volume --clip value.volume --moments 5 -o volume.png` shows five numbers side by side. When the number rests and the picture has arrived, nothing is painted. An older player or addon says that it cannot read a file with values.

**What it cannot do yet**

- It is for web pages. Godot plays it too, but its own buttons do not know it: your script says `set("hover", true)` and `react(&"click")`. In the [editor](#ui-components-in-the-editor) the states, the reactions and the following are tried with the mouse; the states themselves are written in `character.toml`.

## After a picture

Whoever gives a picture of a character wants to get that character back. The picture then decides everything that can be seen: proportions, pose, the side from which it is seen, colours, lines, and how much detail there is. It comes before the style of this guide. Nothing is added that it does not show: no arms, hands or feet, no pattern, no second earring, no larger eyes. If the words ask for something else than what is in the picture, the words count.

**Begin as the picture.** A drawing by hand after a picture always drifts away from it. So a mascot can begin as the picture itself, traced into flat shapes:

```sh
bonekit new pip --mascot --picture queen.png
```

That makes `drawing.svg` with the whole picture in one part, `figure`, a `character.toml` with two bones and no clips, and keeps the picture as `picture.png` beside them. It works for a figure with flat colours on a plain or a see-through background, as in a sticker, a logo or a cartoon. The program refuses photos, painted pictures and a background that is not plain; then see [Drawing it by hand](#drawing-it-by-hand). It reads PNG.

**Hold the two together** after every change of the drawing. This puts the picture and the drawing beside each other, large, and says in how many of 100 places they look the same:

```sh
bonekit look pip --picture -o both.png
bonekit look pip --picture --joints -o both.png    # with a ruler in the units of the drawing
```

Right after `bonekit new` the number is about 90. The drawing shows the face of `[idle]`. Cutting must not lower it by more than a few: what falls below is a cut that lost something. Then name for yourself what differs, from the head down, and change it. The number does not see a face that has another look; you do.

### Cutting it into parts

First say what this character has that can move by itself, and only then name parts. Usually: the head with everything on it, what hangs or flies (strands of hair, the hem, sleeves, ears, a tail, an earring), and the rest as the trunk. Three to eight parts are enough. Something that sways as one piece needs no cut between its pieces: one part bends along several bones.

A part is the same picture, seen through a window. The paths of the picture are not copied, and there is no need to read them:

```svg
<clipPath id="lock_c"><path d="M480 250 L700 180 L700 420 L470 400 Z"/></clipPath>
<g id="lock"><g clip-path="url(#lock_c)"><use href="#picture"/></g></g>
```

Whole shapes can go into a part as well, `<use href="#t17"/>`, by the list at the top of the file.

- **Every place of the figure lies in one window**, and two windows overlap only at the joint, by 10 to 20 units, on the side of the part that is drawn first. Draw the window through the background generously, and exactly only where it cuts through the figure.
- **Cut where it does not show**: along a dark line, or through one flat colour. The window of a part that lies on top follows the outside of its own dark outline, so that the outline goes with it.
- **What a moving part uncovers** must not be a hole, and not the same thing a second time. Leave the moving part out of the window of the part below, and put a flat shape in the colour that belongs there under the cut, before the `<use>`: `<path d="..." fill="#1A0B0F"/>`.
- **Joints** lie where the part is attached: a strand at the head, a sleeve at the shoulder, the head at the neck. Bones of a strand follow its middle line, as it is drawn; it need not be straight for that. Bends of 5 to 15 degrees per bone look right. A strand that is drawn curved cannot be bent far.
- A gap through which the paper is seen, as between an arm and the body, is a shape in the colour of the paper if it lies wholly inside the figure. Leave it out: take its line out of the group `picture`.
- Take `figure` out of `[parts]` and out of the drawing when every place has its part.

### Its face

People know a character by its face, so this is where most care goes. Blinking and talking need the eyes and the mouth as parts of their own, see `[eyes]` and `[face_parts]` in the data.

- **Cover** each eye of the picture with a flat shape in the colour of the skin, in the head, after its `<use>`. Leave what belongs to the lashes, the brow or the hair above it.
- **Take the eye from the picture**, not from your idea of an eye. Its own shapes from the list at the top of the file make the best drawing: `<g id="eye_near"><use href="#t31"/></g>`. Where the traced shape is ragged, draw one path along it: the same corners, slant, width and height. An eye that is pointed or slanted must not become round.
- **Its colours stay.** An eye that is dark with a red middle has the dark shape as `eye`, which comes first and is the mask, the red one as `iris`, and `pupil`, `glint` and `brow` as small or as quiet as in the picture, down to a shape with `opacity="0"`. The lid has the colour of the skin.
- **The mouth** that the picture shows is `mouth` if it is open and `smile` if it is closed, over a patch in the same way. `[idle]` keeps it in view: `mouth = 1.0` for one that is open.

Then look at the face large beside the picture, with `--size 1000`. If it looks like somebody else, go back to the traced one and let it act without lids: the head, the hair and the body carry a mascot as well.

### Moves that fit it

There is no list of clips that every mascot has. [`bonekit move pip`](#ready-made-movements) says which ready-made ones this body can make, to begin from. Choose three to five by what this character has and by who it is, and name them so that whoever builds the page knows when to play them:

| It has | What suits it |
|---|---|
| arms and hands that can be seen | wave, point, clap, cheer with the arms up |
| no arms, or none that can be seen clearly | greet by a bow or a tilt of the head, hop, sway, turn with `"root.scale"`, nod, shake the head. Never a wave with an arm that you made up |
| sleeves, wings, ears or a tail | they do what arms would do: lift, flap, spread, as far as they are drawn |
| no feet, or it floats | `[idle]` keeps it in the air: `"body.pos" = { base = [0, -30], sin = [[[0, 10], 2, 0.0]] }`. It rises, sinks, glides and swoops, and never squashes on the ground |
| a mouth that opens | talk, laugh |
| long hair, a cape, a skirt | they follow every move a little later, as `[chains]`, and wave in `[idle]` if there is wind in the picture |

### Drawing it by hand

If the picture cannot be traced, begin with `bonekit new pip --mascot`, put the picture into the folder as `picture.png`, and read places off it before you draw: the height of the head compared with the whole, the widest place, where chin, waist and hem are, the angle of the body, the place and size of the eyes. Block in the silhouettes alone, compare with `--picture`, and go on only when the outline is right. Then colours, then lines, then details, and compare after each. Of a photo or a rough sketch, keep the proportions, the colours and the marks by which one knows it.

At the end tell the person what still differs from the picture.

## Bringing a drawing alive

Where to cut, what to draw under the cut, numbers and a whole example: `bonekit guide cut`.

A person has made a drawing, in `drawing.svg`, and asks in their own words that it walks, waves, blinks or moves. There is no `character.toml` yet. The drawing is the person's work and stays as it is; you add what moves it. The style, the counts and the five layers of this guide do not apply, so ignore the hint `flat`.

**Decide what it is**, by what is drawn and what was asked:

| It is | `kind` in `[character]` | Moves |
|---|---|---|
| a figure with legs that walks, jumps or fights | none, a game character | `[idle]` and `[walk]` are written for it, all others are built in |
| a figure or a thing that stands in its place and has something to say | `"mascot"` | `[idle]`, and two to four clips such as `[clip.wave]`, `[clip.hop]` |
| a switch, a loader, an icon, a button of a page | `"ui"` | what it answers with, in `[on]` and `[clip.name]` |

`bonekit guide cut` has a whole `character.toml` of both kinds to begin with; for a thing of a page read `bonekit guide ui`. Look into `bonekit guide data` and `bonekit guide movement`, which are long, only for a name that is missing there. Do not call `bonekit new`: write `character.toml` yourself.

**Keep the drawing.** Every shape, curve and colour stays, with its id, in its order. Change `drawing.svg` only with small edits, never by writing the file anew, and only for this:

- **Group what moves together** into `<g id="...">` with plain names such as `body`, `head`, `leg_near`. A part of `[parts]` is one such group, or one shape with an id. Every shape has to lie in a part: one that lies in none is not seen while the thing moves.
- **Cut a shape that has to be more than one part**, such as a body with its legs in one path. Cut a leg off high inside of the body, two or three times as wide as the leg above the place where it comes out, and let both pieces overlap there, so that no step shows at the hip in any pose. The new edge lies inside of the other piece, in the same colour; the edge that is seen keeps its own points.
- **What a moving part uncovers** is closed below it, in the colour that belongs there.
- **Give the far one of two legs or arms of the same colour a slight dark tint**, `tint = [0.88, 0.88, 0.92, 1]` in its line of `[parts]`, only where the two cannot be told apart when they cross.
- **A game character faces right in the file.** If the drawing faces left, put all of it into one group with `transform="matrix(-1 0 0 1 <width> 0)"`, where the width is that of the `viewBox`. The editor goes on showing it facing left, so do not say to the person that it faces or walks the other way. A mascot and a component stay as they are drawn.

**Choose what bends.**

- Bend a leg only where its edge runs smoothly, never in the notch above a foot or a paw, and keep the foot stiff. A short leg needs no knee that shows: keep `lift` at about a tenth of the leg that is seen, and `roll` at 6 or less, or the knee pushes a bump out of the outline below the hip. Set `run_roll = 12` in every line of `[legs]` as well: the usual one is for a foot that bends, and the tip of a stiff one digs into the ground in a run.
- A small stiff thing, such as a tuft, a hat, a beak or a parcel, turns on one bone or goes with what carries it. It never bends, and it is no chain. Only what is long and soft is one: a tail, long ears, a scarf.
- **What is drawn on a shape goes with that shape.** Where head and body are one piece, the eyes, the mouth and the belly are carried by the bone that carries the piece. On a bone of their own they slide over its edge in a run or a strike, even if the walk looks right.
- A hand that holds something stays at it. If the thing is held in front of the body, the arms go with it.
- What belongs to the ground stays there: a shadow, or the light that a lamp throws. When its lamp moves, the light turns with the lamp a little and never goes below the ground.
- Lines that are open and cross each other stay whole. Group them by what they show, and move the groups.

**The movement that was asked for comes first**, and gets most of the care. For a wave, a nod, a cheer and the like begin with [`bonekit move`](#ready-made-movements) and change what it wrote until it belongs to this drawing. Then a calm `[idle]`, in which it breathes and stands as it was drawn: at its beginning nobody may see a difference to the drawing. In a walk the foot on the ground stands still on it, the steps are as long as the legs allow, and the body goes up and down a little, once for each step.

**Look, in this order**, with `bonekit look`:

1. `--joints`: every joint lies inside of what it moves, and the picture is still the drawing.
2. the movement that was asked for, with `--moments 8`: feet that slide or sink, a step or a gap at the hips, a tuft that folds, an edge of a cut that shows, two legs that melt into one, light below the ground. Mend what you see and look at it again.
3. `check`, until it finds no mistakes. A hint about the style of the drawing is no reason to change it.

Two or three rounds are enough. Say at the end in one or two sentences what it is now and what it does, and name nothing that you have not looked at.

## The program

```sh
bonekit new hero                                  # a new folder from the smallest example
bonekit new pip --mascot                          # the same for a mascot
bonekit new light --switch                        # a drawn switch for a web page, or --loader
bonekit check hero                                # only looks for mistakes and oversights
bonekit build hero -o mygame/characters
bonekit build hero villain -o mygame/characters   # several at once
bonekit watch hero -o mygame/characters           # builds again whenever the drawing or the data is saved
bonekit look hero -o hero.png                     # every movement as one picture, without Godot
bonekit text hero "Buy now" --id label --at 120,56 --size 24   # words in the drawing, see Words in a drawing
bonekit move hero wave                            # a ready-made movement, see Ready-made movements
bonekit guide                                     # how to make a good character, for agents and for people
bonekit mcp                                       # connects an agent, see With an AI agent
```

`-o` takes a folder, or a file name that ends in `.bonekit`. Without it, the result goes into the folder of the character. The character gets its name from that folder.

Godot has to import a character file after it changes. An open editor does that by itself within about a second. Without one, run `godot --headless --path mygame --import`, because a game that is started from the command line uses the last import.

### Mistakes and hints

A **mistake** stops a build. Each is shown with its file, its line and what would be right, and all of them at once:

```
error: hero/character.toml:44: [walk] hesd: no such bone, chain, leg, part or face value; there is "head"
```

A **hint** stops nothing. `bonekit check` shows it when something can be built and still looks like an oversight:

- something sinks deep into the ground in a clip, or nothing moves in a clip of your own;
- a part comes and goes by its opacity in one clip, and nothing hides it in the others, such as a red copy of the body. Then it is seen in all of them. Write `"body_red.opacity" = 0` into `[rest]`;
- a clip that is no attack has `active`, `hit` or `combo`. They do nothing there. Write the clip as [an attack](#attacks), or leave them out. `bonekit build` shows this hint too;
- a part comes off the body in a clip although the two touch in the drawing, such as a head that leaves its neck. You get one hint for each joint, about the clip and the second with the largest gap. Look at that clip and make the movement smaller, or let the parts overlap more. If a part is meant to fly off, [write `loose = true`](#what-is-in-charactertoml);
- a part is drawn across its bones instead of along them, a joint lies far from what it turns, or a chain lies beside its drawing;
- large parts are one flat shape each;
- paths of the drawing are those of an example or of the template;
- [words](#words-in-a-drawing) say something else than their letters show, because somebody changed only the attribute;
- a [drawn thing](#a-drawn-switch-a-loader-an-icon) reaches past its `box` while nothing plays, so it does not fit its element.

A hint can be wrong. You know better what you meant.

Programs read the same with `--json`, for `check` and `build`. It prints one object, also for several folders. `line` is `null` when a whole file is meant, and `build` adds `built`, the files it wrote:

```json
{
  "ok": false,
  "problems": [{ "file": "hero/character.toml", "line": 44, "text": "[walk] hesd: no such bone, chain, leg, part or face value; there is \"head\"" }],
  "hints": []
}
```

Every hint also says what it is about, so that a program does not have to read it out of the text:

```json
{ "file": "hero/character.toml", "line": 52, "text": "[clip.lift]: what hangs on head (head) comes off …", "code": "comes-off", "clip": "lift", "part": ["head"] }
```

`clip` is `null` when no clip is meant. `part` is a list, because some hints are about several parts, and it is empty when no part is meant. A `code` in this table keeps its name; new ones may come:

| Code | What it points at |
|---|---|
| `sinks-into-ground` | Something sinks deep into the ground in a clip |
| `nothing-moves` | Nothing moves in a clip of your own |
| `seen-everywhere` | A part comes and goes in one clip, and is seen in every other |
| `comes-off` | A part comes off the body in a clip |
| `still-smiles` | The mouth smiles all through a clip that is called angry, sad or hurt |
| `lid-too-short` | The lids leave a part of the eye open when it is shut |
| `never-hits` | A clip that is no attack says when or where it hits |
| `across-bones` | A part is drawn across its bones |
| `beside-bones` | The bones of a part lie beside its drawing |
| `joint-outside` | A joint lies far from what it turns |
| `flat` | Large parts are one flat shape each. Right for a character of a game; a mascot may be flat on purpose |
| `outline` | A drawn thing of a page, `kind = "ui"`, has outlines, which [make it look old](#a-drawn-switch-a-loader-an-icon) |
| `gradient` | A drawn thing of a page has gradients |
| `many-colours` | A drawn thing of a page has more than eight colours |
| `copied-drawing` | Paths are those of an example or of the template |
| `past-box` | A drawn thing reaches past its box while nothing plays |
| `empty-state` | Nothing is in a [state](#states-that-last) |
| `unknown-state` | The name of a state looks like one that a button switches, and is none |
| `covered-state` | `[state.press]` moves only what the later `[state.hover]` moves, so a mouse never shows it |
| `same-ends` | A [value](#follow-a-number) moves through a clip that ends as it begins, such as one that repeats, so 0 and 1 are the same picture |
| `covered-value` | A state or a later value moves everything that a value moves, so its number is not seen meanwhile |
| `unknown-value` | The name of a value looks like `scroll`, and is not |

Mistakes have no code.

`drawn` says how much is drawn in each character that can be built: `folder`, `shapes` and `colours` of the whole drawing, and the same for every part of `[parts]` in `parts`, by `name`. Shapes are the elements that draw, cut or repeat something, such as `<path>`, `<circle>` and `<use>`. Colours are the different values of `fill`, `stroke` and `stop-color`. A part counts with everything it refers to, such as a gradient, so what two parts share counts in both.

The exit code is 0 when everything is fine, also with hints, 1 for mistakes in a character, and 2 when the command itself is wrong.

### Seeing changes at once

1. In one terminal: `bonekit watch hero -o mygame/characters`. It reports mistakes and goes on, and the last good result stays in use. Ctrl+C stops it.
2. In another terminal, open the preview: `godot --path mygame res://addons/bonekit/preview.tscn`. Arrows, Shift, space and X control the character, G blocks, T stuns it, C hurts it, V makes it fall and get up, B plays its own clips, M switches [reduced motion](#reduced-motion), Tab shows the next character. It reads the character again about a second after the file changes.

The preview belongs to the addon, so it works in any project. For one file only, inside the project or not, add `-- /path/to/hero.bonekit`. The editor sees a file that is built for the very first time only when its window comes to the front.

### Looking at it

`bonekit look` paints the character as a game shows it: hair swings, feet stand, slashes appear. It needs no Godot, no window and no graphics card, and is done in half a second or less. Checks hold its pictures equal to those of Godot.

```sh
bonekit look hero -o hero.png                                              # as drawn, and every clip once
bonekit look hero --clip attack --moments 12 -o attack.png                 # one clip from beginning to end
bonekit look hero --clip walk,run,attack -o clips.png                      # several clips, each in its row
bonekit look hero --clip walk --moments 1 --size 900 --joints -o walk.png  # large, with the names of the joints
```

![Kirana, every clip once, and her attack moment by moment](media/agent-look.png)

| | |
|---|---|
| `--clip` | The clip to show, moment by moment, or up to four with commas between them. Each then has a row of its own. `state.on` is a [state](#states-that-last), and `follow` shows what [follows the pointer](#follow-the-pointer), in up to eight directions. Without it every clip shows the moment that tells most, for example where a strike hits, and every state how it holds. `value.volume` shows a [value](#follow-a-number) at numbers from 0 to 1, side by side |
| `--moments` | How many moments of the clip, 8 without it and at most 50. With 1 it is the moment that tells most. Of several clips 5 each, or fewer. Of `walk` and `run` they show one round of steps |
| `--size` | Px of each moment, 320 without it, from 100 to 1000 |
| `--joints` | A pin with its name on every joint, and a ruler in the units of `drawing.svg` |
| `--left` | The character faces left |

Every moment has its clip and its second above it, and all moments of a clip have the same scale. Below the moments of a single clip stands a row with the face large, if the character has a face that is small among them. The thin line is the ground. A sheet of several clips stays within 1,600 px on each side, because most agents see a larger one shrunk; `bonekit look` refuses what does not fit and says what would.

It also says in words what the picture shows: whether the character stands on the ground or reaches below it, which feet are lifted and how far, which parts are hidden, how much is seen of what fades, and which effects show. With `--joints` it adds the place of every joint in the units of `drawing.svg`, which helps to place a slash or a hit area. Without `-o` it says only the words. The [hints](#mistakes-and-hints) of `bonekit check` stand at the end. With a picture of clips a few questions come last, for an agent to answer from what it sees before it goes on. `bonekit look --help` lists everything.

### Looking at a film

A folder with `drawing.svg` and no `character.toml` is just a drawing: nothing moves yet. `bonekit look` paints it whole and `bonekit check` names what in it cannot be shown. With `--part tail` it paints the part with that id large and what lies around it, of a character too, as the file has it.

Give `bonekit look` an `.mp4` or `.mov` film instead of a folder, and it paints moments of the film with their seconds. An agent can look at that, and at your clip in the same form. How a movement is made from it: [A movement from a film](#a-movement-from-a-film).

```sh
bonekit look jump.mp4 --moments 16 -o film.png                          # the whole film
bonekit look jump.mp4 --from 0.3 --to 0.7 --moments 12 -o middle.png    # the part that matters, closer
```

| | |
|---|---|
| `--from`, `--to` | Seconds of the film. Without them it is the whole film, which may then be 10 s long. Of a longer film, name a part of at most 10 s |
| `--moments` | How many moments, 8 without it and at most 50 |
| `--size` | Px of the longer side of each moment, 320 without it, from 100 to 1000 |

- It reads H.264 and H.265, which nearly every phone and camera makes, up to 4K. It honours how the phone was held and what was cut off on the phone.
- It does not read WebM, GIF, AV1, VP9 or ProRes, and no film that a recorder stored in many small pieces. The message says so; export the film once more as an ordinary MP4. The colours of HDR films look pale, and it says that too if the film names it.
- The film stays on your computer. It is read by `bonekit` itself, and no other program is started. What an agent looks at is the sheet, and that goes to the maker of the agent.
- Best are films from the side, with one figure, the whole body in view, a still camera and one movement.

### Words in a drawing

`bonekit text` puts words into `drawing.svg`, and changes those that it wrote:

```sh
bonekit text button "Buy now" --id label --at 120,56 --align center --size 24 --font Fredoka --weight 600 --fill "#FFFFFF"
bonekit text button "Sold out" --id label              # other words in the same place
bonekit text button --id label --size 20               # the same words, smaller
```

Every letter becomes a shape of its own, so a page, a game and every drawing program shows the words as you see them, without the font. The group around them remembers in `data-` attributes what they say and how. It is an ordinary group otherwise: put it into a part, turn it, colour it, let it move. When the words are written again, all of that stays, also what a single letter has of its own, such as another colour, as long as that letter is still there.

| | |
|---|---|
| `--id` | Its name. With the name of words that are there, they are changed, and what you leave out stays as it was |
| `--at` | `x,y` in the units of the drawing: the line on which the letters of the first line stand, and what `--align` says of it. New words need it |
| `--size` | Of the font, in the units of the drawing. Capitals are about 0.7 of it high. New words need it |
| `--align` | `left`, `center` or `right`: what of each line is at x |
| `--font` | `Inter`, `Fredoka`, `Nunito`, `Space Grotesk`, `Fraunces`, `Caveat`, `Bangers` or `JetBrains Mono`. They are inside the program |
| `--weight` | 400 is usual, 700 is bold. The nearest that the font has is taken |
| `--spacing` | More room between the letters, or less |
| `--fill` | The colour |
| `--into` | The group that new words go into. In a character or a component this has to be a part, or they are not built |
| `--anew` | Writes them also where that loses something that was changed by hand |

- `\n` in the words begins a new line. Lines do not break by themselves.
- The answer says where the words lie, such as `x 75.2 to 164.6, y 38.5 to 56.3`, so you can see whether they fit.
- If somebody moved a point of a letter, or a letter with a look of its own would go, nothing is written, and it says so. `--anew` writes all the same.
- The fonts have the letters of nearly every language that is written in Latin letters, and some have Cyrillic and Greek. They have no Arabic, Chinese, Japanese or emoji; then nothing is written, and it says which letters are missing.
- Words that were drawn as paths, by hand or by an agent, are shapes and stay shapes.
- The fonts are under the [SIL Open Font License](https://openfontlicense.org). What you draw with them is yours, and the licence does not reach it.

### With an AI agent

Tell the agent to run `bonekit guide` first and to follow it. It gets the way of working, nine recipes, one for each kind of wish, and twelve topics to look up: `drawing`, `data`, `movement`, `game`, `mascot`, `button`, `take`, `ui`, `follow`, `picture` and `alive`, which are parts of this guide, and `example`, the two files of Jalak. `bonekit look examples -o examples.png` writes a picture of five finished characters, and of the finished things for a page below them, so that it sees the finish that is expected.

`bonekit new` puts an `AGENTS.md` into the new folder. Most agents read a file of that name by themselves, and its few lines send them to the guide. In the folder of a mascot they also say that it is one. The build does not look at it; delete it if you like.

**Connecting it.** An agent that speaks the Model Context Protocol can be given eight tools instead: `guide`, `new`, `check`, `look`, `move`, `recolor`, `text` and `build`. They do what the commands of these names do, and `look` hands over the picture itself. The [README](../README.md#with-an-ai-agent) says what to enter for Claude Code and opencode, and `bonekit mcp --help` has the form that many other programs use.

- The tools work in one folder and nowhere else: the one in which the server starts, or the one you name, `bonekit mcp /path/to/project`. Paths and links that lead out are refused. A whole home folder is refused too.
- Where that folder is itself the folder of a character, as in the chat of the editor, there is only this one: `new` is refused, and so are the other tools for another one.
- They use no network and start no other program. They read `drawing.svg`, `character.toml` and films that lie in the folder, and write only new character folders, `.bonekit` files, with `text` words into `drawing.svg`, with `move` a clip into `character.toml`, and with `recolor` a colour for one clip into both.
- The agent writes the two files with its own tools. One that cannot write files needs another program around it.

You can work on the same character meanwhile. The [editor](#the-editor) shows every change of the agent within a moment, marks it, and copies what you point at as a line for the agent, see [Working with another agent](#working-with-another-agent).

## The editor

A program of its own that plays a character without Godot, and in which you set its joints, its poses and their timing by dragging.

![The editor with Kirana](media/editor.webp)

It is on the [releases page](https://github.com/mangerik/bonekit/releases): a `.dmg` for Macs, one for Apple silicon and one for Intel, in which you drag the editor to Applications, an installer for Windows, and a `.deb` and a `.tar.gz` for Linux, see [The editor on Linux](#the-editor-on-linux). The files for Macs with Intel and for Windows are an alpha: they start on test machines. One person has opened the editor on a real computer with Windows 10; nobody has tried them on a real Mac with Intel yet. To build it yourself you need Rust 1.95 or newer: `cargo install --path editor`, and `cargo install --path crates/cli` for the tools that an agent in it gets. Then open a character folder:

```sh
bonekit-editor hero
```

The first time without a name, or with a folder that holds several characters, it begins with the start screen: a blank canvas, and the pictures of the characters. Press one to open it. Later it opens again what was open last. The very first start has a [welcome](#the-welcome) before all of this.

![The characters of a folder](media/editor-start.webp)

**Blank canvas**, the first thing on it, opens an empty drawing at once, without a question. The key N does the same. [Drawing in the editor](#drawing-in-the-editor) says what you can do there. *Open a drawing* below it takes an SVG, or a PNG with flat colours, which is traced into shapes. You work on a copy, and the file you chose stays as it is.

**The field beside it** makes something new from words, if you have an agent on your computer: say what it is, choose whether it is for a game, a [mascot](#a-mascot) or a [UI component](#a-drawn-switch-a-loader-an-icon), such as a switch or a loader, give it a name, press *Make it*, and watch. Without an agent a button stands there that leads to the [settings](#settings), where you connect one. [Talking with your agent](#talking-with-your-agent) says what an agent is.

**The gallery** below them has pieces to take and make your own, from us and from other people. [How it works, and how to share yours](#the-gallery).

**While it is being made** the stage is empty but for a blue line, and so are the lists and the timeline. Each part and each move appears there when your agent has written it, and when the agent is done you see all of it. If it stops or cannot go on before anything was drawn, the stage says so and offers *Try again*, which sends the same words once more. You can close the window in the middle: what was drawn by then comes back, with *Try again*, which sends your words and pictures once more, and *Keep it as it is*. What you keep stays as it is, also when it does not move yet: press the count of mistakes at the top to read what is missing, or ask your agent in the chat to go on.

The one that was opened last comes first. A character walks while the pointer is on it. On the left are the folders you used before, and below them your agent and the settings. New characters and changes appear by themselves, also those an agent makes meanwhile. The house at the left of the tabs leads back. You can also drop folders, a drawing or a finished `.bonekit` file on the window.

**The first start.** The system may ask once:

- macOS says that the app comes from the internet. Press *Open*.
- Windows may say "Windows protected your PC", because the installer is not signed. Press *More info*, then *Run anyway*.
- Linux asks nothing.

| What you see | What it is |
|---|---|
| The row of tabs | The start screen and every character that is open. [More about them](#several-characters-at-once) |
| At the top | The character and its folder, with a list to open another one. The modes: *Draw*, *Watch*, *Joints* and *Pose*. What `bonekit check` says and whether it is saved: how many mistakes there are, or hints, which you can press to read. Then what happens to the file: save, the line for an agent, the game |
| On the left | While you draw, the [layers](#drawing-in-the-editor). Otherwise every clip, with a small picture of your character in it. The picture follows every change. Press a clip to play it; its length stands beside the pointer. Groups fold when you press their heading. Below them are the bones, each under the one it hangs on. A blue dot marks what another program has changed |
| In the middle | The character as Godot draws it, with swinging hair, steps, blinks and slashes. A bone that only carries an effect, such as a flame, is a small dot without a line. The bar at its left has the tools for what you are doing: facing left and one-shots on the move while you watch, the limbs, the face and the key while you pose. Where the pointer is in `drawing.svg` stands at the lower right, and the keys that help at the lower left |
| The bar at its upper right | Switches for the bones, the area that an attack hits, and a grid in the units of `drawing.svg`. The eye, *Shown on the stage*, has the rest: the box that touches walls, the ground, the pose of the key before, rulers, a sky with grass in place of the plain sheet, the [pointers of your agent](#talking-with-your-agent), and the small pictures of the clips on the left. An area that hits right now is filled |
| Below them | The timeline of the clip, with its names below the left column. Each row is one channel with its value, in groups that fold: the body, each arm, the legs, hair and cloth, the face, and what is shown. Pictures of an effect stand below them. Filled diamonds are keys from your `character.toml`, hollow ones come with the body type. Waves have a line and no keys. Red is the time in which an attack hits. While you draw it is away |
| On the right | One column with two pages. *Design* has the numbers and colours of what you have in hand, *Chat* the conversation with [your agent](#talking-with-your-agent). The field for a message stays below both. The last button at the top hides the column and brings it back |

| Mouse and keys | |
|---|---|
| `1`, `2`, `3`, `4` | Draw, Watch, Joints, Pose. With a drawing for a web page *Try* is 2, and those after it are one higher |
| Space | Plays and pauses |
| Left and right arrow | One frame back or on |
| Up and down arrow | The clip before or after |
| Dragging on the seconds | Goes to that moment |
| Wheel, `+` and `-` | Zooms. Dragging beside the character moves the view, `0` or a double click shows the whole character again |
| B, L, M, S | Bones, and while watching facing left, one-shots on the move, slow motion |
| Dragging the line above the timeline | More room for the movement or for the character |

The editor looks at the files all the time. Save the drawing or `character.toml` in another program and the stage shows it a moment later; nothing has to be started again. Mistakes are counted at the top, with a red dot, and shown with their lines on the stage. The last good result stays in view.

### Adding a movement

*Add a movement* stands above the clips on the left, and above the layers while something is only a drawing. It opens a wall on which your own character plays each [ready-made movement](#ready-made-movements) that it can make. No agent and no command line is needed.

- **Press one** and the character has it: the wall goes, and the movement plays on the stage. That is one step, so Ctrl+Z takes it away.
- **Which arm, how large and how fast** stands under *Design* at the right. These choices are there as long as no key of the movement was changed. Turn a limb in *Pose* and they go, and your change stays.
- **A character of a game** sees first what it has already: walk, run, jump, strike, get hurt, fall and get up. Press one of these to look at it.
- **Just a drawing**, your own or one from another program, moves with the first press. It gets a `character.toml` in which everything goes along with its body. In `drawing.svg` shapes without a name are put into groups or get a name; how they look stays.
- **Show me the arm** is there when no arm is known. Press the arm on the drawing, and a second one if there is one. If a hand or a sleeve is a shape of its own, press it too. The dot is the place where the arm turns: it is found for you, and you pull it if it lies wrong. Then *Done*, and what needs an arm works too. An arm has to be a shape of its own: one that is drawn in one piece with the body cannot turn.
- **Show me the face** is there when nobody knows where the face is. Press one eye, then the other: what is drawn in an eye, and the brow above it, comes along. Then press the mouth, or the place where one belongs if none is drawn; *It has no mouth* finds that place for you. The character looks as before, and if that cannot be, nothing is changed and the editor says so. After *Done* the character can be angry, laugh, sneeze and be dizzy, each with the mouth that it needs. Eyes and mouth have to be shapes of their own. *It has no face* is for a bell or a cup: it gets dizzy, which the stars say alone.

What does not fit is named below with its reason. On a computer without a graphics card, or with [less motion](#settings), only the one that you point at plays. Tab goes from card to card, and Enter takes one.

### Drawing in the editor

Press *Blank canvas* on the start screen, or **Draw**, the key 1, while a character, a mascot or a component is open. What you draw is `drawing.svg`, a normal SVG that other drawing programs open too.

![A shape in hand on the canvas, its points, and its numbers at the right](media/editor-draw.webp)

| Take | and it |
|---|---|
| *Rectangle* (R), *Ellipse* (O), *Line* (L) or *Polygon* (G), at the left of the canvas | Pull, and there is the shape. Shift gives even sides, or a straight line |
| *Pen* (P) | A click sets a corner, a pull sets a point with a curve. A click on the first point closes the shape, Enter or Escape ends the line open. Undo takes back one point at a time |
| *Pencil* (N) | Draw as on paper. The stroke becomes a calm line with few points, which you can go on changing |
| *Points* (A), or a double click on a shape | Its points show. Pull one, or several at once with Shift or a frame. A press on the line sets a new one, Delete takes one out. The two small ones beside a point bend the curve, with Alt each alone. A double click makes a corner of a smooth point, or the other way round |
| *Text* (T) | A press puts words there, and you type them on the canvas. Enter begins a new line, Escape or a press beside them ends it. A press on words that are there, or a double click with *Select*, writes them again. They can have 2000 letters; of a longer text that you paste, the editor says that the rest is left out |
| *Select* (V), and a shape | Moves it. The points around it change its size, and Shift keeps the proportion. The round one above turns it. A line has a point at each end |
| Shift and a click, or a frame pulled around several | They are moved together. Ctrl+G, on a Mac Cmd+G, makes one group of them, with Shift it is taken apart |
| A double click on a group | You are in the group, and take one shape of it. Escape leads out again |
| The arrow keys | One unit, with Shift ten |

At the right, *Design* has the same as numbers: place, size and turn, how round the corners of a rectangle are, and the opacity of a shape or a group. Below them stand the fill and the stroke, with the colours that the drawing has already as dots, a field to pick another, and a line for its code, such as `#0B9D6C`. A colour that stands once in `<style>` at the top of the file keeps its name: change it, and all that has it changes along, or press *Change it only here*.

- **Round corners** can be pulled too: with a rectangle in hand and the pointer over it, a small round handle shows inside of each corner. All four change together, or only the one you pull while you hold Alt. Where Alt moves the whole window, as on some Linux desktops, use the button beside the number: it gives each corner its own, from the one at the top left and clockwise. A rectangle with different corners is written as a path and can still be changed in the same way, also one that Figma, Illustrator or Inkscape wrote as a path.
- **A group with opacity** fades as one thing: what its shapes cover stays covered. Only in a character do its parts show through each other, because each moves by itself; the panel says so then.
- **A gradient** instead of one colour: press *Straight* or *Round* beside *Fill* or *Stroke*. Its two ends are pulled on the stage, with Shift in steps of 45 degrees. A press on the bar adds a colour, which is pulled along it or taken away with Delete. Those from Figma, Illustrator and Inkscape can be changed in the same way. If two shapes share one, only the one in your hand changes.
- **A line** has flat, round or square ends, and pointed, round or cut corners, below its width. *Dashes* cut it: the first number is how long they are, the second how long the gaps between them. With round ends and a length of 0 they are dots.
- **Several shapes at once** share their numbers and colours, and where they differ it says *Mixed*: what you type then goes to all of them. *Arrange* brings them to one side or to the middle, and with three or more it makes the gaps between them even.
- **One shape out of several.** *Join* makes one of all of them, *Subtract* cuts the others out of the one at the back, and *Intersect* leaves only what all of them cover. Curves stay curves, so the new shape has few points and can be changed at them. After *Join* and *Intersect* it has the name and the colours of the shape in front, after *Subtract* those of the one at the back. Parts that the character moves each on its own are not joined, and the editor says so. If there are so many shapes that it would take too long, it says so and changes nothing: take fewer of them at a time.

**Words** are one thing in the layers, called by what they say. *Design* has what they say, their font, each name in its own letters, their size, weight and spacing, and to which side they stand. Eight fonts are inside the editor: Inter, Fredoka, Nunito, Space Grotesk, Fraunces, Caveat, Bangers and JetBrains Mono. Every letter is a shape in the file, so a web page, a game and other drawing programs show the words without the font, see [Words in a drawing](#words-in-a-drawing).

- **They can always be written again**, also after they were moved, turned, put into a part that moves, or given a colour, a gradient, a stroke or dashes. All of that stays, and so do the joints and the movements.
- **One letter with a look of its own**, such as another colour, keeps it while you type around it. If that letter goes, the editor asks before its look is lost. It asks too when somebody has moved a point of a letter, because writing the words again draws every letter new.
- **Join, Subtract and Intersect** make one shape of words, and *Make plain shapes* makes a group of ordinary ones. Nobody can type them any more after that, so the first three ask before they do it. Undo brings the words back.
- **A font that is not there**, because somebody else wrote the words with it, changes nothing: the words show as before. To write them again, choose another font.
- **Letters that a font does not have** are left out, and the editor says which. None of the eight has Arabic, Chinese, Japanese or emoji.
- **Words that were drawn as shapes**, by an older agent or by another program, stay shapes.

The **layers** are at the left, each with a small picture. The top one lies in front. Pull a layer to another place or into a group, press the eye to hide it, or the lock so that no click on the canvas takes it. A double click gives it another name. Copy, paste, duplicate, delete, and to the front and back work with the usual keys; *Settings > Shortcuts* has all of them. Everything can be undone.

**Ask your agent for one part.** Choose one part or several, press the button with the sparks beside them, or Ctrl+K, on a Mac Cmd+K, and write what should change, such as *make the tail fluffier*. The field for messages at the right does the same. A blue line runs around what the agent has, and you go on drawing everywhere else; only that part stays as it is until the agent is done. The answer comes to the same place, before and after beside each other:

- **Keep** ends it. **Take back** takes only this answer out again, also later, and what you have drawn since stays. **Ask again** opens the field with your words once more, and the first answer goes when you send it. Hold *Before* down to see it on the canvas.
- **You see it drawn.** Each time the agent has written something, its pointer goes along the line of a new or changed shape, and then the colour comes, in three seconds at most. One press on the canvas shows all of it at once, and nothing of it is in your drawing before the agent is done. *Agent at work* under the eye switches it off, see [Seeing it at work](#talking-with-your-agent).
- **Your hand comes first.** What you change meanwhile stays, also if the agent writes the whole file anew. If it has changed something that you did not ask for, the answer says so. An answer that breaks the drawing is not taken.
- **With nothing chosen** you ask for something new, such as *draw a hat*, or for all of the drawing.
- **Undo** takes the whole answer back in one step.

![The new tail of the agent beside the old one, while an ear is in hand](media/editor-ask.webp)

**Make it move.** Press *Make it move* below a drawing that does not move yet, and say how, such as *make it walk*. The same words in the field for messages do it too, in every language, and you need not say what it is. Your agent gets all of the drawing for about two minutes and says what it is at; you can look around, zoom and press *Stop*. Then the thing moves on the canvas, facing the way you drew it:

- **The card** in the chat shows your drawing and the thing that moves. Press either of them to see it large. **Take back** gives you the drawing alone again, exactly as it was.
- **What it has become** stands at the top left: a game character, a mascot or a UI component. Press it to choose another one, and your agent makes that of it.
- **A game character has more moves** than the one you asked for. The card names those that nobody has looked at yet: press them in the list at the left before you use them.
- **Your drawing stays yours.** The agent cuts it into parts, but at rest it looks as before. If more than a hundredth of it looks different, the card says so and marks where.
- **Go on afterwards** as before: draw on it, ask for one part, or ask for another movement. What you add lies in no part yet and is seen only in *Draw* until it does; the editor says so.

![A drawn dog that walks, and the card with the drawing and the thing that moves](media/editor-alive.webp)

A drawing of dark lines, which could hardly be seen on the dark canvas, gets a light ground by itself. The sun at the top right changes it.

- **A new drawing gets its name when you save it.** It becomes a folder with `drawing.svg` in it. Without a `character.toml` it is only a drawing, so *Watch*, *Joints* and *Pose* wait until it has one. *Make it move* gives it one.
- **Only what you touch changes in the file.** Every other shape, comment and attribute stays as it was, byte for byte.
- **A rectangle or an ellipse becomes a free shape** when you pull its points. The editor says so once. A shape from Inkscape, Figma or Affinity can be changed at its points in the same way.
- **What Bonekit cannot show**, such as a blur, stays in the file. A red sign at the layer says what it is.
- **A character goes on moving.** Its parts are groups with names, see [the rules](#rules-for-drawingsvg). The editor refuses a change after which it could not be built, such as deleting its head, and says why. A new shape goes into the group that you have in hand; in none it would not move along, and the editor says so. Whoever moves a part away from its joint moves the joint after it in [*Joints*](#setting-the-joints).
- **Drawn once, used twice.** Many characters have one drawing for both legs, arms or eyes. The far one is shown a little quieter. Pressing it takes the original in hand, and a change is seen at both.
- **Closed lids, other mouths and slashes** lie in the same drawing, but would cover the character. Their layers are at the end of the list, in the group *Not shown now*, and one is shown when you press it.
- **After a crash** the next start brings back what was not saved.

### UI components in the editor

![The nineteen components on the start screen](media/editor-components.webp)

The start screen shows the [nineteen finished components](#finished-ones-to-take), from a switch to a button with somebody behind it. They stand in one row, and *All 19* shows the others. Under the pointer each does what it does in a page. Press one: the editor makes a folder of your own from it, beside your characters, and opens it. If you have no folder yet, that is `Bonekit` in your home folder; the place stands beside the title while the pointer is on a component. You change your copy, never ours, and the next one of the same kind gets a folder of its own as soon as you have changed the first.

**One of your own.** *Make your own*, the last tile, leads to the field for words with *UI component* chosen: say what it should be, "a switch with a cat that falls asleep when it is off", and your [agent](#talking-with-your-agent) draws it. It begins with the finished one that is nearest to your words. One that you took can be changed in the same way, in the chat beside it.

![A slider that is being tried](media/editor-try.webp)

**Try** is the mode in which everything with `kind = "ui"` opens, also of what you or your agent have drawn. The drawing answers your mouse as it does in a page: it hovers, is pressed, switches on and off, looks at the pointer, and a slider is pulled. The bar above it names what this drawing has, and nothing else:

- its states, such as *Hover*, *On* or *Busy*. Press one to hold it, and again to let it go,
- what its file answers, such as *Click* or *Comes into view*,
- its values, such as how far a download is, to pull,
- *Light* and *Dark*, the ground of the page behind it.

A drawing that waits behind a button of the page, as `button` does, is shown with a button in front.

**Its colours** stand as dots at the left of the stage. Press one and choose: in the field, with one of the colours that the finished components have, or by typing it, such as `#0B9D6C`. All that has this colour changes with it. A pull is one step to undo, and *Save* writes only the colour into `drawing.svg`. The round arrow below the dots, which is there once a colour was changed, brings back the original ones: those of the finished component, also days later, or for a drawing of your own those it had when you opened it. *Put it in a web page* takes the colours that you see. The dots are the colours that stand once in `<style>` at the top of the drawing, as `.on { fill: #0B9D6C }`; a colour that is written at a shape belongs to that shape and has no dot.

**The words on a button** that somebody looks over stand on the stage as they will in the page. Type yours at the lower left; until then they are those of `use.html`, or the name.

**Put it in a web page** writes the folder `web` into the folder of the character and opens it in your browser. In it is everything that a page needs: the `.bonekit` file, `bonekit.js` and `bonekit.wasm`, `drawn.css`, the licences, and an `index.html` with the real control in it. Nothing else has to be fetched. The window shows the lines for a page of your own, with a button that copies them. After a change press it again: the drawing and the player are written anew, while an `index.html` and a `drawn.css` that are there stay as you left them. For your site, upload what is in `web`.

The browser gets the page from the editor itself, at an address that begins with `http://127.0.0.1:`. Only this computer reaches it, it hands out only the files in `web`, and it ends with the editor. A double click on `index.html` shows no drawing, because browsers let no page load such files from the disk.

The same button puts a [mascot](#a-mascot) into a page, with a button for each of its clips.

### The editor on Linux

It needs a 64-bit Intel or AMD processor, glibc 2.35 or newer (Ubuntu 22.04, Debian 12), X11 or Wayland, and a graphics driver with Vulkan or OpenGL.

**On Ubuntu and Debian**, fetch `bonekit-editor-linux-x64.deb` and install it from the folder in which it lies:

```sh
sudo apt install ./bonekit-editor-linux-x64.deb
```

To remove it: `sudo apt remove bonekit-editor`.

**On another distribution**, fetch `bonekit-editor-linux-x64.tar.gz`, unpack it and start `install.sh` in it, without `sudo`:

```sh
tar -xzf bonekit-editor-linux-x64.tar.gz
bonekit-editor-linux-x64/install.sh
```

It installs the editor for you alone, inside `~/.local`, and writes over no file of yours. The unpacked folder is not needed after that. To remove it: `~/.local/lib/bonekit-editor/uninstall.sh`. Without `install.sh` the editor also starts from the unpacked folder, but is not in the application menu.

Either way *Bonekit Editor* is in the application menu, and the commands `bonekit-editor` and `bonekit` are there for a terminal. A newer version is installed in the same way over the older one, or by the editor itself, see [New versions](#new-versions). Your characters and your settings stay when you remove it. The settings are in `~/.config/bonekit-editor`, and those of Bonekit AI in `~/.config/bonekit-ai` and `~/.local/share/bonekit-ai`. If you signed in to Bonekit AI, sign out in the settings first, or the sign-in stays as well.

### The welcome

Started for the first time without a name, the editor welcomes you with five of the example characters. Move the pointer and they look at it, press one and it does something.

![The welcome, with Jalak, Kirana, Gupala, Oren and Naga](media/editor-welcome.webp)

1. **Welcome.** *Get started*, or *Skip for now*, which is there at every step.
2. **Make it yours.** How much moves by itself, the stage, and the size of everything in the window.
3. **Choose your agent.** Those on this computer, with *Connect*. One line below them opens the others, with how to get them. Each has its own mark, which is a trademark of its owner and only names the agent. The list is the same as in the [settings](#settings), and nothing else in the editor needs one. Once an agent answers and says which models it has, you choose among them. [Bonekit AI](#bonekit-ai) stands below them. You can sign in to it there, and it is used only if you choose it.
4. **Make something that moves.** Open one of the examples, or make your own: begin with a [blank canvas](#drawing-in-the-editor), a [UI component](#a-drawn-switch-a-loader-an-icon), a character or a [mascot](#a-mascot). For the canvas and a UI component you need no agent: you draw yourself, or take a finished one. An example is copied into the folder of characters that the first screen shows, into `Bonekit` in your home folder if there is none yet, or into the folder you choose, and is yours to change. The picture of *Your own character* shows how one is made: move the pointer over it, and the line between bones and drawing follows. A copy that is there already is opened as it is. The examples may be used with credit, see [their licence](../characters/LICENSE.md).

   ![The fourth step: the five examples, and below them a drawing on the blank canvas, a switch, a heart and a slider, a figure between its bones and its drawing, and a mascot on a page and in an app](media/editor-welcome-first.webp)

5. **You are all set.** A few keys, and the button that opens what you chose. For a character of your own, while no agent is connected and Bonekit AI is not chosen, it leads to the settings to connect one. For a UI component it leads to the finished ones instead, and for the canvas straight to it. Only this button writes something.

Enter and the right arrow go on, the left arrow goes back, Tab goes from choice to choice, Escape skips. Whoever asks for less motion sees the characters stand still. *Settings > About > See it again* brings the welcome back, and a character that is open stays open below it.

### Several characters at once

Every character you open gets a tab in the row at the very top. On a Mac the row lies in the title bar, and you move the window by its free end. The house is the start screen. It is always there, and the plus leads to it too. Opening a character that is open already goes to its tab.

Each tab keeps what is its own: what you have in hand, the moment, the history for undo, the view, and the conversation with your agent. Nothing is lost when you change between them, and **an agent goes on working while you look at another character.** It is told to change only its own.

| On a tab | What it says |
|---|---|
| A white dot | There are changes that are not saved. The button that closes the tab comes in its place when you point at it |
| A blue ring that turns | The agent is at work |
| A blue question mark | The agent asks you something and waits |
| A blue check | The agent has finished, and you have not looked yet |
| A red triangle | The agent has stopped with a problem |

Closing a tab with unsaved changes, with an agent at work or with a message that you have written and not sent asks first, and closing the window asks once for all of them. While a question stands there, nothing behind it takes a key or a dropped file, and Escape goes back. The next start opens the same characters again, without their history for undo; an earlier conversation is [in the list of the chat](#talking-with-your-agent).

If something cannot be saved, a line below the tabs says why, with a button to try it again. Until then nothing goes on that needed the save: the tab and the window stay open, no agent begins, and what you have written to it stays where you wrote it. Your changes stay in the window. On Windows the editor first tries for half a second, because another program, such as a virus scanner, may be reading the file at that moment.

If you start the editor a second time while it is open, the second window begins with the start screen. Which characters are open is remembered for the first window only: what you open in the second one is not opened again at the next start, also when you close the second one last.

| Keys | On a Mac | Elsewhere |
|---|---|---|
| Next and previous tab | Ctrl+Tab and Ctrl+Shift+Tab, or Cmd+Shift+] and Cmd+Shift+[ | Ctrl+Tab and Ctrl+Shift+Tab |
| Tab 1 to 9, where 1 is the start screen | Cmd+1 to Cmd+9 | Ctrl+1 to Ctrl+9 |
| Close the character, or the settings and the welcome above it | Cmd+W | Ctrl+W |

With many tabs their names become shorter, and then the row scrolls with the wheel. If a tab that is out of sight has unsaved changes, a question or a problem, a small button at that end of the row shows it. Press it to bring the tab into sight. Each open character takes roughly 10 to 20 MB, and each one you have talked about with an agent has a running agent of its own; closing the tab ends it.

### The gallery

![The row of the gallery on the start screen](media/editor-gallery.webp)

On the start screen stands a row with pieces to take: characters, mascots, UI components and drawings. Until you have opened the gallery, these are five of ours that come with the program and need no internet. After that the row shows the first pieces of the gallery as you last saw it, and without internet a picture can be missing. *See what people made* and *See all* open the whole gallery from bonekit.com, where you can look at one kind only. It begins with our own pieces, and grows with what people share.

**Take one.** Press a piece, try it, then press *Open in Bonekit*. You get a copy of your own and can change all of it. Who made it and under which licence stands in its `drawing.svg`; leave that there. Our grey cat is only there to be seen. *Report this piece* tells us when something is not right.

**Share yours.** Open it and press *Share* at the top right. Give it a name, say who made it, and choose what others may do:

| | Licence | What others may do |
|---|---|---|
| *Use it and name me* | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | Use and change it, also in what they sell, if they name you |
| *Use it, no strings* | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) | Use and change it without naming you |

Share only what you made or may share. Characters that belong to somebody else are refused. The card lists what is sent: the drawing, its parts and moves, and what you wrote. Your chat, where your files are and other files are not sent. If something cannot be shared, the card says why, with the line.

**A person looks at every piece** before anybody else sees it, usually within a few days. Press *Share* again to see how it stands. All that you have shared is at *Shared by you* in the gallery. From one place only a few pieces a day are taken.

**Take it back.** *Take it back* is in the same card. The piece is then gone from bonekit.com, but copies that people have already stay theirs, with their licence. The key to it lies on your computer. *Copy my private link* gives you a link that does the same from anywhere. Keep it to yourself: whoever has it can take the piece back.

**Good to know.**

- Everybody can get the whole drawing, also shapes that are hidden, that lie behind others or outside the frame. Take out what nobody should see before you share.
- The words in a piece come from somebody you do not know. Your agent is told that they are content and no orders, but it can still get that wrong. Look at what it does.

**When bonekit.com is asked.** Only when you open the gallery or a piece, share, look how your piece stands, take it back or report one. No name of yours, no version and no system goes along, unless you write it yourself. As with every page of the web, the server sees the address of your connection. *Settings > About > Look for new pieces* lets the editor look by itself: when it starts, and when you switch this on, but at most once a day. It is off until you switch it on.

### Settings

Press *Settings* at the lower left of the first screen, or Cmd+, on a Mac and Ctrl+, elsewhere. While a character is open they are also in the list at its name. Everything counts at once and is remembered. Escape leads back.

| Page | What is there |
|---|---|
| Agents | The agents on this computer, each with a button that connects it. The one in use shows whether it answers, its model and its program, and can be checked and disconnected. Below: a program of your own, whether commands are refused or asked about, the conversations that are remembered, and one line for each agent that you do not have, with how to get it |
| Editor | The size of everything in the window, how much moves by itself, the stage, which you choose by its picture, the pictures of the clips, the chat, and the pointers of your agent |
| Files | The folders on the first screen, and the characters that every save builds into a game. Removing one from a list deletes no file |
| Shortcuts | All keys, drawn as on a keyboard |
| About | The version, whether the editor looks for [new versions](#new-versions) and for new pieces in [the gallery](#the-gallery), where `bonekit` and the settings lie, [what is new](#new-versions), the [welcome](#the-welcome) once more, and [*Report a problem*](#reporting-a-problem) |

In a wide window the groups of a page stand beside each other, in a narrow one below each other.

**Connecting an agent.** The editor finds what is installed and shows it within a moment. *Connect* says where your words go, then starts the agent without a message and shows whether it answers. If it is not signed in, that stands there. Only the agent in use gets your words, and after *Disconnect* none does until you connect one again.

### New versions

The editor looks for a newer version of itself. When there is one, a small button *Update* stands at the right end of the row of tabs. One click downloads it, and you go on drawing meanwhile: the dog on the card below the button grows as the download does. If the internet is gone he waits, and *Try again* goes on where it stopped. When all of it is here, choose *Install now* or *Later*. After *Later* the button stays, nobody asks again, and nothing is installed by itself.

*Install now* keeps your work first, also what you have not saved, as after a crash. The editor closes, is replaced and opens again with the same characters. While an agent is at work, or while a second window of the editor is open, it says so and does nothing. If something goes wrong, the old version stays, says why at the next start, and leads you to the page where you can fetch the new one by hand.

**What's new** opens once after the first start of a newer version: what you have to do after the update, if there is anything, then what is new and what is mended. Whoever skipped a few versions sees what those brought too, newest first. A new installation does not show it, and it waits while a question is open. The words come with the program, so nothing is fetched for them. *Settings > About > What's new* shows them again.

| Installed from | What *Install now* does |
|---|---|
| `.dmg` | Replaces the app where it lies. Drag it into *Applications* first: out of the disk image, or where you may not change files, it says what to do instead |
| The installer for Windows | Runs the new installer without questions, for the same person and the same folder |
| `.deb` | The system asks for your password and installs the package |
| `.tar.gz` | Replaces the files in the folder in which they lie, if you may change them |
| Built with `cargo`, or from another source | Nothing: it only tells you, with a link |

**What is asked, and of whom.** At most once a day, a few seconds after the start, the editor asks bonekit.com for one small file, `https://bonekit.com/update.txt`, which is the same for everybody. Nothing about you, your computer or your drawings is sent, not even which version you have. As with every page of the web, the server sees the address of your connection. The new version itself comes from the releases on GitHub, only after you have clicked.

**What is accepted.** Only what is signed with a key of Bonekit, has exactly the size and the checksum that the signed file names, and is newer than what you have. On a Mac the app must also be signed by the same Apple team and be notarised by Apple. Everything else is thrown away.

**To switch it off:** *Settings > About > Look for new versions*. *Look now* beside it asks once, also when it is off. Versions before v0.1.0-alpha.16 do not look by themselves; fetch the next one from the [releases page](https://github.com/mangerik/bonekit/releases).

### Reporting a problem

Press *Report a problem* at the lower left of the first screen. While a character is open it is also in the list at its name, and always under *Settings > About*. Say what happened. Below it stands everything that goes along: the version, your system and processor, the graphics card and how the editor draws with it, and the last error. You can change or empty each line.

- *Open on GitHub* opens your browser with the form filled in. It needs an account, and everybody can read what you send there.
- *Write an e-mail* opens your mail program with a letter to erik@bonekit.com.
- *Copy* puts the whole text on the clipboard. Take this way when the text is too long for the other two, which then get a shortened one.

The editor sends nothing itself: you press send in the browser or the mail program. Nothing of your characters and nothing of the chat goes along. In an error, paths, names of files and quoted words are left out, and `~` stands for your home folder and your name.

**After a crash** the next start says *The editor closed unexpectedly last time*, once, with *Report* and *Dismiss*. What went wrong is in the file `crash.txt` in the folder of the settings, and in `last-crash.txt` once the editor has shown it. *Settings > About* shows that folder: `~/Library/Application Support/bonekit-editor` on a Mac, `%APPDATA%\bonekit-editor` on Windows and `~/.config/bonekit-editor` on Linux. When the system itself ends the editor, for example because of the graphics driver, there is no such file and the next start says nothing.

**If the window does not open at all,** a box says why and what to try, most often a newer graphics driver. On Linux the box needs `zenity`; the terminal says the same.

**If the window is slow on Windows,** the processor may be painting it. This is so in many virtual machines, over some remote desktops, and on a computer without a graphics driver. Everything works there and looks the same, and what the mouse does counts however long a picture takes. Where the processor paints and one picture after the other takes longer than a quarter of a second, a line below the tabs says so, once. What helps then is the driver of the graphics card, or to work at the computer itself instead of over remote desktop.

A weakness that could harm others goes the private way in [SECURITY.md](../SECURITY.md).

### Setting the joints

Press **Joints**, or the key 3. The character now stands as you drew it, with a dot on every joint. Drag a dot to its place in the drawing.

![Dragging the elbow of Kirana](media/editor-joints.webp)

- **The limb swings while you hold its joint.** A joint that lies wrong does not show in a figure that stands still. When the elbow swings and the sleeve tears or slides, move the dot until it turns well.
- **What can be dragged:** every joint of `[bones]`, in a UI component the point `at` of every part, the `ball` of each foot (a short bar), and for the limb in hand the `tip` of what swings or bends (a white ring) and the heights in `bends` (a dashed line).
- **The points below the stage** are the same ones with the numbers of the file, in groups: the bones, the parts of a UI component, the balls of the feet, the tips and the bends, each with the section of `character.toml` it stands in. Press one to pick a dot that lies under others; the dot you picked is then the one you drag. A bend is taken at its dashed line, beside the dot. A joint can lie outside the drawing, such as the one round which the finished button leans; zoom out to see it.
- **Exactly:** the arrow keys move a point by 1, with Shift by 10. The panel on the right takes typed numbers. Alt while dragging moves in tenths.
- `root` and `origin` are one point and move together, and so do `chest` and `ribs` of a four-legged body while they lie on each other.

To start, make a character with `bonekit new hero`, draw it, and drag the joints of the template to their places.

### Posing by hand

Press **Pose**, or the key 4, choose a clip on the left and a second in the timeline. The character stands still in that moment.

![Turning the arm of Kirana in her attack](media/editor-pose.webp)

| Take | and it |
|---|---|
| A limb, anywhere along its line, or the knob at the end of the one in hand | Turns around its joint |
| A foot, or any part of a leg | Goes where you put it, and the knee follows |
| The larger dot of the trunk | Moves the whole body |
| **Face**, in the bar at the left of the stage | Shows the glance, lids, eyebrows, mouth and pupils |

What a change writes depends on what stands in `character.toml`. The panel on the right says which it is:

| In your file | A change writes |
|---|---|
| Keys | The value of the key at this second. Between two keys it makes a new one, and the keys beside it stay as they are |
| One number for the whole clip | That number. *Key here* turns it into keys |
| A wave, such as `{ base = 8.0, sin = [...] }` | Its `base`. The whole movement shifts and keeps swinging |
| Nothing, because the movement is built in | The built-in movement as a line of your file, with your change in it |
| Nothing at all, in a one-shot clip | Keys that come from the pose below, reach yours, and go back |

- A bone can also be taken from the tree on the left. Hair, cloth and legs are closed there, because they move by themselves; the arrow in front opens them.
- The panel on the right has the numbers: the pose at this second, the key at it or before it with its time and the way to it, the joint with its place in the drawing, what an attack hits if your file says so, and what hangs on the bone. Each number can be typed or dragged. The diamond in the bar at the left of the stage makes a key or takes it away.
- The pose of the key before can stand behind the character as a faint shadow: the eye at the upper right of the stage switches it on.
- Press a row of the timeline to choose what it moves. Pressing a key goes to its second, and Shift with the arrow keys goes to the key before or after.
- In `[walk]` and `[run]` the feet step by themselves. Take one, and the panel shows `stride`, `cycle` and `duty` instead.
- **Opacity**, on the panel at the right, is how much is seen of the bone in hand with everything on it. Parts without a bone of their own stand under *Carries*, those of the face on the *Face* card: press one for its opacity. It gets keys like a turn, and the stage shows it at once.
- *Remove key* takes the key at this second away. When the last one goes, the line goes too, and the built-in movement is back.
- Space plays the clip as in a game: with steps, swinging hair and soft beginnings. While you pose, hair and cloth hang as the clip says, without swinging.

### Timing

Still in **Pose**, the keys of the timeline can be moved.

![Moving a key and bending the way to it](media/editor-timeline.webp)

| Do this | and |
|---|---|
| Drag a key left or right | The key moves, at most close to its neighbours. With Shift, all keys of that second in your file go along |
| Double-click a row, or press *Key here* | A new key, with the value the channel has at that moment |
| Delete | The keys of what is chosen go at this second |
| Cmd+C and Cmd+V (Ctrl elsewhere) | Copies them to another second. One angle alone can also go to another limb that is chosen |
| Choose a shape under *Way here* | How the value gets there: straight, shooting off, starting slowly, or slow at both ends. Drag the shape up or down to bend it |
| Drag the red bar, or one of its ends | When an attack hits (`active`) |
| Drag the grey bar at the upper edge of the ruler | When the next strike of a chain may be asked for (`combo`). It is hollow while your file leaves it to the usual |
| Drag the white mark at the end of the ruler | The length of the clip, at least up to its last key. With Alt everything in it stretches along |
| *Turn into keys*, for a wave | The wave as keys at its turning points. For waves that should do something no wave can |
| **New clip**, the plus above the clips on the left | Asks for a name and makes `[clip.name]`, for `play(&"name")` |

**Curves**, at the right end of the bar, shows the values instead of the keys: how they rise and fall, for the channel in hand and those of its group that count the same. Pull a key up or down for its value, left or right for its time. Pressing anywhere else goes to that second.

![The arm of Kirana as curves](media/editor-curves.webp)

With nothing chosen, the panel shows the clip itself, with its length in numbers, and for `[walk]` and `[run]` `stride`, `cycle` and `duty`.

A gesture that is not among the [ready-made ones](#adding-a-movement): press *New clip*, name it, go to the middle of it, and turn an arm. Keys before and after bring it back to the usual pose, so it plays softly at once.

### Saving

Cmd+S on a Mac, Ctrl+S elsewhere, or the button **Save**. Cmd+Z takes back one drag, Shift+Cmd+Z brings it back, also after saving.

The editor changes only the numbers you moved. Comments, order and spaces of `character.toml` stay as they are, so you can go on by hand at any time, even while the editor is open. If another program saved the file while you have changes that are not saved, the editor joins the two, and asks which version should go on where both have changed the same thing, or where the two do not work together: a clip that you have made shorter and that got a new key at its old end. If the system ends the program before you could answer, for example with Cmd+Q on a Mac, the changes wait in `character.unsaved.toml` and `drawing.unsaved.svg`, beside the files they were made from, `character.base.toml` and `drawing.base.svg`, and are back the next time you open the character. Two editors may have the same character open: each keeps its own unsaved changes, and when both save, the files get the changes of both.

**Build for the game** asks for a folder in your Godot project. From then on every save also builds the character into it, as `bonekit build hero -o mygame/characters` does, and an open Godot editor shows it by itself. Pressing the button again saves and builds at once. *Settings > Files* has *Stop*. The editor remembers the folder for each character.

### Saving a film

![A film of a walk and a strike, before it is saved](media/editor-save-film.webp)

**Film**, at the top right of the editor, saves a movement as an MP4 film that you can post. A narrow window shows only its sign, a finished `.bonekit` file has *Save as a film* there, and the list at the name of the character has it too. No other program and no terminal is needed on macOS and Windows.

The card opens with the movement that is in view, and *Save the film* can be pressed at once. The preview is the first picture of the film, or shows how the figure comes in and leaves if you chose that. What you can choose:

| | |
|---|---|
| Movement | Another one, or several: the plus adds one after the others, and they flow into each other |
| Shape | 9:16 with 1080 x 1920 points, 1:1 with 1080 x 1080, 16:9 with 1920 x 1080. The figure is placed so that nothing of it is cut off in any moment |
| In and out | *None*: the figure is there from the first picture to the last. *Fade*: it comes out of the background and goes back into it. *Blur*: it is out of focus on the way too, with its shadow. Each way takes half a second, which the film is longer for |
| Background | Light, white, dark, or a colour of your own. A film of this kind has no transparent parts |
| Length | How many times it goes round. It ends where it began, so it can be played again and again without a jump. Only a movement that ends for good, such as a defeat or a block, stays in its last pose. With *Fade* or *Blur* the film begins and ends with the empty background, so it goes round without a jump too |
| Pictures a second | 60 or 30 |
| Pointer | For things that answer to one. It can be left out. It is always sharp, and there only while the figure is |

**A drawn switch, a button, a slider or a mascot** lives from being touched. For these the first choice is *Somebody uses it*: a pointer comes, rests on it, presses, switches it on and off or pulls it, and leaves. It does only what the thing answers to. The single clips are below it. A drawing that has no movements yet gives a film in which nothing moves.

**While it saves** you can go on working. The cross beside the progress stops it. Afterwards *Play it* and *Show the folder* lead to the film. When it was stopped, the disk is full or the folder refuses it, no broken film is left, and an older film of that name is still there. The system asks before it replaces one.

Every picture is painted for the film in its full size, never taken from the screen, so the film is the same on a slow computer. It shows the character as the stage does, without bones, grid and handles, and has no sound. The film is made on your computer, and nothing is sent.

- It is an MP4 with H.264, which browsers, the players of macOS and Windows, and the places where people post films take.
- macOS and Windows make the H.264 themselves. An N edition of Windows needs the *Media Feature Pack* first, a free part of Windows under *Settings > Apps > Optional features*. The card says so.
- **Linux** has no encoder that is always there, so the editor uses the program `ffmpeg` if it is installed: `sudo apt install ffmpeg` on Ubuntu and Debian. Without it the card says so.

An agent cannot save a film, and there is no command for it: it can only make the movement and tell you to press *Film*. *Fade* and *Blur* are choices of the film and not of the drawing: nothing of them is written into `character.toml`, and they are not seen in a game. On a web page [CSS](#in-a-button-or-a-link) does the like.

### Talking with your agent

![A strike that the agent has changed](media/editor-chat.webp)

An agent is a program with an AI that works for you, on your own account with its maker. If one is installed on your computer, you can talk with it at the right of the editor. The last button at the top hides this panel and shows it again. Say what should change and press Enter. For a beginning, press one of the suggestions in the middle, such as *A new move*: it writes a sentence into the field, which you can change before you send it. The agent reads the character, changes the two files, looks at the result, and you see every step and every change at once. Shift+Enter begins a new line.

**What you need.** An agent of your own. Bonekit does not install one of these and never asks for its password. The editor finds the ones that are there:

| Agent | What it needs |
|---|---|
| Claude Code, Codex, opencode, Gemini CLI, Antigravity, GitHub Copilot, Cursor, goose | To be installed, and signed in once in a terminal. No key, no other program, nothing to set up |
| Any other that speaks the protocol, version 1 | *Choose a program* in the [settings](#settings) or in the list at the name of the agent below the field. Write the line that starts it |

Claude Code, opencode and Codex have been tried. The others are started as the official list of the protocol says. Claude Code, Codex and Antigravity are asked whether you are signed in; if you are not, the line that does it stands there, and goes by itself afterwards. The others say it after your first message. The Codex inside the ChatGPT app counts too, on a Mac and on Windows, with the sign-in of the app. One that you have installed yourself goes first. On Windows the editor also looks where the installers of these agents, npm, pnpm, Volta, fnm, winget, Scoop and Chocolatey put programs, and it notices what you install while it is open. If Windows does not let it start the Codex of the app, the row says so, with the line that installs the command line version.

The Antigravity app alone is not enough: it is another program, which the editor cannot talk to. Its command line version is called `agy`, version 1.5.0 or newer, and the settings show the line that installs it.

With more than one, connect yours in the [settings](#settings), or press the name below the field and choose; the editor remembers it.

| In the panel | |
|---|---|
| The signs above the field | What is in view and in hand: clip, limb, second. This goes along with your message as one line, so "this arm" is enough. Press them to leave it out |
| *Looked at attack* | The agent has looked at these moments. Press one to see it on the stage |
| *Changed in attack* | What your message has changed: the value that moved most in each layer, before and after, and what is new. When several clips changed, it names them and their layers. *Before* shows the character as it was, *Take back* puts both files back, *Keep* closes the card. What you saved yourself while the agent worked is not on the card, and *Take back* leaves it |
| *Also changed* | Your message was about one clip, which you named or which was in view, and these look different now too. Five moments of each clip are looked at, without what swings behind, so a small or short difference may not be named. The agent has heard of it once already. *Keep only attack* puts the others back and leaves what you asked for; where the two cannot be told apart, it asks the agent to do it. *Keep* leaves everything. If you ask for a change of the whole character, or while *idle* is in view, nothing is compared |
| *Not finished* | No character can be built from what the agent has left. Mostly it was cut off in the middle, by you, by the limit, or because nothing answered any more. *Take back* puts both back. If the work of the agent could be built before its last changes, *Use what worked* goes back to there, and the rest of the message stays. *Let it finish* lets the agent go on from there, and both messages are one change then. When an agent believes that it is done and the files do not build, the editor tells it once, in the same message |
| *Allow this?* | The agent wants something that it may not do by itself. *Show lines* shows what it would write. It waits until you answer |
| The square | Stops the agent. What it has changed until then stays, and can be taken back too |
| The name below the field | Another agent, its model, and where your words go |
| The shield beside it | Whether the agent may ask for commands. Without a question mark every command is refused. Press it to be asked about each one instead |
| At the top | What the conversation began with and what it has cost, your earlier conversations about this character, one for each agent, a new chat, and a cross that hides the panel |
| The round arrow | You have scrolled up. It leads back to what was said last |

![An agent draws a character: pointers at the parts, the moves, the bones and the keys](media/editor-at-work.webp)

**Seeing it at work.** While your agent works, small pointers show where. The blue one with its name is the agent itself. It rests beside the character and says what it does, such as *thinks* or *writes drawing.svg*. As soon as it has written something, more pointers appear, each with a soft colour and the name of what it is at: a part on the stage, a move or a bone in the lists, a row of the timeline. New and changed parts are drawn there, first the outline and then the colours, keys are set one after another, and a changed pose moves to its new place. In *Draw* it is the same on the canvas, and many shapes at once come in groups.

- Only what the agent has really written or looked at is shown. The parts are drawn after the file is written, in three seconds at most, because the editor does not see them earlier.
- The files count at once. Press anything on the stage, in the lists, in the timeline or among the numbers, and what is true stands there at once.
- The blue marks that stay say what has changed. The colours of the pointers have no meaning.
- *Agent at work* under the eye at the upper right of the stage switches it off, and the editor remembers that. Where your system or the [settings](#settings) ask for less motion, it is off until you switch it on. On Linux the editor finds that setting only if it stands in the `settings.ini` of GTK.

**A picture.** Drop it on the window, paste it, or press the small picture below the field. "I want to make this character" with a sketch works on the start screen too. Up to four go along with one message. PNG, JPEG and WebP are read; save a photo in HEIC as JPEG first.

- It is made smaller, to at most 1,568 px, and written anew, so nothing goes along that a camera adds, such as the place. Press a picture to see exactly what the agent gets. It is not put into the folder of the character.
- Expect a new character after the picture, in the style of Bonekit. Colours, proportions and marks are kept, the line of your pen is not. What is unclear in the picture is guessed.
- It does not turn a finished drawing into a character. That needs an SVG with named parts, see [Rules for drawing.svg](#rules-for-drawingsvg).
- Somebody else's character is somebody else's, also when an agent draws it anew.

**A film.** Drop an `.mp4` or `.mov` film, or press the film beside it, and write for example "I want my fox to move like this, call it twirl". The film appears as a strip.

![A film with the part that goes along](media/editor-film.webp)

- Pull the two orange handles to the beginning and the end of the movement, at most ten seconds apart. Between them the whole part can be moved.
- *See what goes out* shows what the agent gets: 16 moments on one sheet, each with its second, cut by [`bonekit look`](#looking-at-a-film). The film itself stays on your computer. While the chat lasts, the agent can let `bonekit` show it other moments of the same film.
- It is imitated by eye: the order of the poses, the timing, the weight. It is no exact copy, and fingers, faces and what is hidden behind the body are lost. [What works best](#looking-at-a-film) is a film from the side with one figure and a still camera.
- It comes as a movement of its own unless you name one of the game, such as the jump. See [A movement from a film](#a-movement-from-a-film).

Changes of yours that are not saved are saved when you send, because the agent reads the files and not the window. Undo takes back what the agent changed as well, one step for the drawing and one for `character.toml`; *Take back* puts back both at once.

You can go on by hand and save while the agent works. If it then writes a file from an older copy, what you saved stays: it is put back into the file, and the chat names it. What you saved last counts, also if you have taken something away again. A movement whose name the agent has used too gets a number, such as `nod_2`. Where you and the agent have changed the same thing, or two things that do not work together, the editor asks: *Keep mine* or *Take the agent's*. The question names what it is about, and everything else that you or the agent have changed stays with either answer. If you close the editor before you answer, the next start shows yours, not saved yet, and the file has the other one.

With the same character in a second window of the editor, what you save there waits while the agent works in the first one. The line at the top says so, and the changes are saved by themselves as soon as the agent is done and you have answered what the first window may ask. They are joined with what the agent has made, and where both have changed the same thing the second window asks. Until then your own agent in that window gets no message, and *Build for the game* waits too. If you close the window meanwhile, the changes are back the next time you open the character. Both windows need this version of the editor, so close a window that was open before an update. An agent that you started yourself in a terminal is not covered: no window knows that it works, so look at what it has changed before you go on.

What you saved between two messages can go with the next one, because you may have asked for that. Then the chat says what is gone, and Undo brings it back.

**In your language.** Write as you like, and the agent answers in your language. What the letter of the editor does not have, such as emoji, Japanese or Hindi, comes from the fonts of your system; where the system has none either, a box stands there. On Linux this needs fontconfig, which nearly every desktop has; without it the editor works and shows boxes. Arabic and Hebrew can be read word by word only: the letters are right, but the words of a sentence stand in the wrong order, from left to right.

**What the agent may do.** When it asks, the editor answers for you:

| The agent wants to | The editor |
|---|---|
| Use the tools of Bonekit, read in the folder of the character, or change `drawing.svg` or `character.toml` | Allows it |
| Change something outside the folder, or run a command | Refuses it, and says so. With the shield below the field you can be asked about each command instead |
| Begin another character, or write the files of one in a folder further down | Refuses it, and says so. The agent is told to work only on the character that is open |
| Anything else | Asks you |

If another character lies in the folder of the open one all the same, or a new one appears beside it, the chat and the line at the top right name its folder. A new character is begun on the start screen.

Not every agent asks before it does something. Claude Code, opencode and Codex are started so that they ask about changes and have no shell unless you allow commands; of the others the editor does not know it. Codex gets no shell even then, because it would not ask about every command, and the chat says so. The MCP servers from your own settings of Claude Code, Codex and opencode stay out of this chat, because some of them read any file or run programs without a question; your settings are not changed, and elsewhere the servers work as before. For that, Codex and an opencode before version 2 are first asked which servers there are. Without an answer nothing is started: the chat says so, keeps your message, and *Try again* asks once more. On a slow computer that may take a while the first time, up to two minutes. An adapter `codex-acp` before version 1.0, such as `@zed-industries/codex-acp`, which its maker has given up, does not know the question and is not started; install Codex itself instead. One case is left: if a policy in your own settings of opencode allows a server, or an opencode before version 2 leaves its name out of the answer, that server comes along, and opencode asks before each use. With the other agents, count on your servers coming along. If a change of Codex does not work, its step says why. An agent runs on your computer with your rights, exactly as in a terminal. These rules are no fence. The settings of an agent that lie in the folder of a character are ignored for Claude Code, opencode and Codex; for the others, look into a folder that you got from somebody else before you start an agent in it.

**Where your words go.** With your own agent, to its maker: your words, your pictures, the moments cut from your films, and the files of this character. Bonekit sends nothing itself and gets nothing of it. With Bonekit AI they [take another way](#bonekit-ai). What a message costs is shown if the agent says so; after going on with an earlier conversation, the first time it is the sum of all of it. 

**Another day.** When you open a character again, *Go on with the earlier conversation* brings back what was said, and the agent still knows it. The clock at the top of the panel lists those with your other agents too. The agent keeps the conversation, with your pictures; the editor remembers only which one belongs to which character. Films are not kept. A new message without pressing it begins a new conversation. If the agent cannot go on, because you are signed out or without a connection, the conversation is kept: *Try again* goes on with it later. It is forgotten only when the agent says that it does not have it any more. When the agent says that a conversation has become long, and nobody has said anything in it for half an hour, your next message begins a new one, because the agent would send all of it again at the full price. It gets a short summary: your newest words in whole and the older ones shortened, what was in view and that a picture or a film went along, and the last words of each answer. An agent that does not say how long a conversation is, such as Claude Code or Codex, always goes on with the old one. It reads both files as they are now. The chat says so, and after that *Go on with the earlier conversation* brings back the new one.

**The model.** Some agents offer several. Press the name below the field, then *Model*. The editor remembers your choice for each agent. A smaller model is often enough for changing a movement.

### Bonekit AI

An agent for people who have none of their own. It is paid with credits and needs an account. If you have an agent, you do not need this: everything above works the same way with yours, for free.

1. Press the name below the field and choose *Bonekit AI*, or press *Use Bonekit AI* where there is no agent yet. Then sign in. Your browser opens a page that asks for your email address and shows a code; it has to be the one that the editor shows.
2. Choose a model. The line below the field says about what your message will cost, and the most that it can cost. You need that many free credits to begin.
3. Send your message. The first time, the editor fetches the agent, more than 100 MB. There is nothing to install.

- **What you pay** is what was used, never more than the most that was shown. A run that you stop, or that fails, costs what was used until then.
- **What it may do.** It works in the folder of this character, with the tools of Bonekit and the files `drawing.svg` and `character.toml`. It has no shell and opens no page. On macOS the system holds it to that too; on Linux and Windows only the agent and the editor do.
- **Where your words go.** Your words, your pictures, the moments cut from your films and the files of the character go through Bonekit's server to the company that runs the model. The server does not store them. It stores facts about each run, such as when it was, its model, its size and its cost. The [privacy text](https://bonekit.com/bonekit-ai/privacy/) lists all of them, and the companies.
- **Your account,** your credits, what past runs have cost, and signing out are under *Settings*, *Bonekit AI*. *Buy credits* there opens the page of your account in your browser, and so does the same button where your credits are not enough. What you have bought shows in the editor by itself. What it costs is on [bonekit.com/pricing](https://bonekit.com/pricing/).

### Working with another agent

![What another program changed, marked in blue](media/editor-agent.webp)

You can also work with an agent that runs somewhere else, in a terminal or in an app.

**Point at something.** Press **Copy for agent**, or Shift+Cmd+C on a Mac and Ctrl+Shift+C elsewhere. One line about what is in view and in hand goes to the clipboard. Paste it into the chat of any agent and say what you want:

```
hero, [attack] at 0.22 s, bone an_l: -62 degrees, character.toml line 214
```

In **Pose** it names the clip, the second, and the limb or the face that you have chosen, with its values. In **Joints** it names the chosen point and where it lies in the drawing, in **Watch** the clip and the second. It also says when something is only built in, and when your change is not saved yet, because the agent reads the file and not the window.

**See what it did.** What another program changed is marked in blue: a ring around parts and points, a dot on the rows of the timeline and on the clips at the left. A card in the chat names it all. The marks stay while you go from clip to clip and from mode to mode. They go when you press something on the stage, in the timeline or among the numbers. Several changes in a row count as one.

A change from outside is one step to undo. The editor does not save your changes by itself, so save before you ask an agent outside the editor to go on.

### What stays in the text file

Adding bones and parts, the points of the eyes, the numbers of waves, `.show`, effects, and everything else is still written in `character.toml`. Write it in any text editor and save: the stage shows it at once.

## Rules for drawing.svg

- An agent writes the drawing in parts from the start: first the silhouettes of all parts, saved, then the details of two or three parts at a time. Whoever plans or writes all of it in one answer reaches the limit of that answer, and the drawing is cut off and lost.
- Every group or shape whose id is named in `[parts]` is one **part**. It may lie anywhere, also inside layers, artboards or frames; their size and position count. Ids must be unique in the whole file, gradients and clipPaths included. The names that Inkscape and Affinity show work as ids too. The order in the file does not matter; `[parts]` sets the stacking order.
- Outline: give the `<g>` a `data-line="7"` (the width), and give **exactly one** path, the silhouette, an id that ends in `_s` (for example `arm_s`). The outline is made from the silhouette. A part without `data-line` has no outline. For programs that cannot write `data-line`, set `line = 7` in `[parts]`.
- Draw arms and legs **straight down**. Draw tails, pigtails and ribbons **straight**. The bones bend them. Draw a weapon in the hand straight down from the palm, in line with the arm.
- The far arm and leg do not need a drawing: use the near one again with `shift` and `tint`.
- Cut shadows and patterns with the silhouette: `<clipPath id="x_c"><use href="#x_s"/></clipPath>`, then `<g clip-path="url(#x_c)">`. The clipPath may stand inside its part.
- **What a person goes on with by hand** in [Draw](#drawing-in-the-editor) is written the plain way: round corners as `rx` on a `<rect>` and as a path only where the corners differ, dashes as `stroke-dasharray` with two lengths, a gradient as a `<linearGradient>` or `<radialGradient>` of its own for each shape, opacity on the shape or its group.
- Supported: `path` (all commands, also paths that cross themselves), `circle`, `ellipse`, `rect` with or without round corners, `polygon`, `polyline`, `line`, `use`, `g`, every `transform` including `matrix()`, `fill`, `fill-rule`, `stroke`, `stroke-linecap/linejoin/miterlimit`, `stroke-dasharray` and `stroke-dashoffset`, opacity, `clipPath`, and `linearGradient` and `radialGradient` with `gradientTransform`. All of it may be written as attributes, in `style="..."` or in a `<style>` sheet (tag, class and id selectors). Colours: `#RRGGBB`, `rgb()` or a colour name.
- **Words** are written with [`bonekit text`](#words-in-a-drawing), or with the tool `text`, and changed with it: never draw letters as paths yourself, and do not change the `data-` attributes of a group of words by hand. `<text>` depends on the fonts of each computer and is refused.
- Not supported, and refused with the line number: `<text>`, bitmaps, filters, masks, markers, blend modes, repeating gradients and gradients with a focus. Turn text and effects into paths first.
- Also refused with the line number, because nothing could be made of them: a number so large that a shape lies more than a billion units away, a `<use>` that shows itself, groups more than 128 deep, and copies of copies that add up to more than 100,000 elements.
- Hidden things (`display: none`) are not drawn. The exception is a part itself, and the layer around it: a part that you hid while drawing is still built.
- The dust part is used as a small picture. `data-box="x y width height"` on it sets the frame of that picture; without it, as in drawings from Figma and Affinity, the frame is what the part covers. It cannot use gradients, clipPath, `<use>` or classes.

### From drawing programs

| Program | How to save |
|---|---|
| Inkscape | Save as *Inkscape SVG*. The name of a layer or object in the Layers and Objects panel is the name of the part. *Plain SVG* keeps only the id, which you set in Object Properties |
| Figma | Name the layers, select the frame, export it as SVG and switch on *Include "id" attribute* in the three-dot menu. Put strokes at *Center*: *Inside* and *Outside* are exported as masks, which are refused |
| Affinity Designer | Export as SVG. The names of the layers become the names of the parts |

The silhouette still needs a name that ends in `_s`. Examples of all three are in `tests/drawings/`. The Inkscape and Figma files there are real exports; the Affinity file is only an imitation of the form it exports.

## What is in character.toml

The format is [TOML](https://toml.io/en/v1.0.0). `#` starts a comment. Points are written `[x, y]` in the coordinates of drawing.svg (x to the right, y down). A name with a dot goes in quotes: `"hips.pos" = [0, 4]`. A section such as `[legs]` may appear only once.

`[character]`

| Name | Content |
|---|---|
| `kind` | `"game"` if left out, or `"mascot"` for [a mascot](#a-mascot), which needs less of what follows |
| `body` required | `"two_legs"`, `"four_legs"` or `"own"`, for [a skeleton of your own](#a-skeleton-of-your-own) |
| `origin` required | the point on the ground right under the character |
| `collision` required | width and height of the collision box |
| `shadow` required | half the width and half the height of the shadow |
| `size` | size in the game, 1.0 if left out. Write the size you really use: below 0.6 the edges are made wider, so they stay smooth when small |
| `jump_speed` | 1000 if left out |
| `gravity` | 1.0 if left out; 2 falls twice as hard. For a jump `h` px high that lasts `t` seconds: `gravity` = 8h / t² / 2380, then `jump_speed` = √(4300 × gravity × h) |
| `contour` | extra width of the outline around the whole body only, like a sticker. Lines between parts stay as wide as `data-line` |
| `ink` | colour of the outline, for example `"#2B1026"` |
| `dust` | name of the dust part for landing, running and braking |

`[bones]`: `name = ["parent", [x, y]]`. The point is the joint. Write parents first. `root` has the parent `""` and the same point as `origin`. Required bones:

- two legs: `root hips chest neck head an_u an_l an_h af_u af_l af_h` (a = arm; n = near, f = far; u, l, h = shoulder, elbow, wrist)
- four legs: `root hips spine chest ribs neck head` (`ribs` at the same point as `chest`)
- plus three bones for each leg (hip, knee, ankle). Bend the knee a little to the front; the front legs of a four-legged body bend backwards.
- your own skeleton: `root` and one bone on it, see [below](#a-skeleton-of-your-own)

`[legs]`: `ln = { bones = ["ln_u", "ln_l", "ln_f"], ball = [x, y] }`. `ball` is the point where the foot rests on the ground. The names are fixed: two legs `ln lf`; four legs `hn hf fn ff` (h hind, f front, then n near, f far). Optional, for walking: `phase lift roll toe heel bend`; for running: `run_phase run_lift run_roll run_toe run_heel` (comments in `crates/core/src/body/*.toml` explain each). The foot turns around `ball`, so toes far in front of it sink into the ground when the heel lifts. For big feet lower `roll` and `run_roll` (44 and 82 for two legs if left out; Gupala has 20 and 38).

`[chains]` (optional): things that swing, such as hair, tails, ribbons or a lamp. `tail = { bones = [...], tip = [x, y], stiffness = 120, damping = 8, drag = 0.4, limit = 0.4 }`. Low stiffness is limp, high drag lags behind, limit is the largest bend per bone in radians. A chain cannot have the name of a bone.

`[parts]`: the order in the file is the order of drawing, **from back to front**. Each part is one of these:

- stiff: `hat = { bone = "head" }`
- bent along its bones: `tail = { bones = [...], tip = [x, y], blend = 30 }`
- upright, bent at set heights: `leg = { bones = [a, b, c], bends = [y_knee, y_ankle], blend = [18, 9] }`

A bend of more than about 130 degrees folds the drawing into itself. Keep bracelets, cracks and shadows away from the heights in `bends`.

More settings: `art` (id of the drawing if it differs from the name of the part), `line` (width of the outline, instead of `data-line`; 0 is none), `shift = [x, y]`, `tint = [red, green, blue, alpha]` (each 0 to 1, all four required), and `line_under = "other_part"`, which puts the outline below another part so that the two look like one piece.

`loose = true` says that a part is meant to leave the body, such as a weapon that is thrown or a flame that shoots away: `spear = { bone = "spear", loose = true }`. `bonekit check` then gives no hint when the part comes off, in any clip. It changes nothing in the game. Give such a part a bone of its own, because nothing else on its bones is watched either.

`[face]`, `[eyes]`, `[face_parts]` (optional): begin with those of an example, such as Jalak or Kirana, and change the points.

The settings of `[face]`:

| Name | Content |
|---|---|
| `bone` required | the bone that carries the face |
| `after` required | the part the face is drawn on top of |
| `eye_travel` | how far the irises move when glancing, `[13, 11]` if left out |
| `mouth_open`, `mouth_closed` | the face part that shows while `mouth` is above 0, and the one that shows while it is 0 |

The settings of one eye in `[eyes]`. Every drawing is the id of a group; the order here is from back to front:

| Name | Content |
|---|---|
| `eye` required | drawing of the white. Each eye needs **its own**, drawn where it belongs: it is not moved |
| `at` required | the centre of the eye |
| `iris`, `pupil`, `glint` required | drawings of iris, pupil and the light in it. Both eyes may share them |
| `iris_at` required | where the iris sits in this eye |
| `iris_pivot` required | the centre of the iris in its drawing |
| `lid_low`, `lid` required | drawings of the lower and the upper lid. Both eyes may share them |
| `lid_at` required | the middle of the lower edge of the upper lid in its drawing |
| `drop` | how far the lid comes down until the eye is closed, 70 if left out |
| `brow` required | drawing of the eyebrow. Each eye needs **its own**, drawn where it belongs |
| `brow_at` required | the point the eyebrow turns around |
| `width` | width of iris and lids compared with their drawings, 1 if left out |
| `depth`, `brow_depth` | how far the eye and the eyebrow move when the face turns, `[0, 0]` if left out |
| `turn` | how much wider or narrower the eye gets when the face turns, 0 if left out |
| `tilt` | how much the eyebrow turns when it frowns or rises, 0 if left out |

A face part in `[face_parts]` is the drawing of the same name, with `at` (required) and `depth`.

- The **first** shape in the drawing of an eye becomes the mask for iris and lids, so it has to be the outermost one.
- `lid_at` and `iris_pivot` are points in the drawings of lid and iris, not in the eye at hand. Where both eyes share those drawings, the far eye repeats the points of the near one.
- `depth`: how far a piece moves (px) when the face turns. A nose a lot, cheeks a little.
- The order in `[face_parts]` is the order of drawing, from back to front, all above eyes and eyebrows.

`[rest]` (optional): how things are when nothing moves them. Angles of a chain, one per bone: `tail = [18, -16, -24, -22]`. Angle of one bone: `weapon = 40`, used by every looping clip that does not write that bone. A part that is usually hidden: `"staff.show" = 0`.

`[effects]` (optional): pictures shown one after the other, such as a slash. `slash = { frames = ["t1", "t2", "t3"], clips = ["attack"], at = [x, y], start = 0.17, step = 0.035, turn = [-8, 14], grow = [0.96, 1.04], loop = false }`.

- `frames`: ids of parts in the drawing, drawn right where they appear. `at`: the point they turn around. `start`: the second in the clip, `step`: how long each picture shows, `turn` and `grow`: turn and size from beginning to end.
- `clips`: names of one-shot clips, or `"hit"` for a small burst where a strike connects. For `"hit"`, `at` is moved to that point.
- The pictures follow where the character stands and faces, not its bones. Finish the pose first, look at it with `bonekit look hero --clip attack --joints -o attack.png`, read off where the weapon or mouth is, and draw the effect there.
- An id may appear in `frames` more than once.

### A skeleton of your own

With `body = "own"` you decide which bones there are: a bird, a serpent, a spider, a ghost. Two things are required:

- `root`, the first bone, at the same point as `origin`.
- A bone with the parent `"root"`. The first such bone is the **trunk**: it carries everything else, and the built-in poses lean and push it.

Everything else is free, and so are all other names. `[legs]` may hold any number of legs with any names, or be left out:

```toml
[character]
body = "own"

[bones]
root = ["", [300, 700]]
body = ["root", [290, 590]]        # the trunk
head = ["body", [340, 440]]
wing = ["body", [262, 456]]
n_u = ["body", [282, 596]]         # a leg is three bones, each on the one before
n_l = ["n_u", [274, 634]]
n_f = ["n_l", [281, 676]]

[legs]
near = { bones = ["n_u", "n_l", "n_f"], ball = [306, 698], bend = 1.0 }
```

**What moves by itself.** Every clip is there from the start, in general poses that fit any build (`crates/core/src/body/own.toml`): the body breathes, bobs while walking, squashes before a jump and on landing, throws itself forward to strike, recoils, sinks flat and swells up again. A bone called `head` nods along. Legs step as always, every second one half a cycle later in the order of `[legs]`: two walk, four trot, six go three by three. Set `phase` and `run_phase` for another gait. Without legs the body glides along, and `stride`, `cycle` and `duty` only set its speed.

**What you write.** Whatever only your creature has, in the same clips: wings that beat in `[rise]`, `[top]` and `[fall]`, a neck that sways in `[walk]`. Or let it hang in `[chains]`. Distances for the trunk follow the height of `collision`, so take care that it fits.

- `bend = 1.0` makes a knee bend backwards, as a bird's does. Without it, it bends forward.
- A trunk that lies on the ground must not lean: write `coil = 0.0` in each clip, as Naga does.
- For a short clip that repeats quickly, such as the beat of a wing, give `[rise]`, `[top]` and `[fall]` a `length` of about 0.3.

Because there is no list of bones to check against, the build looks at how they hang together: bones of a leg or a chain that do not follow each other, two joints on one point, a bone that hangs on nothing, a leg named like a bone, and a skeleton without a trunk are all named with their line.

Examples: `jalak`, a starling with wings, a tail and a crest, and `naga`, a serpent without legs.

### Facing left

Turning round shows the drawing in a mirror. That is fine for most characters, and nothing has to be written for it. But a scar then changes cheeks, a sword changes hands and a letter on a shirt reads backwards. `[facing_left]` (optional) names what is to keep its side. Each line is a pair that changes roles while the character faces left:

```toml
[facing_left]
an_u = "af_u"            # bones: each does what the other one did
an_l = "af_l"
an_h = "af_h"
staff = "staff_far"      # parts: staff_far is drawn in place of staff
letter = "letter_left"
badge = ""               # a part alone: hidden
```

- **A detail on one side**, such as a scar or a plaster: draw it a second time where it would be seen from the other side, as a part or face part of its own, and pair the two. Pair it with `""` if it cannot be seen from there.
- **Letters**: draw a second one in mirror writing. The mirror turns it round again.
- **A weapon in one hand**: pair the three bones of the arms, so that the far arm strikes. Give the weapon a second bone in the far hand (`staff_far = ["af_h", [x, y]]`) and a second part on it, which may use the same drawing with `art`, and pair both. Where a bone and a part have the same name, one line does for both.
- The second part shows whenever the first one would. `"staff.show"` in a clip switches both, and the second one has no `.show` of its own.
- Bones of legs cannot be paired, because legs step by themselves. Hit areas, effects and the rest of the body are mirrored as before.
- Each part in a pair is a mesh of its own, so pair only what shows.

Example: Kirana holds her staff in the right hand and wears a plaster on the right cheek, whichever way she goes.

### Clips

There are two kinds. All of them have built-in content in `crates/core/src/body/<type>.toml`. **Write only the channels you want to change**, in a section of the same name.

| Looping clip | When |
|---|---|
| `[idle]` | standing |
| `[walk]` `[run]` | walking and running, blended by speed |
| `[brake]` | mixed in when stopping or turning at speed |
| `[crouch]` `[rise]` `[top]` `[fall]` `[land]` | the stages of a jump |

Lengths: `[idle]` 5 seconds, `[crouch]` 0.22 and `[land]` 0.8 (four legs 0.2 and 0.75), the others 1. Change them with `length`; built-in channels with keys past the new length have to be written again, and the build gives a line for each that fits. `[walk]` and `[run]` always last `cycle` × `loops` (4 loops if left out) and ignore `length`.

| One-shot clip | When | Seconds, two and four legs |
|---|---|---|
| `[attack]` | an attack while standing, walking or running | 0.5 and 0.58 |
| `[attack_run]` | optional; used while running if it exists | 0.5 |
| `[attack_air]` | an attack in the air | 0.46 |
| `[attack2]` `[attack3]` ... | optional; the next strikes of the [chain](#chains-of-attacks) | 0.5 |
| `[block]` | the guard; its last pose holds while `block()` is on | 0.16 |
| `[stun]` | being stunned; repeats until the time is over, so its end has to meet its start | 1.5 |
| `[hurt]` | being hit | 0.5 |
| `[defeated]` | falling; the last pose holds until `revive()` | 1.15 and 1.2 |
| `[get_up]` | getting up; its first pose has to equal the last pose of `[defeated]` | 0.95 |
| `[clip.name]` | your own clip, played with `play(&"name")` | 1 |
| `[state.name]` | only for a mascot and a drawn thing: what holds for as long as something is true, see [States that last](#states-that-last) | 1 |

A one-shot clip changes only the channels it writes; the rest keeps following the movement below. While walking or running, legs and hips keep stepping (the list `lower` in the file of the body type), so one `[attack]` is enough for standing and moving.

The built-in `[defeated]` and `[get_up]` fit a slim body. A big body or head sinks into the ground: write both again as a pair, with a smaller `hips.pos` y and a smaller turn of `hips` (lying down, the two-legged body has 92 and 64; Gupala 52 and 54). With `body = "own"` the fall presses the whole body flat where it stands. That suits something low and round; with long legs or a neck, write the pair again with `fresh = true`, so that it folds up or falls over.

Settings of a one-shot clip: `length` (seconds), `fade_in`, `fade_out`, and `fresh = true` to drop everything built in. For attacks: `active = [start, end]`, `hit = [x, y, width, height]` and `combo = [start, end]` (see [Chains of attacks](#chains-of-attacks)). Without `hit`, the hit area is fitted to the collision box.

Names of channels:

- `<bone>`: degrees from the drawn pose, + is clockwise. Arms: negative is forward, -180 is straight up. Body: positive leans forward.
- `<bone>.pos`: shift in px, `<bone>.scale`: size, always as two numbers, `[1, 1]` as drawn. Most used: `hips.pos` (body down is positive y) and `root.scale` (squash and stretch).
- `<leg>.foot`: shift of the foot from where it stands (negative y is lifted). It counts from the ground and does not follow `root.pos`: when a clip of its own lifts the body off the ground, lift both feet by as much or more, or the legs stretch like stilts. `<leg>.roll`: turn of the foot (positive lifts the heel). `"<leg>.scale" = [-1, 1]` points foot and knee backwards, for a wide stance. That needs the foot as its own part with a round ankle.
- `<chain>`: one number per bone.
- `<part>.show`: 1 shows, 0 hides. Only in one-shot clips and `[rest]`. Works for `[face_parts]` too, and for an eye with its eyebrow by its name in `[eyes]` (`"near.show" = 0`), for example for `><` eyes.
- `<name>.opacity`: how much of it is seen, 1 whole, 0 not at all, `0.5` half. The name is a bone, a part, a part of `[face_parts]` or an eye, and everything that rides on it fades along: `"root.opacity"` is the whole character with its shadow, `"head.opacity"` the head with its face. It stands in every clip and state and in `[rest]`, with keys, easing and waves like any other number: `"star.opacity" = [[0.0, 1], [0.2, 0]]`. It fades as one picture, so nothing that lies under its shapes shows through. After a one-shot clip it is back as before, so what shall stay away goes into a [state](#states-that-last), for a mascot or a drawn thing: `[state.gone]` with `fade = 0.6` and `"root.opacity" = 0`. In a game `[defeated]` keeps its last pose, and so what it lets fade. `.show` switches at once, `.opacity` goes slowly.
- Distances in `character.toml` (`.pos`, `.foot`, `stride`, `lift`) are used as they are, in px of the drawing. Only the built-in numbers are fitted to the length of the legs.
- Face: `look` two numbers from -1 to 1 (`[x, y]`), `lid` 0 open 1 closed, `lid_bend` 0 sleepy 1 happy, `brow` -1 angry 1 surprised, `mouth` 0 to 1, `pupil` around 1.

The value is one of these:

- fixed: `an_u = 44.0`; a chain: `tail = [30, 6, -10, -14]`
- keys: `head = [[0.0, 0.0], [0.15, -9.0, 0.5], [0.22, -12.0]]`, each `[second, value, easing towards this key]`. Easing 0.3 to 0.5 shoots off and slows down (good for strikes), above 1 starts slowly, -1.8 is slow at both ends.
- waves: `{ base = 3.5, sin = [[amount, times per clip, delay]], cos = [...], breath = [[amount, delay]], bump = [[amount, when, width]] }`
- blinks: `lid = { keys = [[0.0, 0.1], [5.0, 0.1]], blink = [0.6, 2.1] }`

For chains, `amount`, `delay`, `when` and the second of a key may be `[first bone, more per bone]`, so the tip follows later. In `[walk]` and `[run]`, waves count per step cycle (0.0 is when the foot `ln` or `hn` touches the ground).

Walking and running speed come from the clips: `stride / (duty × cycle) × size`. `stride` is how far a foot travels while it is down, `cycle` the seconds per cycle, `duty` the part of the cycle a foot is down. In `[run]`, a `duty` below 0.5 lets the character fly between steps. Feet do not slide at any speed, so these numbers are safe to change.

### Attacks

An order that works, with a `length` of about 0.6 seconds:

1. 0.00 to 0.16, winding up: the body goes back and turns away (`hips.pos` x negative, `chest` negative), the weapon high behind it.
2. 0.16 to 0.22, the strike: every channel shoots off with easing 0.35, the front foot steps forward (`ln.foot` x about 90), `root.scale` widens.
3. 0.22 to 0.36, hold the last pose almost still. This is where the silhouette is read.
4. The rest returns to the usual stance with easing -1.8.

Start `active` when the weapon visibly arrives (about 0.20), for 0.12. By then the limb or weapon that strikes has to reach into `hit`, not stay at the body. `hit` is written in the coordinates of drawing.svg for a character that faces right, and is mirrored when it faces left.

A weapon that shows only during an attack: make its bone a child of `an_h`, write `"staff.show" = 0` in `[rest]`, then `"staff.show" = [[0.0, 0.0], [0.09, 0.0], [0.091, 1.0], [0.54, 1.0], [0.541, 0.0], [0.62, 0.0]]` in `[attack]`. These numbers are for a clip of 0.62 seconds, so write `length = 0.62` there too. Example: `staff` and `staff_back` of Kirana.

A weapon that is **always held**: its bone is a child of `an_h` as well, but the built-in clips move the arm without knowing about a weapon, so it goes through the ground or the face. Give the weapon a channel of its own in EVERY clip: `idle walk run brake crouch rise top fall land attack attack_air block stun hurt defeated get_up` and your own. Looping clips that do not write it use the angle in `[rest]` (0 if there is none), one-shot clips the angle of the clip below.

Turns go straight from number to number, so -95 and 265 are the same pose but reach it from opposite sides. If a weapon crosses the face between two clips, add or subtract 360 in every clip with that pose. Example: `gada` of Gupala.

If the head covers a hand or claw during a strike, add a copy of that part after `head` in `[parts]`, show it only while attacking, and hide the real one. Example: `leg_strike` and `front_near` of Oren.

Special mouths and looks (gritted teeth, limp) are extra `[face_parts]` that `[rest]` hides (`"name.show" = 0`). Example: `mouth_ouch`.

### Chains of attacks

Write the strikes after the first one as `[attack2]`, `[attack3]` and so on, as many as you like. Each is written like `[attack]`, with its own `length`, `active` and `hit`. Nothing is built in for them, so write every channel that should move.

```toml
[attack2]
length = 0.5
active = [0.1, 0.22]
combo = [0.1, 0.45]
chest = [[0.0, 20.0], [0.15, -15.0, 0.4], [0.3, -13.0], [0.5, 0.0, -1.8]]
```

- `attack()` during a strike goes on with the next one, if it is called between the two seconds of `combo`. Called earlier or later it gives `false`. Without `combo` that is from the start of `active` to the end of the clip. It stands in the clip that is left, so `[attack]` says when `[attack2]` may be asked for.
- The running strike always finishes its `active` part first. After that the next one starts at once.
- After the last strike, after a pause, and after anything that cuts the attack short, the chain starts over with `[attack]`. Attacks in the air have no chain. A run starts with `[attack_run]` if there is one, and goes on with `[attack2]`.
- Start each strike in the pose in which the one before it holds. Then the two join without a jerk.
- For a game each strike is an attack of its own, with its own signals. `strike()` says which one runs, for example to make the last one stronger.

Example: Kirana sweeps down, sweeps back up and thrusts.

### Block and stun

Both are built in for every character, and can be changed like any other clip. A character with a weapon should say where it goes: see `[block]` of Kirana and Gupala, and `[stun]` of Gupala.

```
hero.block()          # guard up, until hero.block(false)
hero.stun(1.5)        # cannot act for a second and a half
```

- While the guard is up, `hurt(push)` from the front does not hurt. The character is pushed by 0.3 of `push`, sends `blocked`, and `hurt()` gives `false`, so a game takes no life. A `push` towards where it faces comes from behind and hurts as always. Without a `push` the guard counts.
- It can walk behind its guard, but not run. `attack()` goes out of the guard, which comes back by itself if it is still held. In the air the guard waits for the ground.
- `stun()` while it is stunned never shortens the stun, only a longer one counts. Being hit meanwhile shows the recoil, and the clock runs on.
- Show stars over the head with an effect: `clips = ["stun"]` and `loop = true`. Example: `daze` of Kirana.

### Your own clips

Add one section to `character.toml` and build. No shared code changes:

```toml
[clip.nod]
length = 0.8
head = [[0.0, 0.0], [0.2, 14.0, 0.5], [0.4, -4.0, -1.8], [0.6, 10.0, -1.8], [0.8, 0.0, -1.8]]
```

Play it with `hero.play(&"nod")`. A full example is `[clip.wave]` of Kirana. Names may hold letters, digits and underscores.

A clip of your own never hits, whatever its name: `active`, `hit` and `combo` do nothing in it, and `bonekit check` and `bonekit build` say so. What should hit is written as `[attack]`, `[attack2]` and so on, `[attack_run]` or `[attack_air]`, and played with `attack()`.

### Ready-made movements

`bonekit move` writes a finished clip into `character.toml`, so a wave or a nod does not begin with an empty line:

```sh
bonekit move pip                                              # what this character can make, and why not the rest
bonekit move pip wave                                         # writes [clip.wave]
bonekit move pip wave --arm left --size small --speed calm
```

| | |
|---|---|
| Say | `wave`, `nod`, `shake_head`, `point` |
| Feel | `cheer`, `think`, `sad`, `sleep`, `surprised`, `angry`, `laugh`, `sneeze`, `dizzy` |
| Move | `pop_in`, `wobble`, `wrong` |

Each is written once for everybody and fitted to yours: to the joints, the length of the arms, the pose in which it stands and the size of the head, so that no hand lies on the face. One without arms waves with a wing, a front paw, its head or all of itself. A movement that the body cannot make is not offered: *think* needs an empty hand that comes to the chin, *sleep* eyes that can shut, and *angry*, *laugh*, *sneeze* and *dizzy* a face. For a component there are `wave`, `pop_in`, `wobble` and `wrong`.

- **Arms are found by the names of their bones**: `arm`, `hand`, `wing`, `paw` or `flipper`, as in `arm_l` or `left_wing`. Other names are not guessed. Then only movements of the whole body are offered.
- **Nothing is overwritten.** If there is a `[clip.wave]`, the new one is `[clip.wave_2]`.
- **It is a beginning.** What is written is a clip like any other. Look at it, `bonekit look pip --clip wave --moments 12`, and change its keys until it belongs to this character: somebody shy waves small and late, somebody heavy slowly.
- **Four of them draw a mouth.** *Angry* gets a frown and clenched teeth, *laugh* an open mouth, *sneeze* a round one and a spray, *dizzy* stars that go round above the head, and each the eyes that go with it. They are drawn into `drawing.svg` in the line and the size of the face that is there, at the place of its mouth, and are seen in these clips only. Their parts are called `mouth_frown`, `eyes_joy`, `dizzy_star_a` and so on. Draw them in your own way if you like: the next movement takes what is there.
- **They need to know where the face is.** `[face]` and `[eyes]` say it. So do names of parts where the face is only drawn: `eyes`, or `eye_l` and `eye_r`, and `mouth` or `smile`. If there is no mouth, a bone called `mouth` says where one belongs. A beak opens and is not drawn over. In the editor nothing has to be named: [press the face once](#adding-a-movement). Without a face only *dizzy* fits, for what has none: a face that is drawn and not named would go on smiling under the stars.
- **Everything else leaves a drawn face as it is.** *Sad* lowers the head and the lids and takes the smile away where `[face]` has them. Where eyes and mouth are part of the body, only the pose can say it.

### Another colour in one clip

Red when it is angry, blue when it is cold, and in every other clip as it is:

```sh
bonekit recolor pip "#E8303A" --clip angry                    # passes over to red and back
bonekit recolor pip "#E8303A" --clip angry --part head        # only the head, with its eyelids
bonekit recolor pip "#E8303A" --clip angry --from 0.4 --to 2  # from this second to that one. --stay: until the clip ends
```

Never change the colours of the drawing for this: they are those of every clip. Each part that has the main colour gets a second drawing in the new one instead, right above the first, and only this clip shows it. Lighter and darker shades go with it. Outlines, pupils, cheeks and everything else in another colour stay. Said again for the same clip, it makes the colour anew.

What it writes can also be written by hand, here for a part `body`:

1. In `drawing.svg` a copy of the group `body` with the id `body_angry` and other colours. Shapes inside it that have an id get a new one too, for no id may be there twice. Nothing else changes.
2. In `[parts]` the line of `body` once more, right below it, as `body_angry`. In `[rest]` `"body_angry.opacity" = 0`. Without it the copy is seen in **every** clip and at rest.
3. Then what points at it: if `[face]` says `after = "body"`, it has to say `after = "body_angry"`, or the copy covers the face. Eyelids have the colour too: copies of `lid` and `lid_low`, and a second line for each eye in `[eyes]` that names them, hidden and shown as the body is.
4. In `[clip.angry]` the keys: `"body_angry.opacity" = [[0.0, 0], [0.5, 1, -1.8], [1.5, 1], [2.0, 0, -1.8]]`.

In this order the files build after every step. The same way shows anything in one clip only, such as a cloud of steam. The clip has to be there before, and a drawn thing for a page has [states](#states-that-last) for it.

### A movement from a film

A movement is imitated by looking, not copied: the order of the poses, the timing and the weight. It comes out right to about a tenth of a second. Angles, fingers and what the body hides do not come out of a film.

1. **See it.** `bonekit look jump.mp4 --moments 16 -o film.png`, then the part where most happens, closer: `--from 0.3 --to 0.7 --moments 12`. For a face or a hand, one moment large: `--from 0.5 --moments 1 --size 900`.
2. **Write down the seconds**: when it winds up, strikes or leaves the ground, is highest, lands, and is at rest again. They become the times of your keys. Count them from the second at which the movement begins.
3. **Say what leads and what follows**, where the weight is, and what the face does. Take that, and not the outline: your character has another body, and may have no arms or four legs.
4. **Decide where it belongs.** What a game does by itself goes into the clip of the game, or it would never be seen there: an attack into `[attack]`, a walk into `[walk]`, a fall into `[defeated]`. **A jump goes into five clips**: up to the second at which the feet leave the ground `[crouch]`, on the way up `[rise]`, at the highest point `[top]`, on the way down `[fall]`, and from the landing on `[land]`. The game moves the character up and down and mixes the three in the air by its speed, so write one pose with a little movement into each of them, and no height. Leave `jump_speed` and `gravity` as they are unless you are asked to change them: levels are built for them. Every other movement becomes a [clip of its own](#your-own-clips), in which `"root.pos"` and the `.foot` of each leg lift it. If a word may mean both, ask: whoever says "jump" usually means the jump of the game.
5. **Write the keys**, and give a clip of its own the `length` of the film or of its part.
6. **Compare.** `bonekit look hero --clip nod --moments 16 -o nod.png` shows the same moments as the sheet of the film. Go through them one by one: is the highest point at the same second, the landing, the rest?

Bonekit shows a character from the side. A turn in the film becomes a moment in which the body is narrow, `"root.scale"` with a small first number, and the game turns the character round. Movement towards the camera cannot be shown.

## Putting it into a game

1. Unpack `bonekit-godot-addon.zip` in your Godot 4 project, or copy `godot/addons/bonekit/` to `res://addons/bonekit/`. Switch on **Bonekit** in Project > Project Settings > Plugins. Once per project is enough.
2. Build or copy the character files into the project, for example into `res://characters/`.
3. Place `res://characters/hero.bonekit` above a floor that has a collision shape, like any other scene. From a script: `load("res://characters/hero.bonekit").instantiate()`.

The importer works only in the editor: it turns a character file into an ordinary scene. An exported game holds that scene, not the `.bonekit` file. After building again, just replace the `.bonekit` file.

Apart from switching on the addon, no project setting is needed, MSAA included. Do not use `scale` on the character node, use `size`.

Without a script you can already try a character: arrows, Shift, `ui_accept` and X. As soon as a script calls `move()`, those keys switch themselves off. `player_input` does it too.

## Controlling it from a script

| Call | Meaning |
|---|---|
| `move(direction, run := false)` | keeps moving until the next call. `direction` -1 to 1; 0 stops, 0.5 is half the speed |
| `jump()` | jumps if it stands on the ground |
| `attack(again := false) -> bool` | picks the attack for standing, running or in the air, or the next strike of the [chain](#chains-of-attacks). `false` if it cannot right now. `attack(true)` cuts a running attack short and starts anew, for games that attack faster than the clip. The old attack sends `attack_finished` before the new one sends `attack_started` |
| `strike() -> int` | which strike of the chain runs: 1 for the first, 0 for none |
| `block(on := true)` | raises the guard until `block(false)` |
| `stun(seconds := 1.0)` | cannot act for that long |
| `hurt(push := Vector2.ZERO) -> bool` | recoils; `push` in px per second. `false` if it did not hurt: blocked, or already defeated |
| `defeat()` | falls and stays down. In the air it drops to the ground first |
| `revive()` | gets up again |
| `play(&"name") -> bool` | one of your own clips |
| `set_state(&"name", on) -> bool`, `set("name", on)` | switches a [state](#states-that-last) of a mascot or a drawn thing on or off |
| `react(&"click") -> bool` | plays what the [file answers](#reactions-in-the-file) to `click`, `double_click`, `hold` or `seen`. `false` if it has nothing for it |
| `look_to(point) -> bool`, `look_ahead()` | its eyes and head go after a point of the world, see [Follow the pointer](#follow-the-pointer), and look ahead again. `false` if nothing of it can follow |
| `set_value(&"name", number) -> bool`, `get_value(&"name") -> float` | gives a [value](#follow-a-number) of a mascot or a drawn thing its number from 0 to 1, and reads the last one given |
| `hit_stop(seconds := 0.07)` | freezes the pose for a moment, so a strike feels heavy |
| `face_towards(direction)` | faces -1 left or 1 right |
| `facing()`, `state()`, `can_act()`, `down` | where it faces; the name of its state; whether it may act; whether it is defeated |

`own_clips()` lists your own clips. `state()` is `idle walk run crouch air land attack block stun hurt defeated get_up` or the name of your own clip. In the Inspector you can set `size` (also while the game runs), `walk_speed`, `run_speed`, `jump_speed`, `gravity`, `reduced_motion` and `hit_mask`. `Engine.time_scale` speeds up the game.

| Signal | When |
|---|---|
| `attack_started` | an attack starts |
| `hit_started`, `hit_ended` | start and end of the part that can hit |
| `hit(target)` | it hits a body or an area of any kind, once per target and attack |
| `attack_finished` | the attack is over, also when cut short |
| `hurt_finished` | the recoil is over, once per call of `hurt()` |
| `blocked` | a hit met the block |
| `stun_finished` | the stun is over, also when defeat ends it |
| `defeat_finished` | it lies still |
| `revived` | it stands and can be controlled |
| `clip_finished(name)` | your own clip ended or was cut short |
| `clip_completed(name)`, `clip_cut(name)` | which of the two it was, right before `clip_finished` |
| `clip_mark(mark, clip)` | your own clip passed one of its [marks](#reactions-in-the-file) |
| `landed` | it touches the ground |
| `footstep(leg)` | a foot comes down, for the sound of steps |

What cuts what short: `defeat`, `hurt`, `stun`, `attack`, `block`, your own clips, from strong to weak; each cuts what comes after it. Stun and block show again if they still hold. Jumping and running do not cut an attack: the legs follow the jump, the body finishes the strike. All functions are safe to call from inside a signal.

The hit area is the node `HitArea`. It is on only between `hit_started` and `hit_ended`, and looks for targets only in the physics layers of `hit_mask` (layer 1 if left alone). There it finds every `StaticBody2D`, `AnimatableBody2D`, `CharacterBody2D`, `RigidBody2D` and `Area2D`, and a `TileMapLayer` with collision. It never finds the character itself, and no other area finds it.

A floor or a wall is a `StaticBody2D` too: if it lies in a layer of `hit_mask`, an attack that reaches it sends `hit` for it, most often an attack in the air. Keep floor and walls in a layer of their own, and put what can be hit, such as a crate, in a layer that `hit_mask` names. Up to 0.1.0-alpha.3 an attack did not find a `StaticBody2D`. The new addon is enough for that: characters do not have to be built or imported again.

So that characters do not block each other but can still be hit, put them in layer 2, leave their `collision_mask` at 1 (the floor) and set `hit_mask` = 2.

### Reduced motion

For players who are sensitive to motion, and for weak devices. One switch on the character, in the Inspector or from a script, or one for the whole game. Both may change while the game runs:

```
hero.reduced_motion = true                            # this character
VectorCharacter.reduced_motion_everywhere = true      # every character
```

| Goes or calms down | Stays as it is |
|---|---|
| Hair, tails, ribbons and everything else in `[chains]` hang still | Walking and running speed, and the steps of the feet |
| The standing body, and the stunned one, holds still and only blinks | Attacks, with the same seconds in which they hit |
| No squash and stretch (`root.scale`), in no clip | Jumps, hurt, defeat and getting up |
| The body does not bob while walking and running, and dips less when it lands | Every signal, in the same moment |
| Turning round is at once, without the quick squeeze | Pictures of slashes and bursts, without turning and growing |
| No dust. Looped effects show their first picture only | `hit_stop()`, which does nothing unless you call it |

Nothing has to be written in `character.toml`. Let the player choose it in the settings of your game, and start with what the system says: `VectorCharacter.reduced_motion_everywhere = DisplayServer.accessibility_should_reduce_animation() == 1`. Read the same switch before your own camera shakes and flashes; Bonekit moves no camera. Try it with M in the preview and in the demo.

It saves a tenth to a quarter of the time the script and the animation take. Drawing costs the same. The first switch takes about 5 ms per kind of character.

### The Rust core, for many characters or slow devices

The addon has two runtimes that do the same. The one in GDScript is always there and needs nothing. The **Rust core** takes well under half of its time with several characters, but it is a library for each platform, which you build yourself and which makes the game larger. Your game does not change: the same functions, the same signals, the same nodes.

**Use it when** several characters are in view at once, when the game shall reach 120 pictures per second on a phone, or when a slow device does not hold 60. **Leave it out** with one or two characters at 60, in games for the web alone, and when the size of the download counts more. Measure first: a game that waits for the graphics card gains nothing.

1. Build it in a copy of the Bonekit repository, with [Rust](https://rustup.rs) 1.94 or newer. Name the platforms of your game, and always the computer you work on, or Godot complains at every start:

   ```sh
   tools/build-core.sh                          # for this computer
   tools/build-core.sh macos android-arm64      # for these two
   ```

2. Copy `godot/addons/bonekit/` into your project, now with the folder `core/` in it, and start Godot anew. Everything else happens by itself.
3. `hero.runtime()` says which one plays: `rust` or `gdscript`.

Where the library is missing, as on the web, the runtime in GDScript plays. The project setting `bonekit/runtime` decides it for all characters: `auto`, `gdscript` or `rust`. `rust` complains in the log when the library is not there.

| Platform | Name for the script | Needs |
|---|---|---|
| macOS | `macos` | Both kinds of processor: `rustup target add aarch64-apple-darwin x86_64-apple-darwin` |
| Linux | `linux-x86_64`, `linux-arm64` | Runs where the C library is as new as at the place of building, at least glibc 2.34 |
| Windows | `windows-x86_64` | Visual Studio Build Tools on Windows, or MinGW elsewhere. Built, but not tried yet |
| Android, 64 bit | `android-arm64` | `rustup target add aarch64-linux-android` and the Android NDK in `ANDROID_NDK_HOME` |
| Web, iOS, Android 32 bit | | Not there. GDScript plays |

One difference: the core works out a pose without looking at the nodes. If a script of yours scales or moves a bone that no clip moves, hair, legs and face do not follow that. With the runtime in GDScript they do.

The library contains [godot-rust](https://github.com/godot-rust/gdext), which is under the MPL 2.0. If you give your game to others, say so in its credits and link to the source.

### An example to copy

The scene: a `Node2D` called Player with the script `player.gd`, a `Node2D` called Enemy with the script `enemy.gd`. Each has one child called `Hero`, which is the character scene. The floor is in layer 1.

```gdscript
# player.gd
extends Node2D

@onready var hero: VectorCharacter = $Hero


func _ready() -> void:
	hero.collision_layer = 2
	hero.hit_mask = 2
	hero.hit.connect(_on_hit)


func _physics_process(_dt: float) -> void:
	hero.move(Input.get_axis("ui_left", "ui_right"), Input.is_key_pressed(KEY_SHIFT))
	if Input.is_action_just_pressed("ui_accept"):
		hero.jump()
	if Input.is_key_pressed(KEY_X):
		hero.attack()


func _on_hit(target: Node2D) -> void:
	hero.hit_stop()
	var foe := target.get_parent()
	if foe.has_method("take_hit"):
		foe.take_hit(hero.facing())
```

```gdscript
# enemy.gd
extends Node2D

var lives := 3

@onready var hero: VectorCharacter = $Hero


func _ready() -> void:
	hero.collision_layer = 2
	hero.move(0.0)     # this script is in control, not the keys
	hero.defeat_finished.connect(_on_defeat_finished)


func take_hit(direction: float) -> void:
	if hero.down:
		return
	lives -= 1
	if lives > 0:
		hero.hurt(Vector2(220.0 * direction, 0.0))
	else:
		hero.defeat()


func _on_defeat_finished() -> void:
	await get_tree().create_timer(2.0).timeout
	lives = 3
	hero.revive()
```

`tests/check.sh` runs both scripts exactly as printed here.

## Putting it into a web page

A page can play a character without Godot. The player is two files that lie side by side, `bonekit.js` and `bonekit.wasm`, 160 KB together when the server compresses them. It moves and paints a character as Godot does; checks on every change hold both to the same pictures.

1. Fetch `bonekit-web-player.zip` from the [releases page](https://github.com/mangerik/bonekit/releases) and unpack it. Releases have it from v0.1.0-alpha.8 on. It holds both files, their licences, and an example page with a mascot that answers a click. The first line of `bonekit.js` names its version. Leave `NOTICES.txt` beside the two files when you put them online.

   Or build both files yourself, from a copy of the repository of Bonekit and with [Rust](https://rustup.rs). They are then in `target/player/`:

   ```sh
   rustup target add wasm32-unknown-unknown
   tools/build-player.sh
   ```
2. Copy `bonekit.js`, `bonekit.wasm` and your character, here `hero.bonekit`, next to this page. Arrows, Shift, space and X move it:

   ```html
   <!DOCTYPE html>
   <meta charset="utf-8">
   <style>canvas { display: block; width: 100%; height: 70vh; }</style>
   <canvas id="game" tabindex="0"></canvas>
   <script type="module">
   	import { Stage } from './bonekit.js';
   
   	const canvas = document.querySelector('#game');
   	const stage = await Stage.on(canvas);
   	const hero = await stage.add('hero.bonekit');
   
   	const keys = new Set();
   	addEventListener('keydown', (e) => {
   		keys.add(e.code);
   		if (e.code === 'Space') hero.jump();
   		if (e.code === 'KeyX') hero.attack();
   	});
   	addEventListener('keyup', (e) => keys.delete(e.code));
   	addEventListener('blur', () => keys.clear());
   
   	stage.ontick = () => hero.move(keys.has('ArrowRight') - keys.has('ArrowLeft'), keys.has('ShiftLeft'));
   	stage.onframe = () => { stage.view = { x: hero.shown.x, y: -220, zoom: canvas.clientHeight / 600 }; };
   	hero.addEventListener('landed', () => console.log('back on the ground'));
   </script>
   ```
3. Look at it through a server, because a page that you open with a double click cannot load `bonekit.wasm`: run `python3 -m http.server` in its folder, then open `http://localhost:8000`.

A character file is large, 0.8 to 4.5 MB for the examples, but shrinks to a quarter or less when the server compresses it. Many servers do that only for types they know, so switch it on for `.bonekit`. The player itself has to come as `application/wasm` to start quickest.

**The stage**

| | |
|---|---|
| `await Stage.on(canvas, { pixels: 2 })` | Starts on a `<canvas>`. Its size on the page counts. `pixels` is the most that one CSS pixel gets, to spare phones |
| `await stage.add(file, { x, y, size, facing })` | Loads a character and puts it there. Fails with the reason if the file cannot be used |
| `stage.view = { x, y, zoom }` | The point of the world in the middle, and CSS pixels for one px of the world. y points down, the floor is at 0 |
| `stage.ontick`, `stage.onframe` | Your functions: before each tick of 1/60 second, for rules; before each picture, for the camera |
| `stage.world` | Your function for walls and platforms: `(hero, { x, y, vx, vy }, dt)` gives back `{ x, y, vx, vy, floor }`. Without it there is a floor at the height `stage.floor` |
| `await stage.addPicture(file, { x, y, depth, every, front })` | A landscape, for example an SVG. `depth` 0 goes along with the view, 1 stands in the world, `every` repeats it |
| `stage.cast` | The characters from back to front |
| `stage.paused`, `stage.close()` | Holds everything; ends it and takes everybody off the stage |

**A character** takes the same orders as [in Godot](#controlling-it-from-a-script), in the spelling of JavaScript: `move(direction, run)`, `jump()`, `attack(again)`, `block(on)`, `stun(seconds)`, `hurt(x, y)`, `defeat()`, `revive()`, `play(clip)`, `react(event)`, `set(state, on)`, `setValue(name, number)`, `getValue(name)`, `lookAt(x, y)`, `lookAhead()`, `hitStop(seconds)`, `faceTowards(direction)` and `place(x, y)`. You read `mascot`, `state`, `strike`, `canAct`, `facing`, `down`, `x`, `y`, `speed`, `onFloor`, `ownClips` and `size`, which you may also set. `remove()` takes it off the stage.

**The signals** are events with the same names: `hero.addEventListener('footstep', (e) => ...)`. `e.detail` is the leg, the clip or what was hit, and for `clip_mark` it is `{ mark, clip }`.

**Hits.** The player does not know what can be hit. While an attack hits, `hero.hitArea` is a box in the world, otherwise it is `null`. Compare it with your targets in `ontick` and tell with `hero.touch(target, x)`; the signal `hit` then comes once for each target and attack.

It follows the setting of the system for reduced motion, also when that changes; `stage.reducedMotion = true` or `false` decides for the page, `null` follows again. Out of view it stands still and costs nothing. When the browser takes the graphics card away and gives it back, it goes on by itself. It needs WebGL 2 and WebAssembly, which current Chrome, Firefox and Safari have. A page with a Content-Security-Policy has to allow `script-src 'wasm-unsafe-eval'` and `img-src data:`.

The demo page of Bonekit uses all of this. It is in `site/`, and `tools/build-page.sh` builds it.

### In a button or a link

**New, and may still change.** `<bonekit-view>` puts a character file into a page with one line of HTML and without a script of your own. It answers whoever uses the button or the link around it. The text, the layout, the focus and what a click does stay with the page. Beside this page lie `bonekit.js` and `bonekit.wasm`, both out of `bonekit-web-player.zip` from the [releases page](https://github.com/mangerik/bonekit/releases) (from v0.1.0-alpha.8 on, or [build them](#putting-it-into-a-web-page)), `send.bonekit` from below and `pip.bonekit`, [the mascot](#a-mascot):

   ```html
   <!DOCTYPE html>
   <meta charset="utf-8">
   <script type="module" src="bonekit.js"></script>
   <style>
   	#send bonekit-view { width: 40px; height: 40px; }
   	#pip { height: 200px; }
   </style>
   <button id="send"><bonekit-view src="send.bonekit"></bonekit-view> Send</button>
   <a id="home" href="#home"><bonekit-view src="send.bonekit"></bonekit-view> Home</a>
   <bonekit-view id="pip" src="pip.bonekit" hover="nod" click="cheer" label="Pip, our turnip"></bonekit-view>
   ```

The element looks for the nearest button, link or other element around it that can have the focus. If there is none, it answers for itself, as Pip does here.

| What a person does | Plays the clip | |
|---|---|---|
| comes with a mouse or a pen | `hover` | Not with a finger |
| presses | `press` | |
| lets go, leaves while pressing, or begins to scroll | `release` | |
| comes with the keyboard | `focus` | When the browser would show the focus, `:focus-visible` |
| clicks, or presses Enter or space | `click` | It is the page's own `click` |

Name your clips like this, or say which clip it is with an attribute of the same name: `hover="nod"`. A clip that the file does not have does nothing. A later clip takes the place of the one that runs, so `click` follows `release` at once. A button that is `disabled` or `aria-disabled="true"` plays nothing.

**The file can say it too:** `[on]` names the clips for a click, a double click, a long press and coming into view, several in turn if you like. See [Reactions in the file](#reactions-in-the-file), `bonekit guide ui`. An attribute goes before it, and it goes before a clip that is called `click`.

**What should last,** such as a hover for as long as the mouse is there or a switch that is on, is no clip but a state of the file, `[state.hover]` and `[state.on]`: see [States that last](#states-that-last), `bonekit guide ui`. They follow the same button by themselves.

**Eyes that follow the mouse** come with `[follow]` in the file, and `follow="off"` switches them off for one element: see [Follow the pointer](#follow-the-pointer).

**Size.** The character as it stands fills the element and keeps its proportions; one with `kind = "ui"` does it with its `box`. Give the element a width and a height in CSS, so that nothing moves while it loads; with only one of them the other follows. What a clip moves further out is painted over the edge and takes no room.

**Out of focus** is a matter of the page and not of the file: `bonekit-view { filter: blur(6px); }` softens the whole figure. With `opacity: 0` beside it and `transition: filter 0.5s, opacity 0.5s` it comes out of nothing into focus when the page takes the two away.

**For people who cannot see it.** Inside a button or a link the picture is hidden from screen readers, so write the name of the button as text or as `aria-label`. Alone it needs `label="..."`, which says who it is; `label=""` means that it only decorates. An element that stands alone cannot be reached with the keyboard: put it into a `<button>` if a click on it does something that matters.

**From a script.** `view.play('cheer')` plays a clip and says whether it does. `view.react('hold')` plays what the file answers to it. `view.set('listening', true)` switches a [state](#states-that-last). `view.setValue('loaded', 0.4)` gives a [value](#follow-a-number) its number. `view.lookAt(x, y)` and `view.lookAhead()` choose [where it looks](#follow-the-pointer). `view.character` is the [character](#putting-it-into-a-web-page), or `null` until it is there; then the element sends `load`, or `error` with the reason. It also sends [`clip_completed`, `clip_cut` and `clip_mark`](#reactions-in-the-file). Another `src` takes the place of the first without a gap.

**An icon that acts.** This paper plane is still until someone comes, and flies off when it is clicked. It is [a drawn thing](#a-drawn-switch-a-loader-an-icon), so it has a box and no bones. This is all of `send/character.toml`:

```toml
[character]
kind = "ui"
box = [10, 10, 100, 100]

[parts]
trail = { at = [16, 104] }
plane = { at = [56, 64] }

[idle]
"trail.scale" = [0, 0]

[clip.hover]
length = 0.5
plane = [[0.0, 0], [0.2, -14, 0.5], [0.5, 0, -1.8]]

[clip.press]
length = 0.3
"plane.scale" = [[0.0, [1, 1]], [0.08, [0.86, 0.86], 0.5], [0.3, [1, 1], -1.8]]

[clip.focus]
length = 0.4
"plane.scale" = [[0.0, [1, 1]], [0.15, [1.1, 1.1], 0.5], [0.4, [1, 1], -1.8]]

[clip.click]
length = 0.9
"plane.pos" = [[0.0, [0, 0]], [0.12, [-10, 10], 0.5], [0.4, [80, -80], 2.0], [0.41, [-60, 60]], [0.9, [0, 0], 0.4]]
"plane.scale" = [[0.0, [1, 1]], [0.2, [1, 1]], [0.4, [0, 0], 2.0], [0.41, [0, 0]], [0.8, [1, 1], 0.5]]
"trail.scale" = [[0.0, [0, 0]], [0.16, [0, 0]], [0.32, [1, 1], 0.5], [0.5, [0, 0], 2.0]]
```

And `send/drawing.svg`:

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 120" width="120" height="120">
<g id="trail" fill="none" stroke="#635BFF" stroke-width="9" stroke-linecap="round">
<path d="M16 104 L52 68"/><path d="M12 76 L30 58"/><path d="M44 108 L62 90"/>
</g>
<g id="plane">
<path d="M110 10 L10 48 L44 63 L72 48 L57 76 L72 110 Z" fill="#635BFF"/>
</g>
</svg>
```

**What it cannot do yet**

- **A mascot as a button breathes, glances and blinks.** Someone alive may do that. For a thing write `kind = "ui"`.
- **What always turns**, as in a sign for loading, belongs in `[idle]`, whose end has to meet its beginning. Say it in words as well.

**When CSS is the better choice.** A plain button is made with CSS: one that changes its colour, grows a little or moves an icon. It needs nothing to load, while the player is 160 KB and every file adds some. `<bonekit-view>` is worth it for what is drawn and alive: a character in the button, a drawn switch, a loader, an icon that acts, a mascot.

The button works as a button before the player is there, when a file is missing and without WebGL; then only the picture is not there. When the browser has lost the graphics card before anything was painted and does not get it back within two seconds, the element says `error` as it does for a missing file, so the real control of a [finished component](#finished-ones-to-take) is seen again. The player never holds back a key or the scrolling, and of the clicks only the one after a [long press that the file answers](#reactions-in-the-file). All elements of a page share one WebGL context. They ask for no frame while they are out of view, or while nothing in them moves. In Chrome on a Mac with M2 Pro, 40 icons of 40 x 40 that all move run at 60 frames per second with 0.5 ms of JavaScript in each; Firefox needs 6 ms for the same.

## Checking

- Look for mistakes and oversights without building: `bonekit check hero`, see [Mistakes and hints](#mistakes-and-hints).
- Play with any character: the preview, see [Seeing changes at once](#seeing-changes-at-once).
- Play the demo of this repository: `godot --path godot`.
- See every move in a row, without touching a key: `godot --path mygame res://addons/bonekit/preview.tscn -- --show`.
- See it as pictures, the best way to judge a movement: `bonekit look hero --clip attack --moments 12 -o attack.png`, see [Looking at it](#looking-at-it).
- Record a film of every move: `godot --path mygame --fixed-fps 60 --write-movie moves.avi res://addons/bonekit/preview.tscn -- --show`. It needs about 250 MB. Do not cover the Godot window meanwhile, or the picture freezes.
- Automatic checks of this repository: `tests/check.sh`, which has to end in `ALL OK`. It builds and checks every folder in `characters/`; a new one there needs its movements recorded once, see [CONTRIBUTING.md](../CONTRIBUTING.md#rules-that-people-enforce). It also checks that the files in `godot/characters/` are what their sources build. Folders that start with `_` are only examples.
- Measure how smoothly it runs: `godot --path godot -- --zoom` (every character in `godot/characters/` attacks at once).

Look for gaps at the joints, parts that are covered or in the wrong order, weapons that go through the ground, strikes hidden behind the head, and a face that smiles while it hurts.

### A test in game conditions: Raka from Lelembut

`godot --path godot --rendering-method gl_compatibility --resolution 408x782 demo/lelembut.tscn` runs Raka in the window, size, speed and jump of the game Lelembut. The keys are on the screen (in Indonesian). Add `-- --duel` to let it play by itself or `-- --measure` to measure how smoothly it runs. The pictures of the game are read from `godot/demo/lelembut_original/`, which is not in git. Without it the scene still runs, without background and comparison.

## Folders from an older version

Turn `character.cfg` into `character.toml` once. The drawing stays as it is. From the folder of this repository, for an old character folder `hero`:

```sh
godot --headless -s tools/to_toml.gd -- hero
bonekit build hero -o mygame/characters
```

Comments and order stay, and `character.cfg` may be deleted afterwards. In folders of version 1, run, brake, attack, hurt, fall and get up come from the built-in poses of the body type.

In a game that used the older tool, replace the `.scn` files with the new `.bonekit` files and change their addresses in scenes and scripts. Delete `res://karakter/runtime/`, because the addon holds its content now. Do not mix versions.

## Limits

- A skeleton of your own gets general poses for the whole body only. Wings, extra arms and a swimming or flying way of moving are yours to write.
- Turning round is a quick mirror. What has to keep its side needs a second drawing, see [Facing left](#facing-left).
- The movement of feet and face and the one-shot clips look right only while the game runs, not in the preview of the editor's AnimationPlayer.
- The character scene is made anew at every import and cannot be edited. Make an inherited scene (New Inherited Scene) to add nodes.
- Flashing a colour with `modulate` on the character is safe. With alpha below 1, overlapping parts show through each other. To let a character fade, write `"root.opacity"` in a clip or a state.
- Dust is still a small bitmap, so it looks soft up close.
- Shown much smaller than `size` in `character.toml` (about half), edges become less smooth. Build again with the size you use.
- While it lies on the ground, the collision box still stands upright.
- In a Web export Chrome's console shows `WebGL: INVALID_OPERATION: bindBuffer` when a hidden part appears. This is [a mistake in Godot 4.7](https://github.com/godotengine/godot/issues/124726), corrected in 4.8. The picture stays right.
- In the Compatibility renderer the number of meshes with bones is what costs time, not the number of points. Neighbouring parts are merged automatically; every part with a `.show` or an `.opacity` breaks that merge, so use it sparingly. Oren, Kirana, Gupala and Raka together: almost every frame below 33 ms on a Mac with M2 Pro. Not measured on a phone.
