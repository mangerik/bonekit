//! Reads the drawing: every `<g id="...">` directly under `<svg>` is a part, made of filled areas with a paint.

use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

use i_overlay::core::fill_rule::FillRule::NonZero;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::simplify::SimplifyShape;
use i_overlay::float::single::SingleFloatOverlay;
use kurbo::{Affine, BezPath, Cap, Join, PathEl, Rect, Shape as _, Stroke};
use roxmltree::{Document, Node};

use crate::problem::{At, Log, Source};

pub type Point = [f64; 2];
pub type Ring = Vec<Point>;
/// Areas: each has an outer ring and then its holes, which run the other way round.
pub type Areas = Vec<Vec<Ring>>;

/// Largest gap between a curve and its flattened line, in drawing units.
const TOLERANCE: f64 = 0.03;
/// Outlines sit a little lower than the part, as if lit from above.
const OUTLINE_DROP: f64 = 1.5;

/// SVG itself says 4. The prototype cut sharp corners earlier, and the drawings were made with that.
const MITER_LIMIT: f64 = 2.0;

const SHAPES: [&str; 5] = ["path", "circle", "ellipse", "rect", "polygon"];
const IGNORED: [&str; 6] = [
    "clipPath",
    "defs",
    "title",
    "desc",
    "linearGradient",
    "radialGradient",
];
const ATTRIBUTES: [&str; 22] = [
    "id",
    "d",
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "x",
    "y",
    "width",
    "height",
    "points",
    "fill",
    "fill-opacity",
    "opacity",
    "stroke",
    "stroke-opacity",
    "stroke-width",
    "stroke-linecap",
    "stroke-linejoin",
    "transform",
    "clip-path",
];

#[derive(Debug, Clone, PartialEq)]
pub enum Paint {
    Solid(Rgba),
    Linear {
        from: Point,
        to: Point,
        stops: Vec<Stop>,
    },
    Radial {
        center: Point,
        radius: f64,
        stops: Vec<Stop>,
    },
}

/// Parts of 1.
pub type Rgba = [f64; 4];
pub type Stop = (f64, Rgba);

pub struct Layer {
    pub areas: Areas,
    pub paint: Paint,
    pub alpha: f64,
}

pub struct Drawing<'a> {
    source: Source<'a>,
    ids: HashMap<&'a str, Node<'a, 'a>>,
    parts: HashMap<&'a str, Node<'a, 'a>>,
    tolerance: f64,
}

#[derive(Clone)]
struct Style<'a> {
    fill: &'a str,
    fill_opacity: f64,
    stroke: &'a str,
    stroke_opacity: f64,
    width: f64,
    cap: &'a str,
    join: &'a str,
    opacity: f64,
}

impl<'a> Drawing<'a> {
    /// `grain` above 1 drops detail that a character shown small cannot show.
    pub fn new(doc: &'a Document<'a>, source: Source<'a>, grain: f64, log: &mut Log) -> Self {
        let root = doc.root_element();
        if root.tag_name().name() != "svg" {
            log.add(source.whole(), "the drawing is not an <svg> file");
        }
        let mut ids = HashMap::new();
        for el in root.descendants() {
            if let Some(id) = el.attribute("id")
                && ids.insert(id, el).is_some()
            {
                log.add(
                    source.at(el.range().start),
                    format!("id \"{id}\" is used twice"),
                );
            }
        }
        let parts = root
            .children()
            .filter(|el| el.has_tag_name((el.tag_name().namespace().unwrap_or(""), "g")))
            .filter_map(|el| Some((el.attribute("id")?, el)))
            .collect();
        Drawing {
            source,
            ids,
            parts,
            tolerance: TOLERANCE * grain,
        }
    }

    pub fn has(&self, part: &str) -> bool {
        self.parts.contains_key(part)
    }

    pub fn has_outline(&self, part: &str) -> bool {
        self.parts[part].has_attribute("data-line")
    }

