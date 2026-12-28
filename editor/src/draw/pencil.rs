//! What the pencil makes of a stroke: a line with few points that still looks as the hand has drawn it.

use bonekit_core::points::Curve;
use eframe::egui::Pos2;
use kurbo::{BezPath, CubicBez, ParamCurve as _, ParamCurveDeriv as _, Point, Vec2};

/// How far the line may lie from the hand, in points of the window.
const ACCURACY: f64 = 1.5;
/// Points between two places along the stroke that are looked at. A hand trembles in smaller steps.
const STEP: f32 = 3.0;
/// How far to both sides of a place its direction is measured, in points.
const REACH: f32 = 12.0;
/// A turn within that, in degrees, that somebody meant.
const CORNER: f32 = 60.0;
/// What is shorter was a press and not a stroke.
const DOT: f32 = 3.0;

/// The places in even steps, so that a slow hand counts no more than a quick one.
fn even(places: &[Pos2]) -> Vec<Pos2> {
    let mut out = vec![places[0]];
    let mut left = STEP;
    for ends in places.windows(2) {
        let (mut from, to) = (ends[0], ends[1]);
        while from.distance(to) >= left {
            from += (to - from).normalized() * left;
            out.push(from);
            left = STEP;
        }
        left -= from.distance(to);
    }
    let last = places[places.len() - 1];
    // The end counts, and nothing right before it.
    if out.len() > 1 && out[out.len() - 1].distance(last) < STEP / 2.0 {
        out.pop();
    }
    out.push(last);
    out
}

/// Where the hand has turned around a corner.
fn corners(line: &[Pos2]) -> Vec<usize> {
    let reach = (REACH / STEP) as usize;
    let turn = |i: usize| {
        let (a, b) = (line[i] - line[i - reach], line[i + reach] - line[i]);
        let across = a.x * b.y - a.y * b.x;
        libm::atan2f(across, a.dot(b)).abs().to_degrees()
    };
    if line.len() <= 2 * reach {
        return vec![];
    }
    let turns: Vec<f32> = (reach..line.len() - reach).map(turn).collect();
    let sharpest = |n: usize| {
        let around = n.saturating_sub(reach)..(n + reach + 1).min(turns.len());
        let most = turns[around].iter().fold(0.0_f32, |a, b| a.max(*b));
        turns[n] >= most
    };
    let mut out: Vec<usize> = vec![];
    for (n, turned) in turns.iter().enumerate() {
        let i = n + reach;
        let apart = out.last().is_none_or(|last| i - last > reach);
        if *turned > CORNER && sharpest(n) && apart {
            out.push(i);
        }
    }
    out
}

/// Takes the trembling out. Both ends stay.
fn calm(line: &[Pos2]) -> Vec<Pos2> {
    let mut line = line.to_vec();
    // Each time a place goes a little to the middle of those beside it. Eight times reaches as far as a hand trembles.
    for _ in 0..8 {
        let before = line.clone();
        for i in 1..line.len() - 1 {
            let beside = (before[i - 1].to_vec2() + before[i + 1].to_vec2()) / 2.0;
            line[i] = before[i].lerp(beside.to_pos2(), 0.5);
        }
    }
    line
}

/// A quick hand is seen at few places. Between two that lie far apart it went in a bow and not straight.
fn bowed(places: &[Pos2]) -> Vec<Pos2> {
    let mut out = vec![places[0]];
    for (i, piece) in through(places).segments().enumerate() {
        let far = places[i].distance(places[i + 1]);
        let count = (far / STEP).ceil().max(1.0) as usize;
        out.extend((1..=count).map(|n| {
            let p = piece.eval(n as f64 / count as f64);
            Pos2::new(p.x as f32, p.y as f32)
        }));
    }
    out
}

/// A smooth curve through all of these.
fn through(line: &[Pos2]) -> BezPath {
    let at = |i: usize| Point::new(line[i].x.into(), line[i].y.into());
    let last = line.len() - 1;
    // Along the way from the place before to the one after, a third of each piece far, or a long piece would throw a
    // short one beside it around.
    let way = |i: usize| {
        let way = at((i + 1).min(last)) - at(i.saturating_sub(1));
        match way.hypot() > 1e-6 {
            true => way.normalize(),
            false => Vec2::ZERO,
        }
    };
    let mut path = BezPath::new();
    path.move_to(at(0));
    for i in 0..last {
        let third = at(i).distance(at(i + 1)) / 3.0;
        path.curve_to(
            at(i) + way(i) * third,
            at(i + 1) - way(i + 1) * third,
            at(i + 1),
        );
    }
    path
}

