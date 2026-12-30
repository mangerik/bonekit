//! Several shapes become one: joined, cut out of each other, or what they share. The curves stay curves. Another library
//! does the same with polygons, and where the two do not agree the polygons count.

use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use bonekit_core::points::Curve;
use bonekit_core::{Scene, edit};
use eframe::egui::{Rect, Ui, pos2, vec2};
use i_overlay::core::{fill_rule::FillRule as Rule, overlay_rule::OverlayRule};
use i_overlay::float::single::SingleFloatOverlay;
use kurbo::{Affine, BezPath, PathEl, Point, Shape as _};
use linesweeper::{BinaryOp, FillRule, binary_op_with_eps};

use super::{Draw, name_of};
use crate::document::Document;
use crate::look;
use crate::paint::Painter;

/// All of it is worked out in a square with sides this long, whatever the size of the drawing.
const SIDE: f64 = 100.0;
/// So much of the square may differ from what the polygons say, which have a little error themselves.
const OFF: f64 = 0.5;
/// How far the curves may go from where they were. The finest is nearly always right, also where edges touch, and what
/// it cannot do one of the others often can.
const FINE: [f64; 3] = [1e-6, 1e-5, 1e-4];
/// How far the polygons may go from the curves.
const FLAT: f64 = 2e-3;
/// A piece of an edge that is shorter than this part of the shape is none.
const SMALL: f64 = 1e-4;
/// Nobody waits longer than this for the curves of two shapes. Polygons stand in for them then.
const LONGEST: Duration = Duration::from_secs(1);
/// And no step begins after this. Whoever has so many shapes joins some of them first.
pub(super) const LONGEST_OF_ALL: Duration = Duration::from_millis(1500);
/// How far the edge may go from the polygons in the end, with the digits that are left out.
const EDGE: f64 = 0.01;
const TOO_MANY: &str = "These are too many shapes to join at once. Take fewer of them";

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum How {
    Join,
    Subtract,
    Intersect,
}

const HOWS: [(&str, &str, How); 3] = [
    ("squares-unite", "Join", How::Join),
    ("squares-subtract", "Subtract", How::Subtract),
    ("squares-intersect", "Intersect", How::Intersect),
];

type Rings = Vec<Vec<[f64; 2]>>;

fn rings(path: &BezPath) -> Rings {
    let mut out: Rings = vec![];
    kurbo::flatten(path.iter(), FLAT, |el| match el {
        PathEl::MoveTo(p) => out.push(vec![[p.x, p.y]]),
        PathEl::LineTo(p) => out.last_mut().expect("begins with one").push([p.x, p.y]),
        _ => {}
    });
    out.retain(|r| r.len() > 2);
    out
}

fn size_of(areas: &[Rings]) -> f64 {
    let ring = |r: &Vec<[f64; 2]>| {
        let on = r.iter().cycle().skip(1);
        r.iter()
            .zip(on)
            .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
            .sum::<f64>()
            / 2.0
    };
    areas.iter().flatten().map(ring).sum::<f64>().abs()
}

/// What is filled is closed, whether the file says so or not.
fn closed(path: &BezPath) -> BezPath {
    let mut out = BezPath::new();
    let mut open = false;
    for el in path.elements() {
        if open && matches!(el, PathEl::MoveTo(_)) {
            out.close_path();
        }
        out.push(*el);
        open = *el != PathEl::ClosePath;
    }
    if open {
        out.close_path();
    }
    out
}

/// One step with the curves kept. `None` if the library fails, in whatever way, or if it is too late for it.
fn curved(
    a: &BezPath,
    b: &BezPath,
    rule: FillRule,
    op: BinaryOp,
    fine: f64,
    until: Instant,
) -> Option<BezPath> {
    let left = until.saturating_duration_since(Instant::now()).min(LONGEST);
    if left.is_zero() {
        return None;
    }
    let (a, b) = (a.clone(), b.clone());
    within(left, move || {
        let all = binary_op_with_eps(&a, &b, rule, op, fine).ok()?;
        let pieces = all.contours().flat_map(|c| c.path.elements().to_vec());
        Some(pieces.collect())
    })
}

/// On a thread of its own a mistake in there ends neither the editor nor the patience of a person.
fn within(
    left: Duration,
    work: impl FnOnce() -> Option<BezPath> + Send + 'static,
) -> Option<BezPath> {
    let (tell, told) = mpsc::channel();
    std::thread::spawn(move || tell.send(work()));
    told.recv_timeout(left).ok()?
}

