# A drawing or a picture that shall move

**Keep the drawing**, every line and colour of it: it is the person's work, and nobody asked for another one. Add nothing, paint nothing over it, and do not count its shapes. The hint that it is flat does not count. Your work is where to cut, and what was hidden. This page is enough for most; write the file below at once, with your own joints.

1. Look at it. Name what moves for **this** wish. A walk needs legs, body, head; a wave one arm; a tail only the tail. All else stays one piece.
2. Group **whole shapes**, unchanged, as `<g id="arm">`. Only where one shape goes through a joint, draw it again as two.
3. **Draw on, under the next part.** An arm goes 20 to 30 into the body, a leg up to the hip, high under the shirt, a tail into the back. The cut must never be at the edge that one sees.
4. Joints: inside of the limb, where a real one would be.
5. Write `character.toml`, look with `bonekit look pip --joints -o joints.png`, then the clip.

A PNG first becomes shapes: `bonekit new pip --mascot --picture queen.png`, then `bonekit guide picture`. The picture decides the looks.

## It stands and does something: a mascot

```toml
[character]
kind = "mascot"
origin = [300, 640]          # on the ground, under it
shadow = [90, 12]
ink = "#3A3A3C"

[bones]                      # name = ["parent", joint]
root = ["", [300, 640]]
body = ["root", [300, 560]]
head = ["body", [330, 300]]
tail = ["body", [180, 420]]

[parts]                      # back to front, each a <g id> of the drawing
tail = { bone = "tail" }
legs = { bone = "root" }
body = { bone = "body" }
head = { bone = "head" }
joy = { bone = "head" }

[rest]
"joy.show" = 0

[idle]
length = 5.0
body = { breath = [[1.0, 0]] }
tail = { breath = [[4, 0.1]] }

[clip.glad]
length = 1.2
"root.pos" = [[0.0, [0, 0]], [0.16, [0, 0]], [0.4, [0, -60], 0.5], [0.62, [0, 0], 2.0], [1.2, [0, 0]]]
"root.scale" = [[0.0, [1, 1]], [0.16, [1.08, 0.9], 0.5], [0.32, [0.94, 1.08], 0.5], [0.68, [1.1, 0.88], 0.5], [0.86, [1, 1], -1.8], [1.2, [1, 1]]]
tail = [[0.0, 0], [0.2, 20], [0.36, -20], [0.52, 20], [0.68, -20], [0.84, 20], [1.2, 0]]
"joy.show" = [[0.0, 0], [0.16, 0], [0.17, 1], [1.0, 1], [1.01, 0]]
```

One shape that bends, such as a tail: `tail = { bones = ["tail1", "tail2"], tip = [60, 300], blend = 30 }`.

**Eyes that are only drawn**: a bone of their own, and a blink with `"eyes.scale"` to `[1.1, 0.1]` for 0.06 s. For joy do not squeeze them, which looks tired. Draw two arcs as a part `joy`, and hide the eyes meanwhile.

## It walks: a courier, whole

"Make him walk." His trousers were one shape for both legs. So two legs, each drawn up to y = 440, though the shirt ends at 500: no gap opens when a leg swings. Two bends, knee 606 and ankle 694, soft 26 at the knee and 8 at the hard shoe. The far leg is darker. Parcel, both hands and sleeves are one part that bounces a moment after the body, because it is heavy.

```toml
[character]
body = "own"
origin = [350, 742]
collision = [180, 660]
shadow = [120, 12]

[bones]
root = ["", [350, 742]]
body = ["root", [346, 500]]
head = ["body", [342, 268]]
load = ["body", [300, 330]]
n_u = ["body", [306, 490]]
n_l = ["n_u", [308, 606]]
n_f = ["n_l", [292, 702]]
f_u = ["body", [384, 490]]
f_l = ["f_u", [398, 606]]
f_f = ["f_l", [398, 702]]

[legs]
near = { bones = ["n_u", "n_l", "n_f"], ball = [306, 742], lift = 24, roll = 8, toe = 6, run_roll = 12 }
far = { bones = ["f_u", "f_l", "f_f"], ball = [414, 742], lift = 24, roll = 8, toe = 6, run_roll = 12 }

[parts]
leg_far = { bones = ["f_u", "f_l", "f_f"], bends = [606, 694], blend = [26, 8], tint = [0.84, 0.84, 0.9, 1] }
leg_near = { bones = ["n_u", "n_l", "n_f"], bends = [606, 694], blend = [26, 8] }
body = { bone = "body" }
head = { bone = "head" }
load = { bone = "load" }

[walk]
stride = 118.0
cycle = 0.78
duty = 0.6
"body.pos" = { base = [0, 3], cos = [[[0, 7], 2, 0.22]] }
body = { base = 2.0, cos = [[1.5, 1, 0.05]] }
head = { base = -1.0, cos = [[2.0, 2, 0.5]] }
"load.pos" = { cos = [[[0, 4], 2, 0.34]] }
```

## Look

- At rest: the same as the drawing? Every difference is a mistake.
- At the widest swing, large at each joint: gap, edge, a piece that stayed behind? Draw further under.
- Colours and lines of what you added: as those beside it?
