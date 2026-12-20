//! A camera that moves over a film of the window after it was painted. It knows the whole film, so every movement can
//! begin softly before its time, and none of them jumps.

use image::{Rgb, RgbImage};

/// Left, top, right and bottom of what is seen, in points of the window.
pub type View = [f64; 4];

/// How the camera looks from some second on.
pub enum Wish {
    /// At this place, so many points wide.
    See { x: f64, y: f64, wide: f64 },
    /// The same, but it leans towards the pointers whose words begin so, by this part of the way.
    Follow {
        x: f64,
        y: f64,
        wide: f64,
        part: f64,
        words: String,
    },
}

/// What the painting of the film has written down about one picture.
#[derive(Default, Clone)]
pub struct Moment {
    pub second: f64,
    /// Where the pointers of the agent are, and what their tags say.
    pub pointers: Vec<([f64; 2], String)>,
    /// The hand of the person: where, whether over a field for words, and whether it presses.
    pub hand: Option<([f64; 2], bool, bool)>,
}

/// The view of that shape in the middle of `at`, moved so far that nothing beside the window is seen.
fn view(at: [f64; 2], wide: f64, shape: f64, window: [f64; 2]) -> View {
    let wide = wide.min(window[0]).min(window[1] * shape);
    let size = [wide, wide / shape];
    let low = |i: usize| (at[i] - size[i] / 2.0).clamp(0.0, (window[i] - size[i]).max(0.0));
    let [x, y] = [low(0), low(1)];
    [x, y, x + size[0], y + size[1]]
}

/// What is seen in each picture. `soft` is how many seconds a movement needs to begin and to end. Every view is a mean
/// of wished ones, so it has their shape and lies inside the window as they do.
pub fn path(
    moments: &[Moment],
    plan: &[(f64, Wish)],
    shape: f64,
    window: [f64; 2],
    rate: f64,
    soft: f64,
) -> Vec<View> {
    let mut last = [window[0] / 2.0, window[1] / 2.0];
    let wished: Vec<View> = moments
        .iter()
        .map(|m| {
            let wish = plan.iter().rev().find(|w| w.0 <= m.second);
            match &wish.unwrap_or(&plan[0]).1 {
                Wish::See { x, y, wide } => view([*x, *y], *wide, shape, window),
                Wish::Follow {
                    x,
                    y,
                    wide,
                    part,
                    words,
                } => {
                    let some = m.pointers.iter().filter(|p| p.1.starts_with(words));
                    let some: Vec<[f64; 2]> = some.map(|p| p.0).collect();
                    if !some.is_empty() {
                        let count = some.len() as f64;
                        last = [0, 1].map(|i| some.iter().map(|p| p[i]).sum::<f64>() / count);
                    }
                    let lean = |home: f64, to: f64| home + (to - home) * part;
                    let at = [lean(*x, last[0]), lean(*y, last[1])];
                    view(at, *wide, shape, window)
                }
            }
        })
        .collect();
    let reach = (3.0 * soft * rate).ceil() as isize;
    let bell = |n: isize| libm::exp(-0.5 * (n as f64 / (soft * rate)).powi(2));
    let sum: f64 = (-reach..=reach).map(bell).sum();
    let end = wished.len() as isize - 1;
    let mean = |i: isize| {
        let mut out = [0.0; 4];
        for n in -reach..=reach {
            let from = wished[(i + n).clamp(0, end) as usize];
            (0..4).for_each(|k| out[k] += from[k] * bell(n) / sum);
        }
        out
    };
    (0..=end).map(mean).collect()
}

/// For each pixel of the result: the first of the source that counts, and how much each one counts.
fn shares(from: f64, to: f64, out: usize, most: usize) -> Vec<(usize, Vec<f32>)> {
    let step = (to - from) / out as f64;
    // Catmull-Rom, made wider where several pixels become one.
    let wide = step.max(1.0);
    let curve = |x: f64| match x.abs() / wide {
        x if x < 1.0 => 1.5 * x * x * x - 2.5 * x * x + 1.0,
        x if x < 2.0 => -0.5 * x * x * x + 2.5 * x * x - 4.0 * x + 2.0,
        _ => 0.0,
    };
    (0..out)
        .map(|i| {
            let middle = from + (i as f64 + 0.5) * step - 0.5;
            let first = (middle - 2.0 * wide).ceil().max(0.0) as usize;
            let last = ((middle + 2.0 * wide).floor() as usize).min(most - 1);
            let all: Vec<f64> = (first..=last).map(|n| curve(n as f64 - middle)).collect();
            let sum: f64 = all.iter().sum();
            (first, all.iter().map(|x| (x / sum) as f32).collect())
        })
        .collect()
}

