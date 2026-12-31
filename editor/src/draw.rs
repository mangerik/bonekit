//! The drawing worked on by hand: what is chosen in it, the tools, and the picture under them. A change goes into the text
//! of drawing.svg when the hand lets go. While it pulls, only the triangles of what it holds are moved.

use std::ops::Range;
use std::sync::Arc;

use bonekit_core::{Element, Scene, edit};
use bonekit_play::{Batch, Frame, Layer, Vertex};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, Event, Key, Modifiers, PointerButton, Pos2, Rect, Response,
    Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use eframe::wgpu;
use kurbo::{Affine, Point, Shape as _};

use crate::chat::asked::Asks;
use crate::clicks;
use crate::document::Document;
use crate::look::{self, ACCENT, ACCENT_LIGHT, BRIGHT, EDGE, MEDIUM, MUTED, SIZE, SOFT, TEXT};
use crate::paint::{Atlas, Canvas, Painter, View};
use crate::show::Show;
use crate::stage;

mod arrange;
pub mod art;
mod ask;
mod corners;
mod design;
mod layers;
mod letters;
mod live;
mod pencil;
mod points;
mod shades;
pub mod stand;
mod unite;

use design::{Dot, Open, Target};
use layers::Act;
use stand::{Stand, Step};

/// An empty canvas.
pub const BLANK: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\" width=\"512\" height=\"512\">\n</svg>\n";
/// Px of the window from a line within which it is still hit.
const NEAR: f64 = 4.0;
/// Px between the frame and the handle that turns it.
const STALK: f32 = 24.0;
const HANDLE: f32 = 8.0;
const RIM: f32 = 14.0;
/// The first colour of a new shape.
const FIRST: &str = "#635BFF";
/// How long a few words about something that was not done stay, in seconds.
const SAYS: f64 = 7.0;
/// What is said when the second use of a drawing is pressed.
const TWICE: &str = "Drawn once, used twice. This is the one that both are made of";
const IN_NO_PART: &str = "This lies in no part of the character yet, so it is not seen when that moves. Pull it into a group in the layers";
/// Units that a second copy lies beside the first.
const BESIDE: f64 = 10.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Select,
    Points,
    Pen,
    Pencil,
    Rectangle,
    Ellipse,
    Line,
    Polygon,
    Text,
}

/// With its icon and its key.
const TOOLS: [(Tool, &str, &str, Key); 9] = [
    (Tool::Select, "pointer", "Select", Key::V),
    (Tool::Points, "spline", "Points", Key::A),
    (Tool::Pen, "pen-tool", "Pen", Key::P),
    (Tool::Pencil, "pencil", "Pencil", Key::N),
    (Tool::Rectangle, "square", "Rectangle", Key::R),
    (Tool::Ellipse, "circle", "Ellipse", Key::O),
    (Tool::Line, "slash", "Line", Key::L),
    (Tool::Polygon, "hexagon", "Polygon", Key::G),
    (Tool::Text, "type", "Text", Key::T),
];

/// From the drawing to the window.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Way {
    corner: Vec2,
    scale: f32,
}

impl Way {
    pub fn at(self, p: Point) -> Pos2 {
        (vec2(p.x as f32, p.y as f32) * self.scale + self.corner).to_pos2()
    }

    fn back(self, at: Pos2) -> Point {
        let p = (at.to_vec2() - self.corner) / self.scale;
        Point::new(p.x.into(), p.y.into())
    }

    fn to_drawing(self) -> Affine {
        let scale = f64::from(self.scale);
        Affine::scale(1.0 / scale)
            * Affine::translate((-f64::from(self.corner.x), -f64::from(self.corner.y)))
    }

    /// The step in which the hand moves things, so that the numbers in the file stay short: whole units, and finer ones
    /// where the view is near.
    fn grain(self) -> f64 {
        let mut grain = 1.0;
        while grain * f64::from(self.scale) > 8.0 {
            grain /= 10.0;
        }
        grain
    }
}

fn round(p: Point, grain: f64) -> Point {
    let one = |n: f64| (n / grain).round() * grain;
    Point::new(one(p.x), one(p.y))
}

/// The box around what is chosen. That of one shape turns with it.
#[derive(Clone, Copy, Debug)]
pub struct Hold {
    /// From the box to the drawing.
    pub to: Affine,
    pub size: kurbo::Rect,
}

impl Hold {
    pub fn corners(&self) -> [Point; 4] {
        let r = self.size;
        [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)].map(|p| self.to * Point::from(p))
    }

    pub fn middle(&self) -> Point {
        self.to * self.size.center()
    }

    /// Its two sides as they are in the drawing.
    pub fn sides(&self) -> [f64; 2] {
        let [a, b, _, d] = self.corners();
        [a.distance(b), a.distance(d)]
    }

    /// In degrees, clockwise as in the file.
    pub fn angle(&self) -> f64 {
        let [a, b, ..] = self.corners();
        let way = b - a;
        libm::atan2(way.y, way.x).to_degrees()
    }

    /// The upright box around it.
    pub fn upright(&self) -> kurbo::Rect {
        let [a, b, c, d] = self.corners();
        kurbo::Rect::from_points(a, b).union(kurbo::Rect::from_points(c, d))
    }

    /// Makes it this much wider and higher from a point of the box, which stays.
    pub fn sized(&self, from: Point, wide: f64, high: f64) -> Affine {
        let by = Affine::translate(from.to_vec2())
            * Affine::scale_non_uniform(wide, high)
            * Affine::translate(-from.to_vec2());
        self.to * by * self.to.inverse()
    }

    pub fn turned(&self, degrees: f64) -> Affine {
        Affine::rotate_about(degrees.to_radians(), self.middle())
    }
}

/// What the hand does just now.
enum Drag {
    View,
    /// Something that cannot be pulled.
    Nothing,
    Move {
        from: Point,
    },
    /// Which side or corner, from -1 to 1 on both axes.
    Size {
        hold: Hold,
        side: [i8; 2],
    },
    Turn {
        hold: Hold,
        from: f64,
    },
    /// One of the two ends of a line.
    End {
        which: usize,
        ends: [Point; 2],
    },
    /// How round the corners are.
    Round(corners::Pull),
    /// One end of a gradient.
    Shade(shades::Pull),
    /// A frame that chooses all that it touches.
    Frame {
        from: Point,
        before: Vec<usize>,
    },
    New {
        from: Point,
        to: Point,
    },
    Points(points::Pull),
    Pen(points::Press),
    /// The places where the pencil was, in the window.
    Pencil(Vec<Pos2>),
}

/// How much of the ground is in the colours of what is only a second use of a drawing.
const QUIET: f64 = 0.22;
/// The same inside an eye, which would look blind with more of it.
const QUIET_EYE: f64 = 0.07;

/// Which tint, and how quiet it is.
type Tint = ([f64; 4], f64);

/// All colours once for each tint, below each other.
fn tinted(colours: &[u8], tints: &[Tint]) -> Vec<u8> {
    let mut all = Vec::with_capacity(colours.len() * tints.len());
    for (tint, quiet) in tints {
        if (*tint, *quiet) == ([1.0; 4], 0.0) {
            all.extend_from_slice(colours);
            continue;
        }
        for pixel in colours.as_chunks::<4>().0 {
            for (k, n) in pixel.iter().enumerate() {
                let mut n = f64::from(*n) * tint[k];
                if k < 3 {
                    n += (90.0 - n) * quiet;
                }
                all.push(n.round().clamp(0.0, 255.0) as u8);
            }
        }
    }
    all
}

/// The drawing as triangles, ready for the graphics card.
struct Picture {
    atlas: Atlas,
    /// The pixels of the atlas, and how wide and high they are.
    colours: Vec<u8>,
    size: [usize; 2],
    tints: Vec<Tint>,
    vertices: Vec<Vertex>,
    /// The points and the corners of each element.
    of: Vec<[Range<usize>; 2]>,
    /// Where in the corners of each the dark line ends that lies behind it.
    inner: Vec<usize>,
    indices: Vec<u32>,
    /// From back to front.
    steps: Vec<Step>,
    /// How far down in the atlas the colours of each step are.
    lower: Vec<f32>,
}

impl Picture {
    fn new(painter: &Painter, scene: &Scene, steps: Vec<Step>) -> Picture {
        let (wide, high, colours) = &scene.atlas;
        let mut tints = vec![([1.0; 4], 0.0)];
        for step in &steps {
            let tint = tint_of(step);
            if !tints.contains(&tint) {
                tints.push(tint);
            }
        }
        // More than a graphics card may hold has the first colours, which is better than none.
        tints.truncate((8192 / (*high).max(1)).max(1));
        let colours = tinted(colours, &tints);
        let size = [*wide, *high * tints.len()];
        let lower = steps.iter().map(|step| {
            let at = tints.iter().position(|t| *t == tint_of(step));
            at.unwrap_or(0) as f32 / tints.len() as f32
        });
        let lower = lower.collect();
        let mut out = Picture {
            atlas: painter.colours(size.map(|n| n as u32), &colours),
            colours,
            size,
            tints,
            vertices: vec![],
            of: vec![],
            inner: vec![],
            indices: vec![],
            lower,
            steps,
        };
        for e in &scene.elements {
            let (of, inner) = out.lay(e, 0.0);
            out.of.push(of);
            out.inner.push(inner);
        }
        out
    }

    /// Puts the triangles of an element at the end. Its colours begin `down` pixels below the top.
    fn lay(&mut self, e: &Element, down: f32) -> ([Range<usize>; 2], usize) {
        let size = self.size.map(|n| n as f32);
        let (first, from) = (self.vertices.len(), self.indices.len());
        let mut inner = from;
        for (n, mesh) in [e.line.as_ref(), Some(&e.mesh)].into_iter().enumerate() {
            if n == 1 {
                inner = self.indices.len();
            }
            let Some(mesh) = mesh else { continue };
            let base = self.vertices.len() as u32;
            let points = mesh.points.iter().zip(&mesh.uv).zip(&mesh.solid);
            self.vertices.extend(points.map(|((p, uv), solid)| Vertex {
                at: p.map(|n| n as f32),
                uv: [uv[0] as f32 / size[0], (uv[1] as f32 + down) / size[1]],
                solid: f32::from(*solid),
            }));
            let corners = mesh.triangles.iter().flatten();
            self.indices.extend(corners.map(|i| base + i));
        }
        let all = [first..self.vertices.len(), from..self.indices.len()];
        (all, inner)
    }

    /// The same with the elements from `first` on as they are in `new`, from its `from` on. Nothing else is read again,
    /// so this is quick enough for every picture of a pull.
    fn with(&self, painter: &Painter, new: &Scene, from: usize, first: usize) -> Picture {
        let (_, more, colours) = &new.atlas;
        let old = self.size[1];
        let mut all = self.colours.clone();
        all.extend(tinted(colours, &self.tints));
        let size = [self.size[0], old + more * self.tints.len()];
        let pressed = old as f32 / size[1] as f32;
        let mut out = Picture {
            atlas: painter.colours(size.map(|n| n as u32), &all),
            colours: vec![],
            size,
            tints: self.tints.clone(),
            vertices: self.vertices.clone(),
            of: self.of.clone(),
            inner: self.inner.clone(),
            indices: self.indices.clone(),
            steps: self.steps.clone(),
            lower: self.lower.iter().map(|n| n * pressed).collect(),
        };
        for v in &mut out.vertices {
            v.uv[1] *= pressed;
        }
        let last = first + (new.elements.len() - from);
        for (n, e) in new.elements[from..].iter().enumerate() {
            (out.of[first + n], out.inner[first + n]) = out.lay(e, old as f32);
        }
        for (step, lower) in out.steps.iter().zip(&mut out.lower) {
            if (first..last).contains(&step.element) {
                let at = self.tints.iter().position(|t| *t == tint_of(step));
                *lower = (at.unwrap_or(0) * more) as f32 / size[1] as f32;
            }
        }
        out
    }

    /// Those elements that `shown` picks, each moved by what `by` says.
    fn frame(&self, shown: impl Fn(usize) -> bool, by: impl Fn(usize) -> Option<Affine>) -> Frame {
        self.part(0..self.steps.len(), shown, by)
    }

    /// The same of only some of its steps, by their numbers.
    fn part(
        &self,
        which: impl Iterator<Item = usize>,
        shown: impl Fn(usize) -> bool,
        by: impl Fn(usize) -> Option<Affine>,
    ) -> Frame {
        let mut frame = Frame::default();
        // Where the points of an element are that stands at its own place, for its line and for what is inside.
        let mut laid: Vec<Option<u32>> = vec![None; self.of.len()];
        for n in which {
            let (step, lower) = (&self.steps[n], &self.lower[n]);
            let i = step.element;
            let [points, corners] = &self.of[i];
            let corners = match step.line {
                true => corners.start..self.inner[i],
                false => self.inner[i]..corners.end,
            };
            if corners.is_empty() || !shown(i) {
                continue;
            }
            let own = step.again.is_none() && *lower == 0.0;
            let base = match laid[i].filter(|_| own) {
                Some(base) => base,
                None => {
                    let base = frame.vertices.len();
                    let points = &self.vertices[points.clone()];
                    frame.vertices.extend_from_slice(points);
                    let new = &mut frame.vertices[base..];
                    if let Some(by) = by(i) {
                        shift(new, by);
                    }
                    if !own {
                        for v in new.iter_mut() {
                            v.uv[1] += lower;
                        }
                        if let Some(again) = step.again {
                            shift(new, again);
                        }
                    }
                    base as u32
                }
            };
            if own {
                laid[i] = Some(base);
            }
            let from = points.start as u32;
            let first = frame.indices.len() as u32;
            let corners = self.indices[corners].iter();
            frame.indices.extend(corners.map(|n| n - from + base));
            let count = frame.indices.len() as u32 - first;
            match frame.batches.last_mut() {
                Some(last) if last.layer == step.layer => last.count += count,
                _ => frame.batches.push(Batch {
                    layer: step.layer,
                    alpha: 1.0,
                    group: None,
                    first,
                    count,
                }),
            }
        }
        frame
    }
}

