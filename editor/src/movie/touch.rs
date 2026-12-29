//! A pointer that uses a drawing as somebody would: it comes in, presses, switches on and off, pulls, and leaves. A film
//! of a button that only rests shows nothing of it, and what a hand does is never the same twice, so the film has a hand
//! of its own: every state that the file has, one after the other, and each for long enough to be seen.

use std::sync::Arc;

use bonekit_play::{Character, Look, Picture, TICK, smoothstep};
use eframe::egui::{Pos2, pos2};

use crate::thing::{SCROLL, Thing, answers, slides, turns};

/// The states that the pointer brings about, and those that show nothing by themselves.
const BY_HAND: [&str; 5] = ["hover", "press", "on", "focus", "disabled"];
/// How long the pointer is on its way.
const WAY: f64 = 0.55;

enum Do {
    /// Goes there within so many seconds.
    Go(Pos2, f64),
    /// Comes into view, or leaves it.
    Come(bool),
    Press(bool),
    /// What the file answers by this name.
    Say(&'static str),
    Hold(usize, bool),
    /// A value goes to this number within so many seconds.
    Pull(usize, f64, f64),
}

/// Whether there is anything to do with it.
pub fn answers_a_hand(c: &Character) -> bool {
    c.is_mascot()
        && (c.file.head.follow.is_some()
            || !c.states.is_empty()
            || !c.values.is_empty()
            || !c.file.head.on.is_empty())
}

/// What happens, each with its second, and when it is over.
#[derive(Default)]
struct Script {
    all: Vec<(f64, Do)>,
    long: f64,
}

impl Script {
    fn then(&mut self, what: Do, wait: f64) {
        self.all.push((self.long, what));
        self.long += wait;
    }

    fn click(&mut self, wait: f64) {
        self.then(Do::Press(true), 0.16);
        self.then(Do::Press(false), wait);
    }

    /// `thing` rests, and rests again at the end.
    fn new(thing: &Thing) -> Script {
        let c = &thing.c;
        let mut script = Script::default();
        // What an event sets off is seen to its end, and then for a moment more.
        let event = |event: &str| {
            let on = c.file.head.on.iter().filter(|[e, _]| e == event);
            let names = on.map(|[_, clip]| &clip[..]).chain([event]);
            let long = names.filter_map(|n| Some(c.clips[c.clip(n)?].length));
            long.fold(0.0, f64::max)
        };
        let state = |i: usize| {
            let clip = &c.states[i].clip;
            let long = if clip.looped { 2.0 } else { 1.0 } * clip.length;
            (c.states[i].fade + long + 0.4).clamp(1.2, 3.0)
        };
        let [x, y, w, h] = thing.room().map(|n| n as f32);
        let on_it = match thing.button().map(|b| b.map(|n| n as f32)) {
            Some([left, top, wide, high]) => pos2(left + 0.72 * wide, top + 0.62 * high),
            None => pos2(x + 0.6 * w, y + 0.62 * h),
        };
        let away = pos2(x + 1.3 * w, y + 1.45 * h);
        let pulled = slides(c).filter(|s| s.1);
        let follows = c.file.head.follow.is_some();
        let hand = pulled.is_some()
            || follows
            || c.state("hover").or(c.state("press")).is_some()
            || turns(c).is_some()
            || ["click", "double_click", "hold"]
                .iter()
                .any(|e| answers(c, e));
        let idle = c.clip("idle").map_or(0.0, |i| c.clips[i].length);
        // One that a hand can do little with shows first what it does by itself.
        script.long = if hand {
            0.5
        } else {
            (2.0 * idle).clamp(0.8, 3.0)
        };
        if answers(c, "seen") {
            script.then(Do::Say("seen"), event("seen") + 0.4);
        }
        if hand {
            script.then(Do::Go(away, 0.0), 0.0);
            script.then(Do::Come(true), 0.0);
            if follows {
                // Eyes that follow it are seen best while it goes round, and not over it.
                let high = y - 0.35 * h;
                for to in [pos2(x + 1.25 * w, high), pos2(x - 0.25 * w, high)] {
                    script.then(Do::Go(to, 0.9), 1.2);
                }
            }
            let to = pulled.map_or(on_it, |(i, _)| thing.thumb(thing.value(i)));
            script.then(Do::Go(to, WAY), WAY);
            script.long += c.state("hover").map_or(0.2, |i| state(i).min(1.4));
        }
        if let Some((i, _)) = pulled {
            let from = thing.value(i);
            script.then(Do::Press(true), 0.3);
            for to in [1.0, 0.1, from] {
                script.then(Do::Pull(i, to, 0.8), 1.0);
            }
            script.then(Do::Press(false), 0.6);
        } else if hand && (c.state("press").is_some() || answers(c, "click") || turns(c).is_some())
        {
            let done = (event("click") + 0.5).max(1.2);
            script.click(turns(c).map_or(done, |i| done.max(state(i))));
            if turns(c).is_some() {
                script.click(done);
            }
        }
        if c.file.head.on.iter().any(|[e, _]| e == "double_click") {
            script.click(0.12);
            script.click(0.0);
            script.then(Do::Say("double_click"), event("double_click") + 0.5);
        }
        if c.file.head.on.iter().any(|[e, _]| e == "hold") {
            // It answers by itself after half a second.
            script.then(Do::Press(true), 0.6 + event("hold"));
            script.then(Do::Press(false), 0.5);
        }
        if hand {
            script.then(Do::Go(away, WAY), WAY);
            script.then(Do::Come(false), 0.5);
        }
        // What a page switches, and a number that it gives.
        for i in 0..c.states.len() {
            let name = &c.states[i].clip.name[..];
            if !BY_HAND.contains(&name) && turns(c) != Some(i) {
                script.then(Do::Hold(i, true), state(i));
                script.then(Do::Hold(i, false), 0.6);
            }
        }
        for (i, value) in c.values.iter().enumerate() {
            if pulled.is_some_and(|(p, _)| p == i) {
                continue;
            }
            script.then(Do::Pull(i, 1.0, 2.2), 2.9);
            // A page that is scrolled goes back the way it came, but work that is done begins anew.
            let back = if value.name == SCROLL { 1.4 } else { 0.0 };
            script.then(Do::Pull(i, 0.0, back), back + 0.5);
        }
        script
    }
}

/// Where the pointer is drawn, as a point of the drawing.
#[derive(Clone, Copy, Debug)]
pub struct Hand {
    pub at: Pos2,
    /// 1 while it presses.
    pub down: f32,
    /// How much of it is seen.
    pub seen: f32,
}

pub struct Touched {
    pub thing: Thing,
    script: Script,
    next: usize,
    time: f64,
    hand: Hand,
    comes: bool,
    presses: bool,
    way: Option<([Pos2; 2], [f64; 2])>,
    pulls: Vec<(usize, [f64; 2], [f64; 2])>,
}

impl Touched {
    pub fn new(mut thing: Thing) -> Touched {
        // A page that is not scrolled yet, and work that has not begun. A slider shows its colour from the beginning.
        let pulled = slides(&thing.c).filter(|s| s.1).map(|s| s.0);
        for i in (0..thing.c.values.len()).filter(|i| pulled != Some(*i)) {
            thing.begin_at(i, 0.0);
        }
        Touched {
            script: Script::new(&thing),
            thing,
            next: 0,
            time: 0.0,
            hand: Hand {
                at: Pos2::ZERO,
                down: 0.0,
                seen: 0.0,
            },
            comes: false,
            presses: false,
            way: None,
            pulls: vec![],
        }
    }

