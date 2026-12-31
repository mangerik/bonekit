//! Reads the drawing: a group or a shape with the name of a part is that part, made of filled areas with a paint.

use std::collections::{HashMap, HashSet};
use std::f64::consts::{PI, TAU};
use std::fmt;
use std::rc::Rc;

use i_overlay::core::fill_rule::FillRule::{self, EvenOdd, NonZero};
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::simplify::SimplifyShape;
use i_overlay::float::single::SingleFloatOverlay;
use kurbo::{Affine, BezPath, Cap, Join, ParamCurveArclen as _, PathEl, Rect, Shape as _, Stroke};
use roxmltree::{Document, Node};
use simplecss::{AttributeOperator, DeclarationTokenizer, PseudoClass, StyleSheet};
use svgtypes::Paint::FuncIRI;
use svgtypes::{Color, LengthUnit};

use crate::problem::{At, Log, Source};

pub mod around;
pub mod edit;
pub mod merge;
pub mod points;
pub mod scene;

pub type Point = [f64; 2];
pub type Ring = Vec<Point>;
/// Areas: each has an outer ring and then its holes, which run the other way round.
pub type Areas = Vec<Vec<Ring>>;

/// Largest gap between a curve and its flattened line, in drawing units.
pub const TOLERANCE: f64 = 0.03;
/// The points of a curve are put on steps of a billionth of a unit before the curve is cut into lines. kurbo works out
/// arcs, turns and the edges of strokes with the sine and cosine of the operating system inside the editor, and with
/// those of `libm` in the program, because the window library switches that. They differ by about 1e-13, and the cutting can
/// make 0.001 of it. The steps make a difference between editor and program very unlikely, but not impossible: a point
/// may still lie so close to the middle between two steps that the last digit decides. See editor/tests/same_bytes.rs.
const STEPS: f64 = (1u64 << 30) as f64;
/// Outlines sit a little lower than the part, as if lit from above.
const OUTLINE_DROP: f64 = 1.5;
/// Space around a part that is cut out as a picture without a data-box.
const BOX_AIR: f64 = 2.0;

/// Where a drawing does not say. SVG itself says 4. The prototype cut sharp corners earlier, and the drawings were made
/// with that.
const MITER_LIMIT: f64 = 2.0;
/// More of them in one line are a mistake in the file, and would take the memory of a game.
const MOST_DASHES: f64 = 4000.0;
/// No number of a drawing is larger, and nothing lies further out. What cuts the shapes ends the program where one is much
/// larger, and a curve that long would be cut into lines without end.
const FAR: f64 = 1e9;
/// A piece of a line that is shorter may have no direction any more.
const SPECK: f64 = 1e-4;
const NO_PLACE: &str = "is pressed flat or drawn too far out, by a number in it or around it";

/// Elements inside one another, those that `<use>` brings along too. Our own drawings have 7. A function calls itself for
/// each, so more of them would end the program.
const DEEPEST: usize = 128;
/// Elements that `<use>` may add to those in the file, where a long one counts as several. A few lines can ask for more
/// than any memory holds. All of our largest drawing is a thousand elements.
const MOST_COPIED: usize = 100_000;

pub const SVG: &str = "http://www.w3.org/2000/svg";
pub const SHAPES: [&str; 7] = [
    "path", "circle", "ellipse", "rect", "polygon", "polyline", "line",
];
/// Not drawn where they stand.
const IGNORED: [&str; 9] = [
    "clipPath",
    "defs",
    "desc",
    "linearGradient",
    "metadata",
    "radialGradient",
    "style",
    "symbol",
    "title",
];
/// What an element may say without a word about it here. Attributes of drawing programs have a namespace and are skipped.
#[rustfmt::skip]
const ATTRIBUTES: [&str; 47] = [
    "id", "class", "style", "transform", "href",
    "d", "cx", "cy", "r", "rx", "ry", "x", "y", "width", "height", "points", "x1", "y1", "x2", "y2", "pathLength",
    "fill", "fill-opacity", "fill-rule", "opacity", "clip-path", "clip-rule", "color", "display", "visibility",
    "stroke", "stroke-opacity", "stroke-width", "stroke-linecap", "stroke-linejoin", "stroke-miterlimit",
    "stroke-dasharray", "stroke-dashoffset", "filter", "mask", "marker-start", "marker-mid", "marker-end",
    "mix-blend-mode", "paint-order", "vector-effect", "overflow",
];
/// Properties that would change the picture in a way that is not supported, and the values that do not.
const REFUSED: [(&str, &[&str]); 8] = [
    ("filter", &["none"]),
    ("mask", &["none"]),
    ("marker-start", &["none"]),
    ("marker-mid", &["none"]),
    ("marker-end", &["none"]),
    ("mix-blend-mode", &["normal"]),
    (
        "paint-order",
        &[
            "normal",
            "fill",
            "fill stroke",
            "fill stroke markers",
            "fill markers stroke",
            "stroke",
            "stroke fill",
            "stroke fill markers",
            "stroke markers",
            "stroke markers fill",
        ],
    ),
    ("vector-effect", &["none"]),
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
        /// From the drawing to where the gradient is round, for one that is stretched.
        round: Affine,
        stops: Vec<Stop>,
    },
}

impl Paint {
    /// How much it covers of what lies under it, or nothing for a gradient that fades.
    fn even(&self) -> f64 {
        match self {
            Paint::Solid(c) => c[3],
            Paint::Linear { stops, .. } | Paint::Radial { stops, .. } => {
                let first = stops[0].1[3];
                let even = stops.iter().all(|s| s.1[3] == first);
                if even { first } else { 0.0 }
            }
        }
    }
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
    sheet: StyleSheet<'a>,
    tolerance: f64,
}

#[derive(Clone)]
struct Style<'a> {
    fill: &'a str,
    fill_opacity: f64,
    fill_rule: FillRule,
    stroke: &'a str,
    stroke_opacity: f64,
    width: f64,
    cap: &'a str,
    join: &'a str,
    miter: Option<f64>,
    dashes: Rc<Dashes>,
    /// The stroke lies behind the fill.
    behind: bool,
    opacity: f64,
    visible: bool,
}

/// What of a line is drawn and what is left out, by turns, in the coordinates of the shape. Nothing for all of it.
#[derive(Clone, PartialEq, Debug, Default)]
struct Dashes {
    pattern: Vec<f64>,
    /// How far in the pattern the line begins.
    from: f64,
}

/// What an element passes on to everything inside it.
#[derive(Clone)]
struct State<'a> {
    to: Affine,
    clip: Option<Rc<Areas>>,
    style: Style<'a>,
}

impl State<'_> {
    /// Around the whole drawing.
    fn outside() -> Self {
        let style = Style {
            fill: "#000000",
            fill_opacity: 1.0,
            fill_rule: NonZero,
            stroke: "none",
            stroke_opacity: 1.0,
            width: 1.0,
            cap: "butt",
            join: "miter",
            miter: None,
            dashes: Rc::default(),
            behind: false,
            opacity: 1.0,
            visible: true,
        };
        State {
            to: Affine::IDENTITY,
            clip: None,
            style,
        }
    }
}

/// An element as the style sheet sees it.
struct Styled<'a>(Node<'a, 'a>);

impl simplecss::Element for Styled<'_> {
    fn parent_element(&self) -> Option<Self> {
        self.0.parent_element().map(Styled)
    }
    fn prev_sibling_element(&self) -> Option<Self> {
        self.0.prev_sibling_element().map(Styled)
    }
    fn has_local_name(&self, name: &str) -> bool {
        self.0.tag_name().name() == name
    }
    fn attribute_matches(&self, name: &str, operator: AttributeOperator) -> bool {
        self.0.attribute(name).is_some_and(|v| operator.matches(v))
    }
    fn pseudo_class_matches(&self, class: PseudoClass) -> bool {
        matches!(class, PseudoClass::FirstChild) && self.prev_sibling_element().is_none()
    }
}

/// The names an element goes by: its id, and the name that Inkscape and Affinity show for it.
fn names<'a>(el: Node<'a, 'a>) -> impl Iterator<Item = &'a str> {
    let shown = el.attributes().filter(|a| {
        let space = a.namespace().unwrap_or("");
        (a.name() == "label" && space.contains("inkscape"))
            || (a.name() == "id" && space.contains("serif"))
    });
    el.attribute("id")
        .into_iter()
        .chain(shown.map(|a| a.value()))
}

/// Why nothing at all can be read of a drawing.
#[derive(Debug)]
pub struct Unread {
    /// Counted from 1.
    pub line: usize,
    text: String,
}

impl fmt::Display for Unread {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// Many drawing programs start the file with a DOCTYPE. A drawing that would never come to an end is refused here, before
/// anything follows it.
pub fn parse(text: &str) -> Result<Document<'_>, Unread> {
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let doc = Document::parse_with_options(text, options).map_err(|e| Unread {
        line: e.pos().row as usize,
        text: e.to_string(),
    })?;
    let root = doc.root_element();
    let named = root
        .descendants()
        .filter_map(|el| Some((el.attribute("id")?, el)));
    let mut unfolding = Unfolding {
        ids: named.collect(),
        known: HashMap::new(),
    };
    unfolding.size(root, 1).map_err(|(el, text)| Unread {
        line: doc.text_pos_at(el.range().start).row as usize,
        text: text.into(),
    })?;
    Ok(doc)
}

/// What a drawing becomes when every `<use>` is replaced by what it points at.
struct Unfolding<'a> {
    ids: HashMap<&'a str, Node<'a, 'a>>,
    /// None while it is still being looked at.
    known: HashMap<roxmltree::NodeId, Option<Size>>,
}

#[derive(Clone, Copy)]
struct Size {
    deep: usize,
    /// How much there is of it, and how much of that `<use>` has added.
    all: usize,
    copied: usize,
}

