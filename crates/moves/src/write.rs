//! Fits a movement to a body and writes it as a clip.

use bonekit_play::ease;
use kurbo::{Point, Vec2};
use libm::{fabs, round};

use crate::art::{self, Piece};
use crate::body::{Body, Edge, direction};
use crate::recipe::{Bend, Keys, Movement, V, View, Way, With, named};

/// Slow at both ends, as in the clips that are built in.
const SOFT: f64 = -1.8;
/// How much room there is between a hand and the head, as a part of the height.
const ROOM: f64 = 0.03;
/// The same from the eyes and the mouth, where the arm lies before the head.
const ROOM_OF_FACE: f64 = 0.08;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Side {
    #[default]
    Usual,
    /// The one further left in the picture.
    Left,
    Right,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Size {
    Small,
    #[default]
    Normal,
    Big,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Speed {
    Calm,
    #[default]
    Normal,
    Quick,
}

/// What a person may set about a movement before any key of it was changed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Choice {
    pub arm: Side,
    pub size: Size,
    pub speed: Speed,
}

impl Size {
    pub const ALL: [Size; 3] = [Size::Small, Size::Normal, Size::Big];
    pub fn name(self) -> &'static str {
        match self {
            Size::Small => "small",
            Size::Normal => "normal",
            Size::Big => "big",
        }
    }
    fn times(self) -> f64 {
        match self {
            Size::Small => 0.65,
            Size::Normal => 1.0,
            Size::Big => 1.35,
        }
    }
}

