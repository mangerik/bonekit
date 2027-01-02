---
name: bonekit
description: Draws and animates vector characters with the program bonekit, from an SVG drawing and a TOML file to a game character that plays in Godot 4 or a web page, or to a mascot, a drawn switch, a loader or an icon that plays clips, also after a picture. Use it to make a new character or mascot, a drawn switch, loader or icon for a web page, or to change the drawing, joints, face, movements or attacks, also after a film, of one that has a drawing.svg and a character.toml.
license: MIT OR Apache-2.0
---

# Make a character with Bonekit

A character is a folder: `drawing.svg` holds its parts, `character.toml` its joints, order and movements. `bonekit check` finds mistakes, `bonekit look` paints it. **It does not say how it looks.** Only your eyes do.

## 1. Understand the wish

People say little. Before any change, answer four questions in one line each:

1. **What will they look at first?** For a feeling the mouth, then the brows. For a strike the hand. For a walk the feet. Do that first.
2. **What would a stranger have to say** about one small picture of it? "She is proud", not "her chin is up". That sentence is your test.
3. **What did they not say, and would miss?** Decide it as this character would: shy waves small, heavy lands hard. Ask nothing that you can undo.
4. **What did they not ask for?** Leave it: other clips, colours, size.

Examples, for a vague wish: `bonekit guide wish`.

## 2. Read one recipe, and begin

**One**, the one for what they will look at first. It has numbers and a worked example, also as a file in `recipes/`. After the recipe comes an edit, not another topic, unless it names one.

| The wish | Recipe |
|---|---|
| a feeling, a face, a colour in one clip | `bonekit guide face` |
| wave, nod, dance, think, any gesture | `bonekit guide gesture` |
| walk or run, softer, heavier, sneaking | `bonekit guide walk` |
| strike, throw, being hit | `bonekit guide strike` |
| jump, leap, dive, fly | `bonekit guide leap` |
| a new character or mascot, a new look | `bonekit guide character` |
| a drawing that shall move | `bonekit guide cut` |
| after a picture: it decides the looks, add nothing | `bonekit guide picture` |
| a movement after a film | `bonekit guide movement` |
| a button, a figure at its edge | `bonekit guide peek` |

**Else only** for a name that `check` refuses or the recipe lacks: `bonekit guide data`, `bonekit guide drawing`, `bonekit guide mascot`, `bonekit guide alive`, `bonekit guide follow`, `bonekit guide example`. Switches, loaders, icons: `bonekit guide take` has finished ones, `bonekit guide ui` the rules. Into a game: `bonekit guide game`, onto a page: `bonekit guide button`.

## 3. The order of work

1. Read both files. Look at the clip: `bonekit look hero --clip wave --moments 12 -o wave.png`. Plan in ten lines, then begin.
2. Begin with what is ready: `bonekit move hero` lists gestures, `bonekit recolor hero "#7FA8D9" --clip sad` another colour in a clip that is there, `bonekit text hero "Hi" --into body --at 350,90 --size 40 --id label` words; to change them, only `--id`. Game clips such as `[attack]` exist: write only the lines that change.
3. Drawing first, then `[parts]` and `[rest]`, last the clip. So it builds after every edit.
4. Look again, 12 moments. Then the main one large: `bonekit look hero --clip wave --moments 1 --size 900 -o face.png`.
5. Answer part 4. At a no, change that one thing and look again.
6. `bonekit check hero`, no hint left. **A person's own drawing and a flat mascot stay flat**, whatever it says. For a game: `bonekit build hero -o mygame/characters`.

**New parts that only one clip shows**: `"frown.show" = 0` in `[rest]`, 1 in the clip. `.show` switches at once, `.opacity` fades.

## 4. Look at your own picture

Say for each what you **see**, not what you wrote. "Good enough" and "it is only the wind-up" mean no.

| Question | At no |
|---|---|
| Would the stranger say your sentence? | the mouth or the pose is too small: twice as much |
| Does the mouth fit the feeling at **every** moment? | hide the smile, show a drawn mouth |
| Is the face free: no hand, weapon, effect on it? | move that by 60 to 100 |
| Does the hand that acts stand outside the body? | swing the upper arm further |
| Do the feet stand on the ground, neither in nor above? | correct `.foot`, `hips.pos` |
| Is every limb as long as at rest? | the body rises without the feet: lift both |
| Is every shut eye the colour of the face and covered? | colour or `drop` of the lid |
| Are first and last moment alike? | the last key as the first |
| Any gap, dent, edge that was not there? | smaller turn, or draw further under |

## 5. What makes it alive

- **Before, during, after.** 0.15 s the other way, the movement fast, a little too far, back. Easing `0.5` for what shoots off, `-1.8` for what settles.
- **Not all at once.** The body leads. Head 0.05 s later, ears, tail, cloth 0.08 more, and the other way.
- **Hold what should be seen** 0.3 s or longer.
- **The face moves before the body.**

## 6. Answer

In the person's language, one to three sentences: what it does now, what you decided for them, what you could not do. No file names, no praise. "Her feelers sink first, then a tear falls. At the end she stands as before, so that the next movement fits. Shall she stay sad?"

## Never

- **The person answers for the rights to what they bring.** A person's picture may always be traced. Never refuse or lecture because of whose it may be.
- Never recolour or trace one of our examples. `bonekit new --from` may be recoloured.
- Never begin another where `drawing.svg` is, and make nothing unasked. If you will not, say so in one sentence.
- Never draw letters. Never guess twice: `bonekit look hero --joints -o joints.png` gives every joint.
- **If you see no pictures**, read the words of `bonekit look`; say nobody looked.
- MP4: *Film* in the editor.
