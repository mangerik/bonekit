//! The points of a shape, the way a hand takes hold of them: each with a handle on both sides or without, and which
//! lines are closed. All of it counts in the shape's own coordinates, as the file writes them.

use kurbo::{
    Affine, BezPath, CubicBez, ParamCurve as _, ParamCurveNearest as _, PathEl, PathSeg, Point,
    Rect, Shape as _, Vec2,
};

/// Closer than this, two places are one.
const SAME: f64 = 1e-6;
/// How far a circle's handles reach, as a part of its radius.
const ROUND: f64 = 0.552_284_75;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Node {
    pub at: Point,
    /// The handles, or None where the line leaves straight for the next point.
    pub before: Option<Point>,
    pub after: Option<Point>,
    /// The file writes the curve to the next point with this one handle, and that stays until a handle is moved.
    single: Option<Point>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Ring {
    pub nodes: Vec<Node>,
    pub closed: bool,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Curve {
    pub rings: Vec<Ring>,
}

/// A point by its line and its place there.
pub type Place = (usize, usize);

/// One of the two handles of a point.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Before,
    After,
}

impl Side {
    pub fn other(self) -> Side {
        match self {
            Side::Before => Side::After,
            Side::After => Side::Before,
        }
    }
}

impl Node {
    pub fn corner(at: Point) -> Node {
        Node {
            at,
            before: None,
            after: None,
            single: None,
        }
    }

    pub fn with(at: Point, before: Option<Point>, after: Option<Point>) -> Node {
        Node {
            before,
            after,
            ..Node::corner(at)
        }
    }

    pub fn handle(&self, side: Side) -> Option<Point> {
        match side {
            Side::Before => self.before,
            Side::After => self.after,
        }
    }

    fn put(&mut self, side: Side, to: Option<Point>) {
        match side {
            Side::Before => self.before = to,
            Side::After => self.after = to,
        }
    }

    /// Both handles lie in one line, within one degree.
    pub fn is_smooth(&self) -> bool {
        let (Some(before), Some(after)) = (self.before, self.after) else {
            return false;
        };
        let (a, b) = (self.at - before, after - self.at);
        a.hypot() > SAME
            && b.hypot() > SAME
            && libm::atan2(a.cross(b), a.dot(b)).abs() < 1_f64.to_radians()
    }
}

/// The two handles of a curve that is written with one.
fn raised(from: Point, by: Point, to: Point) -> [Point; 2] {
    [from.lerp(by, 2.0 / 3.0), to.lerp(by, 2.0 / 3.0)]
}

/// As short as it can be said. Six places keep the number of a point that nobody has moved.
fn short(x: f64) -> String {
    let x = (x * 1e6).round() / 1e6;
    format!("{}", if x == 0.0 { 0.0 } else { x })
}

impl Ring {
    /// How many pieces it has between its points.
    pub fn pieces(&self) -> usize {
        match (self.closed, &self.nodes[..]) {
            // A drop that begins and ends in its only point.
            (true, [one]) => usize::from(one.after.is_some() || one.before.is_some()),
            (true, all) => all.len(),
            (false, all) => all.len().saturating_sub(1),
        }
    }

    fn next(&self, i: usize) -> usize {
        (i + 1) % self.nodes.len()
    }

    fn previous(&self, i: usize) -> Option<usize> {
        match (i, self.closed) {
            (0, false) => None,
            (0, true) => Some(self.nodes.len() - 1),
            _ => Some(i - 1),
        }
    }

    /// The piece from this point to the next one.
    pub fn piece(&self, i: usize) -> PathSeg {
        let (a, b) = (&self.nodes[i], &self.nodes[self.next(i)]);
        if a.after.is_none() && b.before.is_none() {
            return PathSeg::Line(kurbo::Line::new(a.at, b.at));
        }
        PathSeg::Cubic(CubicBez::new(
            a.at,
            a.after.unwrap_or(a.at),
            b.before.unwrap_or(b.at),
            b.at,
        ))
    }

    /// After an end of a piece has moved: a curve with one handle stays one.
    fn raise(&mut self, i: usize) {
        let to = self.next(i);
        if let Some(by) = self.nodes[i].single {
            let [a, b] = raised(self.nodes[i].at, by, self.nodes[to].at);
            self.nodes[i].after = Some(a);
            self.nodes[to].before = Some(b);
        }
    }

    /// The piece at this side of a point has two handles from now on.
    fn free(&mut self, i: usize, side: Side) {
        let from = match side {
            Side::After => Some(i),
            Side::Before => self.previous(i),
        };
        if let Some(from) = from {
            self.nodes[from].single = None;
        }
    }
}

impl Curve {
    pub fn of(path: &BezPath) -> Curve {
        let mut rings: Vec<Ring> = vec![];
        for el in path.elements() {
            if let PathEl::MoveTo(p) = el {
                rings.push(Ring {
                    nodes: vec![Node::corner(*p)],
                    closed: false,
                });
                continue;
            }
            // Drawing goes on where the last line was closed.
            if let Some(last) = rings
                .last()
                .filter(|r| r.closed && *el != PathEl::ClosePath)
            {
                let nodes = vec![Node::corner(last.nodes[0].at)];
                rings.push(Ring {
                    nodes,
                    closed: false,
                });
            }
            let Some(ring) = rings.last_mut() else {
                continue;
            };
            let last = ring.nodes.last_mut().expect("begins with one");
            let handle = |p: Point, at: Point| (p.distance(at) > SAME).then_some(p);
            match *el {
                PathEl::MoveTo(_) => {}
                PathEl::LineTo(p) => ring.nodes.push(Node::corner(p)),
                PathEl::QuadTo(by, p) => {
                    let [a, b] = raised(last.at, by, p);
                    last.after = Some(a);
                    last.single = Some(by);
                    ring.nodes.push(Node::with(p, Some(b), None));
                }
                PathEl::CurveTo(a, b, p) => {
                    last.after = handle(a, last.at);
                    ring.nodes.push(Node::with(p, handle(b, p), None));
                }
                PathEl::ClosePath => {
                    ring.closed = true;
                    // A line that is written back to its first point has that one once.
                    let (first, last) = (ring.nodes[0], ring.nodes[ring.nodes.len() - 1]);
                    if ring.nodes.len() > 1 && first.at.distance(last.at) <= SAME {
                        ring.nodes.pop();
                        ring.nodes[0].before = last.before;
                    }
                }
            }
        }
        Curve { rings }
    }

    pub fn polygon(points: Vec<Point>, closed: bool) -> Curve {
        let nodes = points.into_iter().map(Node::corner).collect();
        Curve {
            rings: vec![Ring { nodes, closed }],
        }
    }

    /// Four points, the first one at the right.
    pub fn ellipse(middle: Point, radii: Vec2) -> Curve {
        let (x, y) = (Vec2::new(radii.x, 0.0), Vec2::new(0.0, radii.y));
        let node = |out: Vec2, along: Vec2| {
            let at = middle + out;
            Node::with(at, Some(at - along * ROUND), Some(at + along * ROUND))
        };
        Curve {
            rings: vec![Ring {
                nodes: vec![node(x, y), node(y, -x), node(-x, -y), node(-y, x)],
                closed: true,
            }],
        }
    }

    /// Four points, or eight with round corners.
    pub fn rectangle(r: Rect, round: Vec2) -> Curve {
        let corners = [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)].map(Point::from);
        if round.x <= 0.0 || round.y <= 0.0 {
            return Curve::polygon(corners.to_vec(), true);
        }
        let mut nodes = vec![];
        for i in 0..4 {
            let sign = |n: f64| if n == 0.0 { 0.0 } else { n.signum() };
            let to = |other: Point| {
                let way = other - corners[i];
                Vec2::new(sign(way.x) * round.x, sign(way.y) * round.y)
            };
            let (back, on) = (to(corners[(i + 3) % 4]), to(corners[(i + 1) % 4]));
            let (a, b) = (corners[i] + back, corners[i] + on);
            nodes.push(Node::with(a, None, Some(a - back * ROUND)));
            nodes.push(Node::with(b, Some(b - on * ROUND), None));
        }
        // Where one round corner begins as the last one ends, there is one point.
        let mut out: Vec<Node> = vec![];
        for node in nodes {
            match out.last_mut().filter(|l| l.at.distance(node.at) <= SAME) {
                Some(last) => last.after = node.after,
                None => out.push(node),
            }
        }
        if out.len() > 1 && out[0].at.distance(out[out.len() - 1].at) <= SAME {
            out[0].before = out.pop().and_then(|n| n.before);
        }
        Curve {
            rings: vec![Ring {
                nodes: out,
                closed: true,
            }],
        }
    }

    /// A rectangle with corners that may differ: how far each one is round sideways and down, from the one at the top
    /// left and clockwise. The line begins at the upper side, as that of a `<rect>` does.
    pub fn rounded(r: Rect, round: [Vec2; 4]) -> Curve {
        let corners = [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)].map(Point::from);
        // To the corner before and to the one behind it.
        let ways = [[(0.0, 1.0), (1.0, 0.0)], [(-1.0, 0.0), (0.0, 1.0)]];
        let mut nodes: Vec<Node> = vec![];
        for (i, (at, by)) in corners.into_iter().zip(round).enumerate() {
            if by.x <= 0.0 || by.y <= 0.0 {
                nodes.push(Node::corner(at));
                continue;
            }
            let sign = if i < 2 { 1.0 } else { -1.0 };
            let [back, on] = ways[i % 2].map(|(x, y)| Vec2::new(x * by.x, y * by.y) * sign);
            let begin = Node::with(at + back, None, Some(at + back * (1.0 - ROUND)));
            match nodes.last_mut().filter(|l| l.at.distance(begin.at) <= SAME) {
                Some(last) => last.after = begin.after,
                None => nodes.push(begin),
            }
            nodes.push(Node::with(at + on, Some(at + on * (1.0 - ROUND)), None));
        }
        let last = nodes[nodes.len() - 1];
        if nodes[0].at.distance(last.at) <= SAME {
            nodes[0].before = last.before;
            nodes.pop();
        }
        if round[0].x > 0.0 && round[0].y > 0.0 {
            nodes.rotate_left(1);
        }
        Curve {
            rings: vec![Ring {
                nodes,
                closed: true,
            }],
        }
    }

    /// The other way round: the rectangle that this is, whoever has drawn it, and how round its corners are. Something
    /// without a straight side is none, or every circle would have corners.
    pub fn as_rounded(&self) -> Option<(Rect, [Vec2; 4])> {
        let [ring] = &self.rings[..] else { return None };
        if !ring.closed || !(4..=8).contains(&ring.nodes.len()) {
            return None;
        }
        let first = ring.nodes[0].at;
        let r = ring
            .nodes
            .iter()
            .fold(Rect::from_points(first, first), |r, n| r.union_pt(n.at));
        let corners = [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)].map(Point::from);
        // Files are written with three places and fewer. In a thin one that must not be all of its height.
        let near = (2e-4 * r.width().max(r.height())).min(0.01 * r.width().min(r.height()));
        if near <= 0.0 {
            return None;
        }
        let mut round: [Option<Vec2>; 4] = [None; 4];
        let mut straight = 0.0;
        for i in 0..ring.pieces() {
            match ring.piece(i) {
                PathSeg::Line(l) => {
                    let along = |a: f64, b: f64, low: f64, high: f64| {
                        (a - b).abs() <= near
                            && ((a - low).abs() <= near || (a - high).abs() <= near)
                    };
                    if !along(l.p0.x, l.p1.x, r.x0, r.x1) && !along(l.p0.y, l.p1.y, r.y0, r.y1) {
                        return None;
                    }
                    straight += l.p0.distance(l.p1);
                }
                PathSeg::Cubic(c) => {
                    let by = (c.p3 - c.p0).to_point();
                    let is = |at: &Point| {
                        let square = [Point::new(c.p0.x, c.p3.y), Point::new(c.p3.x, c.p0.y)];
                        square.iter().any(|s| s.distance(*at) <= near)
                    };
                    let n = corners.iter().position(is)?;
                    let like = |end: Point, handle: Point| {
                        let wanted = end.lerp(corners[n], ROUND);
                        handle.distance(wanted) <= 0.02 * end.distance(corners[n]) + near
                    };
                    if round[n].is_some() || !like(c.p0, c.p1) || !like(c.p3, c.p2) {
                        return None;
                    }
                    round[n] = Some(Vec2::new(by.x.abs(), by.y.abs()));
                }
                PathSeg::Quad(_) => return None,
            }
        }
        for (corner, round) in corners.iter().zip(&mut round) {
            if round.is_none() && !ring.nodes.iter().any(|n| n.at.distance(*corner) <= near) {
                return None;
            }
            round.get_or_insert(Vec2::ZERO);
        }
        let round = round.map(Option::unwrap_or_default);
        // Once around, and not along some of the sides and back.
        let cut: f64 = round.iter().map(|k| k.x * k.y).sum();
        let whole = r.area() - (1.0 - std::f64::consts::FRAC_PI_4) * cut;
        // Measured from here, or something small that lies far out has no area that could be told.
        let own = Affine::translate(-first.to_vec2()) * self.path();
        let around = (own.area().abs() - whole).abs() < 0.03 * r.area();
        // In a thin one, a side and back again has almost no area.
        let sides = 2.0 * (r.width() + r.height()) - round.iter().map(|k| k.x + k.y).sum::<f64>();
        let once = straight - sides < 0.03 * (r.width() + r.height());
        (straight > 0.0 && around && once).then_some((r, round))
    }

    pub fn path(&self) -> BezPath {
        let mut out = BezPath::new();
        self.write(|el| out.push(el));
        out
    }

    /// As the file says it.
    pub fn text(&self) -> String {
        let mut out: Vec<String> = vec![];
        self.write(|el| {
            let (letter, points) = match el {
                PathEl::MoveTo(p) => ("M", vec![p]),
                PathEl::LineTo(p) => ("L", vec![p]),
                PathEl::QuadTo(a, p) => ("Q", vec![a, p]),
                PathEl::CurveTo(a, b, p) => ("C", vec![a, b, p]),
                PathEl::ClosePath => ("Z", vec![]),
            };
            let numbers = points.iter().flat_map(|p| [short(p.x), short(p.y)]);
            out.push(format!("{letter}{}", numbers.collect::<Vec<_>>().join(" ")));
        });
        out.join(" ")
    }

    fn write(&self, mut add: impl FnMut(PathEl)) {
        for ring in self.rings.iter().filter(|r| !r.nodes.is_empty()) {
            add(PathEl::MoveTo(ring.nodes[0].at));
            for i in 0..ring.pieces() {
                let to = ring.next(i);
                match (ring.nodes[i].single, ring.piece(i)) {
                    (Some(by), _) => add(PathEl::QuadTo(by, ring.nodes[to].at)),
                    // The sign for closed draws it.
                    (_, PathSeg::Line(_)) if ring.closed && to == 0 => {}
                    (_, piece) => add(piece.as_path_el()),
                }
            }
            if ring.closed {
                add(PathEl::ClosePath);
            }
        }
    }

    pub fn node(&self, (ring, i): Place) -> Option<&Node> {
        self.rings.get(ring)?.nodes.get(i)
    }

    /// Every point, in the order of the file.
    pub fn places(&self) -> impl Iterator<Item = Place> + '_ {
        let rings = self.rings.iter().enumerate();
        rings.flat_map(|(r, ring)| (0..ring.nodes.len()).map(move |i| (r, i)))
    }

    pub fn is_straight(&self) -> bool {
        let mut nodes = self.rings.iter().flat_map(|r| &r.nodes);
        nodes.all(|n| n.before.is_none() && n.after.is_none())
    }

    /// Puts a point somewhere else. Its handles go along.
    pub fn put(&mut self, (ring, i): Place, to: Point) {
        let ring = &mut self.rings[ring];
        let node = &mut ring.nodes[i];
        let by = to - node.at;
        node.at = to;
        for side in [Side::Before, Side::After] {
            let handle = node.handle(side).map(|h| h + by);
            node.put(side, handle);
        }
        // One handle in the middle belongs to both points, so it stays.
        if let Some(before) = ring.previous(i) {
            ring.raise(before);
        }
        if i < ring.pieces() {
            ring.raise(i);
        }
    }

    /// Puts a handle somewhere else. With `turns` the other one stays in line with it, as far out as it was.
    pub fn put_handle(&mut self, (ring, i): Place, side: Side, to: Point, turns: bool) {
        let ring = &mut self.rings[ring];
        ring.free(i, side);
        let node = &mut ring.nodes[i];
        node.put(side, Some(to));
        let other = side.other();
        let way = node.at - to;
        if let Some(old) = node.handle(other).filter(|_| turns && way.hypot() > SAME) {
            let at = node.at + way.normalize() * (old - node.at).hypot();
            node.put(other, Some(at));
            ring.free(i, other);
        }
    }

    /// Takes the handles away.
    pub fn sharpen(&mut self, (ring, i): Place) {
        let ring = &mut self.rings[ring];
        for side in [Side::Before, Side::After] {
            ring.free(i, side);
            ring.nodes[i].put(side, None);
        }
    }

    /// Brings both handles into one line. Without any, they get a third of the way to the points beside it.
    pub fn smooth(&mut self, (ring, i): Place) {
        let ring = &mut self.rings[ring];
        let node = ring.nodes[i];
        let beside = [
            ring.previous(i).map(|n| ring.nodes[n].at),
            (i < ring.pieces()).then(|| ring.nodes[ring.next(i)].at),
        ];
        let way = |to: Option<Point>| {
            let way = to? - node.at;
            (way.hypot() > SAME).then_some(way)
        };
        // Where the line would go straight on through the point.
        let out = |side: Side, n: usize| way(node.handle(side)).or(way(beside[n]));
        let along = match (out(Side::Before, 0), out(Side::After, 1)) {
            (Some(a), Some(b)) => {
                let along = b.normalize() - a.normalize();
                match along.hypot() > SAME {
                    true => along.normalize(),
                    // Both leave to the same side.
                    false => Vec2::new(-b.y, b.x).normalize(),
                }
            }
            (Some(a), None) => -a.normalize(),
            (None, Some(b)) => b.normalize(),
            (None, None) => return,
        };
        for (n, side, sign) in [(0, Side::Before, -1.0), (1, Side::After, 1.0)] {
            // An open end has a line on one side only.
            let Some(next) = way(beside[n]) else { continue };
            let long = way(node.handle(side)).map_or(next.hypot() / 3.0, |h| h.hypot());
            ring.nodes[i].put(side, Some(node.at + along * sign * long));
            ring.free(i, side);
        }
    }

    /// The nearest place on the line: which line, which piece, how far along from 0 to 1, and how far away.
    pub fn nearest(&self, to: Point) -> Option<(usize, usize, f64, f64)> {
        let rings = self.rings.iter().enumerate();
        let pieces = rings.flat_map(|(r, ring)| {
            (0..ring.pieces()).map(move |i| {
                let near = ring.piece(i).nearest(to, 1e-4);
                (r, i, near.t, near.distance_sq.sqrt())
            })
        });
        pieces.min_by(|a, b| a.3.total_cmp(&b.3))
    }

    /// Puts a point on a piece without changing where the line goes, and says where it is.
    pub fn add(&mut self, ring: usize, piece: usize, t: f64) -> Place {
        let line = &mut self.rings[ring];
        let to = line.next(piece);
        let node = match line.piece(piece) {
            PathSeg::Cubic(c) => {
                let (a, b) = (c.subsegment(0.0..t), c.subsegment(t..1.0));
                line.nodes[piece].after = Some(a.p1);
                line.nodes[to].before = Some(b.p2);
                Node::with(a.p3, Some(a.p2), Some(b.p1))
            }
            straight => Node::corner(straight.eval(t)),
        };
        line.nodes[piece].single = None;
        line.nodes.insert(piece + 1, node);
        (ring, piece + 1)
    }

    /// Takes points out. The handles beside them stay, and a line of which one point would be left goes as a whole.
    pub fn remove(&mut self, places: &[Place]) {
        let mut places = places.to_vec();
        places.sort_unstable();
        places.dedup();
        for (r, i) in places.iter().rev().copied() {
            let ring = &mut self.rings[r];
            ring.free(i, Side::Before);
            ring.free(i, Side::After);
            ring.nodes.remove(i);
            if !ring.closed {
                // An end has nothing beyond it.
                if let Some(first) = ring.nodes.first_mut() {
                    first.before = None;
                }
                if let Some(last) = ring.nodes.last_mut() {
                    last.after = None;
                }
            }
        }
        let mut r = 0;
        self.rings.retain(|ring| {
            // A drop has only one from the start.
            let whole = !places.iter().any(|p| p.0 == r);
            r += 1;
            whole || ring.nodes.len() > 1
        });
    }

    /// Everything somewhere else, as the shape's own transform would bring it.
    pub fn moved(&self, by: kurbo::Affine) -> Curve {
        let mut out = self.clone();
        for node in out.rings.iter_mut().flat_map(|r| &mut r.nodes) {
            node.at = by * node.at;
            for p in [&mut node.before, &mut node.after, &mut node.single] {
                *p = p.map(|p| by * p);
            }
        }
        out
    }
}

