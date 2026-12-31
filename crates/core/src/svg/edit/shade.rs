//! Gradients, as a hand changes them.

use std::collections::HashMap;

use kurbo::{Affine, Point, Rect, Shape};
use roxmltree::Node;

use super::words::is_words;
use super::{Pen, fresh, number, only, rounded, write};
use crate::problem::Log;
use crate::svg::{Paint, Reader, SHAPES, Stop, bounds, href};

#[derive(Debug, Clone, PartialEq)]
pub struct Gradient {
    pub round: bool,
    /// In the drawing: where a straight one begins and ends, with its bands of colour square to the line between them. Of
    /// a round one, its middle and a place on its edge.
    pub ends: [Point; 2],
    pub stops: Vec<Stop>,
}

impl Gradient {
    fn of(paint: Paint) -> Option<Gradient> {
        let at = |p: [f64; 2]| Point::new(p[0], p[1]);
        Some(match paint {
            Paint::Solid(_) => return None,
            Paint::Linear { from, to, stops } => Gradient {
                round: false,
                ends: [at(from), at(to)],
                stops,
            },
            Paint::Radial {
                center,
                radius,
                round,
                stops,
            } => {
                let back = round.inverse();
                let edge = Point::new(center[0] + radius, center[1]);
                Gradient {
                    round: true,
                    ends: [back * at(center), back * edge],
                    stops,
                }
            }
        })
    }

    /// The colour at a place from 0 to 1.
    pub fn at(&self, place: f64) -> [f64; 4] {
        let after = self.stops.iter().position(|s| s.0 > place);
        match after {
            Some(0) => self.stops[0].1,
            None => self.stops[self.stops.len() - 1].1,
            Some(n) => {
                let ((a, from), (b, to)) = (self.stops[n - 1], self.stops[n]);
                let t = (place - a) / (b - a);
                std::array::from_fn(|i| from[i] + (to[i] - from[i]) * t)
            }
        }
    }
}

/// What a gradient shall be. What is None stays as it is, or is the usual for a new one.
#[derive(Default)]
pub struct Shade<'s> {
    pub round: bool,
    pub stops: Option<&'s [Stop]>,
    pub ends: Option<[Point; 2]>,
}

