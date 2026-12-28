//! A picture as shapes: its flat colours become paths that lie on each other, so that a character can begin as the
//! picture that somebody gave, and not as a drawing after it.

use std::fmt::Write;

use kurbo::{BezPath, CubicBez, ParamCurve, ParamCurveNearest, Point, Shape, Vec2};

/// Px of the longer side while it is traced. A small picture is made larger, so that its soft edges give smooth lines.
const WORK: f64 = 960.0;
/// How different two colours have to be to stay two, in Oklab.
const APART: f32 = 0.055;
const MOST_COLOURS: usize = 28;
/// Units of the drawing: how high and wide the figure becomes, and where it stands.
const HIGH: f64 = 640.0;
const WIDE: f64 = 700.0;
const EDGE: f64 = 40.0;
const GROUND: f64 = 700.0;
/// More is no flat picture, and nobody can cut it into parts by hand.
const MOST_SHAPES: usize = 260;

/// Px of a picture that are read at most.
pub const MOST_PIXELS: usize = 40_000_000;

type Lab = [f32; 3];

/// A picture, four bytes for each pixel.
pub struct Pixels<'a> {
    pub size: [usize; 2],
    pub rgba: &'a [u8],
}

pub struct Traced {
    /// The whole text of drawing.svg. Its one part is `figure`.
    pub drawing: String,
    /// The same shapes and nothing else, for somebody who goes on with them by hand.
    pub plain: String,
    pub shapes: usize,
    /// Left, top, right and bottom of the figure in it.
    pub bounds: [f64; 4],
    /// The darkest colour of some size, which is the outline if there is one.
    pub ink: String,
}

/// The picture on the grid on which it is traced.
struct Grid {
    wide: usize,
    high: usize,
    /// Work px for each px of the picture.
    k: f64,
    colour: Vec<Lab>,
    /// No figure here: it is see-through, or paper that reaches the edge.
    paper: Vec<bool>,
}

impl Grid {
    fn around(&self, i: usize) -> impl Iterator<Item = usize> + use<> {
        let (x, y, w, h) = (i % self.wide, i / self.wide, self.wide, self.high);
        let all = [
            (x > 0).then(|| i - 1),
            (x + 1 < w).then_some(i + 1),
            (y > 0).then(|| i - w),
            (y + 1 < h).then_some(i + w),
        ];
        all.into_iter().flatten()
    }
}

pub fn trace(picture: &Pixels) -> Result<Traced, String> {
    let [w, h] = picture.size;
    if w < 48 || h < 48 {
        return Err("it is too small: at least 48 px each way are needed".into());
    }
    let grid = enlarge(picture)?;
    let palette = palette(&grid);
    if palette.is_empty() {
        return Err("nothing but its background was found in it".into());
    }
    let labels = tidy(&grid, label(&grid, &palette), &palette);
    draw(&grid, &labels, &palette)
}

/// Which px of a picture belong to the figure in it, and not to its background.
pub fn figure(picture: &Pixels) -> Result<Vec<bool>, String> {
    let [w, h] = picture.size;
    let grid = enlarge(picture)?;
    let on = |n: usize, most: usize| (((n as f64 + 0.5) * grid.k) as usize).min(most - 1);
    let of = |i: usize| on(i / w, grid.high) * grid.wide + on(i % w, grid.wide);
    Ok((0..w * h).map(|i| !grid.paper[of(i)]).collect())
}

/// Whether somebody would call two colours the same at a glance.
pub fn looks_alike(a: [u8; 3], b: [u8; 3]) -> bool {
    far(lab(a.map(f32::from)), lab(b.map(f32::from))) < 0.13
}

// Colours