impl Speed {
    pub const ALL: [Speed; 3] = [Speed::Calm, Speed::Normal, Speed::Quick];
    pub fn name(self) -> &'static str {
        match self {
            Speed::Calm => "calm",
            Speed::Normal => "normal",
            Speed::Quick => "quick",
        }
    }
    fn times(self) -> f64 {
        match self {
            Speed::Calm => 0.75,
            Speed::Normal => 1.0,
            Speed::Quick => 1.35,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Key {
    pub second: f64,
    pub value: [f64; 2],
    /// Towards this key.
    pub ease: f64,
}

/// A finished movement of one character.
pub struct Clip {
    pub length: f64,
    pub fade: [f64; 2],
    /// The name of a channel, and its keys.
    pub tracks: Vec<(String, Vec<Key>)>,
    /// What is drawn for it, by its name.
    pieces: Vec<(Piece, String)>,
}

impl Clip {
    /// The value of every channel at a second.
    pub fn at(&self, second: f64) -> Vec<(&str, [f64; 2])> {
        let all = self.tracks.iter();
        all.map(|(name, keys)| (&name[..], at(keys, second)))
            .collect()
    }

    /// The lines of its section, without the heading.
    pub fn lines(&self) -> String {
        let mut out = format!(
            "length = {}\nfade_in = {}\nfade_out = {}\n",
            self.length, self.fade[0], self.fade[1]
        );
        for (channel, keys) in &self.tracks {
            let name = match channel.contains('.') {
                true => format!("\"{channel}\""),
                false => channel.clone(),
            };
            let value = |v: [f64; 2]| match has_two(channel) {
                true => format!("[{}, {}]", v[0], v[1]),
                false => format!("{}", v[0]),
            };
            let still = keys.iter().all(|k| k.value == keys[0].value);
            if still {
                out += &format!("{name} = {}\n", value(keys[0].value));
                continue;
            }
            let all = keys.iter().enumerate().map(|(i, k)| match i {
                0 => format!("[{:?}, {}]", k.second, value(k.value)),
                _ => format!("[{}, {}, {}]", k.second, value(k.value), k.ease),
            });
            out += &format!("{name} = [{}]\n", all.collect::<Vec<_>>().join(", "));
        }
        out
    }
}

/// The value of a channel at a second.
fn at(keys: &[Key], second: f64) -> [f64; 2] {
    let next = keys.partition_point(|k| k.second <= second);
    match (next.checked_sub(1).map(|i| keys[i]), keys.get(next)) {
        (Some(a), Some(b)) => {
            let w = ease((second - a.second) / (b.second - a.second), b.ease);
            [0, 1].map(|i| a.value[i] + (b.value[i] - a.value[i]) * w)
        }
        (Some(a), None) => a.value,
        (None, _) => keys[0].value,
    }
}

/// Whether a channel has two numbers.
fn has_two(channel: &str) -> bool {
    let ends = [".pos", ".scale", ".foot"];
    channel == "look" || ends.iter().any(|e| channel.ends_with(e))
}

fn number(v: &V) -> f64 {
    match v {
        V::One(n) => *n,
        _ => f64::NAN,
    }
}

/// Second and easing of a key.
fn when(key: &[V]) -> (f64, f64) {
    (number(&key[0]), key.get(2).map_or(SOFT, number))
}

fn to(x: f64, step: f64) -> f64 {
    // Never "-0".
    round(x / step) / (1.0 / step) + 0.0
}

struct Writer<'b, 'c> {
    body: &'b Body<'c>,
    length: f64,
    out: Vec<(String, Vec<Key>)>,
    pieces: Vec<(Piece, String)>,
}

impl Writer<'_, '_> {
    /// The value of a channel while the character stands, if it can have this channel. The file only knows a place, a size
    /// and an opacity that are used already.
    fn stands(&self, channel: &str) -> Option<[f64; 2]> {
        let c = self.body.c;
        if let Some(known) = c.channels.iter().position(|k| k.name == channel) {
            let idle = c.clip("idle").expect("looked up when the file was read");
            return Some(c.value(idle, known, 0.0));
        }
        let (bone, what) = channel.rsplit_once('.')?;
        c.bone(bone)?;
        match what {
            "pos" => Some([0.0; 2]),
            "scale" => Some([1.0; 2]),
            "opacity" => Some([1.0, 0.0]),
            _ => None,
        }
    }

    fn bone(&self, bone: usize) -> &str {
        &self.body.c.file.head.bones[bone].name
    }

    /// Keys of a channel against the value that it has while the character stands, which it also begins and ends with.
    fn add(&mut self, name: &str, keys: impl IntoIterator<Item = (f64, [f64; 2], f64)>) {
        let Some(stands) = self.stands(name) else {
            return;
        };
        let keys = keys
            .into_iter()
            .map(|(t, v, e)| (t, [stands[0] + v[0], stands[1] + v[1]], e));
        self.put(name, keys.collect(), stands);
    }

    fn put(&mut self, channel: &str, mut keys: Vec<(f64, [f64; 2], f64)>, stands: [f64; 2]) {
        let fine = match channel {
            n if n.ends_with(".scale") => 0.001,
            n if n.contains('.') => 0.1,
            n if self.body.c.bone(n).is_some() => 0.1,
            _ => 0.01,
        };
        let stands = stands.map(|x| to(x, fine));
        keys.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut out: Vec<Key> = vec![];
        for (t, v, ease) in keys {
            let key = Key {
                second: to(t.clamp(0.0, self.length), 0.01),
                value: v.map(|x| to(x, fine)),
                ease,
            };
            if out.last().is_some_and(|k| key.second - k.second < 0.015) {
                out.pop();
            }
            out.push(key);
        }
        if out.first().is_none_or(|k| k.second > 0.0) {
            let first = Key {
                second: 0.0,
                value: stands,
                ease: SOFT,
            };
            out.insert(0, first);
        }
        // A movement gives everything back.
        let last = out[out.len() - 1];
        if last.value != stands {
            if self.length - last.second < 0.05 {
                out.pop();
            }
            out.push(Key {
                second: self.length,
                value: stands,
                ease: SOFT,
            });
        }
        self.out.push((channel.into(), out));
    }

    /// Of a recipe: numbers against what stands, each times `by`.
    fn keys(keys: &Keys, by: [f64; 2]) -> Vec<(f64, [f64; 2], f64)> {
        let one = |key: &Vec<V>| {
            let (t, e) = when(key);
            let v = match &key[1] {
                V::Many(v) => [v[0] * by[0], v[1] * by[1]],
                v => [number(v) * by[0], 0.0],
            };
            (t, v, e)
        };
        keys.iter().map(one).collect()
    }

    /// The face says what it shows, not what it changes. Only its first and last look are those of standing.
    fn face(&mut self, name: &str, keys: &Option<Keys>, out: f64) {
        let has = self.body.c.file.head.face.is_some() && !self.body.ui;
        let (Some(keys), Some(stands), true) = (keys, self.stands(name), has) else {
            return;
        };
        let side = if name == "look" {
            [out, 1.0]
        } else {
            [1.0, 1.0]
        };
        let mut keys = keys.clone();
        if let Some(face) = self.body.drawn.as_ref().filter(|_| name == "brow") {
            let tall = self.body.tall;
            for key in &mut keys {
                let value = match &key[1] {
                    V::Word(w) if w == "angry" => face.brow(20.0, tall),
                    V::Word(_) => face.brow(-14.0, tall),
                    v => face.held(number(v), tall),
                };
                key[1] = V::One(value);
            }
        }
        self.put(name, Self::keys(&keys, side), stands);
    }

    /// Shows something from one second to another, or hides it if it is seen otherwise.
    fn show(&mut self, name: &str, shown: bool, spans: &[[f64; 2]]) {
        let [on, off] = [shown, !shown].map(|s| [f64::from(u8::from(s)), 0.0]);
        let mut keys: Vec<Key> = vec![];
        let mut add = |second: f64, value| {
            let second = to(second, 0.01);
            keys.push(Key {
                second,
                value,
                ease: 1.0,
            });
        };
        add(0.0, off);
        for [from, until] in spans {
            add(from - 0.01, off);
            add(*from, on);
            add(until - 0.01, on);
            add(*until, off);
        }
        add(self.length, off);
        self.out.push((format!("{name}.show"), keys));
    }

    /// Something that is drawn for this movement. Gives its name.
    fn piece(&mut self, piece: Piece, spans: &[[f64; 2]]) -> String {
        let looks = self.body.looks.as_ref().expect("a face was found in it");
        let name = piece.called(self.body.c, looks);
        self.show(&name, true, spans);
        self.pieces.push((piece, name.clone()));
        name
    }

    /// The other mouth, the shut eyes and what flies about.
    fn looks(&mut self, way: &Way, size: f64) {
        let body = self.body;
        let Some(top) = body.top else {
            return;
        };
        let length = self.length;
        if let Some(face) = &body.drawn {
            if !face.beak && !way.mouths.is_empty() {
                let mut all: Vec<(&str, Vec<[f64; 2]>)> = vec![];
                for (name, from, until) in &way.mouths {
                    match all.iter_mut().find(|m| m.0 == name) {
                        Some(one) => one.1.push([*from, *until]),
                        None => all.push((name, vec![[*from, *until]])),
                    }
                }
                for (name, spans) in &all {
                    self.piece(Piece::mouth(name).expect("tested"), spans);
                }
                let spans = || way.mouths.iter();
                let from = spans().map(|m| m.1).fold(length, f64::min);
                let until = spans().map(|m| m.2).fold(0.0, f64::max);
                for name in &face.mouths {
                    self.show(name, false, &[[from, until]]);
                }
            }
            let mut blind: Vec<[f64; 2]> = vec![];
            let mut lids = vec![];
            for (name, from, until) in &way.shut {
                let (piece, bend) = match &name[..] {
                    "joy" => (Piece::Joy, 1.0),
                    _ => (Piece::Pinch, 0.0),
                };
                if face.shuts {
                    lids.extend([
                        (from - 0.04, 0.1),
                        (from + 0.04, 1.0),
                        (until - 0.04, 1.0),
                        (until + 0.06, 0.1),
                    ]);
                    self.bend(vec![(0.0, [bend, 0.0], SOFT)]);
                } else {
                    self.piece(piece, &[[*from, *until]]);
                    blind.push([*from, *until]);
                }
            }
            if !lids.is_empty() {
                let stands = self.stands("lid").unwrap_or_default();
                let keys = lids.into_iter().map(|(t, v)| (t, [v, 0.0], SOFT));
                self.put("lid", keys.collect(), stands);
            }
            if let Some(span) = way.brows.filter(|_| !face.frowns) {
                self.piece(Piece::Brows, &[span]);
                for name in &face.browlike {
                    self.show(name, false, &[span]);
                }
            }
            if let Some(rounds) = way.stars {
                let (from, until) = (0.14, length - 0.16);
                let ring = |far: [f64; 2]| {
                    let count = (rounds * 8.0) as usize;
                    let keys = (0..=count).map(move |i| {
                        let part = i as f64 / count as f64;
                        let way = std::f64::consts::TAU * rounds * part;
                        let t = 0.3 + (length - 0.7) * part;
                        (t, [far[0] * libm::sin(way), -far[1] * libm::cos(way)], 1.0)
                    });
                    keys.collect::<Vec<_>>()
                };
                if !face.gazes {
                    self.piece(Piece::Spiral, &[[from, until]]);
                    blind.push([from, until]);
                } else if let Some(bone) = &face.pupils {
                    let half = face.eyes[0].half;
                    self.add(&format!("{bone}.pos"), ring([0.42 * half.x, 0.38 * half.y]));
                } else if let Some(stands) = self.stands("look") {
                    self.put("look", ring([1.0, 0.9]), stands);
                }
            }
            if !blind.is_empty() {
                for name in &face.eyelike {
                    self.show(name, false, &blind);
                }
            }
            if let Some([from, until]) = way.spray {
                let name = self.piece(Piece::Spray, &[[from, until]]);
                let all = [
                    (0.0, 1.0),
                    (from - 0.02, 0.45),
                    (from + 0.12, 1.0),
                    (until, 1.3),
                    (until + 0.02, 1.0),
                ];
                let keys = all.map(|(t, v)| (t, [v, v], if t > from { 0.5 } else { SOFT }));
                self.put(&format!("{name}.scale"), keys.into(), [1.0; 2]);
                let to = art::inside(face, top);
                let all = [
                    (from - 0.03, [0.0; 2]),
                    (from - 0.02, [-to.x, -to.y]),
                    (until, [-to.x, -to.y]),
                    (until + 0.02, [0.0; 2]),
                ];
                let keys = all.map(|(t, v)| (t, v, 1.0));
                self.put(&format!("{name}.pos"), keys.into(), [0.0; 2]);
            }
        }
        if let Some(rounds) = way.stars {
            for n in 0..3 {
                let name = self.piece(Piece::Star(n), &[[0.14, length - 0.16]]);
                let count = (rounds * 12.0) as usize;
                let (a, b) = (top.around * size.min(1.15), 0.24 * top.around);
                // The nearest one passes just above the head.
                let high = -3.0 * top.star - b - top.lift;
                let (mut places, mut sizes) = (
                    vec![(0.0, [0.0; 2], SOFT)],
                    vec![(0.0, [1.0; 2], SOFT), (0.12, [0.2; 2], SOFT)],
                );
                for i in 0..=count {
                    let part = i as f64 / count as f64;
                    let way = std::f64::consts::TAU * (rounds * part + n as f64 / 3.0);
                    let t = 0.3 + (length - 0.6) * part;
                    places.push((t, [a * libm::sin(way), high + b * libm::cos(way)], 1.0));
                    let large = 1.0 + 0.2 * libm::cos(way);
                    sizes.push((t, [large; 2], 1.0));
                }
                places.push((length, [0.0; 2], SOFT));
                sizes.extend([(length - 0.15, [0.2; 2], SOFT), (length, [1.0; 2], SOFT)]);
                self.put(&format!("{name}.pos"), places, [0.0; 2]);
                self.put(&format!("{name}.scale"), sizes, [1.0; 2]);
            }
        }
    }

    fn bend(&mut self, keys: Vec<(f64, [f64; 2], f64)>) {
        let has = self.body.c.file.head.face.is_some() && !self.body.ui;
        if let Some(stands) = self.stands("lid_bend").filter(|_| has) {
            let ends = if keys.len() == 1 { keys[0].1 } else { stands };
            self.put("lid_bend", keys, ends);
        }
    }

    /// The heart of it. Each joint comes a little after the one before and swings over, so no arm is a stick.
    fn arm(&mut self, n: usize, out: f64, way: &Way, keys: &Keys, size: f64, held: Option<Point>) {
        let body = self.body;
        let arm = &body.arms[n];
        let count = arm.bones.len();
        let stands = arm.stands(out);
        let fitted = |all: &[f64]| -> Vec<f64> {
            match count {
                1 if all.len() > 1 => vec![all[0] * 0.35 + all[1] * 0.65],
                _ => (0..count).map(|i| all[i.min(all.len() - 1)]).collect(),
            }
        };
        let mut rows: Vec<(f64, Option<Vec<f64>>, f64, bool)> = vec![];
        for key in keys {
            let (t, e) = when(key);
            let (to, free) = match &key[1] {
                V::Many(all) => (Some(fitted(all)), true),
                V::By { by } => {
                    let by = fitted(by);
                    let all = stands.iter().zip(&by).map(|(a, b)| a + b * size);
                    (Some(all.collect()), false)
                }
                V::Word(w) if w == "rest" => (None, false),
                V::Word(w) => {
                    let to = if w == "chin" { body.chin } else { held };
                    let all = to.map(|to| reach(body, n, out, to).0);
                    (all, false)
                }
                V::One(_) => (None, false),
            };
            rows.push((t, to, e, free));
        }
        // Small and big: how far it swings about the middle of what it does.
        let free: Vec<usize> = (0..rows.len()).filter(|i| rows[*i].3).collect();
        for i in 0..count {
            let all = |rows: &[(f64, Option<Vec<f64>>, f64, bool)]| -> Vec<f64> {
                free.iter()
                    .map(|k| rows[*k].1.as_ref().expect("free")[i])
                    .collect()
            };
            let now = all(&rows);
            let middle = now.iter().sum::<f64>() / now.len().max(1) as f64;
            for k in &free {
                let v = &mut rows[*k].1.as_mut().expect("free")[i];
                *v = middle + (*v - middle) * size;
            }
        }
        let wanted: Vec<&Vec<f64>> = free.iter().filter_map(|k| rows[*k].1.as_ref()).collect();
        let (turned, forward) = clear(body, n, out, &wanted);
        for k in &free {
            let v = rows[*k].1.as_mut().expect("free");
            for (i, v) in v.iter_mut().enumerate() {
                *v += turned[usize::from(i > 0)];
            }
        }

        // Directions become turns against the piece before.
        let turns = |to: &Vec<f64>| -> Vec<f64> {
            let mut before = 0.0;
            let each = to.iter().zip(&stands).map(|(to, from)| {
                let own = to - from;
                let turn = -out * (own - before);
                before = own;
                turn
            });
            each.collect()
        };
        let lag = way.lag.unwrap_or(0.07);
        let over = way.over.unwrap_or(0.09);
        for i in 0..count {
            let late = i as f64 * lag;
            let mut last = 0.0;
            let mut all = vec![];
            for (k, (t, to, e, _)) in rows.iter().enumerate() {
                let v = to.as_ref().map_or(0.0, |to| turns(to)[i]);
                let gap = rows.get(k + 1).map_or(self.length, |r| r.0) - t;
                let late = match arm.holds && to.is_none() {
                    // What it holds is swung back to the outside, and only then comes in: never across the face.
                    true if i == 0 => 0.13,
                    true => -0.12,
                    false => late,
                };
                let t = (t + late).min(self.length - 0.02 * (count - i) as f64);
                if fabs(v - last) > 30.0 && gap > 0.3 && over > 0.0 && to.is_some() {
                    all.push((t, [v + (v - last) * over, 0.0], *e));
                    all.push((t + 0.15, [v, 0.0], SOFT));
                } else {
                    all.push((t, [v, 0.0], *e));
                }
                last = v;
            }
            let name = self.bone(arm.bones[i]).to_string();
            self.add(&name, all);
        }
        if forward.hypot() > 0.5 && !free.is_empty() {
            let [first, last] = [free[0], free[free.len() - 1]].map(|k| rows[k].0);
            let end = rows.iter().map(|r| r.0).find(|t| *t > last);
            let v = [forward.x, forward.y];
            let name = format!("{}.pos", self.bone(arm.bones[0]));
            let first = (first - 0.04).max(0.1);
            let end = end.unwrap_or(self.length).min(last + 0.45);
            let all = [(first, v, 0.6), (last, v, SOFT), (end, [0.0; 2], SOFT)];
            self.add(&name, all);
        }
    }
}

/// Directions that bring the hand to a place, the elbow as low as it goes, and how far the hand is from it then.
fn reach(body: &Body, n: usize, out: f64, to: Point) -> (Vec<f64>, f64) {
    let arm = &body.arms[n];
    let from = arm.joints[0];
    let long = arm.lengths();
    let stands = arm.stands(out);
    let way = to - from;
    let straight = direction(way, out);
    let count = arm.bones.len();
    if count == 1 {
        return (vec![straight], (way.hypot() - long[0]).abs());
    }
    // Not the fingertips: the middle of the hand.
    let (upper, lower) = (
        long[0],
        long[1..].iter().sum::<f64>() - 0.35 * long[count - 1],
    );
    let far = way.hypot();
    let near = far.clamp(fabs(upper - lower) + 1.0, upper + lower - 1.0);
    let degrees = |x: f64| libm::acos(x.clamp(-1.0, 1.0)).to_degrees();
    let a = degrees((upper * upper + near * near - lower * lower) / (2.0 * upper * near));
    let b = degrees((lower * lower + near * near - upper * upper) / (2.0 * lower * near));
    let both = [(straight + a, straight - b), (straight - a, straight + b)];
    let low = |s: &(f64, f64)| libm::cos(s.0.to_radians());
    let (s, e) = match low(&both[0]) > low(&both[1]) {
        true => both[0],
        false => both[1],
    };
    let short = |x: f64| x - 360.0 * round(x / 360.0);
    let s = stands[0] + short(s - stands[0]);
    let e = stands[1] + (s - stands[0]) + short(e - stands[1] - (s - stands[0]));
    let mut all = vec![s, e];
    all.resize(count, e);
    (all, fabs(far - near))
}

/// How far shoulder and elbow have to turn so that the hand is seen beside the head and not on it, and how far the
/// shoulder has to come forward.
fn clear(body: &Body, n: usize, out: f64, wanted: &[&Vec<f64>]) -> ([f64; 2], Vec2) {
    let none = ([0.0; 2], Vec2::ZERO);
    let arm = &body.arms[n];
    let (edge, room) = match (&body.face, arm.behind) {
        (Some(face), false) => (Some(face), ROOM_OF_FACE),
        _ => (body.edge.as_ref(), ROOM),
    };
    let (Some(edge), false) = (edge, wanted.is_empty()) else {
        return none;
    };
    let room = room * body.tall;
    let covers = |turned: [f64; 2], by: Vec2| -> f64 {
        let deep = wanted.iter().map(|to| {
            let to: Vec<f64> = to
                .iter()
                .enumerate()
                .map(|(i, v)| v + turned[usize::from(i > 0)])
                .collect();
            let (joints, hand) = arm.at(out, &to, by);
            // The lower arm has to be out of the face as well, but may touch the edge of the head.
            let wrist = joints[joints.len() - 2]
                + (joints[joints.len() - 1] - joints[joints.len() - 2]) * 0.3;
            let hand = hand.into_iter().map(|p| edge.depth(p) + room);
            hand.fold(edge.depth(wrist), f64::max)
        });
        deep.fold(0.0, f64::max)
    };
    if covers([0.0; 2], Vec2::ZERO) == 0.0 {
        return none;
    }
    let shifts = match arm.behind && !body.front && out > 0.0 {
        true => 5,
        false => 1,
    };
    let upper = arm.lengths()[0];
    let mut best = (f64::MAX, none);
    for shift in 0..shifts {
        let p = f64::from(shift) * 0.2 * upper;
        let by = Vec2::new(p * out, -p * 0.7);
        for s in -14..=6 {
            for e in -22..=8 {
                let turned = [f64::from(s) * 5.0, f64::from(e) * 5.0];
                let cost = fabs(turned[0]) * 1.2 + fabs(turned[1]) + f64::from(shift) * 5.0;
                if cost >= best.0 {
                    continue;
                }
                let cost = cost + covers(turned, by) / body.tall * 4000.0;
                if cost < best.0 {
                    best = (cost, (turned, by));
                }
            }
        }
    }
    best.1
}

impl Body<'_> {
    fn way<'m>(&self, movement: &'m Movement) -> Option<&'m Way> {
        let has = |with: &With| match with {
            With::Arm => self.arms.iter().any(|a| !a.is_wing),
            With::Chin => self.to_the_chin().is_some(),
            With::Wing => self.arms.iter().any(|a| a.is_wing),
            With::Paw => !self.paws.is_empty(),
            With::Head => self.head.is_some(),
            With::Eyes => self.eyes.is_some(),
            With::Face => self.drawn.is_some() && self.top.is_some(),
        };
        let seen = |view: View| self.front == (view == View::Front);
        let mut all = movement.way.iter();
        all.find(|w| w.view.is_none_or(seen) && w.with.iter().all(has))
    }

    /// The arm in front of the head whose hand comes to the chin, and the side it goes to.
    fn to_the_chin(&self) -> Option<(usize, f64)> {
        let chin = self.chin?;
        self.head?;
        let one = |n: usize| {
            let arm = &self.arms[n];
            let out = if self.front { self.side(n) } else { 1.0 };
            let (to, off) = reach(self, n, out, chin);
            // Something in the hand would hide the eyes.
            let hand = arm.at(out, &to, Vec2::ZERO).1;
            let hides = |eyes: &Edge| hand.iter().any(|p| eyes.depth(*p) > 0.0);
            if self.eyes.as_ref().is_some_and(hides) {
                return None;
            }
            (!arm.is_wing && !arm.behind && off < 0.012 * self.tall).then_some((n, out))
        };
        (0..self.arms.len()).rev().find_map(one)
    }

    /// Whether the movement can be made with this body. Otherwise why not, in a few words after its name.
    pub fn fits(&self, movement: &Movement) -> Result<(), String> {
        if self.ui && !movement.ui {
            return Err("is for somebody, not for a component".into());
        }
        if self.way(movement).is_some() {
            return Ok(());
        }
        // Whoever has an arm hears what is wrong with it.
        let has_arm = self.arms.iter().any(|a| !a.is_wing);
        let chin = movement.way.iter().all(|w| w.with.contains(&With::Chin));
        Err(match (has_arm, self.head.is_some()) {
            (_, false) if chin => "needs a head that moves by itself".into(),
            (true, true) if chin => "needs an empty hand that comes to the chin".into(),
            _ => format!("needs {}", movement.needs),
        })
    }

    /// Whether left and right are two different things for this movement.
    pub fn has_sides(&self, movement: &Movement) -> bool {
        let way = self.way(movement);
        way.is_some_and(|w| w.arm.is_some() && !w.with.contains(&With::Chin)) && self.arms.len() > 1
    }

    pub fn clip(&self, movement: &Movement, choice: Choice) -> Result<Clip, String> {
        self.fits(movement)?;
        let way = self.way(movement).expect("it fits");
        let mut w = Writer {
            body: self,
            length: movement.length,
            out: vec![],
            pieces: vec![],
        };
        let (tall, last) = (self.tall, self.arms.len().saturating_sub(1));
        let chin = way.with.contains(&With::Chin);
        let one = way.arm.as_ref().filter(|_| !self.arms.is_empty());
        let acting = match (choice.arm, self.front) {
            _ if chin => self.to_the_chin().map_or(0, |c| c.0),
            (Side::Left, _) => 0,
            // The wing that is seen whole.
            (Side::Usual, false) if way.with.contains(&With::Wing) => 0,
            _ => last,
        };
        let out = match () {
            () if one.is_none() => 1.0,
            () if chin => self.to_the_chin().map_or(1.0, |c| c.1),
            () => self.side(acting),
        };
        let size = choice.size.times();
        let root = "root".to_string();
        let trunk = self.trunk.map_or(root, |b| w.bone(b).to_string());

        // A thing of a page has its middle as root, and stands on its lower edge.
        let half = if self.ui { tall * 0.41 } else { 0.0 };
        if let Some(keys) = &way.turn {
            let keys = Writer::keys(keys, [out * size, 0.0]);
            if self.ui {
                let stand = keys.iter().map(|(t, v, e)| {
                    let turn = v[0].to_radians();
                    let by = [half * libm::sin(turn), half * (1.0 - libm::cos(turn))];
                    (*t, by, *e)
                });
                w.add("root.pos", stand.collect::<Vec<_>>());
            }
            w.add(&trunk, keys);
        }
        if let Some(keys) = &way.pos {
            let keys = Writer::keys(keys, [out * tall * size, -tall * size]);
            w.add(&format!("{trunk}.pos"), keys);
        }
        if let Some(keys) = &way.squash {
            let keys: Vec<_> = Writer::keys(keys, [1.0; 2])
                .into_iter()
                .map(|(t, v, e)| (t, v.map(|x| (x - 1.0) * size.min(1.15)), e))
                .collect();
            if self.ui && way.turn.is_none() && way.pos.is_none() {
                let stand = keys.iter().map(|(t, v, e)| (*t, [0.0, -half * v[1]], *e));
                w.add("root.pos", stand.collect::<Vec<_>>());
            }
            w.add("root.scale", keys);
        }
        if let Some(keys) = &way.shake {
            w.add("root.pos", Writer::keys(keys, [tall * size, tall * size]));
        }
        if let Some(keys) = &way.lift {
            let up = |by: f64| -> Vec<_> {
                Writer::keys(
                    &keys
                        .iter()
                        .map(|k| {
                            let mut k = k.clone();
                            k[1] = V::Many(vec![0.0, number(&k[1])]);
                            k
                        })
                        .collect(),
                    [0.0, -tall * size * by],
                )
            };
            w.add("root.pos", up(1.0));
            for leg in &self.c.legs {
                // A little more than the body, or the legs stretch.
                w.add(&format!("{}.foot", leg.name), up(1.02));
            }
        }
        if let (Some(keys), Some(head)) = (&way.head, self.head) {
            let line = &self.neck;
            let first = line.len().saturating_sub(4);
            let line = &line[first..];
            let count = line.len();
            for (i, b) in line.iter().enumerate() {
                let share = match (count, *b == head) {
                    (1, _) => 1.0,
                    (2, true) => 0.75,
                    (2, false) => 0.35,
                    (_, true) => 0.9,
                    _ => 0.8 / (count - 1) as f64,
                };
                let late = i as f64 * 0.05;
                let end = movement.length - 0.02 * (count - i) as f64;
                let keys = Writer::keys(keys, [out * share * size, 0.0]);
                let keys = keys
                    .into_iter()
                    .map(|(t, v, e)| (if t > 0.0 { (t + late).min(end) } else { t }, v, e));
                let name = w.bone(*b).to_string();
                w.add(&name, keys.collect::<Vec<_>>());
            }
        }
        if let Some(head) = self.head {
            let name = w.bone(head).to_string();
            if let Some(keys) = &way.head_pos {
                let keys = Writer::keys(keys, [out * tall * size, -tall * size]);
                w.add(&format!("{name}.pos"), keys);
            }
            if let Some(keys) = &way.head_scale {
                let keys = Writer::keys(keys, [1.0; 2]).into_iter();
                let keys = keys.map(|(t, v, e)| (t, v.map(|x| (x - 1.0) * size), e));
                w.add(&format!("{name}.scale"), keys.collect::<Vec<_>>());
            }
        }
        if let Some(keys) = &way.opacity {
            let keys = Writer::keys(keys, [1.0; 2]).into_iter();
            w.add(
                "root.opacity",
                keys.map(|(t, v, e)| (t, [v[0] - 1.0, 0.0], e))
                    .collect::<Vec<_>>(),
            );
        }

        let mut elbow = None;
        if let Some(keys) = one {
            w.arm(acting, out, way, keys, size, None);
            if chin && let Some(to) = self.chin {
                let (to, _) = reach(self, acting, out, to);
                elbow = self.arms[acting].at(out, &to, Vec2::ZERO).0.get(1).copied();
            }
        }
        for n in 0..self.arms.len() {
            let own = self.side(n);
            if let Some(keys) = &way.arms {
                w.arm(n, own, way, keys, size, None);
            } else if let Some(keys) = way.other.as_ref().filter(|_| n != acting) {
                let own = if chin && !self.front { 1.0 } else { own };
                w.arm(n, own, way, keys, size, elbow);
            }
        }
        let leg = |n: usize| &self.c.legs[self.paws[n]];
        let long = self.paws.first().map_or(0.0, |_| {
            let l = leg(0);
            (Point::new(l.ball.x, l.ball.y) - self.c.joints[l.bones[0]])
                .to_vec2()
                .hypot()
        });
        for n in 0..self.paws.len() {
            let keys = way.paws.as_ref().or(way.paw.as_ref().filter(|_| n == 0));
            if let Some(keys) = keys {
                let keys = Writer::keys(keys, [long * size.max(0.85), -long * size.max(0.85)]);
                w.add(&format!("{}.foot", leg(n).name), keys);
            }
            if let Some(keys) = way
                .paw_roll
                .as_ref()
                .filter(|_| n == 0 || way.paws.is_some())
            {
                w.add(
                    &format!("{}.roll", leg(n).name),
                    Writer::keys(keys, [1.0; 2]),
                );
            }
        }
        if let Some(keys) = way.chest.as_ref() {
            w.add("chest", Writer::keys(keys, [size, 0.0]));
        }
        for ear in &self.ears {
            if let Some(keys) = &way.ears {
                let name = w.bone(*ear).to_string();
                w.add(&name, Writer::keys(keys, [out * size, 0.0]));
            }
        }
        for (name, keys) in [
            ("look", &way.look),
            ("lid", &way.lid),
            ("brow", &way.brow),
            ("pupil", &way.pupil),
        ] {
            w.face(name, keys, out);
        }
        match &way.lid_bend {
            Some(Bend::Keys(keys)) => w.bend(Writer::keys(keys, [1.0; 2])),
            // The lids are open when it begins and ends, so nobody sees it jump.
            Some(Bend::Always(v)) => w.bend(vec![(0.0, [*v, 0.0], SOFT)]),
            None => {}
        }
        // Without an open mouth the closed one would only go away.
        let opens = self.c.file.head.face.as_ref();
        if opens.is_some_and(|f| f.mouth_open.is_some()) {
            let drawn = self.drawn.as_ref().is_some_and(|f| !f.beak) && !way.mouths.is_empty();
            let shut = Some(vec![vec![V::One(0.05), V::One(0.0)]]);
            w.face("mouth", if drawn { &shut } else { &way.mouth }, out);
        }
        w.looks(way, size);

        let speed = choice.speed.times();
        let seconds = |t: f64| to(t / speed, 0.01);
        let mut tracks = join(w.out);
        for (_, keys) in &mut tracks {
            for key in keys.iter_mut() {
                key.second = seconds(key.second);
            }
            // What changes at once still has two keys when it goes faster.
            for i in (1..keys.len()).rev() {
                if keys[i - 1].second >= keys[i].second {
                    keys[i - 1].second = to(keys[i].second - 0.01, 0.01);
                }
            }
        }
        Ok(Clip {
            length: seconds(movement.length),
            fade: movement.fade,
            tracks,
            pieces: w.pieces,
        })
    }
}