fn hex(c: [f64; 4]) -> String {
    let [r, g, b] = [c[0], c[1], c[2]].map(|x| (x * 255.0).round() as u8);
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// `ruled` where a `<style>` sheet speaks about stops, which counts for more than their attributes.
fn source((at, color): &Stop, ruled: bool) -> String {
    let (at, color, seen) = (rounded(*at, 1e3), hex(*color), rounded(color[3], 1e3));
    if ruled {
        return format!("<stop offset=\"{at}\" style=\"stop-color:{color};stop-opacity:{seen}\"/>");
    }
    let seen = match seen == "1" {
        true => String::new(),
        false => format!(" stop-opacity=\"{seen}\""),
    };
    format!("<stop offset=\"{at}\" stop-color=\"{color}\"{seen}/>")
}

/// What a sheet can say about a stop, and what it is where nobody says anything.
const OF_STOPS: [(&str, &str); 2] = [("stop-color", "#000000"), ("stop-opacity", "1")];

fn is_stop(n: &Node) -> bool {
    n.tag_name().name() == "stop"
}

impl<'a> Pen<'a> {
    pub(super) fn quiet<T>(&self, read: impl FnOnce(&mut Reader<'_, 'a>) -> T) -> T {
        read(&mut Reader {
            drawing: &self.drawing,
            part: "",
            log: &mut Log::default(),
            out: vec![],
        })
    }

    /// The gradient that a shape is filled or drawn with, also when a group around it says so.
    fn gradient(&self, el: Node<'a, 'a>, what: &str) -> Option<Node<'a, 'a>> {
        let mut around = el.ancestors();
        let text = around.find_map(|a| self.drawing.property(a, what))?;
        let id = text.strip_prefix("url(")?.split(')').next()?;
        let id = id.trim().trim_matches(['"', '\'']).strip_prefix('#')?;
        let found = *self.drawing.ids.get(id)?;
        let name = found.tag_name().name();
        ["linearGradient", "radialGradient"]
            .contains(&name)
            .then_some(found)
    }

    fn stops_are_ruled(&self) -> bool {
        let mut rules = self.drawing.sheet.rules.iter();
        let of_stops = |name: &str| OF_STOPS.iter().any(|s| s.0 == name);
        rules.any(|r| r.declarations.iter().any(|d| of_stops(d.name)))
    }

    /// What the stops of a gradient are said to be, wherever that stands.
    fn said_of_stops(&self, gradient: Node<'a, 'a>) -> Vec<[Option<String>; 2]> {
        let own = gradient.children().filter(is_stop);
        own.map(|el| OF_STOPS.map(|(name, _)| self.drawing.property(el, name).map(String::from)))
            .collect()
    }

    /// Whether anything besides `what` of these shapes has its colours from this gradient.
    fn is_shared(&self, gradient: Node<'a, 'a>, which: &[Node<'a, 'a>], what: &str) -> bool {
        let id = gradient.attribute("id").unwrap_or("");
        let root = gradient.document().root_element();
        root.descendants().filter(Node::is_element).any(|el| {
            let name = el.tag_name().name();
            href(el).is_some_and(|h| h.strip_prefix('#') == Some(id))
                || (SHAPES.contains(&name) || name == "use")
                    && ["fill", "stroke"].into_iter().any(|w| {
                        !(w == what && el.ancestors().any(|a| which.contains(&a)))
                            && self.gradient(el, w) == Some(gradient)
                    })
        })
    }

    /// Takes a gradient out that this editor has made and nobody needs any more.
    fn drop_gradient(&mut self, gradient: Node<'a, 'a>) {
        let ours = |id: &str| id.starts_with("gradient-");
        if !gradient.attribute("id").is_some_and(ours) {
            return;
        }
        let around = gradient.parent_element().filter(|defs| {
            let alone = defs.children().filter(Node::is_element).count() == 1;
            alone && defs.tag_name().name() == "defs"
        });
        let cut = self.cut(around.unwrap_or(gradient));
        self.changes.push((cut, String::new()));
    }

    /// Puts a new gradient to the others.
    fn add_gradient(&mut self, source: String) {
        let root = self.nodes[0].0;
        let mut kids = root.children().filter(Node::is_element);
        match kids.find(|k| k.tag_name().name() == "defs") {
            Some(defs) => self.insert(defs, None, &[source], &[]),
            None => {
                let first = self.nodes.iter().skip(1).find(|n| n.1 == 0).map(|n| n.0);
                self.insert(root, first, &[format!("<defs>{source}</defs>")], &[]);
            }
        }
    }

    fn write_stops(&mut self, gradient: Node<'a, 'a>, new: &[Stop]) -> Result<(), String> {
        let own: Vec<Node> = gradient.children().filter(is_stop).collect();
        let ruled = self.stops_are_ruled();
        let sources = |stops: &[Stop]| stops.iter().map(|s| source(s, ruled)).collect::<Vec<_>>();
        if own.is_empty() {
            // They were those of another gradient, which stays as it is.
            self.insert(gradient, None, &sources(new), &[]);
            return Ok(());
        }
        let old = self
            .quiet(|r| r.stops(&[gradient]))
            .ok_or("The colours of this gradient cannot be read")?;
        let near = |a: &Stop, b: &Stop| {
            let color = a.1.iter().zip(b.1).all(|(a, b)| (a - b).abs() < 1e-3);
            color && (a.0 - b.0).abs() < 1e-6
        };
        if old.len() == new.len() {
            for ((el, old), new) in own.iter().zip(&old).zip(new) {
                if (old.0 - new.0).abs() > 1e-6 {
                    self.attribute(*el, "offset", Some(&rounded(new.0, 1e3)));
                }
                if !near(&(new.0, old.1), new) {
                    self.property(*el, "stop-color", &hex(new.1))?;
                    self.plain(*el, "stop-opacity", &rounded(new.1[3], 1e3), "1")?;
                }
            }
            return Ok(());
        }
        // One came or went. The others keep what their file says about them.
        let (few, many) = match old.len() < new.len() {
            true => (&old[..], new),
            false => (new, &old[..]),
        };
        let mut left = few.iter().peekable();
        let odd = many.iter().map(|m| left.next_if(|f| near(f, m)).is_none());
        let odd: Vec<bool> = odd.collect();
        if left.peek().is_some() {
            return Err("The colours of this gradient have changed meanwhile".into());
        }
        let mut at = 0;
        for (stop, odd) in many.iter().zip(odd) {
            if old.len() > new.len() {
                if odd {
                    let cut = self.cut(own[at]);
                    self.changes.push((cut, String::new()));
                }
                at += 1;
            } else if odd {
                self.insert(gradient, own.get(at).copied(), &[source(stop, ruled)], &[]);
            } else {
                at += 1;
            }
        }
        Ok(())
    }

    /// Where a new gradient lies that runs over all of the words, in their own coordinates.
    fn over_words(&self, el: Node<'a, 'a>, round: bool) -> String {
        let r = self.quiet(|r| r.shape(el, Affine::IDENTITY)).bounding_box();
        let [x0, x1, y, x] = [r.x0, r.x1, r.center().y, r.center().x].map(number);
        let place = match round {
            true => {
                let radius = number(r.width().max(r.height()) / 2.0);
                format!("cx=\"{x}\" cy=\"{y}\" r=\"{radius}\"")
            }
            false => format!("x1=\"{x0}\" y1=\"{y}\" x2=\"{x1}\" y2=\"{y}\""),
        };
        format!(" gradientUnits=\"userSpaceOnUse\" {place}")
    }

    /// Takes the gradients of words along that lie over all of them, when they cover another box.
    pub(super) fn stretch(&mut self, el: Node<'a, 'a>, from: Rect, to: Rect) -> Result<(), String> {
        if from == to || !(from.area() > 0.0 && to.area() > 0.0) {
            return Ok(());
        }
        let by = Affine::translate(to.origin().to_vec2())
            * Affine::scale_non_uniform(to.width() / from.width(), to.height() / from.height())
            * Affine::translate(-from.origin().to_vec2());
        let place = self.inside(el)?;
        for what in ["fill", "stroke"] {
            let Some(gradient) = self.gradient(el, what) else {
                continue;
            };
            let per_shape = gradient.attribute("gradientUnits") != Some("userSpaceOnUse");
            if per_shape || self.is_shared(gradient, &[el], what) {
                continue;
            }
            if let Some(old) = self.quiet(|r| r.gradient(el, what)) {
                let ends = old.ends.map(|e| place * by * place.inverse() * e);
                self.write_ends(el, what, gradient, ends)?;
            }
        }
        Ok(())
    }

    fn write_ends(
        &mut self,
        el: Node<'a, 'a>,
        what: &str,
        gradient: Node<'a, 'a>,
        [a, b]: [Point; 2],
    ) -> Result<(), String> {
        let gone = "This gradient has no place that could be measured";
        let (chain, per_shape, space) = self.quiet(|r| r.ground(el, what)).ok_or(gone)?;
        // Over all of the words, and not anew in each letter.
        let (per_shape, space) = match per_shape && is_words(el) {
            true => {
                self.attribute(gradient, "gradientUnits", Some("userSpaceOnUse"));
                self.attribute(gradient, "gradientTransform", None);
                (false, self.inside(el)?)
            }
            false => (per_shape, space),
        };
        if space.determinant().abs() < 1e-12 || (b - a).hypot() < 1e-9 {
            return Err(gone.into());
        }
        let back = space.inverse();
        let from = back * a;
        let mut new: Vec<(&str, f64, f64)> = vec![];
        if gradient.tag_name().name() == "linearGradient" {
            // Seen from inside, the bands have to be slanted, so that they are square to the line in the drawing.
            let [m, n, o, p, ..] = space.as_coeffs();
            let way = (b - a) / (b - a).hypot2();
            let way = kurbo::Vec2::new(m * way.x + n * way.y, o * way.x + p * way.y);
            let to = from + way / way.hypot2();
            let whole = if per_shape { 1.0 } else { f64::NAN };
            new.extend([("x1", from.x, 0.0), ("y1", from.y, 0.0)]);
            new.extend([("x2", to.x, whole), ("y2", to.y, 0.0)]);
        } else {
            let half = if per_shape { 0.5 } else { f64::NAN };
            let radius = (back * b - from).hypot();
            new.extend([("cx", from.x, half), ("cy", from.y, half)]);
            new.push(("r", radius, half));
            for (name, x) in [("fx", from.x), ("fy", from.y)] {
                if chain.iter().any(|g| g.has_attribute(name)) {
                    new.push((name, x, f64::NAN));
                }
            }
        }
        // As fine in the drawing, however much its place is made larger.
        let [m, n, o, p, ..] = space.as_coeffs();
        let larger = m.hypot(n).max(o.hypot(p));
        let least: f64 = if per_shape { 1e5 } else { 1e3 };
        let steps = least.max(10f64.powi((larger * 1e2).log10().ceil() as i32));
        for (name, x, usual) in new {
            let text = rounded(x, steps);
            let usual = chain.len() == 1 && text == rounded(usual, steps);
            self.attribute(gradient, name, (!usual).then_some(&text));
        }
        Ok(())
    }
}

impl<'a> Reader<'_, 'a> {
    /// What the ends of a gradient are measured on, with the gradients that it takes something from.
    #[allow(clippy::type_complexity)]
    fn ground(
        &mut self,
        el: Node<'a, 'a>,
        what: &str,
    ) -> Option<(Vec<Node<'a, 'a>>, bool, Affine)> {
        let state = self.state(el)?;
        let path = self.shape(el, state.to);
        let cut = self.cut(el, &path, &state);
        let mut fills = self.fills(&path, &state, cut.as_ref()).into_iter();
        let fill = fills.find(|f| f.0 == what)?.1;
        let shape: Rect = bounds(&fill.areas())?;
        let chain = self.chain(el, fill.paint)?;
        let (per_shape, space) = self.space(&chain, &path, shape, state.to);
        Some((chain, per_shape, space))
    }

    pub(in crate::svg) fn gradient(&mut self, el: Node<'a, 'a>, what: &str) -> Option<Gradient> {
        let state = self.state(el)?;
        let path = self.shape(el, state.to);
        let cut = self.cut(el, &path, &state);
        let mut fills = self.fills(&path, &state, cut.as_ref()).into_iter();
        let fill = fills.find(|f| f.0 == what)?.1;
        let shape = bounds(&fill.areas())?;
        Gradient::of(self.paint(el, fill.paint, &path, shape, state.to)?)
    }
}

