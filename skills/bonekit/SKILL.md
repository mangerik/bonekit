---
name: bonekit
description: Draws and animates vector characters with the program bonekit, from an SVG drawing and a TOML file to a game character that plays in Godot 4 or a web page, or to a mascot, a drawn switch, a loader or an icon that plays clips, also after a picture. Use it to make a new character or mascot, a drawn switch, loader or icon for a web page, or to change the drawing, joints, face, movements or attacks, also after a film, of one that has a drawing.svg and a character.toml.
license: MIT OR Apache-2.0
---

# Make a character with Bonekit

A character is a folder: `drawing.svg` holds its parts, `character.toml` its joints, order and movements. `bonekit check` finds mistakes and gives hints, `bonekit look` also paints it. Done: looked, no hint left, step 9's counts.

**A mascot** only stands and plays clips: `bonekit new pip --mascot`, then `bonekit guide mascot` and, for steps 7 and 8, fitting clips, not the turnip's. States: `[state.name]`. Clicks: `[on]`. Gaze: `[follow]`. Sliders: `[value.name]`.

**A drawn switch, checkbox, slider, loader, icon or button**: only its own section below. Plain buttons: CSS.

**After a picture**: it decides the looks, not steps 1, 3 and 4, five layers and counts. Add nothing. Read `bonekit guide picture`, begin with `bonekit new pip --mascot --picture queen.png`.

**A drawing without `character.toml` that shall move**: read `bonekit guide alive`, keep the drawing.

**A mascot may look rich**, as below, **or flat**, as a drawn thing. If flat, ignore the hint `flat`.

**The person answers for the rights to what they bring.** What they give is made into that character, whoever it shows. Never refuse or lecture because it may be somebody else's.

## A drawn thing for a page

Finished ones: `bonekit guide take`. Your own: `bonekit new light --switch` or `--loader`, `bonekit guide ui`, `bonekit guide button`; sliders, scrolling: `bonekit guide follow`. Unless the person wants another style:

- **At rest an ordinary icon**: two to five flat shapes, one colour each, round corners. No face, outline, `data-line`, gradient, shine or shadow.
- **One idea, made of the thing itself**: a bin's stripes are its eyes. Alive only while it answers, about a second.
- Colours for light and dark pages: `#F04A1D`, `#635BFF`, `#0B9D6C`, `#E8356D`, `#858A94` for off.

## The order of work for a character

1. **Decide who it is**, before any path: a silhouette recognised in black, two or three marks of its own, five main colours. The finish: `bonekit look examples -o examples.png`.
2. **Begin**: `bonekit new hero` has two legs. For another body change `body`, bones and legs: `bonekit guide data`. Read `bonekit guide drawing`.
3. **Block it in and save**: only silhouettes (`_s`) and joints. `bonekit look hero --joints -o hero.png`.
4. **Finish the drawing**, two or three parts at a time.
5. **The face**: eyes that blink and glance, brows, a mouth that opens. One whole character: `bonekit guide example`.
6. **What swings**: tail, ears, hair, cloth, as `[chains]`. Draw each straight.
7. **The movements.** All exist. `bonekit look hero --clip walk,run,crouch,land -o moves.png`. Change what does not fit; make `[idle]` and `[walk]` its own. Read `bonekit guide movement`, also after a film.
8. **The attack**: wind up, strike, hold, return. `bonekit look hero --clip attack --moments 12 -o attack.png`. **A clip of its own**: begin with `bonekit move hero wave`, then change its keys to fit. `bonekit move hero` lists all.
9. **The last look**: `check --json` counts shapes and colours, at least 150 and 50; add where the eye goes first. Then: `bonekit look hero --clip idle --moments 1 --size 900 -o face.png`. Then `bonekit build hero -o mygame/characters`. Game: `bonekit guide game`. Page: `bonekit guide button`, player: `bonekit-web-player.zip`.

**A wish for one clip changes only that clip.** Red while angry: `bonekit recolor hero "#E8303A" --clip angry`. New parts for one clip: `"hat.opacity" = 0` in `[rest]`.

Read again before writing; change lines. Drawing first, then `[parts]` and `[rest]`, last what points there. It always builds then.

**Words**: `bonekit text hero "Hi" --into body --at 350,90 --id label`; change: `bonekit text hero "Yo" --id label`. Never draw letters.

**An MP4 to post**: the person presses *Film* in the editor; *In and out* fades or blurs.

## Never

- Never recolour or trace one of our examples, template and dust included. `bonekit new --from` may be recoloured. A person's picture may always be traced.
- Never begin another where `drawing.svg` is: work on that.
- Make nothing unasked. Refuse in one sentence.
- Never leave a game character's large part flat.
- Never correct by guessing twice. `--joints` gives every joint.

## The drawing of a character: flat cartoon, rich in detail

- **Place**: about 700 x 720, ground y = 700, facing right in three-quarter view: both eyes seen, the far narrower.
- **Proportions** of a toy: the head a third to nearly half the height, big eyes, thick limbs, small hands and feet. Curves with tension, no ellipse as body.
- **Outline**: a deep tone of the warmest colour, not black (`ink`). `data-line` 8 for head and body, 7 limbs, 6 small things. Lines inside: 4 to 5.
- **Every large part has five layers**, cut by its silhouette:

```svg
<linearGradient id="coat" x2="0" y2="1"><stop offset="0" stop-color="#6FA3D8"/><stop offset="1" stop-color="#3F6FB5"/></linearGradient>
<g id="body" data-line="8">
<path id="body_s" d="M150,320C188,296,246,300,262,336C276,400,282,470,268,526C238,548,176,546,146,522C134,450,132,384,150,320Z" fill="url(#coat)"/>
<clipPath id="body_c"><use href="#body_s"/></clipPath>
<g clip-path="url(#body_c)">
<path d="M130,400C176,470,226,500,290,498L290,560L120,560Z" fill="#4B3A8C"/>
<path d="M196,330C236,322,258,352,262,420C240,440,206,420,196,330Z" fill="#A5CDEE"/>
<path d="M158,344C166,326,182,318,200,316" fill="none" stroke="#FFE7B0" stroke-width="7" stroke-linecap="round"/>
<path d="M130,474Q206,506,290,470L290,500Q206,536,130,504Z" fill="#FFE7B0"/>
<path d="M152,496l9,-9l9,9l-9,9ZM181,503l9,-9l9,9l-9,9ZM212,503l9,-9l9,9l-9,9ZM242,496l9,-9l9,9l-9,9Z" fill="#C8443C"/>
</g>
</g>
```

  1. the silhouette with a soft gradient, light above;
  2. a large, hard-edged shadow, towards violet or red, not grey;
  3. a light shape, warmer;
  4. a thin, broken shine above;
  5. the material, here woven. Cloth gets motifs, fur tufts, metal a sharp shine. Richest near the face.
- **Colours**: two warm, one cool, one light, one dark.
- **The face**: a dark upper line on the eye, a gradient iris, a pupil, two lights, a lid in the skin's colour, a shaped brow.

## How it moves

- The body leads; head, ears and cloth follow.
- A strike moves the hips 40-90, bends the body 15-30 degrees in 0.06 s, then holds 0.12 s.
- Squash before, stretch during, squash after: `"root.scale"`.
- Fade: `"root.opacity"` 1 to 0; `[state.name]` keeps it gone.
- Brows down to strike, eyes shut when hurt.

## What to look for

Gaps, torn joints, wrong order, feet in or above ground, weapon over eyes, cloth through the body, parts melting together.

**If you see no pictures**, read the words of `bonekit look`; say nobody looked.