/// Two movements of the same channel, such as a hop and a squash of a drawn thing, become one.
fn join(all: Vec<(String, Vec<Key>)>) -> Vec<(String, Vec<Key>)> {
    let mut out: Vec<(String, Vec<Key>)> = vec![];
    for (channel, keys) in all {
        let Some((_, there)) = out.iter_mut().find(|t| t.0 == channel) else {
            out.push((channel, keys));
            continue;
        };
        let base = there[0].value;
        let mut times: Vec<f64> = there.iter().chain(&keys).map(|k| k.second).collect();
        times.sort_by(f64::total_cmp);
        times.dedup();
        let sum = times.into_iter().map(|t| {
            let (a, b) = (at(there, t), at(&keys, t));
            Key {
                second: t,
                value: [0, 1].map(|i| to(a[i] + b[i] - base[i], 0.1)),
                ease: SOFT,
            }
        });
        *there = sum.collect();
    }
    out
}

/// The headings of a character file that begin a section, each with where its text begins and ends.
pub fn sections(data: &str) -> Vec<(&str, std::ops::Range<usize>)> {
    let mut out: Vec<(&str, std::ops::Range<usize>)> = vec![];
    let mut at = 0;
    for line in data.split_inclusive('\n') {
        let head = line.trim_start();
        // Keys may begin a line with "[[0.0", or go on with "[0.4, 3]".
        let name = head.strip_prefix('[').filter(|_| line.starts_with('['));
        let name = name.and_then(|n| n.split_once(']')).map(|n| n.0.trim());
        let is_name = |n: &&str| {
            let mut all = n.chars();
            all.next().is_some_and(char::is_alphabetic)
                && all.all(|c| c.is_alphanumeric() || "_-.".contains(c))
        };
        if let Some(name) = name.filter(is_name) {
            if let Some(last) = out.last_mut() {
                last.1.end = at;
            }
            out.push((name, at + line.len()..data.len()));
        }
        at += line.len();
    }
    out
}

