# A new character, or a new look, for a small model

**After a picture** the picture decides the looks, not this: add nothing, begin with `bonekit new pip --mascot --picture queen.png` and read `bonekit guide picture`.

## 1. Decide, before any path

Five lines, then draw:

1. **Who**: age, mood, trade. Not "a fox", but "a young fox who thinks he is a knight".
2. **The one sign** seen from afar, in black: a scarf longer than he is, a lid as a hat. Large. Two at most.
3. **Five colours**: two warm, one cool, one light, one dark. The sign gets one that occurs nowhere else.
4. **The idea**: how do name, trade or thing become the body? A coffee pot: handle = arm, lid = hat.
5. **How it moves**.

## 2. Keep the rig, change the drawing

`bonekit new hero` stands, walks, runs, jumps and strikes, and has every joint. **Keep its names, joints and order of parts**, and redraw part after part around them. Arm and leg are drawn once and used twice, the far one darker. For a mascot `bonekit new pip --mascot`. Four legs or another body: `bonekit guide data`.

**Draw at once, in four edits, each of which builds.** An answer has a limit, and your thoughts count in it. Whoever thinks it all out first is cut off, and **nothing** is saved. No coordinates in your thoughts, at most 50 lines in one answer:

1. only the group `head`: skull, ears, snout, 12 lines. Then the group `body` with the sign, rough. Look, small.
2. the face: eyes, lids, brows, `smile`, `mouth`, with their lines in `[face]`, `[eyes]`, `[face_parts]`. Look, large.
3. arm, leg, tail, ears. `walk,attack` on one sheet.
4. one clip only it would do, and a correction of the worst that you saw.

The face for the head of the template. With your own head all numbers move and grow too. Every name is an id in the drawing:

```toml
[face]
bone = "head"
after = "head"
eye_travel = [5, 4]
mouth_open = "mouth"
mouth_closed = "smile"

[eyes]
near = { eye = "eye_near", at = [184, 205], iris = "iris", iris_at = [185, 206], iris_pivot = [184, 206], pupil = "pupil", glint = "glint", lid = "lid", lid_low = "lid_low", lid_at = [184, 184], drop = 44, brow = "brow_near", brow_at = [182, 172], depth = [3, 2], brow_depth = [3, 2], tilt = 0.2 }
far = { eye = "eye_far", at = [248, 206], iris = "iris", iris_at = [249, 207], iris_pivot = [184, 206], pupil = "pupil", glint = "glint", lid = "lid", lid_low = "lid_low", lid_at = [184, 184], drop = 44, width = 0.84, brow = "brow_far", brow_at = [250, 172], depth = [4, 2], brow_depth = [4, 2], tilt = -0.2 }

[face_parts]
smile = { at = [226, 248], depth = [4, 2] }
mouth = { at = [226, 250], depth = [4, 2] }
```

## 3. Draw

- About 530 to 700 high, on the ground at y = 700, facing right in three-quarter view: the far eye narrower (0.8).
- **Head two fifths of the height**, eyes a quarter of the head, limbs thick and short, feet larger than hands.
- Curves with tension. No ellipse as a body, no straight line longer than a hand.
- Outline in a deep tone of the warmest colour, never black: `data-line` 8 for head and body, 7 limbs, 6 small things.
- Each large part: its silhouette, **one** shadow with a hard edge, one light, one thing that says what it is made of:

```svg
<linearGradient id="coat" x2="0" y2="1"><stop offset="0" stop-color="#6FA3D8"/><stop offset="1" stop-color="#3F6FB5"/></linearGradient>
<g id="body" data-line="8">
<path id="neck" fill="#C97A48" stroke="#3B1426" stroke-width="12" d="M180 250H228V330H180Z"/>
<path id="body_s" d="M150,320C188,296,246,300,262,336C276,400,282,470,268,526C238,548,176,546,146,522C134,450,132,384,150,320Z" fill="url(#coat)"/>
<clipPath id="body_c"><use href="#body_s"/></clipPath>
<g clip-path="url(#body_c)">
<path d="M130,400C176,470,226,500,290,498L290,560L120,560Z" fill="#4B3A8C"/>
<path d="M196,330C236,322,258,352,262,420C240,440,206,420,196,330Z" fill="#A5CDEE"/>
<path d="M130,474Q206,506,290,470L290,500Q206,536,130,504Z" fill="#FFE7B0"/>
</g>
</g>
```

- **The face gets half of your time.** Dark line above the eye, iris, pupil, two lights, a shaped brow. The lid has **exactly the colour around the eye**, and covers it whole: `drop` is the height of the eye and 10 more. Smile, open mouth, a fighter's clenched teeth.
- The same face, drawn. Iris, pupil, glint and lids only once, over the near eye. The lid waits **above** the eye and slides down by `drop`:

```svg
<g id="eye_near"><ellipse cx="184" cy="205" rx="21" ry="22" fill="#3A1B2E"/><ellipse cx="184" cy="206" rx="18" ry="19" fill="#FFFDF2"/></g>
<g id="eye_far"><ellipse cx="248" cy="206" rx="17" ry="21" fill="#3A1B2E"/><ellipse cx="248" cy="207" rx="14" ry="18" fill="#FFFDF2"/></g>
<g id="iris"><ellipse cx="184" cy="206" rx="11" ry="14" fill="#2F6B4A"/></g>
<g id="pupil"><ellipse cx="184" cy="206" rx="5" ry="8" fill="#1E0E18"/></g>
<g id="glint"><circle cx="180" cy="200" r="4" fill="#FFFFFF"/><circle cx="188" cy="212" r="2" fill="#FFFFFF"/></g>
<g id="lid"><path d="M160 130H208V184H160Z" fill="#E0925C"/><path d="M160 180H208V185H160Z" fill="#3A1B2E"/></g>
<g id="lid_low"><path d="M160 228H208V276H160Z" fill="#E0925C"/></g>
<g id="brow_near"><path d="M162 176Q182 164 202 174" fill="none" stroke="#3A1B2E" stroke-width="8" stroke-linecap="round"/></g>
<g id="brow_far"><path d="M234 174Q250 164 266 176" fill="none" stroke="#3A1B2E" stroke-width="8" stroke-linecap="round"/></g>
<g id="smile"><path d="M204 244Q226 258 248 243" fill="none" stroke="#3A1B2E" stroke-width="6" stroke-linecap="round"/></g>
<g id="mouth"><path d="M206 240Q226 246 246 240Q244 264 226 264Q208 264 206 240Z" fill="#3A1B2E"/></g>
```

- What hangs is drawn straight, and becomes `[chains]`. In `[rest]` it gets its bend, such as `tail = [14, 16, 18]`, or it sticks out like a board.
- A flat mascot: no outline, no gradient, two tones for each colour. The hint that it is flat does not count for it.

## 4. Look, in this order

1. Small, 200 high: who is it? The sign?
2. The face large, 900. Ears like horns? Lids like glasses?
3. Shut eyes: the moment of a blink in `idle`.
4. `walk,run,attack,hurt` on one sheet: does something cover the face, or come off?

## 5. Its own movements

`[idle]`: one habit. `[attack]`: its way. And one clip only this one would do:

```toml
[clip.howl]
length = 1.6
head = [[0, 0], [0.25, 8, 0.5], [0.5, -24, -1.8], [1.2, -20], [1.6, 0]]
chest = [[0, 0], [0.45, -7, -1.8], [1.2, -6], [1.6, 0]]
mouth = [[0, 0], [0.4, 0], [0.55, 1], [1.2, 1], [1.35, 0]]
```