impl<'a> Unfolding<'a> {
    /// `level` is how deep the element lies. Or which element cannot be followed, and why.
    fn size(
        &mut self,
        el: Node<'a, 'a>,
        level: usize,
    ) -> Result<Size, (Node<'a, 'a>, &'static str)> {
        let too_deep = (
            el,
            "this lies in more than 128 groups inside one another, take some of them away",
        );
        if level > DEEPEST {
            return Err(too_deep);
        }
        if let Some(Some(known)) = self.known.get(&el.id()) {
            // What it holds may lie deeper here than where it was met first.
            return match level + known.deep - 1 > DEEPEST {
                true => Err(too_deep),
                false => Ok(*known),
            };
        }
        self.known.insert(el.id(), None);
        let long: usize = el.attributes().map(|a| a.value().len()).sum();
        let mut size = Size {
            deep: 1,
            all: 1 + long / 100,
            copied: 0,
        };
        for kid in el.children().filter(Node::is_element) {
            let kid = self.size(kid, level + 1)?;
            size.deep = size.deep.max(1 + kid.deep);
            size.all = size.all.saturating_add(kid.all);
            size.copied = size.copied.saturating_add(kid.copied);
        }
        // Also in a file that does not say that it is SVG, which is drawn as well.
        let copies = el.tag_name().name() == "use";
        let target = copies.then(|| target_id(href(el).unwrap_or("")));
        if let Some(target) = target.and_then(|id| self.ids.get(id).copied()) {
            if let Some(None) = self.known.get(&target.id()) {
                return Err((el, "this <use> shows itself, so it would never end"));
            }
            let of = self.size(target, level + 1)?;
            size.deep = size.deep.max(1 + of.deep);
            size.all = size.all.saturating_add(of.all);
            size.copied = size.copied.saturating_add(of.all);
        }
        if size.copied > MOST_COPIED {
            return Err((
                el,
                "<use> repeats more shapes than Bonekit can draw, use fewer copies",
            ));
        }
        self.known.insert(el.id(), Some(size));
        Ok(size)
    }
}

/// How much is drawn.
#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Count {
    /// Elements that draw, cut or repeat something: paths, circles and so on, and `<use>`.
    pub shapes: usize,
    /// Different colours, those of gradients too.
    pub colours: usize,
}

/// What makes a small drawing look old.
pub struct Finish {
    pub gradient: bool,
    /// A shape that is filled in one colour and has a line of another one round it.
    pub outline: bool,
}

/// See `count` in lib.rs. A group counts with everything it refers to, such as a gradient.
pub fn count(text: &str, groups: &[&str]) -> Option<(Count, Vec<Count>)> {
    let doc = parse(text).ok()?;
    let drawing = Drawing::new(&doc, Source { name: "", text }, 1.0, &mut Log::default());
    let of = |roots: Vec<Node>| {
        let (mut seen, mut colours) = (HashSet::new(), HashSet::new());
        let mut shapes = 0;
        for el in roots.iter().flat_map(|r| r.descendants()) {
            // What is referred to may lie inside as well.
            if !el.is_element() || !seen.insert(el.id()) {
                continue;
            }
            let kind = el.tag_name().name();
            shapes += usize::from(kind == "use" || SHAPES.contains(&kind));
            let named = ["fill", "stroke", "stop-color"];
            let named = named.iter().filter_map(|n| drawing.property(el, n));
            colours.extend(
                named
                    .filter_map(|c| c.parse::<Color>().ok())
                    .filter(|c| c.alpha > 0)
                    .map(|c| (c.red, c.green, c.blue)),
            );
        }
        Count {
            shapes,
            colours: colours.len(),
        }
    };
    let group = |name: &&str| match drawing.parts.get(name) {
        Some(el) => of(drawing.reached(*el, text)),
        None => of(vec![]),
    };
    let groups = groups.iter().map(group).collect();
    Some((of(vec![doc.root_element()]), groups))
}

/// See `finish` in lib.rs.
pub fn finish(text: &str) -> Option<Finish> {
    let doc = parse(text).ok()?;
    let drawing = Drawing::new(&doc, Source { name: "", text }, 1.0, &mut Log::default());
    let mut drawn = doc.descendants();
    let gradient = ["linearGradient", "radialGradient"];
    let gradient = drawn
        .clone()
        .any(|el| gradient.contains(&el.tag_name().name()));
    let outline = drawn.any(|el| {
        let of = |name| el.ancestors().find_map(|a| drawing.property(a, name));
        let [fill, stroke] = [
            of("fill").unwrap_or("black"),
            of("stroke").unwrap_or("none"),
        ];
        let width = of("stroke-width").and_then(|w| w.parse::<f64>().ok());
        let seen = fill != "none" && stroke != "none" && width != Some(0.0);
        SHAPES.contains(&el.tag_name().name()) && seen && fill != stroke
    });
    Some(Finish { gradient, outline })
}

/// See `drawings` in lib.rs.
pub fn sources(text: &str) -> Option<HashMap<String, String>> {
    let doc = parse(text).ok()?;
    let drawing = Drawing::new(&doc, Source { name: "", text }, 1.0, &mut Log::default());
    let sheets = doc.descendants().filter(|e| e.has_tag_name((SVG, "style")));
    let sheets: String = sheets.filter_map(|e| e.text()).collect();
    let source = |el: &Node| {
        let reached = drawing.reached(*el, text);
        let pieces = reached.iter().map(|el| &text[el.range()]);
        sheets.clone() + &pieces.collect::<String>()
    };
    let parts = drawing.parts.iter();
    Some(
        parts
            .map(|(name, el)| (name.to_string(), source(el)))
            .collect(),
    )
}

impl<'a> Drawing<'a> {
    /// `grain` above 1 drops detail that a character shown small cannot show.
    pub fn new(doc: &'a Document<'a>, source: Source<'a>, grain: f64, log: &mut Log) -> Self {
        let root = doc.root_element();
        if root.tag_name().name() != "svg" {
            log.add(source.whole(), "the drawing is not an <svg> file");
        }
        let mut ids = HashMap::new();
        let mut parts = HashMap::new();
        let mut sheet = StyleSheet::new();
        for el in root.descendants() {
            if let Some(id) = el.attribute("id")
                && ids.insert(id, el).is_some()
            {
                log.add(
                    source.at(el.range().start),
                    format!("id \"{id}\" is used twice"),
                );
            }
            if el.tag_name().name() == "style" {
                for text in el.children().filter_map(|t| t.text()) {
                    sheet.parse_more(text);
                }
            }
            let drawn = el.tag_name().name() == "g" || SHAPES.contains(&el.tag_name().name());
            let aside = |a: Node| IGNORED.contains(&a.tag_name().name());
            if drawn && !el.ancestors().any(aside) {
                for name in names(el) {
                    // An id is sure, a shown name may be there twice.
                    if el.attribute("id") == Some(name) || !parts.contains_key(name) {
                        parts.insert(name, el);
                    }
                }
            }
        }
        Drawing {
            source,
            ids,
            parts,
            sheet,
            tolerance: TOLERANCE * grain,
        }
    }

    /// The element with this id.
    pub fn named(&self, id: &str) -> Option<Node<'a, 'a>> {
        self.ids.get(id).copied()
    }