    pub fn length(&self) -> f64 {
        // Whole ticks, or the second round would begin between two of them.
        (self.script.long / TICK).ceil() * TICK
    }

    /// Lets it rest for a tick before anything happens.
    pub fn wait(&mut self) {
        self.thing.led(None, false);
    }

    pub fn tick(&mut self) {
        let long = self.length();
        self.time += TICK;
        if self.time > long + TICK / 2.0 {
            (self.time, self.next) = (TICK, 0);
        }
        let now = self.time;
        while let Some((at, what)) = self.script.all.get(self.next)
            && *at < now
        {
            self.next += 1;
            match what {
                Do::Go(to, long) => {
                    self.way = Some(([self.hand.at, *to], [now - TICK, long.max(1e-6)]));
                }
                Do::Come(comes) => self.comes = *comes,
                Do::Press(down) => self.presses = *down,
                Do::Say(event) => {
                    self.thing.react(event);
                }
                Do::Hold(state, on) => self.thing.pinned[*state] = *on,
                Do::Pull(value, to, long) => {
                    let from = self.thing.value(*value);
                    let pull = (*value, [from, *to], [now - TICK, long.max(1e-6)]);
                    self.pulls.push(pull);
                }
            }
        }
        let part = |[from, long]: [f64; 2]| smoothstep(0.0, 1.0, (now - from) / long);
        if let Some(([from, to], when)) = self.way {
            self.hand.at = from.lerp(to, part(when) as f32);
        }
        for (value, [from, to], when) in &self.pulls {
            let number = from + (to - from) * part(*when);
            self.thing.give(*value, number);
            if self.presses {
                self.way = None;
                self.hand.at = self.thing.thumb(number);
            }
        }
        self.pulls.retain(|(_, _, [from, long])| now - from < *long);
        let to = |yes| if yes { 1.0 } else { 0.0 };
        self.hand.seen += (to(self.comes) - self.hand.seen).clamp(-0.12, 0.12);
        self.hand.down += (to(self.presses) - self.hand.down).clamp(-0.25, 0.25);
        self.thing
            .led(self.comes.then_some(self.hand.at), self.presses);
    }

    pub fn seen(&mut self) -> (Look, Vec<Picture>, Hand) {
        let (look, effects) = self.thing.seen();
        (look, effects, self.hand)
    }
}

/// What the name of this way is in the list of movements.
pub fn name(c: &Arc<Character>) -> &'static str {
    match slides(c).is_some_and(|s| s.1) {
        true => "Somebody pulls it",
        false if turns(c).is_some() || answers(c, "click") || c.state("hover").is_some() => {
            "Somebody uses it"
        }
        false => "All it can do",
    }
}