/// Each other tint has a copy of all colours.
fn tint_of(step: &Step) -> Tint {
    let quiet = match (&step.again, step.layer) {
        (None, _) => 0.0,
        (_, Layer::Body) => QUIET,
        _ => QUIET_EYE,
    };
    (step.tint, quiet)
}

fn shift(vertices: &mut [Vertex], by: Affine) {
    let [a, b, c, d, e, f] = by.as_coeffs().map(|n| n as f32);
    for v in vertices {
        let [x, y] = v.at;
        v.at = [a * x + c * y + e, b * x + d * y + f];
    }
}

/// Every element once, in the order of the file.
fn plain(scene: &Scene) -> Vec<Step> {
    Stand::default().lay(&mut scene.clone()).1
}

/// Where an element is after somebody has changed the drawing: found by its name, or by what the file says about it, or
/// still at its place.
fn found(i: usize, old: (&Scene, &str), new: (&Scene, &str)) -> Option<usize> {
    let e = old.0.elements.get(i)?;
    let there = new.0.elements.get(i);
    if e.id.is_some() {
        if there.is_some_and(|t| t.id == e.id) {
            return Some(i);
        }
        if let Some(at) = new.0.elements.iter().position(|t| t.id == e.id) {
            return Some(at);
        }
    }
    let source = |(scene, text): (&Scene, &'_ str), i: usize| {
        let range = scene.elements[i].range.clone();
        text.get(range).map(String::from)
    };
    let own = source(old, i)?;
    let same = |of: (&Scene, &str), k: usize| {
        of.0.elements[k].range.len() == own.len() && source(of, k).as_ref() == Some(&own)
    };
    if there.is_some() && same(new, i) {
        return Some(i);
    }
    // Of several that say the same, the one that comes at the same turn.
    let turn = (1..i).filter(|k| same(old, *k)).count();
    let mut all = (1..new.0.elements.len()).filter(|k| same(new, *k));
    all.nth(turn).or_else(|| {
        let still = old.0.elements.len() == new.0.elements.len();
        (still && there.is_some_and(|t| t.kind == e.kind)).then_some(i)
    })
}

/// What was in hand, and the drawing that its numbers count in.
struct Aside {
    chosen: Vec<usize>,
    inside: usize,
    scene: Option<Arc<Scene>>,
    text: String,
    ends: Vec<usize>,
}

pub struct Draw {
    tool: Tool,
    /// The numbers of the elements in the scene, in the order of the file.
    chosen: Vec<usize>,
    /// The group that was gone into, or 0 for the whole drawing.
    inside: usize,
    /// The one that `chosen` counts in, its text, where each line of that ends, and which change of the document it
    /// is from.
    scene: Option<Arc<Scene>>,
    text: String,
    ends: Vec<usize>,
    /// The same as it stands in the file, and how each element of `scene` was moved from there.
    read: Option<Arc<Scene>>,
    moved_by: Vec<Affine>,
    revision: u64,
    /// What is in hand, while the drawing is shown as it was before.
    aside: Option<Aside>,
    /// The parts that an agent has just now.
    lent: Vec<usize>,
    /// What is asked for at the canvas.
    ask: ask::Ask,
    /// How the character stands, and the version of it that says so.
    stand: Stand,
    version: u64,
    /// Why the drawing cannot be read as it is now. The one before stays in view then.
    broken: Option<String>,
    picture: Option<Arc<Picture>>,
    /// What an agent has written and is not in the drawing yet.
    live: live::Live,
    canvas: Option<Canvas>,
    /// 1 shows the whole drawing.
    zoom: f32,
    moved: Vec2,
    drag: Option<Drag>,
    /// The points of the one shape in hand, while a tool works on them.
    held: Option<points::Held>,
    /// The line that the pen is drawing.
    nib: Option<points::Nib>,
    /// Whether it was said already that a shape becomes a path.
    said_path: bool,
    /// How far what is held was moved, sized or turned.
    by: Affine,
    /// The colour of new shapes.
    fill: String,
    /// The card for a colour.
    colour: Option<Open>,
    /// The colours of the drawing.
    dots: Vec<Dot>,
    /// The codes of colours while they are typed, with the names of their fields: one is left in the moment another begins.
    typed: Vec<(String, String)>,
    /// Which colour of the gradient is in hand, in the fill and in the stroke, which of the two was last, and whether a
    /// handle in the bar has the keyboard: of the stroke, or not.
    stops: [usize; 2],
    on_stroke: bool,
    stop_held: Option<bool>,
    /// For what is chosen, whether each corner has a number of its own in the panel, once somebody has said so.
    corners: (Vec<usize>, bool),
    letters: letters::Letters,
    /// How long somebody waits for shapes that become one.
    pub patience: std::time::Duration,
    layers: layers::Layers,
    order: layers::Order,
    grid: bool,
    /// Whether the drawing stands on a light ground, if the person has chosen one, and otherwise whether it could hardly
    /// be seen on the dark one.
    ground: Option<bool>,
    pub pale: bool,
    /// Something that was not done and why, and since when it is said.
    says: Option<(String, f64)>,
}

impl Default for Draw {
    fn default() -> Draw {
        Draw {
            tool: Tool::Select,
            chosen: vec![],
            inside: 0,
            scene: None,
            text: String::new(),
            ends: vec![],
            aside: None,
            lent: vec![],
            ask: ask::Ask::default(),
            read: None,
            moved_by: vec![],
            revision: 0,
            stand: Stand::default(),
            version: 0,
            broken: None,
            picture: None,
            live: live::Live::default(),
            canvas: None,
            zoom: 1.0,
            moved: Vec2::ZERO,
            drag: None,
            held: None,
            nib: None,
            said_path: false,
            by: Affine::IDENTITY,
            fill: FIRST.into(),
            colour: None,
            dots: vec![],
            typed: vec![],
            stops: [0; 2],
            on_stroke: false,
            stop_held: None,
            corners: (vec![], false),
            letters: letters::Letters::default(),
            patience: unite::LONGEST_OF_ALL,
            layers: layers::Layers::default(),
            order: layers::Order::default(),
            grid: false,
            ground: None,
            pale: false,
            says: None,
        }
    }
}

impl Draw {
    /// Out of view. Its picture is as large as the stage, and is painted again in the next frame that needs it.
    pub fn rest(&mut self) {
        self.canvas = None;
        self.drag = None;
        self.held = None;
        self.nib = None;
        self.by = Affine::IDENTITY;
        self.colour = None;
        self.rest_words();
    }

    /// Reads the drawing again after a change, and finds what was chosen in it.
    pub fn refresh(&mut self, document: &mut Document, painter: &Painter) {
        let again = self.version != document.version;
        if again {
            self.version = document.version;
            let character = document.character.as_ref();
            let stand = character.map(|f| Stand::of(&f.character, &f.texts[0], f.origin));
            self.stand = stand.unwrap_or_default();
        }
        if self.revision == document.revision && self.scene.is_some() && !again {
            return self.see_lent(document);
        }
        self.revision = document.revision;
        self.put_aside(document.looks_back());
        match document.scene() {
            Ok(scene) => {
                self.broken = None;
                let same = self.read.as_ref().is_some_and(|r| Arc::ptr_eq(r, &scene));
                if same && !again {
                    return self.see_lent(document);
                }
                self.read = Some(scene.clone());
                let scene = self.laid(scene);
                self.follow(&scene.0, document.shown_drawing());
                self.moved_by = scene.1;
                self.order = self.stand.order(&scene.0, &scene.2);
                self.picture = Some(Arc::new(Picture::new(painter, &scene.0, scene.2)));
                let scene = scene.0;
                self.layers.changed();
                self.dots = design::dots(&document.drawing, &scene);
                self.scene = Some(scene);
            }
            Err(why) => {
                self.broken = Some(why);
                self.drag = None;
            }
        }
        self.see_lent(document);
    }

    /// The drawing as it was before may not have what is in hand, which is taken up again afterwards.
    fn put_aside(&mut self, back: bool) {
        if back && self.aside.is_none() {
            self.aside = Some(Aside {
                chosen: std::mem::take(&mut self.chosen),
                inside: std::mem::take(&mut self.inside),
                scene: self.scene.clone(),
                text: self.text.clone(),
                ends: self.ends.clone(),
            });
        } else if !back && let Some(aside) = self.aside.take() {
            self.chosen = aside.chosen;
            self.inside = aside.inside;
            self.scene = aside.scene;
            self.text = aside.text;
            self.ends = aside.ends;
        }
    }

    /// Lets go of what an agent gets.
    fn see_lent(&mut self, document: &Document) {
        self.lent.clear();
        let Some(scene) = self.scene.clone() else {
            return;
        };
        let lent = document.lent();
        let whole = document.is_all_lent();
        if lent.is_empty() && !whole {
            return;
        }
        let all = 1..scene.elements.len();
        let has = |i: &usize| {
            if whole {
                return scene.elements[*i].up == 0;
            }
            scene.elements[*i]
                .id
                .as_ref()
                .is_some_and(|id| lent.contains(id))
        };
        self.lent = all.filter(has).collect();
        if self.has_agent(&scene, self.inside) == Some(true) {
            self.inside = 0;
        }
        let before = self.chosen.len();
        let mine = |i: &usize| self.has_agent(&scene, *i).is_none();
        self.chosen = self.chosen.iter().copied().filter(mine).collect();
        if self.chosen.len() != before {
            self.held = None;
            self.colour = None;
        }
        if self
            .pen_line(&scene)
            .is_some_and(|i| self.has_agent(&scene, i).is_some())
        {
            self.nib = None;
            self.held = None;
        }
    }

    /// Whether an agent has this element, or with false something in it.
    fn has_agent(&self, scene: &Scene, i: usize) -> Option<bool> {
        if i == 0 {
            return None;
        }
        if self.lent.iter().any(|l| scene.within(i, *l)) {
            return Some(true);
        }
        let holds = self.lent.iter().any(|l| scene.within(*l, i));
        holds.then_some(false)
    }

    /// A drawing the way the character stands, how each element was moved for it, and what is painted.
    fn laid(&self, scene: Arc<Scene>) -> (Arc<Scene>, Vec<Affine>, Vec<Step>) {
        let mut scene = Arc::unwrap_or_clone(scene);
        let (moved, steps) = self.stand.lay(&mut scene);
        (Arc::new(scene), moved, steps)
    }

    /// The same change for the numbers of the file, where an element may lie at another place than it stands.
    fn in_file(&self, i: usize, by: Affine) -> Affine {
        match self.moved_by.get(i) {
            Some(stands) if *stands != Affine::IDENTITY => stands.inverse() * by * *stands,
            _ => by,
        }
    }

    /// What was chosen is found again in the new drawing, or is gone.
    fn follow(&mut self, new: &Scene, text: &str) {
        let before = std::mem::replace(&mut self.text, text.into());
        self.ends = text.match_indices('\n').map(|(at, _)| at).collect();
        let Some(old) = self.scene.as_ref().filter(|_| before != text) else {
            return;
        };
        let find = |i: usize| found(i, (old, &before), (new, text));
        self.chosen = self.chosen.iter().filter_map(|i| find(*i)).collect();
        // Undo may come in the middle of a pull.
        let pulled = match &mut self.drag {
            Some(Drag::Round(pull)) => Some(&mut pull.one),
            Some(Drag::Shade(pull)) => Some(&mut pull.one),
            _ => None,
        };
        match (pulled, &self.chosen[..]) {
            (Some(pulled), [one]) => *pulled = *one,
            (Some(_), _) => self.drag = None,
            _ => {}
        }
        self.inside = match self.inside {
            0 => 0,
            one => find(one).unwrap_or(0),
        };
        if let Some(held) = &mut self.held {
            held.follow(find);
        }
    }

    /// Takes these in hand, after a change that has put them there.
    fn choose_new(&mut self, document: &mut Document, which: Vec<usize>, painter: &Painter) {
        self.refresh(document, painter);
        self.chosen = which;
        self.tidy();
    }

    /// Whether it stands on a light ground.
    pub fn light(&self) -> bool {
        self.ground.unwrap_or(self.pale)
    }

    /// The drawing small, for its tab.
    pub fn face(&self, painter: &Painter, size: [u32; 2]) -> Option<Canvas> {
        portrait(
            painter,
            self.scene.as_ref()?,
            self.picture.as_ref()?,
            size,
            0.92,
        )
    }