fn lab(rgb: [f32; 3]) -> Lab {
    let [r, g, b] = rgb.map(|c| match c / 255.0 {
        c if c <= 0.04045 => c / 12.92,
        c => libm::powf((c + 0.055) / 1.055, 2.4),
    });
    let l = libm::cbrtf(0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b);
    let m = libm::cbrtf(0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b);
    let s = libm::cbrtf(0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b);
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

fn hex([l, a, b]: Lab) -> String {
    let cube = |v: f32| v * v * v;
    let l_ = cube(l + 0.396_337_78 * a + 0.215_803_76 * b);
    let m_ = cube(l - 0.105_561_346 * a - 0.063_854_17 * b);
    let s_ = cube(l - 0.089_484_18 * a - 1.291_485_5 * b);
    let rgb = [
        4.076_741_7 * l_ - 3.307_711_6 * m_ + 0.230_969_94 * s_,
        -1.268_438 * l_ + 2.609_757_4 * m_ - 0.341_319_38 * s_,
        -0.004_196_086_3 * l_ - 0.703_418_6 * m_ + 1.707_614_7 * s_,
    ];
    let [r, g, b] = rgb.map(|c| {
        let c = match c {
            c if c <= 0.003_130_8 => c * 12.92,
            c => 1.055 * libm::powf(c, 1.0 / 2.4) - 0.055,
        };
        (c.clamp(0.0, 1.0) * 255.0).round() as u8
    });
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Oklab, but nobody tells two colours apart that are nearly black.
fn far(a: Lab, b: Lab) -> f32 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let light = ((a[0] + b[0]) / 0.7).clamp(0.45, 1.0);
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() * light
}

fn nearest(colour: Lab, among: impl Iterator<Item = (usize, Lab)>) -> Option<(usize, f32)> {
    let all = among.map(|(i, c)| (i, far(colour, c)));
    all.min_by(|a, b| a.1.total_cmp(&b.1))
}

// The picture

fn enlarge(p: &Pixels) -> Result<Grid, String> {
    let [w, h] = p.size;
    if w == 0 || h == 0 || p.rgba.len() != w * h * 4 {
        return Err("it is empty".into());
    }
    let k = WORK / w.max(h) as f64;
    let [wide, high] = [w, h].map(|n| ((n as f64 * k).round() as usize).max(1));
    let clear = p
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|c| c[3] < 128)
        .count();
    let has_holes = clear * 50 > w * h;
    // Each work px is the mean of what lies below it, or, of a picture that is made larger, lies between its neighbours.
    let reach = (0.5 / k).max(0.5);
    let weights = |to: usize, size: usize| {
        let at = (to as f64 + 0.5) / k - 0.5;
        let (from, to) = ((at - reach).ceil().max(0.0), (at + reach).floor());
        let last = size - 1;
        match k < 1.0 {
            true => (from as usize..=(to.max(from) as usize).min(last))
                .map(|i| (i, 1.0))
                .collect::<Vec<_>>(),
            false => {
                let (low, part) = (at.floor(), at - at.floor());
                let i = |n: f64| (n.max(0.0) as usize).min(last);
                vec![(i(low), 1.0 - part), (i(low + 1.0), part)]
            }
        }
    };
    let columns: Vec<_> = (0..wide).map(|x| weights(x, w)).collect();
    let mut colour = Vec::with_capacity(wide * high);
    let mut paper = Vec::with_capacity(wide * high);
    for y in 0..high {
        let rows = weights(y, h);
        for column in &columns {
            let (mut sum, mut solid, mut all) = ([0.0; 3], 0.0, 0.0);
            for (y, a) in &rows {
                for (x, b) in column {
                    let c = &p.rgba[(y * w + x) * 4..][..4];
                    let opaque = f64::from(c[3]) / 255.0;
                    all += a * b;
                    solid += a * b * opaque;
                    for (sum, c) in sum.iter_mut().zip(c) {
                        *sum += f64::from(*c) * a * b * opaque;
                    }
                }
            }
            colour.push(lab(sum.map(|s| (s / f64::max(solid, 1e-9)) as f32)));
            paper.push(has_holes && solid < all * 0.5);
        }
    }
    let mut grid = Grid {
        wide,
        high,
        k,
        colour,
        paper,
    };
    (0..2).for_each(|_| calm(&mut grid));
    if !has_holes {
        find_paper(&mut grid)?;
    }
    Ok(grid)
}

/// Takes out the noise of a JPEG and keeps every edge: each px becomes the mean of those around it that look like it.
fn calm(g: &mut Grid) {
    let step = (g.k * 0.6).round().max(1.0) as i64;
    let (w, h) = (g.wide as i64, g.high as i64);
    let mean = |i: usize| {
        let (x, y, own) = (i as i64 % w, i as i64 / w, g.colour[i]);
        let (mut sum, mut all) = (own.map(|v| v * 1.5), 1.5);
        for (dx, dy) in (-2..=2).flat_map(|dy| (-2..=2).map(move |dx| (dx * step, dy * step))) {
            let (x, y) = (x + dx, y + dy);
            if x >= 0 && y >= 0 && x < w && y < h {
                let other = g.colour[(y * w + x) as usize];
                let weight = (1.0 - far(own, other) / 0.06).max(0.0);
                sum.iter_mut()
                    .zip(other)
                    .for_each(|(s, v)| *s += v * weight);
                all += weight;
            }
        }
        sum.map(|s| s / all)
    };
    g.colour = (0..g.colour.len()).map(mean).collect();
}

