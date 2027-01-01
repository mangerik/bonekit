//! Paints a frame on the processor by the rules of a graphics card: pixel centres, the top-left rule, colours mixed in
//! 8 bits. It says once more what editor/src/paint.rs says in WGSL, so that a picture needs neither a window nor a driver.

use bonekit_core::Mesh;
use bonekit_play::{Character, Frame, Group, Layer, Vertex};

pub struct Canvas {
    pub size: [usize; 2],
    pub pixels: Vec<[u8; 4]>,
}

/// pixel = point x scale + shift
#[derive(Clone, Copy)]
pub struct View {
    /// Negative in x for a character that faces left.
    pub scale: [f32; 2],
    pub shift: [f32; 2],
}

impl View {
    pub fn pixel(&self, at: [f32; 2]) -> [f32; 2] {
        [0, 1].map(|i| at[i] * self.scale[i] + self.shift[i])
    }
}

impl Canvas {
    pub fn new(size: [usize; 2], paper: [u8; 4]) -> Canvas {
        let pixels = vec![paper; size[0] * size[1]];
        Canvas { size, pixels }
    }

    pub fn set(&mut self, x: i32, y: i32, color: [u8; 4]) {
        let [w, h] = self.size;
        if (0..w as i32).contains(&x) && (0..h as i32).contains(&y) {
            self.pixels[y as usize * w + x as usize] = color;
        }
    }

    /// Puts a smaller canvas on this one.
    pub fn put(&mut self, small: &Canvas, [x, y]: [usize; 2]) {
        for (row, line) in small.pixels.chunks(small.size[0]).enumerate() {
            let at = (y + row) * self.size[0] + x;
            self.pixels[at..at + line.len()].copy_from_slice(line);
        }
    }

    /// `color` is multiplied by its alpha already.
    fn blend(&mut self, i: usize, color: [f32; 4]) {
        let under = 1.0 - color[3];
        for (p, c) in self.pixels[i].iter_mut().zip(color) {
            *p = (c * 255.0 + f32::from(*p) * under + 0.5) as u8;
        }
    }

    /// A shape of a drawing, with the size and the colours of its atlas.
    pub fn mesh(&mut self, mesh: &Mesh, atlas: &(usize, usize, Vec<u8>), view: View) {
        let size = [atlas.0, atlas.1];
        let points = mesh.points.iter().zip(&mesh.uv).zip(&mesh.solid);
        let vertices: Vec<Vertex> = points
            .map(|((p, uv), solid)| Vertex {
                at: p.map(|n| n as f32),
                uv: [0, 1].map(|i| (uv[i] / size[i] as f64) as f32),
                solid: f32::from(*solid),
            })
            .collect();
        for t in &mesh.triangles {
            let t = t.map(|i| &vertices[i as usize]);
            triangle(t, self.size, view, |i, uv, cover| {
                let s = sample(size, &atlas.2, uv);
                let k = s[3] * cover;
                self.blend(i, [s[0] * k, s[1] * k, s[2] * k, k]);
            });
        }
    }

    pub fn draw(&mut self, c: &Character, frame: &Frame, view: View) {
        let a = &c.file.head.atlas;
        let atlas = [a.width as usize, a.height as usize];
        let mut eyes: Vec<Canvas> = vec![];
        let mut open: Option<(Group, Canvas)> = None;
        for b in &frame.batches {
            if open.as_ref().map(|o| o.0) != b.group {
                self.lay(open.take());
                open = b.group.map(|g| (g, Canvas::new(self.size, [0; 4])));
            }
            let whole = match &mut open {
                Some((_, own)) => own,
                None => &mut *self,
            };
            let corners = &frame.indices[b.first as usize..(b.first + b.count) as usize];
            let triangles = corners.as_chunks::<3>().0.iter();
            let triangles = triangles.map(|t| t.map(|i| &frame.vertices[i as usize]));
            let onto = match b.layer {
                Layer::Body => whole,
                Layer::Inside(n) => {
                    while eyes.len() <= n {
                        eyes.push(Canvas::new(whole.size, [0; 4]));
                    }
                    &mut eyes[n]
                }
                Layer::Mask(n) => {
                    for t in triangles {
                        triangle(t, whole.size, view, |i, _, cover| {
                            let inside = eyes[n].pixels[i];
                            whole.blend(i, inside.map(|p| f32::from(p) / 255.0 * cover));
                        });
                    }
                    continue;
                }
            };
            for t in triangles {
                triangle(t, onto.size, view, |i, uv, cover| {
                    let s = sample(atlas, &c.colors, uv);
                    let k = s[3] * cover * b.alpha;
                    if k > 0.0 {
                        onto.blend(i, [s[0] * k, s[1] * k, s[2] * k, k]);
                    }
                });
            }
        }
        self.lay(open);
    }