/// Both files with the movement as a new clip at the end of character.toml, and what the clip is called: the name of the
/// movement, or with a number behind it if there is one already. What it draws and the character does not have yet comes
/// into drawing.svg.
pub fn add(
    [data, drawing]: [&str; 2],
    body: &Body,
    movement: &Movement,
    choice: Choice,
) -> Result<([String; 2], String), String> {
    let clip = body.clip(movement, choice)?;
    let [data, drawing] = match body.top.filter(|_| !clip.pieces.is_empty()) {
        Some(top) => {
            let head = &body.c.file.head.bones[body.tops].name;
            art::put(
                [data, drawing],
                &clip.pieces,
                body.drawn.as_ref(),
                (head, top),
            )?
        }
        None => [data.into(), drawing.into()],
    };
    let there = sections(&data);
    // The character knows its clips also where the heading is written in another way.
    let taken = |name: &str| {
        let mut all = there.iter();
        body.c.clip(name).is_some() || all.any(|s| s.0.strip_prefix("clip.") == Some(name))
    };
    let mut name = movement.id.clone();
    let mut number = 1;
    while taken(&name) {
        number += 1;
        name = format!("{}_{number}", movement.id);
    }
    let line = if data.contains("\r\n") { "\r\n" } else { "\n" };
    let text = format!("[clip.{name}]\n{}", clip.lines()).replace('\n', line);
    let data = format!("{}{line}{line}{text}", data.trim_end());
    Ok(([data, drawing], name))
}