/// Paper is what has the colour of the edge and reaches it.
fn find_paper(g: &mut Grid) -> Result<(), String> {
    let (w, h) = (g.wide, g.high);
    let edge: Vec<usize> = (0..w * h)
        .filter(|i| i % w == 0 || i % w == w - 1 || i / w == 0 || i / w == h - 1)
        .collect();
    let near = |a: usize, b: Lab| far(g.colour[a], b) < 0.07;
    let some = edge.iter().step_by(1 + edge.len() / 60);
    let counted = some.map(|i| {
        let like = edge.iter().filter(|j| near(**j, g.colour[*i])).count();
        (like, *i)
    });
    let (most, usual) = counted.max().expect("a picture has an edge");
    if most * 10 < edge.len() * 6 {
        return Err("it has no plain background around the figure".into());
    }
    let usual = g.colour[usual];
    let mut next: Vec<usize> = edge.into_iter().filter(|i| near(*i, usual)).collect();
    let mut paper = vec![false; w * h];
    next.iter().for_each(|i| paper[*i] = true);
    while let Some(i) = next.pop() {
        for j in g.around(i) {
            if !paper[j] && near(j, usual) {
                paper[j] = true;
                next.push(j);
            }
        }
    }
    // Around the figure lies a seam that is neither paper nor outline.
    let mut seam: Vec<usize> = (0..w * h).filter(|i| paper[*i]).collect();
    for _ in 0..(g.k * 1.5).ceil() as usize {
        let mut next = vec![];
        for i in seam {
            for j in g.around(i) {
                if !paper[j] && far(g.colour[j], usual) < 0.17 {
                    paper[j] = true;
                    next.push(j);
                }
            }
        }
        seam = next;
    }
    g.paper = paper;
    Ok(())
}

/// Whether a px is only the soft edge between two others.
fn is_between(g: &Grid, i: usize) -> bool {
    let (x, y) = ((i % g.wide) as i64, (i / g.wide) as i64);
    let step = (g.k * 1.2).round().max(1.0) as i64;
    let at = |dx: i64, dy: i64| {
        let (x, y) = (x + dx * step, y + dy * step);
        let inside = x >= 0 && y >= 0 && x < g.wide as i64 && y < g.high as i64;
        inside.then(|| g.colour[y as usize * g.wide + x as usize])
    };
    let own = g.colour[i];
    [(1, 0), (0, 1), (1, 1), (1, -1)]
        .into_iter()
        .any(|(dx, dy)| {
            let (Some(a), Some(b)) = (at(-dx, -dy), at(dx, dy)) else {
                return false;
            };
            let whole = far(a, b);
            whole > 0.09
                && far(a, own).min(far(b, own)) > whole * 0.12
                && far(a, own).max(far(b, own)) < whole
        })
}

/// The colours that cover something, the most used first.
fn palette(g: &Grid) -> Vec<Lab> {
    let mut bins = std::collections::BTreeMap::<[i32; 3], ([f64; 3], usize)>::new();
    let mut solid = vec![];
    for i in (0..g.colour.len()).filter(|i| !g.paper[*i]) {
        if !is_between(g, i) {
            solid.push(i);
            let c = g.colour[i];
            let bin = bins
                .entry(c.map(|v| (v * 40.0).floor() as i32))
                .or_default();
            for (sum, v) in bin.0.iter_mut().zip(c) {
                *sum += f64::from(v);
            }
            bin.1 += 1;
        }
    }
    let mut bins: Vec<(Lab, usize)> = bins
        .into_values()
        .map(|(sum, n)| (sum.map(|s| (s / n as f64) as f32), n))
        .collect();
    bins.sort_by_key(|b| std::cmp::Reverse(b.1));
    // One after the other the colour that is missing most: much of it, or little that is like nothing else.
    let mut out: Vec<Lab> = bins.first().map(|b| b.0).into_iter().collect();
    while out.len() < MOST_COLOURS {
        let missing = |b: &(Lab, usize)| {
            let near = nearest(b.0, out.iter().copied().enumerate()).map_or(0.0, |n| n.1);
            let like = bins.iter().filter(|o| far(o.0, b.0) < APART).map(|o| o.1);
            let much = like.sum::<usize>() as f32 / solid.len() as f32;
            let counts = near > APART && much > 0.0008;
            (if counts { much * near * near } else { 0.0 }, b.0)
        };
        let most = bins.iter().map(missing).max_by(|a, b| a.0.total_cmp(&b.0));
        match most {
            Some((much, colour)) if much > 0.0 => out.push(colour),
            _ => break,
        }
    }
    for _ in 0..6 {
        let mut sums = vec![([0.0f64; 3], 0.0f64); out.len()];
        for (colour, n) in &bins {
            if let Some((i, _)) = nearest(*colour, out.iter().copied().enumerate()) {
                for (sum, v) in sums[i].0.iter_mut().zip(colour) {
                    *sum += f64::from(*v) * *n as f64;
                }
                sums[i].1 += *n as f64;
            }
        }
        for (c, (sum, n)) in out.iter_mut().zip(sums) {
            if n > 0.0 {
                *c = sum.map(|s| (s / n) as f32);
            }
        }
    }
    // Two may have moved together meanwhile. The one that was found first covers more.
    let mut apart: Vec<Lab> = vec![];
    for colour in out {
        if apart.iter().all(|c| far(*c, colour) > APART * 0.8) {
            apart.push(colour);
        }
    }
    apart
}