/// The areas of polygons with curves again.
fn bent(areas: &[Rings]) -> BezPath {
    let mut out = BezPath::new();
    for ring in areas.iter().flatten() {
        let mut path = BezPath::new();
        for (i, [x, y]) in ring.iter().enumerate() {
            match i {
                0 => path.move_to((*x, *y)),
                _ => path.line_to((*x, *y)),
            }
        }
        path.close_path();
        let how = kurbo::simplify::SimplifyOptions::default().angle_thresh(0.35);
        out.extend(kurbo::simplify::simplify_bezpath(path.iter(), 0.02, &how));
    }
    out
}

fn sharp(areas: &[Rings]) -> BezPath {
    let points = |r: &Vec<[f64; 2]>| r.iter().map(|p| Point::new(p[0], p[1])).collect();
    let all = areas.iter().flatten();
    all.flat_map(|r| Curve::polygon(points(r), true).path())
        .collect()
}

fn over(op: BinaryOp) -> OverlayRule {
    match op {
        BinaryOp::Difference => OverlayRule::Difference,
        BinaryOp::Intersection => OverlayRule::Intersect,
        _ => OverlayRule::Union,
    }
}

/// One step, checked. `odd` where the first one is filled by the even-odd rule, and there is no second one.
fn step(a: &BezPath, b: &BezPath, odd: bool, op: BinaryOp, until: Instant) -> BezPath {
    let (rule, own) = match odd {
        true => (Rule::EvenOdd, FillRule::EvenOdd),
        false => (Rule::NonZero, FillRule::NonZero),
    };
    let want = rings(a).overlay(&rings(b), over(op), rule);
    let right = |got: &BezPath| {
        size_of(&rings(got).overlay(&want.concat(), OverlayRule::Xor, Rule::NonZero)) <= OFF
    };
    FINE.iter()
        .filter_map(|fine| curved(a, b, own, op, *fine, until))
        .find(right)
        .or_else(|| {
            let want = want.clone();
            within(LONGEST, move || Some(bent(&want))).filter(right)
        })
        .unwrap_or_else(|| sharp(&want))
}

/// Two by two, and what comes out of that two by two again. One after the other the first would grow with each step, and
/// hundreds of them would take longer than anybody waits.
fn in_pairs<T: Clone>(mut all: Vec<T>, mut step: impl FnMut(&T, &T) -> Option<T>) -> Option<T> {
    while all.len() > 1 {
        let pairs = all.chunks(2).map(|two| match two {
            [a, b] => step(a, b),
            _ => Some(two[0].clone()),
        });
        all = pairs.collect::<Option<_>>()?;
    }
    all.pop()
}

/// All of them by `join`, or the others taken away from the first one.
fn combine<T: Clone>(
    mut all: Vec<T>,
    how: How,
    mut step: impl FnMut(&T, &T, BinaryOp) -> Option<T>,
) -> Option<T> {
    match how {
        How::Join => in_pairs(all, |a, b| step(a, b, BinaryOp::Union)),
        How::Intersect => in_pairs(all, |a, b| step(a, b, BinaryOp::Intersection)),
        How::Subtract => {
            let others = all.split_off(1);
            let first = all.pop()?;
            if others.is_empty() {
                return Some(first);
            }
            let others = in_pairs(others, |a, b| step(a, b, BinaryOp::Union))?;
            step(&first, &others, BinaryOp::Difference)
        }
    }
}

/// What comes out as polygons, which take a moment also where the curves take long.
fn plainly(all: &[(BezPath, bool)], how: How) -> Rings {
    let own = all.iter().map(|(path, odd)| {
        let rule = if *odd { Rule::EvenOdd } else { Rule::NonZero };
        let own = rings(&closed(path)).overlay(&Rings::new(), OverlayRule::Subject, rule);
        own.concat()
    });
    let step = |a: &Rings, b: &Rings, op| {
        let done = a.overlay(b, over(op), Rule::NonZero);
        Some(done.concat())
    };
    combine(own.collect(), how, step).unwrap_or_default()
}

/// Whether what goes into the drawing is the area that the polygons say.
fn holds(got: &BezPath, want: &Rings) -> bool {
    let round = |r: &Vec<[f64; 2]>| {
        let on = r.iter().cycle().skip(1);
        let sides = r.iter().zip(on);
        sides
            .map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]))
            .sum::<f64>()
    };
    let edge: f64 = want.iter().map(round).sum();
    let off = rings(got).overlay(want, OverlayRule::Xor, Rule::NonZero);
    size_of(&off) <= OFF + EDGE * edge
}

