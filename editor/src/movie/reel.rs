//! What a film shows at each of its moments, in steps that are always the same, however long a picture takes to paint.

use std::sync::Arc;

use bonekit_play::{Character, Frame, Look, Picture, Player, TICK, Take, smoothstep, stays};
use eframe::egui::{Rect, pos2};
use kurbo::Vec2;

use super::soft::WAY;
use super::touch::{Hand, Touched};
use crate::paint::Atlas;
use crate::thing::Thing;

/// Hair and cloth have swung in for at least so long before the first picture.
const SETTLE: f64 = 2.0;
/// One movement flows into the next one, and the end into the beginning.
const BLEND: f64 = 0.25;
/// How long somebody stands after a move that plays once, and how long a last pose is seen.
const PAUSE: f64 = 0.45;
const LAST: f64 = 1.0;
/// A step or a breath in a row of movements comes again until it was seen for so long.
const EACH: f64 = 1.6;
/// How long a film is that nobody has chosen the rounds of, and how long one may be.
const USUAL: f64 = 4.0;
pub const LONGEST: f64 = 600.0;
/// How long a drawing is seen that does not move.
const STILL: f64 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Clip(usize),
    /// A pointer uses it.
    Touched,
}

/// What a person has chosen.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// Empty for a drawing that does not move.
    pub parts: Vec<Part>,
    pub rounds: u32,
    pub left: bool,
    pub moving: bool,
}

pub struct Moment {
    pub look: Look,
    pub effects: Vec<Picture>,
    pub hand: Option<Hand>,
}

impl Moment {
    fn towards(&self, next: Moment, t: f64) -> Moment {
        let first = t < 0.5;
        Moment {
            look: self.look.towards(&next.look, t),
            effects: match first {
                true => self.effects.clone(),
                false => next.effects,
            },
            hand: match first {
                true => self.hand,
                false => next.hand,
            },
        }
    }
}

/// How a clip is shown.
struct Way {
    take: Take,
    /// Seconds from one time that it is seen to the next.
    round: f64,
    /// It ends in another pose than it began, and stays there.
    ends: bool,
}

fn way(c: &Character, clip: usize, plan: &Plan) -> Way {
    let find = |name| c.clip(name).unwrap_or(0);
    let one = &c.clips[clip];
    let once = one.action.as_ref();
    let base = match once {
        None => clip,
        Some(a) if a.air => find("top"),
        Some(_) if plan.moving && !c.is_mascot() => find("walk"),
        Some(_) => find("idle"),
    };
    let ends = once.is_some() && !one.looped && stays(one);
    let gait = c.gait(&one.name).filter(|_| once.is_none());
    Way {
        take: Take {
            base,
            once: once.map(|_| clip),
            left: plan.left,
            every: 0,
        },
        round: match once {
            Some(_) if ends => one.length + LAST,
            Some(_) if !one.looped => one.length + PAUSE,
            _ => gait.map_or(one.length, |g| g.0),
        },
        ends,
    }
}

enum Run {
    /// With the tick in which a move that plays once begins.
    Clip(Player, Option<(usize, u32)>, u32),
    Touched(Box<Touched>),
}

/// One movement from its beginning. Its time only goes on.
struct Stream {
    c: Arc<Character>,
    run: Run,
    /// The seconds of the last two ticks, and what was seen in them.
    at: f64,
    seen: [Moment; 2],
    /// From this second on nothing begins again.
    last: f64,
}

impl Stream {
    /// Begins `BLEND` before its first moment, or as long before it as somebody comes in.
    fn new(c: &Arc<Character>, atlas: &Atlas, part: Part, plan: &Plan) -> Stream {
        let run = match part {
            Part::Clip(clip) => {
                let way = way(c, clip, plan);
                let whole = (SETTLE / way.round).ceil() * way.round;
                let mut take = way.take;
                let mut every = (way.round / TICK).round() as u32;
                let mut first = (whole / TICK).round() as u32;
                let once = take.once.filter(|_| !c.clips[clip].looped);
                if once.is_some() {
                    // The player begins it anew at each multiple of its round.
                    first = (SETTLE / TICK / f64::from(every)).ceil() as u32 * every;
                    take.once = None;
                } else {
                    every = 0;
                }
                (
                    Run::Clip(Player::new(c, take), once.map(|o| (o, every)), first),
                    first,
                )
            }
            Part::Touched => {
                let thing = Thing::of(Arc::clone(c), atlas.clone());
                let first = (SETTLE / TICK) as u32;
                (Run::Touched(Box::new(Touched::new(thing))), first)
            }
        };
        let (run, first) = run;
        let mut stream = Stream {
            c: Arc::clone(c),
            run,
            at: -f64::from(first) * TICK,
            last: f64::INFINITY,
            seen: std::array::from_fn(|_| Moment {
                look: still(c),
                effects: vec![],
                hand: None,
            }),
        };
        while stream.at < -BLEND.max(WAY) - TICK / 2.0 {
            stream.tick();
        }
        stream
    }

