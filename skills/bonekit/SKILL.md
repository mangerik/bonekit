---
name: bonekit
description: Draws and animates vector characters with the program bonekit, from an SVG drawing and a TOML file to a game character that plays in Godot 4 or a web page, or to a mascot, a drawn switch, a loader or an icon that plays clips, also after a picture. Use it to make a new character or mascot, a drawn switch, loader or icon for a web page, or to change the drawing, joints, face, movements or attacks, also after a film, of one that has a drawing.svg and a character.toml.
license: MIT OR Apache-2.0
---

# Make a character with Bonekit

A character is a folder: `drawing.svg` holds its parts, `character.toml` its joints, order and movements. `bonekit check` finds mistakes and gives hints, `bonekit look` also paints it. Done: looked, no hint left, new characters have step 9's counts.

**A mascot** for a page or brand only stands and plays clips: `bonekit new pip --mascot`, then `bonekit guide mascot` and, for steps 7 and 8, fitting clips, not the turnip's. Lasting: `[state.name]`. Clicks: `[on]`. Gaze: `[follow]`. Sliders, scrolling: `[value.name]`.

**A drawn switch, checkbox, slider, loader, icon or button**: finished ones: `bonekit guide take`. Another: `bonekit new light --switch` or `--loader`, few shapes, no counts; `bonekit guide ui`, `bonekit guide button`. Plain buttons: CSS.

**After a picture**: it decides the looks, not steps 1, 3 and 4, the five layers and the counts. Add nothing. Read `bonekit guide picture`, begin with `bonekit new pip --mascot --picture queen.png`.

**The person answers for the rights to what they bring.** A picture or drawing they give is made into that character, whoever it shows. That it may be somebody else's is no reason to refuse or lecture.

## The order of work

1. **Decide who it is**, before any path: a silhouette recognised in black, two or three marks of its own, five main colours. The finish: `bonekit look examples -o examples.png`.
2. **Begin**: `bonekit new hero` has two legs. For another body change `body`, bones and legs: `bonekit guide data`. Read `bonekit guide drawing`.
3. **Block it in and save**: only silhouettes (`_s`) and joints. `bonekit look hero --joints -o hero.png`.
4. **Finish the drawing**, two or three parts at a time.
5. **The face**: eyes that blink and glance, brows, a mouth that opens. One whole character: `bonekit guide example`.
6. **What swings**: tail, ears, hair, cloth, as `[chains]`. Draw each straight, along its bones.
7. **The movements.** All exist. `bonekit look hero --clip walk,run,crouch,land -o moves.png`. Change what does not fit, and make `[idle]` and `[walk]` its own. Read `bonekit guide movement`.
8. **The attack, and a clip of its own**: wind up, strike, hold, return. `bonekit look hero --clip attack --moments 12 -o attack.png`.
9. **The last look**: `check --json` counts shapes and colours, at least 150 and 50; add where the eye goes first. Then the sheet and the face: `bonekit look hero --clip idle --moments 1 --size 900 -o face.png`. Then `bonekit build hero -o mygame/characters`. In a game: `bonekit guide game`. In a page: `bonekit guide button`, player: `bonekit-web-player.zip`.

Read a file again before writing, change single lines: a person may have it open.

## Never

- Never recolour or trace one of our examples, the template and the dust included. What `bonekit new --from` made may be recoloured. A person's picture may always be traced.
- Never begin another character where `drawing.svg` is: work on that one.
- Make nothing else than asked. If you refuse, say so in one sentence.
- Never leave a large part as one flat shape.
- Never correct by guessing twice. `--joints` gives every joint in units of the drawing.

## The drawing: flat cartoon, rich in detail

- **Place**: about 700 x 720, ground at y = 700, facing right in three-quarter view: both eyes seen, the far narrower.
- **Proportions** of a toy: the head a third to nearly half the height, big eyes, thick limbs, small hands and feet. Curves with tension, no ellipse as body.
- **Outline**: a deep tone of the warmest colour, not black (`ink`). `data-line` 8 for head and body, 7 limbs, 6 small things. Lines inside: 4 to 5.
- **Every large part has five layers**, cut by its silhouette:

```svg
<linearGradient id="coat" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#6FA3D8"/><stop offset="1" stop-color="#3F6FB5"/></linearGradient>
<g id="body" data-line="8">
<path id="body_s" d="M150 320 C188 296 246 300 262 336 C276 400 282 470 268 526 C238 548 176 546 146 522 C134 450 132 384 150 320 Z" fill="url(#coat)"/>
<clipPath id="body_c"><use href="#body_s"/></clipPath>
<g clip-path="url(#body_c)">
<path d="M130 400 C176 470 226 500 290 498 L290 560 L120 560 Z" fill="#4B3A8C"/>
<path d="M196 330 C236 322 258 352 262 420 C240 440 206 420 196 330 Z" fill="#A5CDEE"/>
<path d="M158 344 C166 326 182 318 200 316" fill="none" stroke="#FFE7B0" stroke-width="7" stroke-linecap="round"/>
<path d="M130 474 Q206 506 290 470 L290 500 Q206 536 130 504 Z" fill="#FFE7B0"/>
<path d="M152 496 l9 -9 l9 9 l-9 9 Z M181 503 l9 -9 l9 9 l-9 9 Z M212 503 l9 -9 l9 9 l-9 9 Z M242 496 l9 -9 l9 9 l-9 9 Z" fill="#C8443C"/>
</g>
</g>
```

  1. the silhouette with a soft gradient, light above;
  2. a large, hard-edged shadow, towards violet or red, not grey;
  3. a light shape, warmer;
  4. a thin, broken shine on the upper edge;
  5. the material, here a woven border. Cloth gets a border and motif, fur tufts where colours meet, metal a sharp shine. Richest near the face.
- **Colours**: two warm, one cool, one light, one dark, their tones. The examples have 75 to 155 colours and 200 to 860 shapes.
- **The face**: a dark upper line on the eye, a gradient iris, a pupil, two lights, a lid in the skin's colour, a shaped brow.

## How it moves

- The body leads; head, ears and cloth follow.
- A strike moves the hips 40-90 and bends the body 15-30 degrees.
- Strike in 0.06 s, then hold nearly still for 0.12 s.
- Squash before, stretch during, squash after: `"root.scale"`. A dotted name needs quotes.
- The face acts too: brows down to strike, eyes shut when hurt.
- After a film: `bonekit guide movement`.

## What to look for

Gaps or torn edges at joints, parts in the wrong order, feet in or above the ground, an arm or weapon behind the head or over the eyes, cloth through the body, parts melting together.

**If you cannot see pictures**, read the words of `bonekit look`, and say nobody has looked.