    /// All of it that is seen, for a film.
    pub fn still(&self) -> Option<(Frame, Atlas)> {
        let (scene, picture) = (self.scene.as_ref()?, self.picture.as_ref()?);
        let frame = picture.frame(|i| !scene.is(i, |e| e.hidden), |_| None);
        (!frame.indices.is_empty()).then(|| (frame, picture.atlas.clone()))
    }

    /// In the order of the file, and nothing twice, also not a shape beside the group that it lies in.
    fn tidy(&mut self) {
        self.chosen.sort_unstable();
        self.chosen.dedup();
        let Some(scene) = &self.scene else { return };
        // In the order of the file, what lies in another one comes after it and before the next.
        let mut outer = None;
        self.chosen.retain(|i| {
            let own = outer.is_none_or(|o| !scene.within(*i, o));
            if own {
                outer = Some(*i);
            }
            own
        });
    }

    pub fn say(&mut self, words: &str, now: f64) {
        let mut letters = words.chars();
        let first = letters.next().map(|c| c.to_uppercase().to_string());
        let words = first.unwrap_or_default() + letters.as_str();
        self.says = Some((words, now));
    }

    /// Whether the hand holds something down, so that nothing may change under it.
    pub fn pulls(&self) -> bool {
        self.drag.is_some()
    }

    /// Whether somebody writes at the canvas what should change.
    pub fn prompts(&self) -> bool {
        self.ask.prompts()
    }

    /// Whether the pointer of the agent is on the canvas, which says then what it does.
    pub fn points_at(&mut self, there: bool) {
        self.ask.pointed = there;
    }

    /// What the next message is about: what is chosen.
    pub fn asks(&self) -> Asks {
        Asks {
            which: self.chosen.clone(),
            names: self.chosen_names().collect(),
            ..Asks::default()
        }
    }

    /// What is in hand. It may be thousands, so whoever shows a few of them in every picture takes only those.
    fn in_hand_now(&self) -> impl ExactSizeIterator<Item = (&Scene, usize)> {
        let scene = self.scene.as_deref();
        let chosen = scene.map_or(&[][..], |_| &self.chosen[..]);
        chosen
            .iter()
            .map(move |i| (scene.expect("asked above"), *i))
    }

    /// The names of what is in hand, for the chat and for an agent.
    pub fn chosen_names(&self) -> impl ExactSizeIterator<Item = String> {
        self.in_hand_now().map(|(scene, i)| name_of(scene, i))
    }

