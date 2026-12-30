//! The agent at work, shown where its work lands: small pointers that go to what it has just changed or looked at, parts
//! that are drawn before one's eyes, and a pose that moves to its new place. The files are what they are at once, only the
//! picture catches up. How a pointer looks is in pointer.rs.
//!
//! Everything here is a function of one clock: where a pointer is follows from a list of ways with their seconds, never
//! from where it was in the picture before. So it is the same at any number of pictures per second.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use bonekit_play::{Batch, Character, Frame, Layer, Local, Pose, Shape as Mesh, Slot};
use eframe::egui::{Color32, Pos2, Rect, Vec2, pos2, vec2};
use kurbo::Affine;

use crate::agent::Changes;
use crate::app::Shown;
use crate::document::Finished;
use crate::earth::Ruler;
use crate::joints;
use crate::look;
use crate::paint::Wipe;
use crate::pointer::{self, Pointer, Ripple, Side};
use crate::stage::{self, Place};

pub mod sketch;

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
/// One pointer goes to so many parts of one write. With more it would rush.
const STOPS: usize = 3;
/// What was said stays so long that one can read it.
const READ: f64 = 1.1;
/// The edge of the colour while it flows, in points.
const SOFT: f32 = 4.0;
/// The way of a pointer is rounded over so many seconds, and that of its tag a little more.
const ROUND: f64 = 0.12;
const ROUND_TAG: f64 = 0.135;
/// What has gone is wiped away while the first lines are drawn already.
const AWAY: f64 = 1.3;
/// A ring where a pointer has touched something stays so long.
const RIPPLE: f64 = 0.6;
/// The trail of a pointer reaches so far back. It is seen from about this speed on, in points per second.
const TRAIL: f64 = 0.06;
const FAST: f32 = 450.0;
const LONG: f32 = 64.0;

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

/// The parts in each skin of a finished file, with their corners.
pub fn part_names(file: &[u8]) -> Vec<Vec<(String, [usize; 2])>> {
    let all = names(file).unwrap_or_default().into_iter();
    all.map(|s| s.into_iter().map(|p| (p.0, p.3)).collect())
        .collect()
}

/// Whether nothing of this can be seen, because it is hidden while something new is made.
fn is_void(c: &Character, s: &Section) -> bool {
    let all = &c.mesh(s.mesh).triangles[s.first[1]..s.first[1] + s.corners[1]];
    all.iter().all(|t| Some(t) == all.first())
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

/// Rows of the two lists at the left, and of the points in Joints.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Row {
    Clip(String),
    Bone(String),
    Point(String),
}

/// A key of the timeline that the agent has set.
struct Set {
    layer: String,
    second: f64,
    /// There was one at this second before.
    known: bool,
    when: f64,
    /// Of the pointer that sets it.
    tint: usize,
}

/// What the agent has set in one layer of the timeline.
struct Lane {
    layer: String,
    keys: Vec<Set>,
    /// The end of the clip, for a layer that swings by itself and has no keys.
    wave: Option<f64>,
}

impl Lane {
    /// The seconds over which it is set.
    fn wide(&self) -> f64 {
        let ends = self.keys.first().zip(self.keys.last());
        self.wave
            .unwrap_or(ends.map_or(0.0, |(a, b)| b.second - a.second))
    }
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
    /// Points that lie somewhere else, with the bone that each goes with, counted from the point under the character.
    points: Vec<(String, usize, kurbo::Point)>,
    /// How far each point of a section lies from where it was, for parts that only lie on another place.
    apart: Option<Vec<(Key, usize, Vec<Vec2>)>>,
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
    /// A point of character.toml that has moved.
    Point(String),
    /// Where the outline of this one begins.
    Ring(usize),
}

#[derive(Clone, Debug)]
enum Way {
    Rest,
    /// How far it swings out to the side.
    Glide(Spot, f32),
    /// Around the character, because that stands in the way.
    Round(Spot),
    /// Along the outline of one that is drawn.
    Trace(usize),
    /// Down a list, without stopping.
    Pass(Vec<Spot>),
    /// With a short stop at each, and how much of the time has gone by then.
    Visit(Vec<(Spot, f64)>),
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
    /// The side on which its tag hangs, where no other one is.
    side: Side,
    tint: usize,
    /// What the tag says, since when, and what it said before.
    said: (String, f64, String),
}

impl Hand {
    fn new(now: f64, at: Spot, tint: usize) -> Hand {
        Hand {
            legs: vec![Leg {
                start: now,
                end: now,
                way: Way::Glide(at, 0.0),
                words: Some(String::new()),
            }],
            leaves: f64::INFINITY,
            side: Side::default(),
            tint,
            said: (String::new(), f64::NEG_INFINITY, String::new()),
        }
    }

