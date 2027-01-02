# Walk and run

`bonekit new` gives both, and good ones. Change them by character, not all over. In `[walk]`, `cos = [[amount, times per cycle, delay]]`; 0 is when the foot `ln` touches the ground. The delay is what makes it soft.

| The wish | stride | cycle | duty | hips.pos | chest lean | arms an_u |
|---|---|---|---|---|---|---|
| as it is | 122 | 0.66 | 0.58 | 8 up and down | 3.5 | 36 |
| softer, calmer | 134 | 0.85 | 0.62 | 5, and 5 to the sides | 1 | 18 |
| heavy | 110 | 0.95 | 0.64 | 13, 9 to the sides, base 6 down | 6 | 20 |
| sneaking | 96 | 1.3 | 0.66 | 4, base 34 down | 20, head -20 | 10 around -38, elbow -70 |
| cheerful | 122 | 0.6 | 0.52 | 16 | -4, head -6 | 52 |

The numbers are for legs about 170 long. Others: as much as the legs are longer or shorter. Heavy: also `"root.scale"` 0.03 and -0.04, so that each step presses. Sneaking: lid 0.25, brow -0.5. Cheerful: mouth 0.5.

If you change `cycle`, keys written in seconds, such as `look`, may have to be written again. Check says so.

**Speed is `stride / (duty × cycle)`.** A game feels it. Tell the person, in words: "she is about a third slower now".

## Worked example: a softer walk, legs half as long

"She walks stiffly, make it softer." Stiff is not too small. It is all at once. So: slower, wrist after elbow after shoulder, head last, a sway of the hips that carries the weight from foot to foot.

```toml
[walk]
stride = 58.0
cycle = 0.82
duty = 0.62
"hips.pos" = { base = [0, 2], sin = [[[5, 0], 1]], cos = [[[0, 5], 2, 0.22]] }
"root.scale" = { cos = [[[0.014, -0.02], 2, 0.24]] }
chest = { base = 1.0, cos = [[-3.0, 1, 0.07], [1.2, 2, 0.4]] }
head = { base = -1.0, cos = [[3.5, 1, 0.2], [1.5, 2, 0.8]] }
an_u = { base = 2.0, cos = [[18.0, 1, 0.05]] }
an_l = { base = -24.0, cos = [[9.0, 1, 0.15]] }
an_h = { base = -4.0, cos = [[8.0, 1, 0.25]] }
af_u = { base = 0.0, cos = [[-18.0, 1, 0.05]] }
af_l = { base = -24.0, cos = [[-9.0, 1, 0.15]] }
```

Each joint 0.1 later than the one before it: that is the whole secret.

## A body of its own

With `body = "own"` only the legs walk by themselves. Cut and join them as `bonekit guide cut` says, then give the rest: body up and down 7, twice per cycle, delay 0.22. What is carried follows at 0.34. Head against the body, 2. Hard shoes: `roll` 8, `toe` 6, or they bend like socks.

## Look

`walk` with 8 moments, then large at 0 and at the middle.
- Is one foot flat on the ground at every moment?
- Can you tell the near leg from the far one? The far one darker: `tint = [0.84, 0.84, 0.9, 1]`.
- Do the knees bend forward? Is there a gap at the hip? Draw the leg further up inside of the body.
- Does something arrive late: hand, tail, parcel? If all turns in the same picture, it is still stiff.