    /// The sign of each.
    pub fn chosen_signs(&self) -> impl ExactSizeIterator<Item = &'static str> {
        self.in_hand_now()
            .map(|(scene, i)| match scene.elements[i].words {
                Some(_) => "type",
                None => "pen-tool",
            })
    }

    /// The line of each in drawing.svg.
    pub fn chosen_lines(&self) -> impl ExactSizeIterator<Item = usize> {
        self.in_hand_now().map(|(scene, i)| {
            let start = scene.elements[i].range.start;
            self.ends.partition_point(|end| *end < start) + 1
        })
    }

    /// Where a place of the drawing is in the window, for tests.
    pub fn place_of(&self, [x, y]: [f64; 2], sky: Rect) -> Pos2 {
        self.way(sky).at(Point::new(x, y))
    }

    /// Where the middle of an element is in the window, for tests.
    pub fn spot(&self, name: &str, sky: Rect) -> Option<Pos2> {
        let scene = self.scene.as_ref()?;
        let i = (1..scene.elements.len()).find(|i| name_of(scene, *i) == name)?;
        Some(self.way(sky).at(hold_of(scene, i)?.middle()))
    }

    pub fn fit(&mut self) {
        self.zoom = 1.0;
        self.moved = Vec2::ZERO;
    }

    /// Where the drawing lies on the stage.
    pub fn way(&self, sky: Rect) -> Way {
        let board = stage::board(sky);
        let ahead = self.live.ahead.as_ref().map(|a| &a.stood.scene);
        let scene = ahead.or(self.scene.as_ref());
        let frame = scene.and_then(|s| s.frame.or_else(|| s.elements[0].bounds));
        let frame = frame.filter(|f| f.width() > 0.0 && f.height() > 0.0);
        let frame = frame.unwrap_or(kurbo::Rect::new(0.0, 0.0, 512.0, 512.0));
        let [wide, high] = [frame.width() as f32, frame.height() as f32];
        let scale = (board.width() / wide).min(board.height() / high) * self.zoom;
        let middle = frame.center();
        let middle = vec2(middle.x as f32, middle.y as f32) * scale;
        Way {
            corner: board.center().to_vec2() + self.moved - middle,
            scale,
        }
    }

    fn zoom_to(&mut self, sky: Rect, by: f32, at: Pos2) {
        let new = (self.zoom * by).clamp(0.1, 64.0);
        let by = new / self.zoom;
        self.zoom = new;
        let from = at - stage::board(sky).center() - self.moved;
        self.moved += from * (1.0 - by);
    }

    /// The box around what is chosen.
    fn hold(&self) -> Option<Hold> {
        let scene = self.scene.as_ref()?;
        if let [one] = self.chosen[..] {
            return hold_of(scene, one);
        }
        let boxes = self.chosen.iter().filter_map(|i| hold_of(scene, *i));
        let size = boxes.map(|h| h.upright()).reduce(|a, b| a.union(b))?;
        Some(Hold {
            to: Affine::IDENTITY,
            size,
        })
    }

    /// The two ends, if a line and nothing else is chosen.
    fn ends(&self) -> Option<[Point; 2]> {
        let scene = self.scene.as_ref()?;
        let [one] = self.chosen[..] else { return None };
        let e = &scene.elements[one];
        if e.kind != "line" {
            return None;
        }
        let mut points = e.path.elements().iter().filter_map(|p| p.end_point());
        points.next().zip(points.next()).map(|(a, b)| [a, b])
    }

    /// What can be seen and is not held in place.
    fn free(&self, scene: &Scene, i: usize) -> bool {
        self.is_seen(scene, i) && !scene.is(i, |e| e.locked)
    }

    fn is_seen(&self, scene: &Scene, i: usize) -> bool {
        !scene.is(i, |e| e.hidden) && !self.is_aside(scene, i)
    }

    /// The same for all that stands on the canvas, where the elements may have other numbers: `there` says which.
    fn stand_seen(&self, scene: &Scene, there: impl Fn(usize) -> Option<usize>) -> Vec<bool> {
        let chosen: Vec<usize> = self.chosen.iter().filter_map(|i| there(*i)).collect();
        let inside = match self.inside {
            0 => 0,
            one => there(one).unwrap_or(0),
        };
        let mut aside: Vec<bool> = vec![];
        for (i, e) in scene.elements.iter().enumerate() {
            // What is around something comes before it, and the innermost group says it.
            aside.push(match i != 0 && self.lies_aside(scene, i) {
                true => !is_held(scene, i, &chosen, inside),
                false => i != 0 && aside[e.up],
            });
        }
        let seen = |(i, aside): (usize, &bool)| !aside && !scene.is(i, |e| e.hidden);
        aside.iter().enumerate().map(seen).collect()
    }

    /// Whether it is not seen while the character stands, and nobody has it in hand either.
    fn is_aside(&self, scene: &Scene, i: usize) -> bool {
        let mut at = i;
        while at != 0 {
            if self.lies_aside(scene, at) {
                return !is_held(scene, at, &self.chosen, self.inside);
            }
            at = scene.elements[at].up;
        }
        false
    }

    /// Whether it is itself a group that is not seen while the character stands.
    fn lies_aside(&self, scene: &Scene, i: usize) -> bool {
        let id = scene.elements[i].id.as_ref();
        !self.stand.is_empty() && id.is_some_and(|id| self.stand.is_aside(id))
    }

    /// The shape in front at this place, `near` units around it counted in, and whether that is only a second use of it.
    fn under(&self, scene: &Scene, at: Point, near: f64) -> Option<(usize, bool)> {
        let steps = &self.picture.as_ref()?.steps;
        let hit = |step: &Step| {
            let e = &scene.elements[step.element];
            let at = step.again.map_or(at, |by| by.inverse() * at);
            let p = |n: u32| e.mesh.points[n as usize];
            let inside = |t: &[u32; 3]| {
                let [a, b, c] = t.map(p);
                let side = |a: [f64; 2], b: [f64; 2]| {
                    (b[0] - a[0]) * (at.y - a[1]) - (b[1] - a[1]) * (at.x - a[0])
                };
                let [x, y, z] = [side(a, b), side(b, c), side(c, a)];
                (x >= 0.0 && y >= 0.0 && z >= 0.0) || (x <= 0.0 && y <= 0.0 && z <= 0.0)
            };
            let solid = |t: &&[u32; 3]| t.iter().all(|n| e.mesh.solid[*n as usize]);
            if e.mesh.triangles.iter().filter(solid).any(inside) {
                return true;
            }
            // A thin line is hard to hit.
            let painted = !e.mesh.triangles.is_empty();
            painted && !e.stroke.is_none() && distance(&e.path, at) < near
        };
        // Words are hit between their letters too, but for the points of one letter.
        let in_words = |step: &Step| {
            let e = &scene.elements[scene.elements[step.element].up];
            let to = e.to();
            let one = e.words.is_some() && self.tool != Tool::Points && step.again.is_none();
            let there = |b: kurbo::Rect| b.contains(to.inverse() * at);
            one && to.determinant().abs() > 1e-9 && e.bounds.is_some_and(there)
        };
        let found = steps.iter().rev().find(|step| {
            let i = step.element;
            if step.line || matches!(step.layer, Layer::Mask(_)) || scene.elements[i].is_group() {
                return false;
            }
            let through = match step.layer {
                Layer::Inside(n) => {
                    let mut masks = steps.iter().filter(|s| s.layer == Layer::Mask(n));
                    masks.any(hit)
                }
                _ => true,
            };
            self.free(scene, i) && through && (hit(step) || in_words(step))
        })?;
        // The letter itself, if one is there.
        let up = scene.elements[found.element].up;
        let found = match in_words(found) {
            true => {
                let mut others = steps.iter().rev();
                let letter = |s: &&Step| scene.elements[s.element].up == up && !s.line && hit(s);
                others.find(letter).unwrap_or(found)
            }
            false => found,
        };
        Some((found.element, found.again.is_some()))
    }

    /// What a press on a shape takes: the largest group around it that does not hold everything, within the group that
    /// was gone into.
    ///
    /// A group with something in it that an agent has cannot be taken as a whole, but everything else in it can.
    fn taken(&mut self, scene: &Scene, leaf: usize) -> usize {
        while !scene.within(leaf, self.inside) {
            self.inside = scene.elements[self.inside].up;
        }
        let mut one = leaf;
        while scene.elements[one].up != self.inside {
            one = scene.elements[one].up;
        }
        // A group around the whole drawing is only its paper.
        if self.inside == 0 && one != leaf && scene.kids(0).count() == 1 {
            self.inside = one;
            return self.taken(scene, leaf);
        }
        if one != leaf && self.has_agent(scene, one) == Some(false) {
            self.inside = one;
            return self.taken(scene, leaf);
        }
        one
    }

    /// Goes one step into the group that is chosen.
    fn go_in(&mut self, scene: &Scene, leaf: usize) {
        let one = self.taken(scene, leaf);
        if one != leaf {
            self.inside = one;
        }
        self.chosen = vec![self.taken(scene, leaf)];
    }

    /// The new text of the drawing, unless it is refused. `ordered` for a change that can take parts away from a
    /// character or paint something in another order.
    fn put(
        &mut self,
        document: &mut Document,
        new: Result<String, String>,
        ordered: Option<&[usize]>,
        now: f64,
    ) -> bool {
        let new = match new {
            Ok(new) => new,
            Err(why) => {
                self.say(&why, now);
                return false;
            }
        };
        if self.broken.is_some() || new == document.drawing {
            return false;
        }
        if let Some(touched) = ordered
            && let Some(why) = self.spoils(document, &new, touched)
        {
            self.say(&why, now);
            return false;
        }
        self.says = None;
        document.refused = false;
        document.draw(new);
        let refused = std::mem::take(&mut document.refused);
        if refused {
            self.ask.refuse(now);
        }
        !refused
    }

    /// Why a change must not be made: another shape would look different after it, or the character would break.
    fn spoils(&self, document: &Document, new: &str, touched: &[usize]) -> Option<String> {
        let old = self.scene.as_ref()?;
        let builds = |drawing: &str| {
            bonekit_core::compile_text(&document.name, &document.text, drawing).map(drop)
        };
        // Points change no other shape, so a character that still builds is all there is to ask.
        if touched == points::ANY && !document.is_drawing() && builds(new).is_ok() {
            return None;
        }
        let after = match Scene::read(new, None) {
            Ok(after) => after,
            Err(why) => {
                return Some(format!(
                    "Nothing was changed, because the drawing could not be opened any more after it: {why}"
                ));
            }
        };
        let mut left: Vec<u64> = after.elements.iter().map(|e| e.looks).collect();
        for (i, e) in old.elements.iter().enumerate() {
            let free = touched.iter().any(|t| old.within(i, *t));
            if free || e.is_group() || i == 0 || e.mesh.triangles.is_empty() {
                continue;
            }
            match left.iter().position(|looks| *looks == e.looks) {
                Some(at) => drop(left.swap_remove(at)),
                None => {
                    let name = name_of(old, i);
                    return Some(format!(
                        "This would change the look of \"{name}\" too, because the file gives several shapes their colours in one place. Give that one its own colour first"
                    ));
                }
            }
        }
        if document.is_drawing() {
            return None;
        }
        let broken = builds(new).err()?;
        builds(&document.drawing).ok()?;
        let named = |scene: &Scene, art: &str| {
            let mut all = (1..scene.elements.len()).filter(|i| {
                let e = &scene.elements[*i];
                e.id.as_deref() == Some(art) || e.name == art
            });
            all.next()
        };
        let parts: Vec<String> = (1..old.elements.len())
            .filter(|i| self.stand.is_part(old, *i))
            .map(|i| name_of(old, i))
            .collect();
        if let Some(gone) = parts.iter().find(|p| named(&after, p).is_none()) {
            return Some(format!(
                "The character moves its \"{gone}\", so this layer has to stay and keep its name. Draw something else in it instead, or ask in the chat to take it out of the character"
            ));
        }
        let empty = |i: usize| {
            let mut all = after.whole(i).filter(|k| !after.is(*k, |e| e.hidden));
            all.all(|k| after.elements[k].mesh.triangles.is_empty())
        };
        if let Some(empty) = parts.iter().find(|p| named(&after, p).is_some_and(empty)) {
            return Some(format!(
                "Nothing would be left to see of \"{empty}\", and the character needs something there. Draw the new shape in it first, then take the old one away"
            ));
        }
        Some(in_words(broken.first().map_or("", |p| &p.text)))
    }

    /// Moves, sizes or turns what is chosen.
    fn place(&mut self, document: &mut Document, by: Affine, now: f64) {
        let moves: Vec<_> = self.in_file_all(by);
        if by != Affine::IDENTITY {
            self.put(document, edit::place(&document.drawing, &moves), None, now);
        }
    }

    fn in_file_all(&self, by: Affine) -> Vec<(usize, Affine)> {
        let all = self.chosen.iter();
        all.map(|i| (*i, self.in_file(*i, by))).collect()
    }

    /// The same as one step.
    fn place_once(&mut self, document: &mut Document, by: Affine, now: f64) {
        document.end_gesture();
        self.place(document, by, now);
        document.end_gesture();
    }

    fn remove(&mut self, document: &mut Document, now: f64) {
        if self.chosen.is_empty() {
            return;
        }
        document.end_gesture();
        let new = edit::remove(&document.drawing, &self.chosen);
        if self.put(document, new, Some(&self.chosen.clone()), now) {
            self.chosen.clear();
        }
        document.end_gesture();
    }

    /// A second one, a little beside the first, or nobody would see that there are two.
    fn duplicate(&mut self, document: &mut Document, painter: &Painter, now: f64) {
        if self.chosen.is_empty() {
            return;
        }
        let by = Affine::translate((BESIDE, BESIDE));
        let added = edit::duplicate(&document.drawing, &self.chosen);
        let added = added.and_then(|new| moved(new, by));
        self.add(document, added, painter, now);
    }

    /// Makes one group of what is chosen.
    fn group(&mut self, document: &mut Document, painter: &Painter, now: f64) {
        let Some(scene) = self.scene.as_ref().filter(|_| !self.chosen.is_empty()) else {
            return;
        };
        if self.chosen.iter().any(|i| self.stand.is_part(scene, *i)) {
            return self.say(
                "The character moves these one by one, so they cannot go into one group",
                now,
            );
        }
        let added = edit::group(&document.drawing, &self.chosen, &free_name(scene, "group"));
        self.add(document, added, painter, now);
    }

    /// Takes the group in hand apart.
    fn ungroup(&mut self, document: &mut Document, painter: &Painter, now: f64) {
        let [one] = self.chosen[..] else { return };
        let added = edit::ungroup(&document.drawing, one);
        self.add(document, added, painter, now);
    }

    /// Puts something in, and takes it in hand.
    fn add(&mut self, document: &mut Document, added: edit::Added, painter: &Painter, now: f64) {
        document.end_gesture();
        let (new, which) = match added {
            Ok((new, which)) => (Ok(new), which),
            Err(why) => (Err(why), vec![]),
        };
        if self.put(document, new, Some(&[]), now) {
            self.choose_new(document, which, painter);
        }
        document.end_gesture();
    }

    /// Where a new shape goes: into the group that was gone into. In a character also into the part in hand, because
    /// what lies in no part is not seen when it moves.
    fn goes_into(&self, document: &Document) -> usize {
        let scene = self.scene.as_ref();
        match (scene, &self.chosen[..]) {
            (Some(scene), [one]) if !document.is_drawing() => {
                let e = &scene.elements[*one];
                match e.is_group() && e.words.is_none() {
                    true => *one,
                    false => e.up,
                }
            }
            // Beside the group in a mirror it would face the other way than all the rest.
            _ if self.inside == 0 => Draw::ground_of(document),
            _ => self.inside,
        }
    }

    /// The group in a mirror that holds all of a character that was drawn facing left, or the drawing itself.
    fn ground_of(document: &Document) -> usize {
        let scene = (!document.is_drawing()).then(|| Scene::read(&document.drawing, None).ok());
        let mirrored = scene.flatten().and_then(|s| crate::alive::mirrored(&s));
        mirrored.map_or(0, |m| m.0)
    }

    /// One step or all the way to the front or to the back, among those beside it.
    fn order(
        &mut self,
        document: &mut Document,
        front: bool,
        all: bool,
        painter: &Painter,
        now: f64,
    ) {
        let Some(scene) = self.scene.clone() else {
            return;
        };
        let Some(up) = self.chosen.first().map(|i| scene.elements[*i].up) else {
            return;
        };
        if self.chosen.iter().any(|i| scene.elements[*i].up != up) {
            return self.say("These lie in different groups", now);
        }
        let others: Vec<usize> = scene
            .kids(up)
            .filter(|i| !self.chosen.contains(i))
            .collect();
        let below = match (front, all) {
            (true, true) => None,
            (false, true) => match others.first() {
                Some(first) => Some(*first),
                None => return,
            },
            (true, false) => {
                let last = *self.chosen.last().expect("one is chosen");
                match others.iter().position(|i| *i > last) {
                    Some(at) => others.get(at + 1).copied(),
                    None => return,
                }
            }
            (false, false) => match others.iter().rfind(|i| **i < self.chosen[0]) {
                Some(before) => Some(*before),
                None => return,
            },
        };
        self.put_in_order(document, up, below, painter, now);
    }

    /// Moves what is chosen to another place in the order.
    fn put_in_order(
        &mut self,
        document: &mut Document,
        into: usize,
        below: Option<usize>,
        painter: &Painter,
        now: f64,
    ) {
        let Some(scene) = self.scene.as_ref() else {
            return;
        };
        if self.chosen.iter().any(|i| self.stand.is_part(scene, *i)) {
            return self.say(
                "The character itself says which of its parts lies in front, not the drawing. Ask for it in the chat, such as \"put the lamp in front of the arm\"",
                now,
            );
        }
        document.end_gesture();
        let added = edit::order(&document.drawing, &self.chosen, into, below);
        let (new, which) = match added {
            Ok((new, which)) => (Ok(new), which),
            Err(why) => (Err(why), vec![]),
        };
        if self.put(document, new, Some(&[]), now) {
            self.choose_new(document, which, painter);
        }
        document.end_gesture();
    }

    /// The keys, while nothing is typed.
    pub fn keys(&mut self, ui: &Ui, sky: Rect, document: &mut Document, painter: &Painter) {
        let now = ui.input(|i| i.time);
        let pressed = |modifiers, key| ui.input_mut(|i| i.consume_key(modifiers, key));
        // A question or an open list has an answer of its own for Escape.
        if self.letters.asks() || self.letters.lists() {
            return;
        }
        if self.letters.types() {
            // They get the keyboard only in the next picture.
            if pressed(Modifiers::NONE, Key::Escape) {
                self.end_words(document, painter, now);
            }
            return;
        }
        for (key, by) in [(Key::Plus, 1.25), (Key::Equals, 1.25), (Key::Minus, 0.8)] {
            if pressed(Modifiers::NONE, key) {
                self.zoom_to(sky, by, sky.center());
            }
        }
        if pressed(Modifiers::NONE, Key::Num0) {
            self.fit();
        }
        if self.broken.is_some() || document.looks_back() || self.drag.is_some() {
            return;
        }
        for (tool, _, _, key) in TOOLS {
            if pressed(Modifiers::NONE, key) {
                self.choose_tool(tool);
            }
        }
        if self.point_keys(ui, document, painter, now) || self.stop_keys(ui, document, now) {
            return;
        }
        if pressed(Modifiers::NONE, Key::Escape) {
            self.back_out();
        }
        if pressed(Modifiers::COMMAND, Key::D) {
            self.duplicate(document, painter, now);
        }
        // First the longer one, because the shorter one would take it as well.
        if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::G) {
            self.ungroup(document, painter, now);
        }
        if pressed(Modifiers::COMMAND, Key::G) {
            self.group(document, painter, now);
        }
        if pressed(Modifiers::NONE, Key::F2)
            && let [one] = self.chosen[..]
            && let (Some(stands), Some(one)) = (self.stands(), self.ahead_of(one))
        {
            self.layers.name(&stands.scene, one);
        }
        if pressed(Modifiers::COMMAND, Key::A)
            && let Some(scene) = self.scene.clone()
        {
            let kids = scene.kids(self.inside);
            let mine = |i: &usize| self.free(&scene, *i) && self.has_agent(&scene, *i).is_none();
            self.chosen = kids.filter(mine).collect();
        }
        if pressed(Modifiers::COMMAND, Key::K) {
            self.ask.open(document.is_lent(), now);
        }
        if pressed(Modifiers::COMMAND, Key::CloseBracket) {
            self.order(document, true, false, painter, now);
        }
        if pressed(Modifiers::COMMAND, Key::OpenBracket) {
            self.order(document, false, false, painter, now);
        }
        if pressed(Modifiers::NONE, Key::CloseBracket) {
            self.order(document, true, true, painter, now);
        }
        if pressed(Modifiers::NONE, Key::OpenBracket) {
            self.order(document, false, true, painter, now);
        }
        let events = ui.input(|i| i.events.clone());
        for event in events {
            match event {
                Event::Copy => self.copy(ui, document, now),
                Event::Cut => {
                    self.copy(ui, document, now);
                    self.remove(document, now);
                }
                Event::Paste(text) if text.contains("<svg") => {
                    let into = self.goes_into(document);
                    let added = edit::paste(&document.drawing, into, &text);
                    self.add(document, added, painter, now);
                }
                Event::Paste(_) => {
                    self.say(
                        "Only shapes can be put in here. Copy one, or the text of an SVG",
                        now,
                    );
                }
                _ => {}
            }
        }
        // The arrows belong to what has the keyboard, if something has.
        if self.chosen.is_empty() || ui.memory(|m| m.focused().is_some()) {
            return;
        }
        if pressed(Modifiers::NONE, Key::Delete) || pressed(Modifiers::NONE, Key::Backspace) {
            return self.remove(document, now);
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
            self.place_once(document, Affine::translate((x * by, y * by)), now);
        }
    }

    /// Another tool. What the pen has drawn so far stays as it is.
    fn choose_tool(&mut self, tool: Tool) {
        self.tool = tool;
        self.nib = None;
        self.held = None;
    }

    /// With the tool for words in hand.
    pub fn begin_with_words(&mut self) {
        self.choose_tool(Tool::Text);
    }

    /// Lets go of one thing after the other: the tool, what is chosen, the group.
    fn back_out(&mut self) {
        if self.colour.take().is_some() {
        } else if self.tool != Tool::Select {
            self.choose_tool(Tool::Select);
        } else if self.inside != 0 {
            self.chosen = vec![self.inside];
            self.inside = self
                .scene
                .as_ref()
                .map_or(0, |s| s.elements[self.inside].up);
        } else {
            self.chosen.clear();
        }
    }

    fn copy(&mut self, ui: &Ui, document: &Document, now: f64) {
        if self.chosen.is_empty() {
            return;
        }
        match edit::copy(&document.drawing, &self.chosen) {
            Ok(text) => ui.ctx().copy_text(text),
            Err(why) => self.say(&why, now),
        }
    }

    /// Takes the pointer on the stage.
    pub fn interact(
        &mut self,
        ui: &mut Ui,
        sky: Rect,
        document: &mut Document,
        painter: &Painter,
    ) -> Response {
        let id = ui.scope_id().with("drawing");
        let response = ui.interact(sky, id, Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "The drawing"));
        let way = self.way(sky);
        let now = ui.input(|i| i.time);
        if let Some(at) = response.hover_pos() {
            let (wheel, pinch) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
            let by = pinch * (wheel / 240.0).exp2();
            if by != 1.0 {
                self.zoom_to(sky, by, at);
            }
        }
        if self.scene.is_none() {
            return response;
        }
        let (space, shift) = ui.input(|i| (i.key_down(Key::Space), i.modifiers.shift));
        let space = space && !ui.ctx().text_edit_focused();
        let other = [PointerButton::Middle, PointerButton::Secondary];
        let other = other.iter().any(|b| response.dragged_by(*b));
        if self.drag.is_none() && (other || (space && response.dragged())) {
            self.drag = Some(Drag::View);
            // What the hand went before it counted as a drag, so that the paper stays under it.
            let all = response.total_drag_delta().unwrap_or_default();
            self.moved += all - response.drag_delta();
        }
        if self.drag.is_none() && self.letters.types() {
            self.type_words(ui, &response, way, document, painter, now);
            if self.letters.types() {
                return response;
            }
        }
        let Some(scene) = self.scene.clone() else {
            return response;
        };
        let may = self.broken.is_none() && !document.looks_back() && !self.letters.asks();
        self.hold_points(document, now);
        let hover = response.hover_pos().filter(|_| may && self.drag.is_none());
        let near = NEAR / f64::from(way.scale);
        if let Some(at) = hover {
            ui.set_cursor_icon(match (space, self.tool, self.grip(at, way)) {
                (true, ..) => CursorIcon::Grab,
                (_, Tool::Points, _) => self.point_cursor(at, way),
                (_, Tool::Select, Some(grip)) => grip.cursor(),
                (_, Tool::Select, None) => CursorIcon::Default,
                (_, Tool::Text, _) => CursorIcon::Text,
                _ => CursorIcon::Crosshair,
            });
        }
        if may && self.drag.is_none() && !space {
            let near = NEAR / f64::from(way.scale);
            if self.press_words(ui, &response, &scene, document, way, near, now) {
                return response;
            }
        }
        let first = response.drag_started_by(PointerButton::Primary);
        let from = ui.input(|i| i.pointer.press_origin());
        if first
            && may
            && self.drag.is_none()
            && let Some(from) = from
        {
            document.end_gesture();
            self.colour = None;
            self.drag = Some(match self.tool {
                Tool::Points => self.begin_points(&scene, document, from, way, shift, now),
                Tool::Pen => Drag::Pen(self.press_pen(from, way, shift)),
                Tool::Pencil => Drag::Pencil(vec![from]),
                _ => self.begin(&scene, document, from, way, shift, near, now),
            });
        }
        if self.drag.is_some() {
            self.pull(ui, &response, way, shift);
            let done = !ui.input(|i| i.pointer.any_down());
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                self.drag = None;
                self.held = None;
                self.by = Affine::IDENTITY;
            } else if done {
                self.let_go(document, &scene, way, painter, now);
            }
        } else if response.clicked()
            && may
            && let Some(at) = response.interact_pointer_pos()
            && matches!(self.tool, Tool::Points | Tool::Pen | Tool::Pencil)
        {
            document.end_gesture();
            self.colour = None;
            match self.tool {
                Tool::Pen => {
                    let press = self.press_pen(at, way, shift);
                    self.pen_goes(document, painter, way, press, now);
                }
                Tool::Pencil => self.pencil_goes(document, painter, way, vec![at], now),
                _ => {
                    let twice = clicks::twice(&response);
                    self.click_points(&scene, document, painter, at, way, [shift, twice], now);
                }
            }
        } else if response.clicked() && may && self.tool == Tool::Select {
            let at = response.interact_pointer_pos().map(|at| way.back(at));
            let leaf = at.and_then(|at| self.under(&scene, at, near));
            document.end_gesture();
            self.colour = None;
            if leaf.is_some_and(|l| l.1) {
                self.say(TWICE, now);
            }
            match leaf.map(|l| l.0) {
                Some(leaf) if self.has_agent(&scene, leaf).is_some() => self.ask.refuse(now),
                Some(leaf) if clicks::twice(&response) && self.chosen == [leaf] => {
                    self.choose_tool(Tool::Points);
                }
                Some(leaf) if clicks::twice(&response) => self.go_in(&scene, leaf),
                Some(leaf) => {
                    let one = self.taken(&scene, leaf);
                    self.toggle(one, shift);
                }
                None if !shift => {
                    self.chosen.clear();
                    self.inside = 0;
                }
                None => {}
            }
        }
        response
    }

    /// Chooses one, or adds it to the others and takes it away again.
    fn toggle(&mut self, one: usize, more: bool) {
        if !more {
            self.chosen = vec![one];
        } else if let Some(at) = self.chosen.iter().position(|i| *i == one) {
            self.chosen.remove(at);
        } else {
            self.chosen.push(one);
            self.tidy();
        }
    }

    /// What a pull that begins here does.
    #[allow(clippy::too_many_arguments)]
    fn begin(
        &mut self,
        scene: &Scene,
        document: &Document,
        from: Pos2,
        way: Way,
        shift: bool,
        near: f64,
        now: f64,
    ) -> Drag {
        let at = way.back(from);
        if self.tool != Tool::Select {
            let from = round(at, way.grain());
            return Drag::New { from, to: from };
        }
        if let Some(grip) = self.grip(from, way) {
            if let Grip::Round(corner) = grip
                && let Some(drag) = self.begin_round(scene, document, corner, at)
            {
                return drag;
            }
            if let Grip::Shade(end) = grip
                && let Some(drag) = self.begin_shade(scene, document, end, at)
            {
                return drag;
            }
            match (grip, self.hold(), self.ends()) {
                (Grip::End(which), _, Some(ends)) => return Drag::End { which, ends },
                (Grip::Side(side), Some(hold), _) => return Drag::Size { hold, side },
                (Grip::Turn, Some(hold), _) => {
                    let way = at - hold.middle();
                    let from = libm::atan2(way.y, way.x).to_degrees();
                    return Drag::Turn { hold, from };
                }
                _ => {}
            }
        }
        match self.under(scene, at, near) {
            Some((leaf, _)) if self.has_agent(scene, leaf).is_some() => {
                self.ask.refuse(now);
                Drag::Nothing
            }
            // The original is not under the hand, so it does not go along.
            Some((leaf, true)) => {
                let one = self.taken(scene, leaf);
                self.toggle(one, shift);
                self.say(TWICE, now);
                Drag::Nothing
            }
            Some((leaf, _)) => {
                // What is in hand already goes along as a whole.
                let held = self.chosen.iter().any(|i| scene.within(leaf, *i));
                if !held {
                    let one = self.taken(scene, leaf);
                    self.toggle(one, shift);
                }
                Drag::Move { from: at }
            }
            None => {
                if !shift {
                    self.chosen.clear();
                }
                Drag::Frame {
                    from: at,
                    before: self.chosen.clone(),
                }
            }
        }
    }

    /// Follows the pointer.
    fn pull(&mut self, ui: &Ui, response: &Response, way: Way, shift: bool) {
        let Some(at) = ui.input(|i| i.pointer.latest_pos()) else {
            return;
        };
        let here = way.back(at);
        let grain = way.grain();
        let scene = self.scene.clone();
        let mut chosen = None;
        let alt = ui.input(|i| i.modifiers.alt);
        match self.drag.as_mut().expect("something is pulled") {
            Drag::Points(_) => return self.pull_points(at, way, shift, alt),
            Drag::Round(_) => return self.pull_round(here, grain, alt),
            Drag::Shade(_) => return self.pull_shade(here, grain, shift),
            Drag::Pen(press) => {
                press.pull(way.back(at), f64::from(way.scale), shift, alt);
            }
            Drag::Pencil(line) => {
                // Every place that the hand was at, not only the one of this picture.
                ui.input(|i| {
                    line.extend(i.events.iter().filter_map(|e| match e {
                        Event::PointerMoved(at) => Some(*at),
                        _ => None,
                    }));
                });
            }
            Drag::View => {
                self.moved += response.drag_delta();
                ui.set_cursor_icon(CursorIcon::Grabbing);
            }
            Drag::Nothing => {}
            Drag::Move { from } => {
                let by = here - *from;
                // Straight across or straight down.
                let by = match (shift, by.x.abs() > by.y.abs()) {
                    (false, _) => by,
                    (_, true) => kurbo::Vec2::new(by.x, 0.0),
                    _ => kurbo::Vec2::new(0.0, by.y),
                };
                self.by = Affine::translate(round(by.to_point(), grain).to_vec2());
            }
            Drag::Size { hold, side } => {
                self.by = sized(hold, *side, here, shift, grain);
            }
            Drag::Turn { hold, from } => {
                let to = here - hold.middle();
                let mut by = libm::atan2(to.y, to.x).to_degrees() - *from;
                let step = if shift { 15.0 } else { 1.0 };
                let whole = hold.angle() + by;
                by = (whole / step).round() * step - hold.angle();
                self.by = hold.turned(by);
            }
            Drag::End { which, ends } => {
                let other = ends[1 - *which];
                ends[*which] = match shift {
                    true => straight(other, here, grain),
                    false => round(here, grain),
                };
            }
            Drag::Frame { from, before } => {
                let r = kurbo::Rect::from_points(*from, here);
                if let Some(scene) = scene {
                    chosen = Some((r, before.clone(), scene));
                }
            }
            Drag::New { from, to } => {
                *to = round(here, grain);
                if shift {
                    *to = match self.tool {
                        Tool::Line => straight(*from, here, grain),
                        _ => {
                            let by = *to - *from;
                            let most = by.x.abs().max(by.y.abs());
                            *from + kurbo::Vec2::new(most.copysign(by.x), most.copysign(by.y))
                        }
                    };
                }
            }
        }
        if let Some((r, mut all, scene)) = chosen {
            let touched = scene.kids(self.inside).filter(|i| {
                self.free(&scene, *i) && self.has_agent(&scene, *i).is_none() && {
                    let mut leaves = scene.whole(*i).map(|k| &scene.elements[k]);
                    leaves.any(|e| !e.path.is_empty() && !e.hidden && touches(&e.path, r))
                }
            });
            all.extend(touched);
            self.chosen = all;
            self.tidy();
        }
    }

    /// Writes down what was pulled.
    fn let_go(
        &mut self,
        document: &mut Document,
        scene: &Scene,
        way: Way,
        painter: &Painter,
        now: f64,
    ) {
        let by = std::mem::replace(&mut self.by, Affine::IDENTITY);
        match self.drag.take() {
            Some(Drag::Move { .. } | Drag::Size { .. } | Drag::Turn { .. }) => {
                self.place_once(document, by, now);
            }
            Some(Drag::Points(pull)) => self.points_go(document, painter, pull, now),
            Some(Drag::Round(pull)) => self.round_goes(document, pull, now),
            Some(Drag::Shade(pull)) => self.shade_goes(document, pull, now),
            Some(Drag::Pen(press)) => self.pen_goes(document, painter, way, press, now),
            Some(Drag::Pencil(line)) => self.pencil_goes(document, painter, way, line, now),
            Some(Drag::End { ends, .. }) => {
                if let [one] = self.chosen[..] {
                    let back = self.moved_by[one].inverse();
                    let new = edit::ends(&document.drawing, one, ends.map(|e| back * e));
                    self.put(document, new, None, now);
                    document.end_gesture();
                }
            }
            Some(Drag::New { from, to }) => {
                let small = (to - from).hypot() * f64::from(way.scale) < 4.0;
                // A press alone gives a shape of a usual size.
                let to = if small {
                    let size = scene.frame.map_or(512.0, |f| f.width().min(f.height()));
                    let side = (size / 4.0 / way.grain()).round() * way.grain();
                    let high = if self.tool == Tool::Line { 0.0 } else { side };
                    from + kurbo::Vec2::new(side, high)
                } else {
                    to
                };
                let into = self.goes_into(document);
                let Some(source) = self.shape(scene, from, to) else {
                    return;
                };
                let added = edit::add(&document.drawing, into, &source);
                // Its numbers count in the drawing, and the group around it may be moved or turned.
                let around = scene.elements[into].to();
                let added = match around == Affine::IDENTITY || around.determinant().abs() < 1e-9 {
                    true => added,
                    false => {
                        let by = self.in_file(into, around.inverse());
                        added.and_then(|new| moved(new, by))
                    }
                };
                let lost = !document.is_drawing() && into == Draw::ground_of(document);
                self.add(document, added, painter, now);
                self.choose_tool(Tool::Select);
                if lost && self.says.is_none() {
                    self.say(IN_NO_PART, now);
                }
            }
            _ => {}
        }
    }

    /// A new shape as it goes into the file.
    fn shape(&self, scene: &Scene, from: Point, to: Point) -> Option<String> {
        let n = |x: f64| format!("{}", (x * 1e3).round() / 1e3 + 0.0);
        let r = kurbo::Rect::from_points(from, to);
        let fill = &self.fill;
        let name = |kind: &str| free_name(scene, kind);
        Some(match self.tool {
            Tool::Select | Tool::Points | Tool::Pen | Tool::Pencil | Tool::Text => return None,
            Tool::Rectangle => format!(
                "<rect id=\"{}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{fill}\"/>",
                name("rectangle"),
                n(r.x0),
                n(r.y0),
                n(r.width()),
                n(r.height())
            ),
            Tool::Ellipse => format!(
                "<ellipse id=\"{}\" cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"{fill}\"/>",
                name("ellipse"),
                n(r.center().x),
                n(r.center().y),
                n(r.width() / 2.0),
                n(r.height() / 2.0)
            ),
            Tool::Line => {
                let size = scene.frame.map_or(512.0, |f| f.width().min(f.height()));
                format!(
                    "<line id=\"{}\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{fill}\" stroke-width=\"{}\" stroke-linecap=\"round\"/>",
                    name("line"),
                    n(from.x),
                    n(from.y),
                    n(to.x),
                    n(to.y),
                    n(size / 64.0)
                )
            }
            Tool::Polygon => {
                let points: Vec<String> = hexagon(r)
                    .iter()
                    .map(|p| format!("{},{}", n(p.x), n(p.y)))
                    .collect();
                format!(
                    "<polygon id=\"{}\" points=\"{}\" fill=\"{fill}\"/>",
                    name("polygon"),
                    points.join(" ")
                )
            }
        })
    }
}