    /// Puts what was painted as one picture on this canvas, as much seen as its group says.
    fn lay(&mut self, picture: Option<(Group, Canvas)>) {
        let Some((group, own)) = picture else { return };
        for (i, p) in own.pixels.iter().enumerate().filter(|(_, p)| p[3] > 0) {
            self.blend(i, p.map(|n| f32::from(n) / 255.0 * group.alpha));
        }
    }
}

/// A colour of the atlas, mixed from the four around the place.
fn sample(atlas: [usize; 2], colors: &[u8], uv: [f32; 2]) -> [f32; 4] {
    let (w, h) = (atlas[0] as i32, atlas[1] as i32);
    let texel = |x: i32, y: i32| {
        let i = (y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize * 4;
        [0, 1, 2, 3].map(|k| f32::from(colors[i + k]) / 255.0)
    };
    let (x, y) = (uv[0] * w as f32 - 0.5, uv[1] * h as f32 - 0.5);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let (x, y) = (x.floor() as i32, y.floor() as i32);
    let (a, b) = (texel(x, y), texel(x + 1, y));
    let (c, d) = (texel(x, y + 1), texel(x + 1, y + 1));
    [0, 1, 2, 3].map(|k| {
        let above = a[k] * (1.0 - fx) + b[k] * fx;
        let below = c[k] * (1.0 - fx) + d[k] * fx;
        above * (1.0 - fy) + below * fy
    })
}

/// Calls `paint` with the number of each pixel whose centre lies in the triangle, its place in the atlas and how much of
/// it the soft rim covers. Computes with 64 bits, because 32 leave faint seams in long thin triangles.
fn triangle(
    t: [&Vertex; 3],
    [w, h]: [usize; 2],
    view: View,
    mut paint: impl FnMut(usize, [f32; 2], f32),
) {
    // Graphics cards count in 256ths of a pixel, so neighbours never overlap and never leave a gap.
    let p = t.map(|v| {
        view.pixel(v.at)
            .map(|n| (f64::from(n) * 256.0).round() as i64)
    });
    let area =
        (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
    if area == 0 {
        return;
    }
    let (p, t) = match area > 0 {
        true => (p, t),
        false => ([p[0], p[2], p[1]], [t[0], t[2], t[1]]),
    };
    let area = area.abs() as f64;
    let span = |i: usize, most: usize| {
        let low = p[0][i].min(p[1][i]).min(p[2][i]);
        let high = p[0][i].max(p[1][i]).max(p[2][i]);
        let first = ((low - 128) >> 8).max(0);
        (first, (((high - 128) >> 8) + 1).min(most as i64))
    };
    let ((x0, x1), (y0, y1)) = (span(0, w), span(1, h));
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    // Edge i lies opposite corner i: its value at the first pixel, its growth to the right and downwards, and the least
    // value that counts as inside.
    let edges = [0, 1, 2].map(|i| {
        let (a, b) = (p[(i + 1) % 3], p[(i + 2) % 3]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let (x, y) = ((x0 << 8) + 128, (y0 << 8) + 128);
        let top_left = dy < 0 || (dy == 0 && dx > 0);
        let first = dx * (y - a[1]) - dy * (x - a[0]);
        (first, -dy * 256, dx * 256, i64::from(!top_left))
    });
    let weigh = |f: fn(&Vertex) -> f32, e: [f64; 3]| {
        let of = |i: usize| f64::from(f(t[i])) * e[i];
        (of(0) + of(1) + of(2)) / area
    };
    let right = weigh(|v| v.solid, edges.map(|e| e.1 as f64));
    let down = weigh(|v| v.solid, edges.map(|e| e.2 as f64));
    let per_pixel = (right * right + down * down).sqrt().max(1e-6);
    for y in y0..y1 {
        let mut e = edges.map(|e| e.0 + (y - y0) * e.2);
        for x in x0..x1 {
            if (0..3).all(|i| e[i] >= edges[i].3) {
                let k = e.map(|n| n as f64);
                let cover = 1.0 - (1.0 - weigh(|v| v.solid, k)) / per_pixel;
                if cover > 0.0 {
                    let uv = [weigh(|v| v.uv[0], k) as f32, weigh(|v| v.uv[1], k) as f32];
                    paint(y as usize * w + x as usize, uv, cover.min(1.0) as f32);
                }
            }
            for i in 0..3 {
                e[i] += edges[i].1;
            }
        }
    }
}
