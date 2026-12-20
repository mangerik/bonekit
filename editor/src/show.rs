//! The agent at work, shown where its work lands: small pointers that go to what it has just changed or looked at, parts
//! that are drawn before one's eyes, and a pose that moves to its new place. The files are what they are at once, only the
//! picture catches up. How a pointer looks is in pointer.rs.
//!
//! Everything here is a function of one clock: where a pointer is follows from a list of ways with their seconds, never
//! from where it was in the picture before. So it is the same at any number of pictures per second.

use std::collections::{HashMap, HashSet};

use bonekit_play::{Batch, Character, Frame, Layer, Local, Pose, Shape as Mesh};
use eframe::egui::{Color32, Pos2, Rect, Vec2, pos2, vec2};
use kurbo::Affine;

use crate::agent::Changes;
use crate::app::Shown;
use crate::earth::Ruler;
use crate::look;
use crate::paint::Wipe;
use crate::pointer::Pointer;
use crate::stage::{self, Place};

/// All of one write is in the picture after so many seconds, however much it is.
const SPAN: f64 = 2.8;
/// A pointer begins so long after the one before it.
const LATER: f64 = 0.12;
/// The colour flows into a part.
const FILL: f64 = 0.5;
/// A pose moves to its new place.
const MOVE: f64 = 0.8;
/// Pointers on the stage at once, and all of them.
const ON_STAGE: usize = 4;
const HANDFUL: usize = 6;
/// Two of them on the stage begin at least so many points apart.
const APART: f32 = 55.0;
/// What was said stays so long that one can read it.
const READ: f64 = 1.1;
/// The edge of the colour while it flows, in points.
const SOFT: f32 = 4.0;
/// The way of a pointer is rounded over so many seconds, and that of its tag a little more.
const ROUND: f64 = 0.12;
const ROUND_TAG: f64 = 0.135;
/// What has gone is wiped away while the first lines are drawn already.
const AWAY: f64 = 1.3;

/// What is drawn by itself.
#[derive(Clone, PartialEq, Debug)]
enum Key {
    Shadow,
    Part(String),
    Face,
    /// Such as a slash.
    Effect,
}

/// A stretch of a frame that belongs to one key.
struct Section {
    key: Key,
    /// The outline behind a part, in the colour of the ink.
    line: bool,
    /// Seen only through an eye.
    inside: bool,
    /// Where its points and the corners of its triangles are in the frame, and how many.
    points: [usize; 2],
    corners: [usize; 2],
    mesh: Mesh,
    /// Where both begin in that mesh.
    first: [usize; 2],
}

/// The parts that share one skin: name, role, points, and corners of triangles.
type Names = Vec<Vec<(String, String, [usize; 2], [usize; 2])>>;

/// Neighbours in the stack share one mesh. The finished file says which points are whose.
fn names(file: &[u8]) -> Option<Names> {
    let long = u32::from_le_bytes(file.get(12..16)?.try_into().ok()?) as usize;
    let head: serde_json::Value = serde_json::from_slice(file.get(16..16 + long)?).ok()?;
    let pair = |v: &serde_json::Value| Some([v[0].as_u64()? as usize, v[1].as_u64()? as usize]);
    let part = |p: &serde_json::Value| {
        let text = |name: &str| p[name].as_str().map(String::from);
        let corners = pair(&p["triangles"])?.map(|n| n * 3);
        Some((text("name")?, text("role")?, pair(&p["points"])?, corners))
    };
    let skins = head["skins"].as_array()?.iter();
    skins
        .map(|s| s["parts"].as_array()?.iter().map(part).collect())
        .collect()
}

fn sections(
    c: &Character,
    names: &Names,
    pose: &Pose,
    playing: Option<(usize, f64)>,
) -> Vec<Section> {
    let effects = playing.map_or(vec![], |(clip, second)| c.effects(clip, second));
    let pieces = c.pieces(pose, (Affine::IDENTITY, 1.0), &effects);
    let late = pieces.len() - effects.len();
    let mut out = vec![];
    let (mut point, mut corner) = (0, 0);
    for (n, piece) in pieces.iter().enumerate() {
        let mesh = c.mesh(piece.shape);
        let [points, corners] = [mesh.points.len(), mesh.triangles.len()];
        let mut add = |key, line, p: [usize; 2], t: [usize; 2]| {
            out.push(Section {
                key,
                line,
                inside: matches!(piece.layer, Layer::Inside(_)),
                points: [point + p[0], p[1]],
                corners: [corner + t[0], t[1]],
                mesh: piece.shape,
                first: [p[0], t[0]],
            });
        };
        match piece.shape {
            Mesh::Shadow => add(Key::Shadow, false, [0, points], [0, corners]),
            Mesh::Skin(i) => {
                for (name, role, p, t) in names.get(i).into_iter().flatten() {
                    add(Key::Part(name.clone()), role != "fill", *p, *t);
                }
            }
            Mesh::Picture(_) if n >= late => add(Key::Effect, false, [0, points], [0, corners]),
            Mesh::Picture(_) => add(Key::Face, false, [0, points], [0, corners]),
        }
        point += points;
        corner += corners;
    }
    out
}

/// The closed lines around the first colour of a section, counted from its first point. Every side whose triangle fades
/// out beyond it belongs to the edge.
fn rings(c: &Character, s: &Section) -> Vec<Vec<usize>> {
    let mesh = c.mesh(s.mesh);
    let all = &mesh.triangles[s.first[1]..s.first[1] + s.corners[1]];
    let mut out: Vec<Vec<usize>> = vec![];
    let mut last = None;
    for t in all.as_chunks::<3>().0 {
        match t.map(|i| mesh.solid[i as usize] > 0) {
            // The colour of the next layer begins.
            [true, true, true] if last.is_some() => break,
            [true, true, false] => {
                let [a, b] = [t[0], t[1]].map(|i| i as usize - s.first[0]);
                if last != Some(a) {
                    out.push(vec![]);
                }
                out.last_mut().expect("just added").push(a);
                last = Some(b);
            }
            _ => {}
        }
    }
    out.retain(|r| r.len() > 4);
    out
}

/// A closed line of a part.
struct Ring {
    /// Which section it is a line of, among those of the same key.
    nth: usize,
    points: Vec<usize>,
    /// In units of the drawing.
    width: f32,
    color: Color32,
}

/// Something that is drawn: its outline in the seconds of `line`, its colours in those of `fill`.
struct Drawn {
    keys: Vec<Key>,
    /// The longest one first. The pointer goes along it.
    rings: Vec<Ring>,
    line: [f64; 2],
    fill: [f64; 2],
}

/// Rows of the two lists at the left.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Row {
    Clip(String),
    Bone(String),
}

/// A key of the timeline that the agent has set.
struct Set {
    layer: String,
    second: f64,
    /// There was one at this second before.
    known: bool,
    when: f64,
}

/// What the agent has set in one layer of the timeline.
struct Lane {
    layer: String,
    keys: Vec<Set>,
    /// The end of the clip, for a layer that swings by itself and has no keys.
    wave: Option<f64>,
}