fn free_name(scene: &Scene, kind: &str) -> String {
    let taken = |id: &str| scene.elements.iter().any(|e| e.id.as_deref() == Some(id));
    let mut all = (1..).map(|i| format!("{kind}-{i}"));
    all.find(|id| !taken(id)).expect("there is always one more")
}

/// What the builder says, for somebody who draws and has never seen the file.
fn in_words(says: &str) -> String {
    let has = |words: &[&str]| words.iter().any(|w| says.contains(w));
    let (what, instead) = if has(&["gradient"]) {
        (
            "a gradient of a kind that a character cannot use",
            "Give it a plain colour, or a simple gradient",
        )
    } else if has(&["clip"]) {
        (
            "a shape that is cut off in a way that a character cannot use",
            "Draw it in the form that is seen",
        )
    } else if has(&["draw it as a path"]) {
        (
            "a photo, a text or something else that is no shape",
            "Draw it with shapes",
        )
    } else if has(&["draw it as shapes", "not supported"]) {
        (
            "an effect that a character cannot use, such as a blur, a mask or a pattern",
            "Draw it with shapes, or leave it out",
        )
    } else if has(&["colour"]) {
        ("a colour that Bonekit does not know", "Choose another one")
    } else {
        return "The character could not move any more after this, so nothing was changed. Ask for it in the chat, which can change the character along with the drawing".into();
    };
    format!("This does not go into the character, because it holds {what}. {instead}")
}

