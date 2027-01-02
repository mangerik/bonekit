# Jump, leap, dive, fly

**The jump of the game** is `[crouch]`, `[rise]`, `[top]`, `[fall]`, `[land]`. The game gives the height: write poses there, never height. **A movement of its own**, such as a somersault or a happy leap, is a `[clip.name]`, and there you lift it yourself.

## The one rule

`"root.pos"` lifts the body. The feet do not go along. **Lift both feet by more than the body at the top**, or the legs stretch like stilts:

```toml
"root.pos" = [[0.0, [0, 0]], [0.54, [0, 0]], [0.78, [16, -150], 0.5], [1.02, [30, 0], 1.9], [1.7, [0, 0], -1.8]]
"ln.foot" = [[0.0, [0, 0]], [0.56, [0, 0]], [0.78, [20, -176], 0.5], [0.96, [28, -40]], [1.03, [30, 0]], [1.34, [30, 0]], [1.5, [14, -14]], [1.7, [0, 0]]]
"lf.foot" = [[0.0, [0, 0]], [0.56, [0, 0]], [0.78, [-4, -160], 0.5], [0.96, [20, -30]], [1.03, [30, 0]], [1.42, [30, 0]], [1.56, [14, -14]], [1.7, [0, 0]]]
```

Feet leave and land with the body: same seconds, same x. In the air one a little higher than the other. A mascot without legs needs only `"root.pos"`.

## The plan

| Part | Seconds | Numbers |
|---|---|---|
| crouch | 0.16 to 0.5 | hips down 40, squash [1.06, 0.92], looks where it will go |
| off | 0.1 | stretch [0.92, 1.1], easing 0.4 |
| up | 0.24 | a fifth to a third of its height, easing 0.5 |
| down | 0.24 | easing 1.9: it falls faster and faster |
| land | 0.06 | squash [1.12, 0.86], hips down 46 |
| settle | 0.4 to 0.6 | [0.97, 1.04], then [1, 1] |

Ears and tail: back on the way up, up on the way down, over on landing, 0.06 s late. Eyes open in the air, shut for 0.12 s on landing, then the face: proud, or surprised that it worked.

## How a fox's own move was thought

"One move of its own." What does only a fox do? It leaps into the snow after a mouse. So: crouch low, hips **wiggle** four times (14, 7, 14, 7 every 0.08 s), the tail the other way. That wiggle is the joke, so it gets half a second. Leap, turn in the air with the nose down (hips 40), paws first, land, look up proudly. First version: it flew 130 forward and left its shadow; a clip should end where it began, so 30.

## Turning

- **Around itself**: `"root.scale"` narrow twice during a hop, `[0.3, [0.9, 1.1]], [0.4, [0.12, 1.1]], [0.5, [0.95, 1.05]], [0.6, [0.12, 1.05]], [0.72, [1, 1]]`. Simple, and always good.
- **Head over heels**: the trunk from 0 to -360, **then at once to 0**: `hips = [[0.34, 0], [0.8, -360], [0.801, 0]]`. Without that last key it spins back at the end of the clip. The feet do not go along. They circle round the hip, here 170 above the ground and 240 lifted, with knees drawn up: a quarter `[105, -350]`, half `[0, -515]`, three quarters `[-105, -350]`, and `.roll` like the trunk.
- A mascot without `[legs]` turns whole: `root` in the same way, and `"root.pos"` lifts it at the half by its own height, and 100 more.

## Look

12 moments, and at the top large. Compare the legs with those at 0: same length? Is the last picture the first one? Is the shadow under it?
