//! A drawing as it is worked on by hand: every shape and group of it, where it stands in the text, where it lies, and
//! the triangles it is painted with. It is read the same way as for a character, so both look alike.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;

use kurbo::{Affine, BezPath, Rect, Shape as _, Vec2};
use roxmltree::{Document, Node};
use simplecss::DeclarationTokenizer;

use super::edit::Gradient;
use super::edit::words::{self, Made, Words};
use super::points::Curve;
use super::{
    Drawing, IGNORED, Layer, Paint, Reader, SHAPES, SVG, State, color, names, near, parse,
    see_through,
};
use crate::mesh::{Atlas, Mesh};
use crate::problem::{Log, Source};

/// A colour that an element is filled or drawn with, its own or one from around it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Ink {
    /// As the file says it: `#FF0000`, `none`, `url(#sky)`.
    pub text: String,
    /// None for `none` and for a gradient.
    pub rgb: Option<[u8; 3]>,
    pub gradient: Option<Gradient>,
    /// The class that names this colour in `<style>`.
    pub name: Option<String>,
}

impl Ink {
    pub fn is_none(&self) -> bool {
        self.text == "none"
    }
}

#[derive(Clone)]
pub struct Element {
    /// `path`, `g`, `use` and so on.
    pub kind: String,
    pub id: Option<String>,
    /// What a person calls it, or nothing.
    pub name: String,
    pub classes: Vec<String>,
    /// The element around it, by its number. The first one, `<svg>`, is its own.
    pub up: usize,
    pub range: Range<usize>,
    /// From inside the element around it to the drawing.
    pub around: Affine,
    /// Its own transform.
    pub own: Affine,
    /// What it covers without its line, before its own transform.
    pub bounds: Option<Rect>,
    /// Its edge in the drawing. A group has none of its own.
    pub path: BezPath,
    pub mesh: Mesh,
    /// The dark line around a part of a character, painted behind it.
    pub line: Option<Mesh>,
    pub fill: Ink,
    pub stroke: Ink,
    /// Of its line, before any transform.
    pub width: f64,
    /// How the ends and the corners of its line are, as the file says it.
    pub cap: String,
    pub join: String,
    /// How long its dashes and the gaps between them are by turns, as the file says it. Nothing for a whole line.
    pub dashes: Vec<f64>,
    /// How much of it is seen, without what is around it.
    pub opacity: f64,
    /// How round the four corners of a rectangle are, sideways and down, in its own coordinates. From the one at the top
    /// left, clockwise. A path that is a rectangle has them too, whoever has drawn it.
    pub round: Option<[Vec2; 4]>,
    /// The part of a character that it belongs to, by its number here, or 0. Each part is drawn by itself.
    pub part: usize,
    /// What it says, for a group of words that can be written again, and whether somebody changed it since.
    pub words: Option<(Words, Made)>,
    pub hidden: bool,
    pub locked: bool,
    /// What Bonekit does not understand about it, in a few words.
    pub why: Option<String>,
    /// Two shapes with the same number look the same.
    pub looks: u64,
}

impl Element {
    /// From its own coordinates to the drawing.
    pub fn to(&self) -> Affine {
        self.around * self.own
    }

    pub fn is_group(&self) -> bool {
        self.kind == "g"
    }
}

#[derive(Clone)]
pub struct Scene {
    /// The viewBox: left, top, right, bottom.
    pub frame: Option<Rect>,
    /// In the order of the file, which is the order from back to front. The first one is `<svg>` itself.
    pub elements: Vec<Element>,
    /// Width, height and RGBA bytes of the colours.
    pub atlas: (usize, usize, Vec<u8>),
}

/// The dark line around the parts of a character, which only character.toml knows all of.
#[derive(Default, Clone, PartialEq)]
pub struct Lines {
    pub ink: String,
    /// The width for a part that has none in the drawing.
    pub widths: Vec<(String, f64)>,
    /// What is a part, by its name in the drawing.
    pub parts: Vec<String>,
}

impl Lines {
    /// What character.toml says about it. Of a file with a mistake, the usual colour.
    pub fn of(data: &str) -> Lines {
        let table = toml::from_str::<toml::Table>(data).unwrap_or_default();
        let ink = table.get("character").and_then(|c| c.get("ink")?.as_str());
        let parts = table.get("parts").and_then(|p| p.as_table());
        let width = |(name, part): (&String, &toml::Value)| {
            let art = part.get("art").and_then(|a| a.as_str());
            let line = part.get("line")?;
            let line = line
                .as_float()
                .or_else(|| line.as_integer().map(|n| n as f64))?;
            Some((art.unwrap_or(name).to_string(), line))
        };
        let art = |(name, part): (&String, &toml::Value)| {
            let art = part.get("art").and_then(|a| a.as_str());
            art.unwrap_or(name).to_string()
        };
        Lines {
            parts: parts.into_iter().flatten().map(art).collect(),
            ink: ink.map_or_else(crate::rig::ink, String::from),
            widths: parts.into_iter().flatten().filter_map(width).collect(),
        }
    }
}