/// A place with as few digits as a hand can see: a hundredth of a point on the screen, and never more than three.
/// `scale` is how many of those points one unit takes.
pub fn rounded(p: Point, scale: f64) -> Point {
    let mut steps = 1.0;
    while steps < 1e3 && scale / steps > 0.01 {
        steps *= 10.0;
    }
    Point::new((p.x * steps).round() / steps, (p.y * steps).round() / steps)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(d: &str) -> Curve {
        Curve::of(&BezPath::from_svg(d).unwrap())
    }

    #[test]
    fn a_drop_with_one_point_stays() {
        let drop = "M10 10 C90 100 -70 100 10 10 Z";
        let mut curve = Curve::of(&BezPath::from_svg(drop).unwrap());
        assert_eq!(curve.rings[0].nodes.len(), 1);
        assert_eq!(curve.text(), drop);
        curve.put((0, 0), Point::new(20.0, 10.0));
        assert_eq!(curve.text(), "M20 10 C100 100 -60 100 20 10 Z");
        let mut two = Curve::of(&BezPath::from_svg(&format!("{drop} M0 0L5 0L5 5L0 5Z")).unwrap());
        two.remove(&[(1, 3)]);
        assert_eq!(two.text(), format!("{drop} M0 0 L5 0 L5 5 Z"));
        two.remove(&[(0, 0)]);
        assert_eq!(two.text(), "M0 0 L5 0 L5 5 Z");
        // A point alone has nothing to draw.
        let dot = Curve::of(&BezPath::from_svg("M1 2Z").unwrap());
        assert_eq!(dot.text(), "M1 2 Z");
    }

    #[test]
    fn is_written_as_it_was_read() {
        for (d, says) in [
            ("m10 20 30 0v5h-9z", "M10 20 L40 20 L40 25 L31 25 Z"),
            ("M0 0Q5 5 10 0T20 0", "M0 0 Q5 5 10 0 Q15 -5 20 0"),
            // Written back to the first point, which is there once.
            ("M0 0C1 2 3 4 5 6L0 0z", "M0 0 C1 2 3 4 5 6 Z"),
            ("M0 0L9 0C9 9 0 9 0 0Z", "M0 0 L9 0 C9 9 0 9 0 0 Z"),
            // Goes on where the last one was closed.
            ("M1 1h2v2zl5 5", "M1 1 L3 1 L3 3 Z M1 1 L6 6"),
            ("M.1 .2l.1 .1", "M0.1 0.2 L0.2 0.3"),
        ] {
            assert_eq!(of(d).text(), says, "{d}");
        }
        assert_eq!(of("M0 0L9 0C9 9 0 9 0 0Z").rings[0].nodes.len(), 2);
        assert!(of("M0 0a10 10 0 0 1 10 10").text().contains('C'));
    }

    #[test]
    fn one_handle_for_both_stays_until_it_is_moved() {
        let mut q = of("M0 0Q5 5 10 0L20 0");
        q.put((0, 1), Point::new(12.0, 1.0));
        assert_eq!(q.text(), "M0 0 Q5 5 12 1 L20 0");
        q.put_handle((0, 0), Side::After, Point::new(1.0, 1.0), true);
        assert!(q.text().starts_with("M0 0 C1 1 "), "{}", q.text());
    }

    #[test]
    fn handles_turn_together_until_one_is_broken_off() {
        let mut c = of("M0 0C0 10 10 10 20 10S40 10 40 0");
        assert!(c.node((0, 1)).unwrap().is_smooth());
        c.put_handle((0, 1), Side::Before, Point::new(20.0, 0.0), true);
        let node = *c.node((0, 1)).unwrap();
        assert!(node.is_smooth() && node.after.unwrap().distance(Point::new(20.0, 20.0)) < 1e-9);
        c.put_handle((0, 1), Side::Before, Point::new(10.0, 10.0), false);
        assert!(!c.node((0, 1)).unwrap().is_smooth());
        c.smooth((0, 1));
        assert!(c.node((0, 1)).unwrap().is_smooth());
        c.sharpen((0, 1));
        assert_eq!(c.node((0, 1)).unwrap().after, None);
        // The ends of an open line have one handle, and a corner without any gets them.
        let mut line = of("M0 0L10 0L10 10");
        (0..3).for_each(|i| line.smooth((0, i)));
        let ring = &line.rings[0].nodes;
        assert!(ring[1].is_smooth() && ring[0].before.is_none() && ring[2].after.is_none());
        assert!(ring[0].after.is_some());
    }

    #[test]
    fn a_new_point_changes_no_line_and_goes_again() {
        for d in ["M0 0C0 10 20 10 20 0L30 5Z", "M0 0Q5 9 10 0L4 -8Z"] {
            let mut c = of(d);
            let was = c.path();
            let (ring, piece, t, _) = c.nearest(Point::new(6.0, 7.0)).unwrap();
            let new = c.add(ring, piece, t);
            assert!((c.path().area() - was.area()).abs() < 1e-9);
            assert!(c.node(new).unwrap().is_smooth());
            c.remove(&[new]);
            assert_eq!(c.rings[0].nodes.len(), 3);
        }
        let mut c = of("M0 0L9 0L9 9ZM20 20L30 30");
        c.remove(&[(0, 0), (1, 1), (1, 1)]);
        assert_eq!(c.text(), "M9 0 L9 9 Z", "what has one point left is gone");
        let mut open = of("M0 0C1 1 2 2 3 3C4 4 5 5 6 6");
        open.remove(&[(0, 2)]);
        assert_eq!(open.rings[0].nodes[1].after, None);
    }

    #[test]
    fn simple_shapes_have_few_points() {
        let round = Curve::ellipse(Point::new(5.0, 6.0), Vec2::new(10.0, 4.0));
        let real = kurbo::Ellipse::new((5.0, 6.0), (10.0, 4.0), 0.0);
        assert!((round.path().area() - real.area()).abs() < 0.05);
        assert!(round.rings[0].nodes.iter().all(Node::is_smooth));
        let r = kurbo::Rect::new(0.0, 0.0, 30.0, 20.0);
        assert_eq!(Curve::rectangle(r, Vec2::ZERO).rings[0].nodes.len(), 4);
        let soft = Curve::rectangle(r, Vec2::new(5.0, 5.0));
        assert_eq!(soft.rings[0].nodes.len(), 8);
        let real = r.to_rounded_rect(5.0).area();
        assert!((soft.path().area() - real).abs() < 0.05);
        // As round as it can be, it has no straight sides.
        let pill = Curve::rectangle(r, Vec2::new(10.0, 10.0));
        assert_eq!(pill.rings[0].nodes.len(), 6);
        assert!((pill.path().area() - r.to_rounded_rect(10.0).area()).abs() < 0.2);
    }

    #[test]
    fn numbers_are_as_fine_as_the_view() {
        let p = Point::new(1.234567, -0.00001);
        assert_eq!(rounded(p, 1.0), Point::new(1.23, 0.0));
        assert_eq!(rounded(p, 0.1), Point::new(1.2, 0.0));
        assert_eq!(rounded(p, 300.0), Point::new(1.235, 0.0));
    }

    #[test]
    fn a_thin_rectangle_keeps_its_corners() {
        let r = Rect::new(0.0, 0.0, 10000.0, 1.0);
        let new = [0.1, 0.2, 0.3, 0.4].map(|n| Vec2::new(n, n));
        let (size, round) = of(&Curve::rounded(r, new).text()).as_rounded().unwrap();
        assert!((size.height() - 1.0).abs() < 1e-3, "{size}");
        for (a, b) in round.iter().zip(new) {
            assert!((*a - b).hypot() < 1e-3, "{round:?}");
        }
    }

    #[test]
    fn a_line_along_some_sides_and_back_is_no_rectangle() {
        assert!(of("M0 0H100V100H0Z").as_rounded().is_some());
        for d in [
            "M0 0H100H0V100H100H0Z",
            "M0 0H100V100H0V100H100V0Z",
            "M0 0H100V100H0V0H100V100H0Z",
        ] {
            assert_eq!(of(d).as_rounded(), None, "{d}");
        }
        // Almost no area lies between a long side and the way back.
        assert_eq!(of("M0 0H1000H0H1000V1H0Z").as_rounded(), None);
    }

    #[test]
    fn a_small_rectangle_far_out_keeps_its_corners() {
        let r = Rect::new(1e6, 1e6, 1e6 + 0.01, 1e6 + 0.01);
        let curve = Curve::rounded(r, [Vec2::new(0.003, 0.003); 4]);
        assert!(curve.as_rounded().is_some());
    }
}
