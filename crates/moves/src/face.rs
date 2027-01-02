//! Where the face of a character is, how large its mouth may get and what has to go while it shows another one. All of it
//! is read from [face], [eyes] and the drawing. A face that is only drawn is found by the names of its parts.

use bonekit_core::{Element, Ink, Scene};
use kurbo::{Point, Rect, Vec2};
use toml::{Table, Value};

/// Words in the name of a part that make it an eye, a brow or a mouth. Others are never guessed.
const EYES: [&str; 14] = [
    "eye", "eyes", "pupil", "pupils", "iris", "glint", "lid", "lids", "eyelid", "eyelids", "lash",
    "lashes", "mata", "kelopak",
];
const BROWS: [&str; 5] = ["brow", "brows", "eyebrow", "eyebrows", "alis"];
const MOUTHS: [&str; 11] = [
    "mouth", "mouths", "smile", "grin", "lip", "lips", "teeth", "tongue", "mulut", "senyum",
    "bibir",
];
const BEAKS: [&str; 4] = ["beak", "bill", "jaw", "paruh"];
/// The nose of a pig, or the whole mouth of a crocodile that has no other.
const SNOUT: [&str; 1] = ["snout"];
const EARS: [&str; 5] = ["ear", "ears", "telinga", "antenna", "tuft"];
const PUPILS: [&str; 3] = ["pupil", "pupils", "iris"];
/// An eye is shut if no more than this much of it is left open. Some are drawn with a narrow rim below the lid.
const OPEN: f64 = 0.2;

fn is_one(name: &str, of: &[&str]) -> bool {
    let words = name.split(|c: char| !c.is_alphabetic());
    words.map(str::to_lowercase).any(|w| of.contains(&&w[..]))
}

pub fn is_ear(name: &str) -> bool {
    is_one(name, &EARS)
}

/// One eye, or a dot that is one.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub at: Point,
    /// Half of its width and of its height.
    pub half: Vec2,
}

/// A brow: how steep it is drawn, how much it turns with `brow`, and how far above the middle of its eye it is.
#[derive(Clone, Copy, Debug)]
struct Brow {
    slope: f64,
    tilt: f64,
    above: f64,
    /// 1 if the nose is to the right of it.
    inner: f64,
}

/// All places are those of drawing.svg.
#[derive(Clone)]
pub struct Face {
    /// With [face] and [eyes]. Otherwise it is only drawn.
    pub rigged: bool,
    /// What carries it, and the part behind which something new of it is written down.
    pub bone: String,
    pub behind: Option<String>,
    /// How far the mouth and the eyes move when it looks to a side.
    pub depth: [[f64; 2]; 2],
    /// A beak only opens and closes. Nothing can be drawn into it.
    pub beak: bool,
    pub opens: bool,
    pub mouth: Point,
    /// The width of a small smile, and of its line.
    pub wide: f64,
    pub line: f64,
    /// How far a laugh may reach to each side and down from the mouth.
    pub laugh: Vec2,
    /// The colour of its lines, and that of the inside of its mouth.
    pub ink: String,
    pub deep: String,
    pub eyes: Vec<Eye>,
    /// What is hidden while another mouth, other eyes or other brows are shown.
    pub mouths: Vec<String>,
    pub eyelike: Vec<String>,
    pub browlike: Vec<String>,
    /// How far the face is turned in the drawing, in radians, clockwise.
    pub tilt: f64,
    /// Lids that leave nothing of the eye open, and draw a line where it was.
    pub shuts: bool,
    /// Brows that can say something: they turn, and are seen against what they lie on.
    pub frowns: bool,
    /// Somebody can see where it looks.
    pub gazes: bool,
    /// A bone that carries the pupils of a face that is only drawn.
    pub pupils: Option<String>,
    brows: Vec<Brow>,
}

/// A shape of the character, from back to front, and the part that it belongs to.
struct Shape {
    element: usize,
    part: String,
    bones: Vec<String>,
    /// Drawn after the face.
    front: bool,
    /// A mouth, a brow or an eye, which is no ground to stand on.
    of_face: bool,
    shift: Vec2,
    bounds: Rect,
}

/// The two files of a character, as far as its looks go.
pub struct Looks {
    drawing: String,
    scene: Scene,
    data: Table,
    shapes: Vec<Shape>,
}

fn word<'v>(value: &'v Value, name: &str) -> Option<&'v str> {
    value.get(name)?.as_str()
}

