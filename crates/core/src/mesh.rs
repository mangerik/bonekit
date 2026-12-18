//! Turns coloured areas into triangles. Colours live in one small picture, the atlas, which the meshes read through
//! their texture coordinates, so every part can share one material.

use std::collections::{HashMap, HashSet};

use earcut::Earcut;
use i_overlay::core::fill_rule::FillRule::NonZero;
use i_overlay::float::slice::FloatSlice;
use kurbo::{Rect, Vec2};

use crate::svg::{Areas, Layer, Paint, Point, Rgba, Ring, Stop, bounds, vec};

/// Width of the rim that fades out for smooth edges, in drawing units.
const RIM: f64 = 2.0;
const ATLAS_WIDTH: usize = 256;
/// Side of the square that holds a radial gradient.
const TILE: usize = 128;
/// Side of the square that holds a plain colour, and the height of a straight gradient.
const SWATCH: usize = 3;
/// Points closer than this are the same point.
const SAME: f64 = 1e-3;

#[derive(Default)]
pub struct Mesh {
    pub points: Vec<Point>,
    /// In pixels of the atlas.
    pub uv: Vec<Point>,
    /// False on the outer side of the rim, where the colour has faded out.
    pub solid: Vec<bool>,
    /// The point that decides how bones move this one: a rim bends with the edge it belongs to.
    pub anchors: Vec<Point>,
    pub triangles: Vec<[u32; 3]>,
}

impl Mesh {
    /// `cell` above 0 also cuts the areas on a grid of that size, so bones can bend them.
    pub fn add(&mut self, layer: &Layer, tint: Rgba, cell: f64, grain: f64, atlas: &mut Atlas) {
        let Some(bounds) = bounds(&layer.areas) else {
            return;
        };
        let swatch = atlas.place(&layer.paint, layer.alpha, tint, bounds);
        let mut seen = HashMap::new();
        let first = self.triangles.len();
        if cell > 0.0 {
            let pieces = layer.areas.slice_by(&grid(bounds, cell), NonZero);
            self.fill(&pieces, &swatch, &mut seen);
        } else {
            self.fill(&layer.areas, &swatch, &mut seen);
        }
        for ring in layer.areas.iter().flatten() {
            self.rim(&cut_ring(ring, cell), grain, &swatch, &mut seen);
        }
        if cell > 0.0 {
            self.close_seams(first);
        }
    }

    /// Where a shape only touches a grid line, one cell has a corner in the middle of its neighbour's side. Nothing
    /// shows while both lie straight, but bones would pull them apart, so the side is split at that corner.
    fn close_seams(&mut self, first: usize) {
        let sorted = |a: u32, b: u32| [a.min(b), a.max(b)];
        // Inside a shape every side belongs to two triangles. The outer points of the rim are no part of it.
        let mut open = HashSet::new();
        for t in &self.triangles[first..] {
            for n in 0..3 {
                let side = sorted(t[n], t[(n + 1) % 3]);
                if side.iter().all(|i| self.solid[*i as usize]) && !open.remove(&side) {
                    open.insert(side);
                }
            }
        }
        let mut corners: Vec<u32> = open.iter().flatten().copied().collect();
        corners.sort_unstable();
        corners.dedup();
        let mut i = first;
        while !open.is_empty() && i < self.triangles.len() {
            let t = self.triangles[i];
            let split = (0..3).find_map(|n| {
                let (a, b) = (t[n], t[(n + 1) % 3]);
                if !open.contains(&sorted(a, b)) {
                    return None;
                }
                let between = |c: &&u32| !t.contains(c) && self.lies_between(**c, a, b);
                corners.iter().find(between).map(|c| (n, *c))
            });
            let Some((n, c)) = split else {
                i += 1;
                continue;
            };
            let (a, b, far) = (t[n], t[(n + 1) % 3], t[(n + 2) % 3]);
            self.triangles[i] = [a, c, far];
            self.triangles.insert(i + 1, [c, b, far]);
            // Both halves are shorter and may hold another corner.
            open.extend([sorted(a, c), sorted(c, b)]);
        }
    }

    fn lies_between(&self, c: u32, a: u32, b: u32) -> bool {
        let [a, b, c] = [a, b, c].map(|i| vec(self.points[i as usize]));
        let length = (b - a).hypot();
        let along = (c - a).dot(b - a) / length;
        along > SAME && along < length - SAME && (c - a).cross(b - a).abs() / length < SAME
    }

