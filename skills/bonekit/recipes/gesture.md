# Gestures: wave, nod, think, dance, anything of its own

1. `bonekit move hero` lists what is ready. Take the nearest, `bonekit move hero wave`. It is fitted to the joints, with timing that works. Nothing there fits: copy the plan below.
2. Look at it, 12 moments. Ask: **who does this?** Then change two or three things, not all. To begin with:

| Who | Change |
|---|---|
| shy | elbow stays at the body, 2 waves, looks up from below, 0.8 as far |
| proud, strong | slow, one wave, chest back 6, chin up |
| childlike | whole body along, 4 fast waves of 0.2 s, hop |
| heavy | everything 1.3 times as long, sinks 8 before |
| old, tired | 0.7 as far, 1.5 times as long, lids 0.4 |

## The plan of a gesture

| Second | What | Numbers |
|---|---|---|
| 0 to 0.15 | the other way | arm -10, body -3, squash [1.04, 0.95] |
| to 0.45 | there, fast, easing 0.5 | arm 138, body 6, stretch [0.97, 1.035] |
| +0.1 | a little too far, back | 4 to 8 degrees |
| hold 0.8 or more | what it is about | a hand waves ±27 every 0.22 s |
| last 0.5 | home, easing -1.8 | all as at 0 |

What hangs follows 0.08 s later with the **opposite** sign: arm up, leaf -14, then 7, -3, 0.

## Worked example: a leaf creature that waves

Thinking: it has thin arms and no neck. The ready wave lifted the hand only to the cheek, where it cannot be seen against the body, and the feet tipped over along with the trunk. So: hand above the head, next to it. The trunk bends above hips that stay. It is glad to see you, so the eyes laugh while the hand is up, and not before.

```toml
[clip.wave]
length = 2.2
fade_in = 0.08
fade_out = 0.2
body = [[0.0, 0], [0.16, -3, -1.8], [0.46, 6, 0.5], [1.6, 6], [2.2, 0, -1.8]]
"root.scale" = [[0.0, [1, 1]], [0.16, [1.04, 0.95], -1.8], [0.4, [0.97, 1.035], 0.5], [0.62, [1, 1], -1.8]]
arm_l1 = [[0.0, 0], [0.16, -10, -1.8], [0.48, 138, 0.45], [1.6, 134], [2.05, 0, -1.8]]
arm_l2 = [[0.0, 0], [0.2, -8, -1.8], [0.52, 40, 0.5], [0.74, -14, -1.8], [0.96, 40, -1.8], [1.18, -14, -1.8], [1.4, 40, -1.8], [1.62, 10, -1.8], [2.1, 0, -1.8]]
leaf = [[0.0, 0], [0.24, 7, -1.8], [0.56, -14, 0.5], [0.8, 7, -1.8], [1.1, -3, -1.8], [2.2, 0, -1.8]]
```

Signs: in the picture, + turns clockwise. An arm on the **left** side goes up and out with +, one on the right side with -. In a character seen from the side, forward and up is -.

## Dancing, or anything that repeats

One beat is 0.5 s. Down **on** the way, up on the beat; the head late, the chest against the hips. First and last key alike, or it jerks.

```toml
[clip.dance]
length = 2.0
"hips.pos" = [[0.0, [0, 0]], [0.25, [0, 8]], [0.5, [14, 0]], [0.75, [0, 8]], [1.0, [-14, 0]], [1.25, [0, 8]], [1.5, [14, 0]], [1.75, [0, 8]], [2.0, [0, 0]]]
hips = [[0.0, 0], [0.5, 10], [1.0, -10], [1.5, 10], [2.0, 0]]
chest = [[0.0, 0], [0.55, -12], [1.05, 12], [1.55, -12], [2.0, 0]]
head = [[0.0, 0], [0.65, 10], [1.15, -10], [1.65, 10], [2.0, 0]]
an_u = [[0.0, 0], [0.5, -120], [1.0, 20], [1.5, -120], [2.0, 0]]
af_u = [[0.0, 0], [0.5, 20], [1.0, -120], [1.5, 20], [2.0, 0]]
```

## Look

Does the hand stand clear of the body, against the background? Does something move in each picture of the hold? Do the feet stay?
