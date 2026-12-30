//! The points of a shape under the hand: choosing and pulling them, the pen that sets one after the other, and the
//! pencil. While something is pulled only the shape itself is read again, and the text is written when the hand lets go.

use bonekit_core::points::{Curve, Node, Place, Ring, Side, rounded};
use bonekit_core::{Lines, Scene, edit};
use eframe::egui::{self, Color32, CursorIcon, Key, Modifiers, Pos2, Rect, Shape, Stroke, Ui};
use kurbo::{Affine, Point};

use super::stand::Step;
use super::{
    Drag, Draw, NEAR, Picture, Tool, Way, flat, free_name, name_of, pencil, plain, straight, tag,
};
use crate::document::Document;
use crate::look::{self, ACCENT, ACCENT_LIGHT, SOFT};
use crate::paint::Painter;

/// The whole drawing: a copy of a shape may look different after its points have moved, but the character has to hold.
pub(super) const ANY: &[usize] = &[0];
/// Points of the window around a point or a handle within which it is taken.
const TAKE: f32 = 8.0;
/// Shorter than this on the screen, a pull at the pen is a trembling click.
const LEAST: f64 = 3.0;

/// The points of the one shape in hand.
pub struct Held {
    one: usize,
    revision: u64,
    /// In the shape's own coordinates.
    pub curve: Curve,
    pub picked: Vec<Place>,
    /// How many other places show this shape too.
    pub used: usize,
}

impl Held {
    /// The numbers of the elements have changed.
    pub fn follow(&mut self, find: impl Fn(usize) -> Option<usize>) {
        self.one = find(self.one).unwrap_or(0);
    }
}

/// A line that the pen has begun.
pub struct Nib {
    /// Where it begins, in the drawing. Nothing is in the file before there is a second point.
    first: Node,
    /// Its name in the file since then.
    name: Option<String>,
    /// The handle with which the line goes on after each point, in the drawing. The end of a line has none in the file.
    outs: Vec<Option<Point>>,
    /// The pen has made this shape, so it says what it looks like when it is closed.
    new: bool,
}

/// One press of the pen, in the drawing.
#[derive(Clone, Copy)]
pub struct Press {
    at: Point,
    before: Option<Point>,
    out: Option<Point>,
    /// On the first point, which closes the line.
    closes: bool,
    /// On the last point, which takes its handle away.
    again: bool,
}

impl Press {
    pub fn pull(&mut self, to: Point, scale: f64, shift: bool, alt: bool) {
        if self.at.distance(to) * scale < LEAST {
            self.out = None;
            if !alt {
                self.before = None;
            }
            return;
        }
        let to = match shift {
            true => straight(self.at, to, 1e-3),
            false => to,
        };
        let to = rounded(to, scale);
        self.out = Some(to);
        // With Alt the side that is there already stays, and the line goes on around a corner.
        if !alt {
            self.before = Some(self.at + (self.at - to));
        }
    }
}

/// What a pull at points began with.
pub struct Pull {
    what: What,
    from: Point,
    before: Curve,
    sketch: Option<Sketch>,
}

enum What {
    Nodes,
    Handle {
        place: Place,
        side: Side,
        /// The other handle turns with it.
        turns: bool,
    },
    /// A frame that picks all in it. These were picked before.
    Frame(Vec<Place>),
}

/// The shape alone, or the part around it with its dark line, as a small drawing that is quickly read again.
pub(super) struct Sketch {
    pub text: String,
    lines: Option<Lines>,
    /// The shape in it.
    pub one: usize,
    /// The element of the drawing that all of it is.
    root: usize,
    /// How it stands, against the numbers in the file.
    by: Affine,
}

/// What comes before the chosen elements in a copy: `<svg>` and the group around.
const AHEAD: usize = 2;

impl Sketch {
    pub fn of(document: &Document, scene: &Scene, one: usize, by: Affine) -> Option<Sketch> {
        let lines = (!document.is_drawing()).then(|| Lines::of(&document.text));
        // A dark line runs around all of a part.
        let mut root = one;
        let mut at = one;
        while at != 0 {
            if scene.elements[at].line.is_some() {
                root = at;
            }
            at = scene.elements[at].up;
        }
        loop {
            let text = edit::copy(&document.drawing, &[root]).ok()?;
            let small = Scene::read(&text, lines.as_ref()).ok()?;
            let inner = AHEAD + one - root;
            // What a group around it does, such as making it lighter, needs that group too.
            let same = small
                .elements
                .get(inner)
                .is_some_and(|e| e.looks == scene.elements[one].looks);
            if same {
                return Some(Sketch {
                    text,
                    lines,
                    one: inner,
                    root,
                    by,
                });
            }
            root = scene.elements[root].up;
            if root == 0 {
                return None;
            }
        }
    }

    /// Reads it with another text, which has the same elements.
    pub fn read(&self, text: Result<String, String>) -> Option<Scene> {
        let mut scene = Scene::read(&text.ok()?, self.lines.as_ref()).ok()?;
        if self.by != Affine::IDENTITY {
            scene.stand(&[(AHEAD, self.by)]);
        }
        Some(scene)
    }
}

/// How much larger one unit of the shape is on the screen.
fn scale_of(to: Affine, way: Way) -> f64 {
    to.determinant().abs().sqrt() * f64::from(way.scale)
}

impl Draw {
    /// The element whose points are worked on.
    fn pointed_at(&self) -> Option<usize> {
        let scene = self.scene.as_ref()?;
        match (self.tool, &self.chosen[..]) {
            (Tool::Points, [one]) if !scene.elements[*one].is_group() => Some(*one),
            (Tool::Pen, _) => self.pen_line(scene),
            _ => None,
        }
    }