    fn fill(&mut self, areas: &Areas, swatch: &Swatch, seen: &mut Seen) {
        let mut earcut = Earcut::new();
        for area in areas {
            let points = area.concat();
            let mut holes = vec![];
            let mut end = 0;
            for ring in &area[..area.len() - 1] {
                end += ring.len();
                holes.push(end);
            }
            let mut corners = vec![];
            earcut.earcut(points.iter().copied(), &holes, &mut corners);
            for t in corners.as_chunks::<3>().0 {
                let t = t.map(|i| self.shared(points[i], swatch, seen));
                if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
                    self.triangles.push(t);
                }
            }
        }
    }

    fn shared(&mut self, p: Point, swatch: &Swatch, seen: &mut Seen) -> u32 {
        let key = p.map(|x| (x / SAME).round() as i64);
        *seen
            .entry(key)
            .or_insert_with(|| self.vertex(p, p, true, swatch))
    }

    fn vertex(&mut self, p: Point, anchor: Point, solid: bool, swatch: &Swatch) -> u32 {
        self.points.push(p);
        self.uv.push(swatch.uv(anchor));
        self.solid.push(solid);
        self.anchors.push(anchor);
        self.points.len() as u32 - 1
    }

    fn rim(&mut self, ring: &Ring, grain: f64, swatch: &Swatch, seen: &mut Seen) {
        let n = ring.len();
        let at = |i: usize| vec(ring[i % n]);
        let edge: Vec<[u32; 2]> = (0..n)
            .map(|i| {
                let p = at(i);
                let left = |v: Vec2| Vec2::new(v.y, -v.x);
                let before = left((p - at(i + n - 1)).normalize());
                let after = left((at(i + 1) - p).normalize());
                let out = match before + after {
                    sum if sum.hypot() > 0.01 => sum.normalize(),
                    _ => Vec2::new(-before.y, before.x),
                };
                let miter = (1.0 / out.dot(before).max(0.01)).min(2.5);
                let far = p + out * RIM * grain * miter;
                [
                    self.shared(ring[i], swatch, seen),
                    self.vertex([far.x, far.y], ring[i], false, swatch),
                ]
            })
            .collect();
        for (i, a) in edge.iter().enumerate() {
            let b = edge[(i + 1) % n];
            self.triangles.push([a[0], b[0], b[1]]);
            self.triangles.push([a[0], b[1], a[1]]);
        }
    }
}

type Seen = HashMap<[i64; 2], u32>;

/// Grid lines across `r`, reaching a little past it.
fn grid(r: Rect, cell: f64) -> Vec<Vec<Point>> {
    let lines = |from: f64, to: f64| {
        let first = (from / cell).ceil() as i64;
        let last = (to / cell).floor() as i64;
        (first..=last).map(move |i| i as f64 * cell)
    };
    let down = lines(r.x0, r.x1).map(|x| vec![[x, r.y0 - 1.0], [x, r.y1 + 1.0]]);
    let across = lines(r.y0, r.y1).map(|y| vec![[r.x0 - 1.0, y], [r.x1 + 1.0, y]]);
    down.chain(across).collect()
}

/// Adds a point wherever the ring crosses the grid, and drops points that repeat.
fn cut_ring(ring: &Ring, cell: f64) -> Ring {
    let mut out: Ring = vec![];
    for (i, a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        let mut cuts = vec![0.0];
        for axis in 0..2 {
            let (from, to) = (a[axis], b[axis]);
            if cell > 0.0 && (to - from).abs() > 1e-6 {
                let first = (from.min(to) / cell).ceil() as i64;
                let last = (from.max(to) / cell).floor() as i64;
                cuts.extend((first..=last).map(|k| (k as f64 * cell - from) / (to - from)));
            }
        }
        cuts.sort_by(f64::total_cmp);
        out.extend(
            cuts.iter()
                .map(|t| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]),
        );
    }
    let close = |a: &Point, b: &Point| (vec(*a) - vec(*b)).hypot() < SAME;
    out.dedup_by(|b, a| close(a, b));
    while out.len() > 1 && close(&out[0], &out[out.len() - 1]) {
        out.pop();
    }
    out
}

/// Where a paint lies in the atlas.
#[derive(Clone)]
struct Swatch {
    paint: Paint,
    tint: Rgba,
    /// The area a radial gradient covers.
    bounds: Rect,
    x: usize,
    y: usize,
}

#[derive(Default)]
pub struct Atlas {
    swatches: Vec<Swatch>,
    height: usize,
    plain: usize,
    plain_y: usize,
    tiles: usize,
    tile_y: usize,
}

