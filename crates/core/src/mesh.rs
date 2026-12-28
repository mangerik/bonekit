//! Turns coloured areas into triangles. Colours live in one small picture, the atlas, which the meshes read through
//! their texture coordinates, so every part can share one material.

use std::collections::{HashMap, HashSet};

use earcut::Earcut;
use i_overlay::core::fill_rule::FillRule::NonZero;
use i_overlay::float::slice::FloatSlice;
use kurbo::{Rect, Vec2};

use crate::svg::{Areas, Layer, Paint, Point, Rgba, Ring, Stop, bounds, vec};

/// Width of the rim that fades out for smooth edges, in drawing units.
pub const RIM: f64 = 2.0;
const ATLAS_WIDTH: usize = 256;
/// Side of the square that holds a radial gradient.
const TILE: usize = 128;
/// Side of the square that holds a plain colour, and the height of a straight gradient.
const SWATCH: usize = 3;
/// The smallest sizes that a small atlas tries for a gradient. The graphics card mixes neighbours in few steps, so two
/// pixels are too little for a whole gradient.
const SMALL: usize = 16;
/// How far a gradient may be off in it, in steps of 255, and how far in one of a hundred places: the very middle of a
/// round one is always a little blunt.
const OFF: f64 = 1.5;
const OFF_AT_MOST: f64 = 8.0;
/// Points closer than this are the same point.
const SAME: f64 = 1e-3;

#[derive(Default, Clone)]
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

/// The ring with few points, of which no line lies further than `off` from what it stands for.
pub fn thin(ring: &Ring, off: f64) -> Ring {
    let n = ring.len();
    let at = |i: usize| vec(ring[i % n]);
    let near = |from: usize, to: usize| {
        let (a, way) = (at(from), at(to) - at(from));
        (from + 1..to).all(|i| {
            let p = at(i) - a;
            // Past an end of the line the end counts.
            let along = match way.hypot2() {
                0.0 => 0.0,
                long => (p.dot(way) / long).clamp(0.0, 1.0),
            };
            (p - way * along).hypot() <= off
        })
    };
    let mut out = vec![];
    let mut from = 0;
    while from < n {
        out.push(ring[from]);
        let far = (from + 1..=n).take_while(|to| near(from, *to)).last();
        from = far.unwrap_or(from + 1);
    }
    out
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
    /// Pixels it takes.
    size: [usize; 2],
}

pub struct Atlas {
    swatches: Vec<Swatch>,
    width: usize,
    height: usize,
    /// Rows of equal swatches: their size, how far the row is filled, and where it lies.
    rows: Vec<([usize; 2], usize, usize)>,
    /// Holds each radial gradient in no more pixels than it needs, and has no empty rows.
    small: bool,
}