/// Makes one out of all of them, in the order from back to front. `None` in it if nothing would be left. The second
/// answer is whether it is another area than the one at the back. Not even begun is a step after `until`: then it is
/// `None` as a whole.
#[allow(clippy::type_complexity)]
fn unite(all: &[(BezPath, bool)], how: How, until: Instant) -> Option<Option<(BezPath, bool)>> {
    let none = BezPath::new();
    let in_time = || (Instant::now() < until).then_some(());
    let all = all.iter().map(|(path, odd)| match odd {
        true => {
            in_time()?;
            Some(step(&closed(path), &none, true, BinaryOp::Union, until))
        }
        false => Some(closed(path)),
    });
    let all: Vec<BezPath> = all.collect::<Option<_>>()?;
    let Some(first) = all.first().cloned() else {
        return Some(None);
    };
    let out = combine(all, how, |a, b, op| {
        in_time()?;
        Some(step(a, b, false, op, until))
    })?;
    let other = rings(&first).overlay(&rings(&out), OverlayRule::Xor, Rule::NonZero);
    let some = size_of(&[rings(&out)]) > 1e-3;
    Some(some.then_some((out, size_of(&other) > 1e-3)))
}

/// In the coordinates of the shape, which `own` takes to the drawing. Without the last digits, which are only what the
/// arithmetic left over, and without the points that are the same. Both go by what is seen in the drawing: a shape may be
/// stretched so much that its own numbers are tiny one way.
fn tidy(path: &BezPath, own: Affine) -> Curve {
    let size = path.bounding_box();
    let long = size.width().max(size.height()).max(1e-9);
    let [a, b, c, d, ..] = own.as_coeffs();
    let steps = [a.hypot(b), c.hypot(d)].map(|by| {
        let digits = 5 - (long / by).log10().floor() as i32;
        10_f64.powi(digits)
    });
    let back = own.inverse();
    let near = |p: Point| {
        let p = back * p;
        let [x, y] = steps;
        Point::new((p.x * x).round() / x, (p.y * y).round() / y)
    };
    let mut out = BezPath::new();
    let mut at = Point::ZERO;
    for el in path.elements() {
        let el = *el;
        // Where two edges touch, a piece may be left that nobody can see or take hold of.
        let gone = |all: &[Point]| all.iter().all(|p| p.distance(at) <= SMALL * long);
        let small = match el {
            PathEl::LineTo(p) => gone(&[p]),
            PathEl::QuadTo(a, p) => gone(&[a, p]),
            PathEl::CurveTo(a, b, p) => gone(&[a, b, p]),
            _ => false,
        };
        if !small {
            out.push(match el {
                PathEl::MoveTo(p) => PathEl::MoveTo(near(p)),
                PathEl::LineTo(p) => PathEl::LineTo(near(p)),
                PathEl::QuadTo(a, p) => PathEl::QuadTo(near(a), near(p)),
                PathEl::CurveTo(a, b, p) => PathEl::CurveTo(near(a), near(b), near(p)),
                PathEl::ClosePath => PathEl::ClosePath,
            });
            at = el.end_point().unwrap_or(at);
        }
    }
    Curve::of(&out)
}

impl How {
    pub(super) fn name(self) -> &'static str {
        HOWS.iter().find(|h| h.2 == self).map_or("", |h| h.1)
    }
}

impl Draw {
    /// The part of the character that something belongs to.
    fn part_of(&self, scene: &Scene, one: usize) -> Option<usize> {
        let mut at = one;
        while at != 0 {
            if self.stand.is_part(scene, at) {
                return Some(at);
            }
            at = scene.elements[at].up;
        }
        None
    }

    /// Why the shapes in hand cannot become one.
    fn stay_apart(&self, scene: &Scene) -> Option<String> {
        let mut parts: Vec<usize> = self
            .chosen
            .iter()
            .filter_map(|i| self.part_of(scene, *i))
            .collect();
        parts.sort_unstable();
        parts.dedup();
        if let [first, second, ..] = parts[..] {
            return Some(format!(
                "The character moves \"{}\" and \"{}\" each on its own. As one shape they could not, so they stay apart.",
                name_of(scene, first),
                name_of(scene, second)
            ));
        }
        for i in &self.chosen {
            let e = &scene.elements[*i];
            let name = name_of(scene, *i);
            if e.words.is_some() && scene.whole(*i).count() > 1 {
                continue;
            }
            if e.is_group() {
                return Some(format!(
                    "\"{name}\" is a group. Choose the shapes in it to join them."
                ));
            }
            let open = ["path", "polyline"].contains(&&e.kind[..])
                && !e.path.elements().contains(&PathEl::ClosePath);
            if e.path.is_empty() || e.kind == "line" || (e.fill.is_none() && open) {
                return Some(format!(
                    "\"{name}\" covers no area, so it cannot be joined with others."
                ));
            }
        }
        None
    }