/// One write of the agent on its way into the picture.
struct Scene {
    before: Shown,
    /// The pose in which that stood last.
    still: Option<Pose>,
    old: Names,
    new: Names,
    changes: Changes,
    /// The bones are the same, so what is not drawn yet can be seen as it was.
    same: bool,
    start: f64,
    /// None until everything has its place in the window.
    end: Option<f64>,
    drawn: Vec<Drawn>,
    /// How the pose was different, and when a pointer begins to move it.
    drift: Option<Drift>,
    moves: f64,
    /// When a pointer is at these rows.
    rows: HashMap<Row, f64>,
    keys: Vec<Set>,
    /// Layers that swing by themselves, and when a pointer goes along them.
    waves: Vec<(String, [f64; 2])>,
}

/// Somewhere in the window, also while that moves.
#[derive(Clone, Debug)]
enum Spot {
    /// Beside the character.
    Home,
    /// The edge of the chat.
    Door,
    At(Pos2),
    Row(Row),
    Key(String, f64),
    Bone(usize),
    /// Where the outline of this one begins.
    Ring(usize),
}

#[derive(Clone, Debug)]
enum Way {
    Rest,
    /// How far it swings out to the side.
    Glide(Spot, f32),
    /// Along the outline of one that is drawn.
    Trace(usize),
    /// Down a list, without stopping.
    Pass(Vec<Spot>),
    /// With a short stop at each.
    Visit(Vec<Spot>),
}

struct Leg {
    start: f64,
    end: f64,
    way: Way,
    /// What the tag says. None for what the agent does right now.
    words: Option<String>,
}

/// One pointer. The first one is the agent itself, the others are its several pieces of work.
struct Hand {
    legs: Vec<Leg>,
    leaves: f64,
    /// Its tag hangs to the left, where no other one is.
    left: bool,
    /// And above, where there is no room below.
    up: bool,
    /// What the tag says, since when, and what it said before.
    said: (String, f64, String),
}

impl Hand {
    fn new(now: f64, at: Spot) -> Hand {
        Hand {
            legs: vec![Leg {
                start: now,
                end: now,
                way: Way::Glide(at, 0.0),
                words: Some(String::new()),
            }],
            leaves: f64::INFINITY,
            left: false,
            up: false,
            said: (String::new(), f64::NEG_INFINITY, String::new()),
        }
    }

    /// The next way begins when the one before it ends. A rest without an end ends now.
    fn then(&mut self, now: f64, long: f64, way: Way, words: Option<String>) -> f64 {
        let start = match self.legs.last_mut() {
            Some(last) if last.end == f64::INFINITY => {
                last.end = last.start.max(now);
                last.end
            }
            Some(last) => last.end.max(now),
            None => now,
        };
        let end = start + long;
        self.legs.push(Leg {
            start,
            end,
            way,
            words,
        });
        end
    }

    fn rest(&mut self, now: f64) {
        self.then(now, f64::INFINITY, Way::Rest, None);
    }
}

/// Where things are in the window in this picture.
pub struct Places {
    pub sky: Rect,
    pub window: Rect,
    home: Pos2,
    pub rows: HashMap<Row, Pos2>,
    /// Layers of the timeline, with the middle of their row.
    pub layers: HashMap<String, f32>,
    pub ruler: Option<Ruler>,
    bones: Vec<Pos2>,
    /// Of everything that is drawn, ring by ring, in points of the window.
    rings: Vec<Vec<Vec<Pos2>>>,
}

impl Default for Places {
    fn default() -> Self {
        Places {
            sky: Rect::NOTHING,
            window: Rect::EVERYTHING,
            home: Pos2::ZERO,
            rows: HashMap::new(),
            layers: HashMap::new(),
            ruler: None,
            bones: vec![],
            rings: vec![],
        }
    }
}

/// What is painted at once: a stretch of the new character or of the old one.
pub struct Stretch {
    pub frame: Frame,
    pub old: bool,
    pub wipe: Option<Wipe>,
}

/// A line on its way around a part.
pub struct Pen {
    pub points: Vec<Pos2>,
    pub width: f32,
    pub color: Color32,
}

/// How much of a layer of the timeline is there already.
pub enum Coming {
    /// Seconds with how far the key is there, and how long ago it was set.
    Keys(Vec<(f64, f32, f32)>),
    Wave(f32),
}

#[derive(Default)]
pub struct Show {
    clock: f64,
    /// Faster than the world while the next write waits.
    haste: f64,
    hurry: bool,
    hands: Vec<Hand>,
    scene: Option<Scene>,
    pub places: Places,
    /// The pose that stands in the window.
    painted: Option<Pose>,
    /// The name of the agent, and what it does right now.
    name: String,
    live: String,
    works: bool,
    /// Rows that have their mark.
    marked: HashSet<Row>,
    /// Every pointer has a colour of its own.
    pub tints: bool,
}

/// From 0 to 1 with a soft start and a soft arrival.
fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// The same with less of a rush in the middle, for a line that is drawn.
fn even(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    0.5 * t * t * (3.0 - 2.0 * t) + 0.5 * t
}

/// When `ease` has come so far.
fn when(part: f64) -> f64 {
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..24 {
        let middle = (low + high) / 2.0;
        if ease(middle) < part {
            low = middle;
        } else {
            high = middle;
        }
    }
    (low + high) / 2.0
}

/// How long a pointer takes for a way: longer for a longer one, but not as much longer as that is.
fn pace(far: f32) -> f64 {
    (0.42 + f64::from(far) / 1700.0).min(0.95)
}

fn length(line: &[Pos2]) -> f32 {
    line.array_windows().map(|[a, b]| a.distance(*b)).sum()
}

/// The first part of a line.
fn cut(line: &[Pos2], part: f32) -> Vec<Pos2> {
    let mut left = length(line) * part.clamp(0.0, 1.0);
    let mut out: Vec<Pos2> = line.first().copied().into_iter().collect();
    for [a, b] in line.array_windows() {
        let long = a.distance(*b);
        if long >= left {
            out.push(a.lerp(*b, if long > 0.0 { left / long } else { 0.0 }));
            break;
        }
        left -= long;
        out.push(*b);
    }
    out
}

/// "arm_near" as one says it.
fn spoken(name: &str) -> String {
    match name.rsplit_once('_') {
        Some((what, side @ ("near" | "far"))) => format!("{side} {}", what.replace('_', " ")),
        _ => name.replace('_', " "),
    }
}

fn some(n: usize, one: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{n} {one}s"),
    }
}

impl Show {
    /// Whether there is anything to show. Otherwise nothing of this costs anything.
    pub fn awake(&self) -> bool {
        self.works || self.scene.is_some() || !self.hands.is_empty()
    }

    /// Whether a write is on its way into the picture. The next one waits for it.
    pub fn busy(&self) -> bool {
        self.scene.is_some()
    }

    /// What was shown before this write.
    pub fn before(&self) -> Option<&Shown> {
        self.scene.as_ref().map(|s| &s.before)
    }

    /// Another write waits, so this one goes faster.
    pub fn hurry(&mut self) {
        self.hurry = true;
    }

    /// The person has taken something in hand: what is true stands there at once. The agent shows itself again with the
    /// next thing it does.
    pub fn stop(&mut self) {
        self.scene = None;
        self.hands.clear();
        self.marked.clear();
    }