    /// Everything that can be a part.
    pub fn names(&self) -> impl Iterator<Item = &'a str> {
        self.parts.keys().copied()
    }

    pub fn has(&self, part: &str) -> bool {
        self.parts.contains_key(part)
    }

    /// The width of the outline that the drawing asks for.
    pub fn line(&self, part: &str, log: &mut Log) -> Option<f64> {
        let el = self.parts[part];
        el.attribute("data-line")?;
        Some(self.reader(part, log).number(el, "data-line", 0.0))
    }

    fn reader<'d>(&'d self, part: &'d str, log: &'d mut Log) -> Reader<'d, 'a> {
        Reader {
            drawing: self,
            part,
            log,
            out: vec![],
        }
    }

    /// An element and everything it refers to, such as a gradient.
    fn reached(&self, el: Node<'a, 'a>, text: &str) -> Vec<Node<'a, 'a>> {
        let (mut open, mut seen, mut out) = (vec![el], vec![], vec![]);
        while let Some(el) = open.pop() {
            out.push(el);
            // "#name" in quotes or in url(...).
            for piece in text[el.range()].split('#').skip(1) {
                let end = piece.find(['"', '\'', ')']).unwrap_or(0);
                if let Some(other) = self.ids.get(&piece[..end])
                    && !seen.contains(&other.id())
                {
                    seen.push(other.id());
                    open.push(*other);
                }
            }
        }
        out
    }

    /// What `style="..."` says about an element, or a `<style>` sheet, or else its own attribute.
    pub fn property(&self, el: Node<'a, 'a>, name: &str) -> Option<&'a str> {
        let own = DeclarationTokenizer::from(el.attribute("style").unwrap_or(""));
        let own = own.filter(|d| d.name == name).last();
        // Sorted by weight, the strongest rule last.
        let rules = self.sheet.rules.iter().rev();
        let mut of_sheet = rules
            .filter(|r| r.selector.matches(&Styled(el)))
            .filter_map(|r| r.declarations.iter().rfind(|d| d.name == name));
        own.map(|d| d.value)
            .or_else(|| of_sheet.next().map(|d| d.value))
            .or_else(|| el.attribute(name))
            .map(str::trim)
            .filter(|v| *v != "inherit")
    }

    /// The coloured areas of a part, back to front.
    pub fn layers(&self, part: &str, log: &mut Log) -> Vec<Layer> {
        let mut state = State::outside();
        let el = self.parts[part];
        let mut reader = self.reader(part, log);
        // Drawing programs put layers, artboards and frames around the parts. Those may be hidden, and the part as well:
        // what shows up only at times is in the way while drawing.
        // The part itself is entered when it is drawn. Twice, it would be moved and faded twice.
        let mut around: Vec<Node> = el.ancestors().skip(1).filter(Node::is_element).collect();
        around.reverse();
        for el in around {
            let Some(inner) = reader.enter(el, &state) else {
                return vec![];
            };
            state = inner;
        }
        state.style.visible = true;
        reader.draw(el, &state);
        if reader.out.is_empty() {
            reader.error(el, "draws nothing");
        }
        // A group around it that is seen through fades it as one thing too.
        let around = state.style.opacity;
        let out = reader.out.into_iter().map(|l| (0, l)).collect();
        let out = see_through(out, around, around).into_iter();
        out.map(|l| l.1).collect()
    }

    /// Where an element lies in the drawing.
    fn place(&self, el: Node<'a, 'a>, reader: &mut Reader<'_, 'a>) -> Affine {
        let around = el.ancestors().filter(Node::is_element);
        around.fold(Affine::IDENTITY, |to, el| reader.transform(el) * to)
    }

    /// A part as an SVG document of its own, cut to its data-box.
    pub fn standalone(&self, part: &str, log: &mut Log) -> Option<String> {
        let el = self.parts[part];
        let at = self.source.at(el.range().start);
        let text = &self.source.text[el.range()];
        let [x, y, width, height] = match el.attribute("data-box") {
            Some(sides) => {
                let sides = svgtypes::NumberListParser::from(sides);
                let sides: Vec<f64> = sides.map_while(Result::ok).filter(|x| near(*x)).collect();
                let [x, y, width, height] = sides[..] else {
                    let text = format!("part \"{part}\": needs data-box=\"x y width height\"");
                    log.add(at, text);
                    return None;
                };
                [x, y, width, height]
            }
            // Figma and Affinity cannot write data-box. The box is then what the part covers, on whole units and with
            // some air, so that soft edges are not cut.
            None => {
                let layers = self.layers(part, log);
                let areas: Areas = layers.into_iter().flat_map(|l| l.areas).collect();
                let b = bounds(&areas)?;
                let (x, y) = (b.x0.floor() - BOX_AIR, b.y0.floor() - BOX_AIR);
                [x, y, b.x1.ceil() + BOX_AIR - x, b.y1.ceil() + BOX_AIR - y]
            }
        };
        if ["url(#", "<use", "class="].iter().any(|t| text.contains(t)) {
            let text = format!(
                "part \"{part}\": this picture cannot use gradients, clip-path, <use> or class"
            );
            log.add(at, text);
            return None;
        }
        let mut text = text.to_string();
        let around = el.parent_element().expect("inside <svg>");
        let to = self.place(around, &mut self.reader(part, log));
        if to != Affine::IDENTITY {
            let [a, b, c, d, e, f] = to.as_coeffs();
            text = format!("<g transform=\"matrix({a} {b} {c} {d} {e} {f})\">{text}</g>");
        }
        Some(format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{x} {y} {width} {height}\" width=\"{width}\" height=\"{height}\">{text}</svg>"
        ))
    }

    /// The outline of a part: its silhouette grown by `width`.
    pub fn outline(&self, part: &str, width: f64, log: &mut Log) -> Areas {
        let el = self.parts[part];
        let mut reader = self.reader(part, log);
        if !near(width) {
            reader.error(el, "its outline is too wide to be drawn");
            return vec![];
        }
        let found: Vec<Node> = el
            .descendants()
            .filter(|n| {
                SHAPES.contains(&n.tag_name().name()) && names(*n).any(|name| name.ends_with("_s"))
            })
            .collect();
        let [silhouette] = found[..] else {
            let text = format!(
                "an outline needs exactly one path whose id ends in _s, found {}",
                found.len()
            );
            reader.error(el, &text);
            return vec![];
        };
        let to = self.place(silhouette, &mut reader);
        let path = to * reader.shape(silhouette, to);
        let drop = Affine::translate((0.0, OUTLINE_DROP));
        // Joined as areas: rings that run in opposite directions would cancel each other out.
        let inside = self.rings(&path, drop).simplify_shape(NonZero);
        let line = self.stroke(
            &path,
            2.0 * width,
            Cap::Round,
            Join::Round,
            None,
            None,
            drop,
        );
        let mut grown = inside.overlay(&self.rings(&line, drop), OverlayRule::Union, NonZero);
        // Holes stay open in the colour but not in the line, which is drawn behind it.
        for area in &mut grown {
            area.truncate(1);
        }
        grown.simplify_shape(NonZero)
    }

    /// `to` is where it goes afterwards.
    #[allow(clippy::too_many_arguments)]
    fn stroke(
        &self,
        path: &BezPath,
        width: f64,
        cap: Cap,
        join: Join,
        miter: Option<f64>,
        dashes: Option<&Dashes>,
        to: Affine,
    ) -> BezPath {
        let (from, pattern) = dashes.map_or((0.0, &[][..]), |d| (d.from, &d.pattern));
        let style = Stroke::new(width)
            .with_dashes(from, pattern)
            .with_caps(cap)
            .with_join(join)
            .with_miter_limit(miter.unwrap_or(MITER_LIMIT));
        let line = |path: &BezPath, style: &Stroke| {
            let fine = self.tolerance / growth(to) / 2.0;
            kurbo::stroke(path.iter(), style, &Default::default(), fine)
        };
        let out = line(path, &style);
        if lies_within(&out, 1e3 * FAR) {
            return out;
        }
        let long = |x: &f64| if *x < SPECK { 0.0 } else { *x };
        let pattern: Vec<f64> = pattern.iter().map(long).collect();
        let pattern = pattern.iter().any(|x| *x > 0.0).then_some(pattern);
        let style = style.with_dashes(from, pattern.unwrap_or_default());
        let out = line(&without_specks(path), &style);
        match lies_within(&out, 1e3 * FAR) {
            true => out,
            false => BezPath::new(),
        }
    }

    /// An ellipse as an even polygon of at least twelve corners, so small ones stay round and symmetrical.
    fn round(&self, [x, y]: Point, [rx, ry]: Point, to: Affine) -> BezPath {
        let grown = growth(to) * rx.max(ry);
        let half = libm::acos(1.0 - self.tolerance / grown.max(1.0));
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
        let even = |p: kurbo::Point| {
            kurbo::Point::new((p.x * STEPS).round() / STEPS, (p.y * STEPS).round() / STEPS)
        };
        let even = (to * path).into_iter().map(|el| match el {
            PathEl::MoveTo(p) => PathEl::MoveTo(even(p)),
            PathEl::LineTo(p) => PathEl::LineTo(even(p)),
            PathEl::QuadTo(p, q) => PathEl::QuadTo(even(p), even(q)),
            PathEl::CurveTo(p, q, r) => PathEl::CurveTo(even(p), even(q), even(r)),
            PathEl::ClosePath => PathEl::ClosePath,
        });
        kurbo::flatten(even, self.tolerance, |el| match el {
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

    /// A plain number or one in px.
    fn number(&mut self, el: Node<'a, 'a>, name: &str, default: f64) -> f64 {
        self.measure(el, name, default, false)
    }

    /// A part of 1, which may be written as a percentage.
    fn share(&mut self, el: Node<'a, 'a>, name: &str, default: f64) -> f64 {
        self.measure(el, name, default, true)
    }

    fn measure(&mut self, el: Node<'a, 'a>, name: &str, default: f64, share: bool) -> f64 {
        let Some(text) = self.drawing.property(el, name) else {
            return default;
        };
        let wrong = match text.parse::<svgtypes::Length>() {
            Ok(x) if !near(x.number) => "is too large a number",
            Ok(x) if [LengthUnit::None, LengthUnit::Px].contains(&x.unit) => return x.number,
            Ok(x) if share && x.unit == LengthUnit::Percent => return x.number / 100.0,
            _ => "is not a number",
        };
        self.error(el, &format!("{name}=\"{text}\" {wrong}"));
        default
    }

    fn dashes(&mut self, el: Node<'a, 'a>, outer: &Rc<Dashes>) -> Rc<Dashes> {
        let said = self.drawing.property(el, "stroke-dasharray");
        if said.is_none() && self.drawing.property(el, "stroke-dashoffset").is_none() {
            return outer.clone();
        }
        let from = self.number(el, "stroke-dashoffset", outer.from);
        let pattern = said.map_or(Some(outer.pattern.clone()), |text| {
            if text == "none" {
                return Some(vec![]);
            }
            let plain = |x: svgtypes::Length| {
                let known = [LengthUnit::None, LengthUnit::Px].contains(&x.unit);
                (known && near(x.number) && x.number >= 0.0).then_some(x.number)
            };
            let all = svgtypes::LengthListParser::from(text);
            let mut all: Vec<f64> = all.map(|x| plain(x.ok()?)).collect::<Option<_>>()?;
            if all.len() % 2 == 1 {
                all.extend(all.clone());
            }
            Some(all)
        });
        let pattern = pattern.unwrap_or_else(|| {
            let text = said.unwrap_or_default();
            let says = format!("stroke-dasharray=\"{text}\" is not a list of lengths");
            self.error(el, &says);
            vec![]
        });
        // Without any length there is nothing to go by, and the line stays whole.
        let whole = pattern.iter().all(|x| *x == 0.0);
        let pattern = if whole { vec![] } else { pattern };
        Rc::new(Dashes { pattern, from })
    }

    fn transform(&mut self, el: Node) -> Affine {
        self.matrix(el, "transform")
    }

    fn gradient_transform(&mut self, el: Node) -> Affine {
        self.matrix(el, "gradientTransform")
    }

    fn matrix(&mut self, el: Node, name: &str) -> Affine {
        let Some(text) = el.attribute(name) else {
            return Affine::IDENTITY;
        };
        match text.parse::<svgtypes::Transform>() {
            Ok(t) if [t.a, t.b, t.c, t.d, t.e, t.f].into_iter().all(near) => {
                Affine::new([t.a, t.b, t.c, t.d, t.e, t.f])
            }
            Ok(_) => {
                self.error(el, &format!("{name}=\"{text}\" has too large a number"));
                Affine::IDENTITY
            }
            Err(e) => {
                self.error(
                    el,
                    &format!("{name}=\"{text}\" is not understood, {e} of it"),
                );
                Affine::IDENTITY
            }
        }
    }

    /// The element an `href` or `url(#...)` points at.
    fn target(&mut self, el: Node, what: &str, link: &str) -> Option<Node<'a, 'a>> {
        let id = target_id(link);
        let found = self.drawing.ids.get(id).copied();
        if found.is_none() {
            self.error(el, &format!("{what} points at \"{id}\", which is missing"));
        }
        found
    }

    fn used(&mut self, el: Node<'a, 'a>) -> Option<Node<'a, 'a>> {
        self.target(el, "<use>", href(el).unwrap_or(""))
    }

    /// What an element passes on to its inside, or None when nothing of that can be drawn.
    fn enter(&mut self, el: Node<'a, 'a>, outer: &State<'a>) -> Option<State<'a>> {
        let name = el.tag_name().name();
        for a in el.attributes() {
            // Notes, and what is read to somebody who does not see the picture.
            let noted = ["data-", "aria-"].iter().any(|n| a.name().starts_with(n));
            let known = noted || ATTRIBUTES.contains(&a.name());
            if a.namespace().is_none() && name != "svg" && !known {
                self.error(
                    el,
                    &format!("attribute {} is not supported on <{name}>", a.name()),
                );
            }
        }
        for (property, harmless) in REFUSED {
            if let Some(value) = self.drawing.property(el, property)
                && !harmless.contains(&value)
            {
                self.error(
                    el,
                    &format!("{property} is not supported, draw it as shapes"),
                );
            }
        }
        let mut styles = DeclarationTokenizer::from(el.attribute("style").unwrap_or(""));
        if styles.any(|d| d.name == "transform") {
            self.error(
                el,
                "transform is not supported in style, only as an attribute",
            );
        }
        let to = outer.to * self.transform(el);
        let mut clip = outer.clip.clone();
        let link = self.drawing.property(el, "clip-path");
        if let Some(link) = link.filter(|l| *l != "none") {
            let shape = self.clip(el, link, to)?;
            clip = Some(Rc::new(match clip {
                Some(outer) => outer.overlay(&shape, OverlayRule::Intersect, NonZero),
                None => shape,
            }));
        }
        let o = &outer.style;
        let here = |name| self.drawing.property(el, name);
        let style = Style {
            fill: here("fill").unwrap_or(o.fill),
            fill_rule: here("fill-rule").map_or(o.fill_rule, fill_rule),
            stroke: here("stroke").unwrap_or(o.stroke),
            cap: here("stroke-linecap").unwrap_or(o.cap),
            join: here("stroke-linejoin").unwrap_or(o.join),
            visible: here("visibility").map_or(o.visible, |v| v == "visible"),
            fill_opacity: self.share(el, "fill-opacity", o.fill_opacity),
            stroke_opacity: self.share(el, "stroke-opacity", o.stroke_opacity),
            width: self.number(el, "stroke-width", o.width),
            miter: match here("stroke-miterlimit") {
                Some(_) => Some(self.number(el, "stroke-miterlimit", MITER_LIMIT)),
                None => o.miter,
            },
            dashes: self.dashes(el, &o.dashes),
            behind: here("paint-order").map_or(o.behind, |v| v.starts_with("stroke")),
            opacity: o.opacity * self.share(el, "opacity", 1.0),
        };
        Some(State { to, clip, style })
    }

    fn collect(&mut self, el: Node<'a, 'a>, outer: &State<'a>) {
        // Notes that drawing programs keep in the file have a namespace of their own.
        let foreign = el.tag_name().namespace().is_some_and(|n| n != SVG);
        if foreign
            || IGNORED.contains(&el.tag_name().name())
            || self.drawing.property(el, "display") == Some("none")
        {
            return;
        }
        self.draw(el, outer);
    }

    fn draw(&mut self, el: Node<'a, 'a>, outer: &State<'a>) {
        let name = el.tag_name().name();
        if !["g", "use"].contains(&name) && !SHAPES.contains(&name) {
            self.error(el, &format!("<{name}> is not supported, draw it as a path"));
            return;
        }
        let Some(mut state) = self.enter(el, outer) else {
            return;
        };
        let first = self.out.len();
        let whole = state.style.opacity;
        self.inside(el, &mut state);
        let own = self.out.split_off(first).into_iter().map(|l| (0, l));
        let own = see_through(own.collect(), whole / outer.style.opacity, whole);
        self.out.extend(own.into_iter().map(|l| l.1));
    }

    /// All of an element, with what it passes on.
    fn inside(&mut self, el: Node<'a, 'a>, state: &mut State<'a>) {
        let name = el.tag_name().name();
        if name == "use" {
            if let Some(target) = self.used(el) {
                let shift = (self.number(el, "x", 0.0), self.number(el, "y", 0.0));
                state.to *= Affine::translate(shift);
                self.collect(target, state);
            }
            return;
        }
        if name == "g" {
            for kid in el.children().filter(Node::is_element) {
                self.collect(kid, state);
            }
            return;
        }
        if state.style.visible {
            self.ink(el, state);
        }
    }

    /// The fill and the line of one shape, with what it passes on to its inside.
    fn ink(&mut self, el: Node<'a, 'a>, state: &State<'a>) {
        let path = self.shape(el, state.to);
        let cut = self.cut(el, &path, state);
        for (_, fill) in self.fills(&path, state, cut.as_ref()) {
            self.emit(el, &path, fill, state.clip.as_deref(), state.to);
        }
    }

    /// The line of a shape from where its dashes begin, and the dashes. None for a whole line.
    fn cut(
        &mut self,
        el: Node<'a, 'a>,
        path: &BezPath,
        state: &State<'a>,
    ) -> Option<(BezPath, Dashes)> {
        if state.style.stroke != "none" && !near(state.style.width * growth(state.to)) {
            self.error(el, "its line is too wide to be drawn");
        }
        let mut dashes = (*state.style.dashes).clone();
        if dashes.pattern.is_empty() || state.style.stroke == "none" {
            return None;
        }
        let long: f64 = path.segments().map(|s| s.arclen(1e-3)).sum();
        // The file may say what this length counts as.
        let said = self.number(el, "pathLength", 0.0);
        if said > 0.0 {
            let by = long / said;
            dashes.pattern.iter_mut().for_each(|x| *x *= by);
            dashes.from *= by;
        }
        let once: f64 = dashes.pattern.iter().sum();
        if once == 0.0 {
            return None;
        }
        // Written so that it is also true for something that is not a number.
        let few = long / once * dashes.pattern.len() as f64 <= MOST_DASHES;
        if !few || !near(once) || !near(dashes.from) {
            self.error(
                el,
                "stroke-dasharray cuts this line into too many dashes, make them longer",
            );
            return None;
        }
        if dashes.from.abs() / once > MOST_DASHES {
            // kurbo goes there dash by dash.
            dashes.from %= once;
        }
        let all = path.elements();
        let corner = all
            .iter()
            .skip(1)
            .take_while(|p| !matches!(p, PathEl::LineTo(_)));
        let corner = 1 + corner.count();
        if el.tag_name().name() != "rect" || corner == 1 || corner == all.len() {
            return Some((path.clone(), dashes));
        }
        // kurbo begins below the round corner at the top left, and a line around a rectangle begins behind it.
        let (first, rest) = all[..all.len() - 1].split_at(corner);
        let begin = first[corner - 1].end_point()?;
        let mut line = BezPath::from_vec(vec![PathEl::MoveTo(begin)]);
        line.extend(rest.iter().copied());
        line.line_to(first[0].end_point()?);
        line.extend(first[1..].iter().copied());
        line.close_path();
        Some((line, dashes))
    }

    /// What there is to fill of a shape: its inside, then its line.
    fn fills(
        &self,
        path: &BezPath,
        state: &State<'a>,
        cut: Option<&(BezPath, Dashes)>,
    ) -> Vec<(&'static str, Fill<'a>)> {
        let State { to, style, .. } = state;
        let to = *to;
        let mut out = vec![];
        if style.fill != "none" {
            let fill = Fill {
                rings: self.drawing.rings(path, to),
                rule: style.fill_rule,
                paint: style.fill,
                alpha: style.opacity * style.fill_opacity,
            };
            out.push(("fill", fill));
        }
        let wide = style.width * growth(to);
        if style.stroke != "none" && near(wide) {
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
            // A sharp corner reaches as far out as this allows.
            let miter = style.miter.map(|m| m.min(FAR / wide.max(1.0)));
            let width = style.width;
            let (path, dashes) = cut.map_or((path, None), |c| (&c.0, Some(&c.1)));
            let line = |join| {
                let line = self
                    .drawing
                    .stroke(path, width, cap, join, miter, dashes, to);
                self.drawing.rings(&line, to)
            };
            let mut rings = line(join);
            if join == Join::Miter && miter.is_none() {
                // A corner past the limit is cut flat. The prototype left it full, close to a round one.
                rings.extend(line(Join::Round));
            }
            let fill = Fill {
                rings,
                rule: NonZero,
                paint: style.stroke,
                alpha: style.opacity * style.stroke_opacity,
            };
            out.push(("stroke", fill));
        }
        if style.behind {
            out.reverse();
        }
        out
    }

    fn emit(
        &mut self,
        el: Node<'a, 'a>,
        path: &BezPath,
        fill: Fill,
        clip: Option<&Areas>,
        to: Affine,
    ) {
        let mut areas = fill.areas();
        let Some(shape) = bounds(&areas) else {
            return;
        };
        let Some(paint) = self.paint(el, fill.paint, path, shape, to) else {
            return;
        };
        if let Some(clip) = clip {
            areas = areas.overlay(clip, OverlayRule::Intersect, NonZero);
        }
        if !areas.is_empty() {
            self.out.push(Layer {
                areas,
                paint,
                alpha: fill.alpha,
            });
        }
    }

    fn clip(&mut self, el: Node<'a, 'a>, link: &str, to: Affine) -> Option<Areas> {
        let target = self.target(el, "clip-path", link)?;
        if target.attribute("clipPathUnits") == Some("objectBoundingBox") {
            self.error(
                target,
                "clipPathUnits=\"objectBoundingBox\" is not supported",
            );
            return None;
        }
        let to = to * self.transform(target);
        let mut rings = vec![];
        for kid in target.children().filter(Node::is_element) {
            if IGNORED.contains(&kid.tag_name().name()) {
                continue;
            }
            let mut to = to * self.transform(kid);
            let mut source = kid;
            if kid.tag_name().name() == "use" {
                source = self.used(kid)?;
                let shift = (self.number(kid, "x", 0.0), self.number(kid, "y", 0.0));
                to = to * Affine::translate(shift) * self.transform(source);
            }
            if !SHAPES.contains(&source.tag_name().name()) {
                self.error(el, "the clip-path needs a path, or <use> of one");
                return None;
            }
            let path = self.shape(source, to);
            let own = self.drawing.rings(&path, to);
            let rule = [source, kid, target]
                .iter()
                .find_map(|n| self.drawing.property(*n, "clip-rule"));
            match rule.map_or(NonZero, fill_rule) {
                EvenOdd => rings.extend(own.simplify_shape(EvenOdd).concat()),
                _ => rings.extend(own),
            }
        }
        Some(rings.simplify_shape(NonZero))
    }

    /// The element as a path, before its own transform. `to` is where it goes afterwards. Nothing, and a mistake, if that
    /// is too far out for anything to be made of it.
    fn shape(&mut self, el: Node<'a, 'a>, to: Affine) -> BezPath {
        if to.as_coeffs().into_iter().all(near) {
            let path = self.any_shape(el, to);
            if lies_within(&path, FAR) && lies_within(&(to * &path), FAR) {
                return path;
            }
        }
        self.error(
            el,
            "is drawn too large or too far out, by a number in it or around it",
        );
        BezPath::new()
    }

    fn any_shape(&mut self, el: Node<'a, 'a>, to: Affine) -> BezPath {
        let drawing = self.drawing;
        let mut n = |name| self.number(el, name, 0.0);
        match el.tag_name().name() {
            "circle" => {
                let r = n("r");
                drawing.round([n("cx"), n("cy")], [r, r], to)
            }
            "ellipse" => drawing.round([n("cx"), n("cy")], [n("rx"), n("ry")], to),
            "rect" => {
                let (x, y, width, height) = (n("x"), n("y"), n("width"), n("height"));
                let kurbo::Vec2 { x: rx, y: ry } = self.round_corners(el, width, height);
                if rx <= 0.0 || ry <= 0.0 {
                    return Rect::new(x, y, x + width, y + height).to_path(1e-3);
                }
                // Drawn with round corners, then pressed until they are as high as they should be.
                let press = ry / rx;
                let tall = Rect::new(0.0, 0.0, width, height / press).to_rounded_rect(rx);
                Affine::translate((x, y))
                    * Affine::scale_non_uniform(1.0, press)
                    * tall.to_path(1e-3 / growth(to))
            }
            "line" => {
                let mut path = BezPath::new();
                path.move_to((n("x1"), n("y1")));
                path.line_to((n("x2"), n("y2")));
                path
            }
            name @ ("polygon" | "polyline") => {
                let points = svgtypes::PointsParser::from(el.attribute("points").unwrap_or(""));
                let mut path = BezPath::new();
                for (i, p) in points.enumerate() {
                    if i == 0 {
                        path.move_to(p);
                    } else {
                        path.line_to(p);
                    }
                }
                if name == "polygon" {
                    path.close_path();
                }
                path
            }
            // Words are one shape for the colour that all of them have.
            "g" if edit::words::is_words(el) => {
                let letters = el.children().filter(|k| k.has_tag_name("path"));
                letters
                    .flat_map(|k| self.transform(k) * self.shape(k, to))
                    .collect()
            }
            _ => BezPath::from_svg(el.attribute("d").unwrap_or("")).unwrap_or_else(|e| {
                self.error(el, &format!("the path cannot be read: {e}"));
                BezPath::new()
            }),
        }
    }

    /// How far the round corners of a rectangle reach sideways and down.
    fn round_corners(&mut self, el: Node<'a, 'a>, width: f64, height: f64) -> kurbo::Vec2 {
        let drawing = self.drawing;
        let mut n = |name| self.number(el, name, 0.0);
        let has = |name| drawing.property(el, name).is_some_and(|v| v != "auto");
        let (rx, ry) = match (has("rx"), has("ry")) {
            (false, false) => (0.0, 0.0),
            (true, false) => (n("rx"), n("rx")),
            (false, true) => (n("ry"), n("ry")),
            (true, true) => (n("rx"), n("ry")),
        };
        // Round in one direction only is not round.
        if rx <= 0.0 || ry <= 0.0 {
            return kurbo::Vec2::ZERO;
        }
        kurbo::Vec2::new(rx.min(width / 2.0), ry.min(height / 2.0))
    }

    /// A gradient, and those that it takes from what it does not say itself.
    fn chain(&mut self, el: Node<'a, 'a>, text: &str) -> Option<Vec<Node<'a, 'a>>> {
        let Ok(FuncIRI(link, _)) = svgtypes::Paint::from_str(text) else {
            return None;
        };
        let mut chain = vec![self.target(el, "the gradient", link)?];
        let name = chain[0].tag_name().name();
        if !["linearGradient", "radialGradient"].contains(&name) {
            self.error(el, &format!("{text} is not a gradient"));
            return None;
        }
        while let Some(next) = href(chain[chain.len() - 1]) {
            let next = self.target(chain[0], "the gradient", next)?;
            if chain.contains(&next) {
                self.error(chain[0], "the gradient points at itself");
                return None;
            }
            chain.push(next);
        }
        Some(chain)
    }

    fn stops(&mut self, chain: &[Node<'a, 'a>]) -> Option<Vec<Stop>> {
        let is_stop = |n: &Node| n.tag_name().name() == "stop";
        let with_stops = chain.iter().find(|g| g.children().any(|n| is_stop(&n)));
        let mut stops: Vec<Stop> = vec![];
        for s in with_stops
            .into_iter()
            .flat_map(|g| g.children())
            .filter(is_stop)
        {
            let color = self.drawing.property(s, "stop-color");
            let mut color = self.color(s, color.unwrap_or("#000000"))?;
            color[3] *= self.share(s, "stop-opacity", 1.0);
            let before = stops.last().map_or(0.0, |s| s.0);
            stops.push((self.share(s, "offset", 0.0).max(before), color));
        }
        if stops.is_empty() {
            let id = chain[0].attribute("id").unwrap_or("");
            self.error(chain[0], &format!("gradient url(#{id}) has no colours"));
            return None;
        }
        Some(stops)
    }

    /// From the coordinates of a gradient to the drawing, and whether they count in the box of the shape.
    fn space(
        &mut self,
        chain: &[Node<'a, 'a>],
        path: &BezPath,
        shape: Rect,
        to: Affine,
    ) -> (bool, Affine) {
        let units = says(chain, "gradientUnits").attribute("gradientUnits");
        let per_shape = units != Some("userSpaceOnUse");
        let mut space = to;
        if per_shape {
            // Turned or mirrored shapes turn their box along.
            let [a, b, c, d, ..] = to.as_coeffs();
            let upright = b == 0.0 && c == 0.0 && a > 0.0 && d > 0.0;
            let r = if upright { shape } else { path.bounding_box() };
            let stretch = Affine::new([r.width(), 0.0, 0.0, r.height(), r.x0, r.y0]);
            space = if upright { stretch } else { to * stretch };
        }
        let own = self.gradient_transform(says(chain, "gradientTransform"));
        (per_shape, space * own)
    }

    /// What is passed on to an element by everything around it, and what it says itself.
    fn state(&mut self, el: Node<'a, 'a>) -> Option<State<'a>> {
        let mut around: Vec<Node> = el.ancestors().filter(Node::is_element).collect();
        around.reverse();
        around
            .into_iter()
            .try_fold(State::outside(), |state, el| self.enter(el, &state))
    }

    /// `shape` is what `path` covers in the drawing.
    fn paint(
        &mut self,
        el: Node<'a, 'a>,
        text: &str,
        path: &BezPath,
        shape: Rect,
        to: Affine,
    ) -> Option<Paint> {
        if !matches!(svgtypes::Paint::from_str(text), Ok(FuncIRI(..))) {
            return Some(Paint::Solid(self.color(el, text)?));
        }
        let chain = self.chain(el, text)?;
        let stops = self.stops(&chain)?;
        let grad = chain[0];
        let name = grad.tag_name().name();
        let spread = says(&chain, "spreadMethod").attribute("spreadMethod");
        if spread.is_some_and(|s| s != "pad") {
            self.error(
                grad,
                &format!("gradient {text} repeats, which is not supported"),
            );
            return None;
        }
        let (per_shape, space) = self.space(&chain, path, shape, to);
        let mut n = |name, default| match per_shape {
            true => self.share(says(&chain, name), name, default),
            false => self.number(says(&chain, name), name, default),
        };
        if name == "linearGradient" {
            let whole = if per_shape { 1.0 } else { 0.0 };
            let from = kurbo::Point::new(n("x1", 0.0), n("y1", 0.0));
            let end = kurbo::Point::new(n("x2", whole), n("y2", 0.0));
            let (from, to) = straight(space, from, end);
            let (from, to) = ([from.x, from.y], [to.x, to.y]);
            if ![from, to].into_iter().flatten().all(near) {
                self.error(grad, &format!("gradient {text} {NO_PLACE}"));
                return None;
            }
            return Some(Paint::Linear { from, to, stops });
        }
        let half = if per_shape { 0.5 } else { 0.0 };
        let center = kurbo::Point::new(n("cx", half), n("cy", half));
        let radius = n("r", if per_shape { 0.5 } else { 1.0 });
        let focus = kurbo::Point::new(n("fx", center.x), n("fy", center.y));
        if (focus - center).hypot() > 0.01 * radius {
            self.error(grad, &format!("gradient {text} has a focus (fx, fy) away from its centre, which is not supported"));
            return None;
        }
        let (center, radius, round) = if keeps_circles(space) {
            let grown = libm::sqrt(space.determinant().abs());
            (space * center, radius * grown, Affine::IDENTITY)
        } else {
            (center, radius, space.inverse())
        };
        // How it is stretched may be far larger than any place, in a shape that is almost flat.
        if ![center.x, center.y, radius].into_iter().all(near) || !round.is_finite() {
            self.error(grad, &format!("gradient {text} {NO_PLACE}"));
            return None;
        }
        Some(Paint::Radial {
            center: [center.x, center.y],
            radius,
            round,
            stops,
        })
    }

    fn color(&mut self, el: Node, text: &str) -> Option<Rgba> {
        let found = color(text);
        if found.is_none() {
            self.error(el, &format!("colour \"{text}\" is not understood"));
        }
        found
    }
}

/// A piece is cut no further than into this many.
const MOST_PIECES: usize = 64;

/// The layers of something that is seen through, each with a number of its owner, as if they were painted together first
/// and faded afterwards: what is covered in it stays covered. `own` is how much of it is seen by itself, and `whole` with
/// everything around it, which each layer has in its alpha. What nothing covers stays as it is.
///
/// shortcut: a gradient that fades covers nothing here, so what lies under it shows a little more than it should. Mend it
/// when a file can hold a group that is painted as one picture.
fn see_through(layers: Vec<(usize, Layer)>, own: f64, whole: f64) -> Vec<(usize, Layer)> {
    // Written so that it is also false for something that is not a number.
    let faded = own < 1.0 && whole > 0.0;
    if layers.len() < 2 || !faded {
        return layers;
    }
    let boxes: Vec<Option<Rect>> = layers.iter().map(|l| bounds(&l.1.areas)).collect();
    let covers: Vec<f64> = layers
        .iter()
        .map(|(_, l)| l.paint.even() * l.alpha / whole)
        .collect();
    let mut out = vec![];
    for (i, (owner, layer)) in layers.iter().enumerate() {
        // Each piece, and how much of it the layers above it leave.
        let mut pieces = vec![(layer.areas.clone(), 1.0)];
        for above in i + 1..layers.len() {
            let apart = match (boxes[i], boxes[above]) {
                (Some(a), Some(b)) => a.intersect(b).area() <= 0.0,
                _ => true,
            };
            if apart || covers[above] <= 0.0 || pieces.len() > MOST_PIECES {
                continue;
            }
            let cut = &layers[above].1.areas;
            let mut next = vec![];
            for (areas, left) in pieces {
                let under = areas.overlay(cut, OverlayRule::Intersect, NonZero);
                if under.is_empty() {
                    next.push((areas, left));
                    continue;
                }
                next.push((areas.overlay(cut, OverlayRule::Difference, NonZero), left));
                next.push((under, left * (1.0 - covers[above])));
            }
            next.retain(|(areas, left)| !areas.is_empty() && *left > 1e-6);
            pieces = next;
        }
        for (areas, left) in pieces {
            // With the layers above it painted over it, exactly as much is seen as in one picture.
            let seen = match left == 1.0 {
                true => 1.0,
                false => left / (1.0 - own * (1.0 - left)),
            };
            out.push((
                *owner,
                Layer {
                    areas,
                    paint: layer.paint.clone(),
                    alpha: layer.alpha * seen,
                },
            ));
        }
    }
    out
}

/// What to fill, with which paint.
struct Fill<'a> {
    rings: Vec<Ring>,
    rule: FillRule,
    paint: &'a str,
    alpha: f64,
}

impl Fill<'_> {
    fn areas(&self) -> Areas {
        self.rings.simplify_shape(self.rule)
    }
}