    /// When its next way can begin.
    fn free(&self, now: f64) -> f64 {
        let last = self.legs.last();
        let end = last.map_or(now, |l| if l.end.is_finite() { l.end } else { l.start });
        end.max(now)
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
    /// The character as it usually stands.
    figure: Rect,
    /// Its place in the window is known.
    ready: bool,
    pub rows: HashMap<Row, Pos2>,
    /// Layers of the timeline, with the middle of their row.
    pub layers: HashMap<String, f32>,
    pub ruler: Option<Ruler>,
    /// How many points the list in Joints has.
    pub count: usize,
    bones: Vec<Pos2>,
    points: HashMap<String, Pos2>,
    /// Of everything that is drawn, ring by ring, in points of the window.
    rings: Vec<Vec<Vec<Pos2>>>,
    /// In Draw, where shapes stand and no character.
    canvas: Option<sketch::Canvas>,
}

impl Default for Places {
    fn default() -> Self {
        Places {
            sky: Rect::NOTHING,
            window: Rect::EVERYTHING,
            home: Pos2::ZERO,
            figure: Rect::NOTHING,
            ready: false,
            points: HashMap::new(),
            count: 0,
            rows: HashMap::new(),
            layers: HashMap::new(),
            ruler: None,
            bones: vec![],
            rings: vec![],
            canvas: None,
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
    /// The same in Draw. There is never both.
    sketch: Option<sketch::Sketch>,
    pub places: Places,
    /// What was seen of the pointers in the picture before.
    pub seen: Vec<pointer::Seen>,
    /// The pose that stands in the window.
    painted: Option<Pose>,
    /// The name of the agent, and what it does right now.
    name: String,
    live: String,
    works: bool,
    /// The person went on alone. The agent comes back with the next thing it does.
    away: bool,
    /// Rows that have their mark.
    marked: HashSet<Row>,
    /// The system asks for less motion: the pointers are as they were before they sprang, rippled and left a trail.
    pub calm: bool,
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

pub(crate) fn length(line: &[Pos2]) -> f32 {
    line.array_windows().map(|[a, b]| a.distance(*b)).sum()
}

/// The first part of a line.
pub(crate) fn cut(line: &[Pos2], part: f32) -> Vec<Pos2> {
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

/// How many of those in a list, whose heading says how many it has: "3 of 18 bones", or "18 bones" if it is all.
fn some(n: usize, all: usize, one: &str) -> String {
    match n == all {
        true => format!("{n} {one}s"),
        false => format!("{n} of {all} {one}s"),
    }
}

impl Show {
    /// Whether there is anything to show. Otherwise nothing of this costs anything.
    pub fn awake(&self) -> bool {
        self.works || self.busy() || !self.hands.is_empty()
    }

    /// Whether a write is on its way into the picture. The next one waits for it.
    pub fn busy(&self) -> bool {
        self.scene.is_some() || self.sketch.is_some()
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
        self.sketch = None;
        self.hands.clear();
        self.marked.clear();
        self.painted = None;
        self.seen.clear();
        self.away = true;
    }

    /// What the agent does now, in a few words. None if none is at work and nothing that it did is still to come.
    pub fn follow(&mut self, agent: Option<(String, String)>) {
        if agent.is_some() && !self.works {
            self.away = false;
        }
        self.works = agent.is_some();
        let now = self.clock;
        if let Some((name, words)) = agent {
            (self.name, self.live) = (name, words);
            if !self.away {
                self.enter();
            }
        } else if !self.busy() {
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
        if self.hands.is_empty() && self.places.ready {
            let now = self.clock;
            let mut hand = Hand::new(now, Spot::Door, 0);
            hand.then(now, 0.8, Way::Glide(Spot::Home, 24.0), None);
            hand.rest(now);
            self.hands.push(hand);
        }
    }

    pub fn pass(&mut self, dt: f64) {
        let wanted = if self.hurry { 0.6 } else { 0.0 };
        self.haste += (wanted - self.haste) * (1.0 - (-dt / 0.2).exp());
        // A slow picture makes the show longer and never lets it jump.
        self.clock += dt.min(0.05) * (1.0 + self.haste);
        let now = self.clock;
        self.hands.retain(|h| h.leaves + 0.25 > now);
        let ends = self.scene.as_ref().and_then(|s| s.end);
        let ends = ends.or(self.sketch.as_ref().and_then(|s| s.end));
        if ends.is_some_and(|end| now > end) {
            // What points at something of the scene stays where that was.
            let places = &self.places;
            for leg in self.hands.iter_mut().flat_map(|h| &mut h.legs) {
                match &mut leg.way {
                    Way::Glide(spot @ (Spot::Ring(_) | Spot::Point(_)), _) => {
                        *spot = Spot::At(places.find(spot));
                    }
                    Way::Trace(i) => {
                        let spot = Spot::At(places.find(&Spot::Ring(*i)));
                        leg.way = Way::Glide(spot, 0.0);
                    }
                    _ => {}
                }
            }
            self.scene = None;
            self.sketch = None;
            self.hurry = false;
        }
    }

    /// The agent has looked at a clip: the pointer goes to its row.
    pub fn looked(&mut self, clip: &str) {
        self.away = false;
        self.enter();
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
            let (home, at) = (self.places.home, self.places.find(&row));
            let (way, long) = self.places.way(home, row, 34.0);
            hand.then(now, long, way, words.clone());
            hand.then(now, READ, Way::Rest, words);
            let (way, long) = self.places.way(at, Spot::Home, 34.0);
            hand.then(now, long, way, None);
        } else {
            hand.then(now, READ, Way::Rest, words);
        }
        hand.rest(now);
    }

    /// A new character stands in the files. `before` is what was shown. If this was only its drawing, the parts that are
    /// there already are not drawn again.
    pub fn arrive(&mut self, before: Shown, now: &Shown, sketched: bool) {
        let [old, new] = [&before.finished, &now.finished];
        let texts = [old, new].map(|f| f.texts.each_ref().map(|t| &t[..]));
        let mut changes = Changes::between(texts[0], texts[1]);
        let (Some(a), Some(b)) = (names(&old.bytes), names(&new.bytes)) else {
            return;
        };
        if sketched && texts[0][1] == texts[1][1] {
            let there = |name: &String| a.iter().flatten().any(|s| s.0 == *name);
            changes.parts.retain(|name, _| !there(name));
        }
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
        // Where a point lies that has moved, and the bone that takes it along.
        let moved = joints::read(&new.texts[0]).into_iter();
        let moved = moved.filter(|j| changes.joints.contains(&j.name));
        let points = moved.filter_map(|j| {
            let at = kurbo::Point::new(j.at[0] - new.origin[0], j.at[1] - new.origin[1]);
            Some((j.name.clone(), d.bone(&j.bone)?, at))
        });
        let points = points.collect();
        // Parts that only lie on another place go there and are not drawn again, however far it is.
        let drawing = old.texts[1] == new.texts[1];
        self.hurry = false;
        self.away = false;
        self.enter();
        self.places.rings.clear();
        self.scene = Some(Scene {
            same: bones(c) == bones(d) && (near || drawing),
            points,
            apart: None,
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
        self.places.figure = figure(c, place);
        self.places.home = beside(self.places.figure);
        self.places.ready = true;
        self.places.points.clear();
        let now = self.clock;
        let scene = self.scene.as_mut()?;
        let old = &scene.before.finished.character;
        let was = figure(old, place);
        let to = self.places.figure;
        let k = scene.turned(now);
        let mix = |a: Pos2, b: Pos2| a + (b - a) * k;
        self.places.figure = Rect::from_min_max(mix(was.min, to.min), mix(was.max, to.max));
        self.places.home = beside(self.places.figure);
        let points_ = scene.points.iter();
        let points_ = points_
            .map(|(name, bone, p)| (name.clone(), place.posed((moves[*bone] * *p).to_vec2())));
        self.places.points = points_.collect();

        let mut frame = c.frame(pose, playing);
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
        let twin = |a: &Section, b: &Section| a.key == b.key && a.line == b.line;
        if scene.same {
            // The bones are brought back to where they were, and what is left of the difference goes away with it.
            let part = 1.0 - ease((now - scene.moves) / MOVE) as f32;
            let apart = scene
                .apart
                .get_or_insert_with(|| apart(&parts, &frame, &gone, &last));
            for (key, nth, by) in apart.iter().filter(|_| part > 0.0) {
                let Some(s) = parts.iter().filter(|s| s.key == *key).nth(*nth) else {
                    continue;
                };
                let own = &mut frame.vertices[s.points[0]..s.points[0] + s.points[1]];
                for (v, by) in own.iter_mut().zip(by) {
                    v.at = [v.at[0] + by.x * part, v.at[1] + by.y * part];
                }
            }
        }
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
    /// `wide` measures a tag, with the name of the agent if that stands in it.
    pub fn plan(
        &mut self,
        shown: &Shown,
        clip: Option<usize>,
        wide: &dyn Fn(Option<&str>, &str) -> f32,
    ) {
        let now = self.clock;
        let Some(scene) = self.scene.as_mut().filter(|s| s.end.is_none()) else {
            return;
        };
        let c = &shown.finished.character;
        let old = &scene.before.finished.character;
        let mut jobs: Vec<Job> = vec![];

        let seen = |names: Vec<Row>| {
            let rows = names
                .into_iter()
                .filter_map(|r| Some((self.places.rows.get(&r)?.y, r)));
            let mut rows: Vec<_> = rows.collect();
            rows.sort_by(|a, b| a.0.total_cmp(&b.0));
            rows.into_iter().map(|r| r.1).collect::<Vec<_>>()
        };
        // What has gone is in no list.
        let names = scene.changes.clips.keys().filter(|n| c.clip(n).is_some());
        let clips: Vec<Row> = names.cloned().map(Row::Clip).collect();
        let names = scene.changes.joints.iter().filter(|n| c.bone(n).is_some());
        let bones: Vec<Row> = names.cloned().map(Row::Bone).collect();
        let dots: Vec<Row> = scene
            .changes
            .joints
            .iter()
            .cloned()
            .map(Row::Point)
            .collect();
        let counts = [&clips, &bones, &dots].map(Vec::len);
        let [clips, bones, dots] = [clips, bones, dots].map(seen);
        let own = clip.and_then(|i| Some((i, scene.changes.clips.get(&c.clips[i].name)?)));
        let mut layers: Vec<(f32, Lane)> = vec![];
        let mut held: Option<(Spot, String)> = None;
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
                    tint: 0,
                });
                let lane = Lane {
                    layer: name.clone(),
                    keys: keys.collect(),
                    wave: None,
                };
                layers.push((*y, lane));
            }
            layers.sort_by(|a, b| a.0.total_cmp(&b.0));
            let most = scene.drift.as_ref().and_then(|d| d.most(c, channels));
            // At this second it may look the same as before.
            let most = most.or_else(|| before.and_then(|b| furthest(old, b, c, i, channels)));
            held = most.map(|i| (Spot::Bone(i), c.file.head.bones[i].name.clone()));
        }
        if held.is_none() && scene.same {
            // The point that has gone furthest.
            let was = joints::read(&scene.before.finished.texts[0]);
            let is = joints::read(&shown.finished.texts[0]);
            let far = |name: &str| {
                let at = |all: &[joints::Joint]| {
                    all.iter()
                        .find(|j| j.name == name)
                        .map(|j| kurbo::Vec2::new(j.at[0], j.at[1]))
                };
                at(&was).zip(at(&is)).map_or(0.0, |(a, b)| (a - b).hypot())
            };
            let points = scene.points.iter();
            let most = points.max_by(|a, b| far(&a.0).total_cmp(&far(&b.0)));
            held = most.map(|(name, bone, _)| {
                (
                    Spot::Point(name.clone()),
                    c.file.head.bones[*bone].name.clone(),
                )
            });
        }
        layers.retain(|l| l.1.wave.is_some() || !l.1.keys.is_empty());

        let rows = [&clips, &bones, &dots]
            .iter()
            .filter(|r| !r.is_empty())
            .count();
        let lists = rows + usize::from(!layers.is_empty());
        let most = ON_STAGE.min(HANDFUL - lists);
        let draws = spread(&self.places, (0..scene.drawn.len()).collect(), most);
        jobs.extend(draws.into_iter().map(Job::Draw));
        if let Some((spot, name)) = held.filter(|_| jobs.is_empty()) {
            jobs.push(Job::Move(spot, name));
        } else {
            scene.moves = now;
        }
        // As many at the timeline as there is room for, each with the layers that stand together.
        let room = (HANDFUL - rows).saturating_sub(jobs.len()).max(1);
        let each = layers.len().div_ceil(room).max(1);
        let mut lanes = layers.into_iter().map(|l| l.1).peekable();
        while lanes.peek().is_some() {
            let mut few: Vec<Lane> = lanes.by_ref().take(each).collect();
            // The first one is gone along, so it is the one that reaches furthest.
            few.sort_by(|a, b| b.wide().total_cmp(&a.wide()));
            jobs.push(Job::Keys(few));
        }
        let all = [c.clips.len(), c.parents.len(), self.places.count];
        let lists = [clips, bones, dots]
            .into_iter()
            .zip(["move", "bone", "point"]);
        for ((rows, one), (n, all)) in lists.zip(counts.into_iter().zip(all)) {
            if !rows.is_empty() {
                jobs.push(Job::Rows(rows, one, [n, all]));
            }
        }

        let from = match self.hands.first() {
            Some(hand) => smooth(&self.places, hand, now, ROUND),
            None => self.places.home,
        };
        let mut done = now + 0.6;
        for (i, job) in jobs.into_iter().enumerate() {
            let begin = now + LATER * i as f64;
            let main = i == 0 && !self.hands.is_empty();
            let mut from = from;
            if !main {
                let goes = job.begins().map_or(from, |s| self.places.find(&s));
                let sky = self.places.sky;
                // What goes to a list or to the timeline begins at that edge of the stage and never crosses the character.
                // The others come out of the one that is the agent.
                from = match job {
                    Job::Rows(..) if goes.y < sky.bottom() => {
                        pos2(sky.left() + 70.0, goes.y + 24.0)
                    }
                    Job::Rows(..) | Job::Keys(_) => {
                        pos2(goes.x.max(sky.left()) + 40.0, sky.bottom() - 24.0)
                    }
                    Job::Draw(_) | Job::Move(..) => from,
                };
                let taken = |n: &usize| self.hands.iter().any(|h| h.tint == *n);
                let tint = (1..HANDFUL).find(|n| !taken(n)).unwrap_or(1);
                self.hands.push(Hand::new(begin, Spot::At(from), tint));
            }
            let hand = if main { 0 } else { self.hands.len() - 1 };
            let hand = &mut self.hands[hand];
            // It may still be on its way to its place.
            let begin = hand.free(begin);
            let end = job.send(hand, from, begin, now + SPAN, main, scene, &self.places);
            done = done.max(end);
            if main {
                let at = goes_to(hand, &self.places);
                let (way, long) = self.places.way(at, Spot::Home, 30.0);
                hand.then(end, long, way, None);
                hand.rest(end);
            } else {
                hand.leaves = end + 0.1;
            }
        }
        self.hang(now, done, wide);
        let scene = self
            .scene
            .as_mut()
            .expect("it is there since the beginning");
        scene.end = Some(done + 0.2);
    }

    /// Looks ahead for the side of each pointer on which its tag covers no other one. The agent keeps its side, and those
    /// that came first choose first.
    fn hang(&mut self, from: f64, to: f64, wide: &dyn Fn(Option<&str>, &str) -> f32) {
        const STEP: f64 = 0.06;
        let steps = ((to - from) / STEP) as usize + 1;
        let Places { sky, window, .. } = self.places;
        let mut taken: Vec<Vec<Option<Rect>>> = vec![];
        for (i, hand) in self.hands.iter_mut().enumerate() {
            let name = (i == 0).then_some(&self.name[..]);
            let there = (0..steps).map(|n| from + STEP * n as f64);
            let there = there.map(|t| {
                let seen = t >= hand.legs[0].start && t <= hand.leaves + 0.2;
                let leg = hand.legs.iter().rfind(|l| l.start <= t)?;
                let words = leg.words.as_ref().unwrap_or(&self.live);
                seen.then(|| (at(&self.places, hand, t), wide(name, words)))
            });
            let there: Vec<Option<(Pos2, f32)>> = there.collect();
            let tags = |side: Side| {
                let one = |(at, wide): (Pos2, f32)| pointer::tag(at, wide, side, sky, window);
                there.iter().map(|t| t.map(one)).collect::<Vec<_>>()
            };
            if i > 0 {
                let cost = |side: &Side| {
                    let own = tags(*side);
                    let covers = |other: &Vec<Option<Rect>>| {
                        let both = own
                            .iter()
                            .zip(other)
                            .filter_map(|(a, b)| Some(((*a)?, (*b)?)));
                        both.filter(|(a, b)| pointer::gap(*a, *b) < pointer::AIR)
                            .count()
                    };
                    taken.iter().map(covers).sum::<usize>()
                };
                let best = Side::ALL.into_iter().min_by_key(cost);
                hand.side = best.unwrap_or_default();
            }
            taken.push(tags(hand.side));
        }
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

    /// What was in the clip in view before, its layers that change, and how much of them is still there.
    pub fn fading(&self, clip: &str) -> Option<(Arc<Finished>, BTreeSet<String>, f32)> {
        let scene = self.scene.as_ref()?;
        let layers = scene.changes.clips.get(clip)?.clone();
        let there = 1.0 - ease((self.clock - scene.start) / 0.6) as f32;
        (there > 0.0).then(|| (scene.before.finished.clone(), layers, there))
    }

    /// The file before this write, and how far its points have gone to their new places.
    pub fn moving(&self) -> Option<(&str, f64)> {
        let scene = self.scene.as_ref().filter(|s| !s.points.is_empty())?;
        let moved = match scene.same {
            true => ease((self.clock - scene.moves) / MOVE),
            false => scene.turned(self.clock).into(),
        };
        Some((&scene.before.finished.texts[0], moved))
    }

    /// Whether parts are drawn just now, over which no bones should lie.
    pub fn draws(&self) -> bool {
        let draws = |s: &Scene| s.end.is_none() || !s.drawn.is_empty();
        self.scene.as_ref().is_some_and(draws)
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
            let lively = !self.calm;
            // A spring: it comes small, goes a little beyond its size and settles. It shrinks when it leaves.
            let age = now - born;
            let spring = (-13.0 * age).exp() * (17.0 * age).cos();
            let shrink = ease((now - hand.leaves) / 0.2);
            let leg = hand.legs.iter().rposition(|l| l.start <= now).unwrap_or(0);
            let breath = resting(hand, leg, now) * (std::f64::consts::TAU * now / 2.3).sin();
            let (pop, size) = match lively {
                true => (
                    (1.0 - 0.55 * spring) * (1.0 - 0.4 * shrink),
                    (1.0 - 0.3 * spring) * (1.0 - 0.25 * shrink) * (1.0 + 0.06 * breath),
                ),
                false => (1.0, 1.0),
            };
            let trail = match lively {
                true => trail(&self.places, hand, now),
                false => (vec![], 0.0),
            };
            out.push(Pointer {
                tip: smooth(&self.places, hand, now, ROUND),
                hangs: smooth(&self.places, hand, now, ROUND_TAG),
                tagged: 1.0,
                there: there as f32,
                side: hand.side,
                name: main.then(|| self.name.clone()),
                words: hand.said.0.clone(),
                before: hand.said.2.clone(),
                new: ease((now - hand.said.1) / 0.22) as f32,
                tint: hand.tint,
                pop: pop as f32,
                size: size as f32,
                trail,
            });
        }
        out.reverse();
        out
    }

    /// Rings where a pointer has just touched a part or a bone, or set a key, in its own colour.
    pub fn ripples(&self) -> Vec<Ripple> {
        let now = self.clock;
        let mut out = vec![];
        if self.calm {
            return out;
        }
        let places = &self.places;
        let mut add = |when: f64, tint: usize, at: &dyn Fn() -> Pos2| {
            let age = now - when;
            if (0.0..RIPPLE).contains(&age) {
                let age = (age / RIPPLE) as f32;
                out.push(Ripple {
                    at: at(),
                    age,
                    tint,
                });
            }
        };
        for hand in &self.hands {
            for leg in &hand.legs {
                // The tip is rounded over some time, so it arrives a little later than its way says.
                match &leg.way {
                    Way::Trace(i) => {
                        let spot = Spot::Ring(*i);
                        add(leg.start + ROUND / 2.0, hand.tint, &|| places.find(&spot));
                    }
                    Way::Glide(spot @ (Spot::Bone(_) | Spot::Point(_)), _) => {
                        add(leg.end + ROUND / 2.0, hand.tint, &|| places.find(spot));
                    }
                    _ => {}
                }
            }
        }
        for key in self.scene.iter().flat_map(|s| &s.keys) {
            let spot = || places.find(&Spot::Key(key.layer.clone(), key.second));
            add(key.when, key.tint, &spot);
        }
        out
    }
}

/// Where the tip was a moment ago, while it goes a long way, and how much of that is seen: nothing while it is slow.
fn trail(places: &Places, hand: &Hand, now: f64) -> (Vec<Pos2>, f32) {
    // While it draws, rests, or goes down a list it leaves nothing. What it has just left behind fades with its speed.
    let back = now - TRAIL - ROUND;
    let goes = hand.legs.iter().any(|l| {
        matches!(l.way, Way::Glide(..) | Way::Round(_)) && l.start <= now && l.end >= back
    });
    if !goes {
        return (vec![], 0.0);
    }
    const PARTS: usize = 5;
    let line: Vec<Pos2> = (0..=PARTS)
        .map(|j| smooth(places, hand, now - TRAIL * j as f64 / PARTS as f64, ROUND))
        .collect();
    let speed = length(&line) / TRAIL as f32;
    let much = ((speed - FAST) / 900.0).clamp(0.0, 1.0);
    let much = much * much * (3.0 - 2.0 * much);
    if much <= 0.0 {
        return (vec![], 0.0);
    }
    // Never longer than a few arrows.
    let all = length(&line);
    (cut(&line, (LONG / all).min(1.0)), much)
}

/// Which lines each pointer goes along, one after the other, and which others are drawn with each of them.
fn spread(places: &Places, mut order: Vec<usize>, most: usize) -> Vec<Vec<Vec<usize>>> {
    // The longest lines first. Each pointer takes the next one when it is done.
    let long = |i: usize| places.rings[i].first().map_or(0.0, |r| length(r));
    order.sort_by(|a, b| long(*b).total_cmp(&long(*a)));
    let middle = |i: usize| {
        let line = places.rings[i].first();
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
    // The smaller ones are drawn together with the one beside them.
    let stops = |parts: Vec<usize>| {
        let mut stops: Vec<Vec<usize>> = vec![];
        for i in parts {
            let far = |n: &usize| middle(stops[*n][0]).distance(middle(i));
            let near = (0..stops.len()).min_by(|a, b| far(a).total_cmp(&far(b)));
            match near.filter(|_| stops.len() == STOPS) {
                Some(n) => stops[n].push(i),
                None => stops.push(vec![i]),
            }
        }
        stops
    };
    draws.into_iter().map(stops).collect()
}

/// Sends a pointer along these lines and gives every line and colour its seconds. It begins at the first of the three
/// numbers, needs the second to get there, and has the third for the rest. `says` gives the words while a line is drawn and
/// while its colour comes. Gives when all of it is there.
fn trace(
    parts: &[Vec<usize>],
    hand: &mut Hand,
    [begin, glide, left]: [f64; 3],
    drawn: &mut [Drawn],
    places: &Places,
    says: &dyn Fn(usize, &str) -> [Option<String>; 2],
) -> f64 {
    // A longer line takes longer, but not as much longer as it is.
    let much = |stop: &Vec<usize>| {
        let line = places.rings[stop[0]].first().map_or(0.0, |r| length(r));
        f64::from(line.max(20.0)).sqrt()
    };
    let all: f64 = parts.iter().map(much).sum();
    let mut end = begin;
    let mut last = None;
    for (n, stop) in parts.iter().enumerate() {
        let i = &stop[0];
        let each = ((left - FILL - 0.1) * much(stop) / all).min(1.45);
        let what = match drawn[*i].keys.last() {
            Some(Key::Part(name)) => name.clone(),
            _ => "face".into(),
        };
        let [words, then] = says(*i, &what);
        let hop = if n == 0 { glide } else { 0.28 * each };
        let swing = if n == 0 { 30.0 } else { 14.0 };
        // Over the character, because that is where it draws.
        let way = Way::Glide(Spot::Ring(*i), swing);
        let there = hand.then(begin, hop, way, words.clone());
        let long = if n == 0 { each } else { 0.72 * each };
        let done = hand.then(begin, long, Way::Trace(*i), words);
        end = hand.then(begin, 0.0, Way::Rest, then.clone());
        last = then;
        for i in stop {
            drawn[*i].line = [there, done];
            drawn[*i].fill = [done - 0.06, done - 0.06 + FILL];
        }
    }
    hand.then(begin, 0.4, Way::Rest, last);
    end + FILL
}

/// One thing for one pointer.
enum Job {
    /// Parts, one after the other. It goes along the first of each few, and the others are drawn with it.
    Draw(Vec<Vec<usize>>),
    /// The pose or a point, taken here, and what that is called.
    Move(Spot, String),
    /// Keys, layer by layer.
    Keys(Vec<Lane>),
    /// Rows of a list that are in view, what they are, how many have changed with those that are not in view, and how
    /// many the list has.
    Rows(Vec<Row>, &'static str, [usize; 2]),
}

impl Job {
    /// The first place it goes to.
    fn begins(&self) -> Option<Spot> {
        match self {
            Job::Draw(parts) => parts.first().map(|p| Spot::Ring(p[0])),
            Job::Move(spot, _) => Some(spot.clone()),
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
    ) -> f64 {
        // The agent itself says what it does, the others only what they are at.
        let say =
            |does: &str, what: String| Some(if main { format!("{does} {what}") } else { what });
        let first = self.begins().unwrap_or(Spot::Home);
        let (way, glide) = places.way(from, first, 30.0);
        let left = until - begin - glide;
        match self {
            Job::Draw(parts) => {
                let says = |_, name: &str| {
                    let what = spoken(name);
                    let what = if main { format!("the {what}") } else { what };
                    let words = say("draws", what);
                    [words.clone(), words]
                };
                let times = [begin, glide, left];
                trace(&parts, hand, times, &mut scene.drawn, places, &says)
            }
            Job::Move(spot, name) => {
                let words = say("moves", name);
                let way = Way::Glide(spot, 30.0);
                scene.moves = hand.then(begin, glide, way, words.clone()) + 0.1;
                hand.then(begin, MOVE + 0.4, Way::Rest, words)
            }
            Job::Keys(mut lanes) => {
                // It goes along the first layer, and those with it get their keys as it passes.
                let Lane {
                    layer, keys, wave, ..
                } = &lanes[0];
                let words = say("sets", layer.clone());
                let spot = |second: f64| Spot::Key(layer.clone(), second);
                let there = hand.then(begin, glide, way, words.clone());
                let (end, seconds, parts) = if let Some(end) = wave {
                    let long = (left - 0.3).min(1.6);
                    let way = Way::Pass(vec![spot(0.0), spot(*end)]);
                    let done = hand.then(begin, long, way, words.clone());
                    let parts: Vec<f64> = (0..=20).map(|n| f64::from(n) / 20.0).collect();
                    let seconds = parts.iter().map(|k| end * ease(*k)).collect();
                    (done, seconds, parts)
                } else {
                    let seconds: Vec<f64> = keys.iter().map(|k| k.second).collect();
                    let spots: Vec<Spot> = seconds.iter().map(|t| spot(*t)).collect();
                    // A longer way to the next key takes longer.
                    let far = |pair: &[Spot; 2]| {
                        let [a, b] = pair.each_ref().map(|s| places.find(s));
                        f64::from(a.distance(b)) + 60.0
                    };
                    let hops: Vec<f64> = spots.array_windows().map(far).collect();
                    let all = hops.iter().sum::<f64>().max(1.0);
                    let parts: Vec<f64> = (0..=hops.len())
                        .map(|n| hops[..n].iter().sum::<f64>() / all)
                        .collect();
                    let long = (0.38 * hops.len() as f64).max(all / 900.0);
                    let long = long.min(left - 0.3) * f64::from(u8::from(!hops.is_empty()));
                    let way = Way::Visit(spots.into_iter().zip(parts.iter().copied()).collect());
                    (hand.then(begin, long, way, words.clone()), seconds, parts)
                };
                let passes = |second: f64| {
                    let n = seconds.iter().rposition(|t| *t <= second).unwrap_or(0);
                    let next = (n + 1).min(seconds.len() - 1);
                    let wide = seconds[next] - seconds[n];
                    let k = if wide > 0.0 {
                        (second - seconds[n]) / wide
                    } else {
                        0.0
                    };
                    let part = parts[n] + (parts[next] - parts[n]) * k.clamp(0.0, 1.0);
                    there + (end - there) * part + ROUND / 2.0
                };
                for lane in &mut lanes {
                    for key in &mut lane.keys {
                        key.when = passes(key.second);
                        key.tint = hand.tint;
                    }
                }
                for lane in lanes {
                    if lane.wave.is_some() {
                        scene
                            .waves
                            .push((lane.layer, [there, end.max(there + 0.8)]));
                    }
                    scene.keys.extend(lane.keys);
                }
                hand.then(begin, 0.3, Way::Rest, words);
                end + 0.3
            }
            Job::Rows(rows, one, [count, all]) => {
                let what = match &rows[..] {
                    [Row::Clip(name) | Row::Bone(name) | Row::Point(name)] if count == 1 => {
                        name.clone()
                    }
                    _ => some(count, all, one),
                };
                let words = say(if one == "move" { "changes" } else { "moves" }, what);
                // Points stand in columns, and only the first one is gone down.
                let at = |row: &Row| places.rows.get(row).copied().unwrap_or_default();
                let mut down: Vec<Row> = vec![];
                for row in &rows {
                    if down.last().is_none_or(|last| at(row).y > at(last).y + 2.0) {
                        down.push(row.clone());
                    }
                }
                let spots: Vec<Spot> = down.iter().cloned().map(Spot::Row).collect();
                let there = hand.then(begin, glide, way, words.clone());
                let line: Vec<Pos2> = spots.iter().map(|s| places.find(s)).collect();
                let all = length(&line);
                let long = match down.len() {
                    1 => 0.0,
                    n => {
                        let far = f64::from(all) / 700.0;
                        (0.35 + 0.09 * n as f64).max(far).min(left - 0.6)
                    }
                };
                for row in rows {
                    let i = down.iter().rposition(|d| at(d).y < at(&row).y + 2.0);
                    let i = i.unwrap_or(0);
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
        for s in parts.iter().filter(|s| fresh(&s.key) && !is_void(c, s)) {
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

/// The character as it usually stands, in the window.
fn figure(c: &Character, place: Place) -> Rect {
    let [a, b] = stage::usual(c).map(|p| place.posed(kurbo::Vec2::new(p[0].into(), p[1].into())));
    Rect::from_two_pos(a, b)
}

/// The place beside it where the agent rests.
fn beside(figure: Rect) -> Pos2 {
    pos2(figure.right() + 30.0, figure.top() + figure.height() * 0.3)
}

/// How far what is in both lies from where it was. Nothing if it lies there still.
fn apart(
    parts: &[Section],
    frame: &Frame,
    gone: &[Section],
    last: &Frame,
) -> Vec<(Key, usize, Vec<Vec2>)> {
    let nth = |all: &[Section], i: usize| all[..i].iter().filter(|s| s.key == all[i].key).count();
    let mut out = vec![];
    for (i, s) in parts.iter().enumerate() {
        let n = nth(parts, i);
        let Some(was) = gone.iter().filter(|g| g.key == s.key).nth(n) else {
            continue;
        };
        if was.points[1] != s.points[1] || was.line != s.line {
            continue;
        }
        let both = points(last, was).zip(points(frame, s));
        let by: Vec<Vec2> = both.map(|(a, b)| vec2(a[0] - b[0], a[1] - b[1])).collect();
        if by.iter().any(|v| v.length_sq() > 1e-4) {
            out.push((s.key.clone(), n, by));
        }
    }
    out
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
                    group: b.group,
                    first: (first + from - corner) as u32,
                    count: (end - from) as u32,
                });
            }
        }
    }
}

impl Places {
    /// The way to a spot and how long it takes: straight with a swing, or around the character.
    fn way(&self, from: Pos2, to: Spot, swing: f32) -> (Way, f64) {
        let at = self.find(&to);
        let steps = (1..20).map(|i| from.lerp(at, i as f32 / 20.0));
        let wall = self.figure.expand(8.0);
        // Where it begins or ends within the character there is no way around it.
        let free = !wall.contains(at) && steps.clone().any(|p| wall.contains(p));
        match free {
            true => (Way::Round(to), pace(length(&self.round(from, at))) + 0.15),
            false => (Way::Glide(to, swing), pace(from.distance(at))),
        }
    }

    /// Over the head of the character, or below its feet if it goes down to the timeline.
    fn round(&self, from: Pos2, to: Pos2) -> Vec<Pos2> {
        let wall = self.figure.expand2(vec2(26.0, 30.0));
        let low = from.y.max(to.y) > self.figure.bottom();
        let y = match low {
            true => wall.bottom().min(self.sky.bottom() - 14.0),
            false => wall.top().max(self.sky.top() + 14.0),
        };
        let mut corners = vec![from];
        let mut sides = [pos2(wall.left(), y), pos2(wall.right(), y)];
        if from.x > to.x {
            sides.reverse();
        }
        for side in sides {
            // A corner that lies behind it would lead back.
            let (a, b) = (from.x.min(to.x), from.x.max(to.x));
            corners.push(pos2(side.x.clamp(a, b), y));
        }
        corners.push(to);
        let mut out = vec![from];
        for [a, b, c] in corners.array_windows() {
            let near = |to: Pos2| *b + (to - *b).normalized() * (b.distance(to) / 2.0).min(90.0);
            let (a, c) = (near(*a), near(*c));
            out.extend((0..=12).map(|i| {
                let t = i as f32 / 12.0;
                a.lerp(*b, t).lerp(b.lerp(c, t), t)
            }));
        }
        out.push(to);
        out
    }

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
            Spot::Point(name) => self.points.get(name).copied(),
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
            Way::Glide(to, _) | Way::Round(to) => return places.find(to),
            Way::Trace(d) => return places.find(&Spot::Ring(*d)),
            Way::Pass(spots) => return places.find(spots.last().expect("never empty")),
            Way::Visit(spots) => return places.find(&spots.last().expect("never empty").0),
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
        Way::Round(to) => {
            let line = places.round(from, places.find(to));
            *cut(&line, ease(part) as f32).last().expect("never empty")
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
            let n = spots.iter().rposition(|s| s.1 <= part).unwrap_or(0);
            let (here, from) = &spots[n];
            let (next, to) = &spots[(n + 1).min(spots.len() - 1)];
            let k = if to > from {
                (part - from) / (to - from)
            } else {
                1.0
            };
            // It slows down at each, and does not stop.
            places.find(here).lerp(places.find(next), even(k) as f32)
        }
    };
    here + sway(hand, i, t)
}

/// How much it rests at a second, from 0 to 1: it settles slowly and is off again at once.
fn resting(hand: &Hand, i: usize, t: f64) -> f64 {
    let calm = |leg: &Leg| match leg.way {
        Way::Rest => {
            ease((t.min(leg.end) - leg.start - 0.2) / 1.4) * (1.0 - ease((t - leg.end) / 0.5))
        }
        _ => 0.0,
    };
    calm(&hand.legs[i]) + if i > 0 { calm(&hand.legs[i - 1]) } else { 0.0 }
}

/// While it rests it moves a little and slowly, so that one sees that the agent is still at work.
fn sway(hand: &Hand, i: usize, t: f64) -> Vec2 {
    let much = resting(hand, i, t);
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

/// The bone whose movement in a clip has changed most.
fn furthest(
    old: &Character,
    before: usize,
    c: &Character,
    clip: usize,
    channels: &BTreeSet<String>,
) -> Option<usize> {
    const MOMENTS: usize = 24;
    let one = |n: usize| {
        let own = &c.channels[n];
        let bone = bone_of(c, own.slot)?;
        let was = old.channels.iter().position(|x| x.name == own.name)?;
        let far = (0..=MOMENTS).map(|k| {
            let t = c.clips[clip].length * k as f64 / MOMENTS as f64;
            let [a, b] = [old.value(before, was, t), c.value(clip, n, t)];
            (a[0] - b[0]).abs().max((a[1] - b[1]).abs())
        });
        Some((far.fold(0.0, f64::max), bone))
    };
    let own = (0..c.channels.len()).filter(|n| channels.contains(&c.channels[*n].name));
    let most = own.filter_map(one).max_by(|a, b| a.0.total_cmp(&b.0));
    most.filter(|m| m.0 > 0.0).map(|m| m.1)
}

/// What a channel moves, if that is a bone or a foot.
fn bone_of(c: &Character, slot: Slot) -> Option<usize> {
    match slot {
        Slot::Bone(i, _) => Some(i),
        Slot::Foot(leg, _) => Some(c.legs[leg].bones[2]),
        Slot::Face(_) | Slot::Part(_) | Slot::Fade(_) => None,
    }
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
    fn most(&self, c: &Character, channels: &BTreeSet<String>) -> Option<usize> {
        let touched = c.channels.iter().filter(|x| channels.contains(&x.name));
        let bones = touched.filter_map(|x| bone_of(c, x.slot));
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
            home: pos2(780.0, 300.0),
            figure: Rect::from_min_max(pos2(560.0, 200.0), pos2(750.0, 600.0)),
            ready: true,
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
        // The character stands between, and is gone round.
        let wall = places().figure;
        assert!(
            slow.iter().all(|at| !wall.contains(*at)),
            "it crosses the character"
        );
        let row = slow.iter().any(|at| at.distance(pos2(230.0, 120.0)) < 1.0);
        assert!(row, "it was at the row of the clip that was looked at");
    }

    /// The clock of a show, picture by picture at 60 a second, and what is asked at each.
    fn watch<T>(show: &mut Show, seconds: f64, mut ask: impl FnMut(&mut Show) -> T) -> Vec<T> {
        let pictures = (seconds * 60.0) as usize;
        (0..pictures)
            .map(|_| {
                show.pass(1.0 / 60.0);
                ask(show)
            })
            .collect()
    }

    /// A pointer that goes a long way to a bone, and rests there.
    fn to_a_bone(calm: bool) -> Show {
        let mut show = Show {
            places: places(),
            calm,
            ..Show::default()
        };
        show.places.bones = vec![pos2(1100.0, 600.0)];
        let mut hand = Hand::new(0.0, Spot::At(pos2(300.0, 100.0)), 2);
        hand.then(
            0.0,
            0.8,
            Way::Glide(Spot::Bone(0), 30.0),
            Some("moves arm".into()),
        );
        hand.rest(0.8);
        show.hands.push(hand);
        show
    }

    #[test]
    fn a_tag_springs_in_and_shrinks_away() {
        let mut show = Show {
            places: places(),
            ..Show::default()
        };
        show.follow(Some(("Agent".into(), "thinks".into())));
        let pop = |show: &mut Show| show.pointers().first().map(|p| p.pop);
        let coming = watch(&mut show, 1.0, pop);
        let coming: Vec<f32> = coming.into_iter().flatten().collect();
        assert!(coming[0] < 0.6, "it begins small: {}", coming[0]);
        let most = coming.iter().copied().fold(0.0, f32::max);
        assert!(
            most > 1.02 && most < 1.1,
            "it goes a little beyond its size: {most}"
        );
        assert!((coming.last().unwrap() - 1.0).abs() < 0.01, "and settles");
        show.follow(None);
        let going: Vec<f32> = watch(&mut show, 1.5, pop).into_iter().flatten().collect();
        assert!(going.last().unwrap() < &0.8, "it shrinks before it is gone");
        assert!(show.pointers().is_empty());

        // Where the system asks for less motion, it only fades, as it did before.
        let mut show = Show {
            places: places(),
            calm: true,
            ..Show::default()
        };
        show.follow(Some(("Agent".into(), "thinks".into())));
        let all = watch(&mut show, 1.0, |s| {
            s.pointers().first().map(|p| (p.pop, p.size))
        });
        assert!(all.into_iter().flatten().all(|p| p == (1.0, 1.0)));
    }

    #[test]
    fn a_ring_where_it_touches_a_bone() {
        let mut show = to_a_bone(false);
        let rings = watch(&mut show, 2.0, |s| s.ripples());
        let at = |i: usize| &rings[i];
        // It arrives at 0.8 s, and the tip at 0.86 s.
        assert!((0..50).all(|i| at(i).is_empty()), "none before it is there");
        let first = rings.iter().position(|r| !r.is_empty()).unwrap();
        assert!((51..=53).contains(&first), "it begins at picture {first}");
        let ring = &at(first)[0];
        assert_eq!((ring.at, ring.tint), (pos2(1100.0, 600.0), 2));
        let ages: Vec<f32> = rings.iter().flat_map(|r| r.iter().map(|r| r.age)).collect();
        assert!(
            ages.array_windows().all(|[a, b]| b > a),
            "it grows old evenly"
        );
        assert!(rings.last().unwrap().is_empty(), "and is gone");
        let mut show = to_a_bone(true);
        assert!(
            watch(&mut show, 2.0, |s| s.ripples())
                .iter()
                .all(Vec::is_empty)
        );
    }

    #[test]
    fn a_long_way_leaves_a_short_trail() {
        let mut show = to_a_bone(false);
        let trails = watch(&mut show, 2.5, |s| {
            let p = s.pointers().remove(0);
            (p.tip, p.trail)
        });
        let much: Vec<f32> = trails.iter().map(|t| t.1.1).collect();
        let most = much.iter().copied().fold(0.0, f32::max);
        assert!(most > 0.9, "it is seen in the middle of the way: {most}");
        assert!(
            much[0] == 0.0 && *much.last().unwrap() == 0.0,
            "and not where it rests"
        );
        // It comes and goes over several pictures.
        assert!(much.array_windows().all(|[a, b]| (b - a).abs() < 0.25));
        for (tip, (line, much)) in &trails {
            if *much > 0.0 {
                assert_eq!(line[0], *tip, "it begins at the tip");
                let back = (*tip - line[line.len() - 1]).length();
                assert!(back > 10.0 && back < 64.5, "short: {back}");
            }
        }
        let mut show = to_a_bone(true);
        let calm = watch(&mut show, 2.5, |s| s.pointers().remove(0).trail);
        assert!(calm.iter().all(|t| t.0.is_empty() && t.1 == 0.0));
    }

    #[test]
    fn breathes_while_it_rests() {
        let mut show = to_a_bone(false);
        let sizes = watch(&mut show, 6.0, |s| s.pointers()[0].size);
        let late = &sizes[240..];
        let [low, high] = [f32::min, f32::max].map(|f| late.iter().copied().fold(late[0], f));
        assert!(high - low > 0.05 && high - low < 0.15, "{low} to {high}");
        // Once it has sprung in, it changes softly.
        assert!(
            sizes[60..]
                .array_windows()
                .all(|[a, b]| (b - a).abs() < 0.01)
        );
    }

    #[test]
    fn names_a_part_as_one_says_it() {
        assert_eq!(spoken("arm_near"), "near arm");
        assert_eq!(spoken("mouth_open"), "mouth open");
        assert_eq!(spoken("cap"), "cap");
    }

    #[test]
    fn counts_as_the_heading_of_the_list_does() {
        assert_eq!(some(18, 18, "bone"), "18 bones");
        assert_eq!(some(8, 16, "move"), "8 of 16 moves");
    }
}