    /// The three buttons below the ones that arrange.
    pub(super) fn unites(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        y: &mut f32,
        document: &mut Document,
        painter: &Painter,
        now: f64,
    ) {
        let Some(scene) = self.scene.clone() else {
            return;
        };
        let why = self.stay_apart(&scene);
        let p = ui.painter().clone();
        let wide = (r.width() - 2.0 * look::RIM - 8.0) / 3.0;
        *y += 12.0;
        let mut pressed = None;
        ui.add_enabled_ui(why.is_none(), |ui| {
            for (n, (picture, name, how)) in HOWS.into_iter().enumerate() {
                let at = pos2(r.left() + look::RIM + (wide + 4.0) * n as f32, *y);
                let place = Rect::from_min_size(at, vec2(wide, 30.0));
                let says = match how {
                    How::Join => "One shape of all of them. The colours of the one in front stay",
                    How::Subtract => "Cuts the others out of the one at the back",
                    How::Intersect => {
                        "Leaves only what all of them cover. The colours of the one in front stay"
                    }
                };
                let button = look::button(ui, place, Some(picture), name, look::Weight::Ghost);
                if button.on_hover_text(says).clicked() {
                    pressed = Some(how);
                }
            }
        });
        *y += 30.0;
        if let Some(why) = why {
            *y += 4.0;
            look::note(&p, r, y, &why);
        }
        look::section_ends(&p, r, y);
        let words = |i: &usize| scene.elements[*i].words.is_some();
        if let Some(how) = pressed.filter(|_| self.chosen.iter().any(words)) {
            self.ask_to_unite(document, how);
        } else if let Some(how) = pressed {
            document.end_gesture();
            let (text, chosen) = (document.drawing.clone(), self.chosen.clone());
            self.unite(document, &scene, &text, chosen, how, painter, now);
            document.end_gesture();
        }
    }

    /// The same where some of them are words, which become one shape each before it. Somebody has agreed to that.
    pub(super) fn unite_words(
        &mut self,
        document: &mut Document,
        how: How,
        painter: &Painter,
        now: f64,
    ) {
        let Some(scene) = self.scene.clone() else {
            return;
        };
        let is = |i: &usize| scene.elements[*i].words.is_some();
        let words: Vec<usize> = self.chosen.iter().copied().filter(is).collect();
        let shapes = edit::words::shape(&document.drawing, &words);
        let shapes = shapes.and_then(|(text, _)| Ok((Scene::read(&text, None)?, text)));
        let (new, text) = match shapes {
            Ok((new, text)) => (self.laid(Arc::new(new)).0, text),
            Err(why) => return self.say(&why, now),
        };
        // Those behind words have other numbers without the letters.
        let letters = |i: usize| {
            let before = words.iter().filter(move |w| **w < i);
            before.map(|w| scene.whole(*w).count() - 1).sum::<usize>()
        };
        let chosen = self.chosen.iter().map(|i| i - letters(*i)).collect();
        self.unite(document, &new, &text, chosen, how, painter, now);
    }