    fn tick(&mut self) {
        self.seen.swap(0, 1);
        let begins = self.at > -TICK / 2.0;
        self.seen[1] = match &mut self.run {
            Run::Clip(player, once, first) => {
                if let Some((clip, every)) = *once
                    && player.ticks == *first
                {
                    player.take.once = Some(clip);
                    player.take.every = every;
                }
                if self.at > self.last {
                    player.take.every = 0;
                }
                let pose = player.tick(&self.c);
                let playing = player.playing(&self.c);
                let mut look = still(&self.c);
                look.pose = pose;
                if player.take.left {
                    look.stretch.x = -look.stretch.x;
                }
                Moment {
                    look,
                    effects: playing.map_or(vec![], |(clip, t)| self.c.effects(clip, t)),
                    hand: None,
                }
            }
            Run::Touched(touched) => {
                match begins {
                    true => touched.tick(),
                    false => touched.wait(),
                }
                let (look, effects, hand) = touched.seen();
                Moment {
                    look,
                    effects,
                    hand: Some(hand),
                }
            }
        };
        self.at += TICK;
    }

    fn at(&mut self, second: f64) -> Moment {
        // A hair before a tick is that tick, or rounding would paint some of them twice.
        while self.at < second - 1e-6 {
            self.tick();
        }
        let [before, last] = &self.seen;
        let t = (1.0 - (self.at - second) / TICK).clamp(0.0, 1.0);
        let whole = Moment {
            look: last.look.clone(),
            effects: last.effects.clone(),
            hand: last.hand,
        };
        if t > 1.0 - 1e-3 {
            return whole;
        }
        Moment {
            look: before.look.towards(&last.look, t),
            ..whole
        }
    }
}

/// How something stands that no actor moves: as large as the game shows it, with its shadow.
fn still(c: &Character) -> Look {
    let size = c.file.head.size;
    Look {
        pose: c.rest(),
        at: Vec2::ZERO,
        stretch: Vec2::new(size, size),
        shadow: [0.0, 1.0, 1.0],
    }
}

/// Seconds of one part, once.
fn length(c: &Arc<Character>, atlas: &Atlas, part: Part, plan: &Plan) -> f64 {
    match part {
        Part::Clip(clip) => way(c, clip, plan).round,
        Part::Touched => Touched::new(Thing::of(Arc::clone(c), atlas.clone())).length(),
    }
}

/// The seconds of one round: all that was chosen, one after the other.
pub fn round(c: &Arc<Character>, atlas: &Atlas, plan: &Plan) -> f64 {
    lengths(c, atlas, plan).iter().sum()
}

fn lengths(c: &Arc<Character>, atlas: &Atlas, plan: &Plan) -> Vec<f64> {
    let alone = plan.parts.len() == 1;
    let of = |part: &Part| {
        let once = length(c, atlas, *part, plan);
        let again = match part {
            Part::Clip(i) => c.clips[*i].action.is_none() || c.clips[*i].looped,
            Part::Touched => false,
        };
        let times = if again && !alone {
            (EACH / once).ceil()
        } else {
            1.0
        };
        once * times
    };
    plan.parts.iter().map(of).collect()
}

/// How many rounds make a film that is neither over at once nor boring.
pub fn usual_rounds(round: f64, parts: usize) -> u32 {
    match parts {
        0 | 1 => ((USUAL / round).ceil() as u32).max(1),
        _ => 1,
    }
}

/// `more` are the seconds in which somebody comes in and leaves.
pub fn most_rounds(round: f64, more: f64) -> u32 {
    (((LONGEST - more) / round) as u32).max(1)
}

pub struct Reel {
    c: Arc<Character>,
    atlas: Atlas,
    plan: Plan,
    /// Every movement in its turn, with the second in which it begins, and the end of the last one.
    turns: Vec<(Part, f64)>,
    end: f64,
    /// It ends in another pose than it begins, which is seen to the last picture.
    ends: bool,
    /// It begins in a pose that nothing leads to.
    lies: bool,
    now: usize,
    stream: Stream,
    /// The one before, which fades out.
    before: Option<Stream>,
    /// The beginning again, for the end.
    again: Option<Stream>,
    /// The pictures between those in which somebody comes in and leaves.
    pub count: usize,
    /// So many there are of each of the two.
    way: usize,
    next: usize,
}