/// Where the line goes at a place, seen over as much of it as a hand trembles.
fn way(line: &[Point], i: usize) -> Vec2 {
    let reach = (REACH / STEP) as usize;
    let way = line[(i + reach).min(line.len() - 1)] - line[i.saturating_sub(reach)];
    match way.hypot() > 1e-6 {
        true => way.normalize(),
        false => Vec2::new(1.0, 0.0),
    }
}

/// The curve that leaves and arrives along these ways and lies nearest to the places, which belong to these times.
fn nearest(line: &[Point], times: &[f64], leaves: Vec2, arrives: Vec2) -> CubicBez {
    let (from, to) = (line[0], line[line.len() - 1]);
    let (mut aa, mut ab, mut bb, mut a, mut b) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (p, t) in line.iter().zip(times) {
        let u = 1.0 - t;
        let (first, second) = (leaves * (3.0 * u * u * t), arrives * (-3.0 * u * t * t));
        let still =
            from.to_vec2() * (u * u * (u + 3.0 * t)) + to.to_vec2() * (t * t * (t + 3.0 * u));
        let rest = p.to_vec2() - still;
        aa += first.dot(first);
        ab += first.dot(second);
        bb += second.dot(second);
        a += first.dot(rest);
        b += second.dot(rest);
    }
    let whole = aa * bb - ab * ab;
    let far = from.distance(to);
    let (mut one, mut two) = ((a * bb - b * ab) / whole, (b * aa - a * ab) / whole);
    // Handles that go backwards or far beyond the other end make a hook.
    let good = |n: f64| n.is_finite() && n > far * 0.01 && n < far * 1.5;
    if !good(one) || !good(two) {
        (one, two) = (far / 3.0, far / 3.0);
    }
    CubicBez::new(from, from + leaves * one, to - arrives * two, to)
}

/// As few curves as lie within the accuracy. Two that meet share one way there, so the line has no kink that the hand
/// did not make. (Not `kurbo::simplify`: its handles cross each other where a hand trembles, which is seen as a hook.)
fn fit(line: &[Point], leaves: Vec2, arrives: Vec2, path: &mut BezPath) {
    let last = line.len() - 1;
    let mut times = vec![0.0];
    for ends in line.windows(2) {
        times.push(times[times.len() - 1] + ends[0].distance(ends[1]));
    }
    let long = times[last].max(1e-6);
    times.iter_mut().for_each(|t| *t /= long);
    let mut worst = (0, f64::MAX);
    let mut curve = nearest(line, &times, leaves, arrives);
    for _ in 0..12 {
        let off = |i: usize| (i, line[i].distance(curve.eval(times[i])));
        worst = (0..=last)
            .map(off)
            .fold((0, 0.0), |a, b| if b.1 > a.1 { b } else { a });
        if worst.1 <= ACCURACY {
            break;
        }
        // Each place gets the time at which the curve comes nearest to it, and the curve is laid once more.
        for (p, t) in line.iter().zip(&mut times) {
            let (off, along) = (curve.eval(*t) - *p, curve.deriv().eval(*t).to_vec2());
            let bend = curve.deriv().deriv().eval(*t).to_vec2();
            let under = along.dot(along) + off.dot(bend);
            if under.abs() > 1e-9 {
                *t = (*t - off.dot(along) / under).clamp(0.0, 1.0);
            }
        }
        curve = nearest(line, &times, leaves, arrives);
    }
    if worst.1 <= ACCURACY || last < 2 {
        path.curve_to(curve.p1, curve.p2, curve.p3);
        return;
    }
    let at = worst.0.clamp(1, last - 1);
    let middle = way(line, at);
    fit(&line[..=at], leaves, middle, path);
    fit(&line[at..], middle, arrives, path);
}