    /// `text` is the drawing that `scene` and the numbers of the shapes are from.
    #[allow(clippy::too_many_arguments)]
    fn unite(
        &mut self,
        document: &mut Document,
        scene: &Scene,
        text: &str,
        mut all: Vec<usize>,
        how: How,
        painter: &Painter,
        now: f64,
    ) {
        all.sort_unstable();
        let is_part = |i: &&usize| self.stand.is_part(scene, **i);
        let in_part = |i: &&usize| self.part_of(scene, **i).is_some();
        // The one that stays keeps its name and colours. A part of the character has to be it, or nothing would move.
        let front = all.iter().rfind(is_part).or(all.iter().rfind(in_part));
        let (Some(first), Some(last)) = (all.first(), all.last()) else {
            return;
        };
        let stays = match how {
            How::Subtract => *first,
            _ => *front.unwrap_or(last),
        };
        let odd = match edit::even_odd(text, &all) {
            Ok(odd) => odd,
            Err(why) => return self.say(&why, now),
        };
        let paths = all.iter().map(|i| &scene.elements[*i].path);
        let whole = paths.clone().map(|p| p.bounding_box());
        let whole = whole.reduce(|a, b| a.union(b)).unwrap_or_default();
        let long = whole.width().max(whole.height());
        let own = scene.elements[stays].to();
        if long < 1e-9 || own.determinant().abs() < 1e-12 {
            return self.say("This is pressed flat. Make it wider or higher first", now);
        }
        let to = Affine::scale(SIDE / long) * Affine::translate(-whole.origin().to_vec2());
        let shapes: Vec<_> = paths.map(|p| to * p).zip(odd).collect();
        let Some(done) = unite(&shapes, how, Instant::now() + self.patience) else {
            return self.say(TOO_MANY, now);
        };
        let (path, _) = match done {
            Some(new) if how == How::Join || new.1 => new,
            Some(_) if how == How::Subtract => {
                return self.say(
                    "They do not lie over the one at the back, so nothing would be cut out",
                    now,
                );
            }
            Some(new) => new,
            None => return self.say("Nothing would be left of them", now),
        };
        let curve = tidy(&(to.inverse() * path), own);
        if !holds(&(to * own * curve.path()), &plainly(&shapes, how)) {
            return self.say("This did not come out right, so nothing was changed", now);
        }
        let gone: Vec<usize> = all.iter().copied().filter(|i| *i != stays).collect();
        let new = edit::reshape(text, stays, &curve);
        let new = new.and_then(|text| edit::remove(&text, &gone));
        // Those that lay behind it in the file are gone.
        let one = stays - gone.iter().filter(|i| **i < stays).count();
        let touched = self.chosen.clone();
        if self.put(document, new, Some(&touched), now) {
            self.choose_new(document, vec![one], painter);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::{Circle, Rect};

    fn unite(all: &[(BezPath, bool)], how: How) -> Option<(BezPath, bool)> {
        super::unite(all, how, Instant::now() + 60 * LONGEST).unwrap()
    }

    fn circle(x: f64, y: f64, r: f64) -> (BezPath, bool) {
        (Circle::new((x, y), r).to_path(1e-3), false)
    }

    fn size(path: &BezPath) -> f64 {
        size_of(&[rings(path)])
    }

    fn pieces(path: &BezPath) -> usize {
        path.segments().count()
    }

    #[test]
    fn shapes_become_one_and_keep_their_curves() {
        let square = |x: f64| (Rect::new(x, 0.0, x + 50.0, 50.0).to_path(0.1), false);
        let half = [square(0.0), square(25.0)];
        for (how, area) in [
            (How::Join, 3750.0),
            (How::Subtract, 1250.0),
            (How::Intersect, 1250.0),
        ] {
            let (one, other) = unite(&half, how).unwrap();
            assert!((size(&one) - area).abs() < 0.1 && other, "{how:?}");
        }
        let round = [
            circle(30.0, 40.0, 30.0),
            circle(60.0, 40.0, 30.0),
            circle(45.0, 60.0, 20.0),
        ];
        let (one, _) = unite(&round, How::Join).unwrap();
        assert!(pieces(&one) < 24, "{} pieces", pieces(&one));
        // A hole stays one, and what does not touch is one shape with two edges.
        let hole = [circle(50.0, 50.0, 40.0), circle(50.0, 50.0, 10.0)];
        let (one, _) = unite(&hole, How::Subtract).unwrap();
        assert!((size(&one) - std::f64::consts::PI * 1500.0).abs() < 1.0);
        let apart = [circle(10.0, 10.0, 10.0), circle(90.0, 10.0, 10.0)];
        assert!(unite(&apart, How::Join).unwrap().1);
        assert!(unite(&apart, How::Intersect).is_none());
        assert!(!unite(&apart, How::Subtract).unwrap().1);
    }

    #[test]
    fn a_shape_that_crosses_itself_is_taken_as_it_is_seen() {
        let star = BezPath::from_svg("M50 0L80 95L0 35L100 35L20 95Z").unwrap();
        let far = circle(90.0, 90.0, 5.0);
        let area = |odd| {
            size(
                &unite(&[(star.clone(), odd), far.clone()], How::Join)
                    .unwrap()
                    .0,
            )
        };
        assert!(area(false) - area(true) > 500.0, "the middle is open");
    }

    /// Whatever the curves become, the polygons agree. The seed is fixed.
    #[test]
    fn many_pairs_are_right() {
        let mut seed = 7_u64;
        let mut some = |most: f64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % 1000) as f64 / 1000.0 * most
        };
        for n in 0..60 {
            let mut one = |n: usize| match n % 3 {
                0 => circle(some(100.0), some(100.0), 5.0 + some(40.0)).0,
                1 => {
                    let (x, y) = (some(80.0), some(80.0));
                    let r = Rect::new(x, y, x + 10.0 + some(90.0), y + 10.0 + some(90.0));
                    Affine::rotate(some(0.5)) * r.to_rounded_rect(some(20.0)).to_path(1e-3)
                }
                _ => {
                    let mut p = BezPath::new();
                    p.move_to((some(100.0), some(100.0)));
                    for _ in 0..3 {
                        let mut at = || (some(100.0), some(100.0));
                        p.curve_to(at(), at(), at());
                    }
                    p.close_path();
                    p
                }
            };
            let (a, b) = (one(n), one(n / 3));
            for (op, rule) in [
                (BinaryOp::Union, OverlayRule::Union),
                (BinaryOp::Difference, OverlayRule::Difference),
                (BinaryOp::Intersection, OverlayRule::Intersect),
            ] {
                let want = rings(&a).overlay(&rings(&b), rule, Rule::NonZero).concat();
                let got = step(&a, &b, false, op, Instant::now() + LONGEST);
                let off = rings(&got).overlay(&want, OverlayRule::Xor, Rule::NonZero);
                assert!(size_of(&off) <= 1.0, "pair {n}, {op:?}: {}", size_of(&off));
                // Also with the last digits left out, or a person would hear that it did not come out right.
                let short = tidy(&got, Affine::IDENTITY).path();
                assert!(holds(&short, &want), "pair {n}, {op:?}");
            }
        }
    }