/// character.toml with this clip once more, as another choice makes it. Comments stay: those among its keys go before
/// them, and those behind its last key may belong to what comes next.
pub fn again(
    data: &str,
    body: &Body,
    movement: &Movement,
    clip: &str,
    choice: Choice,
) -> Result<String, String> {
    let made = body.clip(movement, choice)?;
    let mut own = sections(data).into_iter();
    let own = own.find(|s| s.0.strip_prefix("clip.") == Some(clip));
    let place = own.ok_or("is not in character.toml")?.1;
    let line = if data.contains("\r\n") { "\r\n" } else { "\n" };
    let (mut notes, mut last, mut at) = (String::new(), 0, 0);
    let mut waits = String::new();
    for one in data[place.clone()].split_inclusive('\n') {
        at += one.len();
        match one.trim_start() {
            "" => {}
            note if note.starts_with('#') => waits += one,
            _ => {
                notes += &std::mem::take(&mut waits);
                last = at;
            }
        }
    }
    let new = made.lines().replace('\n', line);
    let [before, after] = [&data[..place.start], &data[place.start + last..]];
    Ok(format!("{before}{notes}{new}{after}"))
}

/// Which movement a clip is, and what was chosen for it, as long as no key of it was changed.
pub fn chosen(data: &str, body: &Body, clip: &str) -> Option<(&'static Movement, Choice)> {
    let movement = match named(clip) {
        Some(one) => one,
        None => named(clip.rsplit_once('_')?.0)?,
    };
    let there = sections(data).into_iter();
    let mut own = there.filter(|s| s.0.strip_prefix("clip.") == Some(clip));
    let lines = |text: &str| {
        text.lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let text = lines(&data[own.next()?.1]);
    let arms: &[Side] = match body.has_sides(movement) {
        true => &[Side::Usual, Side::Left, Side::Right],
        false => &[Side::Usual],
    };
    for arm in arms {
        for size in Size::ALL {
            for speed in Speed::ALL {
                let choice = Choice {
                    arm: *arm,
                    size,
                    speed,
                };
                let made = body.clip(movement, choice).ok()?;
                if lines(&made.lines()) == text {
                    return Some((movement, choice));
                }
            }
        }
    }
    None
}
