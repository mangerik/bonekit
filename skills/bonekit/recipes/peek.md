# A button or icon with life, and somebody at its edge

First: does it need Bonekit? A button that changes its colour is CSS. An icon that answers, or a figure, is for here. Finished ones: `bonekit guide take`. All states and how a page plays it: `bonekit guide ui`, `bonekit guide button`.

- **At rest quiet.** An ordinary icon, or nothing at all. Two to five flat shapes, no outline, no shadow. Colours for light and dark pages: `#F04A1D`, `#635BFF`, `#0B9D6C`, `#E8356D`, `#858A94` for off.
- **One idea, out of the thing itself**: the stripes of a bin are its eyes. Not three.
- **Three answers that differ**: pointer over it = curious, 0.4 to 0.7 s. Pressed = gives way, 0.08 s. Clicked = glad, 1 s, and back to rest.
- The word on it stays readable at every moment.

## Worked example: "a send button with a cat that peeps"

Thinking: who peeps does not appear all at once. First a paw, then the other, then ears and eyes: 0.1, 0.16, 0.34 s. It never shows more than half of its face, or it stands there and peeps no more. Pressed, it ducks: ears flat 22, eyes narrow. After the click it hops, because its message is on its way. It hides behind the button: the page lays the button over it, and all of the cat lies below that edge at rest.

`bonekit new kirim --from button` has `body`, `eyes`, `pupils` and a paw. Draw first, in the same place: `head` instead of `body`, and `ear`. Then its sections are replaced by these; the button's upper edge is at y = 72:

```svg
<g id="ear"><path class="skin" d="M32 44 L42 14 L56 40Z"/></g>
<g id="head"><path class="skin" d="M28 60 A32 30 0 0 1 92 60 V126 H28Z"/></g>
```

```toml
[parts]
ear_l = { at = [44, 38], art = "ear", on = "head" }
ear_r = { at = [76, 38], art = "ear", shift = [32, 0], on = "head" }
head = { at = [60, 126] }
eyes = { at = [60, 56], on = "head" }
pupils = { at = [60, 56], on = "eyes" }
paw_l = { at = [23, 74], art = "paw" }

[idle]
"head.pos" = [0, 62]
"head.scale" = [0, 0]
"paw_l.pos" = [0, 18]
"paw_l.scale" = [0, 0]

[state.hover]
length = 0.7
loop = false
fade = 0.12
"paw_l.scale" = [1, 1]
"head.scale" = [[0.0, [1, 1]], [0.18, [1, 1]], [0.32, [0.95, 1.07]], [0.5, [1.03, 0.97], -1.8], [0.7, [1, 1], -1.8]]
"paw_l.pos" = [[0.0, [0, 18]], [0.1, [0, -3], 0.5], [0.2, [0, 0], -1.8], [0.7, [0, 0]]]
"head.pos" = [[0.0, [0, 62]], [0.14, [0, 62]], [0.34, [0, 2], 0.5], [0.5, [0, 9], -1.8], [0.7, [0, 7], -1.8]]
ear_l = [[0.0, 0], [0.3, 16], [0.42, -10, 0.5], [0.58, 3, -1.8], [0.7, 0, -1.8]]

[state.press]
fade = 0.08
"head.scale" = [1, 1]
"head.pos" = [0, 24]
ear_l = -22
"eyes.scale" = [1, 0.3]

[on]
click = "sent"

[clip.sent]
length = 1.0
"head.scale" = [[0.0, [1, 1]], [0.1, [1.08, 0.9]], [0.28, [0.93, 1.1], 0.5], [0.6, [1.08, 0.92], -1.8], [0.8, [1, 1], -1.8], [1.0, [1, 1]]]
"head.pos" = [[0.0, [0, 24]], [0.1, [0, 30]], [0.34, [0, -16], 0.5], [0.58, [0, 14], 1.8], [0.76, [0, 4], -1.8], [1.0, [0, 7], -1.8]]
"paw_l.scale" = [1, 1]
"paw_l.pos" = [[0.0, [0, 0]], [0.1, [0, 14]], [0.6, [0, 14]], [0.74, [0, 0], -1.8], [1.0, [0, 0]]]
ear_l = [[0.0, -22], [0.34, 14, 0.5], [0.58, -14], [0.8, 4, -1.8], [1.0, 0]]
```

After the click it hops: down 6, up 46 in 0.24 s, land, settle. `[follow]` lets the pupils look at the pointer: `"pupils.pos" = { most = [3.5, 2.5], delay = 0.05 }`.

## Look

`state.hover,state.press,sent` on one sheet. Is rest really quiet? Does it read at the size of the page, 40 to 120 pixels? Does it end where hover stands?
