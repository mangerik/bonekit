---
name: bonekit
description: Draws and animates vector characters with the program bonekit, from an SVG drawing and a TOML file to a game character that plays in Godot 4 or a web page, or to a mascot that plays clips, also after a picture. Use it to make a new character or mascot, or to change the drawing, joints, face, movements or attacks, also after a film, of one that has a drawing.svg and a character.toml.
license: MIT OR Apache-2.0
---

# Make a character with Bonekit

A character is a folder with two text files: `drawing.svg` holds its parts, `character.toml` its joints, their order and the movements. `bonekit check` finds mistakes and gives hints, `bonekit look` paints it, with the same hints. Done: looked, no hint left, new characters have step 9's counts.

**A mascot** for a page or brand only stands and plays clips: `bonekit new pip --mascot`, then `bonekit guide mascot` and, in place of steps 7 and 8, clips that suit it: the new folder's are its turnip's.

**After a picture** from the person: it decides the looks, not steps 1, 3 and 4, the five layers and the counts. Add nothing to it. Read `bonekit guide picture`, begin with `bonekit new pip --mascot --picture queen.png`, compare with `bonekit look pip --picture -o both.png`.

## The order of work

1. **Decide who it is**, before any path: a silhouette recognised in black, two or three marks only this character has, five main colours. The finish expected: `bonekit look examples -o examples.png`.
2. **Begin**: `bonekit new hero` has two legs. For another body change `body`, bones and legs: `bonekit guide data`. Read `bonekit guide drawing`.
3. **Block it in and save**: only the silhouettes (`_s`) and the joints. `bonekit look hero --joints -o hero.png`.
4. **Finish the drawing**, two or three parts at a time, with the recipe below.
5. **The face**: eyes that blink and glance, brows, a mouth that opens. One whole character: `bonekit guide example`.
6. **What swings**: tail, ears, hair, cloth, as `[chains]`. Draw each straight, along its bones.
7. **The movements.** All exist. Look, four on a sheet: `bonekit look hero --clip walk,run,crouch,land -o moves.png`. Change what does not fit, and make `[idle]` and `[walk]` its own. Read `bonekit guide movement`.
8. **The attack, and a clip of its own**: wind up, strike, hold, return. `bonekit look hero --clip attack --moments 12 -o attack.png`.
9. **The last look**: `check --json` counts shapes and colours, at least 150 and 50; add where the eye goes first. Then the whole sheet, and the face, `bonekit look hero --clip idle --moments 1 --size 900 -o face.png`. Then `bonekit build hero -o mygame/characters`. In a game: `bonekit guide game`.

Read a file again before writing, and change single lines: a person may have it open.

## Never

- Never recolour or trace an example, the template and the dust included; the person's own may be.
- Never leave a large part as one flat shape.
- Never correct by guessing twice. Look, measure, change. `--joints` gives every joint in units of the drawing.

## How it is drawn: flat cartoon, rich in detail

- **Place**: about 700 x 720, ground at y = 700, facing right in three-quarter view: both eyes in sight, the far one narrower.
- **Proportions** of a toy: the head a third to nearly half of the height, big eyes, thick limbs, small hands and feet. Curves with tension, a straight side against a round one, no ellipse as a body.
- **Outline**: one dark colour that is not black, a deep tone of the warmest colour (`ink`). `data-line` 8 for head and body, 7 for limbs, 6 for small things. Lines inside are 4 to 5 wide.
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
  2. a large shadow with a hard edge, its hue towards violet or red, not grey;
  3. a light shape, warmer;
  4. a thin, broken shine on the upper edge;
  5. the material, here a woven border. Cloth gets a border and a motif, fur gets tufts where colours meet, metal a sharp shine. The richest detail is near the face.
- **Colours**: two warm, one cool, one light, one dark, and tones of them. The examples have 75 to 155 colours and 200 to 860 shapes.
- **The face carries the character**: a dark upper line on the eye, an iris with a gradient, a pupil, two lights, a lid in the colour of the skin, a brow with a shape.

## How it moves

- The body leads, then follow head, ears and cloth.
- Small numbers look dead. A strike moves the hips by 40 to 90 and bends the body by 15 to 30 degrees.
- Strike in 0.06 s, then hold nearly still for 0.12 s.
- Squash before, stretch during, squash after: `"root.scale"`. A dotted name needs quotes.
- The face acts too: brows down in the strike, eyes shut when hurt.
- After a film: `bonekit look jump.mp4 --moments 16 -o film.png` shows its moments. How to imitate them: `bonekit guide movement`.

## What to look for in the pictures

Gaps or torn edges at the joints. Parts in the wrong order. Feet in the ground or above it. An arm or weapon behind the head or over the eyes. Cloth through the body. Parts of one colour that melt together.

**If you cannot see pictures**, read the words of `bonekit look`, and say nobody has looked yet.