/// The number of a colour for every px, or `palette.len()` for paper. A soft edge goes to one of its two sides, and never
/// to a third colour that happens to lie between them.
fn label(g: &Grid, palette: &[Lab]) -> Vec<usize> {
    let paper = palette.len();
    let none = usize::MAX;
    let mut out: Vec<usize> = (0..g.colour.len())
        .map(|i| match g.paper[i] {
            true => paper,
            false if is_between(g, i) => none,
            false => {
                nearest(g.colour[i], palette.iter().copied().enumerate())
                    .expect("there is a colour")
                    .0
            }
        })
        .collect();
    let reach = (g.k * 2.2).round().max(2.0) as i64;
    let solid = out.clone();
    let (w, h) = (g.wide as i64, g.high as i64);
    // The mean colour of the paper beside it is near enough to its own.
    let sheet = (0..g.colour.len()).find(|i| g.paper[*i]);
    let of = |n: usize| match n == paper {
        true => g.colour[sheet.expect("there is paper")],
        false => palette[n],
    };
    for i in 0..out.len() {
        if out[i] != none {
            continue;
        }
        let (x, y) = (i as i64 % w, i as i64 / w);
        let mut near = vec![];
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                let (x, y) = (x + dx, y + dy);
                if dx * dx + dy * dy <= reach * reach && x >= 0 && y >= 0 && x < w && y < h {
                    let n = solid[(y * w + x) as usize];
                    if n != none && !near.contains(&n) {
                        near.push(n);
                    }
                }
            }
        }
        let own = g.colour[i];
        let found = nearest(own, near.into_iter().map(|n| (n, of(n))));
        let any = || nearest(own, palette.iter().copied().enumerate());
        out[i] = found.or_else(any).expect("there is a colour").0;
    }
    out
}

/// Connected px of one label: the number of the piece for every px, and the px of every piece.
fn pieces(g: &Grid, labels: &[usize]) -> (Vec<usize>, Vec<Vec<usize>>) {
    let mut of = vec![usize::MAX; labels.len()];
    let mut all = vec![];
    for start in 0..labels.len() {
        if of[start] != usize::MAX {
            continue;
        }
        let mut piece = vec![start];
        of[start] = all.len();
        let mut done = 0;
        while let Some(i) = piece.get(done).copied() {
            done += 1;
            for j in g.around(i) {
                if of[j] == usize::MAX && labels[j] == labels[start] {
                    of[j] = all.len();
                    piece.push(j);
                }
            }
        }
        all.push(piece);
    }
    (of, all)
}