    /// What the agent does now, in a few words. None if none is at work and nothing that it did is still to come.
    pub fn follow(&mut self, agent: Option<(String, String)>) {
        let begins = agent.is_some() && !self.works;
        self.works = agent.is_some();
        let now = self.clock;
        if let Some((name, words)) = agent {
            (self.name, self.live) = (name, words);
            if begins {
                self.enter();
            }
        } else if self.scene.is_none() {
            for hand in &mut self.hands {
                if hand.leaves == f64::INFINITY {
                    let end = hand.then(now, 0.7, Way::Glide(Spot::Door, -20.0), None);
                    hand.leaves = end - 0.2;
                }
            }
        }
    }

    /// The agent comes out of its chat, at the right.
    fn enter(&mut self) {
        if self.hands.is_empty() {
            let now = self.clock;
            let mut hand = Hand::new(now, Spot::Door);
            hand.then(now, 0.8, Way::Glide(Spot::Home, 24.0), None);
            hand.rest(now);
            self.hands.push(hand);
        }
    }

    pub fn pass(&mut self, dt: f64) {
        let wanted = if self.hurry { 0.9 } else { 0.0 };
        self.haste += (wanted - self.haste) * (1.0 - (-dt / 0.2).exp());
        // A slow picture makes the show longer and never lets it jump.
        self.clock += dt.min(0.05) * (1.0 + self.haste);
        let now = self.clock;
        self.hands.retain(|h| h.leaves + 0.25 > now);
        let over = |s: &Scene| s.end.is_some_and(|end| now > end);
        if self.scene.as_ref().is_some_and(over) {
            // What points at something of the scene stays where that was.
            let places = &self.places;
            for leg in self.hands.iter_mut().flat_map(|h| &mut h.legs) {
                match &mut leg.way {
                    Way::Glide(spot @ Spot::Ring(_), _) => *spot = Spot::At(places.find(spot)),
                    Way::Trace(i) => {
                        let spot = Spot::At(places.find(&Spot::Ring(*i)));
                        leg.way = Way::Glide(spot, 0.0);
                    }
                    _ => {}
                }
            }
            self.scene = None;
            self.hurry = false;
        }
    }

    /// The agent has looked at a clip: the pointer goes to its row.
    pub fn looked(&mut self, clip: &str) {
        let now = self.clock;
        let row = Row::Clip(clip.into());
        let there = self.places.rows.contains_key(&row);
        let Some(hand) = self.hands.first_mut() else {
            return;
        };
        // Of many looks in a row only some can be followed.
        let late = hand.legs.last().is_some_and(|l| l.start > now + 2.5);
        if late || hand.leaves < f64::INFINITY {
            return;
        }
        let words = Some(format!("looks at {clip}"));
        if there {
            let row = Spot::Row(row);
            let long = pace(self.places.find(&row).distance(self.places.home));
            hand.then(now, long, Way::Glide(row, 34.0), words.clone());
            hand.then(now, READ, Way::Rest, words);
            hand.then(now, long, Way::Glide(Spot::Home, 34.0), None);
        } else {
            hand.then(now, READ, Way::Rest, words);
        }
        hand.rest(now);
    }

    /// A new character stands in the files. `before` is what was shown.
    pub fn arrive(&mut self, before: Shown, now: &Shown) {
        let [old, new] = [&before.finished, &now.finished];
        let texts = [old, new].map(|f| f.texts.each_ref().map(|t| &t[..]));
        let changes = Changes::between(texts[0], texts[1]);
        let (Some(a), Some(b)) = (names(&old.bytes), names(&new.bytes)) else {
            return;
        };
        if changes.is_empty() {
            return;
        }
        let (c, d) = (&old.character, &new.character);
        let bones = |c: &Character| -> Vec<String> {
            c.file.head.bones.iter().map(|b| b.name.clone()).collect()
        };
        let tall = f64::from(-d.bounds[0][1]).max(1.0);
        let mut joints = c.joints.iter().zip(&d.joints);
        let near = joints.all(|(a, b)| (*a - *b).hypot() < 0.1 * tall);
        self.hurry = false;
        self.enter();
        self.places.rings.clear();
        self.scene = Some(Scene {
            same: bones(c) == bones(d) && near,
            before,
            still: self.painted.take(),
            old: a,
            new: b,
            changes,
            start: self.clock,
            end: None,
            drawn: vec![],
            drift: None,
            moves: f64::INFINITY,
            rows: HashMap::new(),
            keys: vec![],
            waves: vec![],
        });
    }

    /// Another size of the character is another scale of the stage, which changes slowly. `of` places a character.
    pub fn place(&self, new: Place, of: impl FnOnce(&Character) -> Place) -> Place {
        let Some(scene) = &self.scene else { return new };
        let k = scene.turned(self.clock);
        if k >= 1.0 {
            return new;
        }
        let old = of(&scene.before.finished.character);
        let high = old.scale.y * (new.scale.y / old.scale.y).powf(k);
        Place {
            scale: vec2(new.scale.x.signum() * high, high),
            foot: old.foot + (new.foot - old.foot) * k,
            origin: new.origin,
        }
    }

    /// The pose as it is shown: it moves from where it was to where it is.
    pub fn bend(&mut self, mut pose: Pose) -> Pose {
        if let Some(scene) = self.scene.as_mut().filter(|s| s.same) {
            if scene.drift.is_none() {
                let still = scene.still.as_ref();
                scene.drift = still.map(|old| Drift::between(old, &pose));
            }
            if let Some(drift) = &scene.drift {
                let k = ease((self.clock - scene.moves) / MOVE);
                drift.add(&mut pose, 1.0 - k);
            }
        }
        self.painted = Some(pose.clone());
        pose
    }