/// Gives shapes a gradient as their `fill` or `stroke`, or changes the one they have. If something else has the same one,
/// they get a copy, and the others stay as they are.
pub fn shade(text: &str, which: &[usize], what: &str, new: &Shade) -> Result<String, String> {
    let mut words = vec![];
    if which.len() > 1 {
        only(write(text, |pen| {
            let is = |one: &usize| pen.node(*one).is_ok_and(is_words);
            words = which.iter().copied().filter(is).collect();
            Ok(())
        }))?;
    }
    if !words.is_empty() {
        // Those of words count in units of the drawing, so each has one of its own.
        let others: Vec<usize> = which
            .iter()
            .copied()
            .filter(|i| !words.contains(i))
            .collect();
        let first = match others.is_empty() {
            true => text.to_string(),
            false => shade(text, &others, what, new)?,
        };
        return words
            .iter()
            .try_fold(first, |text, one| shade(&text, &[*one], what, new));
    }
    let kind = ["linearGradient", "radialGradient"][usize::from(new.round)];
    let mut made = false;
    let mut copied = vec![];
    let text = only(write(text, |pen| {
        let all: Vec<Node> = which
            .iter()
            .map(|one| pen.node(*one))
            .collect::<Result<_, _>>()?;
        let first = *all.first().ok_or("Nothing is chosen")?;
        let old = pen.gradient(first, what);
        let old = old.filter(|old| all.iter().all(|el| pen.gradient(*el, what) == Some(*old)));
        let shared = old.is_some_and(|old| pen.is_shared(old, &all, what));
        let same = old.is_some_and(|old| old.tag_name().name() == kind);
        if same && !shared {
            return Ok(());
        }
        let (first_id, mut taken) = ("gradient-1".to_string(), pen.ids());
        let mut id = match taken.contains(&first_id) {
            true => fresh(&first_id, &mut taken),
            false => first_id,
        };
        if let Some(old) = old.filter(|_| same) {
            let was = old.attribute("id").unwrap_or("").to_string();
            let mut names: HashMap<String, String> = [(was, id.clone())].into();
            // What is inside may have names too, and none may be there twice.
            for inside in old.descendants().skip(1) {
                if let Some(name) = inside.attribute("id") {
                    names.insert(name.into(), fresh(name, &mut taken));
                }
            }
            let copy = pen.source(old, &names);
            copied = pen.said_of_stops(old);
            let up = old.parent_element().ok_or("This gradient is nowhere")?;
            let next = old.next_siblings().skip(1).find(Node::is_element);
            pen.insert(up, next, &[copy], &[]);
        } else {
            let had = || pen.quiet(|r| r.gradient(first, what)).map(|g| g.stops);
            let stops = new.stops.map(<[Stop]>::to_vec).or_else(had);
            let stops = stops.ok_or("A gradient needs colours")?;
            let ruled = pen.stops_are_ruled();
            let inside: String = stops.iter().map(|s| source(s, ruled)).collect();
            made = true;
            let alone = old.filter(|_| !shared);
            if let Some(was) = alone.and_then(|old| old.attribute("id")) {
                id = was.into();
            }
            // Through the middle, where its handles are found.
            let ends = match (is_words(first), new.round) {
                (true, round) => pen.over_words(first, round),
                (_, true) => String::new(),
                _ => " y1=\"0.5\" y2=\"0.5\"".into(),
            };
            let source = format!("<{kind} id=\"{id}\"{ends}>{inside}</{kind}>");
            match alone {
                // The other kind, in the same place and with the same name.
                Some(old) => pen.changes.push((old.range(), source)),
                None => pen.add_gradient(source),
            }
            if alone.is_some() {
                return Ok(());
            }
        }
        let link = format!("url(#{id})");
        all.iter().try_for_each(|el| pen.property(*el, what, &link))
    }))?;
    // A rule that named the gradient or a stop does not count for the copy, whose names are new. Without a copy there is
    // nothing to read again.
    let again = if copied.is_empty() { 0 } else { OF_STOPS.len() };
    let text = (0..again).try_fold(text, |text, n| {
        only(write(&text, |pen| {
            let el = pen.node(which[0])?;
            let Some(gradient) = pen.gradient(el, what) else {
                return Ok(());
            };
            let now = pen.said_of_stops(gradient);
            let own: Vec<Node> = gradient.children().filter(is_stop).collect();
            for ((el, was), now) in own.into_iter().zip(&copied).zip(now) {
                let (name, usual) = OF_STOPS[n];
                let [was, now] = [&was[n], &now[n]].map(|s| s.as_deref().unwrap_or(usual));
                if was != now {
                    pen.style(el, name, Some(was))?;
                }
            }
            Ok(())
        }))
    })?;
    let stops = new.stops.filter(|_| !made);
    if stops.is_none() && new.ends.is_none() {
        return Ok(text);
    }
    only(write(&text, |pen| {
        let el = pen.node(which[0])?;
        let gradient = pen.gradient(el, what).ok_or("This gradient is gone")?;
        if let Some(stops) = stops {
            pen.write_stops(gradient, stops)?;
        }
        match new.ends {
            Some(ends) => pen.write_ends(el, what, gradient, ends),
            None => Ok(()),
        }
    }))
}

