# A new character, or a new look

**After a picture** the picture decides the looks, and none of this counts: add nothing, begin with `bonekit new pip --mascot --picture queen.png` and read `bonekit guide picture`.

**Done** is a new character when you have looked at it, `check` has no hint left, and step 9 has its counts. Before that, go on.

## 1. The order of work

1. **Decide who it is**, before any path: a silhouette recognised in black, two or three marks of its own, five main colours, and how name, trade or thing become the body. Not "a fox", but "a young fox who thinks he is a knight". The finish that is expected: `bonekit look examples -o examples.png`.
2. **Begin**: `bonekit new hero` has two legs and every movement. For another body, such as four legs, change `body`, bones and legs: `bonekit guide data`. Read `bonekit guide drawing`. A mascot only stands and plays clips: `bonekit new pip --mascot`, then `bonekit guide mascot`.
3. **Block it in and save**: only silhouettes (`_s`) and joints. `bonekit look hero --joints -o hero.png`.
4. **Finish the drawing**, two or three parts at a time, each edit so that it builds.
5. **The face**: eyes that blink and glance, brows, a mouth that opens. It gets the most time. One whole character: `bonekit guide example`.
6. **What swings**: tail, ears, hair, cloth, as `[chains]`. Draw each straight; in `[rest]` it gets its bend.
7. **The movements.** All exist. `bonekit look hero --clip walk,run,crouch,land -o moves.png`. Change what does not fit; make `[idle]` and `[walk]` its own. Read `bonekit guide movement`.
8. **The attack**: wind up, strike, hold, return. What it holds is what it strikes with. `bonekit look hero --clip attack --moments 12 -o attack.png`. Then one clip that only this one would do.
9. **Is it rich?** `bonekit check hero --json` counts shapes and colours, **at least 150 and 50**. With fewer, add where the eye goes first: what it wears, what it carries, pattern, material. Count again. Never leave a large part flat. A drawn, flat mascot has no outline and no gradient, needs about 35 and 13, and the hint that it is flat does not count for it.

## 2. The drawing: flat cartoon, rich in detail

- **Place**: about 700 x 720, ground y = 700, facing right in three-quarter view: both eyes seen, the far narrower.
- **Proportions** of a toy: the head a third to nearly half the height, big eyes, thick limbs, small hands and feet. Curves with tension, no ellipse as body.
- **Outline**: a deep tone of the warmest colour, not black (`ink`). `data-line` 8 for head and body, 7 limbs, 6 small things. Lines inside: 4 to 5.
- **Every large part has five layers**, cut by its silhouette:

```svg
<linearGradient id="coat" x2="0" y2="1"><stop offset="0" stop-color="#6FA3D8"/><stop offset="1" stop-color="#3F6FB5"/></linearGradient>
<g id="body" data-line="8">
<path id="neck" fill="#C97A48" stroke="#3B1426" stroke-width="12" d="M180 250H228V330H180Z"/>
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

## 3. Look, in this order

1. Small, 200 high: who is it? Are its marks seen?
2. The face large: `bonekit look hero --clip idle --moments 1 --size 900 -o face.png`. Ears like horns? Lids like glasses?
3. Shut eyes: the moment of a blink in `[idle]`.
4. `walk,run,attack,hurt` on one sheet: is the face covered, does a part come off?
5. `defeated,get_up`: does something sink into the ground?
