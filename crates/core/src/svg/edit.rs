//! Changes of a drawing by hand. Each writes only into the elements it is about, and every other byte of the file stays:
//! comments, the order of attributes, and what only one drawing program understands. Elements are given by their number in
//! `Scene::elements`. What cannot be done says why in a few words, and changes nothing.

mod shade;
pub mod words;

pub use shade::{Gradient, Shade, flat, shade};

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use kurbo::{Affine, BezPath, Point, Rect, Vec2};
use roxmltree::Node;
use simplecss::DeclarationTokenizer;
use svgtypes::LengthUnit;

use super::points::Curve;
use super::scene::{Said, listed, plain_class, shown, stands};
use super::{Drawing, Reader, SHAPES, SVG, href, parse};
use crate::problem::{Log, Source};

/// The new text and the numbers of what was put in, or why not.
pub type Added = Result<(String, Vec<usize>), String>;

/// What passes from a group to what lies inside, so a copy has to take it along.
const PASSED_ON: [&str; 13] = [
    "fill",
    "fill-opacity",
    "fill-rule",
    "stroke",
    "stroke-opacity",
    "stroke-width",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-dasharray",
    "stroke-dashoffset",
    "clip-rule",
    "paint-order",
];
/// Marks the group around what was copied. It never gets into a drawing.
const COPIED: &str = "data-copied";
const MOST_PASTED: usize = 4 << 20;

type Changes = Vec<(Range<usize>, String)>;

/// A drawing that is being changed.
struct Pen<'a> {
    text: &'a str,
    drawing: Drawing<'a>,
    /// With the number of the one around it.
    nodes: Vec<(Node<'a, 'a>, usize)>,
    changes: Changes,
    /// Where new elements begin: which change holds them, and how far in it.
    added: Vec<(usize, usize)>,
}

/// Lets `change` say what is to be written, and writes it.
fn write(text: &str, change: impl FnOnce(&mut Pen) -> Result<(), String>) -> Added {
    let doc = parse(text).map_err(|e| e.to_string())?;
    let source = Source {
        name: "drawing.svg",
        text,
    };
    let mut pen = Pen {
        text,
        drawing: Drawing::new(&doc, source, 1.0, &mut Log::default()),
        nodes: listed(&doc),
        changes: vec![],
        added: vec![],
    };
    if !stands(text, &pen.nodes) {
        return Err("This file puts its shapes together out of pieces of text (entities), so they cannot be changed by hand. Ask in the chat to write them out".into());
    }
    change(&mut pen)?;
    let mut order: Vec<usize> = (0..pen.changes.len()).collect();
    order.sort_by_key(|i| (pen.changes[*i].0.start, pen.changes[*i].0.end));
    let mut out = String::with_capacity(text.len());
    let mut starts = vec![];
    let mut at = 0;
    for i in order {
        let (range, new) = &pen.changes[i];
        let kept = text
            .get(at..range.start)
            .ok_or("Two changes of one place")?;
        out += kept;
        starts.extend(
            pen.added
                .iter()
                .filter(|a| a.0 == i)
                .map(|a| out.len() + a.1),
        );
        out += new;
        at = range.end;
    }
    out += &text[at..];
    let doc = parse(&out).map_err(|e| format!("The drawing could not be read any more: {e}"))?;
    let nodes = listed(&doc);
    let number = |start: &usize| nodes.iter().position(|n| n.0.range().start == *start);
    let added = starts.iter().filter_map(number).collect();
    drop(nodes);
    Ok((out, added))
}

/// Three places behind the point are finer than any screen shows.
fn number(x: f64) -> String {
    rounded(x, 1e3)
}

fn rounded(x: f64, steps: f64) -> String {
    let x = (x * steps).round() / steps;
    // No "-0".
    format!("{}", if x == 0.0 { 0.0 } else { x })
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
        // Else it would be read as a space.
        .replace('\n', "&#10;")
}

/// An angle in degrees and the two sizes, if the transform does not slant or mirror.
pub fn turned(to: Affine) -> Option<(f64, f64, f64)> {
    let [a, b, c, d, ..] = to.as_coeffs();
    let (wide, high) = (libm::hypot(a, b), libm::hypot(c, d));
    let square = (a * c + b * d).abs() <= 1e-5 * wide * high;
    (square && a * d - b * c > 0.0).then(|| (libm::atan2(b, a).to_degrees(), wide, high))
}

/// As short as it can be said, and nothing for one that does nothing.
fn said(to: Affine) -> Option<String> {
    let [a, b, c, d, e, f] = to.as_coeffs();
    let fine = |x: f64| rounded(x, 1e6);
    let mut out = vec![];
    match turned(to) {
        Some((angle, wide, high)) => {
            if number(e) != "0" || number(f) != "0" {
                out.push(format!("translate({} {})", number(e), number(f)));
            }
            if rounded(angle, 1e4) != "0" {
                out.push(format!("rotate({})", rounded(angle, 1e4)));
            }
            match [fine(wide), fine(high)] {
                [w, h] if w == h && w == "1" => {}
                [w, h] if w == h => out.push(format!("scale({w})")),
                [w, h] => out.push(format!("scale({w} {h})")),
            }
        }
        None => {
            let turn = [a, b, c, d].map(fine).join(" ");
            out.push(format!("matrix({turn} {} {})", number(e), number(f)));
        }
    }
    (!out.is_empty()).then(|| out.join(" "))
}

impl<'a> Pen<'a> {
    fn node(&self, one: usize) -> Result<Node<'a, 'a>, String> {
        let el = self.nodes.get(one).ok_or("This shape is gone")?;
        Ok(el.0)
    }

    /// Writes an attribute, or takes it away.
    fn attribute(&mut self, el: Node<'a, 'a>, name: &str, value: Option<&str>) {
        let found = el
            .attributes()
            .find(|a| a.name() == name && a.namespace().is_none());
        match (found, value) {
            (Some(a), Some(value)) => self.changes.push((a.range_value(), escaped(value))),
            (Some(a), None) => self.drop_attribute(a.range()),
            (None, Some(value)) => {
                // Set apart like the one before it: Inkscape gives each a line of its own.
                let last = el.attributes().map(|a| a.range()).max_by_key(|r| r.end);
                let (at, before) = match last {
                    Some(last) => (last.end, self.space_before(last.start)),
                    None => {
                        let start = el.range().start;
                        let name = self.text[start..]
                            .find(|c: char| c.is_whitespace() || "/>".contains(c));
                        (start + name.unwrap_or(1), " ")
                    }
                };
                self.changes
                    .push((at..at, format!("{before}{name}=\"{}\"", escaped(value))));
            }
            (None, None) => {}
        }
    }

    fn drop_attribute(&mut self, range: Range<usize>) {
        let space = self.space_before(range.start).len();
        self.changes
            .push((range.start - space..range.end, String::new()));
    }