    /// The line of the pen, if it is in the file by now.
    pub(super) fn pen_line(&self, scene: &Scene) -> Option<usize> {
        let name = self.nib.as_ref()?.name.as_ref()?;
        (1..scene.elements.len()).find(|i| scene.elements[*i].id.as_ref() == Some(name))
    }

    /// Reads the points of what is chosen, if they are not those of the drawing as it is.
    pub fn hold_points(&mut self, document: &Document, now: f64) {
        if self.drag.is_some() {
            return;
        }
        let Some(one) = self.pointed_at() else {
            self.held = None;
            return;
        };
        let revision = document.revision;
        let old = self.held.take();
        if let Some(held) = old.as_ref().filter(|h| h.one == one)
            && held.revision == revision
        {
            self.held = old;
            return;
        }
        match edit::curve(&document.drawing, one) {
            Ok(curve) => {
                let mut picked = old.filter(|h| h.one == one).map_or(vec![], |h| h.picked);
                picked.retain(|p| curve.node(*p).is_some());
                self.held = Some(Held {
                    one,
                    revision,
                    curve,
                    picked,
                    used: edit::used(&document.drawing, one),
                });
            }
            Err(why) => {
                self.choose_tool(Tool::Select);
                self.say(&why, now);
            }
        }
        // Undone as far as its first point, or closed by a redo.
        let closed = |c: &Curve| c.rings.first().is_none_or(|r| r.closed);
        if self.tool == Tool::Pen && self.held.as_ref().is_some_and(|h| closed(&h.curve)) {
            self.nib = None;
            self.held = None;
        }
    }

    /// From the shape in hand to the drawing.
    fn held_to(&self) -> Affine {
        let one = self.held.as_ref().map(|h| h.one);
        let e = one.and_then(|i| self.scene.as_ref()?.elements.get(i));
        e.map_or(Affine::IDENTITY, |e| e.to())
    }

    /// The handles that are seen: those of the picked points, and those that lead to them.
    fn handles(&self) -> Vec<(Place, Side, Point)> {
        let Some(held) = &self.held else {
            return vec![];
        };
        let picked = |r: usize, i: usize| held.picked.contains(&(r, i));
        let mut out = vec![];
        for (r, i) in held.curve.places() {
            let ring = &held.curve.rings[r];
            let count = ring.nodes.len();
            let node = &ring.nodes[i];
            for side in [Side::Before, Side::After] {
                let beside = match side {
                    Side::Before => (i + count - 1) % count,
                    Side::After => (i + 1) % count,
                };
                if let Some(at) = node
                    .handle(side)
                    .filter(|_| picked(r, i) || picked(r, beside))
                {
                    out.push(((r, i), side, at));
                }
            }
        }
        out
    }

