# Strikes, throws, being hit

`[attack]` is there and good: wind-up, strike, hold, return. **Never write it anew with `fresh`.** Write only the lines that make it this character's. A strike is read in one picture, at `active`: the hand or weapon far in front, **outside** the outline of the body, the face free.

| Second | What | hips.pos | an_u | an_l |
|---|---|---|---|---|
| 0.13 | wind-up, easing 0.5 | [-26, 12] | fist +64 to +74 (back), weapon -205 (over the head) | -30 to -100 |
| 0.19 | strike, easing 0.35 | [56, 18] | **-96 to -116** | -4 to 0 |
| 0.34 | hold | [58, 20] | 6 less | -4 |
| 0.56 | home, easing -1.8 | [0, 0] | 0 | -20 |

An upper arm at -40 leaves the hand on the belly. Straight forward is about -100. Big heads: the head goes -20 to -24 at the strike, so that the chin is out of the way.

- **Face**: clenched teeth (`grit`, see `bonekit guide face`) from 0.08 to 0.42, brow -1.6 to -1.8, lid 0.3. Whoever laughs while striking is playing. Hide the smile then, also in `[hurt]`.
- **What swings** goes against the blow: ears -24, tail back.
- **The effect** (`[effects]`) belongs in front of the hand, not on the face: `at` and the drawing both 60 to 90 further out. Draw it slim, two or three shapes, each shown 0.045 s.
- **Weapon**: on the back at rest, in the hand only for the strike. So no other clip has to care about it:

```toml
[rest]
"stick.show" = 0
[attack]
length = 0.56
active = [0.16, 0.3]
"stick.show" = [[0.0, 0], [0.05, 0], [0.051, 1], [0.42, 1], [0.421, 0], [0.56, 0]]
"stick_back.show" = [[0.0, 1], [0.05, 1], [0.051, 0], [0.42, 0], [0.421, 1], [0.56, 1]]
"hips.pos" = [[0.0, [0, 0]], [0.13, [-26, 12], 0.5], [0.19, [56, 18], 0.35], [0.34, [58, 20]], [0.56, [0, 0], -1.8]]
an_u = [[0.0, 0.0], [0.13, -205.0, 0.5], [0.19, -96.0, 0.35], [0.34, -90.0], [0.56, 0.0, -1.8]]
an_l = [[0.0, -20.0], [0.13, -30.0, 0.5], [0.19, -4.0, 0.35], [0.34, -4.0], [0.56, -20.0, -1.8]]
stick = [[0.0, 0], [0.13, -40, 0.5], [0.2, 6, 0.35], [0.34, 8], [0.56, 0]]
```

It disappears at 0.42, before it goes through the ground.

## How that was thought

"A frog with a stick that can fight." The small one fights with all of himself: hips 26 back, 56 forward, more than the built-in ones. First version: he laughed while striking, because the character smiles at rest. Second: the slash lay over his eyes. Third: good. **Each was seen only in a picture.**

## Without arms, or with four legs

Then the head or the whole body strikes: back 30 and down, forward 60 to 90, mouth open at `active`, hold.

## Look

`attack` with 12 moments. Then large at 0.2. Cover all other pictures: is it a strike? Where does the eye go first? It has to be the hand.