    fn space_before(&self, at: usize) -> &'a str {
        let before = &self.text[..at];
        &before[before.trim_end().len()..]
    }

    /// Changes one property in `style="..."`, or takes it out.
    fn style(&mut self, el: Node<'a, 'a>, name: &str, value: Option<&str>) -> Result<(), String> {
        let Some(style) = el
            .attributes()
            .find(|a| a.name() == "style" && a.namespace().is_none())
        else {
            if let Some(value) = value {
                self.attribute(el, "style", Some(&format!("{name}:{value}")));
                // A second property of the same element goes into the attribute that the first one brought.
                let (at, new) = self.changes.pop().expect("it was just written");
                let is_style = |c: &&mut (Range<usize>, String)| {
                    c.0 == at && c.1.trim_start().starts_with("style=\"")
                };
                match self.changes.iter_mut().find(is_style) {
                    Some((_, first)) => {
                        first.pop();
                        first.push_str(&format!(";{name}:{}\"", escaped(value)));
                    }
                    None => self.changes.push((at, new)),
                }
            }
            return Ok(());
        };
        let place = style.range_value();
        let raw = &self.text[place.clone()];
        if raw != style.value() {
            return Err("Its colours are written in a way that cannot be changed by hand here. Ask for the change in the chat".into());
        }
        let start = |part: &str| part.as_ptr() as usize - raw.as_ptr() as usize;
        let own = DeclarationTokenizer::from(raw).filter(|d| d.name == name);
        let own: Vec<_> = own
            .map(|d| {
                (
                    start(d.name),
                    start(d.value)..start(d.value) + d.value.len(),
                )
            })
            .collect();
        let at = |r: Range<usize>| place.start + r.start..place.start + r.end;
        match (own.last(), value) {
            (Some((_, there)), Some(value)) => {
                self.changes.push((at(there.clone()), escaped(value)))
            }
            (None, Some(value)) => {
                let kept = raw.trim_end().trim_end_matches(';').len();
                let place = at(kept..kept);
                let first = kept == 0 && self.changes.iter().all(|c| c.0 != place);
                let between = if first { "" } else { ";" };
                self.changes
                    .push((place, format!("{between}{name}:{}", escaped(value))));
            }
            (Some(_), None) => {
                for (from, there) in own {
                    let rest = &raw[there.end..];
                    let end = rest.find(';').map_or(raw.len(), |n| there.end + n + 1);
                    self.changes.push((at(from..end), String::new()));
                }
            }
            (None, None) => {}
        }
        Ok(())
    }

    /// Writes a property where it counts: where it stands already, or where nothing stronger says something else.
    fn property(&mut self, el: Node<'a, 'a>, name: &str, value: &str) -> Result<(), String> {
        match self.drawing.said(el, name) {
            Some(Said::Style | Said::Rule(_)) => self.style(el, name, Some(value))?,
            _ => self.attribute(el, name, Some(value)),
        }
        Ok(())
    }

    /// The same for something that nobody has to say, because it is `usual`.
    fn plain(
        &mut self,
        el: Node<'a, 'a>,
        name: &str,
        value: &str,
        usual: &str,
    ) -> Result<(), String> {
        match self.drawing.said(el, name) {
            None if value == usual => {}
            Some(Said::Attribute) if value == usual => self.attribute(el, name, None),
            _ => self.property(el, name, value)?,
        }
        Ok(())
    }

    fn transform(&self, el: Node<'a, 'a>) -> Result<Affine, String> {
        let mut log = Log::default();
        let mut reader = Reader {
            drawing: &self.drawing,
            part: "",
            log: &mut log,
            out: vec![],
        };
        let to = reader.transform(el);
        let style = el.attribute("style").unwrap_or("");
        let mut styles = DeclarationTokenizer::from(style);
        if !log.0.is_empty() || styles.any(|d| d.name == "transform") {
            return Err("Its place is written in a way that Bonekit does not understand. Ask in the chat to write it in another way".into());
        }
        Ok(to)
    }

    /// From inside of an element to the drawing.
    fn inside(&self, el: Node<'a, 'a>) -> Result<Affine, String> {
        let around = el.ancestors().filter(Node::is_element);
        around
            .map(|a| self.transform(a))
            .try_fold(Affine::IDENTITY, |to, own| Ok(own? * to))
    }

    fn around(&self, el: Node<'a, 'a>) -> Result<Affine, String> {
        el.parent_element()
            .map_or(Ok(Affine::IDENTITY), |up| self.inside(up))
    }

    /// The numbers of a shape, if they stand at the shape itself and are plain ones.
    fn numbers<const N: usize>(&self, el: Node<'a, 'a>, names: [&str; N]) -> Option<[f64; N]> {
        let mut out = [0.0; N];
        for (x, name) in out.iter_mut().zip(names) {
            let Some(text) = self.drawing.property(el, name) else {
                continue;
            };
            if el.attribute(name).map(str::trim) != Some(text) {
                return None;
            }
            let length: svgtypes::Length = text.parse().ok()?;
            if ![LengthUnit::None, LengthUnit::Px].contains(&length.unit) {
                return None;
            }
            *x = length.number;
        }
        Some(out)
    }

    fn write_numbers(&mut self, el: Node<'a, 'a>, names: &[&str], old: &[f64], new: &[f64]) {
        for ((name, old), new) in names.iter().zip(old).zip(new) {
            if number(*old) != number(*new) {
                self.attribute(el, name, Some(&number(*new)));
            }
        }
    }

    /// Whether something about the shape is measured on the ground it lies on. If its numbers changed, that would stay
    /// behind; a transform takes it along.
    fn tied_to_the_ground(&self, el: Node<'a, 'a>) -> bool {
        if self
            .drawing
            .property(el, "clip-path")
            .is_some_and(|c| c != "none")
        {
            return true;
        }
        ["fill", "stroke"].iter().any(|name| {
            let paint = el.ancestors().find_map(|a| self.drawing.property(a, name));
            let link = paint.and_then(|p| p.strip_prefix("url("));
            let id = link.and_then(|l| l.split(')').next());
            let id = id.map(|i| i.trim_matches(['"', '\'', ' ']).trim_start_matches('#'));
            let mut at = id.and_then(|i| self.drawing.ids.get(i).copied());
            for _ in 0..8 {
                let Some(gradient) = at else { break };
                if let Some(units) = gradient.attribute("gradientUnits") {
                    return units == "userSpaceOnUse";
                }
                let next = href(gradient).map(|h| h.trim_start_matches('#'));
                at = next.and_then(|h| self.drawing.ids.get(h).copied());
            }
            false
        })
    }

    /// Brings an element to where `to` puts it in what lies around it, instead of its own transform.
    fn put(&mut self, el: Node<'a, 'a>, own: Affine, to: Affine) -> Result<(), String> {
        let kind = el.tag_name().name();
        // The line round it keeps its width when the numbers of a shape change, as long as nothing else had stretched it.
        let upright =
            turned(own).is_some_and(|(_, w, h)| (w - 1.0).abs() < 1e-6 && (h - 1.0).abs() < 1e-6);
        if upright && !self.tied_to_the_ground(el) && self.put_by_numbers(el, kind, to) {
            return Ok(());
        }
        let text = said(to);
        // The same place stays written as it was.
        if text != said(own) {
            self.attribute(el, "transform", text.as_deref());
        }
        Ok(())
    }

    fn put_by_numbers(&mut self, el: Node<'a, 'a>, kind: &str, to: Affine) -> bool {
        if kind == "line" {
            let names = ["x1", "y1", "x2", "y2"];
            let Some(old) = self.numbers(el, names) else {
                return false;
            };
            let [a, b] = [(old[0], old[1]), (old[2], old[3])].map(|p| to * Point::from(p));
            self.write_numbers(el, &names, &old, &[a.x, a.y, b.x, b.y]);
            self.attribute(el, "transform", None);
            return true;
        }
        let Some((angle, wide, high)) = turned(to) else {
            return false;
        };
        let bounds = match kind {
            "rect" => self
                .numbers(el, ["x", "y", "width", "height"])
                .map(|[x, y, w, h]| Rect::new(x, y, x + w, y + h)),
            "circle" if (wide / high - 1.0).abs() < 1e-6 => self
                .numbers(el, ["cx", "cy", "r"])
                .map(|[x, y, r]| Rect::new(x - r, y - r, x + r, y + r)),
            "ellipse" => self
                .numbers(el, ["cx", "cy", "rx", "ry"])
                .map(|[x, y, rx, ry]| Rect::new(x - rx, y - ry, x + rx, y + ry)),
            "polygon" | "polyline" => {
                let corners = points(el);
                let first = corners.first().map(|p| Rect::from_points(*p, *p));
                first.map(|r| corners.iter().fold(r, |r, p| r.union_pt(*p)))
            }
            _ => None,
        };
        let Some(old) = bounds else { return false };
        let middle = to * old.center();
        let (w, h) = (old.width() * wide, old.height() * high);
        match kind {
            "rect" => {
                let was = [old.x0, old.y0, old.width(), old.height()];
                let new = [middle.x - w / 2.0, middle.y - h / 2.0, w, h];
                self.write_numbers(el, &["x", "y", "width", "height"], &was, &new);
            }
            "circle" => {
                let was = [old.center().x, old.center().y, old.width() / 2.0];
                self.write_numbers(el, &["cx", "cy", "r"], &was, &[middle.x, middle.y, w / 2.0]);
            }
            "ellipse" => {
                let was = [
                    old.center().x,
                    old.center().y,
                    old.width() / 2.0,
                    old.height() / 2.0,
                ];
                let new = [middle.x, middle.y, w / 2.0, h / 2.0];
                self.write_numbers(el, &["cx", "cy", "rx", "ry"], &was, &new);
            }
            _ => {
                let place = |p: &Point| {
                    let from = *p - old.center();
                    [middle.x + from.x * wide, middle.y + from.y * high]
                        .map(number)
                        .join(",")
                };
                let corners: Vec<String> = points(el).iter().map(place).collect();
                self.attribute(el, "points", Some(&corners.join(" ")));
            }
        }
        let angle = rounded(angle, 1e4);
        let turn = (angle != "0")
            .then(|| format!("rotate({angle} {} {})", number(middle.x), number(middle.y)));
        if el.attribute("transform") != turn.as_deref() {
            self.attribute(el, "transform", turn.as_deref());
        }
        true
    }

    /// Where the picture of a part is cut out stands in the drawing and has to go along.
    fn take_boxes_along(&mut self, el: Node<'a, 'a>, by: Affine) {
        for one in el.descendants().filter(|n| n.has_attribute("data-box")) {
            let sides = svgtypes::NumberListParser::from(one.attribute("data-box").unwrap_or(""));
            let sides: Vec<f64> = sides.map_while(Result::ok).collect();
            if let [x, y, w, h] = sides[..] {
                let r = by.transform_rect_bbox(Rect::new(x, y, x + w, y + h));
                let new = [r.x0, r.y0, r.width(), r.height()].map(number).join(" ");
                self.attribute(one, "data-box", Some(&new));
            }
        }
    }

    /// The whole line if the element has it for itself, so that taking it out leaves no empty one.
    fn cut(&self, el: Node<'a, 'a>) -> Range<usize> {
        let Range { start, end } = el.range();
        let blank = |c: char| c == ' ' || c == '\t';
        let from = self.text[..start].trim_end_matches(blank).len();
        let rest = &self.text[end..];
        let after = rest.trim_start_matches(blank);
        let line_end = ["\r\n", "\n"]
            .iter()
            .find(|n| after.starts_with(**n))
            .map(|n| n.len());
        match line_end {
            Some(long) if self.text[..from].ends_with('\n') => {
                from..end + (rest.len() - after.len()) + long
            }
            _ => start..end,
        }
    }

    /// Puts sources into a group, in front of everything but behind `below`.
    fn insert(
        &mut self,
        into: Node<'a, 'a>,
        below: Option<Node<'a, 'a>>,
        sources: &[String],
        leaving: &[Node<'a, 'a>],
    ) {
        let line = |at: usize| {
            let space = self.space_before(at);
            space.rfind('\n').map_or("", |n| &space[n..])
        };
        let last = into
            .children()
            .filter(Node::is_element)
            .rfind(|k| !leaving.contains(k));
        let mut starts = vec![];
        let mut text = String::new();
        let mut add = |before: &str, after: &str| {
            for source in sources {
                text += before;
                starts.push(text.len());
                text += source;
                text += after;
            }
        };
        let place = if let Some(below) = below {
            let at = below.range().start;
            add("", line(at));
            at..at
        } else if let Some(last) = last {
            let at = last.range();
            add(line(at.start), "");
            at.end..at.end
        } else {
            let whole = into.range();
            let own = &self.text[whole.clone()];
            let indent = line(whole.start).trim_start_matches('\n');
            let indent = if into.parent_element().is_some() {
                format!("{indent}  ")
            } else {
                indent.into()
            };
            if own.ends_with("/>") {
                let name = own[1..]
                    .split(|c: char| c.is_whitespace() || c == '/')
                    .next()
                    .unwrap_or("g")
                    .to_string();
                add(&format!("\n{indent}"), "");
                let open = 1;
                starts.iter_mut().for_each(|s| *s += open);
                text = format!(
                    ">{text}\n{}</{name}>",
                    line(whole.start).trim_start_matches('\n')
                );
                whole.end - 2..whole.end
            } else {
                let end = whole.start + own.rfind("</").unwrap_or(own.len());
                let space = self.space_before(end);
                if space.contains('\n') {
                    // Between the last line and the end, which keeps its own indent.
                    let at = end - space.len() + space.rfind('\n').unwrap_or(0) + 1;
                    add(&indent, "\n");
                    at..at
                } else {
                    add(&format!("\n{indent}"), "");
                    text += "\n";
                    end..end
                }
            }
        };
        let change = self.changes.len();
        self.added.extend(starts.into_iter().map(|s| (change, s)));
        self.changes.push((place, text));
    }

    /// Changes that give ids inside of `el` other names, also where something in it points at them.
    fn renaming(&self, el: Node<'a, 'a>, names: &HashMap<String, String>) -> Changes {
        let mut out = vec![];
        for a in el.descendants().flat_map(|n| n.attributes()) {
            let place = a.range_value();
            let raw = &self.text[place.clone()];
            if a.name() == "id" && a.namespace().is_none() {
                out.extend(names.get(a.value()).map(|new| (place, escaped(new))));
                continue;
            }
            // `#name` alone in an href, or in url(...).
            for (at, _) in raw.match_indices('#') {
                let rest = &raw[at + 1..];
                let linked = raw[..at]
                    .trim_end_matches(['\'', '"', ' '])
                    .ends_with("url(");
                let end = match linked {
                    true => rest.find(['\'', '"', ')', ' ']).unwrap_or(rest.len()),
                    false if a.name() == "href" && at == 0 => rest.len(),
                    false => continue,
                };
                if let Some(new) = names.get(&rest[..end]) {
                    let start = place.start + at + 1;
                    out.push((start..start + end, escaped(new)));
                }
            }
        }
        out
    }

    /// The text of an element with other names in it.
    fn source(&self, el: Node<'a, 'a>, names: &HashMap<String, String>) -> String {
        let whole = el.range();
        let mut changes = self.renaming(el, names);
        changes.sort_by_key(|c| c.0.start);
        let (mut out, mut at) = (String::new(), whole.start);
        for (range, new) in changes {
            out += &self.text[at..range.start];
            out += &new;
            at = range.end;
        }
        out + &self.text[at..whole.end]
    }

    fn ids(&self) -> HashSet<String> {
        self.drawing.ids.keys().map(ToString::to_string).collect()
    }

    /// How a copy has to be wrapped to look the same outside of this group.
    fn passed_on(&self, inside: Node<'a, 'a>) -> Result<Vec<(&'static str, String)>, String> {
        let said = |name: &&'static str| {
            let value = inside
                .ancestors()
                .find_map(|a| self.drawing.property(a, name))?;
            Some((*name, value.to_string()))
        };
        Ok(PASSED_ON.iter().filter_map(said).collect())
    }
}

fn points(el: Node) -> Vec<Point> {
    let points = svgtypes::PointsParser::from(el.attribute("points").unwrap_or(""));
    points.map(Point::from).collect()
}

fn only(added: Added) -> Result<String, String> {
    added.map(|a| a.0)
}

/// Another name like this one that nobody has. A silhouette keeps its ending, by which the compiler knows it.
pub(super) fn fresh(name: &str, taken: &mut HashSet<String>) -> String {
    let (stem, end) = name.strip_suffix("_s").map_or((name, ""), |s| (s, "_s"));
    let counted = stem
        .rsplit_once('-')
        .filter(|(s, n)| !s.is_empty() && n.parse::<u32>().is_ok());
    let stem = counted.map_or(stem, |c| c.0);
    let new = (2..)
        .map(|n| format!("{stem}-{n}{end}"))
        .find(|n| !taken.contains(n));
    let new = new.expect("numbers do not end");
    taken.insert(new.clone());
    new
}

/// Moves, turns and sizes elements: each goes where `Affine` brings it in the drawing.
pub fn place(text: &str, moves: &[(usize, Affine)]) -> Result<String, String> {
    only(write(text, |pen| {
        for (one, by) in moves {
            let el = pen.node(*one)?;
            let (around, own) = (pen.around(el)?, pen.transform(el)?);
            if around.determinant().abs() < 1e-12 {
                return Err("The group around it is pressed flat, so nothing in it can be moved. Make the group wider or higher first".into());
            }
            pen.put(el, own, around.inverse() * *by * around * own)?;
            pen.take_boxes_along(el, *by);
        }
        Ok(())
    }))
}

/// Puts the two ends of a `<line>`, given in the drawing.
pub fn ends(text: &str, one: usize, ends: [Point; 2]) -> Result<String, String> {
    only(write(text, |pen| {
        let el = pen.node(one)?;
        let names = ["x1", "y1", "x2", "y2"];
        let old = pen
            .numbers(el, names)
            .ok_or("Its ends are written in a way that cannot be changed by hand here. Ask for the change in the chat")?;
        let back = pen.inside(el)?.inverse();
        let [a, b] = ends.map(|p| back * p);
        pen.write_numbers(el, &names, &old, &[a.x, a.y, b.x, b.y]);
        Ok(())
    }))
}

/// What a shape can be told to be, besides where it goes. A rule may say it for one kind of shape only.
const LOOKS: [&str; 20] = [
    "fill",
    "fill-opacity",
    "fill-rule",
    "stroke",
    "stroke-opacity",
    "stroke-width",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-dasharray",
    "stroke-dashoffset",
    "paint-order",
    "opacity",
    "display",
    "visibility",
    "clip-path",
    "clip-rule",
    "color",
    "mask",
    "filter",
];

impl<'a> Pen<'a> {
    /// Writes the points of a shape. True if it had to become a path for that, and has lost what rules say about its kind.
    fn reshape(&mut self, el: Node<'a, 'a>, curve: &Curve) -> Result<bool, String> {
        let (old, said) = self.curve(el)?;
        if old == *curve {
            return Ok(false);
        }
        let kind = el.tag_name().name();
        let one_line = match &curve.rings[..] {
            [ring] if curve.is_straight() => Some(ring),
            _ => None,
        };
        match (kind, one_line) {
            ("path", _) => {
                self.attribute(el, "d", Some(&curve.text()));
                return Ok(false);
            }
            ("polygon" | "polyline", Some(ring)) if ring.closed == (kind == "polygon") => {
                let place = |p: Point| [p.x, p.y].map(|n| rounded(n, 1e6)).join(",");
                let corners: Vec<String> = ring.nodes.iter().map(|n| place(n.at)).collect();
                self.attribute(el, "points", Some(&corners.join(" ")));
                return Ok(false);
            }
            ("line", Some(ring)) if ring.nodes.len() == 2 && !ring.closed => {
                let [a, b] = [ring.nodes[0].at, ring.nodes[1].at];
                let [c, d] = [old.rings[0].nodes[0].at, old.rings[0].nodes[1].at];
                self.write_numbers(el, said, &[c.x, c.y, d.x, d.y], &[a.x, a.y, b.x, b.y]);
                return Ok(false);
            }
            _ => {}
        }
        self.rename_tag(el, "path");
        // The line stands where the numbers stood.
        let mut d = Some(curve.text());
        for a in el.attributes().filter(|a| a.namespace().is_none()) {
            if !said.contains(&a.name()) {
                continue;
            }
            match d.take() {
                Some(d) => self.changes.push((a.range(), format!("d=\"{d}\""))),
                None => self.drop_attribute(a.range()),
            }
        }
        if let Some(d) = d {
            self.attribute(el, "d", Some(&d));
        }
        Ok(true)
    }