fn number(v: &Value) -> Option<f64> {
    v.as_float().or_else(|| v.as_integer().map(|n| n as f64))
}

fn pair(value: &Value, name: &str) -> Option<[f64; 2]> {
    match &value.get(name)?.as_array()?[..] {
        [x, y] => Some([number(x)?, number(y)?]),
        _ => None,
    }
}

fn names(value: Option<&Value>) -> Vec<String> {
    let all = value.and_then(Value::as_array).into_iter().flatten();
    all.filter_map(|v| v.as_str().map(String::from)).collect()
}

fn covers(e: &Element, at: Point) -> bool {
    let corner = |i: u32| {
        // Without the soft rim, which is wide against a small drawing.
        let [x, y] = e.mesh.anchors[i as usize];
        Vec2::new(x, y) - at.to_vec2()
    };
    e.mesh.triangles.iter().any(|t| {
        let [a, b, c] = t.map(corner);
        let sides = [a.cross(b), b.cross(c), c.cross(a)];
        sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0)
    })
}

fn around(points: impl Iterator<Item = Point>) -> Option<Rect> {
    points
        .map(|p| Rect::from_points(p, p))
        .reduce(|a, b| a.union(b))
}

fn anchors(e: &Element) -> impl Iterator<Item = Point> + '_ {
    e.mesh.anchors.iter().map(|p| Point::new(p[0], p[1]))
}

/// From 0, black, to 1.
fn light(c: [u8; 3]) -> f64 {
    let [r, g, b] = c.map(|x| f64::from(x) / 255.0);
    0.3 * r + 0.59 * g + 0.11 * b
}