/// Only work through another element, and have no picture of their own. A build names those among them that it cannot
/// follow, so they are not among `IGNORED`.
const HELPERS: [&str; 5] = ["filter", "marker", "mask", "pattern", "script"];

/// Every element a person can take hold of, in the order of the file, each with the number of the one around it.
pub(super) fn listed<'a>(doc: &'a Document<'a>) -> Vec<(Node<'a, 'a>, usize)> {
    fn inside<'a>(el: Node<'a, 'a>, up: usize, out: &mut Vec<(Node<'a, 'a>, usize)>) {
        let me = out.len();
        out.push((el, up));
        if !["g", "svg"].contains(&el.tag_name().name()) || (me > 0 && el.has_tag_name("svg")) {
            return;
        }
        for kid in el.children().filter(Node::is_element) {
            let foreign = kid.tag_name().namespace().is_some_and(|n| n != SVG);
            let kind = kid.tag_name().name();
            if !foreign && !IGNORED.contains(&kind) && !HELPERS.contains(&kind) {
                inside(kid, me, out);
            }
        }
    }
    let mut out = vec![];
    inside(doc.root_element(), 0, &mut out);
    out
}

/// None if an element is made by something else than its own text, as with the entities of a DOCTYPE. Its place in the
/// file would be a wrong one then.
pub(super) fn stands(text: &str, nodes: &[(Node, usize)]) -> bool {
    nodes.iter().enumerate().all(|(i, (el, up))| {
        let (own, around) = (el.range(), nodes[*up].0.range());
        let inside = i == 0 || (around.start < own.start && own.end <= around.end);
        inside
            && text
                .get(own)
                .is_some_and(|t| t.starts_with('<') && t.ends_with('>'))
    })
}

/// Where a property of an element is said.
#[derive(Debug, PartialEq)]
pub(super) enum Said {
    Style,
    /// In `<style>`, with the selector.
    Rule(String),
    Attribute,
}

/// The name in a rule for one class and nothing else.
pub(super) fn plain_class(selector: &str) -> Option<&str> {
    let class = selector.strip_prefix("*[class~='")?.strip_suffix("']")?;
    (!class.contains(['[', ':', ' '])).then_some(class)
}

impl<'a> Drawing<'a> {
    pub(super) fn said(&self, el: Node<'a, 'a>, name: &str) -> Option<Said> {
        self.property(el, name)?;
        let mut own = DeclarationTokenizer::from(el.attribute("style").unwrap_or(""));
        if own.any(|d| d.name == name) {
            return Some(Said::Style);
        }
        let mut rules = self.sheet.rules.iter().rev();
        let rule = rules.find(|r| {
            r.selector.matches(&super::Styled(el)) && r.declarations.iter().any(|d| d.name == name)
        });
        Some(rule.map_or(Said::Attribute, |r| Said::Rule(r.selector.to_string())))
    }

    fn colour(&self, el: Node<'a, 'a>, name: &str, text: &str) -> Ink {
        let rgb = color(text).map(|c| [c[0], c[1], c[2]].map(|x| (x * 255.0).round() as u8));
        let from = el.ancestors().find_map(|a| Some((a, self.said(a, name)?)));
        let class = from.and_then(|(a, said)| {
            let Said::Rule(selector) = said else {
                return None;
            };
            let mut named = a.attribute("class")?.split_whitespace();
            let class = plain_class(&selector);
            named.find(|c| Some(*c) == class).map(String::from)
        });
        Ink {
            text: text.into(),
            rgb: rgb.filter(|_| text != "none"),
            gradient: None,
            name: class,
        }
    }
}

/// What a person sees of the name. Inkscape and Affinity show another one than the id.
pub(super) fn shown<'a>(el: Node<'a, 'a>) -> &'a str {
    names(el).last().unwrap_or("")
}

