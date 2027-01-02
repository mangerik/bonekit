# A button or icon with life, and somebody at its edge

First: does it need Bonekit? A button that changes its colour is CSS. An icon that answers, or a figure, is for here. Finished ones: `bonekit guide take`. All states and how a page plays it: `bonekit guide ui`, `bonekit guide button`.

- **At rest quiet.** An ordinary icon, or nothing at all. Two to five flat shapes, no outline, no shadow. Colours for light and dark pages: `#F04A1D`, `#635BFF`, `#0B9D6C`, `#E8356D`, `#858A94` for off.
- **One idea, out of the thing itself**: the stripes of a bin are its eyes. Not three.
- **Three answers that differ**: pointer over it = curious, 0.4 to 0.7 s. Pressed = gives way, 0.08 s. Clicked = glad, 1 s, and back to rest.
- The word on it stays readable at every moment.

## Worked example: "a send button with a cat that peeps"

Thinking: who peeps does not appear all at once. First a paw, then the other, then ears and eyes: 0.1, 0.16, 0.34 s. It never shows more than half of its face, or it stands there and peeps no more. Pressed, it ducks: ears flat 22, eyes narrow. After the click it hops, because its message is on its way. It hides behind the button: the page lays the button over it, and all of the cat lies below that edge at rest.

`bonekit new kirim --from button`, redrawn, then:

```toml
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
```

The click plays the clip `sent`: down 6, up 46 in 0.24 s, land, settle, 1 s in all. `[follow]` lets the pupils look at the pointer: `"pupils.pos" = { most = [3.5, 2.5], delay = 0.05 }`.

## Look

`state.hover,state.press,sent` on one sheet. Is rest really quiet? Does it read at the size of the page, 40 to 120 pixels? Does it end where hover stands?
