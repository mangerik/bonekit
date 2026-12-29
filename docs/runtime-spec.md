# What a Bonekit runtime does

**English** · [Bahasa Indonesia](id/runtime-spec.md)

A runtime takes a character file and what a game wants from the character, and gives back what to draw and what happened. This page says how it has to behave, so that a character is the same in every engine. [format.md](format.md) (Indonesian) describes the file itself. The last part describes [test data](#test-data) that any runtime in any language can be held against.

The runtime of the Godot addon, `godot/addons/bonekit/`, is the reference. Where it does something only because of how Godot works, this page says whether that belongs to the contract, see [Accidents](#accidents).

## Words

| Word | Meaning |
|---|---|
| Tick | One step of time, `dt` seconds. Games use 1/60 |
| px | Unit of the world. y points down |
| Unit | Unit of the drawing. One unit is `size` px |
| `size` | Size of the drawing in the world. May change while the game runs. `k` = `size` / the `size` in the file |
| Basic movement | Standing, walking, running, crouching, the air, the landing. Always runs |
| One-shot | A clip with `action` in the file. Plays over the basic movement |
| `towards(a, b, d)` | `a` moved to `b` by at most `d` |
| `mix(a, b, t)` | `a + (b - a) t` |
| `smooth(a, b, x)` | `t t (3 - 2 t)` with `t` = `(x - a) / (b - a)`, held between 0 and 1 |

Speeds are in px per second, times in seconds, angles clockwise. Calculate with 64 bits.

## Input

### Settings

They start with the values of the file and may change between two ticks: `size`, `walk_speed`, `run_speed`, `jump_speed`, `gravity`, and `reduced_motion`, which starts as off. Below, `walk` is `walk_speed k` and `run` is `run_speed k`.

### Orders

A game may give any order between two ticks, and also while it is told of a signal.

| Order | What it does | Answer |
|---|---|---|
| `move d [run]` | Keeps moving: `d` from -1, left, to 1, right. 0 stops | |
| `jump` | Asks for a jump. The next tick grants or forgets it | |
| `attack` | Strikes, or asks for the next strike of the [chain](#attacks) | No if it cannot now |
| `attack again` | Cuts a running attack short and starts anew | No if it cannot now |
| `block`, `block off` | Holds the guard up, lets it go | |
| `stun s` | Reels for `s` seconds | |
| `hurt x y` | Recoils, pushed by `x y` px per second | No if it does not hurt |
| `defeat` | Falls and stays down | |
| `revive` | Gets up. Only if it is down and not getting up already | |
| `play clip` | Plays a one-shot of its own | No if it cannot now |
| `hit_stop s` | Holds everything still for `s` seconds. A second one never shortens the first | |
| `face d` | Faces left if `d` is below 0, right if above | |
| `touch target x` | The world found `target`, whose middle is at `x`, in the hit area | |
| `place x y` | The world put the character elsewhere | |
| `set name`, `set name off` | Switches a [lasting state](#lasting-states) of the file on or off | No if the file has none of this name |
| `look x y`, `look off` | [Follows a point](#following-a-point) of the world, looks ahead again | No if nothing of it can follow |
| `value name x` | Gives a [value](#values) of the file its number, from 0 to 1 | No if the file has none of this name |
| `react event` | Plays what the file answers to `click`, `double_click`, `hold` or `seen`, see [reactions](#reactions) | No if it answers nothing |

An order for a clip that the file does not have does nothing and answers no. Old files have no `block` and no `stun`.

### The world

The runtime does not know walls and floors. In each tick it says how fast the character wants to move. The game moves it and answers with the place, the speed that is left, and whether it stands on something. Before the first answer it counts as not standing.

### A mascot

A file whose `kind` is `mascot` holds a character that stands somewhere and plays clips. Its format version is 2, and it has no numbers for walking and jumping, no basic movement but `idle`, and only one-shots of its own. This page holds for it, with these differences:

- The orders `move`, `jump`, `attack`, `block`, `stun`, `hurt`, `defeat` and `revive` do nothing, and those that answer say no. `play`, `face`, `look`, `hit_stop`, `place`, `size` and `reduced_motion` work as for everybody, and `set`, `value` and `react` only here.
- It asks the world nothing. It counts as standing from the first tick on, at the place where the game put it, also in the air. `Moving` and `Steps` do not happen, and its shadow lies at its feet.
- It can always act. Its state is `idle` or the name of the clip that runs, and its only signals are those of own clips: `clip_mark`, `clip_completed`, `clip_cut` and `clip_finished`.

Where the game moves it, its chains and feet follow as they do when a character is carried along.

A drawn thing for a page, `kind = "ui"` in `character.toml`, is a mascot in its file. It has a `box` besides, which a page fits to its element, and it has no shadow to draw. New, and may still change.

**It rests** when no tick changes what is seen until an order comes: no clip runs and no effect shows, no signal waits, no hit stop holds, it faces where it should, `reduced_motion` was not switched in the last tick, every track of the `idle` that it plays has one value only, no [lasting state](#lasting-states) moves, every [value](#values) has arrived, everything that [follows a point](#following-a-point) has arrived, and its chains and feet have come to a stop. A player may stop its ticks and its painting then. `<bonekit-view>` does so after two ticks of rest, and goes on with the next order.

## A tick

In this order:

1. Orders given since the last tick.
2. If `reduced_motion` was switched, [everything changes over](#reduced-motion).
3. If a hit stop holds: its time goes down by `dt` and the tick ends here. Nothing moves, no other time passes, no signal is sent, and what is drawn stays.
4. The time of a stun goes down. At 0 or less: `stun_finished`.
5. The [speed it wants](#moving).
6. The answer of the world.
7. [Steps](#steps), facing, [one-shots](#one-shots), blocks and stuns, [lasting states](#lasting-states), [values](#values), what [follows a point](#following-a-point), [effects](#effects).
8. The [signals](#signals) of this tick.
9. The [pose](#the-pose), and last the choice of the [next basic movement](#changes-of-the-basic-movement).

## What it can do now

`can act` means: not defeated, not in `hurt`, not stunned. Defeated lasts from the order `defeat` until `get_up` ends.

### The ladder

What stands higher cuts short what stands below it, never the other way round:

1. `defeat`, until `revive` has got it up again
2. `hurt`
3. `stun`
4. attacks
5. `block`
6. own clips

| While this runs | `play` | `block` | `attack` | `stun` | `hurt` | `defeat` |
|---|---|---|---|---|---|---|
| Nothing | plays | shows | strikes | shows | recoils | falls |
| Own clip | starts the new one | cuts it | cuts it | cuts it | cuts it | cuts it |
| Block | no | | cuts it | cuts it | [blocked](#block-and-stun) or cuts it | cuts it |
| Attack | no | waits | asks for the next strike | cuts it | cuts it | cuts it |
| Stun | no | waits | no | the longer one counts | cuts it | cuts it and the stun is over |
| Hurt | no | waits | no | waits, its time runs | starts anew | cuts it |
| Defeated, getting up | no | waits | no | nothing | no | nothing |

*Waits* means that it is remembered and shows as soon as nothing stronger runs.

Jumping and moving stand outside the ladder. They cut nothing: the legs jump or walk, the body finishes the strike.

### State

The name of the state is the one-shot that runs. Every attack is called `attack`. A clip is an attack if it has `active`; its name alone does not make it one, so an own clip `attack_big` is called `attack_big`. If none runs, it is the basic movement: `idle`, `walk`, `run`, `crouch`, `air` or `land`. `run` is walking with a [run share](#steps) above 0.5. A one-shot that only fades out does not count.

## Moving

`want` is the direction of `move`, or 0 if it cannot act. Speed `v` is the one the world left last time.

1. **On the ground or not** is what the world said last. If it stands now, did not in the tick before and was in the air for more than 0.08 seconds, it lands: signal `landed`, and a burst of [dust](#dust).
2. Two clocks: seconds since it landed, and seconds in the air. Each is 0 while the other runs. The landing is **settled** after `mix(0.28, 0.1, run share)` seconds.
3. A defeated character that recoils in the air starts `defeated` as soon as it stands.
4. **A jump** that was asked for is granted if it stands, is not crouching already and can act. It crouches for `length of the clip crouch x mix(1, 0.4, run share)`. A jump that is not granted is forgotten.
5. **Facing** follows `want` if `|want|` > 0.1, it stands, does not crouch, and `v.x want` >= -0.2 `walk |want|`. So it brakes before it turns.
6. **The target speed** is `want run` if it runs and does not block, otherwise `want walk`. It is 0 while it crouches or in the first 0.2 seconds after a landing, if its run share is below 0.3 and `|v.x|` below 1.2 `walk`.
7. **On the ground** `v.x` goes towards the target by `dt` times a rate, the first that fits:

   | When | Rate |
   |---|---|
   | It cannot act | 3.5 `walk` |
   | `\|target\|` <= `walk` and `\|v.x\|` <= 1.05 `walk` | 6.5 `walk` |
   | It gets slower or turns round: `\|target\|` < `\|v.x\|` or `target v.x` < 0 | 4.6 `run` |
   | Otherwise | 3.4 `run` |

8. **In the air** `v.x` goes towards `want max(|v.x|, 1.35 walk)` by 3 `walk dt`. Without `want` it keeps its speed.
9. **The crouch** gets shorter by `dt`. At 0 or less it leaves the ground: `v.y` = -`jump_speed sqrt(k)`, and with `want` also `v.x` = `want max(|v.x|, 1.35 walk)`, with the `v.x` from before point 7. The seconds in the air start at 0.1.
10. **Gravity:** `v.y` grows by `gravity dt` times 2150 while it rises, 2600 while it falls. Also on the ground, so that the world can say whether there still is one.

`v` is what the runtime asks of the world. `hurt` adds its push to the speed before the next tick. A hurt, a stun or a defeat in the crouch calls the jump off.

**Turning** takes 0.1 seconds: `turn` goes towards the facing, 1 or -1, by 20 `dt`. With `thin` = `mix(0.55, 1, |turn|)` the drawing is stretched by `thin` in x, with the sign of `turn`, and by `(2 - thin)^0.15` in y. At `turn` 0 the facing gives the sign. **It faces left** in the pose while `turn` is below 0.

## Steps

After the world has answered, with the speed `s` = `|v.x|` that is left:

- **Step share**, how much the feet follow the steps: towards 1 if it stands, can act and `s` > 0.05 `walk`, otherwise towards 0, by 9 `dt`.
- **Run share**: towards `(s - walk) / (run - walk)`, held between 0 and 1, by 6 `dt`.
- **Ground share**: towards 1 if it stands, otherwise 0, by 10 `dt`.
- **Brake share**: towards `min(s / walk, 1)` if it stands, `s` > 0.5 `walk` and it wants to turn round or to be slower by more than 0.5 `walk`; otherwise towards 0, by 9 `dt`.
- **The phase** counts cycles of steps. It grows by `s dt / (L size)`, where `L` = `mix(walk.stride / walk.duty, run.stride / run.duty, run share)`. So feet never slide, at any speed.
- **Signal `footstep leg`** when the phase passes a whole number plus the `phase` of that leg, if it stands and the step share is above 0.5.

All numbers of a leg, and `duty`, are mixed from `walk` and `run` by the run share. With `stride` = `L duty`, `p` = the part of `phase - leg.phase` after the whole number, and `q` = `(p - duty) / (1 - duty)`:

| | On the ground, `p < duty` | Swinging forward |
|---|---|---|
| `roll` in degrees | `roll smooth(0.62, 1, p / duty) - toe (1 - smooth(0, 0.14, p / duty))` | `mix(roll + 18 sin(pi min(2 q, 1)), -toe, smooth(0.15, 1, q))` |
| x | `stride (0.5 - p / duty)` | The curve below |
| y | `-h` | `-lift sin(pi q^0.85) - h` |

`h` = `heel sin(max(0, -roll))`: with its toes up a foot turns on its heel. The curve starts and ends at the speed of the ground. With `m` = `-stride (1 - duty) / duty`:

`x = (2q^3 - 3q^2 + 1) (-stride / 2) + (q^3 - 2q^2 + q) m + (3q^2 - 2q^3) stride / 2 + (q^3 - q^2) m`

This place and `roll`, times the step share, are added to what the clips make of the foot.

## One-shots

One-shots lie over each other, the newest on top. Only the newest can run; older ones fade out.

- **Start.** The one that runs is ended first. The new one starts at time 0 with weight 0.
- **Each tick** its time grows by `dt`. Its weight goes towards 1 by `dt / fade_in`, or, when it goes, towards 0 by `dt / fade_out`. It goes when it was ended, or by itself in the last `fade_out` seconds. Its time goes on while it fades out.
- **The end** comes when its time reaches its length, or when something cuts it short. Then it sends [its signal](#signals).
- **Four never end by themselves:** a block and a stun last as long as they hold, `defeated` (`hold` in the file) keeps its last pose, and so does the recoil of a defeat in the air.
- **It is gone** when it was ended and its weight is 0.

### Marks

New, and may still change. An own clip of a mascot or of a drawn thing can have `marks`: moments with a name, such as the one in which a hand claps. The file then has format version 4. They are in the order of their time, and several may have the same time or the same name.

A mark is passed in the tick in which the time of the clip reaches it: `time` is at or above the mark, and before this tick it was below. A mark at 0 is passed in the first tick. Then the signal `clip_mark` is sent. Marks of one tick come in the order of the file, and before the end of the clip if that falls into the same tick. A clip that was ended passes no more marks, although its time goes on while it fades out. A hit stop holds the time, and so the marks too.

### Attacks

`attack` picks the clip: `attack_air` in the air, `attack_run` if the run share is above 0.5 and the file has it, otherwise `attack`. The air counts from the last answer of the world that a tick has looked at.

**The hit area** is on from the tick in which the time of the clip reaches `active[0]` until it reaches `active[1]`. It is `hit`, times `size`, from the point under the character; facing left it is mirrored. While it is on, the first `touch` of each target in each attack sends `hit target`. The area follows the facing.

**A chain.** Strike 1 is `attack`, `attack_run` or `attack_air`; strike *n* is `attack`*n*. An `attack` during strike *n* asks for strike *n* + 1. The answer is yes if:

- the clip `attack`*n+1* exists and has `active`,
- it stands and the running clip is not `attack_air`,
- the time of the running clip is inside `combo`, or, without `combo`, between `active[0]` and the end.

The next strike starts in the first tick in which the hit area of this one has been on and is off again. It starts among the signals of that tick: after `attack_finished` of the old strike and what a game answers to it, and only if it stands and can still act.

### Block and stun

- A guard that is held shows as `block` when it stands, does not crouch and nothing stronger runs. While `block` shows, the character walks and does not run.
- `hurt` against a guard that shows does not hurt if `push.x` points against the facing or is 0. Then the speed grows by 0.3 of the push, `blocked` is sent, and `block` starts again from its beginning, so that the guard jerks.
- `stun` shows until its seconds are over. The seconds run in every state. A stun of 0.8 seconds takes 48 ticks of 1/60.
- `defeat` ends a stun at once.

### Defeat

On the ground `defeat` starts `defeated`. In the air it starts `hurt`, which then lasts until the ground and sends no signal of its own. `revive` starts `get_up`, also in the air. When that ends, the character can act again.

## Lasting states

New, and may still change. Such a state holds for as long as something is true: the mouse is over a button, a switch is on, a mascot listens. Only the file of a [mascot](#a-mascot) or of a drawn thing can have them, in `states`, and then its format version is 3. Each has a name, a `fade` in seconds, a `length`, whether it repeats (`loop`), and tracks like a clip.

**On and off.** Each state is on or off by itself, and any number of them can be on at once. The order `set` switches one, at any time, also while a clip runs or a hit stop holds. To switch on what is on already changes nothing. A name that the file does not have does nothing and answers no. A state is no one-shot: nothing cuts it short, it cuts nothing, it sends no signal, and what [State](#state) says does not change.

**Each tick,** for every state:

- If it is on or its weight is above 0, its time grows by `dt`.
- Its weight goes towards 1 while it is on and towards 0 while it is off, by `dt / fade`, with a `fade` of at least 0.001.
- If it is off and its weight is 0, its time is 0 again. So it begins anew the next time.

A state that ends in the middle of its fade goes back from where it is, and needs as long as it has come. One that is switched on again while it fades out goes up from where it is, and its time goes on. Its time also goes on while it fades out.

**At the beginning** there is nothing to fade from. A state that is on in the first tick that no hit stop holds has the weight 1 in that tick. So a switch that is on when a page opens does not roll there first.

**What it shows.** A state with `loop` starts again at its length. Another one keeps its last values from there on, for as long as it is on.

**The order.** What lies higher covers what lies below it, channel by channel:

1. the basic movement, for a mascot `idle`
2. the [values](#values), in the order of the file
3. the states, in the order of the file: the one written later lies higher. The order in which they were switched on does not matter
4. the one-shots, from the oldest to the newest

Each state moves the channels it has tracks for towards its values, by `smooth(0, 1, weight)`. Channels without a track in it stay as what lies below has made them. So two states that move different things are both seen whole, and of two that move the same thing the later one wins as far as it has faded in. A one-shot does the same over all of them, and after it the states are seen again as they are by then.

**Parts.** A track for a part shows or hides it while the weight of its state is above 0.5, in both directions of the fade.

**Reduced motion.** A state is still seen, but nothing moves on the way: its weight is 1 or 0 in the next tick. Every track holds one value: the average if the state has `loop`, as [below](#reduced-motion), and otherwise its last one. This counts from the tick in which `reduced_motion` was switched.

**It moves** while its weight is not yet 1 or 0, and while its weight is above 0 and it has a track with more than one value, unless it has no `loop` and has reached its length. Otherwise nothing has to be painted for it.

## Values

New, and may still change. A value is a number from 0 to 1 that picks the moment in a clip: how far a slider is, how much has arrived, how far a page is scrolled. Only the file of a [mascot](#a-mascot) or of a drawn thing can have them, in `values`, and then its format version is 6. Each has a `name`, the `clip` it moves through, an `ease` in seconds, and for reduced motion it can have `still`, a number of its own.

**The order `value`** gives a number, at any time. Below 0 it counts as 0, above 1 as 1. What is not a number changes nothing. Until the first order the number is 0. Whoever asks for the value gets the number that was given last, and not how far the picture has come.

**What it shows** is the clip at the second `at length`, where `at` is where the value is on its way to the number. No time passes in it: the same number always ends in the same pose, from whichever side it came. It is not played. It is no one-shot, it cuts nothing and nothing cuts it, and [State](#state) does not change. The same clip can be played besides, like every own clip.

**Each tick** that no hit stop holds, for every value. In the first one `at` is the number, so that a page that opens in the middle begins there. After that a number that jumps is eased, and one that keeps coming, as under a finger, is followed without delay. `quiet` is the time since the number changed last, 1 in the first tick, and `flow`, from 0 to 1, is how much it keeps coming:

```
quiet = quiet + dt
if the number is another one than in the tick before:
    if quiet <= 0.06: flow = min(1, flow + quiet / 0.06)
    quiet = 0
if quiet > 0.06: flow = 0
delay = ease (1 - flow)
```

With a `delay` below 0.01 `at` is the number and `speed` is 0. Otherwise `at` goes after the number with `speed` and `delay`, as [below](#following-a-point), and is there once it is nearer than 0.0005 and slower than 0.005. So an `ease` of 0 always follows at once.

**Channel by channel** a value lies over the basic movement and under the [lasting states](#lasting-states). It always counts whole: the channels that its clip has tracks for belong to it, and what `idle` does with them is not seen. Of two values that move the same thing the later one in the file wins. A state or a one-shot that moves the same covers it for as long as it is there, and afterwards the value is seen again as it is by then. What [follows a point](#following-a-point) is added to it as to everything else, only `look` belongs to the value if its clip moves it. A track for a part shows or hides it at once.

**Marks.** When `at` goes up past a [mark](#marks) of the clip, `clip_mark` is sent: `at length` is at or above the mark, and before this tick it was below. On the way down nothing is sent, and the next time up it is sent again. The first tick sends nothing, and there is no `clip_completed` and no `clip_cut`. Marks of values come after those of the one-shots, in the order of the file.

**Reduced motion.** A value without `still` shows its number at once: `at` is the number, and `speed` is 0. One with `still` stays there, whatever number it is given, and sends no marks. The number is remembered and counts again when the switch goes back. The clip itself is not made calmer, because it shows how far something is.

**It has arrived** when `at` is the number, or `still` where that counts, `speed` is 0 and `quiet` is above 0.06.

Where the number comes from belongs to whoever gives the order. `<bonekit-view>` takes it from a slider, a progress bar or the scrolling of the page; its rules are in the [guide](guide.md#follow-a-number). In a game the game gives it.

## Reactions

New, and may still change. The file of a [mascot](#a-mascot) or of a drawn thing can say by itself which clip answers what happens to it. This is the list `on`, and with it the format version is 4. Four events have a name: `click`, `double_click`, `hold` for a long press, and `seen` for coming into view.

**The order `react`** plays the clip of an event, by the same rules as `play`. So a reaction is an own clip like any other: it cuts the one that runs, it lies over all [lasting states](#lasting-states) and [values](#values), and afterwards they are seen again. It answers no, and does nothing, if the file has no clip for the event, or if `play` refuses it.

**In turn.** An event with several clips plays the first one the first time, the next one the next time, and after the last the first again. Each event counts by itself. An answer of no does not count.

**Seen once.** `seen` is answered only the first time, and with no from then on. With `seen_again` in the file it is answered each time.

What a click is, how long a press has to be and when something is in view belong to whoever gives the order. `<bonekit-view>` gives it by itself; its rules are in the [guide](guide.md#reactions-in-the-file). In a game the game gives it.

## Following a point

New, and may still change. Eyes, head and body go after a point: the mouse on a page, or somebody in a game. The order `look x y` gives the point, in the world, until the next `look`; `look off` ends it. A point that is not two finite numbers is the same as `look off`. Whoever gives the order gives it again when the point moves.

**What follows** is `follow` in the file, only in the file of a [mascot](#a-mascot) or of a drawn thing, and with it the format version is 5:

| Field | Meaning |
|---|---|
| `from` | Where it looks from, in the drawing |
| `reach` | The distance, in units of the drawing, from which on it goes no further |
| `forget` | Seconds without movement after which a pointer is of no more interest. It belongs to whoever gives the order, the runtime does nothing with it |
| `moves` | A list: the `channel`, which is `look`, the angle of a bone or its place; `most`, two numbers, how far it goes for a point at the right and for one below; and `delay` in seconds |

A file without `follow` that has eyes can do it all the same when it is told to, also a character for a game. `from` is then the middle of the eyes and `reach` twice their height above the ground. Two things move: `look` with `most` 1, 1 and a `delay` of 0.12, and the bone of the face with 0.3. A mascot tilts its head by 6 degrees for a point at the side; a character for a game, which stands sideways, nods by 9 degrees for one below. Without `follow` and without eyes nothing follows, and the order answers no.

**The aim.** The point is brought into the drawing: minus the place of the character, divided by `size`, and turned over while it faces left. With `far = (point - from) / reach` and its length `l`:

`aim = far (2 - l)` if `l` is below 1, otherwise `far / l`

So it is never longer than 1, it is 0 on the very place it looks from, and it changes there without a jump.

**Each tick,** for every entry of `moves`: three numbers go after `aim.x`, `aim.y` and 1 while there is a point, and after 0, 0 and 0 while there is none. Each has a speed besides, and both begin at 0. With `rate = 2 / delay`, a `delay` of at least 0.01, and `left = exp(-rate dt)`:

```
off = at - goal
push = speed + rate off
at = goal + (off + push dt) left
speed = (speed - rate push dt) left
```

It starts softly, arrives softly, and from rest, never goes past its goal. Once all three are nearer than 0.0005 and slower than 0.005, they are at their goal and stand still.

Defeated, a character follows nothing: it is as if there were no point. A hit stop holds this like everything else.

**In the pose** it comes after the values, the lasting states and the one-shots, and before the chains, so that what hangs on the head swings with it. `x`, `y` and `on` are the three numbers:

- A bone turns by `most.x x + most.y y` degrees more, or its place goes by `most.x x`, `most.y y` further. It is added. So a clip or a state that turns the head turns it from where following has it, and there is no jump at its beginning or at its end.
- Eyes cannot look at two things. A lasting state or a one-shot with a track for `look` keeps them, as far as it is laid over the pose. A [value](#values) with such a track keeps them whole, and `free` is 0. Otherwise `free` is the product of `1 - smooth(0, 1, weight)` over all of these. `way` is `x, y` minus 0.2 times the `x, y` of the next entry of `moves`, if there is one, and is cut to the length 1. Then `look = look (1 - on free) + way most free`. So the eyes go ahead, and come back a little once the head has come after.

A state that is held goes on, and so does following, under and after every clip.

**Reduced motion.** Nothing follows: all numbers and speeds are 0 at once, also in the tick of the switch. The point is remembered and counts again when the switch goes back.

**Limits.** The program that writes the file sees to it that `most` stays within the joint: at most 45 degrees, and never more than the limit of a chain.

When a pointer counts, and how long, belongs to whoever gives the order. `<bonekit-view>` gives it by itself; its rules are in the [guide](guide.md#follow-the-pointer). In a game the game gives it.

## Signals

| Signal | When |
|---|---|
| `attack_started` | An attack or a strike of a chain starts |
| `hit_started`, `hit_ended` | The hit area goes on and off. Both are missing if the attack was cut before; `hit_ended` comes if it was cut in between |
| `hit target` | Once for each target and attack |
| `attack_finished` | It ended or was cut. Once for every `attack_started` |
| `hurt_finished` | A recoil ended or was cut |
| `blocked` | A hit met the guard |
| `stun_finished` | The stun is over, also through `defeat` |
| `defeat_finished` | `defeated` reached its last moment |
| `revived` | `get_up` ended |
| `clip_mark mark clip` | An own clip passed one of its [marks](#marks), or a [value](#values) did on its way up |
| `clip_completed clip` | An own clip reached its length |
| `clip_cut clip` | An own clip was cut before its length |
| `clip_finished clip` | An own clip ended or was cut. Right after `clip_completed` or `clip_cut`, one of which always comes first |
| `landed`, `footstep leg` | See above |

**At once** come `attack_started`, `blocked` and `hit`: they belong to the order that causes them. Everything else is sent together near the end of a tick, in the order in which it happened. So an own clip that an attack cuts short reports its end after `attack_started`. `attack again` is the exception: it sends what the old attack still has to say, with `attack_finished`, before its own `attack_started`.

**A game may give orders while it is told of a signal.** They count at once, for the signals that follow and for the pose of this tick. What they cause to be sent near the end of a tick comes in the next one.

## The pose

The pose is made after the signals, in this order:

1. The [basic movement](#the-basic-movement) gives every channel a value.
2. The [steps](#steps) move the feet.
3. The clips of the [values](#values) are laid over it.
4. The [lasting states](#lasting-states) are laid over that.
5. The one-shots are laid over that.
6. What [follows a point](#following-a-point) is added.
7. Facing left, [sides change](#facing-left).
8. [Chains](#chains) swing.
9. [Feet stand](#feet-that-stand) and legs bend.
10. The [face](#the-face) follows.

`format.md` says how a track gives a value at a time. A looped clip starts again at its length; another one keeps its last value.

### The basic movement

Every movement shows one clip or a mix. A clip that is mixed by `w` adds `w` times its values. A channel that a clip does not move has its `rest` value there.

| Movement | Clips |
|---|---|
| `idle`, `crouch`, `land` | The clip of that name |
| `walk` | `walk` and `run` by the run share, and over both `brake` by the brake share |
| `air` | With `f` = `v.y / 700`, held between -1 and 1: `rise` at -1, `top` at 0, `fall` at 1, mixed in between. `f` keeps its value while it stands |

`walk` and `run` are placed by the steps: at the seconds `(phase mod loops) cycle`. Both stay in time with the feet and with each other.

### Changes of the basic movement

At the end of each tick the next movement is chosen: the first row that fits. It fades in over the given seconds, evenly, while the old one goes on and fades out. **A change waits until the fade before it is complete.** A movement starts with the first moment of its clip, in the tick after the choice, with the weight of one tick.

| From | To | When | Fade |
|---|---|---|---|
| `idle`, `walk` | `air` | In the air for more than 0.08 seconds | 0.12 |
| `idle`, `walk`, `land` | `crouch` | It crouches for a jump | 0.07 |
| `land` | `air` | In the air for more than 0.08 seconds | 0.12 |
| `idle` | `walk` | It moves | 0.2 |
| `walk` | `idle` | It stands and does not move | 0.25 |
| `crouch` | `air` | It does not stand | 0.07 |
| `crouch` | `walk` | It moves | 0.2 |
| `crouch` | `idle` | It does not crouch for a jump any more | 0.25 |
| `air` | `land` | It stands | 0.04 |
| `land` | `walk` | It moves and the landing is settled | 0.2 |
| `land` | `idle` | The clip ends within 0.3 seconds | 0.3 |

*It moves* means: it stands, does not crouch, can act, and either `|want|` > 0.1 or `s` > 0.1 `walk`. Seconds that differ by less than 0.00001 count as equal here.

### One-shots over it

From the oldest to the newest, each moves the channels it has tracks for towards its values, by `smooth(0, 1, weight)`. A looped one starts again at its length.

Channels in `lower` follow less: by the ground share times one minus the step share. So the steps keep the legs while it walks, and the jump keeps them in the air. A clip with `air` is the other way round: by one minus the ground share.

**Parts.** A part is shown as its `rest` value, the [values](#values) and the [lasting states](#lasting-states) say, unless a one-shot has a track for it: above 0.5 it shows. A one-shot that was ended counts for parts as long as its weight is above 0.5.

**What fades.** How much is seen of a bone, a part, a part of the face or an eye is a number like the others, from 0 to 1. Clips blend it, [values](#values), [lasting states](#lasting-states) and one-shots lie over it by their weight, and [reduced motion](#reduced-motion) treats it as they do. It is in no `lower`, and nothing that follows a point moves it. [What it looks like](#what-is-seen-in-part) stands below.

### Facing left

The drawing is mirrored. If the file has `facing_left`, then in the pose:

- each pair of `bones` exchanges what it does: the offset from its place at rest, the angle and the scale,
- for each pair of `parts`, the second shows when the first should, and the first is hidden. Facing right the second is hidden.
- two of a pair also exchange how much of them is seen, if they fade.

### Chains

Chains lag behind and swing on. Every bone of a chain drags a particle at its tip. With `moved`, the way since the last pose in units, forward positive in x and down in y; for each bone from the root of the chain to its tip:

1. `goal` is where its tip is in the pose so far, in the space of the drawing.
2. A new particle starts at `goal` with speed 0.
3. Its place loses `moved drag`. Its speed grows by `(goal - place) stiffness dt`, then shrinks by the factor `exp(-damping dt)`. Its place grows by `speed dt`.
4. The bone turns by the angle from `goal` to the particle, seen from its joint, held between -`limit` and `limit` radians.

If `moved` is longer than 150 units, the character was placed and not moved: then it counts as 0, and all feet forget where they stood.

### Feet that stand

A foot that the pose puts on the ground stays where it stands in the world, also while clips blend. It remembers a spot in the world, an offset from the pose, and how far it is in a step back into place. For each leg in the order of the file, with the foot of the pose at `x`, `y`:

- **In a step:** it goes on by `dt / 0.17`. The offset is the one at its start times `1 - smooth(0, 1, step)`, and the foot is lifted by `20 sin(pi step)` units. The step is over at 1 or without ground. Then, if it stands, the foot takes the spot where it hangs.
- **Down:** it stands on the ground, `y` is lower than 2.5 units above `ball`, and `turn` is 1 or -1. Without a spot it takes `x` plus its offset. The spot moves back by `moved.x`, and the offset is the spot minus `x`. If the offset is larger than 40 units while the character moves or crouches, or 7 otherwise, and less than half of the legs are in a step, it starts a step.
- **Otherwise** it has no spot, and the offset shrinks by the factor `exp(-16 dt)`.

The foot is then at `x` plus the offset.

**The leg** follows from the foot in the space of the bone above the thigh, so squash above it just works. With the three parts `a` (thigh), `b` (shin) and `c` (foot, to `ball`) as they are at rest:

1. `yaw` is the x scale of the foot: its sign, and at least 0.6. `c.x` is multiplied by it. It turns foot and knee from pointing forward to pointing back.
2. The ankle is the foot minus `c`, turned by the angle of the foot.
3. The leg is stretched if the ankle is farther from the hip than 0.985 of its length, at most to 1.35.
4. The knee bends to the side of `bend yaw` so that thigh and shin reach the ankle. The distance is held between the difference of both lengths plus 8 and their sum minus 0.01.
5. The foot bone points from the ankle to the foot, with the scale `yaw`, 1 times the length that is left over, divided by the length of `c`.

## The face

Six values come from the clips: `look` (two numbers), `lid`, `lid_bend`, `brow`, `mouth`, `pupil`. Blinks are keys of `lid` in the clips, so there is no chance in them. The face hangs on its bone.

| Piece | Where |
|---|---|
| Every eye, eyebrow and part | Its place plus `look depth` |
| Eye | Its width times `1 + look.x turn` |
| Iris | Its place plus `look eye_travel`, width times `width` |
| Pupil | Scaled by `pupil` in x and `mix(1, pupil, 0.5)` in y |
| Upper lid | Lower by `mix(-4, drop, lid)` |
| Lower lid | Lower than the upper one by `mix(110, 2, smooth(0.5, 0.9, lid))` |
| Both lids | Every point lower by `bow (x / (48 width))^2`, where `x` is its distance from the middle and `bow` = `mix(14, mix(-13, 18, lid_bend), smooth(0.1, 0.85, lid))` |
| Eyebrow | Lower by `10 lid - 11 brow`, turned by `-brow tilt` radians |
| `mouth_open` | Seen while `mouth` > 0.04, scaled by `mix(0.8, 1, mouth)` in x and `mouth` in y |
| `mouth_closed` | Seen otherwise |

White, iris, pupil, glint and lids are seen only inside the mask of their eye.

## Effects

An effect belongs to the clips in `clips`. While one of them runs, `t` is the time of the clip minus `start`. Below 0 nothing shows. Picture number `floor(t / step)` shows; a looped effect starts again after the last one, another one is over. With `done` = the part of `t / (step x number of pictures)` after the whole number, it is turned by `mix(turn[0], turn[1], done)` degrees and scaled by `mix(grow[0], grow[1], done)` around `at`.

**The burst.** The last effect with `hit` in `clips` shows where a strike connects. With each `hit` it starts anew. Its place in the world is the middle of the hit area, plus, in the direction of the facing, half the way from there to the target, but not below 0, plus 0.2 of the width of the area. It stays there until its pictures are over, and then shows none.

**The shadow** lies on the last ground the character stood on. With `height` = its distance from there / 260 px, held between 0 and 1: scale `k mix(1, 0.6, height)`, opacity `mix(1, 0.45, height)`.

### Dust

Dust is drawn with the picture `dust` of the file; without it there is none. `half` is the first number of `shadow.half`, and `small` = the `size` of the file / 0.8, at most 1.

| | Landing | Trail |
|---|---|---|
| When | With `landed` | While it stands, `s` > `walk`, and the brake share is above 0.5 or the run share above 0.4 |
| Puffs | `half / 12`, rounded, at least 6, at once | Half as many, at least 4, spread evenly over 0.35 seconds, again and again |
| Place | Up to `half` to both sides and 2 up and down, around 4 px above the ground | Half as wide |
| Direction | Up, up to 80 degrees to both sides | The same |
| Speed | 60 to 170 | 20 to 69.7 |
| Size of the picture | 0.5 to 1.1 | 0.7 of that |
| Life | 0.55 | 0.35 |

Places, speeds and sizes are multiplied by `k`, speeds and sizes also by `small`. A puff falls with 120 `small` px per second squared and does not move with the character. Its size is multiplied by 0.4 at the start, 1 at a quarter of its life and 0 at the end, smoothly in between.

**Chance.** This is the only place with chance in it. A runtime takes a seed, a whole number of 32 bits, and gets the same puffs for the same seed and the same input. The generator is Mulberry32. `state` starts as the seed, every step is cut to 32 bits, `>>` shifts in zeros:

```
state = state + 0x6D2B79F5
t = (state ^ (state >> 15)) * (state | 1)
t = t ^ (t + (t ^ (t >> 7)) * (t | 61))
number = (t ^ (t >> 14)) / 4294967296
```

Seed 1 gives 0.6270739405881613, 0.002735721180215478, 0.5274470399599522. Each puff takes five numbers: place in x, place in y, direction, speed, size, each from the low end of its range to the high end. Directions go from left to right. The Godot addon uses the generator of Godot and a new seed each time, so its single puffs are not part of the test data.

## Reduced motion

The switch keeps every speed, every time and every signal. It changes what is seen:

- Chains do not swing. After switching, all particles start anew.
- `turn` is the facing at once.
- Nothing [follows a point](#following-a-point), from the next tick on.
- No dust.
- Effects are scaled and turned as at half their way. Looped ones show their first picture.
- The clips are calmer. Their lengths stay:

| Channel | In | Value |
|---|---|---|
| Scale of the root bone | Every clip | 1, 1. Not in `defeated` and `get_up` if its y ends below 0.8 in `defeated`: a body that falls by sinking flat has to be seen |
| Angles of the bones in chains | Every clip that has them, and every basic movement | The average of `idle` |
| All but `lid` | `idle` | The value at second 0 |
| All but `lid` and parts | `stun` | The average of the clip |
| Place of the trunk, the first bone that hangs on the root | `walk`, `run` | The average of the clip |
| The same | `land` | 0.4 of the way from its last value to each key, and never higher than the last value |

The first row that fits counts. [Lasting states](#lasting-states) and [values](#values) have rules of their own. An average is the mean of 24 values, at the seconds `n length / 24`. The basic movement takes the new clips one tick after the switch. A one-shot that runs keeps the clip it started with.

## Output

After each tick a runtime has to give:

| What | Where |
|---|---|
| The speed it asks of the world | [Moving](#moving) |
| The signals, in order | [Signals](#signals) |
| State, facing, whether it can act, the number of the strike | [State](#state) |
| The hit area, while it is on | [Attacks](#attacks) |
| Every bone: angle, place, scale | [The pose](#the-pose) |
| The face and which parts show | [The face](#the-face) |
| How the drawing is stretched | [Moving](#moving) |
| Shadow, effects and dust | [Effects](#effects) |

What is drawn, from back to front: the shadow, the `skins` with the face behind the mesh number `below`, the effects, the dust.

### What is seen in part

`fades` in the file says which channels each thing fades with, from the outermost: all that carry it and its own. `format.md` describes the table. For each thing, from back to front:

1. A channel above 0.998 does not count: the thing is whole.
2. The outermost channel that counts makes a **group**. Things that follow each other and have the same group are painted together, each over the one before, as if they were whole, and the picture that makes is laid down with the value of the channel. So nothing shows through that lies under another shape.
3. Every channel further in that counts is multiplied with the alpha of the thing itself, inside the group, shape by shape.
4. The shadow is never in a group. Its alpha is multiplied with the channels that carry the whole character.
5. What fades with an eye does so by its iris, white, lids and eyebrow. Its mask stays whole.
6. A thing below 0.002, by its group or by its own alpha, is not painted.

A group is one level deep, because Godot cannot put one inside another. A group of a single thing with a single shape is painted without a picture of its own: that looks the same and costs nothing. While everything is whole no group is made. Effects and dust do not fade.

## Accidents

Things that the addon does because of how Godot works.

| What | Contract? |
|---|---|
| A change of the basic movement waits for the fade before it, so it can come up to 0.3 seconds late | **Yes.** It is easy to do, and without it three clips would have to blend |
| The clock of `brake` starts when walking starts, and goes on only while the brake share is above 0.00001 | **Yes.** It loops, and it is seen |
| `rise`, `top` and `fall` each have a clock that goes, and starts anew with the air, only while its share is above 0.00001. One that comes in later goes on from the jump before | **Yes.** They loop, and it is hardly seen |
| In the first tick a character is not on the ground yet | **Yes,** through the first answer of the world. Nothing is seen of it |
| The basic movement changes its clips one tick after `reduced_motion` is switched | **Yes.** Chains that start to swing again start from it |
| An own clip reports its end after the `attack_started` that cut it | **Yes** |
| In the last tick of a fade the old movement still adds 0.00001 of its values | No. It is below the tolerance |
| Places and speeds have 32 bits, so a share can arrive at 0.99999996 instead of 1 | No, but the world of the test data has it, see below |
| Bones without any channel keep what the tick before did to them | No. The program writes no such file |
| `attack again` sends `attack_finished`, and the game starts another attack before it returns | No. Only that the order of the signals holds |
| The body moves by less than it was asked to, by a hair's breadth | No. That is the world |

## Test data

`tests/runtime/` holds one text file for each example character: what a game orders, what the world answers, and what the addon makes of it. Kirana, Gupala and Raka have two legs, Oren has four. Jalak and Naga have a body of their own, `body = "own"`; Naga has no legs at all. Kirana has a chain of three strikes and `facing_left`. Kirana and Naga also go through the whole [ladder](#the-ladder), every state against every order. `_mascot.txt` is the [mascot](#a-mascot) of the template, `characters/_mascot`, `_switch.txt` and `_loader.txt` are the two drawn things, and `_states.txt` is the same mascot with the [lasting states](#lasting-states), the [reactions](#reactions), the [marks](#marks) and the [follow](#following-a-point) of `tests/states.toml`. `_values.txt` is that one with the [values](#values) of `tests/values.toml` besides. `_fades.txt` is the mascot with the states and with what fades in `tests/fades.toml`, and `_ghost.txt` is Kirana with `tests/fades-game.toml`. The script builds them by itself.

### Layout

Lines that start with `#` are comments. Numbers have at most six digits after the point.

`[scene name]` starts a scene with a new character, at 0 0, facing right, with the settings of its file. Every scene runs with ticks of 1/60 second. The lines that follow start with the number of their tick, counted from 1, and are in order. A tick without lines is an ordinary tick.

| Line | Meaning |
|---|---|
| `5 do hurt -300 0 : yes` | An [order](#orders) before tick 5, with its answer if it gives one. Also `size s`, `calm 1` or `calm 0` for `reduced_motion`, `set hover 1` or `set hover 0`, `value sun 0.4`, `react click`, and `look 900 -300` or `look off` |
| `5 world x y vx vy floor` | What the world answered in tick 5. `floor` is 1 or 0. See below for ticks without it |
| `5 say hit a` | A signal in tick 5. All of them are there, in order. Those that an order sends at once follow the order |
| `5 answer hit_stop 0.07` | An order that the game gives while it is told of the signal in the line before |
| `5 is walk 1 1 0` | From here on: state, facing, can act, number of the strike. It holds until the next such line |
| `5 see` | What there is to see after tick 5, in the lines that follow, which have no number |

**The world without a line.** The character moves by its speed times 1/60. If it stood before and `vy` is not negative, it stays at its height, `vy` becomes 0 and it still stands. Otherwise it does not stand. Places and speeds are rounded to 32 bits. This matters: at 60 ticks a second a run share goes 1, 0.9, 0.8 and so on, and the last digit decides in which tick it is 0.5.

In a tick that a hit stop holds, the world is not asked.

| Line after `see` | Meaning |
|---|---|
| `place x y vx vy` | In the world, px and px per second |
| `rig x y` | How the drawing is stretched, without `size` |
| `shadow y scale opacity` | `y` in px below the character |
| `trail` | Only if there is one |
| `hit left top width height` | Only while the hit area is on. In px from the character |
| `effect name picture angle scale x y` | For each one that shows, in the order of the file. Degrees, and units in the drawing |
| `bone name angle [x y [sx sy]]` | Against its parent, in degrees and units. Without `x y` it is at the place in the file, without `sx sy` its scale is 1 |
| `face look.x look.y lid lid_bend brow mouth pupil` | |
| `hidden part ...` | Parts with a channel that do not show, by name. Only if there are any |
| `fade name amount` | One for each channel that fades, in the order of the file |

Place, scale, angle and clips of the face and the meshes follow from these numbers. Pictures of them are compared by `tests/pictures.sh`.

### Tolerance

Words, whole numbers and the ticks in which something happens have to be the same. **Numbers after `see` may differ by 0.02** degrees, units, px or whatever they count, and a whole turn more or less is the same angle. It is the limit that `crates/play` has been held to since it exists: far below what an eye sees, and far above what rounding does.

| Where a difference comes from | How large it is |
|---|---|
| The files have three digits after the point | 0.0005 |
| The world without a line | Up to 0.001 px, above that the tick has a line |
| Godot keeps bones in 32 bits | Up to 0.001 in general |
| Chains and feet that remember all this | Up to 0.02, see below |

A bone of a chain whose particle passes right beside its joint turns by degrees for a difference in the last digit. No tolerance can tell that from a fault. So the data looks only when every particle has been more than 15 units away from its joint for 8 ticks, and a look that falls into such a moment comes a little later.

### Making it again

```sh
tests/runtime.sh            # lets Godot play everything again and fails when it differs from tests/runtime/
tests/runtime.sh --write    # writes tests/runtime/ anew, after a change that is meant
```

`tests/check.sh` runs the first one, so a change in the addon that changes what a character does cannot go unnoticed. The files are compared line by line: words have to be the same, numbers may differ by 0.002, which is what another processor may do. The script also proves that it would notice: a running speed that is wrong by 2 percent has to fail.

`tests/core.sh` holds the Rust core inside Godot against the same files, with the tolerance above.

Who changes the behaviour on purpose changes it here, in the addon and in every other runtime, in the same pull request.