fn looks(layers: &[Layer]) -> u64 {
    let mut out = DefaultHasher::new();
    for layer in layers {
        for p in layer.areas.iter().flatten().flatten() {
            // A place that is written another way may be off by a last digit.
            p.map(|x| (x * 50.0).round() as i64).hash(&mut out);
        }
        let rough = |x: f64| (x * 50.0).round() as i64;
        match &layer.paint {
            Paint::Solid(c) => c.map(|x| (x * 255.0).round() as i64).hash(&mut out),
            Paint::Linear { from, to, stops } => {
                [from, to].map(|p| p.map(rough)).hash(&mut out);
                format!("{stops:?}").hash(&mut out);
            }
            Paint::Radial {
                center,
                radius,
                stops,
                ..
            } => {
                (center.map(rough), rough(*radius)).hash(&mut out);
                format!("{stops:?}").hash(&mut out);
            }
        }
        ((layer.alpha * 255.0).round() as i64).hash(&mut out);
    }
    out.finish()
}

impl Scene {
    /// Says in a few words why a drawing cannot be read.
    pub fn read(text: &str, lines: Option<&Lines>) -> Result<Scene, String> {
        let doc = parse(text).map_err(|e| format!("line {}: {e}", e.line))?;
        let source = Source {
            name: "drawing.svg",
            text,
        };
        let drawing = Drawing::new(&doc, source, 1.0, &mut Log::default());
        let nodes = listed(&doc);
        if doc.root_element().tag_name().name() != "svg" {
            return Err("the drawing is not an <svg> file".into());
        }
        if !stands(text, &nodes) {
            return Err(
                "its shapes are put together by entities, which cannot be changed here".into(),
            );
        }
        let mut atlas = Atlas::default();
        let mut elements: Vec<Element> = Vec::with_capacity(nodes.len());
        // What each passes on, or None if nothing inside can be drawn.
        let mut states: Vec<Option<State>> = Vec::with_capacity(nodes.len());
        let mut painted: Vec<Vec<Layer>> = Vec::with_capacity(nodes.len());
        let ink = lines.and_then(|l| Some((color(&l.ink)?, l)));
        for (i, (el, up)) in nodes.iter().enumerate() {
            let (el, kind) = (*el, el.tag_name().name());
            let mut log = Log::default();
            let mut reader = Reader {
                drawing: &drawing,
                part: "",
                log: &mut log,
                out: vec![],
            };
            let outside = State::outside();
            let outer = if i == 0 {
                Some(&outside)
            } else {
                states[*up].as_ref()
            };
            let around = match i {
                0 => Affine::IDENTITY,
                _ => elements[*up].to(),
            };
            let own = reader.transform(el);
            let known = ["svg", "g", "use"].contains(&kind) || SHAPES.contains(&kind);
            let mut state = None;
            if let Some(outer) = outer.filter(|_| known) {
                // It enters by itself when it is drawn as a whole, and would say everything twice.
                if kind == "use" {
                    let seen = State {
                        style: super::Style {
                            visible: true,
                            ..outer.style.clone()
                        },
                        ..outer.clone()
                    };
                    reader.draw(el, &seen);
                }
                let mut quiet = Log::default();
                let mut second = Reader {
                    drawing: &drawing,
                    part: "",
                    log: &mut quiet,
                    out: vec![],
                };
                state = if kind == "use" {
                    second.enter(el, outer)
                } else {
                    reader.enter(el, outer)
                };
                if let Some(state) = state.as_ref().filter(|_| SHAPES.contains(&kind)) {
                    reader.ink(el, state);
                }
            } else if !known {
                reader.error(el, &format!("<{kind}> cannot be shown, draw it as a path"));
            }
            let to = around * own;
            let mut path = BezPath::new();
            let mut bounds = None;
            let mut round = None;
            if SHAPES.contains(&kind) {
                let mut quiet = Log::default();
                let mut second = Reader {
                    drawing: &drawing,
                    part: "",
                    log: &mut quiet,
                    out: vec![],
                };
                let shape = second.outline_of(el, to);
                bounds = (!shape.is_empty()).then(|| shape.bounding_box());
                round = match kind {
                    "rect" => {
                        let [w, h] = ["width", "height"].map(|n| second.number(el, n, 0.0));
                        Some([second.round_corners(el, w, h); 4])
                    }
                    "path" | "polygon" => Curve::of(&shape).as_rounded().map(|r| r.1),
                    _ => None,
                };
                path = to * shape;
            } else if kind == "use" {
                for ring in reader.out.iter().flat_map(|l| &l.areas).flatten() {
                    path.move_to((ring[0][0], ring[0][1]));
                    ring[1..].iter().for_each(|p| path.line_to((p[0], p[1])));
                    path.close_path();
                }
            }
            painted.push(std::mem::take(&mut reader.out));
            let looks = looks(&painted[i]);
            let mut quiet = Log::default();
            let mut second = Reader {
                drawing: &drawing,
                part: "",
                log: &mut quiet,
                out: vec![],
            };
            let opacity = second.share(el, "opacity", 1.0);
            let is_part = |l: &Lines| names(el).any(|n| l.parts.iter().any(|p| p == n));
            let part = match lines.is_some_and(is_part) {
                true => i,
                false => elements.get(*up).map_or(0, |e| e.part),
            };
            let name = shown(el);
            let line = ink.as_ref().and_then(|(ink, lines)| {
                let given = lines.widths.iter().find(|w| names(el).any(|n| n == w.0));
                let drawn = || el.attribute("data-line")?.trim().parse().ok();
                let width = given
                    .map(|w| w.1)
                    .or_else(drawn)
                    .filter(|w: &f64| *w > 0.0 && near(*w))?;
                let part = names(el).find(|n| drawing.has(n))?;
                let areas = drawing.outline(part, width, &mut Log::default());
                let mut mesh = Mesh::default();
                let layer = Layer {
                    areas,
                    paint: Paint::Solid(*ink),
                    alpha: 1.0,
                };
                mesh.add(&layer, [1.0; 4], 0.0, 1.0, &mut atlas);
                Some(mesh)
            });
            let style = state.as_ref().map(|s| &s.style);
            let one = SHAPES.contains(&kind) || words::is_words(el);
            let colour = |name, text: Option<&str>| match text {
                Some(text) => Ink {
                    gradient: match text.starts_with("url(") && one {
                        true => (Reader {
                            drawing: &drawing,
                            part: "",
                            log: &mut Log::default(),
                            out: vec![],
                        })
                        .gradient(el, name),
                        false => None,
                    },
                    ..drawing.colour(el, name, text)
                },
                None => Ink {
                    text: "none".into(),
                    ..Ink::default()
                },
            };
            let unseen = |name, values: &[&str]| {
                drawing
                    .property(el, name)
                    .is_some_and(|v| values.contains(&v))
            };
            let foreign = |name: &str| {
                let mut all = el.attributes();
                all.any(|a| a.name() == name && a.namespace().is_some() && a.value() == "true")
            };
            elements.push(Element {
                kind: kind.into(),
                id: el.attribute("id").map(String::from),
                name: name.into(),
                classes: el
                    .attribute("class")
                    .into_iter()
                    .flat_map(str::split_whitespace)
                    .map(String::from)
                    .collect(),
                up: *up,
                range: el.range(),
                around,
                own,
                bounds,
                path,
                mesh: Mesh::default(),
                line,
                fill: colour("fill", style.map(|s| s.fill)),
                stroke: colour("stroke", style.map(|s| s.stroke)),
                width: style.map_or(1.0, |s| s.width),
                cap: style.map_or("butt", |s| s.cap).into(),
                join: style.map_or("miter", |s| s.join).into(),
                dashes: style.map_or(vec![], |s| {
                    let all = &s.dashes.pattern;
                    // The same two again and again are two.
                    let same = all.chunks(2).all(|two| two == &all[..2]);
                    all[..if same { all.len().min(2) } else { all.len() }].to_vec()
                }),
                opacity,
                round,
                part,
                words: words::read(el),
                hidden: unseen("display", &["none"])
                    || unseen("visibility", &["hidden", "collapse"]),
                locked: el.attribute("data-locked") == Some("true") || foreign("insensitive"),
                looks,
                why: log
                    .0
                    .first()
                    .map(|p| p.text.trim_start_matches("part \"\": ").to_string()),
            });
            // Hidden shapes are painted too, for their little picture in the list.
            states.push(state.map(|mut s| {
                s.style.visible = true;
                s
            }));
        }
        // From the inside out. A copy of another shape has done it already.
        for i in (0..elements.len()).rev() {
            let e = &elements[i];
            let Some(state) = states[i].as_ref().filter(|_| e.kind != "use") else {
                continue;
            };
            if e.opacity >= 1.0 {
                continue;
            }
            let end = e.range.end;
            let mut group = vec![];
            // What is hidden covers nothing.
            let mut past = 0;
            for k in i..elements.len() {
                let inner = &elements[k];
                if inner.range.start >= end {
                    break;
                }
                if inner.range.start < past || (k != i && inner.hidden) {
                    past = past.max(inner.range.end);
                    continue;
                }
                let own = std::mem::take(&mut painted[k]);
                group.extend(own.into_iter().map(|l| (k, l)));
            }
            // Parts of a character are drawn one by one, so they cover nothing of each other.
            while let Some((first, _)) = group.first() {
                let part = elements[*first].part;
                let (here, others) = group
                    .into_iter()
                    .partition(|(k, _)| elements[*k].part == part);
                group = others;
                for (k, layer) in see_through(here, e.opacity, state.style.opacity) {
                    painted[k].push(layer);
                }
            }
        }
        for (e, layers) in elements.iter_mut().zip(&painted) {
            for layer in layers {
                e.mesh.add(layer, [1.0; 4], 0.0, 1.0, &mut atlas);
            }
        }
        let frame = doc
            .root_element()
            .attribute("viewBox")
            .and_then(|v| v.parse::<svgtypes::ViewBox>().ok())
            .filter(|v| [v.x, v.y, v.w, v.h].into_iter().all(near));
        let mut scene = Scene {
            frame: frame.map(|v| Rect::new(v.x, v.y, v.x + v.w, v.y + v.h)),
            elements,
            atlas: atlas.pixels(),
        };
        scene.measure();
        Ok(scene)
    }