    /// What is painted of the character, from back to front, while parts of it are drawn, and the lines on their way.
    /// None if all of it is there.
    pub fn paint(
        &mut self,
        shown: &Shown,
        pose: &Pose,
        playing: Option<(usize, f64)>,
        place: Place,
    ) -> Option<(Vec<Stretch>, Vec<Pen>)> {
        let c = &shown.finished.character;
        let at = |p: [f32; 2]| place.posed(kurbo::Vec2::new(p[0].into(), p[1].into()));
        let moves = c.moves(pose);
        let bones = 0..c.parents.len();
        let middle = bones.map(|i| place.posed(stage::carried(c, &moves, i)));
        self.places.bones = middle.collect();
        self.places.home = beside(c, place);
        let now = self.clock;
        let scene = self.scene.as_mut()?;
        let old = &scene.before.finished.character;
        let was = beside(old, place);
        self.places.home = was + (self.places.home - was) * scene.turned(now);

        let frame = c.frame(pose, playing);
        let parts = sections(c, &scene.new, pose, playing);
        // What is not drawn yet stands there as it was: it moves along, or keeps still if its bones have gone.
        let stood = match (scene.same, &scene.still) {
            (true, _) => {
                let clip = playing.and_then(|(i, _)| old.clip(&c.clips[i].name));
                let clip = clip.or(old.clip("idle")).unwrap_or(0);
                let shown = old.pose(clip, playing.map_or(0.0, |p| p.1)).shown;
                Pose {
                    shown,
                    ..pose.clone()
                }
            }
            (false, Some(still)) => still.clone(),
            (false, None) => old.rest(),
        };
        let last = old.frame(&stood, None);
        let gone = sections(old, &scene.old, &stood, None);
        if scene.end.is_none() && scene.drawn.is_empty() {
            scene.drawn = scene.to_draw(c, &parts);
        }

        // Every line where it is now. It lies within the edge of its part, where the ink will be.
        let side = place.scale.x.signum();
        let line = |d: &Drawn, ring: &Ring| {
            let mut own = parts.iter().filter(|s| d.keys.contains(&s.key));
            let Some(s) = own.nth(ring.nth) else {
                return vec![];
            };
            let all: Vec<Pos2> = ring
                .points
                .iter()
                .map(|i| at(frame.vertices[s.points[0] + i].at))
                .collect();
            let n = all.len();
            let inner = |i: usize| {
                let way = all[(i + 1) % n] - all[(i + n - 1) % n];
                let out = vec2(way.y, -way.x).normalized() * side;
                all[i] - out * ring.width * place.scale.y / 2.0
            };
            (0..=n).map(|i| inner(i % n)).collect::<Vec<_>>()
        };
        let lines = scene.drawn.iter();
        let lines = lines.map(|d| d.rings.iter().map(|r| line(d, r)).collect());
        self.places.rings = lines.collect();

        let mut out = Stretches::default();
        let fresh = |s: &Section| scene.drawn.iter().position(|d| d.keys.contains(&s.key));
        let twin = |a: &Section, b: &Section| a.key == b.key && a.line == b.line;
        // What has no successor goes first, from its middle outwards.
        for s in &gone {
            if scene.same && parts.iter().any(|p| twin(p, s)) {
                continue;
            }
            let all = || points(&last, s).map(at);
            let box_ = Rect::from_points(&match scene.same {
                true => all().collect::<Vec<_>>(),
                false => last.vertices.iter().map(|v| at(v.at)).collect(),
            });
            let far = box_.size().length() / 2.0 + SOFT;
            let k = ease((now - scene.start) / AWAY) as f32;
            if k < 1.0 {
                out.add(
                    true,
                    s,
                    &last,
                    Some(Wipe::outside(box_.center(), far * k, SOFT)),
                );
            }
        }
        let mut seen: Vec<&Section> = vec![];
        for s in &parts {
            let Some(i) = fresh(s) else {
                out.add(false, s, &frame, None);
                continue;
            };
            let d = &scene.drawn[i];
            let k = match scene.end {
                Some(_) => ease((now - d.fill[0]) / (d.fill[1] - d.fill[0])) as f32,
                None => 0.0,
            };
            if k >= 1.0 {
                out.add(false, s, &frame, None);
                continue;
            }
            let own = parts.iter().filter(|p| d.keys.contains(&p.key));
            let all = own.flat_map(|p| points(&frame, p)).map(at);
            // The colour flows from where the line was closed.
            let from = self.places.rings[i]
                .first()
                .and_then(|r| r.first())
                .copied();
            let from = from
                .unwrap_or_else(|| Rect::from_points(&all.clone().collect::<Vec<_>>()).center());
            let far = all.map(|p| p.distance(from)).fold(0.0, f32::max) + SOFT;
            if scene.same && !seen.iter().any(|p| twin(p, s)) {
                for old in gone.iter().filter(|p| twin(p, s)) {
                    let wipe = (k > 0.0).then(|| Wipe::outside(from, far * k - SOFT, SOFT));
                    out.add(true, old, &last, wipe);
                }
            }
            seen.push(s);
            if k > 0.0 {
                out.add(false, s, &frame, Some(Wipe::inside(from, far * k, SOFT)));
            }
        }

        let mut pens = vec![];
        for (d, lines) in scene.drawn.iter().zip(&self.places.rings) {
            // The pointer is rounded over some time, so it comes a little later than the clock says.
            let part = even((now - ROUND / 2.0 - d.line[0]) / (d.line[1] - d.line[0]));
            let there = 1.0 - ((now - d.fill[1]) / 0.15).clamp(0.0, 1.0);
            if scene.end.is_none() || part <= 0.0 || there <= 0.0 {
                continue;
            }
            for (ring, line) in d.rings.iter().zip(lines).filter(|r| r.1.len() > 2) {
                pens.push(Pen {
                    points: cut(line, part as f32),
                    width: (ring.width * place.scale.y).max(1.0),
                    color: ring.color.gamma_multiply(there as f32),
                });
            }
        }
        Some((out.0, pens))
    }