/// Gives shapes one colour again.
pub fn flat(text: &str, which: &[usize], what: &str, color: &str) -> Result<String, String> {
    only(write(text, |pen| {
        let mut gone: Vec<Node> = vec![];
        for one in which {
            let el = pen.node(*one)?;
            gone.extend(pen.gradient(el, what).filter(|g| !gone.contains(g)));
        }
        let all: Vec<Node> = which
            .iter()
            .map(|one| pen.node(*one))
            .collect::<Result<_, _>>()?;
        for gradient in gone {
            if !pen.is_shared(gradient, &all, what) {
                pen.drop_gradient(gradient);
            }
        }
        all.iter().try_for_each(|el| pen.property(*el, what, color))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::svg::scene::Scene;

    fn read(text: &str, one: usize, stroke: bool) -> Gradient {
        let e = Scene::read(text, None).unwrap().elements.remove(one);
        let ink = if stroke { e.stroke } else { e.fill };
        ink.gradient
            .unwrap_or_else(|| panic!("no gradient in {text}"))
    }

    fn near(a: [Point; 2], b: [Point; 2]) {
        let off = (a[0] - b[0]).hypot().max((a[1] - b[1]).hypot());
        assert!(off < 0.02, "{a:?} is not {b:?}");
    }

    const RED: Stop = (0.0, [1.0, 0.0, 0.0, 1.0]);
    const BLUE: Stop = (1.0, [0.0, 0.0, 1.0, 0.5]);

    #[test]
    fn a_colour_becomes_a_gradient_and_one_colour_again() {
        let text = "<svg xmlns=\"http://www.w3.org/2000/svg\">\n  <!-- mine -->\n  <rect width=\"40\" height=\"20\" fill=\"#FF0000\"/>\n</svg>\n";
        let stops = [RED, BLUE];
        let new = Shade {
            stops: Some(&stops),
            ..Shade::default()
        };
        let one = shade(text, &[1], "fill", &new).unwrap();
        let made = "<defs><linearGradient id=\"gradient-1\" y1=\"0.5\" y2=\"0.5\"><stop offset=\"0\" stop-color=\"#FF0000\"/><stop offset=\"1\" stop-color=\"#0000FF\" stop-opacity=\"0.5\"/></linearGradient></defs>\n  <rect width=\"40\" height=\"20\" fill=\"url(#gradient-1)\"/>";
        assert!(one.contains(made), "{one}");
        near(
            read(&one, 1, false).ends,
            [(0.0, 10.0).into(), (40.0, 10.0).into()],
        );
        // The other kind keeps its colours.
        let round = Shade {
            round: true,
            ..Shade::default()
        };
        let two = shade(&one, &[1], "fill", &round).unwrap();
        let shown = read(&two, 1, false);
        assert!(shown.round && shown.stops == stops, "{two}");
        near(shown.ends, [(20.0, 10.0).into(), (40.0, 10.0).into()]);
        assert_eq!(flat(&two, &[1], "fill", "#FF0000").unwrap(), text);
    }

    #[test]
    fn its_ends_go_where_the_hand_puts_them() {
        // Stretched, turned, in the box of the shape or in the drawing, with a transform of its own, or with parts of another.
        let shapes = [
            "<rect id=\"a\" x=\"10\" y=\"10\" width=\"184\" height=\"62\" fill=\"url(#box)\"/>",
            "<g transform=\"rotate(30) scale(2 0.5)\"><rect id=\"a\" width=\"40\" height=\"80\" fill=\"url(#box)\"/></g>",
            "<rect id=\"a\" x=\"10\" width=\"184\" height=\"62\" fill=\"url(#ground)\"/>",
            "<g transform=\"translate(9 9) rotate(-70)\"><rect id=\"a\" width=\"40\" height=\"80\" fill=\"url(#figma)\"/></g>",
            "<rect id=\"a\" width=\"40\" height=\"80\" fill=\"none\" stroke=\"url(#inkscape)\" stroke-width=\"8\"/>",
        ];
        for kind in ["linear", "radial"] {
            for shape in shapes {
                let text = format!(
                    "<svg xmlns=\"http://www.w3.org/2000/svg\"><defs><{kind}Gradient id=\"box\"><stop stop-color=\"red\"/><stop offset=\"1\"/></{kind}Gradient><{kind}Gradient id=\"ground\" gradientUnits=\"userSpaceOnUse\" x2=\"90\" cx=\"50\" cy=\"5\" r=\"30\" href=\"#box\"/><{kind}Gradient id=\"figma\" gradientUnits=\"userSpaceOnUse\" x2=\"1\" cx=\"0\" cy=\"0\" r=\"1\" gradientTransform=\"matrix(3 20 -9 4 5 5)\" href=\"#box\"/><{kind}Gradient id=\"inkscape\" fx=\"0.5\" href=\"#box\"/></defs>{shape}</svg>"
                );
                let one = if shape.starts_with("<g") { 2 } else { 1 };
                let (stroke, what) = match shape.contains("inkscape") {
                    true => (true, "stroke"),
                    false => (false, "fill"),
                };
                let was = read(&text, one, stroke);
                let round = kind == "radial";
                let [a, b] = was.ends;
                // The edge of a stretched one stays on its axis, so only its length is asked for there.
                let far = if round {
                    a + (b - a) * 1.5
                } else {
                    b + kurbo::Vec2::new(-7.0, 21.0)
                };
                let by = kurbo::Vec2::new(4.0, -3.0);
                let ends = [a + by, far + by];
                let new = Shade {
                    round,
                    stops: None,
                    ends: Some(ends),
                };
                let text = shade(&text, &[one], what, &new).unwrap();
                let now = read(&text, one, stroke);
                near(now.ends, ends);
                assert_eq!(now.stops, was.stops);
            }
        }
    }

    #[test]
    fn an_end_stays_where_it_was_put_in_a_place_made_much_larger() {
        let text = "<svg xmlns=\"http://www.w3.org/2000/svg\"><linearGradient id=\"a\" gradientUnits=\"userSpaceOnUse\" gradientTransform=\"scale(10000)\" x1=\"0.01\" x2=\"0.03\"><stop stop-color=\"#FF0000\"/><stop offset=\"1\" stop-color=\"#0000FF\"/></linearGradient><rect width=\"400\" height=\"90\" fill=\"url(#a)\"/></svg>";
        let ends = [(101.0, 0.0).into(), (300.0, 0.0).into()];
        let new = Shade {
            ends: Some(ends),
            ..Shade::default()
        };
        let one = shade(text, &[1], "fill", &new).unwrap();
        near(read(&one, 1, false).ends, ends);
    }

    #[test]
    fn a_shared_one_changes_only_where_it_was_asked() {
        let text = "<svg xmlns=\"http://www.w3.org/2000/svg\"><linearGradient id=\"sky\" class=\"kept\"><stop id=\"s\" stop-color=\"#FF0000\"/><stop offset=\"1\" stop-color=\"#0000FF\"/></linearGradient><g fill=\"url(#sky)\"><rect width=\"9\" height=\"9\"/><circle r=\"5\"/></g></svg>";
        let stops = [
            RED,
            (0.4, [0.0, 1.0, 0.0, 1.0]),
            (1.0, [0.0, 0.0, 1.0, 1.0]),
        ];
        let new = Shade {
            stops: Some(&stops),
            ..Shade::default()
        };
        // <svg>, the group, the rectangle, the circle.
        let one = shade(text, &[2], "fill", &new).unwrap();
        assert_eq!(read(&one, 2, false).stops.len(), 3);
        assert_eq!(read(&one, 3, false), read(text, 3, false));
        assert!(one.contains("id=\"gradient-1\" class=\"kept\""), "{one}");
        assert!(one.contains("<stop id=\"s-2\""), "{one}");
        assert_eq!(one.matches("id=\"s\"").count(), 1, "{one}");
        // Both together have it for themselves.
        let both = shade(text, &[2, 3], "fill", &new).unwrap();
        let line = "<stop id=\"s\" stop-color=\"#FF0000\"/><stop offset=\"0.4\" stop-color=\"#00FF00\"/><stop offset=\"1\"";
        assert!(
            both.contains(line) && !both.contains("gradient-1"),
            "{both}"
        );
        // And without it again.
        let two = [stops[0], stops[2]];
        let new = Shade {
            stops: Some(&two),
            ..Shade::default()
        };
        assert_eq!(shade(&both, &[2, 3], "fill", &new).unwrap(), text);
        // Somebody else's gradient stays in the file when nobody has it any more.
        assert!(
            flat(text, &[2, 3], "fill", "#123456")
                .unwrap()
                .contains("sky")
        );
    }

    #[test]
    fn the_colours_that_were_chosen_count_more_than_a_rule_for_all() {
        for css in ["stop{stop-color:lime}", "stop{stop-opacity:.2}"] {
            let text = format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\">\n<style>{css}</style>\n<rect width=\"40\" height=\"20\" fill=\"#FF0000\"/>\n</svg>\n"
            );
            let mut stops = vec![RED, BLUE];
            let write = |text: &str, stops: &[Stop]| {
                let new = Shade {
                    stops: Some(stops),
                    ..Shade::default()
                };
                shade(text, &[1], "fill", &new).unwrap()
            };
            let one = |text: &str| {
                let all = Scene::read(text, None).unwrap().elements;
                let rect = all.iter().position(|e| e.kind == "rect").unwrap();
                read(text, rect, false).stops
            };
            let new = write(&text, &stops);
            assert_eq!(one(&new), stops, "{new}");
            // Also one that comes between them later.
            stops.insert(1, (0.5, [1.0, 1.0, 0.0, 1.0]));
            let at = Scene::read(&new, None).unwrap().elements;
            let at = at.iter().position(|e| e.kind == "rect").unwrap();
            let more = Shade {
                stops: Some(&stops),
                ..Shade::default()
            };
            let new = shade(&new, &[at], "fill", &more).unwrap();
            assert_eq!(one(&new), stops, "{new}");
        }
    }

    /// The copy for one of two shapes has new names, and a rule goes by the old ones.
    #[test]
    fn a_copy_looks_the_same_though_a_rule_named_its_colours() {
        let text = "<svg xmlns=\"http://www.w3.org/2000/svg\">\n<style>#red{stop-color:red;stop-opacity:.5}</style>\n<defs><linearGradient id=\"g\"><stop id=\"red\"/><stop offset=\"1\" stop-color=\"#0000FF\"/></linearGradient></defs>\n<rect id=\"a\" width=\"100\" height=\"50\" fill=\"url(#g)\"/>\n<rect id=\"b\" y=\"90\" width=\"100\" height=\"50\" fill=\"url(#g)\"/>\n</svg>\n";
        let of = |text: &str, name: &str| {
            let all = Scene::read(text, None).unwrap().elements;
            let one = all.iter().position(|e| e.id.as_deref() == Some(name));
            (one.unwrap(), read(text, one.unwrap(), false))
        };
        let (one, before) = of(text, "a");
        assert_eq!(before.stops[0].1, [1.0, 0.0, 0.0, 0.5]);
        let new = Shade {
            ends: Some([Point::new(10.0, 0.0), Point::new(90.0, 0.0)]),
            ..Shade::default()
        };
        let new = shade(text, &[one], "fill", &new).unwrap();
        assert_eq!(of(&new, "a").1.stops, before.stops, "{new}");
        assert_eq!(of(&new, "b").1.stops, before.stops, "{new}");
    }

    #[test]
    fn a_colour_written_with_entities_stays_in_a_copy() {
        for style in [
            "stop-color:&#35;FF0000",
            "stop-color:&#114;ed;stop-opacity:.5",
        ] {
            for css in [
                "",
                "<style>#red{stop-color:red}</style>",
                "<style>#red{stop-opacity:1}</style>",
            ] {
                let text = format!(
                    "<svg xmlns=\"http://www.w3.org/2000/svg\">{css}<defs><linearGradient id=\"g\"><stop id=\"red\" style=\"{style}\"/><stop offset=\"1\" stop-color=\"#0000FF\"/></linearGradient></defs><rect id=\"a\" width=\"100\" height=\"50\" fill=\"url(#g)\"/><rect id=\"b\" y=\"90\" width=\"100\" height=\"50\" fill=\"url(#g)\"/></svg>"
                );
                let of = |text: &str| {
                    let all = Scene::read(text, None).unwrap().elements;
                    let one = all
                        .iter()
                        .position(|e| e.id.as_deref() == Some("a"))
                        .unwrap();
                    (one, read(text, one, false))
                };
                let (one, before) = of(&text);
                let new = Shade {
                    ends: Some([Point::new(10.0, 0.0), Point::new(90.0, 0.0)]),
                    ..Shade::default()
                };
                let new = shade(&text, &[one], "fill", &new)
                    .unwrap_or_else(|e| panic!("{css} {style}: {e}"));
                assert_eq!(of(&new).1.stops, before.stops, "{new}");
            }
        }
    }
}