/// All of a drawing in a picture of this size, of which it fills this part. None if nothing of it can be seen.
fn portrait(
    painter: &Painter,
    scene: &Scene,
    picture: &Picture,
    size: [u32; 2],
    part: f32,
) -> Option<Canvas> {
    let shown = |i: usize| !scene.is(i, |e| e.hidden);
    let mut around = Rect::NOTHING;
    for (_, [points, _]) in picture.of.iter().enumerate().filter(|(i, _)| shown(*i)) {
        for v in &picture.vertices[points.clone()] {
            around.extend_with(v.at.into());
        }
    }
    let around = Rect::from_center_size(around.center(), around.size() / part);
    framed(painter, picture, shown, size, around)
}

/// What of a drawing lies in this frame, in the middle of a picture of this size.
fn framed(
    painter: &Painter,
    picture: &Picture,
    shown: impl Fn(usize) -> bool,
    size: [u32; 2],
    around: Rect,
) -> Option<Canvas> {
    if !around.is_positive() {
        return None;
    }
    let [wide, high] = size.map(|n| n as f32);
    let scale = (wide / around.width()).min(high / around.height());
    let view = View {
        scale: [scale; 2],
        shift: (vec2(wide, high) / 2.0 - around.center().to_vec2() * scale).into(),
    };
    let mut canvas = painter.canvas(size);
    let frame = picture.frame(shown, |_| None);
    let clear = Some(wgpu::Color::TRANSPARENT);
    painter.draw(&frame, &picture.atlas, &mut canvas, view, clear);
    Some(canvas)
}

/// What lies in this frame of a drawing that is not open.
pub fn part_of(painter: &Painter, scene: &Scene, size: [u32; 2], frame: Rect) -> Option<Canvas> {
    let picture = Picture::new(painter, scene, plain(scene));
    framed(
        painter,
        &picture,
        |i| !scene.is(i, |e| e.hidden),
        size,
        frame,
    )
}

/// The same for a drawing that is not open, with some room around it.
pub fn picture_of(painter: &Painter, scene: &Scene, size: [u32; 2]) -> Option<Canvas> {
    let picture = Picture::new(painter, scene, plain(scene));
    portrait(painter, scene, &picture, size, 0.74)
}

/// The same, with what was put in at another place.
fn moved((text, which): (String, Vec<usize>), by: Affine) -> edit::Added {
    let moves: Vec<_> = which.iter().map(|i| (*i, by)).collect();
    Ok((edit::place(&text, &moves)?, which))
}

/// What a person sees as the name.
pub fn name_of(scene: &Scene, i: usize) -> String {
    let e = &scene.elements[i];
    // Words that nobody has given a name are called by what they say.
    let own = |name: &str| {
        name.strip_prefix("words")
            .is_none_or(|n| n.contains(char::is_alphabetic))
    };
    if let Some((words, _)) = e
        .words
        .as_ref()
        .filter(|_| e.name.is_empty() || !own(&e.name))
    {
        let first = words.text.lines().map(str::trim).find(|l| !l.is_empty());
        return first.unwrap_or("Words").into();
    }
    if !e.name.is_empty() {
        return e.name.clone();
    }
    match &e.kind[..] {
        "g" => "group",
        "rect" => "rectangle",
        "use" => "copy",
        kind => kind,
    }
    .into()
}

/// Whether something of a group is in hand, or what is around it.
fn is_held(scene: &Scene, group: usize, chosen: &[usize], inside: usize) -> bool {
    let held = |c: &usize| scene.within(*c, group) || (*c != 0 && scene.within(group, *c));
    chosen.iter().any(held) || held(&inside)
}

fn hold_of(scene: &Scene, i: usize) -> Option<Hold> {
    let e = &scene.elements[i];
    let to = e.to();
    (to.determinant().abs() > 1e-9).then_some(())?;
    Some(Hold {
        to,
        size: e.bounds?,
    })
}

/// How a pull at a side or a corner sizes what is held. The other side stays.
fn sized(hold: &Hold, side: [i8; 2], here: Point, even: bool, grain: f64) -> Affine {
    let r = hold.size;
    let end = |n: i8, low: f64, high: f64| if n < 0 { low } else { high };
    // The point that stays, and the one that is pulled.
    let stays = Point::new(end(-side[0], r.x0, r.x1), end(-side[1], r.y0, r.y1));
    let pulled = Point::new(end(side[0], r.x0, r.x1), end(side[1], r.y0, r.y1));
    let here = hold.to.inverse() * round(here, grain);
    // Never through the other side: there it would be a mirror picture, or nothing at all.
    let least = 0.01;
    let by = |n: i8, here: f64, stays: f64, pulled: f64| match n {
        0 => 1.0,
        _ if (pulled - stays).abs() < 1e-9 => 1.0,
        _ => ((here - stays) / (pulled - stays)).max(least),
    };
    let wide = by(side[0], here.x, stays.x, pulled.x);
    let high = by(side[1], here.y, stays.y, pulled.y);
    let (wide, high) = match (even, side) {
        (false, _) => (wide, high),
        (_, [0, _]) => (high, high),
        (_, [_, 0]) => (wide, wide),
        _ => (wide.max(high), wide.max(high)),
    };
    hold.sized(stays, wide, high)
}

/// Across, down or in the middle between both.
fn straight(from: Point, to: Point, grain: f64) -> Point {
    let way = to - from;
    let part = std::f64::consts::FRAC_PI_4;
    let angle = (libm::atan2(way.y, way.x) / part).round() * part;
    let long = way.hypot();
    round(
        from + kurbo::Vec2::new(libm::cos(angle), libm::sin(angle)) * long,
        grain,
    )
}

/// Six even sides that fill a box.
fn hexagon(r: kurbo::Rect) -> [Point; 6] {
    let quarter = r.height() / 4.0;
    let x = r.center().x;
    [
        (x, r.y0),
        (r.x1, r.y0 + quarter),
        (r.x1, r.y1 - quarter),
        (x, r.y1),
        (r.x0, r.y1 - quarter),
        (r.x0, r.y0 + quarter),
    ]
    .map(Point::from)
}

/// How far a point is from a line.
fn distance(path: &kurbo::BezPath, at: Point) -> f64 {
    use kurbo::ParamCurveNearest as _;
    let near = path.segments().map(|s| s.nearest(at, 1e-2).distance_sq);
    near.fold(f64::MAX, f64::min).sqrt()
}

/// Whether a frame touches a shape: a line of it goes through, or one lies in the other.
fn touches(path: &kurbo::BezPath, r: kurbo::Rect) -> bool {
    let all = path.bounding_box();
    let apart = all.x1 < r.x0 || r.x1 < all.x0 || all.y1 < r.y0 || r.y1 < all.y0;
    if apart {
        return false;
    }
    let inside = |p: Point| r.x0 <= p.x && p.x <= r.x1 && r.y0 <= p.y && p.y <= r.y1;
    if path
        .elements()
        .iter()
        .filter_map(|e| e.end_point())
        .any(inside)
    {
        return true;
    }
    let corners = [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)].map(Point::from);
    let sides = (0..4).map(|i| kurbo::Line::new(corners[i], corners[(i + 1) % 4]));
    let mut crossed = sides.flat_map(|side| path.segments().map(move |s| (s, side)));
    path.contains(corners[0]) || crossed.any(|(s, side)| !s.intersect_line(side).is_empty())
}

/// What the pointer takes hold of at the frame.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Grip {
    Side([i8; 2]),
    Turn,
    End(usize),
    /// How round this corner is.
    Round(usize),
    /// An end of the gradient.
    Shade(usize),
}

impl Grip {
    fn cursor(self) -> CursorIcon {
        match self {
            Grip::Side([0, _]) => CursorIcon::ResizeVertical,
            Grip::Side([_, 0]) => CursorIcon::ResizeHorizontal,
            Grip::Side([a, b]) if a == b => CursorIcon::ResizeNwSe,
            Grip::Side(_) => CursorIcon::ResizeNeSw,
            Grip::Turn => CursorIcon::Alias,
            Grip::End(_) | Grip::Shade(_) => CursorIcon::Move,
            Grip::Round(_) => CursorIcon::PointingHand,
        }
    }
}

const SIDES: [[i8; 2]; 8] = [
    [-1, -1],
    [1, -1],
    [1, 1],
    [-1, 1],
    [0, -1],
    [1, 0],
    [0, 1],
    [-1, 0],
];

impl Hold {
    fn side(&self, [x, y]: [i8; 2]) -> Point {
        let r = self.size;
        let middle = r.center();
        let one = |n: i8, half: f64| f64::from(n) * half;
        self.to
            * Point::new(
                middle.x + one(x, r.width() / 2.0),
                middle.y + one(y, r.height() / 2.0),
            )
    }

    /// The handles in the window: those of a small box would lie over each other, so it has only its corners.
    fn handles(&self, way: Way) -> impl Iterator<Item = ([i8; 2], Pos2)> {
        let [wide, high] = self.sides().map(|n| n as f32 * way.scale);
        let hold = *self;
        let fits = move |s: &[i8; 2]| match s {
            [0, _] => wide > 40.0,
            [_, 0] => high > 40.0,
            _ => true,
        };
        let all = SIDES.into_iter().filter(fits);
        all.map(move |s| (s, way.at(hold.side(s))))
    }

    /// Where the handle that turns it stands, above its upper side.
    fn stalk(&self, way: Way) -> [Pos2; 2] {
        let top = way.at(self.side([0, -1]));
        let low = way.at(self.side([0, 1]));
        let up = top - low;
        let up = if up.length() < 1.0 {
            vec2(0.0, -1.0)
        } else {
            up.normalized()
        };
        [top, top + up * STALK]
    }
}

impl Draw {
    /// The handle at this place of the window.
    fn grip(&self, at: Pos2, way: Way) -> Option<Grip> {
        if self.tool != Tool::Select {
            return None;
        }
        let near = |p: Pos2| p.distance(at) <= HANDLE;
        if let Some(ends) = self.ends() {
            return (0..2).find(|i| near(way.at(ends[*i]))).map(Grip::End);
        }
        let hold = self.hold()?;
        if near(hold.stalk(way)[1]) {
            return Some(Grip::Turn);
        }
        let mut handles = hold.handles(way);
        let side = handles.find(|h| near(h.1)).map(|h| Grip::Side(h.0));
        // Those of the gradient lie on top.
        let shade = self.shade_at(at, way).map(Grip::Shade);
        let side = shade.or(side);
        side.or_else(|| self.round_at(at, way).map(Grip::Round))
    }