fn colour(ink: &Ink) -> Option<[u8; 3]> {
    let first = ink.gradient.as_ref().and_then(|g| g.stops.first());
    let first = first.map(|s| [s.1[0], s.1[1], s.1[2]].map(|x| (x * 255.0).round() as u8));
    ink.rgb.or(first)
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

impl Looks {
    pub fn read(data: &str, drawing: &str) -> Option<Looks> {
        let scene = Scene::read(drawing, None).ok()?;
        let data: Table = toml::from_str(data).ok()?;
        let mut out = Looks {
            drawing: drawing.into(),
            scene,
            data,
            shapes: vec![],
        };
        out.shapes = out.layers();
        Some(out)
    }

    fn section(&self, name: &str) -> impl Iterator<Item = (&String, &Value)> {
        let found = self.data.get(name).and_then(Value::as_table);
        found.into_iter().flatten()
    }

    fn find(&self, art: &str) -> Option<usize> {
        let mut all = self.scene.elements.iter();
        let by_id = all.position(|e| e.id.as_deref() == Some(art));
        by_id.or_else(|| self.scene.elements.iter().position(|e| e.name == art))
    }

    /// Whether the drawing has something of this name, also a gradient or a clip, which are no shapes.
    pub fn has(&self, name: &str) -> bool {
        let quoted = ['"', '\''].map(|q| format!("{q}{name}{q}"));
        quoted.iter().any(|q| self.drawing.contains(q)) || self.find(name).is_some()
    }

    /// Whether the data has a part of this name.
    pub fn names(&self, name: &str) -> bool {
        let sections = ["parts", "face_parts", "eyes"];
        sections
            .iter()
            .any(|s| self.section(s).any(|e| e.0 == name))
    }

    /// The shapes of a drawing that are seen.
    fn of(&self, art: &str) -> Vec<&Element> {
        let Some(one) = self.find(art) else {
            return vec![];
        };
        let whole = self.scene.whole(one).map(|i| &self.scene.elements[i]);
        whole
            .filter(|e| !e.hidden && !e.mesh.points.is_empty())
            .collect()
    }

    fn is_hidden(&self, part: &str) -> bool {
        let is_off = |what: &str| {
            let name = format!("{part}.{what}");
            let mut all = self.section("rest");
            all.any(|(k, v)| *k == name && number(v) == Some(0.0))
        };
        let mut left = self.section("facing_left");
        is_off("show")
            || is_off("opacity")
            || left.any(|(k, v)| v.as_str() == Some(part) && k != part)
    }

    fn bounds(&self, art: &str) -> Option<Rect> {
        around(self.of(art).into_iter().flat_map(anchors))
    }

    fn bones_of(part: &Value) -> Vec<String> {
        let one = word(part, "bone").map(String::from);
        one.into_iter().chain(names(part.get("bones"))).collect()
    }

    /// Everything that is seen while it stands, from back to front.
    fn layers(&self) -> Vec<Shape> {
        let mut out = vec![];
        let face = self.data.get("face");
        let after = face.and_then(|f| word(f, "after")).unwrap_or_default();
        let mut front = false;
        let mut add = |art: &str, part: &str, bones: Vec<String>, of_face, front, shift| {
            let Some(one) = self.find(art) else {
                return;
            };
            for element in self.scene.whole(one) {
                let e = &self.scene.elements[element];
                if e.hidden || e.mesh.points.is_empty() {
                    continue;
                }
                let Some(bounds) = around(anchors(e)) else {
                    continue;
                };
                out.push(Shape {
                    element,
                    part: part.into(),
                    bones: bones.clone(),
                    front,
                    of_face,
                    shift,
                    bounds,
                });
            }
        };
        for (name, part) in self.section("parts") {
            if self.is_hidden(name) {
                continue;
            }
            let art = word(part, "art").unwrap_or(name);
            let drawn = face.is_none() && is_one(name, &[&EYES[..], &BROWS, &MOUTHS].concat());
            let [x, y] = pair(part, "shift").unwrap_or_default();
            add(
                art,
                name,
                Self::bones_of(part),
                drawn,
                front,
                Vec2::new(x, y),
            );
            if name != after {
                continue;
            }
            let bone = vec![
                face.and_then(|f| word(f, "bone"))
                    .unwrap_or_default()
                    .into(),
            ];
            let closed = face.and_then(|f| word(f, "mouth_closed"));
            let open = face.and_then(|f| word(f, "mouth_open"));
            let mut before = true;
            for (name, _) in self.section("face_parts") {
                let is_mouth = Some(&name[..]) == closed || is_one(name, &MOUTHS);
                before &= !is_mouth;
                if Some(&name[..]) != open && !self.is_hidden(name) {
                    // What lies over the mouth, such as a moustache, lies over every other mouth too.
                    add(
                        name,
                        name,
                        bone.clone(),
                        is_mouth,
                        !before && !is_mouth,
                        Vec2::ZERO,
                    );
                }
            }
            front = true;
        }
        out
    }

    /// What is seen at a place, without the eyes and the mouth.
    fn top(&self, at: Point) -> Option<&Shape> {
        let all = self.shapes.iter().rev().filter(|s| !s.of_face);
        let mut all = all.filter(|s| {
            let at = at - s.shift;
            s.bounds.contains(at) && covers(&self.scene.elements[s.element], at)
        });
        all.next()
    }

    /// How far it is from the mouth to the edge of the face or to what lies there, such as a collar, on the way `way`.
    fn room(&self, from: Point, way: Vec2, carries: &dyn Fn(&str) -> bool, most: f64) -> f64 {
        let ground = self.top(from).filter(|s| !s.front);
        let part = ground.map(|s| s.part.clone());
        let free = |s: &Shape| {
            !s.front && (Some(&s.part) == part.as_ref() || s.bones.iter().all(|b| carries(b)))
        };
        let steps = 60;
        let mut far = 0.0;
        for n in 1..=steps {
            let to = most * f64::from(n) / f64::from(steps);
            if !self.top(from + way * to).is_some_and(free) {
                break;
            }
            far = to;
        }
        far
    }

    fn inks(&self, arts: &[String]) -> Vec<[u8; 3]> {
        let all = arts.iter().flat_map(|a| self.of(a));
        let all = all.flat_map(|e| [colour(&e.fill), colour(&e.stroke).filter(|_| e.width > 0.0)]);
        all.flatten().collect()
    }

    /// Two dots, or two whites with what lies in them: shapes that touch are one eye.
    fn dots(&self, parts: &[String]) -> Vec<Eye> {
        let mut all: Vec<Rect> = vec![];
        for e in parts.iter().flat_map(|p| self.of(&self.art(p))) {
            // One path may be both eyes.
            let points = &e.mesh.anchors;
            let mut of: Vec<usize> = (0..points.len()).collect();
            fn end(of: &[usize], mut i: usize) -> usize {
                while of[i] != i {
                    i = of[i];
                }
                i
            }
            // The soft rim has points of its own in the same places.
            let mut there = std::collections::HashMap::new();
            for (i, p) in points.iter().enumerate() {
                let key = p.map(|x| (x * 1000.0).round() as i64);
                of[i] = *there.entry(key).or_insert(i);
            }
            for t in &e.mesh.triangles {
                let [a, b, c] = t.map(|i| end(&of, i as usize));
                of[b] = a;
                let c = end(&of, c);
                of[c] = a;
            }
            let mut found: Vec<(usize, Rect)> = vec![];
            for (i, p) in points.iter().enumerate() {
                let p = Point::new(p[0], p[1]);
                let (root, r) = (end(&of, i), Rect::from_points(p, p));
                match found.iter_mut().find(|f| f.0 == root) {
                    Some(f) => f.1 = f.1.union(r),
                    None => found.push((root, r)),
                }
            }
            all.extend(found.into_iter().map(|f| f.1));
        }
        let mut out: Vec<Rect> = vec![];
        for mut one in all {
            while let Some(i) = out.iter().position(|o| o.overlaps(one)) {
                one = one.union(out.swap_remove(i));
            }
            out.push(one);
        }
        let largest = out.iter().map(Rect::area).fold(0.0, f64::max);
        out.retain(|r| r.area() > 0.2 * largest);
        out.sort_by(|a, b| b.area().total_cmp(&a.area()));
        out.truncate(2);
        out.sort_by(|a, b| a.x0.total_cmp(&b.x0));
        let eye = |r: Rect| Eye {
            at: r.center(),
            half: Vec2::new(r.width() / 2.0, r.height() / 2.0),
        };
        out.into_iter().map(eye).collect()
    }

    fn art(&self, part: &str) -> String {
        let all = self.data.get("parts").and_then(|p| p.get(part));
        let art = all.and_then(|p| word(p, "art"));
        art.unwrap_or(part).into()
    }

    /// The bone that a bone hangs on.
    fn parent(&self, bone: &str) -> Option<String> {
        let own = self.data.get("bones")?.get(bone)?.as_array()?;
        Some(own.first()?.as_str()?.into())
    }

    fn rigged(&self) -> Option<Face> {
        let face = self.data.get("face")?;
        let eyes: Vec<&Value> = self.section("eyes").map(|e| e.1).collect();
        let art = |e: &Value, what: &str| word(e, what).map(String::from);
        let mut out = Face::empty(word(face, "bone")?.into(), true);
        let mut whites = vec![];
        let mut pupils = vec![];
        let (mut shut, mut eye_depth) = (vec![], [0.0; 2]);
        for eye in &eyes {
            let white = art(eye, "eye")?;
            let r = self.bounds(&white)?;
            out.eyes.push(Eye {
                at: r.center(),
                half: Vec2::new(r.width() / 2.0, r.height() / 2.0),
            });
            shut.push(self.is_shut(eye, &white, r));
            eye_depth = pair(eye, "depth").unwrap_or(eye_depth);
            pupils.extend(art(eye, "iris"));
            whites.push(white);
        }
        // Eyes that are only drawn, beside a mouth that opens and closes.
        let named = |words: &[&str]| -> Vec<String> {
            let all = ["parts", "face_parts"];
            let all = all.iter().flat_map(|s| self.section(s)).map(|p| p.0);
            let all = all.filter(|n| is_one(n, words) && !self.is_hidden(n));
            all.cloned().collect()
        };
        let mut drawn = vec![];
        if eyes.is_empty() {
            drawn = named(&EYES);
            drawn.retain(|n| !is_one(n, &BROWS));
            out.eyes = self.dots(&drawn);
            if out.eyes.is_empty() {
                return None;
            }
            out.browlike = named(&BROWS);
            whites = drawn.iter().map(|p| self.art(p)).collect();
        }
        // Flat drawings have no lids worth a laugh, and where the lids are as dark as their line nobody sees it.
        let flat = self.data.get("character").and_then(|c| word(c, "kind")) == Some("mascot");
        let has_line = eyes.iter().all(|e| {
            let lids = ["lid", "lid_low"].map(|l| word(e, l).unwrap_or_default().to_string());
            let inks: Vec<f64> = self.inks(&lids).into_iter().map(light).collect();
            let most = |how: fn(f64, f64) -> f64, from| inks.iter().copied().fold(from, how);
            most(f64::max, 0.0) - most(f64::min, 1.0) > 0.2
        });
        out.shuts = !eyes.is_empty() && shut.iter().all(|s| *s) && has_line && !flat;
        out.gazes = {
            let most = |all: &[String], how: fn(f64, f64) -> f64, from| {
                let inks = self.inks(all).into_iter().map(light);
                inks.fold(from, how)
            };
            // Narrow eyes look stern wherever they look.
            let narrow = out.eyes.iter().all(|e| e.half.y < 0.88 * e.half.x);
            !narrow && most(&whites, f64::max, 0.0) - most(&pupils, f64::min, 1.0) > 0.2
        };
        let own = self.section("eyes").map(|e| e.0.clone());
        out.eyelike = own.chain(drawn).collect();

        let closed = word(face, "mouth_closed");
        out.opens = word(face, "mouth_open").is_some();
        let open = word(face, "mouth_open");
        for (name, part) in self.section("face_parts") {
            let is_mouth = Some(&name[..]) == closed || is_one(name, &MOUTHS);
            if is_mouth && Some(&name[..]) != open && !self.is_hidden(name) {
                out.mouths.push(name.clone());
                out.behind = Some(name.clone());
                out.depth[0] = pair(part, "depth").unwrap_or_default();
            }
            // A line around one eye goes with it. Glasses are larger, and stay.
            let around_eye = |r: Rect| {
                out.eyes.iter().any(|e| {
                    let (off, wide) = (r.center() - e.at, r.width() / (2.0 * e.half.x));
                    off.x.abs() < 0.5 * e.half.x
                        && off.y.abs() < 0.8 * e.half.y
                        && (0.6..1.8).contains(&wide)
                })
            };
            let is_new = !is_mouth && !self.is_hidden(name) && !out.eyelike.contains(name);
            if is_new && self.bounds(name).is_some_and(around_eye) {
                out.eyelike.push(name.clone());
            }
        }
        out.depth[1] = eye_depth;
        let beak = [closed, open]
            .into_iter()
            .flatten()
            .any(|m| is_one(m, &BEAKS) || is_one(m, &SNOUT));
        let mut parts = self.section("face_parts");
        let is_beak =
            |name: &str| is_one(name, &BEAKS) || out.mouths.is_empty() && is_one(name, &SNOUT);
        out.beak = beak || parts.any(|p| is_beak(p.0) && !is_one(p.0, &MOUTHS));
        let own = match (closed, open) {
            (Some(one), _) => vec![one.to_string()],
            (None, _) if !out.mouths.is_empty() => vec![out.mouths[0].clone()],
            (None, Some(one)) => vec![one.to_string()],
            _ => vec![],
        };
        if out.behind.is_none() {
            out.behind = open.map(String::from);
        }
        self.measure(&mut out, &own, &[&pupils[..], &whites].concat());
        // Of a turned face both eyes may be on one side of the mouth.
        let between = match &out.eyes[..] {
            [_] => out.mouth.x,
            all => all.iter().map(|e| e.at.x).sum::<f64>() / all.len() as f64,
        };
        out.brows = eyes
            .iter()
            .zip(&out.eyes)
            .filter_map(|(e, eye)| self.brow(e, eye, between))
            .collect();
        let seen = eyes.iter().all(|e| {
            let art = vec![word(e, "brow").unwrap_or_default().to_string()];
            let at = pair(e, "brow_at").unwrap_or_default();
            let ground = self.top(Point::new(at[0], at[1]));
            let ground = ground.and_then(|s| colour(&self.scene.elements[s.element].fill));
            let ground = ground.map_or(1.0, light);
            self.inks(&art)
                .into_iter()
                .any(|c| (light(c) - ground).abs() > 0.12)
        });
        out.frowns = !eyes.is_empty() && seen && out.brows.iter().all(|b| b.tilt.abs() > 0.01);
        Some(out)
    }

    /// Whether the lids leave nothing of an eye open.
    fn is_shut(&self, eye: &Value, white: &str, r: Rect) -> bool {
        let Some([at_x, at_y]) = pair(eye, "lid_at") else {
            return false;
        };
        let Some([x, y]) = pair(eye, "at") else {
            return false;
        };
        let of = |what: &str| self.of(word(eye, what).unwrap_or_default());
        let (upper, lower, mask) = (of("lid"), of("lid_low"), self.of(white));
        let number = |what: &str, usual| eye.get(what).and_then(number).unwrap_or(usual);
        let (wide, drop) = (number("width", 1.0), number("drop", 70.0));
        // As the player hangs them when lid is 1 and lid_bend is 1.
        let covered = |p: Point, lids: &[&Element], low: f64| {
            let from = (p.x - x) / wide;
            let hangs = at_y - y + drop + low + 18.0 * (from / 48.0) * (from / 48.0);
            let there = Point::new(at_x + from, p.y - y - hangs + at_y);
            lids.iter().any(|l| covers(l, there))
        };
        let (mut all, mut seen) = (0.0, 0.0);
        for i in 0..14 {
            for k in 0..14 {
                let part = |n: i32| (f64::from(n) + 0.5) / 14.0;
                let p = Point::new(r.x0 + r.width() * part(i), r.y0 + r.height() * part(k));
                if !mask.iter().any(|m| covers(m, p)) {
                    continue;
                }
                all += 1.0;
                if !covered(p, &upper, 0.0) && !covered(p, &lower, 2.0) {
                    seen += 1.0;
                }
            }
        }
        seen <= all * OPEN
    }

    fn brow(&self, eye: &Value, of: &Eye, between: f64) -> Option<Brow> {
        let all = self.of(word(eye, "brow")?);
        let points: Vec<Point> = all.into_iter().flat_map(anchors).collect();
        let [_, y] = pair(eye, "brow_at")?;
        Some(Brow {
            slope: slope(&points)?,
            tilt: eye.get("tilt").and_then(number).unwrap_or(0.0),
            above: of.at.y - y,
            inner: if between >= of.at.x { 1.0 } else { -1.0 },
        })
    }

    /// A face that is only drawn: its eyes are parts of their own, and its mouth too if it has one.
    fn drawn(&self) -> Option<Face> {
        let seen = |words: &[&str]| -> Vec<String> {
            let all = self.section("parts").map(|p| p.0);
            let all = all.filter(|n| is_one(n, words) && !self.is_hidden(n));
            all.cloned().collect()
        };
        let [eyes, brows, mouths] = [&EYES[..], &BROWS, &MOUTHS].map(seen);
        let (brows, eyes): (Vec<_>, Vec<_>) = [brows, eyes]
            .concat()
            .into_iter()
            .partition(|n| is_one(n, &BROWS));
        let dots = self.dots(&eyes);
        if dots.is_empty() {
            return None;
        }
        let bone_of = |part: &String| {
            let part = self.data.get("parts")?.get(part)?;
            Self::bones_of(part).into_iter().next()
        };
        // A place that somebody has shown.
        let place = self
            .section("bones")
            .find(|b| is_one(b.0, &MOUTHS[..1]) || b.0 == "mulut");
        let mut bone = match place {
            Some((name, _)) => self.parent(name)?,
            None => bone_of(&eyes[0])?,
        };
        // Eyes that blink by themselves do not carry the mouth.
        while is_one(&bone, &EYES) {
            bone = self.parent(&bone)?;
        }
        let mut out = Face::empty(bone, false);
        out.eyes = dots;
        let pupil = eyes.iter().find(|n| is_one(n, &PUPILS));
        out.pupils = pupil.and_then(bone_of).filter(|b| is_one(b, &PUPILS));
        out.gazes = out.pupils.is_some();
        let all = [&eyes[..], &brows, &mouths].concat();
        let order: Vec<&String> = self.section("parts").map(|p| p.0).collect();
        let last = order.iter().rev().find(|n| all.contains(n));
        out.behind = last.map(|n| n.to_string());
        let beak = self
            .section("parts")
            .any(|p| (is_one(p.0, &BEAKS) || is_one(p.0, &SNOUT)) && !self.is_hidden(p.0));
        out.beak = beak && mouths.is_empty();
        let arts = |all: &[String]| -> Vec<String> { all.iter().map(|p| self.art(p)).collect() };
        self.measure(&mut out, &arts(&mouths), &arts(&eyes));
        if let Some((_, at)) = place.filter(|_| mouths.is_empty())
            && let Some([x, y]) = at.as_array().and_then(|a| a.get(1)).and_then(|at| {
                let at = at.as_array()?;
                Some([number(at.first()?)?, number(at.get(1)?)?])
            })
        {
            out.mouth = Point::new(x, y);
            self.fit(&mut out);
        }
        (out.eyelike, out.browlike, out.mouths) = (eyes, brows, mouths);
        Some(out)
    }

    /// The mouth: its place, its width, its colour, and the room that there is for a large one.
    fn measure(&self, out: &mut Face, mouth: &[String], eyes: &[String]) {
        let edges = out
            .eyes
            .iter()
            .map(|e| (e.at.x - e.half.x, e.at.x + e.half.x));
        let (left, right) = edges.fold((f64::MAX, f64::MIN), |(a, b), (l, r)| (a.min(l), b.max(r)));
        // One eye stands for both of a face from the side.
        let span = if out.eyes.len() > 1 {
            right - left
        } else {
            (right - left) * 2.2
        };
        if let [a, b] = out.eyes[..] {
            // Eyes of two sizes are those of a face that looks to a side, and stand a little askew.
            let turned = libm::atan2(b.at.y - a.at.y, b.at.x - a.at.x);
            out.tilt = if turned.abs() > 0.07 && turned.abs() < 1.0 {
                turned
            } else {
                0.0
            };
        }
        let low = out
            .eyes
            .iter()
            .map(|e| e.at.y + e.half.y)
            .fold(f64::MIN, f64::max);
        let shapes: Vec<&Element> = mouth.iter().flat_map(|m| self.of(m)).collect();
        let there = around(shapes.iter().flat_map(|e| anchors(e)));
        let usual = Point::new((left + right) / 2.0, low + 0.24 * span);
        out.mouth = there.map_or(usual, |r| r.center());
        // A whole muzzle with its mouth on it can only open and close, as a beak does.
        let filled = shapes.iter().any(|e| !e.fill.is_none());
        out.beak |= filled && there.is_some_and(|r| r.width() > 1.25 * span);
        let wide = there.map_or(0.45 * span, |r| r.width());
        out.wide = wide.clamp(0.34 * span, 0.62 * span);
        let stroke = shapes.iter().filter(|e| !e.stroke.is_none());
        let stroke = stroke.map(|e| e.width * e.to().determinant().abs().sqrt());
        let stroke = stroke.fold(0.0, f64::max);
        out.line = if stroke > 0.0 {
            stroke
        } else {
            0.14 * out.wide
        };
        out.line = out.line.clamp(0.09 * out.wide, 0.18 * out.wide);

        let darkest = |all: Vec<[u8; 3]>| {
            all.into_iter()
                .min_by(|a, b| light(*a).total_cmp(&light(*b)))
        };
        let ground = self.top(out.mouth).map(|s| &self.scene.elements[s.element]);
        let ground = ground.and_then(|e| colour(&e.fill)).map_or(1.0, light);
        let seen = |c: &[u8; 3]| (light(*c) - ground).abs() > 0.18;
        let eyes = darkest(self.inks(eyes));
        // A mouth that is only dark is seen where it is, whatever lies there: some skins are cut out by a clip.
        let own = self.inks(mouth);
        let is_dark = !own.is_empty() && own.iter().all(|c| light(*c) < 0.35);
        let ink = darkest(own).filter(|c| is_dark || seen(c));
        let ink = ink.or(eyes.filter(seen));
        let ink = ink.unwrap_or(if ground < 0.4 {
            [255; 3]
        } else {
            [0x1E, 0x1A, 0x2B]
        });
        out.ink = hex(ink);
        out.deep = match light(ink) < 0.4 {
            true => hex(ink),
            false => hex(eyes
                .filter(|c| light(*c) < 0.3)
                .unwrap_or([0x2B, 0x1B, 0x2E])),
        };
        self.fit(out);
    }

    /// Keeps the mouth inside of the face, and the laugh above chin and collar.
    fn fit(&self, out: &mut Face) {
        let head = out.bone.clone();
        let carries = |bone: &str| {
            let mut now = Some(bone.to_string());
            while let Some(one) = now.filter(|b| !b.is_empty() && b != "root") {
                if one == head {
                    // On a trunk everything hangs, arms as well.
                    return bone == head
                        || !["root", ""].contains(&&self.parent(&head).unwrap_or_default()[..]);
                }
                now = self.parent(&one);
            }
            false
        };
        let w = out.wide;
        let right_hand = Vec2::from_angle(out.tilt);
        let below = Vec2::new(-right_hand.y, right_hand.x);
        let side = |at: Point, way: f64| self.room(at, right_hand * way, &carries, 2.0 * w);
        // Just below a moustache, which may hang down to the lips.
        let mut at = out.mouth;
        let over = |at: Point| self.top(at).is_some_and(|s| s.front);
        let mut down = 0.0;
        while over(at + below * down) && down < w {
            down += 0.05 * w;
        }
        at += below * down;
        let (left, right) = (side(at, -1.0), side(at, 1.0));
        if left + right > 0.5 * w {
            // A mouth at the very edge of a face from the side moves in.
            let need = (0.95 * w).min((left + right) / 2.0);
            let by = (need - left).max(0.0) - (need - right).max(0.0);
            out.mouth += right_hand * by;
            at += right_hand * by;
        }
        let (left, right) = (side(at, -1.0), side(at, 1.0));
        let sides = left.min(right);
        let across = [-0.5, -0.25, 0.0, 0.25, 0.5]
            .map(|x| down + self.room(at + right_hand * (x * w), below, &carries, 2.2 * w));
        let deep = across.into_iter().fold(f64::MAX, f64::min) - 0.06 * w;
        out.laugh = Vec2::new(
            (0.9 * sides).clamp(0.6 * w, if deep < 0.8 * w { 1.4 * w } else { w }),
            deep.clamp(0.42 * w, 1.12 * w),
        );
    }

    pub fn face(&self) -> Option<Face> {
        match self.data.contains_key("face") {
            true => self.rigged(),
            false => self.drawn(),
        }
    }

    /// Where that lies which these bones carry, without ears and the like, or only those.
    pub fn crown(&self, carries: &dyn Fn(&str) -> bool, ears: bool) -> Option<Rect> {
        let all = self.shapes.iter().filter(|s| {
            let of_ear = is_ear(&s.part) || s.bones.last().is_some_and(|b| is_ear(b));
            s.bones.last().is_some_and(|b| carries(b)) && of_ear == ears
        });
        all.map(|s| s.bounds + s.shift).reduce(|a, b| a.union(b))
    }
}

/// How steep a line of these points is, in radians: above 0 it falls to the right.
fn slope(points: &[Point]) -> Option<f64> {
    let count = points.len() as f64;
    let middle = points.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2()) / count;
    let (mut xx, mut xy) = (0.0, 0.0);
    for p in points {
        let d = p.to_vec2() - middle;
        (xx, xy) = (xx + d.x * d.x, xy + d.x * d.y);
    }
    (xx > 0.0).then(|| libm::atan2(xy, xx))
}