fn fill_rule(text: &str) -> FillRule {
    if text == "evenodd" { EvenOdd } else { NonZero }
}

/// The id in `#name` or `url("#name")`.
fn target_id(link: &str) -> &str {
    link.trim_start_matches("url(")
        .trim_end_matches(')')
        .trim_matches(['"', '\''])
        .trim_start_matches('#')
}

pub fn href<'a>(el: Node<'a, 'a>) -> Option<&'a str> {
    el.attribute("href")
        .or(el.attribute(("http://www.w3.org/1999/xlink", "href")))
}

/// The gradient among these that says something, or the first one.
fn says<'a>(chain: &[Node<'a, 'a>], name: &str) -> Node<'a, 'a> {
    let found = chain.iter().find(|g| g.has_attribute(name));
    *found.unwrap_or(&chain[0])
}

/// Whether a number is one that something can be drawn with. Written so that it is also false for one that is not.
fn near(x: f64) -> bool {
    x.abs() <= FAR
}

fn lies_within(path: &BezPath, far: f64) -> bool {
    let inside = |p: &kurbo::Point| p.x.abs() <= far && p.y.abs() <= far;
    path.iter().all(|el| match el {
        PathEl::MoveTo(p) | PathEl::LineTo(p) => inside(&p),
        PathEl::QuadTo(p, q) => [p, q].iter().all(inside),
        PathEl::CurveTo(p, q, r) => [p, q, r].iter().all(inside),
        PathEl::ClosePath => true,
    })
}