    /// The coloured areas of a part, back to front.
    pub fn layers(&self, part: &str, log: &mut Log) -> Vec<Layer> {
        let style = Style {
            fill: "#000000",
            fill_opacity: 1.0,
            stroke: "none",
            stroke_opacity: 1.0,
            width: 1.0,
            cap: "butt",
            join: "miter",
            opacity: 1.0,
        };
        let mut reader = Reader {
            drawing: self,
            part,
            log,
            out: vec![],
        };
        reader.collect(self.parts[part], Affine::IDENTITY, None, &style);
        if reader.out.is_empty() {
            reader.error(self.parts[part], "draws nothing");
        }
        reader.out
    }

    /// A part as an SVG document of its own, cut to its data-box.
    pub fn standalone(&self, part: &str, log: &mut Log) -> Option<String> {
        let el = self.parts[part];
        let at = self.source.at(el.range().start);
        let text = &self.source.text[el.range()];
        let sides = svgtypes::NumberListParser::from(el.attribute("data-box").unwrap_or(""));
        let sides: Vec<f64> = sides.map_while(Result::ok).collect();
        let [x, y, width, height] = sides[..] else {
            let text = format!("part \"{part}\": needs data-box=\"x y width height\"");
            log.add(at, text);
            return None;
        };
        if text.contains("url(#") || text.contains("<use") {
            let text =
                format!("part \"{part}\": this picture cannot use gradients, clip-path or <use>");
            log.add(at, text);
            return None;
        }
        Some(format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{x} {y} {width} {height}\" width=\"{width}\" height=\"{height}\">{text}</svg>"
        ))
    }

    /// The outline of a part: its silhouette path grown by the part's data-line width and by `extra`.
    pub fn outline(&self, part: &str, extra: f64, log: &mut Log) -> Areas {
        let el = self.parts[part];
        let mut reader = Reader {
            drawing: self,
            part,
            log,
            out: vec![],
        };
        let found: Vec<Node> = el
            .descendants()
            .filter(|n| {
                n.tag_name().name() == "path"
                    && n.attribute("id").is_some_and(|id| id.ends_with("_s"))
            })
            .collect();
        let [silhouette] = found[..] else {
            let text = format!(
                "data-line needs exactly one path whose id ends in _s, found {}",
                found.len()
            );
            reader.error(el, &text);
            return vec![];
        };
        let path = reader.shape(silhouette);
        let width = reader.number(el, "data-line", 0.0) + extra;
        let drop = Affine::translate((0.0, OUTLINE_DROP));
        // Joined as areas: rings that run in opposite directions would cancel each other out.
        let inside = self.rings(&path, drop).simplify_shape(NonZero);
        let line = self.stroke(&path, 2.0 * width, Cap::Round, Join::Round);
        let mut grown = inside.overlay(&self.rings(&line, drop), OverlayRule::Union, NonZero);
        // Holes stay open in the colour but not in the line, which is drawn behind it.
        for area in &mut grown {
            area.truncate(1);
        }
        grown.simplify_shape(NonZero)
    }

    fn stroke(&self, path: &BezPath, width: f64, cap: Cap, join: Join) -> BezPath {
        let style = Stroke::new(width)
            .with_caps(cap)
            .with_join(join)
            .with_miter_limit(MITER_LIMIT);
        kurbo::stroke(
            path.iter(),
            &style,
            &Default::default(),
            self.tolerance / 2.0,
        )
    }

    /// An ellipse as an even polygon of at least twelve corners, so small ones stay round and symmetrical.
    fn round(&self, x: f64, y: f64, rx: f64, ry: f64) -> BezPath {
        let half = libm::acos(1.0 - self.tolerance / rx.max(ry).max(1.0));
        let steps = (PI / half).ceil().clamp(12.0, 256.0);
        let mut path = BezPath::new();
        for i in 0..steps as usize {
            let (sin, cos) = libm::sincos(TAU * i as f64 / steps);
            let p = (x + cos * rx, y + sin * ry);
            if i == 0 {
                path.move_to(p);
            } else {
                path.line_to(p);
            }
        }
        path.close_path();
        path
    }

    fn rings(&self, path: &BezPath, to: Affine) -> Vec<Ring> {
        let mut rings: Vec<Ring> = vec![];
        kurbo::flatten(to * path, self.tolerance, |el| match el {
            PathEl::MoveTo(p) => rings.push(vec![[p.x, p.y]]),
            PathEl::LineTo(p) => rings.last_mut().unwrap().push([p.x, p.y]),
            _ => {}
        });
        rings.retain(|ring| ring.len() > 2);
        rings
    }
}