/// In the window, like the places. None for no place at all.
pub fn line(places: &[Pos2]) -> Option<Curve> {
    let mut places = places.to_vec();
    places.dedup();
    let first = *places.first()?;
    let wide = places.iter().map(|p| p.distance(first)).fold(0.0, f32::max);
    if wide < DOT {
        let at = Point::new(first.x.into(), first.y.into());
        return Some(Curve::polygon(vec![at, at], false));
    }
    let line = even(&bowed(&places));
    let mut ends = vec![0];
    ends.extend(corners(&line));
    ends.push(line.len() - 1);
    let mut path = BezPath::new();
    for (n, part) in ends.windows(2).enumerate() {
        let part: Vec<Point> = calm(&line[part[0]..=part[1]])
            .iter()
            .map(|p| Point::new(p.x.into(), p.y.into()))
            .collect();
        if n == 0 {
            path.move_to(part[0]);
        }
        let last = part.len() - 1;
        fit(&part, way(&part, 0), way(&part, last), &mut path);
    }
    Some(Curve::of(&path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Vec2, pos2};
    use kurbo::{ParamCurveNearest as _, Shape as _};

    /// The largest way from a place of the hand to the line.
    fn off(places: &[Pos2], line: &Curve) -> f64 {
        let path = line.path();
        let far = places.iter().map(|p| {
            let p = Point::new(p.x.into(), p.y.into());
            let near = path.segments().map(|s| s.nearest(p, 1e-3).distance_sq);
            near.fold(f64::MAX, f64::min).sqrt()
        });
        far.fold(0.0, f64::max)
    }

    fn count(line: &Curve) -> usize {
        line.places().count()
    }

    /// A hand that trembles a little, always the same way.
    fn tremble(i: usize, much: f32) -> Vec2 {
        let i = i as f32;
        Vec2::new(libm::sinf(i * 2.4), libm::cosf(i * 3.7)) * much
    }

    #[test]
    fn a_wobbly_arc_has_few_points_and_stays_an_arc() {
        let arc = |much: f32| -> Vec<Pos2> {
            let one = |i: usize| {
                let at = i as f32 / 150.0 * std::f32::consts::PI;
                pos2(
                    300.0 - 200.0 * libm::cosf(at),
                    300.0 - 200.0 * libm::sinf(at),
                ) + tremble(i, much)
            };
            (0..=150).map(one).collect()
        };
        for much in [0.0, 1.0, 2.5] {
            let places = arc(much);
            let line = line(&places).unwrap();
            assert!(count(&line) <= 9, "{much}: {} points", count(&line));
            assert!(off(&places, &line) < 2.0 + f64::from(much) * 2.0, "{much}");
            let r = line.path().bounding_box();
            assert!((r.width() - 400.0).abs() < 8.0 && (r.height() - 200.0).abs() < 8.0);
            let middle = &line.rings[0].nodes[1..count(&line) - 1];
            assert!(middle.iter().all(|n| n.is_smooth()), "{much}");
        }
    }

    #[test]
    fn no_handle_of_a_trembling_wave_goes_backwards() {
        let places: Vec<Pos2> = (0..=90)
            .map(|i| {
                let t = i as f32 / 90.0;
                pos2(80.0 + 350.0 * t, 250.0 + 90.0 * libm::sinf(t * 9.0)) * 1.29 + tremble(i, 1.9)
            })
            .collect();
        let line = line(&places).unwrap();
        assert!(count(&line) <= 6, "{}", count(&line));
        for piece in line.path().segments() {
            let piece = piece.to_cubic();
            let far = piece.p3 - piece.p0;
            assert!((piece.p1 - piece.p0).dot(far) > 0.0 && (piece.p3 - piece.p2).dot(far) > 0.0);
            assert!((piece.p2 - piece.p1).dot(far) > 0.0, "they cross");
        }
    }

    #[test]
    fn a_corner_stays_a_corner() {
        let mut places: Vec<Pos2> = (0..40).map(|i| pos2(i as f32 * 5.0, 0.0)).collect();
        places.extend((0..=40).map(|i| pos2(200.0, i as f32 * 5.0)));
        let line = line(&places).unwrap();
        assert!(count(&line) <= 5, "{}", count(&line));
        let sharp = line.rings[0]
            .nodes
            .iter()
            .find(|n| n.at.distance(Point::new(200.0, 0.0)) < 6.0);
        assert!(!sharp.unwrap().is_smooth());
    }

    #[test]
    fn a_quick_stroke_with_few_places_is_a_soft_line() {
        let places = [
            pos2(0.0, 0.0),
            pos2(80.0, 60.0),
            pos2(170.0, 70.0),
            pos2(260.0, 10.0),
        ];
        let line = line(&places).unwrap();
        assert!(count(&line) <= 5, "{}", count(&line));
        assert!(off(&places, &line) < 6.0, "{}", off(&places, &line));
    }

    #[test]
    fn a_short_stroke_and_a_press_give_something() {
        let dot = line(&[pos2(5.0, 5.0), pos2(6.0, 5.0)]).unwrap();
        assert_eq!(count(&dot), 2);
        let short = line(&[pos2(0.0, 0.0), pos2(4.0, 1.0), pos2(9.0, 0.0)]).unwrap();
        assert!((2..=3).contains(&count(&short)));
        assert!(line(&[]).is_none());
    }
}