/// The same path without the pieces that nobody sees. kurbo makes places of them that are no numbers.
fn without_specks(path: &BezPath) -> BezPath {
    let mut last = kurbo::Point::ZERO;
    let mut out = BezPath::new();
    for el in path.iter() {
        let all = match el {
            PathEl::MoveTo(p) => {
                last = p;
                out.move_to(p);
                continue;
            }
            PathEl::ClosePath => {
                out.close_path();
                continue;
            }
            PathEl::LineTo(p) => [p; 3],
            PathEl::QuadTo(p, q) => [p, p, q],
            PathEl::CurveTo(p, q, r) => [p, q, r],
        };
        if all.iter().any(|p| p.distance(last) >= SPECK) {
            last = all[2];
            out.push(el);
        }
    }
    out
}

/// How much finer a curve has to be because it is enlarged afterwards.
fn growth(to: Affine) -> f64 {
    let grown = libm::sqrt(to.determinant().abs());
    // A turn alone may be off by a last digit.
    if grown > 1.01 { grown } else { 1.0 }
}

/// True when a transform turns, shifts, mirrors and sizes but does not stretch or slant.
fn keeps_circles(to: Affine) -> bool {
    let [a, b, c, d, ..] = to.as_coeffs();
    let off = kurbo::Vec2::new(a - d, b + c).hypot();
    let mirrored = kurbo::Vec2::new(a + d, b - c).hypot();
    off.min(mirrored) <= 1e-6 * libm::sqrt(to.determinant().abs())
}