impl Atlas {
    fn place(&mut self, paint: &Paint, alpha: f64, tint: Rgba, bounds: Rect) -> Swatch {
        let tint = [tint[0], tint[1], tint[2], tint[3] * alpha];
        let radial = matches!(paint, Paint::Radial { .. });
        if let Some(s) = self
            .swatches
            .iter()
            .find(|s| s.paint == *paint && s.tint == tint && (!radial || s.bounds == bounds))
        {
            return s.clone();
        }
        let (x, y) = match paint {
            Paint::Solid(_) => {
                let column = self.plain % (ATLAS_WIDTH / SWATCH);
                if column == 0 {
                    self.plain_y = self.height;
                    self.height += SWATCH;
                }
                self.plain += 1;
                (column * SWATCH, self.plain_y)
            }
            Paint::Linear { .. } => {
                self.height += SWATCH;
                (0, self.height - SWATCH)
            }
            Paint::Radial { .. } => {
                let column = self.tiles % (ATLAS_WIDTH / TILE);
                if column == 0 {
                    self.tile_y = self.height;
                    self.height += TILE;
                }
                self.tiles += 1;
                (column * TILE, self.tile_y)
            }
        };
        let swatch = Swatch {
            paint: paint.clone(),
            tint,
            bounds,
            x,
            y,
        };
        self.swatches.push(swatch.clone());
        swatch
    }