    /// The points of a shape, in its own coordinates, and the attributes that say them.
    fn curve(&self, el: Node<'a, 'a>) -> Result<(Curve, &'static [&'static str]), String> {
        const ELSEWHERE: &str = "Its form is written in a way that cannot be changed by hand here. Ask for the change in the chat";
        let numbers = |names: [&str; 6]| {
            let used = names.map(|n| if n.is_empty() { "-" } else { n });
            self.numbers(el, used).ok_or(ELSEWHERE.to_string())
        };
        Ok(match el.tag_name().name() {
            "path" => {
                let d = el.attribute("d").unwrap_or("");
                let path = BezPath::from_svg(d)
                    .map_err(|e| format!("Its line is written with a mistake: {e}"))?;
                (Curve::of(&path), &["d"])
            }
            kind @ ("polygon" | "polyline") => {
                (Curve::polygon(points(el), kind == "polygon"), &["points"])
            }
            "line" => {
                let [a, b, c, d, ..] = numbers(["x1", "y1", "x2", "y2", "", ""])?;
                let ends = vec![Point::new(a, b), Point::new(c, d)];
                (Curve::polygon(ends, false), &["x1", "y1", "x2", "y2"])
            }
            "circle" => {
                let [x, y, r, ..] = numbers(["cx", "cy", "r", "", "", ""])?;
                let ring = Curve::ellipse(Point::new(x, y), Vec2::new(r, r));
                (ring, &["cx", "cy", "r"])
            }
            "ellipse" => {
                let [x, y, rx, ry, ..] = numbers(["cx", "cy", "rx", "ry", "", ""])?;
                let ring = Curve::ellipse(Point::new(x, y), Vec2::new(rx, ry));
                (ring, &["cx", "cy", "rx", "ry"])
            }
            "rect" => {
                let [x, y, w, h, rx, ry] = numbers(["x", "y", "width", "height", "rx", "ry"])?;
                let has = |name| self.drawing.property(el, name).is_some_and(|v| v != "auto");
                let (rx, ry) = match (has("rx"), has("ry")) {
                    (true, false) => (rx, rx),
                    (false, true) => (ry, ry),
                    _ => (rx, ry),
                };
                let round = Vec2::new(rx.min(w / 2.0), ry.min(h / 2.0));
                let ring = Curve::rectangle(Rect::new(x, y, x + w, y + h), round);
                (ring, &["x", "y", "width", "height", "rx", "ry"])
            }
            "use" => {
                return Err("This is a copy of another shape. Change the points of that one, and the copy follows".into());
            }
            _ => return Err("This has no points of its own".into()),
        })
    }

    /// The name of the tag at both of its ends.
    fn rename_tag(&mut self, el: Node<'a, 'a>, name: &str) {
        let old = el.tag_name().name();
        let range = el.range();
        let source = &self.text[range.clone()];
        // Something like `svg:rect` keeps what stands before.
        let end = source
            .find(|c: char| c.is_whitespace() || "/>".contains(c))
            .unwrap_or(source.len());
        let start = range.start + end;
        self.changes.push((start - old.len()..start, name.into()));
        if !source.ends_with("/>")
            && let Some(last) = source.rfind("</")
        {
            let tail = &source[last..source.len() - 1];
            let end = range.start + last + tail.trim_end().len();
            self.changes.push((end - old.len()..end, name.into()));
        }
    }
}

/// The points of a shape in its own coordinates, or why it has none that a hand could take.
pub fn curve(text: &str, one: usize) -> Result<Curve, String> {
    let mut out = Curve::default();
    write(text, |pen| {
        let el = pen.node(one)?;
        // What has no way back from the screen cannot follow the pointer.
        if pen.inside(el)?.determinant().abs() < 1e-12 {
            return Err("This is pressed flat, so its points cannot be told apart. Make it wider or higher first".into());
        }
        out = pen.curve(el)?.0;
        Ok(())
    })?;
    Ok(out)
}

/// Gives a shape these points. It stays what it is as long as it can say them, and becomes a path otherwise.
pub fn reshape(text: &str, one: usize, curve: &Curve) -> Result<String, String> {
    reshape_all(text, &[(one, curve.clone())])
}

/// The same for several at once: the file is read as often as for one.
fn reshape_all(text: &str, which: &[(usize, Curve)]) -> Result<String, String> {
    // What those that became a path looked like before.
    let mut before: Vec<(usize, Vec<Option<String>>)> = vec![];
    let new = only(write(text, |pen| {
        for (one, curve) in which {
            let el = pen.node(*one)?;
            if pen.reshape(el, curve)? {
                let looks = LOOKS.iter();
                let looks = looks.map(|name| pen.drawing.property(el, name).map(String::from));
                before.push((*one, looks.collect()));
            }
        }
        Ok(())
    }))?;
    if before.is_empty() {
        return Ok(new);
    }
    // A rule for `rect` does not count for a path, and one for `path` counts from now on.
    let mut others = vec![];
    write(&new, |pen| {
        for (one, before) in &before {
            let el = pen.node(*one)?;
            for (name, before) in LOOKS.iter().zip(before) {
                if pen.drawing.property(el, name) == before.as_deref() {
                    continue;
                }
                let mut around = el.ancestors().skip(1);
                let passed = around.find_map(|a| pen.drawing.property(a, name));
                let passed = passed.filter(|_| PASSED_ON.contains(name));
                let value = before.as_deref().or(passed).unwrap_or(usual(name));
                others.push((*name, *one, value.to_string()));
            }
        }
        Ok(())
    })?;
    LOOKS.iter().try_fold(new, |text, name| {
        let mut these = others.iter().filter(|o| o.0 == *name).peekable();
        if these.peek().is_none() {
            return Ok(text);
        }
        only(write(&text, |pen| {
            these.try_for_each(|(name, one, value)| {
                let el = pen.node(*one)?;
                pen.style(el, name, Some(value))
            })
        }))
    })
}

/// How many other places of the drawing show this shape too, or are cut by it.
pub fn used(text: &str, one: usize) -> usize {
    let mut count = 0;
    let counted = write(text, |pen| {
        let el = pen.node(one)?;
        let names: Vec<&str> = el.ancestors().filter_map(|a| a.attribute("id")).collect();
        let points = |n: &Node| {
            let name = href(*n).and_then(|h| h.strip_prefix('#'));
            n.has_tag_name((SVG, "use")) && name.is_some_and(|n| names.contains(&n))
        };
        count = el_all(pen).filter(points).count();
        Ok(())
    });
    counted.map_or(0, |_| count)
}

/// What a property says where nobody says anything.
fn usual(name: &str) -> &'static str {
    match name {
        "fill" | "color" => "#000000",
        "stroke" | "stroke-dasharray" | "clip-path" | "mask" | "filter" => "none",
        "fill-rule" | "clip-rule" => "nonzero",
        "stroke-linecap" => "butt",
        "stroke-linejoin" => "miter",
        "stroke-miterlimit" => "4",
        "stroke-dashoffset" => "0",
        "display" => "inline",
        "visibility" => "visible",
        "paint-order" => "normal",
        _ => "1",
    }
}

/// Gives elements a property such as `fill`.
pub fn set(text: &str, which: &[usize], name: &str, value: &str) -> Result<String, String> {
    only(write(text, |pen| {
        which.iter().try_for_each(|one| {
            let el = pen.node(*one)?;
            pen.property(el, name, value)
        })
    }))
}

/// Whether each of these is filled by the even-odd rule, which one that is made of them has to know. Or why they cannot
/// become one shape: what one of them is cut by would be lost.
pub fn even_odd(text: &str, which: &[usize]) -> Result<Vec<bool>, String> {
    let mut out = vec![];
    write(text, |pen| {
        let mut cuts = vec![];
        for one in which {
            let el = pen.node(*one)?;
            let mut around = el.ancestors();
            let rule = around.find_map(|a| pen.drawing.property(a, "fill-rule"));
            out.push(rule == Some("evenodd"));
            let cut = |a: &Node| {
                let mut both = ["clip-path", "mask"].into_iter();
                both.any(|name| pen.drawing.property(*a, name).is_some_and(|v| v != "none"))
            };
            cuts.push(el.ancestors().filter(cut).collect::<Vec<_>>());
        }
        match cuts.windows(2).all(|c| c[0] == c[1]) {
            true => Ok(()),
            false => Err("One of these is cut by another shape, so they cannot become one".into()),
        }
    })?;
    Ok(out)
}

/// How much is seen of each, from 0 to 1.
pub fn fade(text: &str, which: &[usize], seen: f64) -> Result<String, String> {
    let seen = number(seen.clamp(0.0, 1.0));
    only(write(text, |pen| {
        which.iter().try_for_each(|one| {
            let el = pen.node(*one)?;
            pen.plain(el, "opacity", &seen, "1")
        })
    }))
}

/// How the corners of a line are: `miter`, `round` or `bevel`.
pub fn join(text: &str, which: &[usize], how: &str) -> Result<String, String> {
    only(write(text, |pen| {
        for one in which {
            let el = pen.node(*one)?;
            pen.property(el, "stroke-linejoin", how)?;
            // Without a limit of its own, a line is cut off at a sharp corner in Bonekit sooner than anywhere else.
            let mut around = el.ancestors();
            let limit = around.any(|el| pen.drawing.said(el, "stroke-miterlimit").is_some());
            if how == "miter" && !limit {
                pen.property(el, "stroke-miterlimit", "4")?;
            }
        }
        Ok(())
    }))
}

const NO_CORNERS: &str = "Only a rectangle has corners that can be made round";

/// Gives rectangles round corners. How far they reach, sideways and down, counts in the coordinates of each.
pub fn round(text: &str, which: &[(usize, Vec2)]) -> Result<String, String> {
    only(write(text, |pen| {
        for (one, by) in which {
            let el = pen.node(*one)?;
            let size = pen.numbers(el, ["width", "height"]);
            let size =
                size.filter(|[w, h]| el.tag_name().name() == "rect" && *w >= 0.0 && *h >= 0.0);
            let [w, h] = size.ok_or(NO_CORNERS)?;
            let x = number(by.x.clamp(0.0, w / 2.0));
            let y = number(by.y.clamp(0.0, h / 2.0));
            if x == y {
                pen.plain(el, "rx", &x, "0")?;
            } else {
                pen.property(el, "rx", &x)?;
            }
            // One number is enough for a round corner.
            match pen.drawing.said(el, "ry") {
                None | Some(Said::Attribute) if x == y => pen.attribute(el, "ry", None),
                _ => pen.property(el, "ry", &y)?,
            }
        }
        Ok(())
    }))
}

/// Gives each corner of a rectangle a roundness of its own, from the one at the top left and clockwise. A `<rect>` has
/// only one for all, so it becomes a path where they differ, and what is a path stays one. `Element::round` reads both.
pub fn corners(text: &str, which: &[(usize, [Vec2; 4])]) -> Result<String, String> {
    let mut plain = vec![];
    let mut own = vec![];
    only(write(text, |pen| {
        for (one, by) in which {
            let el = pen.node(*one)?;
            let r = match el.tag_name().name() {
                "rect" if by.iter().all(|b| b == &by[0]) => {
                    plain.push((*one, by[0]));
                    continue;
                }
                "rect" => {
                    let all = ["x", "y", "width", "height"];
                    let [x, y, w, h] = pen.numbers(el, all).ok_or(NO_CORNERS)?;
                    // Nothing is seen of it, and a path in its place would have a line.
                    if w <= 0.0 || h <= 0.0 {
                        return Err(NO_CORNERS.into());
                    }
                    Rect::new(x, y, x + w, y + h)
                }
                _ => {
                    let (r, was) = pen.curve(el)?.0.as_rounded().ok_or(NO_CORNERS)?;
                    // It stays as another program wrote it.
                    if was.iter().zip(by).all(|(a, b)| (*a - *b).hypot() < 1e-6) {
                        continue;
                    }
                    r
                }
            };
            own.push((*one, Curve::rounded(r, fitting(r, *by))));
        }
        Ok(())
    }))?;
    reshape_all(&round(text, &plain)?, &own)
}

/// Makes round corners smaller, all by the same part, until two of them fit on each side.
fn fitting(r: Rect, by: [Vec2; 4]) -> [Vec2; 4] {
    let [a, b, c, d] = by.map(|b| Vec2::new(b.x.max(0.0), b.y.max(0.0)));
    let wide = (a.x + b.x).max(c.x + d.x) / r.width();
    let high = (a.y + d.y).max(b.y + c.y) / r.height();
    // As a full circle it would be no rectangle any more, and its corners could not be changed again.
    let whole = [a, b, c, d].iter().all(|k| k.x > 0.0 && k.y > 0.0);
    let most = if whole && wide >= 1.0 && high >= 1.0 {
        0.9995
    } else {
        1.0
    };
    let part = (most / wide.max(high)).min(1.0);
    [a, b, c, d].map(|k| k * part)
}

