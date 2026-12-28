//! One line around several shapes together, a little outside of them.

use i_overlay::core::fill_rule::FillRule::NonZero;
use i_overlay::float::simplify::SimplifyShape;
use kurbo::{Affine, BezPath, Cap, Join, Point, Stroke};

use super::Ring;
use crate::mesh::Mesh;

/// The outer edge of all of these together, `away` units outside of what is painted. Holes have no line of their own,
/// because somebody only wants to know which part it is.
pub fn around(shapes: &[(&Mesh, Affine)], away: f64) -> Vec<Ring> {
    let mut rings: Vec<Ring> = vec![];
    for (mesh, by) in shapes {
        let solid = |t: &&[u32; 3]| t.iter().all(|n| mesh.solid[*n as usize]);
        rings.extend(mesh.triangles.iter().filter(solid).map(|t| {
            let mut ring = t.map(|n| {
                let at =
                    *by * Point::from((mesh.points[n as usize][0], mesh.points[n as usize][1]));
                [at.x, at.y]
            });
            // All run the same way, or two that lie over each other would cancel each other out.
            let [a, b, c] = ring;
            if (b[0] - a[0]) * (c[1] - a[1]) < (b[1] - a[1]) * (c[0] - a[0]) {
                ring.swap(1, 2);
            }
            ring.to_vec()
        }));
    }
    let outer = |rings: Vec<Ring>| -> Vec<Ring> {
        let areas = rings.simplify_shape(NonZero);
        areas
            .into_iter()
            .filter_map(|a| a.into_iter().next())
            .collect()
    };
    let edge = outer(rings);
    let mut path = BezPath::new();
    for ring in &edge {
        for (n, [x, y]) in ring.iter().enumerate() {
            match n {
                0 => path.move_to((*x, *y)),
                _ => path.line_to((*x, *y)),
            }
        }
        path.close_path();
    }
    let style = Stroke::new(2.0 * away)
        .with_caps(Cap::Round)
        .with_join(Join::Round);
    let line = kurbo::stroke(path.iter(), &style, &Default::default(), away / 8.0);
    let mut grown = edge;
    kurbo::flatten(line, away / 8.0, |el| match el {
        kurbo::PathEl::MoveTo(p) => grown.push(vec![[p.x, p.y]]),
        kurbo::PathEl::LineTo(p) => {
            if let Some(ring) = grown.last_mut() {
                ring.push([p.x, p.y]);
            }
        }
        _ => {}
    });
    grown.retain(|r| r.len() > 2);
    let mut rings = outer(grown);
    for ring in &mut rings {
        // Two points at nearly the same place have no direction between them, and whoever paints the line would make a
        // long spike of it.
        let near = |a: &[f64; 2], b: &[f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < away / 6.0;
        ring.dedup_by(|b, a| near(a, b));
        while ring.len() > 1 && near(&ring[0], &ring[ring.len() - 1]) {
            ring.pop();
        }
        // Where two shapes nearly meet, the edge runs into the gap and straight back, which would make a spike too.
        let mut n = 0;
        while ring.len() > 2 && n < ring.len() {
            if turns_back(ring, n) {
                ring.remove(n);
                n = n.saturating_sub(2);
            } else {
                n += 1;
            }
        }
    }
    rings.retain(|r| r.len() > 2);
    rings
}

/// Whether the ring turns by more than two thirds of half a circle at this point.
fn turns_back(ring: &Ring, n: usize) -> bool {
    let len = ring.len();
    let (a, b, c) = (ring[(n + len - 1) % len], ring[n], ring[(n + 1) % len]);
    let (to, on) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
    let long = to[0].hypot(to[1]) * on[0].hypot(on[1]);
    to[0] * on[0] + to[1] * on[1] <= -0.5 * long
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Scene;

    #[test]
    fn one_line_runs_around_shapes_that_touch_and_two_around_others() {
        let line = |shapes: &str| {
            let text = format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 200 100\">{shapes}</svg>"
            );
            let scene = Scene::read(&text, None).unwrap();
            let all = scene.elements.iter().map(|e| (&e.mesh, Affine::IDENTITY));
            around(&all.collect::<Vec<_>>(), 2.0)
        };
        let near = |a: f64, b: f64| (a - b).abs() < 0.6;
        // Drawn the other way round, and with a hole.
        let both = line(
            "<rect x=\"10\" y=\"10\" width=\"30\" height=\"30\"/><path fill-rule=\"evenodd\" d=\"M30 20V50H60V20ZM40 30H50V40H40Z\"/>",
        );
        assert_eq!(both.len(), 1);
        let x = both[0].iter().map(|p| p[0]);
        assert!(near(x.clone().fold(f64::MAX, f64::min), 8.0));
        assert!(near(x.fold(f64::MIN, f64::max), 62.0));
        let apart =
            line("<circle cx=\"30\" cy=\"30\" r=\"9\"/><circle cx=\"90\" cy=\"30\" r=\"9\"/>");
        assert_eq!(apart.len(), 2);
        assert!(line("").is_empty());
        // The striped shirt of a trial: a corner of a stripe stands out by a hair, and the line had a spike there.
        let shirt = line(
            "<path d=\"M300.58,278.69 C320.12,269.78 351.89,273.76 372.38,279.09 C440,300 446,468 440.59,506.32 L247.3,505.61 C243,449 248,355.5 257.47,331.51 C266.96,307.52 281.05,287.6 300.58,278.69 Z\"/><path d=\"M265.5,314.4 L275.3,299.4 C266,355 266,430 270,505.7 L257,505.6 C254,430 254,365 265.5,314.4 Z\"/><path d=\"M287,287.3 L300.6,278.7 C292,345 293,430 297,505.8 L284,505.7 C280,430 279,345 287,287.3 Z\"/>",
        );
        for ring in &shirt {
            assert!((0..ring.len()).all(|n| !turns_back(ring, n)));
        }
    }
}