    /// Width, height and RGBA bytes, top row first.
    pub fn pixels(&self) -> (usize, usize, Vec<u8>) {
        let height = self.height.max(1).next_power_of_two();
        let mut out = vec![0; ATLAS_WIDTH * height * 4];
        for s in &self.swatches {
            let (w, h) = match s.paint {
                Paint::Solid(_) => (SWATCH, SWATCH),
                Paint::Linear { .. } => (ATLAS_WIDTH, SWATCH),
                Paint::Radial { .. } => (TILE, TILE),
            };
            for y in 0..h {
                for x in 0..w {
                    let i = ((s.y + y) * ATLAS_WIDTH + s.x + x) * 4;
                    let color = s.color(x, y);
                    for k in 0..4 {
                        out[i + k] = (color[k] * s.tint[k] * 255.0).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
        (ATLAS_WIDTH, height, out)
    }
}

impl Swatch {
    fn color(&self, x: usize, y: usize) -> Rgba {
        // One pixel around a radial gradient repeats its edge, for smooth sampling.
        let inner = (TILE - 3) as f64;
        let part = |i: usize| (i as f64 - 1.0).clamp(0.0, inner) / inner;
        match &self.paint {
            Paint::Solid(color) => *color,
            Paint::Linear { stops, .. } => stop_color(stops, x as f64 / (ATLAS_WIDTH - 1) as f64),
            Paint::Radial {
                center,
                radius,
                round,
                stops,
            } => {
                let px = self.bounds.x0 + part(x) * self.bounds.width();
                let py = self.bounds.y0 + part(y) * self.bounds.height();
                let p = *round * kurbo::Point::new(px, py);
                stop_color(stops, (p.to_vec2() - vec(*center)).hypot() / radius)
            }
        }
    }

    fn uv(&self, p: Point) -> Point {
        let (x, y) = (self.x as f64, self.y as f64);
        let middle = SWATCH as f64 / 2.0;
        match &self.paint {
            Paint::Solid(_) => [x + middle, y + middle],
            Paint::Linear { from, to, .. } => {
                let along = vec(*to) - vec(*from);
                let t = if along == Vec2::ZERO {
                    0.5
                } else {
                    (vec(p) - vec(*from)).dot(along) / along.hypot2()
                };
                [0.5 + t * (ATLAS_WIDTH - 1) as f64, y + middle]
            }
            Paint::Radial { .. } => {
                let inner = (TILE - 3) as f64;
                let b = self.bounds;
                [
                    x + 1.5 + (p[0] - b.x0) / b.width() * inner,
                    y + 1.5 + (p[1] - b.y0) / b.height() * inner,
                ]
            }
        }
    }
}

fn stop_color(stops: &[Stop], t: f64) -> Rgba {
    let i = stops.partition_point(|s| s.0 < t);
    if i == 0 {
        return stops[0].1;
    }
    if i == stops.len() {
        return stops[i - 1].1;
    }
    let (a, b) = (&stops[i - 1], &stops[i]);
    let part = (t - a.0) / (b.0 - a.0).max(1e-6);
    std::array::from_fn(|k| a.1[k] + (b.1[k] - a.1[k]) * part)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triangle_area(m: &Mesh, solid: bool) -> f64 {
        let inside = |t: &&[u32; 3]| !solid || t.iter().all(|i| m.solid[*i as usize]);
        m.triangles
            .iter()
            .filter(inside)
            .map(|t| {
                let [a, b, c] = t.map(|i| vec(m.points[i as usize]));
                (b - a).cross(c - a).abs() / 2.0
            })
            .sum()
    }

    fn square(x: f64, y: f64, side: f64) -> Ring {
        vec![[x, y], [x + side, y], [x + side, y + side], [x, y + side]]
    }

    #[test]
    fn a_hole_stays_open_with_and_without_a_grid() {
        let mut hole = square(10.0, 10.0, 15.0);
        hole.reverse();
        let layer = Layer {
            areas: vec![vec![square(0.0, 0.0, 40.0), hole]],
            paint: Paint::Solid([1.0; 4]),
            alpha: 1.0,
        };
        for cell in [0.0, 10.0] {
            let mut m = Mesh::default();
            m.add(&layer, [1.0; 4], cell, 1.0, &mut Atlas::default());
            assert!((triangle_area(&m, true) - (1600.0 - 225.0)).abs() < 0.01);
            // The rim lies outside the square and inside the hole, 2 units wide.
            let rim = (44.0 * 44.0 - 1600.0) + (225.0 - 11.0 * 11.0);
            assert!((triangle_area(&m, false) - triangle_area(&m, true) - rim).abs() < 0.01);
        }
    }

    #[test]
    fn a_shape_that_touches_a_grid_line_has_no_seam_there() {
        // The notch ends on the line x = 10, between two corners of the cell to the right of it.
        let notch = vec![
            [5.0, 1.0],
            [25.0, 1.0],
            [25.0, 9.0],
            [5.0, 9.0],
            [10.0, 4.0],
        ];
        let layer = Layer {
            areas: vec![vec![notch]],
            paint: Paint::Solid([1.0; 4]),
            alpha: 1.0,
        };
        let mut m = Mesh::default();
        m.add(&layer, [1.0; 4], 10.0, 1.0, &mut Atlas::default());
        let mut sides: HashMap<[u32; 2], u32> = HashMap::new();
        for t in &m.triangles {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *sides.entry([a.min(b), a.max(b)]).or_default() += 1;
            }
        }
        let open = |s: &&[u32; 2]| sides[*s] == 1 && s.iter().all(|i| m.solid[*i as usize]);
        assert_eq!(sides.keys().filter(open).count(), 0);
        assert!((triangle_area(&m, true) - (160.0 - 20.0)).abs() < 0.01);
    }

    #[test]
    fn a_gradient_runs_from_its_first_to_its_last_colour() {
        let (red, blue) = ([1.0, 0.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0]);
        let paint = Paint::Linear {
            from: [0.0, 0.0],
            to: [0.0, 100.0],
            stops: vec![(0.0, red), (1.0, blue)],
        };
        let mut atlas = Atlas::default();
        let bounds = Rect::new(0.0, 0.0, 100.0, 100.0);
        let swatch = atlas.place(&paint, 1.0, [1.0; 4], bounds);
        let (width, _, pixels) = atlas.pixels();
        let at = |y: f64| {
            let [u, v] = swatch.uv([50.0, y]);
            let i = (v as usize * width + u as usize) * 4;
            [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
        };
        assert_eq!(at(0.0), [255, 0, 0, 255]);
        assert_eq!(at(100.0), [0, 0, 255, 255]);
        assert!(at(50.0)[0].abs_diff(128) < 2);
    }

    #[test]
    fn a_ring_gets_a_point_at_every_grid_line_and_none_twice() {
        // Two corners lie on the grid already, and one is written twice.
        let ring = vec![[0.0, 0.0], [25.0, 0.0], [25.0, 0.0], [25.0, 10.0]];
        let wanted = [
            [0.0, 0.0],
            [10.0, 0.0],
            [20.0, 0.0],
            [25.0, 0.0],
            [25.0, 10.0],
            [20.0, 8.0],
            [10.0, 4.0],
        ];
        let got = cut_ring(&ring, 10.0);
        assert_eq!(got.len(), wanted.len(), "{got:?}");
        for (a, b) in got.iter().zip(wanted) {
            assert!((vec(*a) - vec(b)).hypot() < 1e-9, "{got:?}");
        }
        assert_eq!(cut_ring(&ring, 0.0).len(), 3);
    }

    #[test]
    fn the_same_colour_takes_one_place_in_the_atlas() {
        let mut atlas = Atlas::default();
        let bounds = Rect::new(0.0, 0.0, 10.0, 10.0);
        let red = Paint::Solid([1.0, 0.0, 0.0, 1.0]);
        let first = atlas.place(&red, 1.0, [1.0; 4], bounds);
        let again = atlas.place(&red, 1.0, [1.0; 4], bounds);
        let faint = atlas.place(&red, 0.5, [1.0; 4], bounds);
        assert_eq!((first.x, first.y), (again.x, again.y));
        assert_ne!((first.x, first.y), (faint.x, faint.y));
    }

    #[test]
    fn colours_stay_the_same_past_the_ends_of_a_gradient() {
        let stops = [(0.2, [0.0; 4]), (0.6, [1.0; 4])];
        for (t, wanted) in [(-1.0, 0.0), (0.2, 0.0), (0.4, 0.5), (0.6, 1.0), (2.0, 1.0)] {
            assert!((stop_color(&stops, t)[0] - wanted).abs() < 1e-9, "{t}");
        }
    }
}