    /// The boxes of what is made of other things.
    fn measure(&mut self) {
        let elements = &mut self.elements;
        for i in 0..elements.len() {
            if !["g", "svg", "use"].contains(&&elements[i].kind[..]) {
                continue;
            }
            let back = elements[i].to();
            if back.determinant().abs() < 1e-12 {
                continue;
            }
            let back = back.inverse();
            let end = elements[i].range.end;
            let inside = elements[i..].iter().take_while(|e| e.range.start < end);
            let boxes = inside
                .filter(|e| !e.path.is_empty())
                .map(|e| (back * &e.path).bounding_box());
            elements[i].bounds = boxes.reduce(|a, b| a.union(b));
        }
    }

    /// Lays each of these with all in it at another place than the file says, as a character does with a part that is
    /// drawn beside it. None of them lies in another one.
    pub fn stand(&mut self, by: &[(usize, Affine)]) {
        for (one, by) in by {
            for i in self.whole(*one) {
                let e = &mut self.elements[i];
                e.around = *by * e.around;
                e.path = *by * std::mem::take(&mut e.path);
                for ink in [&mut e.fill, &mut e.stroke] {
                    if let Some(gradient) = &mut ink.gradient {
                        gradient.ends = gradient.ends.map(|end| *by * end);
                    }
                }
                for mesh in e.line.iter_mut().chain([&mut e.mesh]) {
                    for p in &mut mesh.points {
                        let at = *by * kurbo::Point::from((p[0], p[1]));
                        *p = [at.x, at.y];
                    }
                }
            }
        }
        if !by.is_empty() {
            self.measure();
        }
    }