    /// Paints the ground, the drawing and the frame around what is chosen.
    pub fn paint(
        &mut self,
        ui: &Ui,
        sky: Rect,
        document: &Document,
        painter: &Painter,
        show: &mut Show,
    ) {
        let p = ui.painter().with_clip_rect(sky);
        let ground = if self.light() {
            look::SHEET
        } else {
            look::WELL
        };
        p.rect_filled(sky, 0.0, ground);
        if !self.light() {
            stage::dots(ui, &p, sky);
        }
        let way = self.way(sky);
        let (Some(scene), Some(stands)) = (self.scene.clone(), self.stands()) else {
            return;
        };
        let ink = |part: f32| match self.light() {
            true => look::INK.gamma_multiply(part * 1.6),
            false => look::white(part),
        };
        if let Some(frame) = stands.scene.frame {
            let paper = Rect::from_two_pos(
                way.at(Point::new(frame.x0, frame.y0)),
                way.at(Point::new(frame.x1, frame.y1)),
            );
            if self.grid {
                lines(&p, paper.intersect(sky), way, ink(0.05), ink(0.1));
            }
            p.rect_stroke(paper, 0.0, Stroke::new(1.0, ink(0.1)), StrokeKind::Outside);
        }
        let zoom = ui.pixels_per_point();
        let size = [sky.width(), sky.height()].map(|n| (n * zoom).round().max(1.0) as u32);
        if self.canvas.as_ref().is_none_or(|c| c.size() != size) {
            self.canvas = Some(painter.canvas(size));
        }
        let way_of_hand = self.by;
        let mut held = vec![false; stands.scene.elements.len()];
        if way_of_hand != Affine::IDENTITY {
            for i in self.chosen.iter().filter_map(|i| self.ahead_of(*i)) {
                held[stands.scene.whole(i)].fill(true);
            }
        }
        let by = |i: usize| held[i].then_some(way_of_hand);
        // Inside of an edge that cuts, only the file itself says what is seen.
        let cut = (self.by != Affine::IDENTITY && self.is_cut(&scene, document)).then(|| {
            let moves = self.in_file_all(self.by);
            self.whole_picture(painter, document, edit::place(&document.drawing, &moves))
        });
        let cut = cut.flatten();
        // A pull changes the numbers of no element.
        let seen = self.stand_seen(&stands.scene, |i| self.ahead_of(i));
        // The pen shows its line itself until that is done.
        let drawn = self.pen_draws(&scene).and_then(|i| self.ahead_of(i));
        let seen = |i: usize| seen.get(i).is_some_and(|s| *s) && Some(i) != drawn;
        let cut = cut.or_else(|| self.pulled_picture(painter));
        let cut = cut.or_else(|| self.round_picture(painter, document));
        let cut = cut.or_else(|| self.shade_picture(painter, document));
        let new = self.pen_picture(painter, &scene);
        self.lay_show(show, sky);
        let mut canvas = self.canvas.take().expect("made above");
        let view = View {
            scale: [way.scale * zoom; 2],
            shift: ((way.corner - sky.min.to_vec2()) * zoom).into(),
        };
        let clear = Some(wgpu::Color::TRANSPARENT);
        let mut onto = live::Onto {
            painter,
            canvas: &mut canvas,
            view,
            sky,
            zoom,
        };
        let passing = cut.is_none() && self.paint_passing(ui, show, way, &seen, &mut onto);
        let canvas = self.canvas.insert(canvas);
        if passing {
            // It has painted all of it.
        } else if let Some(picture) = &cut {
            let frame = picture.frame(seen, |_| None);
            painter.draw(&frame, &picture.atlas, canvas, view, clear);
        } else {
            let frame = stands.picture.frame(seen, by);
            painter.draw(&frame, &stands.picture.atlas, canvas, view, clear);
        }
        if let Some(new) = &new {
            let frame = new.frame(|_| true, |_| None);
            painter.draw(&frame, &new.atlas, canvas, view, None);
        }
        p.image(canvas.id, sky, look::whole(), Color32::WHITE);
        self.blue_line(ui, &p, way, show);
        stage::pens(ui, sky, self.pens(show));
        self.frames(ui, &p, &scene, way);
    }

    /// The drawing with another text, read from the beginning.
    fn whole_picture(
        &self,
        painter: &Painter,
        document: &Document,
        text: Result<String, String>,
    ) -> Option<Picture> {
        let lines = (!document.is_drawing()).then(|| bonekit_core::Lines::of(&document.text));
        let text = self.with_theirs(document, text.ok()?);
        let scene = Scene::read(&text, lines.as_ref()).ok()?;
        let (scene, _, steps) = self.laid(Arc::new(scene));
        Some(Picture::new(painter, &scene, steps))
    }

    /// The text of the hand with what an agent has written so far.
    fn with_theirs(&self, document: &Document, text: String) -> String {
        let Some(ahead) = &self.live.ahead else {
            return text;
        };
        bonekit_core::merge(&document.drawing, &text, &ahead.stood.text).map_or(text, |j| j.0)
    }

    /// Whether something around what is chosen cuts it off, or shows less of it where it lies on something else.
    fn is_cut(&self, scene: &Scene, document: &Document) -> bool {
        self.chosen.iter().any(|i| {
            let mut at = *i;
            while at != 0 {
                at = scene.elements[at].up;
                let e = &scene.elements[at];
                // What lies in front of something else in such a group covers another place of it.
                if e.opacity < 1.0 {
                    return true;
                }
                let text = document.drawing.get(e.range.clone()).unwrap_or("");
                let tag = text.split('>').next().unwrap_or("");
                if tag.contains("clip-path") {
                    return true;
                }
            }
            false
        })
    }

    /// The lines around what is chosen and what the pointer is on, the handles, and the shape that is just drawn.
    fn frames(&self, ui: &Ui, p: &egui::Painter, scene: &Scene, way: Way) {
        if self.paint_words(ui, p, way) {
            return;
        }
        let line = Stroke::new(1.5, ACCENT_LIGHT);
        let edge = |path: &kurbo::BezPath, stroke: Stroke| {
            for ring in flat(path, way) {
                p.add(Shape::line(ring, stroke));
            }
        };
        if self.inside != 0
            && let Some(hold) = hold_of(scene, self.inside)
        {
            let corners = hold.corners().map(|c| way.at(c));
            let around = [0, 1, 2, 3, 0].map(|i| corners[i]);
            p.extend(Shape::dashed_line(
                &around,
                Stroke::new(1.0, MUTED),
                4.0,
                4.0,
            ));
        }
        if self.frame_points(ui, p, scene, way) {
            return;
        }
        let pulled = self.round_edge();
        if let Some(path) = &pulled {
            edge(path, line);
        }
        // The frame around words is enough: the strokes that make a letter lie over each other in many fonts.
        let is_letter = |k: usize| scene.elements[scene.elements[k].up].words.is_some();
        for i in self.chosen.iter().filter(|_| pulled.is_none()) {
            for k in scene.whole(*i).filter(|k| *k == *i || !is_letter(*k)) {
                if !scene.elements[k].path.is_empty() && self.is_seen(scene, k) {
                    edge(&(self.by * &scene.elements[k].path), line);
                }
            }
        }
        // What a press would take.
        if self.drag.is_none()
            && self.tool == Tool::Select
            && let Some(i) = self.layers.pointed().and_then(|i| self.in_hand(i))
            && i < scene.elements.len()
        {
            if scene.elements[i].words.is_some()
                && let Some(hold) = hold_of(scene, i)
            {
                let corners = hold.corners().map(|c| way.at(c)).to_vec();
                p.add(Shape::closed_line(corners, Stroke::new(1.0, SOFT)));
            }
            for k in scene.whole(i).filter(|k| *k == i || !is_letter(*k)) {
                edge(&scene.elements[k].path, Stroke::new(1.0, SOFT));
            }
        }
        match &self.drag {
            Some(Drag::Frame { from, .. }) => {
                if let Some(at) = ui.input(|i| i.pointer.latest_pos()) {
                    let r = Rect::from_two_pos(way.at(*from), at);
                    p.rect_filled(r, 0.0, ACCENT_LIGHT.gamma_multiply(0.08));
                    p.rect_stroke(r, 0.0, Stroke::new(1.0, ACCENT_LIGHT), StrokeKind::Inside);
                }
                return;
            }
            Some(Drag::New { from, to }) => return self.new_shape(p, *from, *to, way),
            Some(Drag::End { ends, .. }) => {
                p.line_segment(ends.map(|e| way.at(e)), line);
                let by = ends[1] - ends[0];
                let says = look::figure(by.hypot(), 0);
                return tag(p, way.at(ends[1]), &says);
            }
            _ => {}
        }
        if let Some(ends) = self.ends() {
            for end in ends {
                handle(p, way.at(self.by * end), true);
            }
            return;
        }
        let Some(hold) = self.hold() else { return };
        let hold = Hold {
            to: self.by * hold.to,
            ..hold
        };
        let corners = hold.corners().map(|c| way.at(c));
        let around = [0, 1, 2, 3, 0].map(|i| corners[i]);
        p.add(Shape::line(around.to_vec(), Stroke::new(1.0, ACCENT)));
        let says = match &self.drag {
            Some(Drag::Move { .. }) => return,
            Some(Drag::Size { .. }) => {
                let [wide, high] = hold.sides().map(|n| look::figure(n, 1));
                Some(format!("{wide} × {high}"))
            }
            Some(Drag::Turn { .. }) => Some(format!("{}°", look::figure(hold.angle(), 0))),
            _ => None,
        };
        let stalk = hold.stalk(way);
        p.line_segment(stalk, Stroke::new(1.0, ACCENT));
        handle(p, stalk[1], true);
        for (_, at) in hold.handles(way) {
            handle(p, at, false);
        }
        self.paint_round(ui, p, way);
        self.paint_shade(p, way);
        if let Some(says) = says {
            let low = corners
                .iter()
                .fold(corners[0], |a, b| if b.y > a.y { *b } else { a });
            tag(p, low, &says);
        }
    }

    fn new_shape(&self, p: &egui::Painter, from: Point, to: Point, way: Way) {
        let color = crate::colours::read(&self.fill)
            .map_or(BRIGHT, |c| Color32::from_rgb(c[0], c[1], c[2]));
        let fill = color.gamma_multiply(0.75);
        let line = Stroke::new(1.5, ACCENT_LIGHT);
        let box_ = kurbo::Rect::from_points(from, to);
        let r = Rect::from_two_pos(way.at(from), way.at(to));
        let size = to - from;
        let says = match self.tool {
            Tool::Line => look::figure(size.hypot(), 0),
            _ => format!(
                "{} × {}",
                look::figure(size.x.abs(), 1),
                look::figure(size.y.abs(), 1)
            ),
        };
        match self.tool {
            Tool::Select | Tool::Points | Tool::Pen | Tool::Pencil | Tool::Text => return,
            Tool::Rectangle => {
                p.rect(r, 0.0, fill, line, StrokeKind::Middle);
            }
            Tool::Ellipse => {
                let ring = kurbo::Ellipse::new(box_.center(), box_.size().to_vec2() / 2.0, 0.0);
                for ring in flat(&ring.to_path(1e-2), way) {
                    p.add(Shape::convex_polygon(ring, fill, line));
                }
            }
            Tool::Line => {
                p.line_segment([way.at(from), way.at(to)], Stroke::new(3.0, fill));
            }
            Tool::Polygon => {
                let ring = hexagon(box_).map(|c| way.at(c)).to_vec();
                p.add(Shape::convex_polygon(ring, fill, line));
            }
        }
        tag(p, r.max, &says);
    }

    /// The layers at the left, below their title.
    pub fn side(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        document: &mut Document,
        painter: &Painter,
        show: &Show,
    ) {
        let (Some(scene), Some(stands)) = (self.scene.clone(), self.stands()) else {
            return;
        };
        // What the agent has drawn is in the list as soon as it has its colour.
        let all = 0..stands.scene.elements.len();
        let coming: Vec<(bool, bool)> = all.clone().map(|i| self.is_coming(i, show)).collect();
        let title = r.with_max_y(r.top() + 36.0);
        let shown = |i: &usize| !coming[*i].0 && !layers::is_letter(&stands.scene, *i);
        let count = (1..coming.len()).filter(shown).count();
        look::title(ui.painter(), title, None, "Layers", &count.to_string());
        let list = r.with_min_y(title.bottom()).with_max_x(r.right() - 1.0);
        if count == 0 {
            let mut y = list.top();
            let says = "Nothing is drawn yet. Take the rectangle or the ellipse at the left of the canvas, and pull.";
            look::note(ui.painter(), list, &mut y, says);
            return;
        }
        if !document.in_gesture() {
            let zoom = ui.pixels_per_point();
            self.layers
                .paint(painter, &stands.scene, &stands.picture, zoom);
        }
        let there = |all: &[usize]| -> Vec<usize> {
            all.iter().filter_map(|i| self.ahead_of(*i)).collect()
        };
        let (marked, busy) = self.ask.marked(&self.lent);
        let (marked, chosen) = (there(&marked), there(&self.chosen));
        self.layers.marked = (marked, busy);
        self.layers.light = self.light();
        let seen = self.stand_seen(&stands.scene, |i| self.ahead_of(i));
        let gone: Vec<bool> = all
            .map(|i| !seen[i] && !stands.scene.is(i, |e| e.hidden))
            .collect();
        let ahead = self.live.ahead.as_ref();
        let order = ahead.map_or(&self.order, |a| &a.order);
        let act = self
            .layers
            .ui(ui, list, &stands.scene, &chosen, &gone, order, &coming);
        // The numbers of the list are those of what stands on the canvas.
        let own = |act: Act| {
            let at = |i: usize| self.in_hand(i).ok_or(());
            Ok::<_, ()>(match act {
                Act::Choose(i, more) => Act::Choose(at(i)?, more),
                Act::Hide(i, hidden) => Act::Hide(at(i)?, hidden),
                Act::Lock(i, locked) => Act::Lock(at(i)?, locked),
                Act::Rename(i, name) => Act::Rename(at(i)?, name),
                Act::Order(into, below) => Act::Order(at(into)?, below.map(at).transpose()?),
            })
        };
        let act = match act.map(own).transpose() {
            Ok(act) => act,
            Err(()) => {
                // Only the agent has it so far.
                self.ask.refuse(ui.input(|i| i.time));
                None
            }
        };
        let now = ui.input(|i| i.time);
        if self.broken.is_some() || document.looks_back() {
            return;
        }
        // Those in hand go along with one of them.
        let which = |i: usize| match self.chosen.contains(&i) {
            true => self.chosen.clone(),
            false => vec![i],
        };
        if act.is_some() {
            document.end_gesture();
        }
        match act {
            None => return,
            Some(Act::Choose(i, _)) if self.has_agent(&scene, i).is_some() => {
                self.ask.refuse(now);
            }
            Some(Act::Choose(i, more)) => {
                if self.tool != Tool::Points {
                    self.choose_tool(Tool::Select);
                }
                self.inside = scene.elements[i].up;
                self.toggle(i, more);
            }
            Some(Act::Hide(i, hidden)) => {
                let which = which(i);
                let new = edit::hide(&document.drawing, &which, hidden);
                self.put(document, new, Some(&which), now);
            }
            Some(Act::Lock(i, locked)) => {
                let new = edit::lock(&document.drawing, &which(i), locked);
                self.put(document, new, None, now);
            }
            Some(Act::Rename(i, name)) => {
                let new = edit::rename(&document.drawing, i, &name);
                self.put(document, new, Some(&[]), now);
            }
            Some(Act::Order(into, below)) => {
                self.put_in_order(document, into, below, painter, now);
            }
        }
        document.end_gesture();
    }