    /// The time is handed in, so it does not matter how fast this computer is.
    #[test]
    fn without_time_there_is_no_shape_and_never_a_wrong_one() {
        let all = [circle(40.0, 50.0, 20.0), circle(60.0, 50.0, 20.0)];
        let past = Instant::now();
        for how in [How::Join, How::Subtract, How::Intersect] {
            assert!(super::unite(&all, how, past).is_none(), "{how:?}");
            // What goes into the drawing is compared with the shapes as they were.
            let (one, _) = unite(&all, how).unwrap();
            assert!(holds(&one, &plainly(&all, how)), "{how:?}");
            assert!(!holds(&all[0].0, &plainly(&all, how)), "{how:?}");
        }
        // A hole that was filled is seen.
        let ring = [circle(50.0, 50.0, 40.0), circle(50.0, 50.0, 6.0)];
        assert!(!holds(&ring[0].0, &plainly(&ring, How::Subtract)));
    }

    /// An ellipse comes without a sign for closed, and so may a path that is filled all the same.
    #[test]
    fn a_line_that_is_not_closed_counts_as_its_area() {
        let path = |d| BezPath::from_svg(d).unwrap();
        let open = path("M0 0L10 0L10 10M20 0L30 0L30 10Z");
        let shut = closed(&open);
        assert_eq!(
            shut.to_svg(),
            path("M0 0L10 0L10 10ZM20 0L30 0L30 10Z").to_svg()
        );
        let round = kurbo::Ellipse::new((60.0, 40.0), (30.0, 20.0), 0.0).to_path(1e-3);
        let square = Rect::new(0.0, 0.0, 60.0, 80.0).to_path(0.1);
        let (one, _) = unite(&[(square, false), (round, false)], How::Join).unwrap();
        assert!(pieces(&one) < 14, "{} pieces", pieces(&one));
    }

    #[test]
    fn no_digit_is_left_over() {
        let path = BezPath::from_svg("M0.0000004 0L99.9999997 0L100 0.0000002L100 50Z").unwrap();
        assert_eq!(
            tidy(&path, Affine::IDENTITY).text(),
            "M0 0 L100 0 L100 50 Z"
        );
        // A piece of nearly nothing goes too, and one that comes back to where it began stays.
        let path = BezPath::from_svg("M0 0L99 0C99.001 0 99.004 0 99.005 0L99 50Z").unwrap();
        assert_eq!(tidy(&path, Affine::IDENTITY).text(), "M0 0 L99 0 L99 50 Z");
        let drop = BezPath::from_svg("M0 0C90 90 -90 90 0 0Z").unwrap();
        assert_eq!(tidy(&drop, Affine::IDENTITY).rings[0].nodes.len(), 1);
    }
}