impl Face {
    fn empty(bone: String, rigged: bool) -> Face {
        Face {
            rigged,
            bone,
            behind: None,
            depth: [[0.0; 2]; 2],
            beak: false,
            opens: false,
            mouth: Point::ZERO,
            wide: 0.0,
            line: 0.0,
            laugh: Vec2::ZERO,
            ink: String::new(),
            deep: String::new(),
            eyes: vec![],
            mouths: vec![],
            eyelike: vec![],
            browlike: vec![],
            tilt: 0.0,
            shuts: false,
            frowns: false,
            gazes: false,
            pupils: None,
            brows: vec![],
        }
    }

    /// How far a shut eye reaches to each side: as the open one does, and a dot is a little larger when it is a line.
    pub fn reach(&self, eye: &Eye) -> f64 {
        (0.82 * eye.half.x).max(0.3 * self.wide)
    }

    /// How far what it blows out goes ahead and not down, in radians from straight down to the right.
    pub fn ahead(&self) -> f64 {
        match &self.eyes[..] {
            [one] if self.mouth.x < one.at.x => -0.8,
            [_] => 0.8,
            _ => 0.0,
        }
    }

    /// The way in which it goes.
    pub fn out(&self) -> Vec2 {
        Vec2::from_angle(self.tilt - self.ahead() + std::f64::consts::FRAC_PI_2)
    }