/// Cuts the lines of elements into dashes with gaps between them, or makes them whole again.
// shortcut: something with a pathLength counts them by that and not as the panel says, which matters once a drawing
// program writes one.
pub fn dash(text: &str, which: &[(usize, Option<[f64; 2]>)]) -> Result<String, String> {
    only(write(text, |pen| {
        which.iter().try_for_each(|(one, dashes)| {
            let el = pen.node(*one)?;
            let says = dashes.map(|all| all.map(|n| number(n.max(0.0))).join(" "));
            let says = says.unwrap_or("none".into());
            let mut around = el.ancestors().skip(1);
            match around.any(|a| pen.drawing.property(a, "stroke-dasharray").is_some()) {
                true => pen.property(el, "stroke-dasharray", &says),
                false => pen.plain(el, "stroke-dasharray", &says, "none"),
            }
        })
    }))
}

/// Writes attributes of one element, or takes them away.
pub fn attributes(text: &str, one: usize, all: &[(&str, Option<&str>)]) -> Result<String, String> {
    all.iter()
        .try_fold(text.to_string(), |text, (name, value)| {
            only(write(&text, |pen| {
                let el = pen.node(one)?;
                pen.attribute(el, name, *value);
                Ok(())
            }))
        })
}

/// Gives elements a colour that has a name in `<style>`, by that name. `name` is `fill` or `stroke`.
pub fn set_named(
    text: &str,
    which: &[usize],
    name: &str,
    class: &str,
    value: &str,
) -> Result<String, String> {
    let named = only(write(text, |pen| {
        for one in which {
            let el = pen.node(*one)?;
            let rule = |class: &str| {
                let mut rules = pen.drawing.sheet.rules.iter();
                rules.find(|r| plain_class(&r.selector.to_string()) == Some(class))
            };
            // Another name for the same property makes room. One that says more than that stays.
            let other = |c: &&str| {
                rule(c).is_some_and(|r| r.declarations.len() == 1 && r.declarations[0].name == name)
            };
            let classes = el.attribute("class").unwrap_or("").split_whitespace();
            let mut classes: Vec<&str> = classes.filter(|c| *c != class && !other(c)).collect();
            classes.push(class);
            pen.attribute(el, "class", Some(&classes.join(" ")));
            pen.style(el, name, None)?;
        }
        Ok(())
    }))?;
    // Something stronger may still say another colour. Then the shape gets it for itself.
    let mut left = vec![];
    write(&named, |pen| {
        for one in which {
            let el = pen.node(*one)?;
            if pen.drawing.property(el, name) != Some(value) {
                left.push(*one);
            }
        }
        Ok(())
    })?;
    match left.is_empty() {
        true => Ok(named),
        false => set(&named, &left, name, value),
    }
}

/// Hides elements or shows them again.
pub fn hide(text: &str, which: &[usize], hidden: bool) -> Result<String, String> {
    only(write(text, |pen| {
        for one in which {
            let el = pen.node(*one)?;
            if hidden {
                pen.property(el, "display", "none")?;
                continue;
            }
            if pen.drawing.property(el, "display") == Some("none") {
                match pen.drawing.said(el, "display") {
                    Some(Said::Style) => pen.style(el, "display", None)?,
                    Some(Said::Rule(_)) => pen.style(el, "display", Some("inline"))?,
                    _ => pen.attribute(el, "display", None),
                }
            }
            let unseen = ["hidden", "collapse"];
            if pen
                .drawing
                .property(el, "visibility")
                .is_some_and(|v| unseen.contains(&v))
            {
                pen.property(el, "visibility", "visible")?;
            }
        }
        Ok(())
    }))
}

/// Holds elements in place, for this editor. The mark that Inkscape writes counts too, and goes when it is let go.
pub fn lock(text: &str, which: &[usize], locked: bool) -> Result<String, String> {
    only(write(text, |pen| {
        for one in which {
            let el = pen.node(*one)?;
            pen.attribute(el, "data-locked", locked.then_some("true"));
            let mut all = el.attributes();
            let foreign = all.find(|a| a.name() == "insensitive" && a.namespace().is_some());
            if let Some(foreign) = foreign.filter(|_| !locked) {
                pen.drop_attribute(foreign.range());
            }
        }
        Ok(())
    }))
}

/// Gives an element another name, everywhere in the drawing where something points at it.
pub fn rename(text: &str, one: usize, name: &str) -> Result<String, String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join("-");
    if name.is_empty() {
        return Err("A name needs a letter".into());
    }
    if name.contains(['"', '\'', '<', '>', '&', '#', '(', ')', ';', '{', '}']) {
        return Err("A name can have letters, numbers, - and _".into());
    }
    only(write(text, |pen| {
        let el = pen.node(one)?;
        if shown(el) == name {
            return Ok(());
        }
        let others = pen.nodes.iter().filter(|n| n.0 != el);
        if pen.drawing.ids.contains_key(&name[..]) || others.into_iter().any(|n| shown(n.0) == name)
        {
            return Err(format!("There is another \"{name}\" already"));
        }
        // Inkscape and Affinity keep the name that a person sees beside the id.
        let label = el
            .attributes()
            .filter(|a| a.namespace().is_some())
            .find(|a| ["label", "id"].contains(&a.name()) && a.value() == shown(el));
        if let Some(label) = label {
            pen.changes.push((label.range_value(), escaped(&name)));
            return Ok(());
        }
        match el.attribute("id") {
            Some(old) => {
                let names = HashMap::from([(old.to_string(), name.clone())]);
                let changes = pen.renaming(el.document().root_element(), &names);
                pen.changes.extend(changes);
            }
            None => pen.attribute(el, "id", Some(&name)),
        }
        Ok(())
    }))
}

/// Gives an id to those of these elements that have none, by which they can be told from the others. Gives all their ids.
pub fn named(text: &str, which: &[usize]) -> Result<(String, Vec<String>), String> {
    let mut ids = vec![];
    let new = only(write(text, |pen| {
        let mut taken = pen.ids();
        for one in which {
            let el = pen.node(*one)?;
            let id = el.attribute("id").map(String::from).unwrap_or_else(|| {
                let id = match el.tag_name().name() {
                    "g" => "group",
                    "rect" => "rectangle",
                    "use" => "copy",
                    "path" => "shape",
                    kind => kind,
                };
                let id = match taken.insert(id.to_string()) {
                    true => id.to_string(),
                    false => fresh(id, &mut taken),
                };
                pen.attribute(el, "id", Some(&id));
                id
            });
            ids.push(id);
        }
        Ok(())
    }))?;
    Ok((new, ids))
}

/// Takes elements out.
pub fn remove(text: &str, which: &[usize]) -> Result<String, String> {
    only(write(text, |pen| {
        let gone: Vec<Node> = which
            .iter()
            .map(|one| pen.node(*one))
            .collect::<Result<_, _>>()?;
        if gone.iter().any(|el| el.parent_element().is_none()) {
            return Err("The drawing itself cannot be deleted".into());
        }
        let inside = |el: Node| gone.iter().any(|g| el.ancestors().any(|a| a == *g));
        let kept = el_all(pen).filter(|el| !inside(*el));
        for el in kept.collect::<Vec<_>>() {
            // Its own attributes alone: what lies in it is asked by itself.
            let tag = el
                .attributes()
                .map(|a| a.value())
                .filter(|v| v.contains('#'));
            for id in tag.flat_map(|v| v.split('#').skip(1)) {
                let id = &id[..id.find(['"', '\'', ')']).unwrap_or(id.len())];
                if pen.drawing.ids.get(id).is_some_and(|to| inside(*to)) {
                    return Err(format!(
                        "Another shape is made from \"{id}\", so it has to stay"
                    ));
                }
            }
        }
        for el in gone {
            let cut = pen.cut(el);
            pen.changes.push((cut, String::new()));
        }
        Ok(())
    }))
}

fn el_all<'a>(pen: &Pen<'a>) -> impl Iterator<Item = Node<'a, 'a>> + use<'a> {
    let root = pen.nodes[0].0;
    root.descendants().filter(Node::is_element)
}

/// Puts a copy right in front of each element, with names of its own.
pub fn duplicate(text: &str, which: &[usize]) -> Added {
    write(text, |pen| {
        let mut taken = pen.ids();
        for one in which {
            let el = pen.node(*one)?;
            let up = el
                .parent_element()
                .ok_or("The drawing itself cannot be copied")?;
            let ids = el.descendants().filter_map(|n| n.attribute("id"));
            let names = ids
                .map(|id| (id.to_string(), fresh(id, &mut taken)))
                .collect();
            let source = pen.source(el, &names);
            let next = el.next_siblings().skip(1).find(Node::is_element);
            pen.insert(up, next, &[source], &[]);
        }
        Ok(())
    })
}

/// Puts a new element into a group, in front of everything there.
pub fn add(text: &str, into: usize, source: &str) -> Added {
    write(text, |pen| {
        let into = pen.node(into)?;
        pen.insert(into, None, &[source.into()], &[]);
        Ok(())
    })
}

/// Puts elements into one group with this id, where the one in front of the others was.
pub fn group(text: &str, which: &[usize], id: &str) -> Added {
    let front = *which.iter().max().ok_or("Nothing is chosen")?;
    let (text, new) = write(text, |pen| {
        let el = pen.node(front)?;
        let up = el
            .parent_element()
            .ok_or("The drawing itself cannot go into a group")?;
        let next = el.next_siblings().skip(1).find(Node::is_element);
        pen.insert(up, next, &[format!("<g id=\"{id}\"/>")], &[]);
        Ok(())
    })?;
    // It was put in behind all of them in the file, so their numbers are the same.
    let (text, inside) = order(&text, which, new[0], None)?;
    Ok((text, vec![inside[0] - 1]))
}

/// Takes a group away and leaves what is in it where it is.
pub fn ungroup(text: &str, one: usize) -> Added {
    let mut place = (vec![], 0, None);
    write(text, |pen| {
        let el = pen.node(one)?;
        let up = el.parent_element().filter(|_| el.tag_name().name() == "g");
        let up = up.ok_or("This is no group")?;
        if words::is_words(el) {
            return Err("These are words. Make plain shapes of them first".into());
        }
        let plain = |a: &roxmltree::Attribute| {
            a.namespace().is_some() || ["id", "transform"].contains(&a.name())
        };
        if !el.attributes().all(|a| plain(&a)) {
            return Err("This group gives its shapes something together, such as a colour, so it has to stay".into());
        }
        let number = |el: Node| pen.nodes.iter().position(|n| n.0 == el);
        let next = el.next_siblings().skip(1).find(Node::is_element);
        place = (
            el.children().filter_map(number).collect(),
            number(up).unwrap_or(0),
            next.and_then(number),
        );
        Ok(())
    })?;
    let (kids, up, next) = place;
    if kids.is_empty() {
        return Err("Nothing is in this group".into());
    }
    let (text, new) = order(text, &kids, up, next)?;
    let text = remove(&text, &[one])?;
    Ok((text, new.iter().map(|i| i - 1).collect()))
}

/// A group that lies in `<defs>` and is drawn once comes to the place where it is drawn, as in a traced picture, so that
/// its shapes can be taken one by one.
pub fn unfold(text: &str) -> Result<String, String> {
    only(write(text, |pen| {
        for el in el_all(pen).collect::<Vec<_>>() {
            let is_plain = |a: roxmltree::Attribute| ["href", "id"].contains(&a.name());
            if !el.has_tag_name((SVG, "use")) || !el.attributes().all(is_plain) {
                continue;
            }
            let Some(name) = href(el).and_then(|h| h.strip_prefix('#')) else {
                continue;
            };
            let named = |n: &Node| n.attribute("id") == Some(name);
            let Some(group) = el_all(pen).find(named) else {
                continue;
            };
            let points = |n: &Node| href(*n).and_then(|h| h.strip_prefix('#')) == Some(name);
            let defs = group
                .parent_element()
                .filter(|up| up.has_tag_name((SVG, "defs")));
            let Some(defs) = defs.filter(|_| {
                group.has_tag_name((SVG, "g"))
                    && el_all(pen).filter(points).count() == 1
                    && !el.ancestors().any(|a| a.has_tag_name((SVG, "defs")))
            }) else {
                continue;
            };
            let alone = defs.children().filter(Node::is_element).count() == 1;
            let gone = pen.cut(if alone { defs } else { group });
            pen.changes
                .push((el.range(), pen.text[group.range()].into()));
            pen.changes.push((gone, String::new()));
        }
        Ok(())
    }))
}

/// Another place in the order: into this group, behind `below`, or in front of everything. They keep their places in the
/// drawing.
pub fn order(text: &str, which: &[usize], into: usize, below: Option<usize>) -> Added {
    let mut back = vec![];
    let (text, new) = write(text, |pen| {
        let moved: Vec<Node> = which
            .iter()
            .map(|one| pen.node(*one))
            .collect::<Result<_, _>>()?;
        let group = pen.node(into)?;
        if !["g", "svg"].contains(&group.tag_name().name()) {
            return Err("Only a group can hold other shapes".into());
        }
        if group.ancestors().any(|a| moved.contains(&a)) {
            return Err("A group cannot go into itself".into());
        }
        let mut below = below.map(|b| pen.node(b)).transpose()?;
        while let Some(b) = below.filter(|b| moved.contains(b)) {
            below = b.next_siblings().skip(1).find(Node::is_element);
        }
        let there = pen.inside(group)?;
        for el in &moved {
            let here = pen.around(*el)?;
            if there.determinant().abs() < 1e-12 {
                return Err("This group is pressed flat, so nothing can go into it. Make it wider or higher first".into());
            }
            back.push((here.as_coeffs() != there.as_coeffs()).then(|| here * there.inverse()));
            let cut = pen.cut(*el);
            pen.changes.push((cut, String::new()));
        }
        let sources: Vec<String> = moved
            .iter()
            .map(|el| pen.text[el.range()].to_string())
            .collect();
        pen.insert(group, below, &sources, &moved);
        Ok(())
    })?;
    let moves: Vec<(usize, Affine)> = new
        .iter()
        .zip(back)
        .filter_map(|(one, by)| Some((*one, by?)))
        .collect();
    if moves.is_empty() {
        return Ok((text, new));
    }
    // The picture of a part was cut out in the drawing, and there it has not moved.
    let text = only(write(&text, |pen| {
        for (one, by) in &moves {
            let el = pen.node(*one)?;
            let (around, own) = (pen.around(el)?, pen.transform(el)?);
            pen.put(el, own, around.inverse() * *by * around * own)?;
        }
        Ok(())
    }))?;
    Ok((text, new))
}

