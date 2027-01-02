# A drawing or a picture that shall move

Keep the drawing. Nobody asked for another one. Your work is where to cut, and what was hidden.

1. Look at it large. Name what moves for **this** wish. A walk needs legs, body, head; a wave one arm. The rest stays one piece.
2. Begin: a drawing without `character.toml`: `bonekit guide alive`. A PNG: `bonekit new pip --mascot --picture queen.png`, which traces it, then `bonekit guide picture`.
3. Cut **along whole shapes**. Put the paths of the arm into a group of its own, unchanged. Only where one shape goes through a joint, draw it again as two.
4. **Draw on, under the next part.** An arm goes 20 to 30 into the body, a leg up to the hip, high under the shirt. The cut must never be at the edge that one sees.
5. Joints: in the middle of the limb, where a real one would be. Shoulder inside of the body. `bonekit look pip --joints -o joints.png`.

## Worked example: a courier gets legs

"Make him walk." His trousers were one shape for both legs.
- Two legs, each drawn up to y = 440, though the shirt ends at 500. So no gap opens when a leg swings.
- The near leg covers the far one. The far one gets `tint = [0.84, 0.84, 0.9, 1]`.
- Two bends: knee 606, ankle 694, the blend 26 at the knee and 8 at the hard shoe.
- The parcel and the far hand are one part, on a bone of their own, because they bounce together.

```toml
[bones]
root = ["", [350, 742]]
body = ["root", [346, 500]]
load = ["body", [300, 330]]
n_u = ["body", [306, 490]]
n_l = ["n_u", [308, 606]]
n_f = ["n_l", [292, 702]]

[legs]
near = { bones = ["n_u", "n_l", "n_f"], ball = [306, 742], lift = 24, roll = 8, toe = 6, run_roll = 12, run_lift = 50 }

[parts]
leg_near = { bones = ["n_u", "n_l", "n_f"], bends = [606, 694], blend = [26, 8] }

[walk]
stride = 118.0
cycle = 0.78
duty = 0.6
"body.pos" = { base = [0, 3], cos = [[[0, 7], 2, 0.22]] }
"load.pos" = { cos = [[[0, 4], 2, 0.34]] }
```

The far leg is the same with `f_`, and the knees point the way it looks.

## Eyes that are only drawn

Give them a bone, and blink with it: `"eyes.scale"` to `[1.1, 0.1]` for 0.06 s. For joy do not squeeze them, which looks tired. Draw two arcs as a part `joy`, and change over with `.show`.

A wave: arm on `["arm_l1", "arm_l2"]`, `blend = 30`, then `bonekit guide gesture`. Let the trunk bend above hips that stay, or the feet tip over.

## Look

- At rest, next to the original: the same? Every difference is a mistake.
- At the widest swing, large at each joint: gap, edge, a piece that stayed behind?
- Colours and lines of what you added: as those beside it?