/// Paints what lies inside `view`, in pixels of the source, as a picture of `size`. `source` is RGB, row by row.
pub fn cut(source: &[u8], [wide, high]: [usize; 2], view: View, size: [usize; 2]) -> RgbImage {
    let across = shares(view[0], view[2], size[0], wide);
    let down = shares(view[1], view[3], size[1], high);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(4));
    let first = down[0].0;
    let rows = down.iter().map(|d| d.0 + d.1.len()).max().unwrap() - first;
    let line = 3 * size[0];
    let mut between = vec![0f32; line * rows];
    let part = rows.div_ceil(threads);
    std::thread::scope(|s| {
        for (n, some) in between.chunks_mut(line * part).enumerate() {
            let across = &across;
            s.spawn(move || {
                for (r, out) in some.chunks_mut(line).enumerate() {
                    let row = &source[3 * wide * (first + n * part + r)..][..3 * wide];
                    for (pixel, (from, all)) in out.chunks_mut(3).zip(across) {
                        for (share, rgb) in all.iter().zip(row[3 * from..].as_chunks::<3>().0) {
                            (0..3).for_each(|k| pixel[k] += share * f32::from(rgb[k]));
                        }
                    }
                }
            });
        }
    });
    let mut out = vec![0u8; line * size[1]];
    let part = size[1].div_ceil(threads);
    std::thread::scope(|s| {
        for (n, some) in out.chunks_mut(line * part).enumerate() {
            let (down, between) = (&down, &between);
            s.spawn(move || {
                let mut sum = vec![0f32; line];
                for (r, out) in some.chunks_mut(line).enumerate() {
                    sum.fill(0.0);
                    let (from, all) = &down[n * part + r];
                    for (i, share) in all.iter().enumerate() {
                        let row = &between[line * (from - first + i)..][..line];
                        sum.iter_mut().zip(row).for_each(|(a, b)| *a += share * b);
                    }
                    let round = |x: &f32| (x + 0.5).clamp(0.0, 255.0) as u8;
                    out.iter_mut().zip(&sum).for_each(|(a, b)| *a = round(b));
                }
            });
        }
    });
    RgbImage::from_raw(size[0] as u32, size[1] as u32, out).unwrap()
}

/// Lays one colour over a pixel.
pub fn lay(picture: &mut RgbImage, x: i32, y: i32, color: [u8; 3], share: f32) {
    let inside = x >= 0 && y >= 0 && x < picture.width() as i32 && y < picture.height() as i32;
    if !inside || share <= 0.0 {
        return;
    }
    let Rgb(pixel) = picture.get_pixel_mut(x as u32, y as u32);
    for (old, new) in pixel.iter_mut().zip(color) {
        let mix = f32::from(*old) + (f32::from(new) - f32::from(*old)) * share.min(1.0);
        *old = mix.round() as u8;
    }
}

/// The pointer of the mouse, or the beam that it becomes over a field for words. `unit` is how many pixels one of its
/// own points takes.
pub fn hand(picture: &mut RgbImage, at: [f64; 2], beam: bool, unit: f64) {
    const ARROW: [[f64; 2]; 7] = [
        [0.0, 0.0],
        [0.0, 17.0],
        [3.9, 13.4],
        [6.6, 19.4],
        [9.4, 18.2],
        [6.7, 12.3],
        [12.0, 12.3],
    ];
    let bar = |x0: f64, y0: f64, x1: f64, y1: f64| [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    let beams = [
        bar(-0.6, -7.0, 0.6, 7.0),
        bar(-3.0, -8.2, 3.0, -7.0),
        bar(-3.0, 7.0, 3.0, 8.2),
    ];
    let away = |shape: &[[f64; 2]], p: [f64; 2]| {
        let (mut near, mut inside) = (f64::INFINITY, false);
        for (i, a) in shape.iter().enumerate() {
            let b = shape[(i + 1) % shape.len()];
            let (d, e) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
            let t = ((d[0] * e[0] + d[1] * e[1]) / (d[0] * d[0] + d[1] * d[1])).clamp(0.0, 1.0);
            near = near.min(libm::hypot(e[0] - t * d[0], e[1] - t * d[1]));
            if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / d[1] * d[0] {
                inside = !inside;
            }
        }
        if inside { -near } else { near }
    };
    let reach = (24.0 * unit).ceil() as i32;
    for y in -reach..=reach {
        for x in -reach..=reach {
            let pixel = [0, 1].map(|i| at[i].floor() as i32 + [x, y][i]);
            let p = [0, 1].map(|i| (f64::from(pixel[i]) + 0.5 - at[i]) / unit);
            let d = match beam {
                true => beams
                    .iter()
                    .map(|b| away(b, p))
                    .fold(f64::INFINITY, f64::min),
                false => away(&ARROW, p),
            };
            // A dark rim of one point, so that it is seen on anything.
            let cover = |d: f64| (0.5 - d * unit).clamp(0.0, 1.0) as f32;
            lay(picture, pixel[0], pixel[1], [12, 12, 14], cover(d - 1.0));
            lay(picture, pixel[0], pixel[1], [255, 255, 255], cover(d));
        }
    }
}

/// A small line of words at the bottom in the middle. `words` is white on black, so its light is how much is seen.
pub fn note(picture: &mut RgbImage, words: &RgbImage, seen: f32) {
    let (wide, high) = (words.width() as i32, words.height() as i32);
    let left = (picture.width() as i32 - wide) / 2;
    let top = picture.height() as i32 - high - picture.height() as i32 / 36;
    let round = f64::from(high) / 2.0;
    for y in 0..high {
        for x in 0..wide {
            let dx = (round - f64::from(x) - 0.5).max(f64::from(x) + 0.5 - f64::from(wide) + round);
            let d = libm::hypot(dx.max(0.0), f64::from(y) + 0.5 - round);
            let card = (round - d + 0.5).clamp(0.0, 1.0) as f32;
            lay(picture, left + x, top + y, [10, 10, 12], 0.82 * card * seen);
            let light = f32::from(words.get_pixel(x as u32, y as u32).0[0]) / 255.0;
            lay(
                picture,
                left + x,
                top + y,
                [225, 225, 230],
                light * card * seen,
            );
        }
    }
}