/// Gives specks, and slivers that hardly differ from what is beside them, to their neighbour.
fn tidy(g: &Grid, mut labels: Vec<usize>, palette: &[Lab]) -> Vec<usize> {
    let paper = palette.len();
    let speck = (g.k * g.k * 5.0).max(labels.len() as f64 / 12_000.0) as usize;
    for _ in 0..4 {
        let (of, mut all) = pieces(g, &labels);
        let mut changed = false;
        let mut numbers: Vec<usize> = (0..all.len()).collect();
        numbers.sort_by_key(|n| all[*n].len());
        for n in numbers {
            let own = labels[all[n][0]];
            if own == paper && all[n].len() > speck {
                continue;
            }
            let mut beside = std::collections::BTreeMap::<usize, usize>::new();
            for i in &all[n] {
                for j in g.around(*i).filter(|j| of[*j] != n) {
                    *beside.entry(labels[j]).or_default() += 1;
                }
            }
            let most = |paper_too: bool| {
                let others = beside
                    .iter()
                    .filter(|b| *b.0 != own && (paper_too || *b.0 != paper));
                others.max_by_key(|b| b.1).map(|b| *b.0)
            };
            // The tip and the rim of an outline are paler than the rest of it, and mostly surrounded by paper.
            let rim: usize = beside.values().sum();
            let little = all[n].len() < speck * 8 || (all[n].len() as f64) < rim as f64 * g.k * 1.1;
            let like = |to: &usize| own != paper && far(palette[own], palette[*to]) < 0.1;
            let alike = most(false).filter(|to| little && like(to));
            let speck = all[n].len() < speck;
            if let Some(to) = alike.or_else(|| most(true).filter(|_| speck)) {
                std::mem::take(&mut all[n])
                    .into_iter()
                    .for_each(|i| labels[i] = to);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    labels
}

// The shapes

/// The px of a piece with all that it encloses but paper, and its outlines.
struct Layer {
    colour: usize,
    px: Vec<usize>,
}

fn draw(g: &Grid, labels: &[usize], palette: &[Lab]) -> Result<Traced, String> {
    let paper = palette.len();
    let (_, all) = pieces(g, labels);
    let figures = all.into_iter().filter(|p| labels[p[0]] != paper);
    let covered = |c: usize| labels.iter().filter(|l| **l == c).count() * 50 > labels.len();
    let ink = (0..paper).filter(|c| covered(*c));
    let ink = ink.min_by(|a, b| palette[*a][0].total_cmp(&palette[*b][0]));
    let ink = ink.unwrap_or(0);
    let mut layers: Vec<Layer> = figures
        .map(|px| Layer {
            colour: labels[px[0]],
            px: filled(g, labels, paper, px),
        })
        .collect();
    if layers.len() > MOST_SHAPES {
        return Err(format!(
            "it falls into {} shapes, as photos and painted pictures do",
            layers.len()
        ));
    }
    // What encloses comes before what it encloses.
    layers.sort_by_key(|l| std::cmp::Reverse(l.px.len()));
    let mut order = vec![0; labels.len()];
    for (n, layer) in layers.iter().enumerate() {
        layer.px.iter().for_each(|i| order[*i] = n + 1);
    }
    let whole = (0..labels.len()).filter(|i| labels[*i] != paper);
    let (mut low, mut top) = ([usize::MAX; 2], [0; 2]);
    for i in whole {
        for (n, v) in [i % g.wide, i / g.wide].into_iter().enumerate() {
            low[n] = low[n].min(v);
            top[n] = top[n].max(v + 1);
        }
    }
    let size = [0, 1].map(|n| (top[n] - low[n]) as f64);
    let k = (HIGH / size[1]).min(WIDE / size[0]);
    let place = |p: Point| {
        Point::new(
            EDGE + (p.x - low[0] as f64) * k,
            GROUND - (top[1] as f64 - p.y) * k,
        )
    };
    let (mut shapes, mut list) = (String::new(), String::new());
    let mut mask = vec![false; labels.len()];
    for (n, layer) in layers.iter().enumerate() {
        // A little below what lies on it, so that no gap opens between two smooth lines.
        let mut px = layer.px.clone();
        px.iter().for_each(|i| mask[*i] = true);
        let mut from = 0;
        for _ in 0..3 {
            for at in from..std::mem::replace(&mut from, px.len()) {
                for j in g.around(px[at]) {
                    if !mask[j] && order[j] > n + 1 {
                        mask[j] = true;
                        px.push(j);
                    }
                }
            }
        }
        let mut path = BezPath::new();
        for ring in rings(g, &mask, &px) {
            path.extend(smooth(&ring, g.k.max(1.0)).iter());
        }
        px.iter().for_each(|i| mask[*i] = false);
        let d = written(&path, place);
        if d.is_empty() {
            continue;
        }
        let b = path.bounding_box();
        let (a, b) = (place(b.origin()), place(Point::new(b.x1, b.y1)));
        let colour = hex(palette[layer.colour]);
        let _ = writeln!(
            list,
            "  t{} {colour} x {:.0} to {:.0}, y {:.0} to {:.0}",
            n + 1,
            a.x,
            b.x,
            a.y,
            b.y
        );
        let _ = writeln!(
            shapes,
            "<path id=\"t{}\" fill=\"{colour}\" d=\"{d}\"/>",
            n + 1
        );
    }
    let bounds = [EDGE, GROUND - size[1] * k, EDGE + size[0] * k, GROUND];
    let wide = (bounds[2] + EDGE).ceil();
    let drawing = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {wide} 720\" width=\"{wide}\" height=\"720\">\n\
         <!--\n  picture.png, traced. The ground is y=700. The shapes lie at the end of the file in the group `picture`, t1 at the\n\
         \x20 back and each one after it on top; there is no need to read their paths. `figure` is all of them in one part.\n\
         \x20 `bonekit guide picture` says how it is cut into parts that move. The shapes and where they are:\n{list}-->\n\
         <g id=\"figure\"><use href=\"#picture\"/></g>\n\n\
         <defs>\n<g id=\"picture\">\n{shapes}</g>\n</defs>\n</svg>\n"
    );
    let plain = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {wide} 720\" width=\"{wide}\" height=\"720\">\n\
         <g id=\"picture\">\n{shapes}</g>\n</svg>\n"
    );
    Ok(Traced {
        drawing,
        plain,
        shapes: layers.len(),
        bounds,
        ink: hex(palette[ink]),
    })
}

/// The path as text, each point counted from the one before, which is a third shorter. Tenths of a unit are enough.
fn written(path: &BezPath, place: impl Fn(Point) -> Point) -> String {
    let mut d = String::new();
    let mut last = [0i64; 2];
    let mut start = last;
    for el in path.elements() {
        use kurbo::PathEl::*;
        let (letter, points) = match *el {
            MoveTo(a) => ("m", vec![a]),
            LineTo(a) => ("l", vec![a]),
            QuadTo(a, b) => ("q", vec![a, b]),
            CurveTo(a, b, c) => ("c", vec![a, b, c]),
            ClosePath => {
                d += "z";
                last = start;
                continue;
            }
        };
        d += letter;
        let points: Vec<[i64; 2]> = points
            .into_iter()
            .map(&place)
            .map(|p| [p.x, p.y].map(|n| (n * 10.0).round() as i64))
            .collect();
        for (i, n) in points
            .iter()
            .flat_map(|p| [p[0] - last[0], p[1] - last[1]])
            .enumerate()
        {
            if i > 0 && n >= 0 {
                d += " ";
            }
            let _ = write!(d, "{}", n as f64 / 10.0);
        }
        last = points[points.len() - 1];
        if letter == "m" {
            start = last;
        }
    }
    d
}

/// A piece with what it encloses. Paper that it encloses stays a hole.
fn filled(g: &Grid, labels: &[usize], paper: usize, mut px: Vec<usize>) -> Vec<usize> {
    let (mut low, mut top) = ([usize::MAX; 2], [0; 2]);
    for i in &px {
        for (n, v) in [i % g.wide, i / g.wide].into_iter().enumerate() {
            low[n] = low[n].min(v);
            top[n] = top[n].max(v);
        }
    }
    // One px more on each side, from which the outside is reached.
    let (w, h) = (top[0] - low[0] + 3, top[1] - low[1] + 3);
    let mut seen = vec![false; w * h];
    for i in &px {
        seen[(i / g.wide - low[1] + 1) * w + i % g.wide - low[0] + 1] = true;
    }
    let mut next = vec![0];
    seen[0] = true;
    while let Some(i) = next.pop() {
        let (x, y) = (i % w, i / w);
        let around = [
            (x > 0).then(|| i - 1),
            (x + 1 < w).then_some(i + 1),
            (y > 0).then(|| i - w),
            (y + 1 < h).then_some(i + w),
        ];
        for j in around.into_iter().flatten() {
            if !std::mem::replace(&mut seen[j], true) {
                next.push(j);
            }
        }
    }
    for i in (0..w * h).filter(|i| !seen[*i]) {
        let own = (i / w + low[1] - 1) * g.wide + i % w + low[0] - 1;
        if labels[own] != paper {
            px.push(own);
        }
    }
    px
}

/// The outlines of a mask, corner by corner, the mask always on the right.
fn rings(g: &Grid, mask: &[bool], px: &[usize]) -> Vec<Vec<Point>> {
    let (w, h) = (g.wide as i64, g.high as i64);
    let set = |x: i64, y: i64| x >= 0 && y >= 0 && x < w && y < h && mask[(y * w + x) as usize];
    // From a corner, the directions in which an edge leaves it.
    let mut edges = std::collections::BTreeMap::<(i64, i64), Vec<(i64, i64)>>::new();
    for i in px {
        let (x, y) = (*i as i64 % w, *i as i64 / w);
        for (beside, from, way) in [
            ((x, y - 1), (x, y), (1, 0)),
            ((x + 1, y), (x + 1, y), (0, 1)),
            ((x, y + 1), (x + 1, y + 1), (-1, 0)),
            ((x - 1, y), (x, y + 1), (0, -1)),
        ] {
            if !set(beside.0, beside.1) {
                edges.entry(from).or_default().push(way);
            }
        }
    }
    let mut out = vec![];
    while let Some((start, ways)) = edges.first_key_value() {
        let (start, mut way) = (*start, ways[0]);
        let (mut at, mut ring) = (start, vec![]);
        loop {
            let ways = edges.get_mut(&at).expect("an outline is closed");
            // Where two px touch at a corner, turn right: each keeps its own outline.
            let right = (-way.1, way.0);
            let n = ways.iter().position(|v| *v == right).unwrap_or(0);
            way = ways.swap_remove(n);
            if ways.is_empty() {
                edges.remove(&at);
            }
            ring.push(Point::new(
                at.0 as f64 + way.0 as f64 * 0.5,
                at.1 as f64 + way.1 as f64 * 0.5,
            ));
            at = (at.0 + way.0, at.1 + way.1);
            if at == start {
                break;
            }
        }
        out.push(ring);
    }
    out
}

/// A smooth line through the steps of an outline. `k` is how large one px of the picture is in it.
fn smooth(ring: &[Point], k: f64) -> BezPath {
    let n = ring.len();
    let at = |i: i64| ring[i.rem_euclid(n as i64) as usize];
    let mean = |i: i64, reach: i64| {
        let sum: Vec2 = (-reach..=reach)
            .map(|d| at(i + d).to_vec2() * (reach + 1 - d.abs()) as f64)
            .sum();
        (sum / ((reach + 1) * (reach + 1)) as f64).to_point()
    };
    if n < 16 {
        let mut path = BezPath::new();
        path.move_to(at(0));
        (1..n as i64).for_each(|i| path.line_to(at(i)));
        path.close_path();
        return path;
    }
    let soft = (k * 1.6).round().clamp(2.0, n as f64 / 8.0) as i64;
    let points: Vec<Point> = (0..n as i64).map(|i| mean(i, soft)).collect();
    let point = |i: i64| points[i.rem_euclid(n as i64) as usize];
    // Corners: where the line turns much within a short way, and more than just before and after.
    let arm = (k * 2.2).round().clamp(4.0, n as f64 / 4.0) as i64;
    let turn = |i: i64| {
        let (a, b) = (point(i) - point(i - arm), point(i + arm) - point(i));
        1.0 - a.dot(b) / (a.hypot() * b.hypot()).max(1e-9)
    };
    let turns: Vec<f64> = (0..n as i64).map(turn).collect();
    let mut corners: Vec<usize> = (0..n)
        .filter(|i| {
            let own = turns[*i];
            let first = |d: i64| {
                let other = turns[(*i as i64 + d).rem_euclid(n as i64) as usize];
                own > other || own == other && d > 0
            };
            own > 0.4 && (-arm..=arm).filter(|d| *d != 0).all(first)
        })
        .collect();
    // A round shape has none and begins anywhere.
    if corners.is_empty() {
        corners = vec![0, n / 2];
    } else if corners.len() == 1 {
        corners.push((corners[0] + n / 2) % n);
        corners.sort_unstable();
    }
    let sharp = |i: usize| turns[i] > 0.4;
    // Smoothing has pulled a corner inwards.
    let tip = |i: usize| match sharp(i) {
        true => mean(i as i64, 1),
        false => points[i],
    };
    let along = |i: usize| {
        let v = point(i as i64 + soft) - point(i as i64 - soft);
        v / v.hypot().max(1e-9)
    };
    let mut path = BezPath::new();
    path.move_to(tip(corners[0]));
    for (c, from) in corners.iter().copied().enumerate() {
        let to = corners[(c + 1) % corners.len()];
        let long = (to + n - from - 1) % n + 1;
        let mut line: Vec<Point> = (0..=long).map(|d| points[(from + d) % n]).collect();
        line[0] = tip(from);
        line[long] = tip(to);
        let few = line.len().min(arm as usize + 1);
        let way = |a: Point, b: Point| (b - a) / (b - a).hypot().max(1e-9);
        let start = if sharp(from) {
            way(line[0], line[few - 1])
        } else {
            along(from)
        };
        let end = if sharp(to) {
            way(line[long], line[long + 1 - few])
        } else {
            -along(to)
        };
        fit(&line, start, end, 0.55 + 0.12 * k, &mut path);
    }
    path.close_path();
    path
}

/// Curves along the points that stay as near to them as `off`, after Schneider's "An algorithm for automatically fitting
/// digitized curves".
fn fit(points: &[Point], start: Vec2, end: Vec2, off: f64, out: &mut BezPath) {
    let (first, last) = (points[0], points[points.len() - 1]);
    if points.len() < 4 {
        return out.line_to(last);
    }
    let mut far = vec![0.0];
    for pair in points.windows(2) {
        far.push(far[far.len() - 1] + (pair[1] - pair[0]).hypot());
    }
    let whole = far[far.len() - 1].max(1e-9);
    let mut at: Vec<f64> = far.iter().map(|f| f / whole).collect();
    let mut worst = (0.0, points.len() / 2);
    for _ in 0..5 {
        let curve = one_curve(points, &at, start, end, (last - first).hypot());
        worst = (0.0, points.len() / 2);
        for (i, p) in points.iter().enumerate().take(points.len() - 1).skip(1) {
            let d = (curve.eval(at[i]) - *p).hypot();
            if d > worst.0 {
                worst = (d, i);
            }
        }
        if worst.0 <= off {
            return out.curve_to(curve.p1, curve.p2, curve.p3);
        }
        if worst.0 > off * 5.0 {
            break;
        }
        for (t, p) in at.iter_mut().zip(points) {
            *t = curve.nearest(*p, 0.01).t;
        }
    }
    let i = worst.1.clamp(1, points.len() - 2);
    let reach = 3.min(i).min(points.len() - 1 - i);
    let way = points[i + reach] - points[i - reach];
    let way = way / way.hypot().max(1e-9);
    fit(&points[..=i], start, -way, off, out);
    fit(&points[i..], way, end, off, out);
}

/// The curve with these directions at its ends that fits best, by least squares.
fn one_curve(points: &[Point], at: &[f64], start: Vec2, end: Vec2, chord: f64) -> CubicBez {
    let (first, last) = (points[0], points[points.len() - 1]);
    let (mut c, mut x) = ([0.0; 3], [0.0; 2]);
    for (p, t) in points.iter().zip(at) {
        let u = 1.0 - t;
        let (b0, b1, b2, b3) = (u * u * u, 3.0 * t * u * u, 3.0 * t * t * u, t * t * t);
        let (a, b) = (start * b1, end * b2);
        c[0] += a.dot(a);
        c[1] += a.dot(b);
        c[2] += b.dot(b);
        let rest = p.to_vec2() - first.to_vec2() * (b0 + b1) - last.to_vec2() * (b2 + b3);
        x[0] += a.dot(rest);
        x[1] += b.dot(rest);
    }
    let det = c[0] * c[2] - c[1] * c[1];
    let long = [
        (x[0] * c[2] - x[1] * c[1]) / det,
        (c[0] * x[1] - c[1] * x[0]) / det,
    ];
    let good = |l: f64| l.is_finite() && l > chord * 1e-3 && l < chord * 3.0;
    let [a, b] = match good(long[0]) && good(long[1]) {
        true => long,
        false => [chord / 3.0; 2],
    };
    CubicBez::new(first, first + start * a, last + end * b, last)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A red ball with a dark outline, a small golden spot and a hole through which the paper is seen.
    fn ball(size: usize, paper: [u8; 4]) -> Vec<u8> {
        let k = size as f64;
        let colour = |x: f64, y: f64| {
            let from =
                |a: f64, b: f64| ((x - a * k) * (x - a * k) + (y - b * k) * (y - b * k)).sqrt() / k;
            let middle = from(0.5, 0.5);
            match () {
                () if middle > 0.42 || from(0.62, 0.62) < 0.08 => paper,
                () if middle > 0.38 || from(0.62, 0.62) < 0.11 => [30, 16, 20, 255],
                () if from(0.36, 0.36) < 0.05 => [240, 180, 40, 255],
                () => [220, 30, 50, 255],
            }
        };
        let mut out = vec![];
        for y in 0..size {
            for x in 0..size {
                // With soft edges, as every drawing program makes them.
                let parts = (0..16).map(|i| {
                    let at = |n: usize, i: usize| n as f64 + (i as f64 + 0.5) / 4.0;
                    colour(at(x, i % 4), at(y, i / 4)).map(u32::from)
                });
                let sum = parts.fold([0; 4], |a, b| [0, 1, 2, 3].map(|n| a[n] + b[n]));
                out.extend(sum.map(|s| (s / 16) as u8));
            }
        }
        out
    }

    fn drawn_after(rgba: &[u8], size: usize) -> Result<Traced, String> {
        trace(&Pixels {
            size: [size; 2],
            rgba,
        })
    }

    #[test]
    fn a_picture_becomes_its_few_shapes() {
        for (paper, size, shapes) in [
            // The hole shows the paper, which might as well be a white tooth. It stays a shape that can be deleted.
            ([232, 236, 242, 255], 120, 5),
            ([0, 0, 0, 0], 700, 4),
        ] {
            let t = drawn_after(&ball(size, paper), size).unwrap();
            // Outline, ball, the ring round the hole and the spot, and no soft edge as a colour of its own.
            assert_eq!(t.shapes, shapes, "{}", t.drawing);
            let fills: Vec<[u8; 3]> = t
                .drawing
                .split("fill=\"#")
                .skip(1)
                .map(|f| [0, 2, 4].map(|i| u8::from_str_radix(&f[i..i + 2], 16).unwrap()))
                .collect();
            for colour in [[30u8, 16, 20], [220, 30, 50], [240, 180, 40]] {
                let near = |f: &[u8; 3]| (0..3).all(|i| f[i].abs_diff(colour[i]) < 8);
                assert!(fills.iter().any(near), "{size} {colour:?} {fills:?}");
            }
            let [left, top, right, bottom] = t.bounds;
            assert_eq!((left, bottom), (EDGE, GROUND));
            assert!((right - left - HIGH).abs() < 12.0 && (bottom - top - HIGH).abs() < 0.1);
            assert!(t.drawing.len() < 6000, "{}", t.drawing.len());
        }
    }

    #[test]
    fn what_cannot_be_traced_is_refused() {
        let size = 200;
        let picture = |f: fn(usize) -> [u8; 4]| (0..size * size).flat_map(f).collect::<Vec<u8>>();
        let plain = picture(|_| [240, 240, 240, 255]);
        let error = |rgba: &[u8]| drawn_after(rgba, size).err().unwrap();
        assert!(error(&plain).contains("nothing but its background"));
        let stripes = picture(|i| [(i % 200) as u8, (i / 200) as u8, 90, 255]);
        assert!(error(&stripes).contains("no plain background"));
        assert!(error(&picture(|_| [0; 4])).contains("nothing but its background"));
        let small = trace(&Pixels {
            size: [8; 2],
            rgba: &[0; 256],
        });
        assert!(small.err().unwrap().contains("too small"));
        // Many spots, as in a photo.
        let spots = picture(|i| {
            let (x, y) = (i % 200, i / 200);
            let inside = (12..188).contains(&x) && (12..188).contains(&y);
            let n = (x / 8 * 7 + y / 8 * 13) % 11 * 20;
            if inside {
                [n as u8, (255 - n) as u8, (x / 8 * 37 % 200) as u8, 255]
            } else {
                [255; 4]
            }
        });
        assert!(error(&spots).contains("shapes, as photos"));
    }
}