/// Elements as a small drawing of their own, with everything they need.
pub fn copy(text: &str, which: &[usize]) -> Result<String, String> {
    let mut out = String::new();
    write(text, |pen| {
        let chosen: Vec<Node> = which
            .iter()
            .map(|one| pen.node(*one))
            .collect::<Result<_, _>>()?;
        let first = chosen
            .first()
            .and_then(Node::parent_element)
            .ok_or("Nothing is selected")?;
        let root = pen.nodes[0].0;
        out += "<svg xmlns=\"http://www.w3.org/2000/svg\"";
        for space in root.namespaces() {
            if let Some(name) = space.name().filter(|n| *n != "xml") {
                out += &format!(" xmlns:{name}=\"{}\"", escaped(space.uri()));
            }
        }
        for name in ["viewBox", "width", "height"] {
            out.extend(
                root.attribute(name)
                    .map(|v| format!(" {name}=\"{}\"", escaped(v))),
            );
        }
        out += ">\n";
        for style in root
            .descendants()
            .filter(|n| n.has_tag_name((SVG, "style")))
        {
            out += &pen.text[style.range()];
            out += "\n";
        }
        let inside = |el: &Node| el.ancestors().any(|a| chosen.contains(&a));
        let mut needed: Vec<Node> = vec![];
        for el in &chosen {
            for other in pen.drawing.reached(*el, pen.text) {
                if !inside(&other) && !needed.contains(&other) {
                    needed.push(other);
                }
            }
        }
        let alone: Vec<&Node> = needed
            .iter()
            .filter(|n| !n.ancestors().skip(1).any(|a| needed.contains(&a)))
            .collect();
        if !alone.is_empty() {
            let sources: Vec<&str> = alone.iter().map(|n| &pen.text[n.range()]).collect();
            out += &format!("<defs>\n{}\n</defs>\n", sources.join("\n"));
        }
        out += &format!("<g {COPIED}=\"true\"");
        out.extend(said(pen.inside(first)?).map(|t| format!(" transform=\"{t}\"")));
        for (name, value) in pen.passed_on(first)? {
            out += &format!(" {name}=\"{}\"", escaped(&value));
        }
        out += ">\n";
        for el in &chosen {
            // Out of another group than the first one, it takes its own way there.
            let up = el
                .parent_element()
                .ok_or("The drawing itself cannot be copied")?;
            let source = &pen.text[el.range()];
            let by = pen.inside(first)?.inverse() * pen.inside(up)?;
            match said(by) {
                Some(to) if up != first => out += &format!("<g transform=\"{to}\">{source}</g>\n"),
                _ => out += &format!("{source}\n"),
            }
        }
        out += "</g>\n</svg>\n";
        Ok(())
    })?;
    Ok(out)
}

/// What the sheet says about each element, written at the element, for a drawing with another sheet.
fn without_sheet(text: &str) -> Result<String, String> {
    only(write(text, |pen| {
        for el in el_all(pen) {
            let matching = pen
                .drawing
                .sheet
                .rules
                .iter()
                .filter(|r| r.selector.matches(&super::Styled(el)));
            let mut names: Vec<&str> = matching
                .flat_map(|r| &r.declarations)
                .map(|d| d.name)
                .collect();
            names.sort_unstable();
            names.dedup();
            let from_sheet = |n: &&str| matches!(pen.drawing.said(el, n), Some(Said::Rule(_)));
            let said = names.into_iter().filter(from_sheet);
            let said = said.filter_map(|n| Some(format!("{n}:{}", pen.drawing.property(el, n)?)));
            let own = el
                .attribute("style")
                .map(|s| s.trim().trim_end_matches(';').to_string());
            let all: Vec<String> = own
                .into_iter()
                .filter(|s| !s.is_empty())
                .chain(said)
                .collect();
            if !all.is_empty() {
                pen.attribute(el, "style", Some(&all.join(";")));
            }
            pen.attribute(el, "class", None);
        }
        Ok(())
    }))
}