    /// Sends a pointer to everything that this write has changed and that can be seen, once the window has told where
    /// that is. `clip` is the one in view.
    pub fn plan(&mut self, shown: &Shown, clip: Option<usize>) {
        let now = self.clock;
        let Some(scene) = self.scene.as_mut().filter(|s| s.end.is_none()) else {
            return;
        };
        let c = &shown.finished.character;
        let old = &scene.before.finished.character;
        let mut jobs: Vec<Job> = vec![];

        // The longest lines first. Each pointer takes the next one when it is done.
        let long = |i: usize| self.places.rings[i].first().map_or(0.0, |r| length(r));
        let mut order: Vec<usize> = (0..scene.drawn.len()).collect();
        order.sort_by(|a, b| long(*b).total_cmp(&long(*a)));

        let seen = |names: Vec<Row>| {
            let rows = names
                .into_iter()
                .filter_map(|r| Some((self.places.rows.get(&r)?.y, r)));
            let mut rows: Vec<_> = rows.collect();
            rows.sort_by(|a, b| a.0.total_cmp(&b.0));
            rows.into_iter().map(|r| r.1).collect::<Vec<_>>()
        };
        let clips = seen(scene.changes.clips.keys().cloned().map(Row::Clip).collect());
        let bones = seen(
            scene
                .changes
                .joints
                .iter()
                .cloned()
                .map(Row::Bone)
                .collect(),
        );
        let own = clip.and_then(|i| Some((i, scene.changes.clips.get(&c.clips[i].name)?)));
        let mut layers: Vec<(f32, Lane)> = vec![];
        let mut held = None;
        if let Some((i, channels)) = own {
            let before = old.clip(&c.clips[i].name);
            for name in channels {
                let (Some(y), Some(n)) = (
                    self.places.layers.get(name),
                    c.channels.iter().position(|x| x.name == *name),
                ) else {
                    continue;
                };
                let Some(track) = c.clips[i].tracks.iter().find(|t| t.channel == n) else {
                    continue;
                };
                if track.smooth {
                    let lane = Lane {
                        layer: name.clone(),
                        keys: vec![],
                        wave: Some(c.clips[i].length),
                    };
                    layers.push((*y, lane));
                    continue;
                }
                let m = old.channels.iter().position(|x| x.name == *name);
                let was = before
                    .zip(m)
                    .and_then(|(b, m)| old.clips[b].tracks.iter().find(|t| t.channel == m));
                let there = |second: f64| {
                    let track = was?;
                    let n = track.times.iter().position(|t| (t - second).abs() < 1e-6)?;
                    Some(track.values[n])
                };
                let keys = track.times.iter().zip(&track.values);
                let keys = keys.filter(|(t, v)| there(**t) != Some(**v));
                let keys = keys.map(|(t, _)| Set {
                    layer: name.clone(),
                    second: *t,
                    known: there(*t).is_some(),
                    when: f64::INFINITY,
                });
                let lane = Lane {
                    layer: name.clone(),
                    keys: keys.collect(),
                    wave: None,
                };
                layers.push((*y, lane));
            }
            layers.sort_by(|a, b| a.0.total_cmp(&b.0));
            held = scene.drift.as_ref().and_then(|d| d.most(c, channels));
        }
        layers.retain(|l| l.1.wave.is_some() || !l.1.keys.is_empty());

        let lists = [!layers.is_empty(), !clips.is_empty(), !bones.is_empty()];
        let lists = lists.iter().filter(|b| **b).count();
        let most = ON_STAGE.min(HANDFUL - lists);
        let middle = |i: usize| {
            let line = self.places.rings[i].first();
            Rect::from_points(line.map_or(&[], |l| &l[..])).center()
        };
        // What lies close together is drawn by the same one, or their tags would cover each other.
        let mut draws: Vec<Vec<usize>> = vec![];
        for i in order {
            let far = |n: &usize| middle(draws[*n][0]).distance(middle(i));
            // With no pointer left it is the one that is near and has little to do.
            let busy = |n: &usize| draws[*n].iter().map(|k| long(*k).sqrt()).sum::<f32>();
            let cost = |n: &usize| far(n) + 5.0 * busy(n);
            let near = (0..draws.len()).min_by(|a, b| far(a).total_cmp(&far(b)));
            let free = (0..draws.len()).min_by(|a, b| cost(a).total_cmp(&cost(b)));
            let free = free.filter(|_| draws.len() == most);
            match near.filter(|n| far(n) < APART).or(free) {
                Some(n) => draws[n].push(i),
                None => draws.push(vec![i]),
            }
        }
        jobs.extend(draws.into_iter().map(Job::Draw));
        if let Some(bone) = held.filter(|_| jobs.is_empty()) {
            jobs.push(Job::Move(bone));
        } else {
            scene.moves = now;
        }
        // As many at the timeline as there is room for, each with the layers that stand together.
        let lists = usize::from(!clips.is_empty()) + usize::from(!bones.is_empty());
        let room = (HANDFUL - lists).saturating_sub(jobs.len()).max(1);
        let each = layers.len().div_ceil(room).max(1);
        let mut lanes = layers.into_iter().map(|l| l.1).peekable();
        while lanes.peek().is_some() {
            jobs.push(Job::Keys(lanes.by_ref().take(each).collect()));
        }
        if !clips.is_empty() {
            jobs.push(Job::Rows(clips, "move", scene.changes.clips.len()));
        }
        if !bones.is_empty() {
            jobs.push(Job::Rows(bones, "bone", scene.changes.joints.len()));
        }

        let from = match self.hands.first() {
            Some(hand) => smooth(&self.places, hand, now, ROUND),
            None => self.places.home,
        };
        let mut done = now + 0.6;
        for (i, job) in jobs.into_iter().enumerate() {
            let begin = now + LATER * i as f64;
            let main = i == 0 && !self.hands.is_empty();
            if !main {
                // It comes out of the one that is the agent.
                self.hands.push(Hand::new(begin, Spot::At(from)));
            }
            let hand = if main { 0 } else { self.hands.len() - 1 };
            let hand = &mut self.hands[hand];
            let goes = job.begins().map(|s| self.places.find(&s));
            let low = self.places.window.bottom() - 40.0;
            hand.up = goes.is_some_and(|at| at.y > low);
            let goes = goes.map(|at| at.x);
            let middle = self.places.bones.first().map_or(0.0, |b| b.x);
            hand.left = !main && job.on_stage() && goes.is_some_and(|x| x < middle);
            let end = job.send(hand, from, begin, now + SPAN, main, scene, &self.places, c);
            done = done.max(end);
            if main {
                let far = goes_to(hand, &self.places).distance(self.places.home);
                hand.then(end, pace(far), Way::Glide(Spot::Home, 30.0), None);
                hand.rest(end);
            } else {
                hand.leaves = end + 0.1;
            }
        }
        scene.end = Some(done + 0.2);
    }

    /// Whether the mark of this row may be shown: its pointer was there, or it had its mark before.
    /// `here` says that what is new stands in the window already.
    pub fn marks(&mut self, news: &Changes, here: bool) -> Changes {
        let Some(scene) = self.scene.as_ref() else {
            if !here {
                let mut out = news.clone();
                let known = |row| self.marked.contains(&row);
                out.clips.retain(|name, _| known(Row::Clip(name.clone())));
                out.joints.retain(|name| known(Row::Bone(name.clone())));
                return out;
            }
            let clips = news.clips.keys().cloned().map(Row::Clip);
            let bones = news.joints.iter().cloned().map(Row::Bone);
            self.marked = clips.chain(bones).collect();
            return news.clone();
        };
        let mut out = news.clone();
        let marked = &mut self.marked;
        let mut there = |row: Row| {
            let now = scene.rows.get(&row).is_some_and(|t| self.clock >= *t);
            if now {
                marked.insert(row.clone());
            }
            marked.contains(&row)
        };
        out.clips.retain(|name, _| there(Row::Clip(name.clone())));
        out.joints.retain(|name| there(Row::Bone(name.clone())));
        out
    }

    /// The layers of the clip in view that the agent is setting keys in.
    pub fn coming(&self, clip: &str) -> HashMap<String, Coming> {
        let mut out = HashMap::new();
        let Some(scene) = &self.scene else { return out };
        if scene.end.is_none() {
            let own = scene.changes.clips.get(clip).into_iter().flatten();
            out.extend(own.map(|l| (l.clone(), Coming::Wave(0.0))));
            return out;
        }
        for set in &scene.keys {
            let ago = self.clock - set.when;
            let there = if set.known { 1.0 } else { ease(ago / 0.2) };
            let one = (set.second, there as f32, ago as f32);
            match out.entry(set.layer.clone()).or_insert(Coming::Keys(vec![])) {
                Coming::Keys(all) => all.push(one),
                Coming::Wave(_) => {}
            }
        }
        for (layer, [from, to]) in &scene.waves {
            let part = ease((self.clock - ROUND / 2.0 - from) / (to - from));
            out.insert(layer.clone(), Coming::Wave(part as f32));
        }
        out
    }