    fn node_at(&self, at: Pos2, way: Way) -> Option<Place> {
        let (held, to) = (self.held.as_ref()?, self.held_to());
        let far = |p: &Place| {
            let node = held.curve.node(*p).expect("one of its places");
            way.at(to * node.at).distance(at)
        };
        let all = held.curve.places().map(|p| (p, far(&p)));
        let near = all.filter(|(_, far)| *far <= TAKE);
        near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|n| n.0)
    }

    fn handle_at(&self, at: Pos2, way: Way) -> Option<(Place, Side)> {
        let to = self.held_to();
        let all = self.handles().into_iter();
        let near = all.map(|(place, side, p)| (place, side, way.at(to * p).distance(at)));
        let near = near.filter(|n| n.2 <= TAKE);
        near.min_by(|a, b| a.2.total_cmp(&b.2)).map(|n| (n.0, n.1))
    }

    /// The place on the line under the pointer: which line, which piece, and how far along.
    fn line_at(&self, at: Pos2, way: Way) -> Option<(usize, usize, f64)> {
        let (held, to) = (self.held.as_ref()?, self.held_to());
        let (ring, piece, t, _) = held.curve.nearest(to.inverse() * way.back(at))?;
        let there = to * kurbo::ParamCurve::eval(&held.curve.rings[ring].piece(piece), t);
        (way.at(there).distance(at) <= NEAR as f32 + 2.0).then_some((ring, piece, t))
    }

    pub fn point_cursor(&self, at: Pos2, way: Way) -> CursorIcon {
        if self.node_at(at, way).is_some() || self.handle_at(at, way).is_some() {
            CursorIcon::Move
        } else if self.line_at(at, way).is_some() {
            CursorIcon::Copy
        } else {
            CursorIcon::Default
        }
    }

    pub(super) fn begin_points(
        &mut self,
        scene: &Scene,
        document: &Document,
        from: Pos2,
        way: Way,
        shift: bool,
        now: f64,
    ) -> Drag {
        let at = way.back(from);
        let node = self.node_at(from, way);
        // A handle that lies on its point is not in the way of the point.
        let handle = self.handle_at(from, way).filter(|_| node.is_none());
        let line = self.line_at(from, way);
        let sketch = |held: &Held, by: &[Affine]| {
            let by = by.get(held.one).copied().unwrap_or(Affine::IDENTITY);
            Sketch::of(document, scene, held.one, by)
        };
        if let Some(held) = &mut self.held {
            let before = held.curve.clone();
            let what = if let Some(place) = node {
                pick(&mut held.picked, place, shift, true);
                Some(What::Nodes)
            } else if let Some((place, side)) = handle {
                let turns = held.curve.node(place).is_some_and(Node::is_smooth);
                Some(What::Handle { place, side, turns })
            } else if let Some((ring, piece, t)) = line {
                let new = held.curve.add(ring, piece, t);
                held.picked = vec![new];
                Some(What::Nodes)
            } else {
                None
            };
            if let Some(what) = what {
                return Drag::Points(Pull {
                    what,
                    from: at,
                    before,
                    sketch: sketch(held, &self.moved_by),
                });
            }
        }
        // Another shape, or a frame around some points.
        let near = NEAR / f64::from(way.scale);
        if let Some((leaf, again)) = self.under(scene, at, near)
            && self.held.as_ref().is_none_or(|h| h.one != leaf)
        {
            self.choose_leaf(scene, leaf, again, now);
            return Drag::Nothing;
        }
        let Some(held) = &mut self.held else {
            return Drag::Nothing;
        };
        if !shift {
            held.picked.clear();
        }
        Drag::Points(Pull {
            what: What::Frame(held.picked.clone()),
            from: at,
            before: held.curve.clone(),
            sketch: None,
        })
    }

    fn choose_leaf(&mut self, scene: &Scene, leaf: usize, again: bool, now: f64) {
        if self.has_agent(scene, leaf).is_some() {
            return self.ask.refuse(now);
        }
        self.inside = scene.elements[leaf].up;
        self.chosen = vec![leaf];
        self.held = None;
        if again {
            self.say(super::TWICE, now);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn click_points(
        &mut self,
        scene: &Scene,
        document: &mut Document,
        painter: &Painter,
        at: Pos2,
        way: Way,
        [shift, twice]: [bool; 2],
        now: f64,
    ) {
        if let Some(place) = self.node_at(at, way) {
            if twice {
                let smooth = self.held.as_ref().and_then(|h| h.curve.node(place));
                let smooth = smooth.is_some_and(|n| n.before.is_none() && n.after.is_none());
                return self.make_points(document, painter, &[place], smooth, now);
            }
            if let Some(held) = &mut self.held {
                pick(&mut held.picked, place, shift, false);
            }
            return;
        }
        if self.handle_at(at, way).is_some() {
            return;
        }
        if let Some((ring, piece, t)) = self.line_at(at, way)
            && let Some(held) = &mut self.held
        {
            let mut curve = held.curve.clone();
            held.picked = vec![curve.add(ring, piece, t)];
            return self.write_points(document, painter, curve, now);
        }
        let near = NEAR / f64::from(way.scale);
        match self.under(scene, way.back(at), near) {
            Some((leaf, again)) if self.held.as_ref().is_none_or(|h| h.one != leaf) => {
                self.choose_leaf(scene, leaf, again, now);
            }
            Some(_) => {
                if let Some(held) = self.held.as_mut().filter(|_| !shift) {
                    held.picked.clear();
                }
            }
            None => {
                self.chosen.clear();
                self.held = None;
                self.inside = 0;
            }
        }
    }

    /// Makes points smooth or sharp, as one step.
    pub fn make_points(
        &mut self,
        document: &mut Document,
        painter: &Painter,
        places: &[Place],
        smooth: bool,
        now: f64,
    ) {
        let Some(held) = &self.held else { return };
        let mut curve = held.curve.clone();
        for place in places {
            match smooth {
                true => curve.smooth(*place),
                false => curve.sharpen(*place),
            }
        }
        self.write_points(document, painter, curve, now);
    }

    /// Writes the points down as one step.
    fn write_points(&mut self, document: &mut Document, painter: &Painter, curve: Curve, now: f64) {
        let Some(held) = &self.held else { return };
        let (one, picked) = (held.one, held.picked.clone());
        let kind = |draw: &Draw| {
            let e = draw.scene.as_ref().and_then(|s| s.elements.get(one));
            e.map(|e| (e.kind.clone(), draw.scene.as_ref().map(|s| name_of(s, one))))
        };
        let before = kind(self);
        document.end_gesture();
        let new = edit::reshape(&document.drawing, one, &curve);
        let written = self.put(document, new, Some(ANY), now);
        document.end_gesture();
        self.held = None;
        self.refresh(document, painter);
        self.hold_points(document, now);
        if let Some(held) = &mut self.held {
            held.picked = picked;
            held.picked.retain(|p| held.curve.node(*p).is_some());
        }
        let after = kind(self);
        if let (true, Some((was, name)), Some((is, _))) = (written, before, after)
            && was != "path"
            && is == "path"
            && !self.said_path
        {
            self.said_path = true;
            let was = match &was[..] {
                "rect" => "a rectangle",
                "ellipse" => "an ellipse",
                "circle" => "a circle",
                "polygon" => "a polygon",
                _ => "a line",
            };
            let name = name.unwrap_or_default();
            self.say(
                &format!("\"{name}\" was {was} and is a free shape from now on, because its points were changed"),
                now,
            );
        }
    }

    /// Follows the pointer with what was taken at the points.
    pub fn pull_points(&mut self, at: Pos2, way: Way, shift: bool, alt: bool) {
        let to = self.held_to();
        let (Some(Drag::Points(pull)), Some(held)) = (&mut self.drag, &mut self.held) else {
            return;
        };
        let here = way.back(at);
        let (back, scale) = (to.inverse(), scale_of(to, way));
        match &pull.what {
            What::Nodes => {
                let mut by = here - pull.from;
                if shift {
                    match by.x.abs() > by.y.abs() {
                        true => by.y = 0.0,
                        false => by.x = 0.0,
                    }
                }
                let mut curve = pull.before.clone();
                // One that was just put on the line is not in the line as it was.
                if curve.places().count() != held.curve.places().count() {
                    curve = held.curve.clone();
                    pull.before = curve.clone();
                }
                for place in &held.picked {
                    let Some(node) = pull.before.node(*place) else {
                        continue;
                    };
                    curve.put(*place, rounded(back * (to * node.at + by), scale));
                }
                held.curve = curve;
            }
            What::Handle { place, side, turns } => {
                let mut curve = pull.before.clone();
                let node = *curve.node(*place).expect("it was taken");
                let there = match shift {
                    true => straight(to * node.at, here, 1e-3),
                    false => here,
                };
                let there = rounded(back * there, scale);
                curve.put_handle(*place, *side, there, *turns && !alt);
                held.curve = curve;
            }
            What::Frame(before) => {
                let r = Rect::from_two_pos(way.at(pull.from), at);
                let inside = |p: &Place| {
                    let node = held.curve.node(*p).expect("one of its places");
                    r.contains(way.at(to * node.at))
                };
                let mut picked = before.clone();
                let new: Vec<Place> = held.curve.places().filter(inside).collect();
                picked.extend(new.iter().filter(|p| !before.contains(p)));
                held.picked = picked;
            }
        }
    }

    pub fn points_go(&mut self, document: &mut Document, painter: &Painter, pull: Pull, now: f64) {
        if matches!(pull.what, What::Frame(_)) {
            return;
        }
        if let Some(curve) = self.held.as_ref().map(|h| h.curve.clone()) {
            self.write_points(document, painter, curve, now);
        }
    }

    /// The whole drawing with the shape as it is pulled now.
    pub(super) fn pulled_picture(&self, painter: &Painter) -> Option<Picture> {
        let Some(Drag::Points(pull)) = &self.drag else {
            return None;
        };
        let (held, sketch) = (self.held.as_ref()?, pull.sketch.as_ref()?);
        let small = sketch.read(edit::reshape(&sketch.text, sketch.one, &held.curve))?;
        self.with_sketch(painter, &small, sketch)
    }

    /// The whole drawing with a part of it as it was just read.
    pub(super) fn with_sketch(
        &self,
        painter: &Painter,
        small: &Scene,
        sketch: &Sketch,
    ) -> Option<Picture> {
        let scene = self.scene.as_ref()?;
        // Where the agent has written too, its shapes stay in view as long as this one is still the same in both.
        let ahead = self.live.ahead.as_ref().and_then(|a| {
            let root = self.ahead_of(sketch.root)?;
            let same = a.stood.scene.whole(root).len() == scene.whole(sketch.root).len();
            same.then_some((&a.stood.picture, root))
        });
        let (picture, root) = match ahead {
            Some(ahead) => ahead,
            None => (self.picture.as_ref()?, sketch.root),
        };
        Some(picture.with(painter, small, AHEAD, root))
    }

    /// The keys that are about points. True if one of them was pressed.
    pub fn point_keys(
        &mut self,
        ui: &Ui,
        document: &mut Document,
        painter: &Painter,
        now: f64,
    ) -> bool {
        let pressed = |modifiers, key| ui.input_mut(|i| i.consume_key(modifiers, key));
        let typing = ui.memory(|m| m.focused().is_some());
        let gone = |draw: &Draw| {
            (draw.nib.is_some() || draw.tool == Tool::Points)
                && !typing
                && (pressed(Modifiers::NONE, Key::Delete)
                    || pressed(Modifiers::NONE, Key::Backspace))
        };
        self.hold_points(document, now);
        if self.nib.is_some() {
            if pressed(Modifiers::NONE, Key::Escape) || pressed(Modifiers::NONE, Key::Enter) {
                self.nib = None;
                self.held = None;
                return true;
            }
            if gone(self) {
                self.pen_back(document, painter, now);
                return true;
            }
            return false;
        }
        if self.tool == Tool::Select
            && !typing
            && let (Some(scene), [one]) = (&self.scene, &self.chosen[..])
            && !scene.elements[*one].is_group()
            && pressed(Modifiers::NONE, Key::Enter)
        {
            self.choose_tool(Tool::Points);
            return true;
        }
        if self.tool != Tool::Points {
            return false;
        }
        let Some(held) = &mut self.held else {
            return false;
        };
        if pressed(Modifiers::COMMAND, Key::A) {
            held.picked = held.curve.places().collect();
            return true;
        }
        if !held.picked.is_empty() && pressed(Modifiers::NONE, Key::Escape) {
            held.picked.clear();
            return true;
        }
        let picked = held.picked.clone();
        if gone(self) {
            if !picked.is_empty() {
                self.remove_points(document, painter, &picked, now);
            }
            return true;
        }
        if picked.is_empty() || typing {
            return false;
        }
        for (key, x, y) in [
            (Key::ArrowLeft, -1.0, 0.0),
            (Key::ArrowRight, 1.0, 0.0),
            (Key::ArrowUp, 0.0, -1.0),
            (Key::ArrowDown, 0.0, 1.0),
        ] {
            let by = match (
                pressed(Modifiers::SHIFT, key),
                pressed(Modifiers::NONE, key),
            ) {
                (true, _) => 10.0,
                (_, true) => 1.0,
                _ => continue,
            };
            let to = self.held_to();
            let Some(held) = &self.held else { return true };
            let mut curve = held.curve.clone();
            for place in &picked {
                let at = held.curve.node(*place).expect("it is picked").at;
                let there = to.inverse() * (to * at + kurbo::Vec2::new(x * by, y * by));
                curve.put(*place, rounded(there, 1e3));
            }
            self.write_points(document, painter, curve, now);
            return true;
        }
        false
    }

    fn remove_points(
        &mut self,
        document: &mut Document,
        painter: &Painter,
        places: &[Place],
        now: f64,
    ) {
        let Some(held) = &mut self.held else { return };
        let mut curve = held.curve.clone();
        curve.remove(places);
        // Without a line there is no shape.
        if curve.rings.is_empty() {
            return self.remove(document, now);
        }
        held.picked.clear();
        self.write_points(document, painter, curve, now);
    }

    // --- the pen ---

    /// Drops the first point of the pen, which is in no file yet. True if there was one.
    pub fn take_back(&mut self) -> bool {
        let written = self.scene.as_ref().and_then(|s| self.pen_line(s)).is_some();
        self.tool == Tool::Pen && !written && self.nib.take().is_some()
    }

    /// The points of the line that the pen draws, in the drawing.
    fn pen_ring(&self) -> Option<Ring> {
        let nib = self.nib.as_ref()?;
        let mut ring = match self.held.as_ref().filter(|_| self.pointed_at().is_some()) {
            Some(held) => held.curve.moved(self.held_to()).rings.first()?.clone(),
            None => Ring {
                nodes: vec![nib.first],
                closed: false,
            },
        };
        let last = ring.nodes.len() - 1;
        ring.nodes[last].after = nib.outs.get(last).copied().flatten();
        Some(ring)
    }

    /// What the pen would do here.
    pub fn press_pen(&mut self, at: Pos2, way: Way, shift: bool) -> Press {
        let here = way.back(at);
        let scale = f64::from(way.scale);
        let ring = self.pen_ring();
        let near = |p: Point| way.at(p).distance(at) <= TAKE;
        let mut press = Press {
            at: rounded(here, scale),
            before: None,
            out: None,
            closes: false,
            again: false,
        };
        if let Some(ring) = ring {
            let (first, last) = (ring.nodes[0], ring.nodes[ring.nodes.len() - 1]);
            if ring.nodes.len() > 1 && near(first.at) {
                press.at = first.at;
                press.closes = true;
            } else if near(last.at) {
                press.at = last.at;
                press.before = last.before;
                press.again = true;
            } else if shift {
                press.at = straight(last.at, here, 0.01);
            }
        }
        press
    }

    /// Sets the point that was pressed.
    pub fn pen_goes(
        &mut self,
        document: &mut Document,
        painter: &Painter,
        way: Way,
        press: Press,
        now: f64,
    ) {
        if self.nib.is_none() && self.go_on(document, way, press) {
            return;
        }
        let Some(mut ring) = self.pen_ring() else {
            self.held = None;
            self.nib = Some(Nib {
                first: Node::with(press.at, press.before, press.out),
                name: None,
                outs: vec![press.out],
                new: true,
            });
            return;
        };
        let last = ring.nodes.len() - 1;
        let nib = self.nib.as_mut().expect("it has a line");
        if press.again {
            nib.outs.truncate(last);
            nib.outs.push(press.out);
            if last == 0 {
                nib.first = Node::with(press.at, press.before, press.out);
            }
            return;
        }
        if press.closes {
            ring.closed = true;
            ring.nodes[0].before = press.before.or(nib.first.before);
        } else {
            nib.outs.truncate(last + 1);
            nib.outs.push(press.out);
            ring.nodes.push(Node::with(press.at, press.before, None));
        }
        self.write_pen(document, painter, ring, now);
    }

    /// Writes the line of the pen, as one step.
    fn write_pen(&mut self, document: &mut Document, painter: &Painter, ring: Ring, now: f64) {
        let Some(scene) = self.scene.clone() else {
            return;
        };
        let closed = ring.closed;
        let curve = Curve { rings: vec![ring] };
        let one = self.pen_line(&scene);
        let (new, name) = match self.nib.as_ref() {
            Some(nib) => (nib.new, nib.name.clone()),
            None => return,
        };
        let Some(one) = one else {
            let name = name.unwrap_or_else(|| free_name(&scene, "path"));
            if let Some(nib) = &mut self.nib {
                nib.name = Some(name.clone());
            }
            self.add_line(document, painter, &scene, &curve, &name, now);
            self.nib = self.nib.take().filter(|_| !closed);
            return;
        };
        let curve = curve.moved(scene.elements[one].to().inverse());
        document.end_gesture();
        let mut text = edit::reshape(&document.drawing, one, &curve);
        if closed && new {
            let fill = scene.elements[one].stroke.text.clone();
            let looks = [
                ("fill", Some(&fill[..])),
                ("stroke", None),
                ("stroke-width", None),
                ("stroke-linecap", None),
                ("stroke-linejoin", None),
            ];
            text = text.and_then(|t| edit::attributes(&t, one, &looks));
        }
        self.put(document, text, Some(ANY), now);
        document.end_gesture();
        self.refresh(document, painter);
        if closed {
            self.nib = None;
        }
        self.held = None;
        self.hold_points(document, now);
    }

    /// A new open line, which looks like one that was drawn with a pen of the size of the drawing.
    fn add_line(
        &mut self,
        document: &mut Document,
        painter: &Painter,
        scene: &Scene,
        curve: &Curve,
        name: &str,
        now: f64,
    ) {
        let into = self.goes_into(document);
        let back = scene.elements[into].to();
        if back.determinant().abs() < 1e-9 {
            return self.say(
                "The group in hand is pressed flat, so nothing can be drawn in it",
                now,
            );
        }
        let curve = curve.moved(back.inverse());
        let wide = self.line_width(scene) / back.determinant().abs().sqrt();
        let wide = rounded(Point::new(wide, 0.0), 1.0).x.max(0.01);
        let source = format!(
            "<path id=\"{name}\" d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{wide}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
            curve.text(),
            self.fill
        );
        let added = edit::add(&document.drawing, into, &source);
        let lost = !document.is_drawing() && into == Draw::ground_of(document);
        self.add(document, added, painter, now);
        if lost && self.says.is_none() {
            self.say(super::IN_NO_PART, now);
        }
    }

    pub(super) fn line_width(&self, scene: &Scene) -> f64 {
        scene.frame.map_or(512.0, |f| f.width().min(f.height())) / 64.0
    }

    /// Goes on with an open line in hand if one of its ends was pressed.
    fn go_on(&mut self, document: &Document, way: Way, press: Press) -> bool {
        let (Some(scene), [one]) = (self.scene.clone(), &self.chosen[..]) else {
            return false;
        };
        let e = &scene.elements[*one];
        let (Some(name), "path") = (&e.id, &e.kind[..]) else {
            return false;
        };
        let Ok(curve) = edit::curve(&document.drawing, *one) else {
            return false;
        };
        let curve = curve.moved(e.to());
        let [ring] = &curve.rings[..] else {
            return false;
        };
        let last = ring.nodes[ring.nodes.len() - 1];
        if ring.closed || way.at(last.at).distance(way.at(press.at)) > TAKE {
            return false;
        }
        let mut outs = vec![None; ring.nodes.len()];
        outs[ring.nodes.len() - 1] = press.out;
        self.nib = Some(Nib {
            first: ring.nodes[0],
            name: Some(name.clone()),
            outs,
            new: false,
        });
        true
    }

    /// Takes the last point of the pen away.
    fn pen_back(&mut self, document: &mut Document, painter: &Painter, now: f64) {
        let Some(mut ring) = self.pen_ring() else {
            return;
        };
        ring.nodes.pop();
        match ring.nodes.len() {
            0 => self.nib = None,
            1 => {
                // Back to a first point that is in no file.
                if let Some(nib) = &mut self.nib {
                    nib.first = Node::with(ring.nodes[0].at, nib.first.before, nib.outs[0]);
                }
                self.held = None;
                self.remove(document, now);
                self.refresh(document, painter);
            }
            _ => {
                if let Some(last) = ring.nodes.last_mut() {
                    last.after = None;
                }
                self.write_pen(document, painter, ring, now);
            }
        }
    }

    /// The element that the pen shows itself.
    pub(super) fn pen_draws(&self, scene: &Scene) -> Option<usize> {
        self.nib.as_ref().filter(|n| n.new)?;
        self.pen_line(scene)
    }

    /// The line of the pen with what the hand does just now.
    fn pen_now(&self) -> Option<Ring> {
        let mut ring = self.pen_ring()?;
        let last = ring.nodes.len() - 1;
        if let Some(Drag::Pen(press)) = &self.drag {
            if press.closes {
                ring.closed = true;
                ring.nodes[0].before = press.before;
            } else if press.again {
                ring.nodes[last].after = press.out;
            } else {
                ring.nodes
                    .push(Node::with(press.at, press.before, press.out));
            }
        }
        Some(ring)
    }

    /// The shape that would be there if the pen closed it now, as light as something that is not done.
    pub(super) fn pen_picture(&self, painter: &Painter, scene: &Scene) -> Option<Picture> {
        let nib = self.nib.as_ref().filter(|n| n.new)?;
        let mut ring = self.pen_now().filter(|r| r.nodes.len() > 2)?;
        if !ring.closed {
            ring.closed = true;
            ring.nodes[0].before = nib.first.before;
        }
        let one = self.pen_line(scene);
        let fill = one.map_or(&self.fill, |i| &scene.elements[i].stroke.text);
        let curve = Curve { rings: vec![ring] };
        let text = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\"><path d=\"{}\" fill=\"{fill}\" fill-opacity=\"0.55\"/></svg>",
            curve.text()
        );
        let scene = Scene::read(&text, None).ok()?;
        let steps: Vec<Step> = plain(&scene);
        Some(Picture::new(painter, &scene, steps))
    }

    // --- the pencil ---

    pub fn pencil_goes(
        &mut self,
        document: &mut Document,
        painter: &Painter,
        way: Way,
        places: Vec<Pos2>,
        now: f64,
    ) {
        let Some(scene) = self.scene.clone() else {
            return;
        };
        let Some(curve) = pencil::line(&places) else {
            return;
        };
        let scale = f64::from(way.scale);
        let mut curve = curve.moved(way.to_drawing());
        for node in curve.rings.iter_mut().flat_map(|r| &mut r.nodes) {
            *node = Node::with(
                rounded(node.at, scale),
                node.before.map(|p| rounded(p, scale)),
                node.after.map(|p| rounded(p, scale)),
            );
        }
        let name = free_name(&scene, "path");
        let before = self.chosen.clone();
        self.add_line(document, painter, &scene, &curve, &name, now);
        // The next stroke in a character goes where this one went, and not into it.
        if self.chosen == before {
            self.held = None;
        }
    }

    // --- what is seen of all this ---

    /// Paints the points instead of the frame around a shape. False while no tool works on them.
    pub fn frame_points(&self, ui: &Ui, p: &egui::Painter, scene: &Scene, way: Way) -> bool {
        match self.tool {
            Tool::Points => self.show_points(ui, p, scene, way),
            Tool::Pen => self.show_pen(ui, p, way),
            Tool::Pencil => {
                if let Some(Drag::Pencil(line)) = &self.drag {
                    let wide = self.line_width(scene) as f32 * way.scale;
                    let rgb = crate::colours::read(&self.fill).unwrap_or([0x63, 0x5b, 0xff]);
                    let color = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                    p.add(Shape::line(line.clone(), Stroke::new(wide, color)));
                    for end in line.first().into_iter().chain(line.last()) {
                        p.circle_filled(*end, wide / 2.0, color);
                    }
                }
            }
            _ => return false,
        }
        true
    }

    fn show_points(&self, ui: &Ui, p: &egui::Painter, scene: &Scene, way: Way) {
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let Some(held) = &self.held else {
            // What a press would take.
            let at = pointer.filter(|at| self.drag.is_none() && p.clip_rect().contains(*at));
            let near = NEAR / f64::from(way.scale);
            if let Some((leaf, _)) = at.and_then(|at| self.under(scene, way.back(at), near)) {
                for ring in flat(&scene.elements[leaf].path, way) {
                    p.add(Shape::line(ring, Stroke::new(1.0, SOFT)));
                }
            }
            return;
        };
        let to = self.held_to();
        for ring in flat(&(to * held.curve.path()), way) {
            p.add(Shape::line(ring, Stroke::new(1.5, ACCENT_LIGHT)));
        }
        if let Some(Drag::Points(pull)) = &self.drag
            && matches!(pull.what, What::Frame(_))
            && let Some(at) = pointer
        {
            let r = Rect::from_two_pos(way.at(pull.from), at);
            p.rect_filled(r, 0.0, ACCENT_LIGHT.gamma_multiply(0.08));
            let line = Stroke::new(1.0, ACCENT_LIGHT);
            p.rect_stroke(r, 0.0, line, egui::StrokeKind::Inside);
        }
        for (place, _, at) in self.handles() {
            let node = held.curve.node(place).expect("one of its places");
            grip(p, way.at(to * node.at), way.at(to * at));
        }
        for place in held.curve.places() {
            let node = held.curve.node(place).expect("one of its places");
            dot(p, way.at(to * node.at), held.picked.contains(&place));
        }
        // Where a press would put a new one.
        if self.drag.is_none()
            && let Some(at) = pointer
            && self.node_at(at, way).is_none()
            && self.handle_at(at, way).is_none()
            && let Some((ring, piece, t)) = self.line_at(at, way)
        {
            let there = kurbo::ParamCurve::eval(&held.curve.rings[ring].piece(piece), t);
            p.circle(
                way.at(to * there),
                4.0,
                look::white(0.5),
                Stroke::new(1.0, ACCENT),
            );
        }
        if let (
            Some(Drag::Points(Pull {
                what: What::Handle { place, side, .. },
                ..
            })),
            Some(at),
        ) = (&self.drag, pointer)
            && let Some(node) = held.curve.node(*place)
            && let Some(handle) = node.handle(*side)
        {
            tag(p, at, &angle(to * node.at, to * handle));
        }
    }

    fn show_pen(&self, ui: &Ui, p: &egui::Painter, way: Way) {
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let pointer = pointer.filter(|at| p.clip_rect().contains(*at));
        let Some(ring) = self.pen_now() else {
            return;
        };
        let nib = self.nib.as_ref().expect("it has a line");
        let line = Stroke::new(1.5, ACCENT_LIGHT);
        let last = ring.nodes.len() - 1;
        let node = ring.nodes[last];
        let curve = Curve {
            rings: vec![ring.clone()],
        };
        for part in flat(&curve.path(), way) {
            p.add(Shape::line(part, line));
        }
        // The next piece, or the one that would close it while a handle is pulled out.
        let next = match (&self.drag, pointer) {
            (Some(Drag::Pen(press)), _) if !press.closes && last > 1 => {
                Some(Node::with(ring.nodes[0].at, nib.first.before, None))
            }
            (None, Some(at)) => {
                let first = ring.nodes[0];
                let closes = last > 0 && way.at(first.at).distance(at) <= TAKE;
                Some(match closes {
                    true => Node::with(first.at, nib.first.before, None),
                    false => Node::corner(way.back(at)),
                })
            }
            _ => None,
        };
        if let Some(next) = next.filter(|_| !ring.closed) {
            let piece = Curve {
                rings: vec![Ring {
                    nodes: vec![node, next],
                    closed: false,
                }],
            };
            for part in flat(&piece.path(), way) {
                p.extend(Shape::dashed_line(&part, line, 4.0, 4.0));
            }
        }
        for (i, n) in ring.nodes.iter().enumerate() {
            let shown = i == last || (i + 1 == last);
            for handle in [n.before, n.after].into_iter().flatten().filter(|_| shown) {
                grip(p, way.at(n.at), way.at(handle));
            }
        }
        for (i, n) in ring.nodes.iter().enumerate() {
            dot(p, way.at(n.at), i == last);
        }
        let Some(at) = pointer else { return };
        if let Some(Drag::Pen(press)) = &self.drag {
            if let Some(out) = press.out {
                tag(p, at, &angle(press.at, out));
            }
        } else if last > 0 && way.at(ring.nodes[0].at).distance(at) <= TAKE {
            p.circle_stroke(way.at(ring.nodes[0].at), 8.0, line);
        }
    }

    pub fn point_hints(&self) -> &'static [(&'static str, &'static str)] {
        match (self.tool, &self.nib, &self.held) {
            (Tool::Pencil, ..) => &[("Drag", "draw"), ("Click", "dot"), ("Esc", "back")],
            (Tool::Pen, None, _) => &[("Click", "corner"), ("Drag", "curve"), ("Esc", "back")],
            (Tool::Pen, Some(_), None) => &[("Click", "corner"), ("Drag", "curve"), ("Esc", "end")],
            (Tool::Pen, ..) => &[
                ("Click", "corner"),
                ("Drag", "curve"),
                ("First point", "close"),
                ("Enter", "end"),
            ],
            (_, _, None) => &[("Click", "choose a shape"), ("Esc", "back")],
            (_, _, Some(held)) if held.picked.is_empty() => &[
                ("Click", "choose, or a new point on the line"),
                ("Esc", "back"),
            ],
            _ => &[
                ("Double click", "smooth or corner"),
                ("Alt", "one handle alone"),
                ("Delete", "remove"),
            ],
        }
    }

    /// The part "Point" of the numbers.
    pub fn point_numbers(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        y: &mut f32,
        document: &mut Document,
        painter: &Painter,
        now: f64,
    ) {
        let p = ui.painter().with_clip_rect(r);
        // While the pen draws, its last point is the one in hand.
        let ring = self.pen_ring().filter(|_| self.tool == Tool::Pen);
        let (count, picked, on, used) = if let Some(ring) = &ring {
            let last = ring.nodes.len() - 1;
            let node = &ring.nodes[last];
            let smooth = node.is_smooth() || (last == 0 && node.after.is_some());
            (ring.nodes.len(), vec![(0, last)], [smooth, !smooth], 0)
        } else if let Some(held) = self.held.as_ref().filter(|_| self.tool == Tool::Points) {
            // The end of an open line has one handle or none.
            let smooth = |p: &Place| {
                let ring = &held.curve.rings[p.0];
                let end = !ring.closed && (p.1 == 0 || p.1 + 1 == ring.nodes.len());
                let node = &ring.nodes[p.1];
                node.is_smooth() || (end && (node.before.is_some() || node.after.is_some()))
            };
            let any = |what: bool| held.picked.iter().any(|p| smooth(p) == what);
            let on = [any(true) && !any(false), any(false) && !any(true)];
            let count = held.curve.places().count();
            (count, held.picked.clone(), on, held.used)
        } else {
            return;
        };
        let right = match (&picked[..], &self.held) {
            ([], _) => format!("{count}"),
            ([one], Some(held)) if ring.is_none() => {
                let at = held.curve.places().position(|p| p == *one);
                format!("{} of {count}", at.map_or(0, |n| n + 1))
            }
            (all, _) if ring.is_none() => format!("{} chosen of {count}", all.len()),
            _ => format!("{count} of {count}"),
        };
        let name = if picked.len() > 1 || picked.is_empty() {
            "Points"
        } else {
            "Point"
        };
        look::section(&p, r, y, name, "", &right);
        if used > 0 {
            let says = match used {
                1 => "This shape is also used in another place, which changes with it.".into(),
                n => format!("This shape is also used in {n} other places, which change with it."),
            };
            look::note(&p, r, y, &says);
            *y += 4.0;
        }
        if picked.is_empty() {
            let says = "Press a point on the canvas, or pull a frame around several.";
            look::note(&p, r, y, says);
            return look::section_ends(&p, r, y);
        }
        let row = look::row(r, y);
        if let Some(n) = look::two(ui, row, "Shape", ["Smooth", "Corner"], on) {
            let smooth = n == 0;
            if let Some(ring) = ring {
                self.pen_shape(document, painter, ring, smooth, now);
            } else {
                self.make_points(document, painter, &picked, smooth, now);
            }
        }
        look::section_ends(&p, r, y);
    }

    /// Makes the last point of the pen smooth or sharp.
    fn pen_shape(
        &mut self,
        document: &mut Document,
        painter: &Painter,
        ring: Ring,
        smooth: bool,
        now: f64,
    ) {
        let last = ring.nodes.len() - 1;
        let mut curve = Curve { rings: vec![ring] };
        match smooth {
            true => curve.smooth((0, last)),
            false => curve.sharpen((0, last)),
        }
        let node = curve.rings[0].nodes[last];
        let Some(nib) = &mut self.nib else { return };
        let out = match smooth {
            // It goes on as it came.
            true => node.after.or(node.before.map(|b| node.at + (node.at - b))),
            false => None,
        };
        nib.outs.truncate(last);
        nib.outs.push(out);
        if last == 0 {
            nib.first = Node::with(node.at, nib.first.before.filter(|_| smooth), out);
            return;
        }
        curve.rings[0].nodes[last].after = None;
        self.write_pen(document, painter, curve.rings.remove(0), now);
    }

    /// How many points a shape has, for the line below its name.
    pub fn count_points(&self, scene: &Scene, one: usize) -> usize {
        match self.held.as_ref().filter(|h| h.one == one) {
            Some(held) => held.curve.places().count(),
            None => Curve::of(&scene.elements[one].path).places().count(),
        }
    }

    /// Where a point of the shape in hand is in the window, for tests.
    pub fn point_spot(&self, n: usize, sky: Rect) -> Option<Pos2> {
        let held = self.held.as_ref()?;
        let place = held.curve.places().nth(n)?;
        Some(
            self.way(sky)
                .at(self.held_to() * held.curve.node(place)?.at),
        )
    }
}

/// Picks a point, or adds it to the others and takes it away again. One that is picked already stays with the others if
/// they are about to be pulled.
fn pick(picked: &mut Vec<Place>, place: Place, more: bool, pulls: bool) {
    let at = picked.iter().position(|p| *p == place);
    match (more, at) {
        (_, Some(_)) if pulls => {}
        (true, Some(at)) => _ = picked.remove(at),
        (true, None) => picked.push(place),
        _ => *picked = vec![place],
    }
}

fn angle(from: Point, to: Point) -> String {
    let way = to - from;
    let turned = libm::atan2(way.y, way.x).to_degrees();
    format!("{}°", look::figure(turned, 0))
}

/// A handle with the line to its point.
fn grip(p: &egui::Painter, node: Pos2, at: Pos2) {
    p.line_segment([node, at], Stroke::new(1.0, ACCENT_LIGHT));
    p.circle_filled(at, 3.5, ACCENT_LIGHT);
}

fn dot(p: &egui::Painter, at: Pos2, picked: bool) {
    match picked {
        true => p.circle(at, 6.0, ACCENT, Stroke::new(2.0, Color32::WHITE)),
        false => p.circle(at, 4.5, Color32::WHITE, Stroke::new(1.5, look::INK)),
    };
}