struct Reader<'d, 'a> {
    drawing: &'d Drawing<'a>,
    part: &'d str,
    log: &'d mut Log,
    out: Vec<Layer>,
}

impl<'a> Reader<'_, 'a> {
    fn at(&self, el: Node) -> At<'a> {
        self.drawing.source.at(el.range().start)
    }

    fn error(&mut self, el: Node, text: &str) {
        self.log
            .add(self.at(el), format!("part \"{}\": {text}", self.part));
    }

    fn number(&mut self, el: Node, name: &str, default: f64) -> f64 {
        let Some(text) = el.attribute(name) else {
            return default;
        };
        text.trim().parse().unwrap_or_else(|_| {
            self.error(el, &format!("{name}=\"{text}\" is not a number"));
            default
        })
    }

    fn transform(&mut self, el: Node) -> Affine {
        let Some(text) = el.attribute("transform") else {
            return Affine::IDENTITY;
        };
        match text.parse::<svgtypes::Transform>() {
            Ok(t) => Affine::new([t.a, t.b, t.c, t.d, t.e, t.f]),
            Err(e) => {
                self.error(
                    el,
                    &format!("transform=\"{text}\" is not understood, {e} of it"),
                );
                Affine::IDENTITY
            }
        }
    }

    /// The element an `href` or `url(#...)` points at.
    fn target(&mut self, el: Node, what: &str, link: &str) -> Option<Node<'a, 'a>> {
        let id = link
            .trim_start_matches("url(")
            .trim_end_matches(')')
            .trim_start_matches('#');
        let found = self.drawing.ids.get(id).copied();
        if found.is_none() {
            self.error(el, &format!("{what} points at \"{id}\", which is missing"));
        }
        found
    }

    fn used(&mut self, el: Node) -> Option<Node<'a, 'a>> {
        let link = el
            .attribute("href")
            .or(el.attribute(("http://www.w3.org/1999/xlink", "href")));
        self.target(el, "<use>", link.unwrap_or(""))
    }

    fn collect(&mut self, el: Node<'a, 'a>, xf: Affine, clip: Option<&Areas>, style: &Style<'a>) {
        let name = el.tag_name().name();
        if IGNORED.contains(&name) {
            return;
        }
        if name == "use" {
            if let Some(target) = self.used(el) {
                let shift = (self.number(el, "x", 0.0), self.number(el, "y", 0.0));
                let to = xf * self.transform(el) * Affine::translate(shift);
                self.collect(target, to, clip, style);
            }
            return;
        }
        if name != "g" && !SHAPES.contains(&name) {
            self.error(el, &format!("<{name}> is not supported, draw it as a path"));
            return;
        }
        for a in el.attributes() {
            if !a.name().starts_with("data-") && !ATTRIBUTES.contains(&a.name()) {
                self.error(
                    el,
                    &format!("attribute {} is not supported on <{name}>", a.name()),
                );
            }
        }
        let xf = xf * self.transform(el);
        let mut clipped = None;
        if let Some(link) = el.attribute("clip-path") {
            let Some(shape) = self.clip(el, link, xf) else {
                return;
            };
            clipped = Some(match clip {
                Some(outer) => outer.overlay(&shape, OverlayRule::Intersect, NonZero),
                None => shape,
            });
        }
        let clip = clipped.as_ref().or(clip);
        // shortcut: a group's opacity is applied to each shape, so overlapping shapes inside it show through each other
        let style = Style {
            fill: el.attribute("fill").unwrap_or(style.fill),
            fill_opacity: self.number(el, "fill-opacity", style.fill_opacity),
            stroke: el.attribute("stroke").unwrap_or(style.stroke),
            stroke_opacity: self.number(el, "stroke-opacity", style.stroke_opacity),
            width: self.number(el, "stroke-width", style.width),
            cap: el.attribute("stroke-linecap").unwrap_or(style.cap),
            join: el.attribute("stroke-linejoin").unwrap_or(style.join),
            opacity: style.opacity * self.number(el, "opacity", 1.0),
        };
        if name == "g" {
            for kid in el.children().filter(Node::is_element) {
                self.collect(kid, xf, clip, &style);
            }
            return;
        }
        let path = self.shape(el);
        if style.fill != "none" {
            let rings = self.drawing.rings(&path, xf);
            let alpha = style.opacity * style.fill_opacity;
            self.emit(el, rings, clip, style.fill, alpha, xf);
        }
        if style.stroke != "none" {
            let cap = match style.cap {
                "round" => Cap::Round,
                "square" => Cap::Square,
                _ => Cap::Butt,
            };
            let join = match style.join {
                "round" => Join::Round,
                "bevel" => Join::Bevel,
                _ => Join::Miter,
            };
            let line = self.drawing.stroke(&path, style.width, cap, join);
            let mut rings = self.drawing.rings(&line, xf);
            if join == Join::Miter {
                // A corner past the limit is cut flat. The prototype left it full, close to a round one.
                let full = self.drawing.stroke(&path, style.width, cap, Join::Round);
                rings.extend(self.drawing.rings(&full, xf));
            }
            let alpha = style.opacity * style.stroke_opacity;
            self.emit(el, rings, clip, style.stroke, alpha, xf);
        }
    }

    fn emit(
        &mut self,
        el: Node,
        rings: Vec<Ring>,
        clip: Option<&Areas>,
        paint: &str,
        alpha: f64,
        xf: Affine,
    ) {
        let mut areas = rings.simplify_shape(NonZero);
        let Some(shape) = bounds(&areas) else {
            return;
        };
        let Some(paint) = self.paint(el, paint, shape, xf) else {
            return;
        };
        if let Some(clip) = clip {
            areas = areas.overlay(clip, OverlayRule::Intersect, NonZero);
        }
        if !areas.is_empty() {
            self.out.push(Layer {
                areas,
                paint,
                alpha,
            });
        }
    }

    fn clip(&mut self, el: Node, link: &str, xf: Affine) -> Option<Areas> {
        let target = self.target(el, "clip-path", link)?;
        let mut rings = vec![];
        for kid in target.children().filter(Node::is_element) {
            let source = if kid.tag_name().name() == "use" {
                self.used(kid)?
            } else {
                kid
            };
            if !SHAPES.contains(&source.tag_name().name()) {
                self.error(el, "the clip-path needs a path, or <use> of one");
                return None;
            }
            let to = xf * self.transform(kid);
            let path = self.shape(source);
            rings.extend(self.drawing.rings(&path, to));
        }
        Some(rings.simplify_shape(NonZero))
    }

    /// The element as a path, before its own transform.
    fn shape(&mut self, el: Node) -> BezPath {
        let drawing = self.drawing;
        let mut n = |name| self.number(el, name, 0.0);
        match el.tag_name().name() {
            "circle" => {
                let r = n("r");
                drawing.round(n("cx"), n("cy"), r, r)
            }
            "ellipse" => drawing.round(n("cx"), n("cy"), n("rx"), n("ry")),
            "rect" => {
                if el.has_attribute("rx") || el.has_attribute("ry") {
                    self.error(
                        el,
                        "a <rect> with round corners is not supported, draw it as a path",
                    );
                    return BezPath::new();
                }
                let (x, y) = (n("x"), n("y"));
                Rect::new(x, y, x + n("width"), y + n("height")).to_path(1e-3)
            }
            "polygon" => {
                let points = svgtypes::PointsParser::from(el.attribute("points").unwrap_or(""));
                let mut path = BezPath::new();
                for (i, p) in points.enumerate() {
                    if i == 0 {
                        path.move_to(p);
                    } else {
                        path.line_to(p);
                    }
                }
                path.close_path();
                path
            }
            _ => BezPath::from_svg(el.attribute("d").unwrap_or("")).unwrap_or_else(|e| {
                self.error(el, &format!("the path cannot be read: {e}"));
                BezPath::new()
            }),
        }
    }

    fn paint(&mut self, el: Node, text: &str, shape: Rect, xf: Affine) -> Option<Paint> {
        if !text.starts_with("url(") {
            return Some(Paint::Solid(self.color(el, text)?));
        }
        let grad = self.target(el, "the gradient", text)?;
        let name = grad.tag_name().name();
        if !["linearGradient", "radialGradient"].contains(&name) {
            self.error(el, &format!("{text} is not a gradient"));
            return None;
        }
        if grad.has_attribute("gradientTransform") || grad.has_attribute("href") {
            self.error(
                grad,
                &format!(
                    "gradient {text} uses gradientTransform or href, write its points out instead"
                ),
            );
            return None;
        }
        let per_shape = grad.attribute("gradientUnits") != Some("userSpaceOnUse");
        let mut stops = vec![];
        for s in grad.children().filter(Node::is_element) {
            let mut color = self.color(s, s.attribute("stop-color").unwrap_or("#000000"))?;
            color[3] = self.number(s, "stop-opacity", 1.0);
            stops.push((self.number(s, "offset", 0.0), color));
        }
        if stops.is_empty() {
            self.error(grad, &format!("gradient {text} has no colours"));
            return None;
        }
        let place = |x: f64, y: f64| -> Point {
            if per_shape {
                [shape.x0 + x * shape.width(), shape.y0 + y * shape.height()]
            } else {
                let p = xf * kurbo::Point::new(x, y);
                [p.x, p.y]
            }
        };
        let mut n = |name, default| self.number(grad, name, default);
        if name == "linearGradient" {
            let from = place(n("x1", 0.0), n("y1", 0.0));
            let to = place(n("x2", 0.0), n("y2", 0.0));
            return Some(Paint::Linear { from, to, stops });
        }
        if per_shape {
            self.error(
                grad,
                &format!("radial gradient {text} needs gradientUnits=\"userSpaceOnUse\""),
            );
            return None;
        }
        Some(Paint::Radial {
            center: place(n("cx", 0.0), n("cy", 0.0)),
            radius: n("r", 1.0) * xf.determinant().abs().sqrt(),
            stops,
        })
    }

    fn color(&mut self, el: Node, text: &str) -> Option<Rgba> {
        let found = color(text);
        if found.is_none() {
            self.error(el, &format!("colour \"{text}\" is not a #RRGGBB value"));
        }
        found
    }
}