    /// The width of its line.
    pub fn lash(&self) -> f64 {
        let widest = self.eyes.iter().map(|e| self.reach(e)).fold(0.0, f64::max);
        self.line.max(0.3 * widest).min(0.42 * widest)
    }

    /// The value of `brow` with which the inner ends hang so many degrees below the outer ones.
    pub fn brow(&self, degrees: f64, tall: f64) -> f64 {
        let each = self.brows.iter().filter(|b| libm::fabs(b.tilt) > 0.01);
        let each = each.map(|b| (b.slope - b.inner * degrees.to_radians()) / b.tilt);
        let all: Vec<f64> = each.collect();
        let usual = if degrees > 0.0 { -2.4 } else { 2.0 };
        let value = match all.is_empty() {
            true => usual,
            false => all.iter().sum::<f64>() / all.len() as f64,
        };
        let value = match degrees > 0.0 {
            true => value.clamp(-3.4, -1.0),
            false => value.clamp(0.8, 3.6),
        };
        self.held(value, tall)
    }

    /// Brows go up and down by 11 px with every 1. They stay above the eye and on the head.
    pub fn held(&self, value: f64, tall: f64) -> f64 {
        let above = self.brows.iter().map(|b| b.above).fold(f64::MAX, f64::min);
        value.clamp(-(0.62 * above / 11.0).max(0.0), 0.08 * tall / 11.0)
    }
}