    /// The elements directly inside of one.
    pub fn kids(&self, of: usize) -> impl DoubleEndedIterator<Item = usize> {
        (1..self.elements.len()).filter(move |i| self.elements[*i].up == of)
    }

    /// Whether one is the other or lies in it, at any depth.
    pub fn within(&self, one: usize, other: usize) -> bool {
        let (a, b) = (&self.elements[one].range, &self.elements[other].range);
        b.start <= a.start && a.end <= b.end
    }

    /// The element itself and all in it.
    pub fn whole(&self, one: usize) -> Range<usize> {
        let end = self.elements[one].range.end;
        let count = self.elements[one..]
            .iter()
            .take_while(|e| e.range.start < end)
            .count();
        one..one + count
    }

    /// Hidden or locked by itself or by something around it.
    pub fn is(&self, one: usize, what: impl Fn(&Element) -> bool) -> bool {
        let mut at = one;
        loop {
            if what(&self.elements[at]) {
                return true;
            }
            if at == 0 {
                return false;
            }
            at = self.elements[at].up;
        }
    }
}

impl<'a> Reader<'_, 'a> {
    /// The edge of a shape as smooth as it is written. A circle is cut into lines only when it is filled.
    fn outline_of(&mut self, el: Node<'a, 'a>, to: Affine) -> BezPath {
        let mut n = |name| self.number(el, name, 0.0);
        let (middle, radii) = match el.tag_name().name() {
            "circle" => ((n("cx"), n("cy")), (n("r"), n("r"))),
            "ellipse" => ((n("cx"), n("cy")), (n("rx"), n("ry"))),
            _ => return self.shape(el, to),
        };
        if self.shape(el, to).is_empty() {
            return BezPath::new();
        }
        kurbo::Ellipse::new(middle, radii, 0.0).to_path(1e-3)
    }
}