impl Default for Atlas {
    fn default() -> Self {
        Atlas {
            swatches: vec![],
            width: ATLAS_WIDTH,
            height: 0,
            rows: vec![],
            small: false,
        }
    }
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
        let mut swatch = Swatch {
            paint: paint.clone(),
            tint,
            bounds,
            x: 0,
            y: 0,
            size: match paint {
                Paint::Solid(_) => [SWATCH; 2],
                Paint::Linear { .. } => [self.width, SWATCH],
                Paint::Radial { .. } => [TILE; 2],
            },
        };
        if self.small && radial {
            swatch.shrink();
        }
        let [w, h] = swatch.size;
        let row = self
            .rows
            .iter()
            .position(|(size, filled, _)| *size == swatch.size && filled + w <= self.width);
        let row = row.unwrap_or_else(|| {
            self.rows.push((swatch.size, 0, self.height));
            self.height += h;
            self.rows.len() - 1
        });
        let (_, filled, y) = &mut self.rows[row];
        (swatch.x, swatch.y) = (*filled, *y);
        *filled += w;
        self.swatches.push(swatch.clone());
        swatch
    }

    /// An empty one that is only as wide as these colours need it.
    pub fn small(mut self) -> Atlas {
        let mut least = SMALL;
        for s in &mut self.swatches {
            if let Paint::Radial { .. } = s.paint {
                s.shrink();
                least = least.max(s.size[0]);
            }
        }
        let lines = |s: &&Swatch| matches!(s.paint, Paint::Linear { .. });
        let lines: Vec<&Swatch> = self.swatches.iter().filter(lines).collect();
        // Straight gradients reach from edge to edge, because what lies past their ends takes the colour of the edge.
        let fits = |w: &usize| lines.iter().all(|s| s.holds([*w, SWATCH]));
        Atlas {
            width: (least..ATLAS_WIDTH).find(fits).unwrap_or(ATLAS_WIDTH),
            small: true,
            ..Atlas::default()
        }
    }

    /// Width, height and RGBA bytes, top row first.
    pub fn pixels(&self) -> (usize, usize, Vec<u8>) {
        let height = match self.small {
            true => self.height.max(1),
            false => self.height.max(1).next_power_of_two(),
        };
        let mut out = vec![0; self.width * height * 4];
        for s in &self.swatches {
            let [w, h] = s.size;
            for y in 0..h {
                for x in 0..w {
                    let i = ((s.y + y) * self.width + s.x + x) * 4;
                    let color = s.color(x, y);
                    for k in 0..4 {
                        out[i + k] = (color[k] * s.tint[k] * 255.0).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
        (self.width, height, out)
    }
}

impl Swatch {
    fn color(&self, x: usize, y: usize) -> Rgba {
        self.color_at(self.size, x as f64, y as f64)
    }

    /// The colour of a place between the pixels too, if the swatch had this size.
    fn color_at(&self, size: [usize; 2], x: f64, y: f64) -> Rgba {
        // One pixel around a radial gradient repeats its edge, for smooth sampling.
        let part = |at: f64, i: usize| {
            let inner = (size[i] - 3) as f64;
            (at - 1.0).clamp(0.0, inner) / inner
        };
        match &self.paint {
            Paint::Solid(color) => *color,
            Paint::Linear { stops, .. } => stop_color(stops, x / (size[0] - 1) as f64),
            Paint::Radial {
                center,
                radius,
                round,
                stops,
            } => {
                let px = self.bounds.x0 + part(x, 0) * self.bounds.width();
                let py = self.bounds.y0 + part(y, 1) * self.bounds.height();
                let p = *round * kurbo::Point::new(px, py);
                stop_color(stops, (p.to_vec2() - vec(*center)).hypot() / radius)
            }
        }
    }

    /// Whether the gradient still looks the same when the graphics card mixes it from so many pixels.
    fn holds(&self, size: [usize; 2]) -> bool {
        const PARTS: usize = 4;
        let flat = matches!(self.paint, Paint::Linear { .. });
        let rows = if flat { 1 } else { size[1] - 1 };
        // How strongly a colour is seen counts too: one that is nearly clear may be any.
        let seen = |c: Rgba| [c[0] * c[3], c[1] * c[3], c[2] * c[3], c[3]];
        let places = [(size[0] - 1) * PARTS, rows * PARTS];
        let mut left = places[0] * places[1] / 100;
        (0..places[1]).all(|j| {
            (0..places[0]).all(|i| {
                let [x, y] = [i, j].map(|n| n / PARTS);
                let [fx, fy] = [i, j].map(|n| (n % PARTS) as f64 / PARTS as f64);
                let at =
                    |dx: usize, dy: usize| self.color_at(size, (x + dx) as f64, (y + dy) as f64);
                let [a, b, c, d] = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
                let mixed: Rgba = std::array::from_fn(|k| {
                    let above = a[k] + (b[k] - a[k]) * fx;
                    above + (c[k] + (d[k] - c[k]) * fx - above) * fy
                });
                let right = self.color_at(size, x as f64 + fx, y as f64 + fy);
                let off = seen(mixed).into_iter().zip(seen(right));
                let off = off.map(|(a, b)| (a - b).abs() * 255.0);
                let off = off.fold(0.0, f64::max);
                if off > OFF && left > 0 && off <= OFF_AT_MOST {
                    left -= 1;
                    return true;
                }
                off <= OFF
            })
        })
    }

    /// Takes the smallest size that still holds the gradient.
    fn shrink(&mut self) {
        let sizes = [
            SMALL,
            SMALL * 3 / 2,
            SMALL * 2,
            SMALL * 3,
            SMALL * 4,
            SMALL * 6,
        ];
        let fits = sizes.into_iter().find(|n| self.holds([*n; 2]));
        self.size = [fits.unwrap_or(TILE); 2];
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
                [0.5 + t * (self.size[0] - 1) as f64, y + middle]
            }
            Paint::Radial { .. } => {
                let inner = (self.size[0] - 3) as f64;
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

    #[test]
    fn a_ring_with_few_points_stays_where_it_was() {
        let circle: Ring = (0..400)
            .map(|i| f64::from(i) * std::f64::consts::TAU / 400.0)
            .map(|a| [100.0 * libm::cos(a), 100.0 * libm::sin(a)])
            .collect();
        let few = thin(&circle, 0.1);
        assert!((60..90).contains(&few.len()), "{}", few.len());
        // Every line runs inside, by no more than what is allowed.
        for (i, a) in few.iter().enumerate() {
            let b = few[(i + 1) % few.len()];
            let middle = vec([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]).hypot();
            assert!((99.89..=100.0).contains(&middle), "{middle}");
        }
        // Corners are kept, and what lies on a straight side is not.
        let mut wide = square(0.0, 0.0, 10.0);
        wide.insert(1, [5.0, 0.0]);
        assert_eq!(thin(&wide, 0.01), square(0.0, 0.0, 10.0));
    }

    #[test]
    fn a_small_atlas_is_as_large_as_its_colours_need() {
        let stops = |to: f64| vec![(0.0, [1.0, 0.0, 0.0, 1.0]), (1.0, [1.0, to, to, 1.0])];
        let bounds = Rect::new(0.0, 0.0, 100.0, 100.0);
        let ball = |to: f64| Paint::Radial {
            center: [50.0, 50.0],
            radius: 50.0,
            round: kurbo::Affine::IDENTITY,
            stops: stops(to),
        };
        let plain = Paint::Solid([0.0, 0.0, 1.0, 1.0]);
        let mut sizes = vec![];
        for to in [0.05, 1.0] {
            let mut trial = Atlas::default();
            trial.place(&plain, 1.0, [1.0; 4], bounds);
            trial.place(&ball(to), 1.0, [1.0; 4], bounds);
            let mut atlas = trial.small();
            let blue = atlas.place(&plain, 1.0, [1.0; 4], bounds);
            let round = atlas.place(&ball(to), 1.0, [1.0; 4], bounds);
            let (width, height, pixels) = atlas.pixels();
            sizes.push(width * height);
            assert_eq!(pixels.len(), width * height * 4);
            let at = |s: &Swatch, p: Point| {
                let [u, v] = s.uv(p);
                let i = (v as usize * width + u as usize) * 4;
                [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
            };
            assert_eq!(at(&blue, [9.0, 9.0]), [0, 0, 255, 255]);
            assert!(at(&round, [50.0, 50.0])[1] < 20);
            let edge = at(&round, [99.9, 50.0])[1];
            assert!(edge.abs_diff((255.0 * to) as u8) < 8, "{edge}");
        }
        // A character takes 256 x 256 for the same two. A strong gradient needs more pixels than a faint one.
        assert!(sizes[0] < 400 && sizes[1] < 128 * 132, "{sizes:?}");
    }
}