/// Puts what `copy` gave, or a drawing of another program, into a group.
pub fn paste(text: &str, into: usize, copied: &str) -> Added {
    let copied = copied.trim();
    if copied.len() > MOST_PASTED {
        return Err("What was copied is too large".into());
    }
    let sheets = |text: &str| -> Result<String, String> {
        let doc = parse(text).map_err(|_| "What was copied is not a drawing")?;
        if !doc.root_element().has_tag_name((SVG, "svg")) {
            return Err("What was copied is not a drawing".into());
        }
        let sheets = doc.descendants().filter(|n| n.has_tag_name((SVG, "style")));
        Ok(sheets.filter_map(|n| n.text()).collect())
    };
    let own = sheets(copied)?;
    let copied = match own.trim().is_empty() || sheets(text)?.contains(&own) {
        true => copied.to_string(),
        false => without_sheet(copied)?,
    };
    let (mut sources, mut defs, mut wrap) = (vec![], vec![], None);
    let mut around = (Affine::IDENTITY, vec![]);
    let mut taken = HashMap::new();
    write(text, |pen| {
        let into = pen.node(into)?;
        around = (pen.inside(into)?, pen.passed_on(into)?);
        taken = pen
            .drawing
            .ids
            .iter()
            .map(|(id, el)| (id.to_string(), pen.text[el.range()].to_string()))
            .collect();
        Ok(())
    })?;
    write(&copied, |pen| {
        for el in el_all(pen) {
            let active = ["script", "foreignObject", "iframe"].contains(&el.tag_name().name());
            if active || el.attributes().any(|a| a.name().starts_with("on")) {
                return Err("What was copied holds a program, not only a drawing".into());
            }
        }
        let known = |el: &Node| {
            el.attribute("id").and_then(|id| taken.get(id))
                == Some(&pen.text[el.range()].to_string())
        };
        let mut all: HashSet<String> = taken.keys().cloned().collect();
        let root = pen.nodes[0].0;
        // A gradient that is there already is used again, and everything else gets a name of its own.
        let same = |el: &Node| {
            !SHAPES.contains(&el.tag_name().name()) && !el.has_tag_name("g") && known(el)
        };
        let ids = el_all(pen)
            .filter(|el| !same(el))
            .filter_map(|el| el.attribute("id"));
        let mut names = HashMap::new();
        for id in ids {
            let new = match all.contains(id) {
                true => fresh(id, &mut all),
                false => id.to_string(),
            };
            all.insert(new.clone());
            names.insert(id.to_string(), new);
        }
        for el in root.children().filter(Node::is_element) {
            match el.tag_name().name() {
                "defs" => {
                    let kids = el
                        .children()
                        .filter(Node::is_element)
                        .filter(|k| !k.has_tag_name("style") && !same(k));
                    defs.extend(kids.map(|k| pen.source(k, &names)));
                }
                "linearGradient" | "radialGradient" | "clipPath" | "symbol" if !same(&el) => {
                    defs.push(pen.source(el, &names));
                }
                "g" if el.has_attribute(COPIED) => {
                    let to = pen.transform(el)?;
                    let kids = el.children().filter(Node::is_element);
                    sources.extend(kids.map(|k| pen.source(k, &names)));
                    let passed = pen.passed_on(el)?;
                    if (to.as_coeffs(), &passed) != (around.0.as_coeffs(), &around.1) {
                        wrap = Some((to, passed));
                    }
                }
                name if name == "g" || name == "use" || SHAPES.contains(&name) => {
                    sources.push(pen.source(el, &names))
                }
                _ => {}
            }
        }
        // Another program: everything belongs together, and nothing of the group here is to colour it.
        if !root.children().any(|k| k.has_attribute(COPIED))
            && (sources.len() > 1 || !around.1.is_empty())
        {
            wrap = Some((Affine::IDENTITY, pen.passed_on(root)?));
        }
        Ok(())
    })?;
    if sources.is_empty() {
        return Err("What was copied has no shapes".into());
    }
    if let Some((to, passed)) = wrap {
        if around.0.determinant().abs() < 1e-12 {
            return Err("This group is pressed flat, so nothing can go into it. Make it wider or higher first".into());
        }
        let mut start = String::from("<g");
        start.extend(said(around.0.inverse() * to).map(|t| format!(" transform=\"{t}\"")));
        // What the group here says and the copy did not have goes back to what a drawing starts with.
        let left = around
            .1
            .iter()
            .filter(|(n, _)| !passed.iter().any(|p| p.0 == *n));
        let left: Vec<_> = left.map(|(n, _)| (*n, usual(n).to_string())).collect();
        for (name, value) in passed.iter().chain(&left) {
            start += &format!(" {name}=\"{}\"", escaped(value));
        }
        sources = vec![format!("{start}>\n{}\n</g>", sources.join("\n"))];
    }
    write(text, |pen| {
        let group = pen.node(into)?;
        if !defs.is_empty() {
            let defs = format!("<defs>\n{}\n</defs>", defs.join("\n"));
            sources.insert(0, defs);
        }
        pen.insert(group, None, &sources, &[]);
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::super::scene::{Element, Lines, Scene};
    use super::*;
    use kurbo::Shape as _;

    fn read(text: &str) -> Scene {
        Scene::read(text, None).unwrap()
    }

    fn drawing(program: &str) -> String {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/drawings");
        std::fs::read_to_string(folder.join(program).with_extension("svg")).unwrap()
    }

    /// Everything that is hard to change in place, in one file.
    const HARD: &str = r##"<?xml version="1.0"?>
<!-- keep me -->
<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:x="urn:x" viewBox="0 0 400 300">
  <style>
    /* names */ .skin { fill: #C97A48 } .line { stroke:#112233; stroke-width: 3 } .soft{fill:#ABCDEF;opacity:.5}
  </style>
  <defs>
    <linearGradient id="flat" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="100" y2="0"><stop stop-color="#f00"/><stop offset="1" stop-color="#00f"/></linearGradient>
    <linearGradient id="box"><stop stop-color="#0f0"/><stop offset="1" stop-color="#00f"/></linearGradient>
    <radialGradient id="same" xlink:href="#flat" cx="30" cy="30" r="40" gradientUnits="userSpaceOnUse"/>
    <clipPath id="cut"><rect x="10" y="10" width="60" height="60"/></clipPath>
  </defs>
  <g id="outer" transform="translate(20,30) rotate(15)" fill='#334455' x:note="a &amp; b">
    <g id="inner" transform="matrix(1.2 0.1 -0.2 0.9 5 6)" stroke="black" stroke-width="2">
      <rect id="plain" x="10" y="20" width="30" height="40" rx="4"/>
      <rect id="turned" x="10px" y="20" width="30" height="40" transform="rotate(30 25 40)" class="skin"/>
      <circle id="round" cx="60" cy="50" r="12" style="fill : #FFF ; stroke:none"/>
      <ellipse id="oval" cx="90" cy="50" rx="12" ry="20" class="skin line"/>
      <polygon id="corners" points="0 0, 20 0 20,30"/><line id="stick" x1="1" y1="2" x2="30" y2="44" class="line"/>
    </g>
    <path id="gradient" d="m 5 5 h 40 v 30 a 9 9 0 0 1 -9 9 z" fill="url(#flat)"/>
    <rect id="ground" x="100" width="50" height="30" fill="url(#same)"/>
    <rect id="boxed" x="100" y="60" width="50" height="30" fill="url(#box)"/>
    <rect id="clipped" x="0" y="0" width="80" height="80" clip-path="url(#cut)" fill="#808"/>
    <use id="again" xlink:href="#plain" x="50"/>
  </g>
  <!-- and me --><path id="pressed" transform="matrix(1,0,0,.8,0,9)" d="M200 200h40v40z"
     x:odd = 'yes'   style="fill:rgb(1,2,3)"/>
  <polyline id="open" points="200,10 220,40 260,20" fill="none" stroke="#0a0" stroke-width="4"/>
</svg>
"##;

    fn all() -> Vec<(&'static str, String)> {
        let mut out = vec![("hard", HARD.to_string())];
        out.extend(["original", "inkscape", "figma", "affinity"].map(|p| (p, drawing(p))));
        out
    }

    /// How far two paths lie apart, by points along them.
    fn apart(a: &kurbo::BezPath, b: &kurbo::BezPath) -> f64 {
        let along = |p: &kurbo::BezPath| -> Vec<Point> {
            p.segments()
                .filter(|s| kurbo::ParamCurve::start(s).distance(kurbo::ParamCurve::end(s)) > 1e-3)
                .flat_map(|s| [0.0, 0.3, 0.7].map(|t| kurbo::ParamCurve::eval(&s, t)))
                .collect()
        };
        let (a, b) = (along(a), along(b));
        assert_eq!(a.len(), b.len());
        a.iter()
            .zip(&b)
            .map(|(a, b)| a.distance(*b))
            .fold(0.0, f64::max)
    }

    /// Everything outside of these elements is the same, byte by byte.
    fn untouched(old: &str, new: &str, el: &Range<usize>) {
        assert_eq!(&old[..el.start], &new[..el.start]);
        assert!(new.ends_with(&old[el.end..]), "{new}");
    }

    #[test]
    fn a_group_that_is_drawn_once_comes_to_its_place() {
        let of = |used: &str| {
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9"><g id="figure">{used}</g>
<defs>
<g id="picture"><path id="t1" d="M0 0h9v9z"/></g>
</defs>
</svg>"##
            )
        };
        let out = unfold(&of(r##"<use href="#picture"/>"##)).unwrap();
        let there = r#"<g id="figure"><g id="picture"><path id="t1" d="M0 0h9v9z"/></g></g>"#;
        assert!(out.contains(there) && !out.contains("defs"), "{out}");
        for kept in [
            r##"<use href="#picture"/><use href="#picture"/>"##,
            r##"<use href="#picture" x="3"/>"##,
        ] {
            assert_eq!(unfold(&of(kept)).unwrap(), of(kept));
        }
    }

    #[test]
    fn a_shape_goes_where_it_is_put_and_every_other_byte_stays() {
        let turn = |angle: f64, p: (f64, f64)| Affine::rotate_about(angle, Point::from(p));
        let size = |x: f64, y: f64| {
            Affine::translate((30.0, 40.0))
                * Affine::scale_non_uniform(x, y)
                * Affine::translate((-30.0, -40.0))
        };
        let ways = [
            Affine::translate((12.5, -7.25)),
            turn(0.4, (100.0, 50.0)),
            size(1.5, 1.5),
            size(0.5, 2.0),
        ];
        for (program, text) in all() {
            let old = read(&text);
            for (one, el) in old.elements.iter().enumerate().skip(1) {
                for way in ways {
                    let new = place(&text, &[(one, way)])
                        .unwrap_or_else(|e| panic!("{program} {}: {e}", el.name));
                    untouched(&text, &new, &el.range);
                    let new = read(&new);
                    assert_eq!(new.elements.len(), old.elements.len());
                    for i in 1..old.elements.len() {
                        let (was, is) = (&old.elements[i], &new.elements[i]);
                        let wanted = if old.within(i, one) {
                            way * &was.path
                        } else {
                            was.path.clone()
                        };
                        // A copy of the shape goes along.
                        if was.kind != "use" {
                            // Round corners keep their radius, and a large circle has more pieces, so there the box counts.
                            let box_of = |e: &Element, by: Affine| {
                                by * e.to() * e.bounds.unwrap().to_path(0.1)
                            };
                            let off = match &was.kind[..] {
                                "rect" | "circle" | "ellipse" => {
                                    let by = if old.within(i, one) {
                                        way
                                    } else {
                                        Affine::IDENTITY
                                    };
                                    apart(&box_of(was, by), &box_of(is, Affine::IDENTITY))
                                }
                                _ => apart(&wanted, &is.path),
                            };
                            assert!(
                                off < 0.03,
                                "{program}: {} moved by {way:?}, and {} is {off} off",
                                el.name,
                                was.name
                            );
                        }
                        if !old.within(i, one) && was.kind != "use" {
                            assert_eq!(
                                was.looks, is.looks,
                                "{program}: {} moved, {} changed",
                                el.name, was.name
                            );
                        }
                    }
                }
            }
        }
    }

    /// Everything outside of the value of this attribute is the same, byte by byte.
    fn only_in(old: &str, new: &str, el: &Range<usize>, name: &str) {
        let source = &old[el.clone()];
        let start = |from: &str| {
            let at = from
                .find(&format!(" {name}="))
                .or(from.find(&format!("\n{name}=")));
            at.or_else(|| from.find(&format!("\t{name}=")))
        };
        let at = el.start + start(source).unwrap() + name.len() + 2;
        let quote = old[at..].chars().next().unwrap();
        let end = at + 1 + old[at + 1..].find(quote).unwrap();
        assert_eq!(&old[..=at], &new[..=at]);
        assert!(new.ends_with(&old[end..]));
    }

    #[test]
    fn a_point_moves_and_every_byte_outside_of_its_line_stays() {
        let mut count = 0;
        for (program, text) in all() {
            let old = read(&text);
            for (one, el) in old.elements.iter().enumerate().skip(1) {
                let Ok(was) = curve(&text, one) else {
                    assert!(
                        ["g", "use"].contains(&&el.kind[..]),
                        "{program}: {}",
                        el.name
                    );
                    continue;
                };
                assert_eq!(reshape(&text, one, &was).unwrap(), text);
                for place in was.places().step_by(3) {
                    let at = was.node(place).unwrap().at;
                    let mut there = was.clone();
                    there.put(place, at + kurbo::Vec2::new(3.0, 2.0));
                    let new = reshape(&text, one, &there).unwrap();
                    untouched(&text, &new, &el.range);
                    let said = match &el.kind[..] {
                        "path" => Some("d"),
                        "polygon" | "polyline" => Some("points"),
                        _ => None,
                    };
                    if let Some(name) = said {
                        only_in(&text, &new, &el.range, name);
                    }
                    let after = read(&new);
                    for (i, (a, b)) in old.elements.iter().zip(&after.elements).enumerate() {
                        assert_eq!((&a.id, &a.classes), (&b.id, &b.classes));
                        let same = i == one || a.kind == "use" || a.looks == b.looks;
                        assert!(same, "{program}: {} moved {}", el.name, a.name);
                    }
                    // There and back is the same picture.
                    let mut back = curve(&new, one).unwrap();
                    back.put(place, at);
                    let back = read(&reshape(&new, one, &back).unwrap());
                    let round = ["circle", "ellipse", "rect"].contains(&&el.kind[..]);
                    match round {
                        // Written with four curves, a circle is off by a fourth of a thousandth.
                        true => {
                            let [a, b] = [el, &back.elements[one]].map(|e| e.path.bounding_box());
                            assert!((a.x0 - b.x0).abs().max((a.y1 - b.y1).abs()) < 0.03);
                        }
                        false => assert!(apart(&el.path, &back.elements[one].path) < 1e-3),
                    }
                    let [a, b] = [el, &back.elements[one]].map(|e| (&e.fill.rgb, &e.stroke.rgb));
                    assert_eq!(a, b);
                    count += 1;
                }
            }
        }
        assert!(count > 100, "only {count} points");
    }

    #[test]
    fn every_line_of_the_characters_is_read_and_written_as_it_is() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../characters");
        let mut count = 0;
        for character in std::fs::read_dir(folder).unwrap() {
            let Ok(text) = std::fs::read_to_string(character.unwrap().path().join("drawing.svg"))
            else {
                continue;
            };
            let doc = parse(&text).unwrap();
            let paths = doc.descendants().filter(|n| n.has_tag_name((SVG, "path")));
            for d in paths.filter_map(|n| n.attribute("d")) {
                let was = BezPath::from_svg(d).unwrap();
                let is = BezPath::from_svg(&Curve::of(&was).text()).unwrap();
                assert!(
                    (was.area() - is.area()).abs() < 1e-3 * (1.0 + was.area().abs()),
                    "{d}"
                );
                let [a, b] = [&was, &is].map(|p| p.bounding_box());
                assert!((a.x0 - b.x0).abs() + (a.y1 - b.y1).abs() < 1e-4, "{d}");
                // The same number of lines, open and closed.
                let ends = |p: &BezPath| {
                    p.elements()
                        .iter()
                        .filter(|e| **e == kurbo::PathEl::ClosePath)
                        .count()
                };
                assert_eq!(ends(&was), ends(&is));
                count += 1;
            }
        }
        assert!(count > 1000, "only {count}");
    }

    #[test]
    fn a_shape_becomes_a_path_when_it_has_to_and_looks_as_before() {
        let text = r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:x="urn:x"><style>rect { fill: red } path { stroke: blue; opacity: 0.5 }</style>
<rect x:note="a" id="r" x="10" y="20"
  width="30" height="40" class="k" style="stroke-width:2"><title>mine</title></rect><!-- c -->
<polygon id="p" points="0,0 9,0 9,9"/><line id="l" x1="0" y1="0" x2="9" y2="0" stroke="#0a0"/>
</svg>"##;
        let mut ring = curve(text, 1).unwrap();
        assert_eq!(ring.rings[0].nodes.len(), 4);
        ring.put((0, 1), Point::new(50.0, 15.0));
        let new = reshape(text, 1, &ring).unwrap();
        let line = "<path x:note=\"a\" id=\"r\" d=\"M10 20 L50 15 L40 60 L10 60 Z\" class=\"k\"";
        assert!(new.contains(line), "{new}");
        assert!(new.contains("<title>mine</title></path><!-- c -->"));
        let scene = read(&new);
        let e = &scene.elements[1];
        assert_eq!(
            (e.fill.rgb, e.stroke.is_none()),
            (Some([255, 0, 0]), true),
            "{new}"
        );
        assert!(new.contains("opacity:1"), "{new}");
        // Straight lines stay what they are, and a curve needs a path.
        let mut three = curve(text, 2).unwrap();
        three.add(0, 0, 0.5);
        let new = reshape(text, 2, &three).unwrap();
        assert!(
            new.contains("<polygon id=\"p\" points=\"0,0 4.5,0 9,0 9,9\"/>"),
            "{new}"
        );
        three.smooth((0, 1));
        let new = reshape(text, 2, &three).unwrap();
        assert!(new.contains("<path id=\"p\" d=\"M0 0 C"), "{new}");
        let mut two = curve(text, 3).unwrap();
        two.put((0, 1), Point::new(9.0, 5.0));
        let new = reshape(text, 3, &two).unwrap();
        assert!(
            new.contains("<line id=\"l\" x1=\"0\" y1=\"0\" x2=\"9\" y2=\"5\""),
            "{new}"
        );
    }

    #[test]
    fn says_where_else_a_shape_is_used() {
        let text = r##"<svg xmlns="http://www.w3.org/2000/svg"><g id="a"><path id="b" d="M0 0L9 9 0 9Z"/></g><use href="#a"/><use href="#b"/><use href="#c"/><rect id="c" width="3" height="3"/></svg>"##;
        assert_eq!([used(text, 2), used(text, 6)], [2, 1]);
        assert!(
            curve(text, 3)
                .unwrap_err()
                .contains("copy of another shape")
        );
    }

    #[test]
    fn a_move_and_the_move_back_give_the_same_picture() {
        for (_, text) in all() {
            let old = read(&text);
            for one in 1..old.elements.len() {
                let there = place(&text, &[(one, Affine::translate((31.0, 17.0)))]).unwrap();
                let back =
                    read(&place(&there, &[(one, Affine::translate((-31.0, -17.0)))]).unwrap());
                let far = old.elements[one]
                    .path
                    .bounding_box()
                    .center()
                    .distance(back.elements[one].path.bounding_box().center());
                assert!(far < 0.01);
            }
        }
    }

    #[test]
    fn simple_shapes_keep_simple_numbers() {
        let of = |shape: &str| format!("<svg xmlns=\"http://www.w3.org/2000/svg\">{shape}</svg>");
        let by = |x: f64, y: f64| Affine::translate((x, y));
        let cases = [
            (
                r#"<rect x="1" width="4" height="6"/>"#,
                by(2.0, 3.0),
                r#"<rect x="3" width="4" height="6" y="3"/>"#,
            ),
            (
                r#"<circle cx="5" cy="5" r="5"/>"#,
                Affine::scale(2.0),
                r#"<circle cx="10" cy="10" r="10"/>"#,
            ),
            (
                r#"<circle cx="5" cy="5" r="5"/>"#,
                Affine::scale_non_uniform(2.0, 1.0),
                r#"<circle cx="5" cy="5" r="5" transform="scale(2 1)"/>"#,
            ),
            (
                r#"<polygon points="0 0 4 0 4 4"/>"#,
                by(1.0, 1.0),
                r#"<polygon points="1,1 5,1 5,5"/>"#,
            ),
            (
                r#"<line x2="4" stroke="red"/>"#,
                Affine::rotate(std::f64::consts::FRAC_PI_2),
                r#"<line x2="0" stroke="red" y2="4"/>"#,
            ),
            (
                r#"<g><path d="M0 0h1v1z"/></g>"#,
                by(1.0, 2.0),
                r#"<g transform="translate(1 2)"><path d="M0 0h1v1z"/></g>"#,
            ),
            (r#"<g transform="translate(-1,-2)"/>"#, by(1.0, 2.0), "<g/>"),
            (
                r#"<rect width="4" height="6"/>"#,
                Affine::rotate_about(std::f64::consts::FRAC_PI_2, Point::new(2.0, 3.0)),
                r#"<rect width="4" height="6" transform="rotate(90 2 3)"/>"#,
            ),
        ];
        for (shape, by, wanted) in cases {
            assert_eq!(place(&of(shape), &[(1, by)]).unwrap(), of(wanted));
        }
    }

    #[test]
    fn colours_are_written_where_they_count() {
        let scene = read(HARD);
        let find = |id: &str| {
            scene
                .elements
                .iter()
                .position(|e| e.id.as_deref() == Some(id))
                .unwrap()
        };
        for (id, was) in [
            ("plain", "#334455"),
            ("turned", "#C97A48"),
            ("round", "#FFF"),
            ("oval", "#C97A48"),
            ("pressed", "rgb(1,2,3)"),
            ("gradient", "url(#flat)"),
        ] {
            assert_eq!(scene.elements[find(id)].fill.text, was, "{id}");
            let new = set(HARD, &[find(id)], "fill", "#010203").unwrap();
            untouched(HARD, &new, &scene.elements[find(id)].range);
            let new = read(&new);
            assert_eq!(new.elements[find(id)].fill.text, "#010203", "{id}");
            let others = |s: &Scene| -> Vec<u64> {
                s.elements
                    .iter()
                    .enumerate()
                    .filter(|(i, e)| *i != find(id) && e.kind != "use")
                    .map(|(_, e)| e.looks)
                    .collect()
            };
            assert_eq!(others(&scene), others(&new), "{id}");
        }
        assert_eq!(
            scene.elements[find("turned")].fill.name.as_deref(),
            Some("skin")
        );
        assert_eq!(
            scene.elements[find("oval")].stroke.name.as_deref(),
            Some("line")
        );
        assert_eq!(scene.elements[find("plain")].fill.name, None);
        assert_eq!(scene.elements[find("gradient")].fill.rgb, None);
    }

    #[test]
    fn a_named_colour_is_given_by_its_name() {
        let scene = read(HARD);
        let find = |id: &str| {
            scene
                .elements
                .iter()
                .position(|e| e.id.as_deref() == Some(id))
                .unwrap()
        };
        let which = ["plain", "round", "pressed", "oval"].map(find);
        let new = read(&set_named(HARD, &which, "fill", "skin", "#C97A48").unwrap());
        for one in which {
            assert_eq!(new.elements[one].fill.text, "#C97A48");
            assert_eq!(new.elements[one].fill.name.as_deref(), Some("skin"));
        }
        // The other class of the oval says something about its line, and stays.
        assert_eq!(new.elements[find("oval")].classes, ["line", "skin"]);
        assert_eq!(new.elements[find("round")].stroke.text, "none");
    }

    #[test]
    fn hides_and_locks_and_leaves_no_trace_afterwards() {
        for (program, text) in all() {
            let scene = read(&text);
            for (one, el) in scene.elements.iter().enumerate().skip(1) {
                let hidden = hide(&text, &[one], true).unwrap();
                untouched(&text, &hidden, &el.range);
                assert!(read(&hidden).elements[one].hidden);
                let shown = hide(&hidden, &[one], false).unwrap();
                assert!(!read(&shown).elements[one].hidden, "{program}");
                assert_eq!(shown, text);
                let locked = lock(&text, &[one], true).unwrap();
                assert!(read(&locked).elements[one].locked);
                assert_eq!(lock(&locked, &[one], false).unwrap(), text);
            }
        }
        let by_style =
            "<svg xmlns=\"http://www.w3.org/2000/svg\"><g style=\"fill:red;display:none\"/></svg>";
        assert!(
            hide(by_style, &[1], false)
                .unwrap()
                .contains("style=\"fill:red;\"")
        );
    }

    #[test]
    fn a_shape_that_is_deleted_leaves_no_gap() {
        for (program, text) in all() {
            let scene = read(&text);
            for (one, el) in scene.elements.iter().enumerate().skip(1) {
                let new = match remove(&text, &[one]) {
                    Ok(new) => new,
                    Err(why) => {
                        let id = why.split('"').nth(1).unwrap();
                        assert!(text.contains(&format!("#{id}")), "{program}: {why}");
                        continue;
                    }
                };
                assert_eq!(
                    read(&new).elements.len(),
                    scene.elements.len() - scene.whole(one).len()
                );
                assert!(!new.contains(&text[el.range.clone()]));
                assert_eq!(
                    new.lines().filter(|l| l.trim().is_empty()).count(),
                    text.lines().filter(|l| l.trim().is_empty()).count()
                );
            }
        }
        assert!(remove(HARD, &[0]).is_err());
    }

    #[test]
    fn a_copy_looks_the_same_and_has_names_of_its_own() {
        for (program, text) in all() {
            let scene = read(&text);
            for (one, el) in scene.elements.iter().enumerate().skip(1) {
                let (new, which) = duplicate(&text, &[one]).unwrap();
                let after = read(&new);
                let [copy] = which[..] else {
                    panic!("{program}: {which:?}")
                };
                assert_eq!(copy, scene.whole(one).end, "{program}: {}", el.name);
                for (a, b) in scene.whole(one).zip(after.whole(copy)) {
                    assert_eq!(
                        scene.elements[a].looks, after.elements[b].looks,
                        "{program}: {}",
                        scene.elements[a].name
                    );
                }
                let doc = parse(&new).unwrap();
                let ids: Vec<_> = doc
                    .descendants()
                    .filter_map(|n| n.attribute("id"))
                    .collect();
                assert_eq!(
                    ids.iter().collect::<HashSet<_>>().len(),
                    ids.len(),
                    "{program}"
                );
                // Taking it out again gives the file as it was.
                assert_eq!(
                    remove(&new, &[copy]).unwrap(),
                    text,
                    "{program}: {}",
                    el.name
                );
            }
        }
        let mut taken = HashSet::from(["leg-2".into()]);
        assert_eq!(fresh("leg", &mut taken), "leg-3");
        assert_eq!(fresh("leg-3", &mut taken), "leg-4");
        assert_eq!(fresh("leg_s", &mut taken), "leg-2_s");
    }

    #[test]
    fn copied_and_pasted_it_looks_the_same_anywhere() {
        let empty = "<svg xmlns=\"http://www.w3.org/2000/svg\">\n</svg>\n";
        let other = "<svg xmlns=\"http://www.w3.org/2000/svg\"><style>.skin{fill:#000}</style><g transform=\"rotate(20)\" fill=\"red\" stroke=\"blue\"><path id=\"plain\"/></g></svg>";
        for (program, text) in all() {
            let scene = read(&text);
            for (one, el) in scene.elements.iter().enumerate().skip(1) {
                if scene.is(one, |e| !e.path.is_empty() && e.kind == "use") {
                    continue;
                }
                let copied = copy(&text, &[one]).unwrap();
                for (onto, into) in [(empty, 0), (other, 1), (&text[..], el.up), (&text[..], 0)] {
                    let (new, which) = match paste(onto, into, &copied) {
                        Ok(new) => new,
                        // Names of Inkscape's own are not known in every drawing.
                        Err(why) => {
                            assert!(
                                ["inkscape", "affinity", "hard"].contains(&program)
                                    && why.contains("could not be read"),
                                "{why}"
                            );
                            continue;
                        }
                    };
                    let after = read(&new);
                    let looks = |s: &Scene, r: Range<usize>| -> Vec<Rect> {
                        s.elements[r]
                            .iter()
                            .filter(|e| !e.path.is_empty())
                            .map(|e| e.path.bounding_box())
                            .collect()
                    };
                    let pasted: Vec<Rect> = which
                        .iter()
                        .flat_map(|i| looks(&after, after.whole(*i)))
                        .collect();
                    let wanted = looks(&scene, scene.whole(one));
                    assert_eq!(pasted.len(), wanted.len(), "{program}: {}", el.name);
                    for (a, b) in pasted.iter().zip(&wanted) {
                        let off = (a.origin() - b.origin()).hypot()
                            + (a.size() - b.size()).to_vec2().hypot();
                        assert!(off < 0.05, "{program}: {} is {off} off", el.name);
                    }
                    let inks = |s: &Scene, r: Range<usize>| -> Vec<[Option<[u8; 3]>; 2]> {
                        s.elements[r]
                            .iter()
                            .filter(|e| !e.path.is_empty())
                            .map(|e| [e.fill.rgb, e.stroke.rgb])
                            .collect()
                    };
                    let pasted: Vec<_> = which
                        .iter()
                        .flat_map(|i| inks(&after, after.whole(*i)))
                        .collect();
                    assert_eq!(
                        pasted,
                        inks(&scene, scene.whole(one)),
                        "{program}: {}",
                        el.name
                    );
                    assert!(!new.contains(COPIED));
                }
            }
        }
    }

    #[test]
    fn what_another_program_copied_is_taken_and_what_runs_is_not() {
        let figma = r##"<svg width="20" height="20" viewBox="0 0 20 20" fill="none" xmlns="http://www.w3.org/2000/svg"><rect width="20" height="20" fill="url(#box)"/><path d="M0 0h4v4z" stroke="#123456"/><defs><linearGradient id="box"><stop stop-color="red"/></linearGradient></defs></svg>"##;
        let (new, which) = paste(HARD, 0, figma).unwrap();
        let scene = read(&new);
        assert_eq!(which.len(), 1);
        let kids: Vec<_> = scene.kids(which[0]).collect();
        assert_eq!(scene.elements[kids[0]].fill.text, "url(#box-2)");
        assert_eq!(
            (
                &scene.elements[kids[1]].fill.text[..],
                scene.elements[kids[1]].stroke.rgb
            ),
            ("none", Some([0x12, 0x34, 0x56]))
        );
        for bad in [
            "hello",
            "<html/>",
            "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
            "<svg xmlns=\"http://www.w3.org/2000/svg\"><g><script/></g><path d=\"M0 0h1v1z\"/></svg>",
            "<svg xmlns=\"http://www.w3.org/2000/svg\"><path onclick=\"a()\" d=\"M0 0h1v1z\"/></svg>",
        ] {
            assert!(paste(HARD, 0, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn another_order_keeps_every_shape_in_its_place() {
        for (program, text) in all() {
            let scene = read(&text);
            for one in 1..scene.elements.len() {
                for (into, below) in [
                    (scene.elements[one].up, None),
                    (0, None),
                    (0, scene.kids(0).next()),
                    (
                        scene.elements[one].up,
                        scene.kids(scene.elements[one].up).next(),
                    ),
                ] {
                    if scene.within(into, one) {
                        continue;
                    }
                    let (new, which) = order(&text, &[one], into, below).unwrap();
                    let after = read(&new);
                    assert_eq!(after.elements.len(), scene.elements.len());
                    let [now] = which[..] else {
                        panic!("{program}: {which:?}")
                    };
                    for (a, b) in scene.whole(one).zip(after.whole(now)) {
                        let (a, b) = (&scene.elements[a], &after.elements[b]);
                        assert_eq!(a.id, b.id);
                        if a.kind != "use" {
                            let off = apart(&a.path, &b.path);
                            assert!(off < 0.03, "{program}: {} is {off} off", a.name);
                        }
                    }
                    let kids: Vec<_> = after.kids(after.elements[now].up).collect();
                    assert_eq!(
                        kids.last() == Some(&now),
                        below.is_none() || kids.len() == 1,
                        "{program}"
                    );
                }
            }
        }
        assert!(order(HARD, &[1], 2, None).is_err());
    }

    #[test]
    fn each_corner_can_be_round_by_itself_again_and_again() {
        let svg = |inside: &str| {
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200">{inside}</svg>"#
            )
        };
        let k = |all: [f64; 4]| all.map(|n| Vec2::new(n, n));
        let round = |text: &str| {
            let e = read(text).elements.remove(1);
            let all = e
                .round
                .map(|all| all.map(|v| (v.x * 100.0).round() / 100.0));
            (e.kind, all, e.bounds.unwrap())
        };
        let r = Rect::new(10.0, 20.0, 110.0, 80.0);
        let rect = svg(
            r##"<rect id="card" x="10" y="20" width="100" height="60" rx="8" fill="#123456"/>"##,
        );
        // The same for all is one number of the rectangle.
        let same = corners(&rect, &[(1, k([12.0; 4]))]).unwrap();
        assert_eq!(same, rect.replace("rx=\"8\"", "rx=\"12\""));
        let mut text = corners(&rect, &[(1, k([12.0, 0.0, 30.0, 5.0]))]).unwrap();
        assert!(
            text.contains(r##"<path id="card" d="M22 20 L110 20"##),
            "{text}"
        );
        for all in [
            [12.0, 0.0, 30.0, 5.0],
            [0.0; 4],
            [30.0, 30.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 60.0],
            [30.0; 4],
            [7.0; 4],
        ] {
            text = corners(&text, &[(1, k(all))]).unwrap();
            assert_eq!(round(&text), ("path".into(), Some(all), r), "{text}");
        }
        // Too much is made to fit, on the side where it does not.
        text = corners(&text, &[(1, k([90.0, 30.0, 0.0, 0.0]))]).unwrap();
        assert_eq!(round(&text).1, Some([60.0, 20.0, 0.0, 0.0]));
        // A square made as round as it goes still has corners to change.
        let square = svg(r#"<path d="M0 0H50V50H0Z"/>"#);
        let whole = corners(&square, &[(1, k([25.0; 4]))]).unwrap();
        assert_eq!(round(&whole).1, Some([24.99; 4]));
        // As Figma, Illustrator and Inkscape write such a rectangle, whichever way round and from wherever.
        for (d, all) in [
            (
                "M10 32C10 25.3726 15.3726 20 22 20H98C104.627 20 110 25.3726 110 32V80H10V32Z",
                [12.0, 12.0, 0.0, 0.0],
            ),
            (
                "M110,80H10V20h88c6.63,0,12,5.37,12,12v48Z",
                [0.0, 12.0, 0.0, 0.0],
            ),
            (
                "m 22,20 h 88 v 60 H 10 V 32 A 12,12 0 0 1 22,20 Z",
                [12.0, 0.0, 0.0, 0.0],
            ),
            (
                "M22 20C15.37 20 10 25.37 10 32V80H110V20Z",
                [12.0, 0.0, 0.0, 0.0],
            ),
        ] {
            assert_eq!(
                round(&svg(&format!(r#"<path d="{d}"/>"#))).1,
                Some(all),
                "{d}"
            );
        }
        for not in [
            "M0 0H50V50Z",
            "M0 0L50 1V50H0Z",
            "M0 0H50V50H25V25H0Z",
            "M0 0H50V50H0",
            "M50 25A25 25 0 1 1 0 25A25 25 0 1 1 50 25Z",
            "M0 0H50V20C50 20 50 50 20 50H0Z",
            "M0 0H50V50H0ZM10 10H20V20H10Z",
        ] {
            let text = svg(&format!(r#"<path d="{not}"/>"#));
            assert_eq!(round(&text).1, None, "{not}");
            assert!(corners(&text, &[(1, k([1.0; 4]))]).is_err());
        }
    }

    #[test]
    fn a_line_gets_dashes_and_loses_them() {
        let text = r##"<svg xmlns="http://www.w3.org/2000/svg"><g stroke="#000" stroke-dasharray="4"><path d="M0 0h90"/></g><path stroke="#000" d="M0 9h90"/></svg>"##;
        let of = |text: &str, n: usize| read(text).elements[n].dashes.clone();
        assert_eq!((of(text, 2), of(text, 3)), (vec![4.0, 4.0], vec![]));
        let new = dash(text, &[(2, None), (3, Some([14.0, 11.5]))]).unwrap();
        assert_eq!((of(&new, 2), of(&new, 3)), (vec![], vec![14.0, 11.5]));
        assert!(new.contains(r#"stroke-dasharray="14 11.5""#), "{new}");
        assert_eq!(
            dash(&new, &[(3, None)]).unwrap(),
            dash(text, &[(2, None)]).unwrap()
        );
    }

    #[test]
    fn a_new_name_is_followed_by_everything_that_points_at_it() {
        let scene = read(HARD);
        let plain = scene
            .elements
            .iter()
            .position(|e| e.name == "plain")
            .unwrap();
        let new = rename(HARD, plain, "  big  box ").unwrap();
        assert!(new.contains("id=\"big-box\"") && new.contains("xlink:href=\"#big-box\""));
        assert_eq!(new.replace("big-box", "plain"), HARD);
        assert!(rename(HARD, plain, "oval").unwrap_err().contains("already"));
        assert!(rename(HARD, plain, "a\"b").is_err() && rename(HARD, plain, " ").is_err());
        // Inkscape shows its label, and the id stays.
        let text = drawing("inkscape");
        let layer = read(&text)
            .elements
            .iter()
            .position(|e| e.name == "Layer 1")
            .unwrap();
        assert_eq!(
            rename(&text, layer, "all").unwrap(),
            text.replace("\"Layer 1\"", "\"all\"")
        );
    }

    #[test]
    fn a_new_shape_gets_a_line_of_its_own() {
        let add = |text: &str, into| super::add(text, into, "<rect/>").unwrap();
        let of = |inside: &str| format!("<svg xmlns=\"http://www.w3.org/2000/svg\"{inside}");
        assert_eq!(add(&of("/>"), 0), (of(">\n<rect/>\n</svg>"), vec![1]));
        assert_eq!(
            add(&of(">\n</svg>\n"), 0),
            (of(">\n<rect/>\n</svg>\n"), vec![1])
        );
        assert_eq!(add(&of("><g/></svg>"), 0).0, of("><g/><rect/></svg>"));
        assert_eq!(
            add(&of(">\n  <g/>\n</svg>"), 0).0,
            of(">\n  <g/>\n  <rect/>\n</svg>")
        );
        assert_eq!(
            add(&of(">\n  <g id=\"a\"/>\n</svg>"), 1).0,
            of(">\n  <g id=\"a\">\n    <rect/>\n  </g>\n</svg>")
        );
        assert_eq!(
            add(&of(">\n  <g>\n  </g>\n</svg>"), 1).0,
            of(">\n  <g>\n    <rect/>\n  </g>\n</svg>")
        );
    }

    #[test]
    fn corners_opacity_and_line_joins_are_said_shortly() {
        let text = r##"<svg xmlns="http://www.w3.org/2000/svg"><style>.a { rx: 3; ry: 9 }</style><g stroke-miterlimit="8"><rect id="r" width="40" height="20"/></g><rect class="a" width="40" height="40"/><path d="M0 0h9v9"/></svg>"##;
        // <svg>, the group, the rectangle in it, the one with a style, the path.
        let both = |by| round(text, &[(2, Vec2::new(by, by)), (3, Vec2::new(by, by))]).unwrap();
        let new = both(6.0);
        assert!(
            new.contains(r#"<rect id="r" width="40" height="20" rx="6"/>"#),
            "{new}"
        );
        let e = &Scene::read(&new, None).unwrap().elements;
        assert_eq!(
            [e[2].round, e[3].round],
            [Some([Vec2::new(6.0, 6.0); 4]); 2]
        );
        // No more than fits, and nothing at all for a pointed one.
        assert!(both(99.0).contains(r#"height="20" rx="20" ry="10"/>"#));
        let back = round(&new, &[(2, Vec2::ZERO)]).unwrap();
        assert!(
            back.contains(r#"<rect id="r" width="40" height="20"/>"#),
            "{back}"
        );
        assert!(round(text, &[(4, Vec2::ZERO)]).is_err());

        let new = fade(text, &[1, 4], 0.35).unwrap();
        assert!(
            new.contains(r#"<g stroke-miterlimit="8" opacity="0.35">"#),
            "{new}"
        );
        assert_eq!(fade(&new, &[1, 4], 1.0).unwrap(), text);

        // An empty style, two radii that differ, and a size that is none.
        let odd = |rest: &str| {
            format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\"><style>.a {{ rx: 3; ry: 9 }}</style><rect {rest}/></svg>"
            )
        };
        let six = [(1, Vec2::new(6.0, 6.0))];
        let new = round(
            &odd("class=\"a\" style=\"\" width=\"40\" height=\"40\""),
            &six,
        )
        .unwrap();
        assert!(new.contains("style=\"rx:6;ry:6\""), "{new}");
        let flat = [(1, Vec2::new(0.0, 5.0))];
        let new = round(&odd("width=\"40\" height=\"40\""), &flat).unwrap();
        assert!(new.contains("rx=\"0\" ry=\"5\""), "{new}");
        assert!(round(&odd("width=\"-10\" height=\"20\""), &six).is_err());

        // Pointed means pointed, unless somebody said how far.
        let new = join(text, &[2, 4], "miter").unwrap();
        assert!(
            new.contains(r#"height="20" stroke-linejoin="miter"/>"#),
            "{new}"
        );
        let path = r#"d="M0 0h9v9" stroke-linejoin="miter" stroke-miterlimit="4"/>"#;
        assert!(new.contains(path), "{new}");
    }

    #[test]
    fn says_what_it_cannot_change() {
        let of = |inside: &str| format!("<svg xmlns=\"http://www.w3.org/2000/svg\">{inside}</svg>");
        let by = [(1, Affine::translate((1.0, 1.0)))];
        for bad in [
            "<path style=\"transform:rotate(3deg)\" d=\"M0 0h1v1z\"/>",
            "<path transform=\"spin(3)\" d=\"M0 0h1v1z\"/>",
        ] {
            assert!(
                place(&of(bad), &by)
                    .unwrap_err()
                    .contains("does not understand")
            );
        }
        assert!(
            place(
                &of("<g transform=\"scale(0 1)\"><path/></g>"),
                &[(2, by[0].1)]
            )
            .is_err()
        );
        assert!(
            set(
                &of("<path style=\"fill:url(&quot;#a&quot;)\"/>"),
                &[1],
                "fill",
                "red"
            )
            .is_err()
        );
        let entities = "<!DOCTYPE svg [<!ENTITY two \"<path/><path/>\">]><svg xmlns=\"http://www.w3.org/2000/svg\">&two;</svg>";
        assert!(Scene::read(entities, None).is_err());
        assert!(add(entities, 0, "<rect/>").is_err());
        // Text cannot be shown, and is still there to be moved in the order or deleted.
        let scene = read(&of("<text>hi</text><image/>"));
        assert!(scene.elements[1].why.as_ref().unwrap().contains("<text>"));
        assert_eq!(scene.elements.len(), 3);
    }

    #[test]
    fn a_character_has_its_dark_lines_behind_the_parts() {
        let text = drawing("original");
        let data = "[character]\nink = \"#102030\"\n[parts.arm]\nline = 9\n";
        let lines = Lines::of(data);
        assert_eq!(
            (&lines.ink[..], &lines.widths[..]),
            ("#102030", &[("arm".to_string(), 9.0)][..])
        );
        let scene = Scene::read(&text, Some(&lines)).unwrap();
        let with: Vec<&str> = scene
            .elements
            .iter()
            .filter(|e| e.line.is_some())
            .map(|e| &e.name[..])
            .collect();
        assert!(with.contains(&"arm"), "{with:?}");
        assert!(read(&text).elements.iter().all(|e| e.line.is_none()));
    }

    #[test]
    fn a_group_taken_apart_leaves_its_shapes_where_they_were() {
        let text = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 9 9\">\n  <g id=\"a\" transform=\"translate(3 4)\">\n    <path id=\"b\" d=\"M0 0H1V1Z\"/>\n  </g>\n  <path id=\"c\" d=\"M0 0H1V1Z\"/>\n</svg>\n";
        let (new, which) = ungroup(text, 1).unwrap();
        assert_eq!(which, [1]);
        assert!(
            new.contains("translate(3 4)") && !new.contains("<g"),
            "{new}"
        );
        assert!(new.find("\"b\"") < new.find("\"c\""));
        // What the group gives to all in it would be lost.
        let red = text.replace("id=\"a\"", "id=\"a\" fill=\"#FF0000\"");
        assert!(ungroup(&red, 1).is_err() && ungroup(text, 2).is_err());
        // Two of different groups go into one, in front where the last of them was.
        let (new, which) = group(text, &[2, 3], "d").unwrap();
        assert!(
            new.find("\"d\"") < new.find("\"b\"") && new.find("\"b\"") < new.find("\"c\""),
            "{new}"
        );
        assert_eq!(which, [2]);
    }

    fn sheet(inside: &str) -> String {
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\">\n{inside}\n</svg>\n")
    }

    fn circles(all: [f64; 4]) -> [Vec2; 4] {
        all.map(|n| Vec2::new(n, n))
    }

    #[test]
    fn what_has_no_height_gets_no_corners() {
        // Nothing is seen of these, and as a path they would have a line.
        for size in [
            "width=\"9\" height=\"0\"",
            "width=\"0\" height=\"9\"",
            "width=\"9\"",
        ] {
            let text = sheet(&format!("<rect {size} stroke=\"#FF0000\"/>"));
            let new = corners(&text, &[(1, circles([1.0, 2.0, 3.0, 0.0]))]);
            assert!(new.is_err(), "{new:?}");
        }
    }

    #[test]
    fn the_same_corners_again_change_no_byte() {
        // The same card from two programs, each with its own way to write a round corner.
        for d in [
            "M110,80H10V20h88c6.63,0,12,5.37,12,12v48Z",
            "M10 32C10 25.3726 15.3726 20 22 20H98C104.627 20 110 25.3726 110 32V80H10V32Z",
        ] {
            let text = sheet(&format!("<path d=\"{d}\"/>"));
            let own = read(&text).elements[1].round.unwrap();
            assert_eq!(corners(&text, &[(1, own)]).unwrap(), text);
        }
    }

    #[test]
    fn corners_of_many_are_written_like_one_after_the_other() {
        let text = sheet(
            "<style>rect{fill:#FF0000;stroke-width:3}path{opacity:.5}</style>\n<rect width=\"90\" height=\"40\"/>\n<rect y=\"50\" width=\"90\" height=\"40\" stroke=\"#000\"/>\n<rect y=\"99\" width=\"90\" height=\"40\"/>",
        );
        let rects = 1..4;
        let new = [[1.0, 2.0, 3.0, 4.0], [5.0; 4], [9.0, 0.0, 0.0, 9.0]].map(circles);
        let all: Vec<_> = rects.zip(new).collect();
        let one = |text: String, one: &(usize, [Vec2; 4])| corners(&text, &[*one]).unwrap();
        assert_eq!(corners(&text, &all).unwrap(), all.iter().fold(text, one));
    }

    #[test]
    fn corners_of_a_thousand_are_no_wait() {
        let rect = |i| format!("<rect x=\"{i}\" width=\"9\" height=\"9\"/>\n");
        let text = sheet(&(0..1000).map(rect).collect::<String>());
        let all: Vec<_> = (1..=1000)
            .map(|i| (i, circles([1.0, 2.0, 0.0, 0.0])))
            .collect();
        let time = |which: &[_]| {
            let at = std::time::Instant::now();
            corners(&text, which).unwrap();
            at.elapsed()
        };
        let one = (0..5).map(|_| time(&all[..1])).max().unwrap();
        let many = time(&all);
        assert!(many < one * 100, "{many:?}, and one takes {one:?}");
    }

    /// Round in one direction only is not round, so it holds no room that a neighbour could have.
    #[test]
    fn a_corner_without_a_width_has_no_height() {
        let text = "<svg xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"40\" height=\"40\" rx=\"0\" ry=\"9\"/></svg>";
        let scene = Scene::read(text, None).unwrap();
        assert_eq!(scene.elements[1].round, Some([Vec2::ZERO; 4]));
    }
}