    /// The pointers as they are now, the agent itself last, so that it lies over the others.
    pub fn pointers(&mut self) -> Vec<Pointer> {
        let now = self.clock;
        let mut out = vec![];
        for (i, hand) in self.hands.iter_mut().enumerate() {
            let born = hand.legs[0].start;
            if now < born {
                continue;
            }
            let leg = hand.legs.iter().rfind(|l| l.start <= now);
            let words = leg.map_or(&self.live, |l| l.words.as_ref().unwrap_or(&self.live));
            if *words != hand.said.0 && now - hand.said.1 > 0.35 {
                let before = std::mem::replace(&mut hand.said.0, words.clone());
                (hand.said.1, hand.said.2) = (now, before);
            }
            if hand.said.2.is_empty() {
                // The first words are there from the beginning.
                hand.said = (words.clone(), f64::NEG_INFINITY, words.clone());
            }
            let there = ease((now - born) / 0.25) * (1.0 - ease((now - hand.leaves) / 0.25));
            if there <= 0.0 {
                continue;
            }
            let main = i == 0;
            out.push(Pointer {
                tip: smooth(&self.places, hand, now, ROUND),
                hangs: smooth(&self.places, hand, now, ROUND_TAG),
                there: there as f32,
                left: hand.left,
                up: hand.up,
                name: main.then(|| self.name.clone()),
                words: hand.said.0.clone(),
                before: hand.said.2.clone(),
                new: ease((now - hand.said.1) / 0.22) as f32,
                tint: if self.tints { i } else { 0 },
            });
        }
        out.reverse();
        out
    }
}

/// One thing for one pointer.
enum Job {
    /// Parts, one after the other.
    Draw(Vec<usize>),
    /// The pose, taken at this bone.
    Move(usize),
    /// Keys, layer by layer.
    Keys(Vec<Lane>),
    /// Rows of a list that are in view, what they are, and how many there are with those that are not.
    Rows(Vec<Row>, &'static str, usize),
}

impl Job {
    fn on_stage(&self) -> bool {
        matches!(self, Job::Draw(_) | Job::Move(_))
    }

    /// The first place it goes to.
    fn begins(&self) -> Option<Spot> {
        match self {
            Job::Draw(parts) => parts.first().map(|i| Spot::Ring(*i)),
            Job::Move(bone) => Some(Spot::Bone(*bone)),
            Job::Keys(lanes) => lanes.first().map(|l| {
                let second = l.keys.first().map_or(0.0, |k| k.second);
                Spot::Key(l.layer.clone(), second)
            }),
            Job::Rows(rows, ..) => rows.first().cloned().map(Spot::Row),
        }
    }

    /// Gives the ways of it to a pointer, and the seconds to everything that it does on them. Gives when it is done.
    #[allow(clippy::too_many_arguments)]
    fn send(
        self,
        hand: &mut Hand,
        from: Pos2,
        begin: f64,
        until: f64,
        main: bool,
        scene: &mut Scene,
        places: &Places,
        c: &Character,
    ) -> f64 {
        // The agent itself says what it does, the others only what they are at.
        let say =
            |does: &str, what: String| Some(if main { format!("{does} {what}") } else { what });
        let first = self.begins();
        let glide = pace(first.map_or(0.0, |s| places.find(&s).distance(from)));
        let left = until - begin - glide;
        match self {
            Job::Draw(parts) => {
                // A longer line takes longer, but not as much longer as it is.
                let much = |i: &usize| {
                    let line = places.rings[*i].first().map_or(0.0, |r| length(r));
                    f64::from(line.max(20.0)).sqrt()
                };
                let all: f64 = parts.iter().map(much).sum();
                let mut end = begin;
                for (n, i) in parts.iter().enumerate() {
                    let each = ((left - FILL - 0.1) * much(i) / all).min(1.45);
                    let what = match scene.drawn[*i].keys.last() {
                        Some(Key::Part(name)) => spoken(name),
                        _ => "face".into(),
                    };
                    let what = if main { format!("the {what}") } else { what };
                    let words = say("draws", what);
                    let hop = if n == 0 { glide } else { 0.28 * each };
                    let swing = if n == 0 { 30.0 } else { 14.0 };
                    let way = Way::Glide(Spot::Ring(*i), swing);
                    let there = hand.then(begin, hop, way, words.clone());
                    let long = if n == 0 { each } else { 0.72 * each };
                    let done = hand.then(begin, long, Way::Trace(*i), words.clone());
                    end = hand.then(begin, 0.0, Way::Rest, words);
                    scene.drawn[*i].line = [there, done];
                    scene.drawn[*i].fill = [done - 0.06, done - 0.06 + FILL];
                }
                let words = hand.legs.last().and_then(|l| l.words.clone());
                hand.then(begin, 0.4, Way::Rest, words);
                end + FILL
            }
            Job::Move(bone) => {
                let words = say("moves", c.file.head.bones[bone].name.clone());
                let way = Way::Glide(Spot::Bone(bone), 30.0);
                scene.moves = hand.then(begin, glide, way, words.clone()) + 0.1;
                hand.then(begin, MOVE + 0.4, Way::Rest, words)
            }
            Job::Keys(layers) => {
                let count = |l: &Lane| if l.wave.is_some() { 4 } else { l.keys.len() };
                let count: usize = layers.iter().map(count).sum();
                let hops = layers.len() - 1;
                let each = ((left - 0.3 - 0.2 * hops as f64) / count as f64).min(0.38);
                let mut end = begin;
                for (n, lane) in layers.into_iter().enumerate() {
                    let Lane {
                        layer,
                        mut keys,
                        wave,
                    } = lane;
                    // To and fro, or it would have to rush back.
                    if n % 2 == 1 {
                        keys.reverse();
                    }
                    let seconds = keys.iter().map(|k| k.second);
                    let ends = wave.iter().flat_map(|end| [0.0, *end]);
                    let spots = seconds.chain(ends).map(|t| Spot::Key(layer.clone(), t));
                    let spots: Vec<Spot> = spots.collect();
                    let words = say("sets", layer.clone());
                    let hop = if n == 0 { glide } else { 0.2 };
                    let way = Way::Glide(spots[0].clone(), if n == 0 { 30.0 } else { 0.0 });
                    let there = hand.then(begin, hop, way, words.clone());
                    for (i, key) in keys.iter_mut().enumerate() {
                        key.when = there + each * i as f64 + ROUND / 2.0;
                    }
                    let long = match wave {
                        Some(_) => 4.0 * each,
                        None => each * (keys.len() - 1) as f64,
                    };
                    let way = match wave {
                        Some(_) => Way::Pass(spots),
                        None => Way::Visit(spots),
                    };
                    end = hand.then(begin, long, way, words);
                    if wave.is_some() {
                        scene.waves.push((layer, [there, end]));
                    }
                    scene.keys.append(&mut keys);
                }
                let words = hand.legs.last().and_then(|l| l.words.clone());
                hand.then(begin, 0.3, Way::Rest, words);
                end + 0.3
            }
            Job::Rows(rows, one, count) => {
                let what = match &rows[..] {
                    [Row::Clip(name) | Row::Bone(name)] if count == 1 => name.clone(),
                    _ => some(count, one),
                };
                let words = say(if one == "bone" { "moves" } else { "changes" }, what);
                let spots: Vec<Spot> = rows.iter().cloned().map(Spot::Row).collect();
                let way = Way::Glide(spots[0].clone(), 34.0);
                let there = hand.then(begin, glide, way, words.clone());
                let line: Vec<Pos2> = spots.iter().map(|s| places.find(s)).collect();
                let all = length(&line);
                let long = match rows.len() {
                    1 => 0.0,
                    n => (0.35 + 0.09 * n as f64).min(left - 0.6),
                };
                for (i, row) in rows.into_iter().enumerate() {
                    let part = if all > 0.0 {
                        length(&line[..=i]) / all
                    } else {
                        0.0
                    };
                    let at = there + long * when(part.into()) + ROUND / 2.0;
                    scene.rows.insert(row, at);
                }
                hand.then(begin, long, Way::Pass(spots), words.clone());
                hand.then(begin, 0.7, Way::Rest, words)
            }
        }
    }
}

impl Scene {
    /// How far the view has gone from the old character to the new one.
    fn turned(&self, now: f64) -> f32 {
        ease((now - self.start) / 0.9) as f32
    }

