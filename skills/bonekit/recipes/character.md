# A new character, or a new look

## 1. Decide, before any path

Five lines, and only then draw:

1. **Who**: age, mood, trade. Not "a fox", but "a young fox who thinks he is a knight".
2. **The one sign** seen from afar, in black: a scarf longer than he is, a lid as a hat. Large. One is enough, two at most.
3. **Five colours**: two warm, one cool, one light, one dark. The sign gets the colour that occurs nowhere else.
4. **The idea**: how do name, trade or thing become the body? A coffee pot: handle = arm, lid = hat, steam = mood.
5. **How it moves**: one sentence.

More shapes do not make it better. Our clearest ones have 70 to 150 shapes and 30 to 55 colours; a flat mascot 35 and 13. Stop when the face is good and the silhouette is clear.

## 2. Keep the rig, change the drawing

`bonekit new hero` stands, walks, strikes and has every joint. **Keep its names, its joints and the order of its parts**, and redraw part after part around the same joints: body, head, face, arm, leg, then the sign. Arm and leg are drawn once and used twice, the far one darker. So all movements work from the first minute. For a mascot `bonekit new pip --mascot`, for four legs `bonekit guide data`.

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

- **The face gets half of your time.** Dark line above the eye, iris, pupil, two lights, a shaped brow. The lid has **exactly the colour around the eye**, and covers it whole: `drop` is the height of the eye and 10 more. Smile, open mouth, and for a fighter clenched teeth (`bonekit guide face`).
- What hangs is drawn hanging or straight, and becomes `[chains]`. In `[rest]` it gets its bend, such as `tail = [14, 16, 18]`, or it sticks out like a board.
- A flat mascot: no outline, no gradient, two tones for each colour. Good for a shop or a page.

## 4. Look, in this order

1. Small, 200 high: who is it? What is the sign? If you have to think, make it larger.
2. The face large, 900. Ears that look like horns? Lids like glasses?
3. Shut eyes: the moment of a blink in `idle`.
4. `walk,run,attack,hurt` on one sheet: does something cover the face, or come off?

## 5. Its own movements

Not all. `[idle]`: one habit (an ear twitches at 1.3 s, a lid rattles). `[walk]`: one number. `[attack]` or a wave: its way. One clip only this one would do.