impl Reel {
    /// `more` pictures come before the first moment and as many after the last one.
    pub fn new(c: &Arc<Character>, atlas: &Atlas, plan: &Plan, rate: u32, more: usize) -> Reel {
        let lengths = lengths(c, atlas, plan);
        let mut turns = vec![];
        let mut end = 0.0;
        // A movement alone goes on without a seam.
        if let [part] = plan.parts[..] {
            turns.push((part, 0.0));
            end = lengths[0] * f64::from(plan.rounds);
        } else {
            for _ in 0..plan.rounds {
                for (part, long) in plan.parts.iter().zip(&lengths) {
                    turns.push((*part, end));
                    end += long;
                }
            }
        }
        let last = turns.last().map(|t| t.0);
        let lies = matches!(turns[0].0, Part::Clip(i) if c.clips[i].name == "get_up");
        Reel {
            stream: Stream::new(c, atlas, turns[0].0, plan),
            ends: matches!(last, Some(Part::Clip(i)) if way(c, i, plan).ends),
            lies,
            before: None,
            again: None,
            c: Arc::clone(c),
            atlas: atlas.clone(),
            plan: plan.clone(),
            count: ((end * f64::from(rate)).round() as usize).max(1),
            turns,
            end,
            now: 0,
            way: more,
            next: 0,
        }
    }

    fn open(&self, part: Part) -> Stream {
        Stream::new(&self.c, &self.atlas, part, &self.plan)
    }

    /// The next picture. After the last one there is none.
    pub fn next(&mut self) -> Option<Moment> {
        if self.next == self.count + 2 * self.way {
            return None;
        }
        let mut second = self.end * (self.next as f64 - self.way as f64) / self.count as f64;
        // Getting up begins with lying there, which is first seen a tick after the beginning. Nobody stands before it.
        if self.lies && self.way > 0 {
            second = second.max(TICK);
        }
        self.next += 1;
        while let Some((part, from)) = self.turns.get(self.now + 1)
            && *from <= second + 1e-9
        {
            let new = self.open(*part);
            self.before = Some(std::mem::replace(&mut self.stream, new));
            self.now += 1;
        }
        let from = self.turns[self.now].1;
        if self.way > 0 && self.now + 1 == self.turns.len() {
            // Whoever leaves does not strike once more.
            self.stream.last = self.end - from - PAUSE / 2.0;
        }
        let mut moment = self.stream.at(second - from);
        if let Some(before) = &mut self.before {
            let since = second - from;
            if since < BLEND {
                let old = before.at(second - self.turns[self.now - 1].1);
                moment = old.towards(moment, smoothstep(0.0, 1.0, since / BLEND));
            } else {
                self.before = None;
            }
        }
        let left = self.end - second;
        // Who has left needs no way back to the beginning.
        if left < BLEND && !self.ends && self.way == 0 {
            if self.again.is_none() {
                self.again = Some(self.open(self.turns[0].0));
            }
            let again = self.again.as_mut().expect("opened above");
            let t = smoothstep(0.0, 1.0, 1.0 - left / BLEND);
            moment = moment.towards(again.at(-left), t);
        }
        Some(moment)
    }
}

/// What is drawn at this moment, in units of the drawing.
pub fn frame(c: &Character, moment: &Moment) -> Frame {
    let look = &moment.look;
    let pieces = look.pieces(c, &moment.effects);
    let mut frame = c.draw(&look.pose, &pieces);
    let by = [look.stretch.x, look.stretch.y].map(|n| (n / c.file.head.size) as f32);
    for v in &mut frame.vertices {
        v.at = [v.at[0] * by[0], v.at[1] * by[1]];
    }
    frame
}

/// The box around all that is ever seen in one round. `button` hides what lies below its upper edge.
pub fn reach(c: &Arc<Character>, atlas: &Atlas, plan: &Plan, button: Option<Rect>) -> Rect {
    let once = Plan {
        rounds: 1,
        ..plan.clone()
    };
    // Every picture of a film with 30 a second is one of these too.
    let mut reel = Reel::new(c, atlas, &once, 60, 0);
    let mut all = button.unwrap_or(Rect::NOTHING);
    while let Some(moment) = reel.next() {
        all = all.union(around(&frame(c, &moment), button));
    }
    all
}

pub fn around(frame: &Frame, button: Option<Rect>) -> Rect {
    let mut all = Rect::NOTHING;
    for i in &frame.indices {
        let [x, y] = frame.vertices[*i as usize].at;
        if button.is_none_or(|b| y < b.top()) {
            all.extend_with(pos2(x, y));
        }
    }
    all
}

/// Seconds of a drawing that does not move.
pub const fn still_seconds() -> f64 {
    STILL
}