    /// The bar of the tools, the name of the drawing, what is shown, the keys that help now and the zoom.
    pub fn over(&mut self, ui: &mut Ui, sky: Rect, document: &mut Document) {
        let way = self.way(sky);
        self.name(ui, sky, document);
        self.rail(ui, sky, document);
        self.choose_colour(ui, sky, document);
        self.switches(ui, sky);
        match stage::zoom_bar(ui, sky, way.scale) {
            Some(stage::Zoom::By(by)) => self.zoom_to(sky, by, sky.center()),
            Some(stage::Zoom::Fit) => self.fit(),
            None => {}
        }
        let [copy, ask] = ["Ctrl+D", "Ctrl+K"].map(look::keys);
        let keys: &[(&str, &str)] = match (self.tool, &self.chosen[..], self.inside) {
            (Tool::Select, [], 0) => &[
                ("Click", "choose"),
                (&ask, "ask the AI"),
                ("Space", "move the view"),
            ],
            (Tool::Select, [], _) => &[("Click", "choose"), ("Esc", "out of the group")],
            (Tool::Points | Tool::Pen | Tool::Pencil, ..) => self.point_hints(),
            (Tool::Text, ..) if self.letters.types() => &[("Esc", "done"), ("Enter", "next line")],
            (Tool::Text, ..) => &[("Click", "write there"), ("Esc", "back")],
            _ if self.letters.types() => &[("Esc", "done"), ("Enter", "next line")],
            (Tool::Select, ..) if self.has_words() => &[
                ("T", "write words"),
                ("Double click", "write again"),
                (&ask, "ask the AI"),
            ],
            (Tool::Select, ..) if self.may_go_in() => &[
                ("Double click", "into the group"),
                (&ask, "ask the AI"),
                (&copy, "duplicate"),
            ],
            (Tool::Select, ..) => &[
                ("Shift", "one more"),
                (&ask, "ask the AI"),
                (&copy, "duplicate"),
            ],
            (Tool::Line, ..) => &[("Drag", "draw"), ("Shift", "straight"), ("Esc", "back")],
            _ => &[("Drag", "draw"), ("Shift", "even sides"), ("Esc", "back")],
        };
        stage::key_hints(ui, sky, keys);
        self.told(ui, sky, document);
    }

    /// Whether words are in hand, and nothing else.
    fn has_words(&self) -> bool {
        let scene = self.scene.as_ref().filter(|_| !self.chosen.is_empty());
        scene.is_some_and(|s| self.chosen.iter().all(|i| s.elements[*i].words.is_some()))
    }

    fn may_go_in(&self) -> bool {
        let scene = self.scene.as_ref();
        scene.is_some_and(|s| self.chosen.iter().any(|i| s.elements[*i].is_group()))
    }

    /// What this drawing is.
    fn name(&self, ui: &Ui, sky: Rect, document: &Document) {
        let p = ui.painter().with_clip_rect(sky);
        let name = p.layout_no_wrap(document.name.clone(), look::font(MEDIUM, SIZE), BRIGHT);
        // What a character is can be changed, so that stands over every mode.
        if !document.is_drawing() {
            return;
        }
        let kind = "Just a drawing";
        let what = p.layout_no_wrap(kind.into(), look::font(TEXT, SIZE), SOFT);
        let wide = 14.0 + name.size().x + 23.0 + 21.0 + what.size().x + 14.0;
        let r = Rect::from_min_size(sky.min + vec2(RIM, RIM), vec2(wide, 34.0));
        // The switches need their place first.
        if r.right() > sky.right() - 150.0 {
            return;
        }
        look::float(&p, r);
        let y = r.center().y;
        let mut x = r.left() + 14.0;
        let end = x + name.size().x;
        p.galley(pos2(x, y - name.size().y / 2.0), name, BRIGHT);
        look::hair_down(&p, end + 11.0, (y - 8.0)..=(y + 8.0), EDGE);
        x = end + 23.0;
        crate::icons::icon(&p, pos2(x + 6.0, y), "pen-tool", 14.0, MUTED);
        x += 21.0;
        p.galley(pos2(x, y - what.size().y / 2.0), what, SOFT);
        let response = ui.interact(r, ui.scope_id().with("what it is"), Sense::hover());
        let says = format!("{}, {kind}", document.name);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &says));
    }

    /// The tools, and the colour of what is chosen or of the next shape.
    fn rail(&mut self, ui: &mut Ui, sky: Rect, document: &mut Document) {
        let high = 30.0 * TOOLS.len() as f32 + 6.0 + 9.0 + 32.0;
        let r = Rect::from_min_size(sky.min + vec2(RIM, RIM + 34.0 + 12.0), vec2(38.0, high));
        ui.interact(r, ui.scope_id().with("rail"), Sense::click_and_drag());
        look::float(&ui.painter().with_clip_rect(sky), r);
        let mut y = r.top() + 5.0;
        for (tool, picture, name, key) in TOOLS {
            let place = Rect::from_min_size(pos2(r.left() + 5.0, y), vec2(28.0, 28.0));
            y += 30.0;
            let on = self.tool == tool;
            if on {
                ui.painter()
                    .rect_filled(place, 6.0, Color32::from_rgb(0x30, 0x30, 0x34));
            }
            let pressed = look::floating(ui, place, picture, name, key.name(), Some(on));
            if pressed.clicked() {
                self.choose_tool(tool);
            }
        }
        look::hair_across(
            ui.painter(),
            (r.left() + 10.0)..=(r.right() - 10.0),
            y + 3.0,
            EDGE,
        );
        let at = pos2(r.center().x, y + 9.0 + 16.0);
        let ink = self.now_filled();
        let place = Rect::from_center_size(at, vec2(28.0, 28.0));
        let open = self.colour.is_some();
        let target = self.rail_target();
        let name = match target {
            Target::Next => "Colour of new shapes",
            Target::Stroke | Target::Stop(true, _) => "Colour of the line",
            _ => "Colour of the fill",
        };
        let response = look::press(ui, place, name, Some(open));
        let p = ui.painter();
        match ink {
            Some([a, b, c]) => {
                p.circle(
                    at,
                    9.5,
                    Color32::from_rgb(a, b, c),
                    Stroke::new(1.0, look::white(0.28)),
                );
            }
            None => {
                p.circle_stroke(at, 9.5, Stroke::new(1.0, look::white(0.4)));
                p.line_segment(
                    [at + vec2(-6.5, 6.5), at + vec2(6.5, -6.5)],
                    Stroke::new(1.0, MUTED),
                );
            }
        }
        let light = open || response.hovered();
        p.circle_stroke(
            at,
            12.5,
            Stroke::new(1.5, if light { BRIGHT } else { EDGE }),
        );
        look::focus(p, &response, place, 14.0);
        if response.on_hover_text(name).clicked() {
            let from = Rect::from_center_size(at, vec2(r.width(), 28.0));
            self.turn_colour(target, from, document);
        }
    }

    /// The grid, the light ground, and the layers that are hidden.
    fn switches(&mut self, ui: &Ui, sky: Rect) {
        let size = vec2(66.0, 34.0);
        let r = Rect::from_min_size(sky.right_top() + vec2(-RIM - size.x, RIM), size);
        ui.interact(r, ui.scope_id().with("switches"), Sense::click_and_drag());
        look::float(&ui.painter().with_clip_rect(sky), r);
        let place =
            |i: f32| Rect::from_min_size(r.min + vec2(4.0 + 30.0 * i, 3.0), vec2(28.0, 28.0));
        if look::floating(ui, place(0.0), "grid", "Grid", "", Some(self.grid)).clicked() {
            self.grid = !self.grid;
        }
        if look::floating(
            ui,
            place(1.0),
            "sun",
            "Light ground",
            "",
            Some(self.light()),
        )
        .clicked()
        {
            self.ground = Some(!self.light());
        }
    }

    /// Something that was not done and why, or that the drawing cannot be read.
    fn told(&mut self, ui: &Ui, sky: Rect, document: &Document) {
        let now = ui.input(|i| i.time);
        self.says.take_if(|s| now - s.1 > SAYS);
        let broken = self
            .broken
            .as_ref()
            .filter(|_| document.problems.is_empty());
        let broken = broken.map(|why| format!("The drawing cannot be changed here now: {why}"));
        let Some(says) = broken.or_else(|| self.says.as_ref().map(|s| s.0.clone())) else {
            return;
        };
        let p = ui.painter().with_clip_rect(sky);
        let wide = (sky.width() - 2.0 * RIM - 28.0).min(460.0);
        let text = p.layout(says.clone(), look::font(TEXT, SIZE), BRIGHT, wide);
        let size = text.size() + vec2(28.0, 18.0);
        // Above the keys and the zoom.
        let at = pos2(
            sky.center().x - size.x / 2.0,
            sky.bottom() - RIM - 46.0 - size.y - self.ask.low,
        );
        let r = Rect::from_min_size(at, size);
        look::float(&p, r);
        p.galley(r.min + vec2(14.0, 9.0), text, BRIGHT);
        let response = ui.interact(r, ui.scope_id().with("told"), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &says));
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(500));
    }
}

/// A path as lines in the window.
fn flat(path: &kurbo::BezPath, way: Way) -> Vec<Vec<Pos2>> {
    let mut rings: Vec<Vec<Pos2>> = vec![];
    kurbo::flatten(path, f64::from(0.25 / way.scale), |e| match e {
        kurbo::PathEl::MoveTo(p) => rings.push(vec![way.at(p)]),
        kurbo::PathEl::LineTo(p) => {
            if let Some(ring) = rings.last_mut() {
                ring.push(way.at(p));
            }
        }
        _ => {
            if let Some(ring) = rings.last_mut() {
                ring.push(ring[0]);
            }
        }
    });
    rings
}

fn handle(p: &egui::Painter, at: Pos2, round: bool) {
    let edge = Stroke::new(1.5, look::INK);
    if round {
        p.circle(at, 4.5, Color32::WHITE, edge);
    } else {
        let r = Rect::from_center_size(at, Vec2::splat(HANDLE));
        p.rect(r, 2.0, Color32::WHITE, edge, StrokeKind::Middle);
    }
}

/// How large or how far, beside the pointer.
fn tag(p: &egui::Painter, at: Pos2, says: &str) {
    look::tag(p, at + vec2(12.0, 14.0), Align2::LEFT_CENTER, says);
}

fn lines(p: &egui::Painter, r: Rect, way: Way, faint: Color32, clear: Color32) {
    if !r.is_positive() {
        return;
    }
    let steps = [0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0];
    let small = steps.into_iter().find(|s| *s * way.scale >= 10.0);
    let small = f64::from(small.unwrap_or(500.0));
    let (low, high) = (way.back(r.min), way.back(r.max));
    let every = |from: f64, to: f64| (from / small).ceil() as i64..=(to / small).floor() as i64;
    for n in every(low.x, high.x) {
        let at = way.at(Point::new(n as f64 * small, 0.0));
        look::hair_down(p, at.x, r.y_range(), if n % 5 == 0 { clear } else { faint });
    }
    for n in every(low.y, high.y) {
        let at = way.at(Point::new(0.0, n as f64 * small));
        look::hair_across(p, r.x_range(), at.y, if n % 5 == 0 { clear } else { faint });
    }
}
