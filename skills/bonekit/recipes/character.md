# A new character, or a new look

## 1. Decide, before any path

Five lines, and only then draw:

1. **Who**: age, mood, trade. Not "a fox", but "a young fox who thinks he is a knight".
2. **The one sign** seen from afar, in black: a scarf longer than he is, a lid as a hat. Large. One is enough, two at most.
3. **Five colours**: two warm, one cool, one light, one dark. The sign gets the colour that occurs nowhere else.
4. **The idea**: how do name, trade or thing become the body? A coffee pot: handle = arm, lid = hat, steam = mood.
5. **How it moves**.

## 2. Keep the rig, change the drawing

`bonekit new hero` stands, walks, runs, jumps and strikes, and has every joint. **Keep its names, its joints and the order of its parts**, and redraw part after part around the same joints. So all movements work at once. Arm and leg are drawn once, used twice, the far one darker. For a mascot `bonekit new pip --mascot`.

**Draw at once, in five edits, each of which builds.** Your thoughts count in the limit of an answer. Whoever thinks the whole fox out first is cut off, and **nothing** is saved. No coordinates in your thoughts, at most 50 lines in one answer:

1. only the group `head`: skull, ears, snout, 12 lines. Then the group `body` with the sign, rough. Look, small.
2. the face: eyes, lids, brows, `smile`, `mouth`, with their lines in `[face]`, `[eyes]`, `[face_parts]`. Look, large.
3. arm, leg, tail, ears. `walk,attack` on one sheet.
4. one clip only it would do, and a correction of the worst that you saw.
5. its wealth, once `check` is clean and all is saved: section 4, last line.

A face, for a head at [226, 430]. Every name is an id in the drawing; the far eye uses iris and lid of the near one:

```toml
[face]
bone = "head"
after = "head"
eye_travel = [8, 7]
mouth_open = "mouth"
mouth_closed = "smile"

[eyes]
near = { eye = "eye_near", at = [188, 264], iris = "iris", iris_at = [190, 266], iris_pivot = [188, 266], pupil = "pupil", glint = "glint", lid = "lid", lid_low = "lid_low", lid_at = [188, 232], drop = 68, brow = "brow_near", brow_at = [186, 216], depth = [5, 3], brow_depth = [5, 4], tilt = 0.2 }
far = { eye = "eye_far", at = [282, 266], iris = "iris", iris_at = [283, 268], iris_pivot = [188, 266], pupil = "pupil", glint = "glint", lid = "lid", lid_low = "lid_low", lid_at = [188, 232], drop = 68, width = 0.84, brow = "brow_far", brow_at = [284, 216], depth = [7, 3], brow_depth = [7, 4], tilt = -0.2 }

[face_parts]
smile = { at = [252, 380], depth = [6, 4] }
mouth = { at = [256, 392], depth = [6, 4] }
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
<path id="body_s" d="M150,320C188,296,246,300,262,336C276,400,282,470,268,526C238,548,176,546,146,522C134,450,132,384,150,320Z" fill="url(#coat)"/>
<clipPath id="body_c"><use href="#body_s"/></clipPath>
<g clip-path="url(#body_c)">
<path d="M130,400C176,470,226,500,290,498L290,560L120,560Z" fill="#4B3A8C"/>
<path d="M196,330C236,322,258,352,262,420C240,440,206,420,196,330Z" fill="#A5CDEE"/>
<path d="M130,474Q206,506,290,470L290,500Q206,536,130,504Z" fill="#FFE7B0"/>
</g>
</g>
```

- **The face gets half of your time.** Dark line above the eye, iris, pupil, two lights, a shaped brow. The lid has **exactly the colour around the eye**, and covers it whole: `drop` is the height of the eye and 10 more. Smile, open mouth, and for a fighter clenched teeth.
- The same face as drawing. Iris, pupil, glint and lids stand over the near eye. The lid waits **above** the eye and slides down by `drop`:

```svg
<g id="eye_near"><ellipse cx="188" cy="264" rx="34" ry="36" fill="#3A1B2E"/><ellipse cx="188" cy="266" rx="29" ry="31" fill="#FFFDF2"/></g>
<g id="eye_far"><ellipse cx="282" cy="266" rx="28" ry="34" fill="#3A1B2E"/><ellipse cx="282" cy="268" rx="23" ry="29" fill="#FFFDF2"/></g>
<g id="iris"><ellipse cx="188" cy="266" rx="18" ry="22" fill="#2F6B4A"/></g>
<g id="pupil"><ellipse cx="188" cy="266" rx="8" ry="12" fill="#1E0E18"/></g>
<g id="glint"><circle cx="182" cy="257" r="6" fill="#FFFFFF"/><circle cx="195" cy="276" r="3" fill="#FFFFFF"/></g>
<g id="lid"><path d="M146 150H230V232H146Z" fill="#7FCB55"/><path d="M146 226H230V234H146Z" fill="#3A1B2E"/></g>
<g id="lid_low"><path d="M146 302H230V380H146Z" fill="#7FCB55"/></g>
```

- What hangs is drawn hanging or straight, and becomes `[chains]`. In `[rest]` it gets its bend, such as `tail = [14, 16, 18]`, or it sticks out like a board.
- A flat mascot: no outline, no gradient, two tones for each colour.

## 4. Look, in this order

1. Small, 200 high: who is it? The sign?
2. The face large, 900. Ears that look like horns? Lids like glasses?
3. Shut eyes: the moment of a blink in `idle`.
4. `walk,run,attack,hurt` on one sheet: does something cover the face, or come off?
5. **Last: is it rich?** `bonekit check hero --json` counts. Below 120 shapes and 45 colours (flat mascot: 35 and 13) it is a sketch. Add **one part in one edit**, `check`, then the next: clothes, a load on its back, a pattern, fur tufts, a shine; first near the face. Only if credits run out, leave it.

## 5. Its own movements

`[idle]`: one habit. `[attack]`: its way. And one clip only this one would do, without another recipe:

```toml
[clip.howl]
length = 1.6
head = [[0, 0], [0.25, 8, 0.5], [0.5, -24, -1.8], [1.2, -20], [1.6, 0]]
chest = [[0, 0], [0.45, -7, -1.8], [1.2, -6], [1.6, 0]]
mouth = [[0, 0], [0.4, 0], [0.55, 1], [1.2, 1], [1.35, 0]]
```
