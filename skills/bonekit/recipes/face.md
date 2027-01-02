# Feelings: the face, and colour in one clip

The mouth says the feeling, the brows how strong it is, the body whether one believes it. Colour only adds. **Without a fitting mouth it fails**, whatever the rest does.

## 1. The mouth

`mouth` in a clip opens the one round or laughing mouth of the character. An "o" means surprise, never anger or joy. So draw the one you need, next to the smile in `drawing.svg`. Let the smile be from x0 to x1 at height y, w wide, with a line of s:

| Feeling | Mouth | Size against the smile |
|---|---|---|
| angry, sad | `frown`: an arc, the middle **up** | 1.5 w, line 1.4 s |
| clenched, hurt, effort | `grit`: a light rounded box with dark edge, one line along, three across | 1.5 w, 0.5 w high |
| laughing | `laugh`: flat top, deep round bottom, a tongue | up to 2 w, 1.5 w high, above the chin |
| surprised | the round `mouth` | 1 w |

For the smile of `bonekit new pip --mascot`, x 214 to 266 at y = 384, line 7:

```svg
<path id="frown" d="M201 406Q240 369 279 406" fill="none" stroke="#4A1F3D" stroke-width="10" stroke-linecap="round"/>
<g id="laugh"><path d="M196 372Q240 383 284 372C286 410 265 430 240 430C215 430 194 410 196 372Z" fill="#4A1F3D"/><path d="M212 414Q240 394 268 414C261 425 251 430 240 430C229 430 219 425 212 414Z" fill="#FF8C96"/></g>
```

`[face_parts]`: a line like that of `smile`, `frown = { at = [240, 388], depth = [10, 6] }`. `[rest]`: `"frown.show" = 0`. In the clip both change in the same moment, and back:

```toml
"smile.show" = [[0.0, 1], [0.15, 1], [0.16, 0], [1.75, 0], [1.76, 1]]
"frown.show" = [[0.0, 0], [0.15, 0], [0.16, 1], [1.75, 1], [1.76, 0]]
mouth = 0
```

If the mouth is part of a drawn head, make it a part of its own first.

`bonekit move pip angry` (`laugh`, `sneeze`, `dizzy`, `sad`, `surprised`) writes a whole clip to begin with, and the first four draw these mouths and the eyes in the line of the face. Then change what is there.

## 2. Brows, lids, gaze

`brow` turns by `tilt` of `[eyes]`. With a tilt of 0.2 or more, 1 is enough. **With 0.1 write 2.4 to 3.6**, or nobody sees it.

| | brow | lid | look | body |
|---|---|---|---|---|
| angry | -1.5 to -2.4 | 0.3 | [0, 0] | low, forward, shaking |
| happy | 1 to 3.2 | 0, or 1 with `lid_bend = 1` | [0, 0] | squash, then up |
| sad | 1 to 2.5 | 0.45 | [0, 0.6] | head 12 down, slow |
| surprised | 1.5 to 3.6 | 0 | [0, 0] | back and up, `pupil` 0.7 |
| tired | -0.2 | 0.5 to 0.8 | [0, 0.5] | sinks, head 8 |
| dizzy | 1.5 | 0.3 | in circles, 0.8 s each | sways 10, slow; spirals for eyes, drawn |

**Write `lid` in every such clip.** Otherwise the blink of `[idle]` comes in the middle of the anger. Eyes cannot be made larger by a number: for huge eyes draw a part `wide` (white ball, small pupil), shown as the frown is.

## 3. Colour

`recolor` with clip, colour, from and to writes everything. Never change the drawing for it. "Slowly" is 0.7 to 1 s to the full colour. Then hold, and go back before the end:

```toml
"body_sad.opacity" = [[0.0, 0], [0.9, 1, -1.8], [1.5, 1], [2.0, 0, -1.8]]
```

Give all its `.opacity` lines the same keys. If it shall stay so, say `stay`, and tell the person that the next clip begins in the old colour.

## 4. The whole clip: won, 1.2 s

Crouch, jump, land, settle. The laugh comes **before** the jump.

```toml
[clip.won]
length = 1.2
"root.scale" = [[0.0, [1, 1]], [0.16, [1.12, 0.86], 0.5], [0.3, [0.92, 1.1], 0.5], [0.46, [1, 1], -1.8], [0.7, [1.16, 0.83], 0.5], [0.84, [0.95, 1.06], -1.8], [1.2, [1, 1], -1.8]]
"root.pos" = [[0.0, [0, 0]], [0.18, [0, 0]], [0.42, [0, -110], 0.5], [0.66, [0, 0], 2.0], [1.2, [0, 0]]]
head = [[0.0, 0], [0.16, 4, 0.5], [0.42, -7, 0.5], [0.72, 6, -1.8], [0.95, -3, -1.8], [1.2, 0, -1.8]]
brow = [[0.0, 0], [0.16, 0.5], [0.36, 2.6, 0.5], [0.95, 2.6], [1.2, 0, -1.8]]
lid = 0
```

-110 is a fifth of its height. Large turns of the head (over 12) dent a body that is one piece.

## Look

At 0, at the moment the mouth changes, at the strongest, at the last. Large, once, at the strongest. Without its colour: is the feeling still there?