    /// Everything that is new or changed and can be seen, in the order of the file.
    fn to_draw(&self, c: &Character, parts: &[Section]) -> Vec<Drawn> {
        let fresh = |key: &Key| match key {
            Key::Part(name) => !self.same || self.changes.parts.contains_key(name),
            Key::Face => !self.same || self.changes.face,
            Key::Shadow => !self.same,
            Key::Effect => false,
        };
        let mut out: Vec<Drawn> = vec![];
        // The shadow has no outline and comes with the first one.
        let mut extra = vec![];
        for s in parts.iter().filter(|s| fresh(&s.key)) {
            if s.key == Key::Shadow {
                extra.push(s.key.clone());
                continue;
            }
            if out.iter().any(|d| d.keys.contains(&s.key)) {
                continue;
            }
            let own: Vec<&Section> = parts.iter().filter(|p| p.key == s.key).collect();
            let mut rings = outlines(c, &own);
            rings.sort_by_key(|r| std::cmp::Reverse(r.points.len()));
            out.push(Drawn {
                keys: vec![s.key.clone()],
                rings,
                line: [f64::INFINITY; 2],
                fill: [f64::INFINITY; 2],
            });
        }
        if let Some(first) = out.first_mut() {
            // The place in `nth` counts only sections of keys that have lines.
            for ring in &mut first.rings {
                ring.nth += extra.len();
            }
            first.keys.splice(0..0, extra);
        }
        out
    }
}

/// The lines of a part: around its ink if it has an outline, otherwise around each of its first colours.
fn outlines(c: &Character, own: &[&Section]) -> Vec<Ring> {
    let wide = |s: &Section| {
        let mesh = c.mesh(s.mesh);
        let points = rings(c, s).into_iter().flatten();
        let xs = points.map(|i| mesh.points[s.first[0] + i][0]);
        let (low, high) = xs.fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)));
        high - low
    };
    let inked = own.iter().any(|s| s.line);
    let mut out = vec![];
    for (nth, s) in own.iter().enumerate() {
        if s.inside || s.line != inked {
            continue;
        }
        let mesh = c.mesh(s.mesh);
        let body = own.iter().find(|b| !b.line).map_or(0.0, |b| wide(b));
        let width = if inked {
            ((wide(s) - body) / 2.0).clamp(2.0, 14.0)
        } else {
            3.0
        };
        for points in rings(c, s) {
            let uv = mesh.uvs[s.first[0] + points[0]];
            let color = color_at(c, uv);
            out.push(Ring {
                nth,
                // A light colour would be no line on a light sheet.
                color: if inked {
                    color
                } else {
                    color.lerp_to_gamma(look::INK, 0.75)
                },
                points,
                width,
            });
        }
    }
    out
}

fn color_at(c: &Character, [u, v]: [f32; 2]) -> Color32 {
    let a = &c.file.head.atlas;
    let [x, y] = [u * a.width as f32, v * a.height as f32].map(|n| n.max(0.0) as usize);
    let i = (y.min(a.height as usize - 1) * a.width as usize + x.min(a.width as usize - 1)) * 4;
    match c.colors.get(i..i + 3) {
        Some([r, g, b]) => Color32::from_rgb(*r, *g, *b),
        _ => look::INK,
    }
}

fn points<'f>(frame: &'f Frame, s: &Section) -> impl Iterator<Item = [f32; 2]> + Clone + 'f {
    let [first, count] = s.points;
    frame.vertices[first..first + count].iter().map(|v| v.at)
}

/// The place beside a character where the agent rests.
fn beside(c: &Character, place: Place) -> Pos2 {
    let [low, high] =
        stage::usual(c).map(|p| place.posed(kurbo::Vec2::new(p[0].into(), p[1].into())));
    pos2(low.x.max(high.x) + 30.0, low.y + (high.y - low.y) * 0.3)
}

#[derive(Default)]
struct Stretches(Vec<Stretch>);

impl Stretches {
    /// Neighbours that are there as a whole are painted together.
    fn add(&mut self, old: bool, s: &Section, of: &Frame, wipe: Option<Wipe>) {
        let joins = |l: &&mut Stretch| l.old == old && l.wipe.is_none() && wipe.is_none();
        let into = match self.0.last_mut().filter(joins) {
            Some(last) => last,
            None => {
                let frame = Frame::default();
                self.0.push(Stretch { frame, old, wipe });
                self.0.last_mut().expect("just added")
            }
        };
        let [point, points] = s.points;
        let [corner, corners] = s.corners;
        let to = &mut into.frame;
        let (base, first) = (to.vertices.len(), to.indices.len());
        to.vertices
            .extend_from_slice(&of.vertices[point..point + points]);
        let own = &of.indices[corner..corner + corners];
        to.indices
            .extend(own.iter().map(|i| i - point as u32 + base as u32));
        for b in &of.batches {
            let from = (b.first as usize).max(corner);
            let end = ((b.first + b.count) as usize).min(corner + corners);
            if from < end {
                to.batches.push(Batch {
                    layer: b.layer,
                    alpha: b.alpha,
                    first: (first + from - corner) as u32,
                    count: (end - from) as u32,
                });
            }
        }
    }
}

impl Places {
    fn find(&self, spot: &Spot) -> Pos2 {
        let found = match spot {
            Spot::Home => Some(self.home),
            Spot::Door => Some(pos2(self.sky.right() + 24.0, self.home.y + 60.0)),
            Spot::At(at) => Some(*at),
            Spot::Row(row) => self.rows.get(row).copied(),
            Spot::Key(layer, second) => {
                let y = self.layers.get(layer);
                y.zip(self.ruler).map(|(y, r)| pos2(r.x(*second), *y))
            }
            Spot::Bone(i) => self.bones.get(*i).copied(),
            Spot::Ring(i) => self.rings.get(*i).and_then(|d| d.first()?.first()).copied(),
        };
        found.unwrap_or(self.home)
    }
}

/// Where the last of its ways ends.
fn goes_to(hand: &Hand, places: &Places) -> Pos2 {
    let end = hand.legs.last().map_or(0.0, |l| l.end);
    at(places, hand, end)
}