pub fn color(text: &str) -> Option<Rgba> {
    let c: svgtypes::Color = text.starts_with('#').then(|| text.parse().ok())??;
    Some([c.red, c.green, c.blue, c.alpha].map(|x| f64::from(x) / 255.0))
}

pub fn vec(p: Point) -> kurbo::Vec2 {
    kurbo::Vec2::new(p[0], p[1])
}

pub fn bounds(areas: &Areas) -> Option<Rect> {
    let mut points = areas.iter().flatten().flatten();
    let first = points.next()?;
    let start = Rect::new(first[0], first[1], first[0], first[1]);
    Some(points.fold(start, |r, p| r.union_pt((p[0], p[1]))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(areas: &Areas) -> f64 {
        let ring = |r: &Ring| {
            (0..r.len())
                .map(|i| vec(r[i]).cross(vec(r[(i + 1) % r.len()])) / 2.0)
                .sum::<f64>()
        };
        areas.iter().flatten().map(ring).sum()
    }

    /// Areas of the layers and of the outline of one part, and the problems found.
    fn drawn(inside: &str) -> (Vec<f64>, f64, Log) {
        let text = format!("<svg xmlns=\"http://www.w3.org/2000/svg\">{inside}</svg>");
        let source = Source {
            name: "drawing.svg",
            text: &text,
        };
        let doc = Document::parse(&text).unwrap();
        let mut log = Log::default();
        let drawing = Drawing::new(&doc, source, 1.0, &mut log);
        let layers = drawing.layers("p", &mut log);
        let outline = if drawing.has_outline("p") {
            area(&drawing.outline("p", 0.0, &mut log))
        } else {
            0.0
        };
        (
            layers.iter().map(|l| area(&l.areas)).collect(),
            outline,
            log,
        )
    }

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < b * 0.005, "{a} is not {b}");
    }

    #[test]
    fn reads_shapes_strokes_holes_clips_and_copies() {
        let (areas, outline, log) = drawn(
            r##"<g id="p" data-line="5">
              <path id="p_s" fill="#FF0000" d="M0 0H100V100H0Z"/>
              <circle cx="50" cy="50" r="10"/>
              <path d="M0 0h100v100h-100z M20 20v10h10v-10z"/>
              <path fill="none" stroke="#000000" stroke-width="4" stroke-linecap="round" d="M10 50L90 50"/>
              <g clip-path="url(#c)"><circle cx="100" cy="50" r="20"/></g>
              <use href="#p_s" x="7" transform="scale(2)"/>
              <clipPath id="c"><use href="#p_s"/></clipPath>
            </g>"##,
        );
        assert!(log.0.is_empty(), "{:?}", log.0);
        let wanted = [
            10000.0,
            100.0 * PI,
            9900.0,
            320.0 + 4.0 * PI,
            200.0 * PI,
            40000.0,
        ];
        for (a, b) in areas.iter().zip(wanted) {
            near(*a, b);
        }
        assert_eq!(areas.len(), wanted.len());
        near(outline, 10000.0 + 4.0 * 500.0 + 25.0 * PI);
    }

    #[test]
    fn an_outline_is_whole_whichever_way_its_path_runs() {
        for d in [
            "M0 0H100V100H0Z",
            "M0 0V100H100V0Z",
            "M0 0H100V100H0Z M20 20H60V60H20Z",
        ] {
            let text = format!("<g id=\"p\" data-line=\"5\"><path id=\"p_s\" d=\"{d}\"/></g>");
            let (_, outline, _) = drawn(&text);
            near(outline, 10000.0 + 4.0 * 500.0 + 25.0 * PI);
        }
    }

    #[test]
    fn says_what_it_cannot_draw_and_where() {
        let cases = [
            ("<g id=\"p\">\n<text/></g>", "<text> is not supported"),
            (
                "<g id=\"p\">\n<rect style=\"\"/></g>",
                "attribute style is not supported",
            ),
            (
                "<g id=\"p\">\n<path d=\"M0 0 L5\"/></g>",
                "the path cannot be read",
            ),
            (
                "<g id=\"p\">\n<path fill=\"red\" d=\"M0 0h9v9z\"/></g>",
                "colour \"red\"",
            ),
            (
                "<g id=\"p\">\n<path fill=\"url(#g)\" d=\"M0 0h9v9z\"/></g>",
                "points at \"g\"",
            ),
            ("<g id=\"p\"/>\n<g id=\"p\"/>", "used twice"),
        ];
        for (text, wanted) in cases {
            let (_, _, log) = drawn(text);
            let found = log.0.iter().find(|p| p.text.contains(wanted));
            assert_eq!(
                found
                    .unwrap_or_else(|| panic!("{wanted}: {:?}", log.0))
                    .line,
                Some(2)
            );
        }
    }
}