/// The two ends of a straight gradient in the drawing. Stretching slants its bands of colour, which always lie square to
/// the line between the ends, so there the far end moves.
fn straight(to: Affine, from: kurbo::Point, end: kurbo::Point) -> (kurbo::Point, kurbo::Point) {
    let along = end - from;
    if keeps_circles(to) || to.determinant() == 0.0 || along.hypot2() == 0.0 {
        return (to * from, to * end);
    }
    let [a, b, c, d, ..] = to.inverse().as_coeffs();
    let slope =
        kurbo::Vec2::new(along.x * a + along.y * b, along.x * c + along.y * d) / along.hypot2();
    (to * from, to * from + slope / slope.hypot2())
}

pub fn color(text: &str) -> Option<Rgba> {
    let c: Color = text.parse().ok()?;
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
        let line = drawing.line("p", &mut log);
        let outline = line.map_or(0.0, |w| area(&drawing.outline("p", w, &mut log)));
        (
            layers.iter().map(|l| area(&l.areas)).collect(),
            outline,
            log,
        )
    }

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < b * 0.005, "{a} is not {b}");
    }

    /// What is seen at a place when these are painted over each other: the colour times how much of it, and how much.
    fn seen(layers: &[Layer], at: [f64; 2]) -> [f64; 4] {
        let inside = |l: &&Layer| {
            let turns = |ring: &Ring| {
                let next = ring.iter().cycle().skip(1);
                let cross = |(a, b): (&[f64; 2], &[f64; 2])| {
                    (a[1] > at[1]) != (b[1] > at[1])
                        && at[0] < (b[0] - a[0]) * (at[1] - a[1]) / (b[1] - a[1]) + a[0]
                };
                ring.iter().zip(next).filter(|p| cross(*p)).count()
            };
            let all: usize = l.areas.iter().flatten().map(turns).sum();
            all % 2 == 1
        };
        layers.iter().filter(inside).fold([0.0; 4], |under, l| {
            let Paint::Solid(c) = l.paint else {
                panic!("only plain colours here")
            };
            let a = c[3] * l.alpha;
            std::array::from_fn(|i| under[i] * (1.0 - a) + if i < 3 { c[i] * a } else { a })
        })
    }

    #[test]
    fn what_is_covered_in_a_faded_group_stays_covered() {
        let shapes = r##"<rect width="60" height="60" fill="#f00"/><circle cx="60" cy="60" r="30" fill="#00f" opacity="0.7"/><g opacity="0.8"><rect x="40" y="10" width="50" height="50" fill="#0f0"/><rect x="50" y="40" width="20" height="40" fill="#fff" stroke="#000" stroke-width="6"/></g>"##;
        let read = |inside: &str| {
            let text = format!("<svg xmlns=\"http://www.w3.org/2000/svg\">{inside}</svg>");
            let source = Source {
                name: "drawing.svg",
                text: &text,
            };
            let doc = Document::parse(&text).unwrap();
            let mut log = Log::default();
            Drawing::new(&doc, source, 1.0, &mut log).layers("p", &mut log)
        };
        let full = read(&format!("<g id=\"p\">{shapes}</g>"));
        let half = read(&format!("<g id=\"p\" opacity=\"0.5\">{shapes}</g>"));
        let inside = format!("<g opacity=\"0.8\"><g id=\"p\" opacity=\"0.625\">{shapes}</g></g>");
        let twice = read(&inside);
        for x in 0..20 {
            for y in 0..20 {
                // Not on an edge.
                let at = [x as f64 * 5.0 + 1.3, y as f64 * 5.0 + 1.7];
                let a = seen(&full, at);
                for b in [seen(&half, at), seen(&twice, at)] {
                    for i in 0..4 {
                        assert!((a[i] * 0.5 - b[i]).abs() < 1e-6, "{at:?}: {a:?} {b:?}");
                    }
                }
            }
        }
    }

    /// What cuts the shapes ends the program at a number like that, and a line that long would be cut without end.
    #[test]
    fn numbers_that_nothing_can_be_drawn_with_are_refused_with_their_line() {
        let ground =
            "<defs><{G} id=\"g\" {A}><stop stop-color=\"red\"/><stop offset=\"1\"/></{G}></defs>";
        let shapes = [
            "<path d=\"M0 0H{N}V9Z\"/>",
            "<path d=\"M0 0H{N}V9Z\" stroke=\"red\"/>",
            "<path d=\"M0 0C{N} 0 9 9 0 9\" stroke=\"red\" stroke-linejoin=\"round\"/>",
            "<path d=\"M0 0C{N} 0 0 {N} 0 0\" stroke=\"red\"/>",
            "<path d=\"M0 0C0 0 0 0 {N} 0\" stroke=\"red\" stroke-linecap=\"round\"/>",
            "<path d=\"M0 0H9V9Z\" stroke=\"red\" transform=\"scale({N} 1)\"/>",
            "<rect width=\"{N}\" height=\"9\" rx=\"4\" stroke=\"red\" stroke-dasharray=\"5\"/>",
            "<path d=\"M0 0C{N} 0 9 9 0 9Z\"/>",
            "<path d=\"M0 0A{N} 5 0 0 1 9 9Z\"/>",
            "<path d=\"M{N} {N}L9 9V0Z\"/>",
            "<rect x=\"{N}\" width=\"9\" height=\"9\"/>",
            "<rect width=\"{N}\" height=\"9\"/>",
            "<rect width=\"9\" height=\"9\" rx=\"{N}\"/>",
            "<rect width=\"9\" height=\"9\" rx=\"{N}\" ry=\"2\"/>",
            "<circle r=\"{N}\"/>",
            "<ellipse rx=\"5\" ry=\"{N}\" stroke=\"red\"/>",
            "<circle cy=\"{N}\" r=\"5\"/>",
            "<line x2=\"{N}\" y2=\"4\" stroke=\"red\"/>",
            "<polygon points=\"0,0 {N},0 9,9\"/>",
            "<path d=\"M0 0H9V9Z\" transform=\"scale({N})\"/>",
            "<path d=\"M0 0H9V9Z\" transform=\"translate({N})\"/>",
            "<g transform=\"scale(1e8)\"><circle r=\"9\" stroke=\"red\" transform=\"scale({N})\"/></g>",
            "<path d=\"M0 0H9V9Z\" stroke=\"red\" stroke-width=\"{N}\"/>",
            "<path d=\"M0 0H9V9Z\" stroke=\"red\" stroke-width=\"1e8\" transform=\"scale(20)\"/>",
            "<path d=\"M0 0H900L0 1Z\" stroke=\"red\" stroke-miterlimit=\"{N}\"/>",
            "<path d=\"M0 0H900V9Z\" stroke=\"red\" stroke-dasharray=\"{N} 5\"/>",
            "<path d=\"M0 0H900V9Z\" stroke=\"red\" stroke-dasharray=\"5\" stroke-dashoffset=\"{N}\"/>",
            "<path d=\"M0 0H900V9Z\" stroke=\"red\" stroke-dasharray=\"5\" stroke-dashoffset=\"-9e8\"/>",
            "<path d=\"M0 0H900V9Z\" stroke=\"red\" stroke-dasharray=\"5 0\" pathLength=\"{N}\"/>",
            "<path d=\"M5 5L5 5\" stroke=\"red\" stroke-dasharray=\"5\" pathLength=\"9\"/>",
            "<path d=\"M0 0H9V9Z\" opacity=\"{N}\"/>",
            "<use href=\"#s\" x=\"{N}\"/><rect id=\"s\" width=\"9\" height=\"9\"/>",
            "<g clip-path=\"url(#c)\"><clipPath id=\"c\"><rect width=\"{N}\" height=\"9\"/></clipPath><circle r=\"9\"/></g>",
        ];
        let places = [
            "gradientUnits=\"userSpaceOnUse\" x1=\"{N}\" cx=\"{N}\" r=\"9\"",
            "x2=\"{N}\" r=\"{N}\"",
            "gradientTransform=\"scale({N})\"",
            "gradientTransform=\"scale({N} 1)\"",
        ];
        let mut all: Vec<String> = shapes.map(String::from).to_vec();
        for kind in ["linearGradient", "radialGradient"] {
            for place in places {
                let ground = ground.replace("{G}", kind).replace("{A}", place);
                all.push(format!(
                    "{ground}<rect width=\"9\" height=\"9\" fill=\"url(#g)\"/>"
                ));
            }
        }
        for shape in &all {
            for n in [
                "1e300", "-1e300", "1e999", "1e155", "1e10", "1e-300", "1e-160", "1e-100", "1e-59",
                "1e-20", "1e-320", "0", "NaN", "inf",
            ] {
                let text = format!("<g id=\"p\">{}</g>", shape.replace("{N}", n));
                let (_, _, log) = drawn(&text);
                let huge = !n.starts_with('0') && !n.contains("e-");
                if huge && shape.contains("{N}") {
                    let first = log
                        .0
                        .first()
                        .unwrap_or_else(|| panic!("nothing is said of {text}"));
                    assert_eq!(first.line, Some(1), "{text}");
                }
                // The editor reads it in its own way, and shows the rest.
                let whole = format!(
                    "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {n} 9\">{text}</svg>"
                );
                let scene = scene::Scene::read(&whole, None).unwrap();
                let bad = |p: &f64| !p.is_finite();
                for e in &scene.elements {
                    assert!(!e.mesh.points.iter().flatten().any(bad), "{text}");
                }
            }
        }
        // The largest that are drawn, and one that is none.
        let (areas, _, log) = drawn("<path id=\"p\" d=\"M0 0H1e9V9H0Z\"/>");
        assert!(log.0.is_empty() && areas.len() == 1, "{:?}", log.0);
        let (_, _, log) =
            drawn("<g id=\"p\" data-line=\"1e300\">\n<path id=\"a_s\" d=\"M0 0H9V9Z\"/></g>");
        assert!(
            log.0[0]
                .text
                .contains("data-line=\"1e300\" is too large a number"),
            "{:?}",
            log.0
        );
        let (_, _, log) = drawn("<g id=\"p\">\n\n<rect width=\"1e300\" height=\"1\"/></g>");
        assert_eq!(log.0[0].line, Some(3));
        assert_eq!(
            log.0[0].text,
            "part \"p\": width=\"1e300\" is too large a number"
        );
    }

    #[test]
    fn a_part_is_moved_and_faded_once() {
        let inside = r#"<g transform="translate(5 0)" opacity="0.5"><g id="p" transform="translate(100 0)" opacity="0.5"><rect width="10" height="10"/></g></g>"#;
        let text = format!("<svg xmlns=\"http://www.w3.org/2000/svg\">{inside}</svg>");
        let source = Source {
            name: "drawing.svg",
            text: &text,
        };
        let doc = Document::parse(&text).unwrap();
        let mut log = Log::default();
        let layers = Drawing::new(&doc, source, 1.0, &mut log).layers("p", &mut log);
        let at = bounds(&layers[0].areas).unwrap();
        assert_eq!((at.x0, layers[0].alpha), (105.0, 0.25));
    }

    #[test]
    fn counts_shapes_and_colours() {
        let text = r##"<svg xmlns="http://www.w3.org/2000/svg">
            <style>.sea { fill: #0a0b0c }</style>
            <linearGradient id="g"><stop stop-color="#112233"/><stop style="stop-color:#445566"/></linearGradient>
            <g id="a" fill="red"><path id="s" d="M0 0h9v9z" fill="url(#g)"/><clipPath id="c"><use href="#s"/></clipPath>
            <circle r="4" class="sea" clip-path="url(#c)" stroke="none"/></g>
            <g id="b"><rect width="4" height="4" fill="#F00"/></g></svg>"##;
        let count = |shapes, colours| Count { shapes, colours };
        // The path is in the group and also what the clip refers to, and counts once.
        let groups = vec![count(3, 4), count(1, 1), count(0, 0)];
        assert_eq!(
            super::count(text, &["a", "b", "no"]),
            Some((count(4, 4), groups))
        );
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
    fn a_stroke_lies_behind_the_fill_if_the_file_says_so() {
        let first = |order: &str| {
            let (areas, _, log) = drawn(&format!(
                r##"<g id="p" {order}><path fill="#FF0000" stroke="#000" stroke-width="2" d="M0 0H100V100H0Z"/></g>"##
            ));
            assert!(log.0.is_empty(), "{:?}", log.0);
            areas[0]
        };
        near(first(""), 10000.0);
        near(first("paint-order=\"normal\""), 10000.0);
        for behind in [
            "paint-order=\"stroke\"",
            "style=\"paint-order:stroke fill\"",
        ] {
            near(first(behind), 102.0 * 102.0 - 98.0 * 98.0);
        }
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
    fn reads_styles_sheets_and_the_places_around_a_part() {
        let (areas, outline, log) = drawn(
            r##"<style>rect { fill: none } .on, #deep { fill: rgb(1, 2, 3) } .off { display: none } #deep.gone { fill: none }</style>
            <g transform="matrix(2 0 0 2 5 5)" style="fill-rule:evenodd">
              <g id="p" data-line="5" transform="rotate(30)">
                <rect id="a_s" class="on" width="10" height="10"/>
                <rect width="90" height="90"/>
                <rect class="off" style="fill:#FF0000" width="90" height="90"/>
                <rect style="fill:white;fill-opacity:50%" width="20px" height="10"/>
                <rect id="deep" width="30" height="10"/>
                <path fill="red" d="M0 0h10v10h-10z M0 0h5v5h-5z"/>
                <line x2="10" stroke="black" style="stroke-width:2px"/>
              </g>
            </g>"##,
        );
        assert!(log.0.is_empty(), "{:?}", log.0);
        // Everything is twice as large. The width of the outline is not: it is what the finished drawing shows.
        let wanted = [400.0, 800.0, 1200.0, 300.0, 80.0];
        assert_eq!(areas.len(), wanted.len(), "{areas:?}");
        for (a, b) in areas.iter().zip(wanted) {
            near(*a, b);
        }
        near(outline, 400.0 + 4.0 * 100.0 + 25.0 * PI);
    }

    #[test]
    fn round_corners_and_paths_that_cross_themselves() {
        let star = "M50 0L79 90L2 35L98 35L21 90Z";
        let (areas, _, log) = drawn(&format!(
            r##"<g id="p">
              <rect width="100" height="60" rx="20"/>
              <rect width="100" height="60" rx="20" ry="10"/>
              <rect width="100" height="60" ry="90"/>
              <path d="{star}"/>
              <path fill-rule="evenodd" d="{star}"/>
              <path d="M0 0L10 10L10 0L0 10Z"/>
              <g clip-path="url(#c)"><rect width="100" height="100"/></g>
              <clipPath id="c"><path clip-rule="evenodd" d="{star}"/></clipPath>
            </g>"##
        ));
        assert!(log.0.is_empty(), "{:?}", log.0);
        near(areas[0], 6000.0 - (4.0 - PI) * 400.0);
        near(areas[1], 6000.0 - (4.0 - PI) * 200.0);
        near(areas[2], 6000.0 - (4.0 - PI) * 50.0 * 30.0);
        // The five points of the star, without and with the five-sided middle.
        assert!(areas[4] < 0.75 * areas[3], "{areas:?}");
        near(areas[5], 50.0);
        near(areas[6], areas[4]);
    }

    /// The paint of the first shape.
    fn painted(inside: &str) -> Paint {
        let text = format!("<svg><g id=\"p\">{inside}</g></svg>");
        let source = Source {
            name: "",
            text: &text,
        };
        let doc = Document::parse(&text).unwrap();
        let mut log = Log::default();
        let mut layers = Drawing::new(&doc, source, 1.0, &mut log).layers("p", &mut log);
        assert!(log.0.is_empty(), "{:?}", log.0);
        layers.remove(0).paint
    }

    #[test]
    fn a_stretched_gradient_keeps_its_colours_in_place() {
        // Straight from corner to corner of a unit square that is made 100 wide and 50 high. Its middle line runs through the
        // two other corners, before and after.
        let Paint::Linear { from, to, .. } = painted(
            r##"<rect width="100" height="50" fill="url(#g)"/>
            <linearGradient id="g" y2="1"><stop/><stop offset="100%" stop-color="white"/></linearGradient>"##,
        ) else {
            panic!("not a straight gradient");
        };
        let along = vec(to) - vec(from);
        for corner in [[100.0, 0.0], [0.0, 50.0], [50.0, 25.0]] {
            let t = (vec(corner) - vec(from)).dot(along) / along.hypot2();
            assert!((t - 0.5).abs() < 1e-9, "{t}");
        }
        // A circle made into an ellipse, with its colours taken from another gradient as Inkscape writes it.
        let Paint::Radial {
            center,
            radius,
            round,
            stops,
        } = painted(
            r##"<circle r="50" fill="url(#g)"/>
            <radialGradient id="g" href="#colours" gradientUnits="userSpaceOnUse" r="10" gradientTransform="matrix(3 0 0 1 5 5)"/>
            <linearGradient id="colours"><stop style="stop-color:#FF0000;stop-opacity:0.5"/></linearGradient>"##,
        )
        else {
            panic!("not a round gradient");
        };
        for edge in [(35.0, 5.0), (5.0, 15.0)] {
            let p = round * kurbo::Point::from(edge);
            assert!(((p.to_vec2() - vec(center)).hypot() / radius - 1.0).abs() < 1e-9);
        }
        assert_eq!(stops, [(0.0, [1.0, 0.0, 0.0, 0.5])]);
    }

    #[test]
    fn a_drawing_that_never_ends_is_refused_with_its_line() {
        let refused = |inside: &str| {
            let text = format!("<svg xmlns=\"http://www.w3.org/2000/svg\">\n{inside}</svg>");
            let why = parse(&text).err()?;
            // The editor says the same.
            let scene = crate::Scene::read(&text, None).err().unwrap();
            assert_eq!(scene, format!("line {}: {why}", why.line));
            Some((why.line, why.to_string()))
        };
        let itself = "this <use> shows itself";
        for (inside, at, says) in [
            ("<g id=\"p\">\n<use href=\"#p\"/></g>", 3, itself),
            ("<use id=\"p\" href=\"#p\"/>", 2, itself),
            (
                "<g id=\"p\"><use href=\"#q\"/></g>\n<g id=\"q\"><g>\n<use href=\"#p\"/></g></g>",
                4,
                itself,
            ),
        ] {
            let (line, why) = refused(inside).unwrap();
            assert!(
                line == at && why.starts_with(says),
                "{inside}: {line} {why}"
            );
        }
        let bare = "<svg><g id=\"p\"><use href=\"#p\"/></g></svg>";
        assert!(parse(bare).err().unwrap().to_string().starts_with(itself));
        // Each group shows the one before it ten times.
        let bomb = |levels: usize| {
            let mut out = String::from("<defs><path id=\"u0\" d=\"M0 0h9v9z\"/>");
            for n in 1..=levels {
                let uses = format!("<use href=\"#u{}\"/>", n - 1).repeat(10);
                out += &format!("\n<g id=\"u{n}\">{uses}</g>");
            }
            out + "</defs>"
        };
        assert_eq!(refused(&bomb(3)), None);
        let (line, why) = refused(&bomb(9)).unwrap();
        assert!(
            line < 10 && why.starts_with("<use> repeats more shapes"),
            "{line} {why}"
        );
        // One long shape many times costs as much as many short ones.
        let long = "L1 1L2 3".repeat(5000);
        let long = format!(
            "<path id=\"l\" d=\"M0 0{long}\"/>{}",
            "<use href=\"#l\"/>".repeat(1000)
        );
        assert!(refused(&long).is_some());
        let groups = |deep: usize| {
            let shape = "<path d=\"M0 0h9v9z\"/>";
            format!(
                "<g id=\"p\">{}{shape}{}</g>",
                "<g>".repeat(deep),
                "</g>".repeat(deep)
            )
        };
        let (line, why) = refused(&groups(100_000)).unwrap();
        assert!(
            line == 2 && why.contains("groups inside one another"),
            "{why}"
        );
        // The same through <use>, where the deep ones were met before.
        let chain: String = (1..200)
            .map(|n| format!("<g id=\"c{n}\"><use href=\"#c{}\"/></g>", n - 1))
            .collect();
        assert!(refused(&format!("<g id=\"c0\"/>{chain}")).is_some());
        // As deep as it may be, and still drawn.
        let most = groups(DEEPEST - 3);
        assert_eq!(refused(&most), None);
        let (areas, _, log) = drawn(&most);
        assert!(areas == [40.5] && log.0.is_empty());
        assert!(refused(&groups(DEEPEST - 2)).is_some());
    }

    /// One drawing saved by different programs, see tests/drawings/README.md. Parts keep their size wherever the program
    /// put its layers, transforms and styles.
    #[test]
    fn drawings_saved_by_other_programs_read_alike() {
        let read = |program: &str| {
            let folder =
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/drawings");
            let text = std::fs::read_to_string(folder.join(program).with_extension("svg")).unwrap();
            let source = Source {
                name: program,
                text: &text,
            };
            let options = roxmltree::ParsingOptions {
                allow_dtd: true,
                ..Default::default()
            };
            let doc = Document::parse_with_options(&text, options).unwrap();
            let mut log = Log::default();
            let drawing = Drawing::new(&doc, source, 1.0, &mut log);
            let found = ["leg", "arm", "body", "head", "hair"].map(|part| {
                let outline = drawing.outline(part, 6.0, &mut log);
                let layers = drawing.layers(part, &mut log);
                (
                    area(&layers[0].areas),
                    area(&outline),
                    bounds(&outline).unwrap(),
                )
            });
            assert!(log.0.is_empty(), "{program}: {:?}", log.0);
            found
        };
        let original = read("original");
        for program in ["inkscape", "figma", "affinity"] {
            for (a, b) in read(program).iter().zip(&original) {
                near(a.0, b.0);
                near(a.1, b.1);
                // The shirt was turned by two degrees in Inkscape.
                let off = (a.2.center() - b.2.center()).hypot();
                assert!(off < 2.0, "{program}: {:?} is not {:?}", a.2, b.2);
            }
        }
    }

    #[test]
    fn a_picture_without_a_box_is_cut_to_what_it_covers() {
        let picture = |inside: &str| {
            let text = format!("<svg xmlns=\"http://www.w3.org/2000/svg\">{inside}</svg>");
            let source = Source {
                name: "drawing.svg",
                text: &text,
            };
            let doc = Document::parse(&text).unwrap();
            let mut log = Log::default();
            let picture = Drawing::new(&doc, source, 1.0, &mut log).standalone("p", &mut log);
            assert!(log.0.is_empty(), "{:?}", log.0);
            picture.unwrap()
        };
        let shape = "<path d=\"M10.5 20.3h30v14.9h-30z\" style=\"fill:#fff3dc\"/>";
        // As written by hand: the box is taken as it is.
        let given = picture(&format!("<g id=\"p\" data-box=\"0 0 64 64\">{shape}</g>"));
        assert!(given.contains("viewBox=\"0 0 64 64\" width=\"64\" height=\"64\""));
        // Figma: no data-box. 10.5..40.5 by 20.3..35.2, on whole units, two units of air.
        let figma = picture(&format!("<g id=\"p\">{shape}</g>"));
        assert!(
            figma.contains("viewBox=\"8 18 35 20\" width=\"35\" height=\"20\""),
            "{figma}"
        );
        // Affinity: the part lies in a moved artboard, and a stroke makes it wider.
        let affinity = picture(&format!(
            "<g transform=\"matrix(1,0,0,1,100,50)\"><g id=\"p\" style=\"stroke:#000;stroke-width:4\">{shape}</g></g>"
        ));
        assert!(affinity.contains("viewBox=\"106 66 39 24\""), "{affinity}");
        assert!(affinity.contains("<g transform=\"matrix(1 0 0 1 100 50)\"><g id=\"p\""));
    }

    #[test]
    fn a_line_is_cut_into_its_dashes() {
        let (areas, _, log) = drawn(
            r##"<g id="p" fill="none" stroke="#000" stroke-width="2" stroke-dasharray="6,4">
              <path d="M0 0H100"/>
              <path d="M0 0H100" stroke-dashoffset="6"/>
              <path d="M0 0H100" stroke-dasharray="10"/>
              <path d="M0 0H100" stroke-dasharray="none"/>
              <path d="M0 0H100" style="stroke-dasharray:0 0"/>
              <path d="M0 0H100" stroke-dasharray="6 4" pathLength="50"/>
              <path d="M0 0H100" stroke-dasharray="0 10" stroke-dashoffset="-5" stroke-linecap="square"/>
              <path d="M0 0H98" stroke-dasharray="7 7 7"/>
            </g>"##,
        );
        assert!(log.0.is_empty(), "{:?}", log.0);
        let wanted = [120.0, 120.0, 100.0, 200.0, 200.0, 120.0, 40.0, 98.0];
        for (area, wanted) in areas.iter().zip(wanted) {
            near(*area, wanted);
        }
        assert_eq!(areas.len(), wanted.len());
    }

    /// Where the first dash of a rectangle lies, whether its corners are round or not: at its upper side.
    #[test]
    fn dashes_begin_where_other_programs_begin_them() {
        for (round, from) in [("", 0.0), ("rx=\"10\"", 10.0)] {
            let text = format!(
                r##"<svg><g id="p"><rect width="100" height="60" {round} fill="none" stroke="#000" stroke-width="2" stroke-dasharray="20 1000"/></g></svg>"##
            );
            let source = Source {
                name: "",
                text: &text,
            };
            let doc = Document::parse(&text).unwrap();
            let mut log = Log::default();
            let layers = Drawing::new(&doc, source, 1.0, &mut log).layers("p", &mut log);
            let b = bounds(&layers[0].areas).unwrap();
            assert_eq!(
                [b.x0, b.y0, b.x1, b.y1].map(f64::round),
                [from, -1.0, from + 20.0, 1.0]
            );
        }
    }

    #[test]
    fn says_what_it_cannot_draw_and_where() {
        let cases = [
            ("<g id=\"p\">\n<text/></g>", "<text> is not supported"),
            (
                "<g id=\"p\">\n<rect fil=\"\"/></g>",
                "attribute fil is not supported",
            ),
            (
                "<g id=\"p\">\n<path d=\"M0 0 L5\"/></g>",
                "the path cannot be read",
            ),
            (
                "<g id=\"p\">\n<path fill=\"rod\" d=\"M0 0h9v9z\"/></g>",
                "colour \"rod\"",
            ),
            (
                "<g id=\"p\">\n<path fill=\"url(#g)\" d=\"M0 0h9v9z\"/></g>",
                "points at \"g\"",
            ),
            ("<g id=\"p\"/>\n<g id=\"p\"/>", "used twice"),
            (
                "<g id=\"p\">\n<rect style=\"stroke-dasharray:4cm 2\"/></g>",
                "stroke-dasharray=\"4cm 2\" is not a list of lengths",
            ),
            (
                "<g id=\"p\">\n<path stroke=\"#000\" stroke-dasharray=\"0.001\" d=\"M0 0H900\"/></g>",
                "too many dashes",
            ),
            (
                "<g id=\"p\">\n<path marker-end=\"url(#a)\" d=\"M0 0h9v9z\"/></g>",
                "marker-end is not supported",
            ),
            (
                "<g id=\"p\">\n<rect width=\"3cm\" height=\"4\"/></g>",
                "width=\"3cm\" is not a number",
            ),
            (
                "<g id=\"p\">\n<rect width=\"9\" height=\"9\" fill=\"url(#a)\"/></g><radialGradient id=\"a\" fx=\"0\"><stop/></radialGradient>",
                "has a focus",
            ),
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