/// Where a pointer is at a second, before its way is rounded.
fn at(places: &Places, hand: &Hand, t: f64) -> Pos2 {
    let end = |mut i: usize| loop {
        match &hand.legs[i].way {
            Way::Rest if i == 0 => return places.home,
            Way::Rest => i -= 1,
            Way::Glide(to, _) => return places.find(to),
            Way::Trace(d) => return places.find(&Spot::Ring(*d)),
            Way::Pass(spots) | Way::Visit(spots) => {
                return places.find(spots.last().expect("never empty"));
            }
        }
    };
    let i = hand.legs.iter().rposition(|l| l.start <= t).unwrap_or(0);
    let leg = &hand.legs[i];
    let from = if i == 0 { end(0) } else { end(i - 1) };
    let part = if leg.end > leg.start {
        ((t - leg.start) / (leg.end - leg.start)).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let here = match &leg.way {
        Way::Rest => from,
        Way::Glide(to, swing) => {
            let to = places.find(to);
            let k = ease(part) as f32;
            let way = to - from;
            let side = vec2(way.y, -way.x).normalized();
            // Never further out than a short way can carry.
            let swing = swing.signum() * swing.abs().min(0.16 * way.length());
            from + way * k + side * swing * (4.0 * k * (1.0 - k))
        }
        Way::Trace(d) => {
            let line = places.rings.get(*d).and_then(|r| r.first());
            let line = line.map(|l| cut(l, even(part) as f32));
            line.and_then(|l| l.last().copied()).unwrap_or(from)
        }
        Way::Pass(spots) => {
            let line: Vec<Pos2> = spots.iter().map(|s| places.find(s)).collect();
            *cut(&line, ease(part) as f32).last().expect("never empty")
        }
        Way::Visit(spots) => {
            let at = part * (spots.len() - 1) as f64;
            let n = (at as usize).min(spots.len().saturating_sub(2));
            let next = &spots[(n + 1).min(spots.len() - 1)];
            // It slows down at each, and does not stop.
            places
                .find(&spots[n])
                .lerp(places.find(next), even(at - n as f64) as f32)
        }
    };
    here + sway(hand, i, t)
}

/// While it rests it moves a little and slowly, so that one sees that the agent is still at work.
fn sway(hand: &Hand, i: usize, t: f64) -> Vec2 {
    let calm = |leg: &Leg| match leg.way {
        Way::Rest => {
            ease((t.min(leg.end) - leg.start - 0.2) / 1.4) * (1.0 - ease((t - leg.end) / 0.5))
        }
        _ => 0.0,
    };
    let much = calm(&hand.legs[i]) + if i > 0 { calm(&hand.legs[i - 1]) } else { 0.0 };
    let turn = |long: f64, shift: f64| (std::f64::consts::TAU * t / long + shift).sin();
    vec2(3.4 * turn(4.3, 0.0) as f32, 2.6 * turn(3.1, 0.9) as f32) * much as f32
}

/// The mean of the last moments of its way, so that no corner of it is sharp.
fn smooth(places: &Places, hand: &Hand, t: f64, over: f64) -> Pos2 {
    const PARTS: usize = 12;
    let mut sum = (Vec2::ZERO, 0.0);
    for i in 0..PARTS {
        let k = (i as f64 + 0.5) / PARTS as f64;
        let weight = (std::f64::consts::PI * k).sin().powi(2) as f32;
        sum.0 += at(places, hand, t - over * k).to_vec2() * weight;
        sum.1 += weight;
    }
    (sum.0 / sum.1).to_pos2()
}

/// How one pose differs from another.
struct Drift {
    bones: Vec<Local>,
    feet: Vec<Local>,
    look: kurbo::Vec2,
    face: [f64; 5],
}

impl Drift {
    fn between(old: &Pose, new: &Pose) -> Drift {
        let turn = std::f64::consts::TAU;
        let one = |(a, b): (&Local, &Local)| {
            let by = a.angle - b.angle;
            Local {
                // The short way round.
                angle: by - turn * (by / turn).round(),
                at: a.at - b.at,
                scale: a.scale - b.scale,
            }
        };
        Drift {
            bones: old.bones.iter().zip(&new.bones).map(one).collect(),
            feet: old.feet.iter().zip(&new.feet).map(one).collect(),
            look: old.look - new.look,
            face: std::array::from_fn(|i| old.face[i] - new.face[i]),
        }
    }

    fn add(&self, pose: &mut Pose, part: f64) {
        if part <= 0.0 {
            return;
        }
        let both = [(&mut pose.bones, &self.bones), (&mut pose.feet, &self.feet)];
        for (now, by) in both {
            for (now, by) in now.iter_mut().zip(by) {
                now.angle += by.angle * part;
                now.at += by.at * part;
                now.scale += by.scale * part;
            }
        }
        pose.look += self.look * part;
        for (now, by) in pose.face.iter_mut().zip(self.face) {
            *now += by * part;
        }
    }

    /// The bone that moves furthest among those that these channels move.
    fn most(&self, c: &Character, channels: &std::collections::BTreeSet<String>) -> Option<usize> {
        use bonekit_play::Slot;
        let touched = c.channels.iter().filter(|x| channels.contains(&x.name));
        let bones = touched.filter_map(|x| match x.slot {
            Slot::Bone(i, _) => Some(i),
            Slot::Foot(leg, _) => Some(c.legs[leg].bones[2]),
            _ => None,
        });
        // A turn counts as far as it moves something a hand's breadth away.
        let far = |i: &usize| {
            let by = &self.bones[*i];
            60.0 * by.angle.abs() + by.at.hypot() + 60.0 * by.scale.hypot()
        };
        let most = bones.max_by(|a, b| far(a).total_cmp(&far(b)));
        most.filter(|i| far(i) > 1.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> Places {
        Places {
            home: pos2(500.0, 300.0),
            sky: Rect::from_min_max(pos2(240.0, 44.0), pos2(1250.0, 670.0)),
            ..Places::default()
        }
    }

    /// The same way at 60 and at 120 pictures per second, without a jump in it.
    #[test]
    fn goes_the_same_way_at_every_rate() {
        let way = |rate: f64| {
            let mut show = Show {
                places: places(),
                ..Show::default()
            };
            show.follow(Some(("Agent".into(), "thinks".into())));
            let row = Row::Clip("walk".into());
            show.places.rows.insert(row, pos2(230.0, 120.0));
            let mut out = vec![];
            for i in 0..(5.0 * rate) as usize {
                if i == rate as usize {
                    show.looked("walk");
                }
                show.pass(1.0 / rate);
                out.push(show.pointers().last().map_or(Pos2::ZERO, |p| p.tip));
            }
            out
        };
        let (slow, fast) = (way(60.0), way(120.0));
        for (i, at) in slow.iter().enumerate().skip(1) {
            let same = fast[2 * i + 1].distance(*at);
            assert!(same < 0.5, "{same} apart at picture {i}");
        }
        for (i, [a, b, c]) in slow.array_windows().enumerate().skip(2) {
            let turn = ((*c - *b) - (*b - *a)).length();
            assert!(turn < 4.0, "a jolt of {turn} at picture {i}");
        }
        let row = slow.iter().any(|at| at.distance(pos2(230.0, 120.0)) < 1.0);
        assert!(row, "it was at the row of the clip that was looked at");
    }

    #[test]
    fn names_a_part_as_one_says_it() {
        assert_eq!(spoken("arm_near"), "near arm");
        assert_eq!(spoken("mouth_open"), "mouth open");
        assert_eq!(spoken("cap"), "cap");
    }
}
