//! The picture that a character is made after, beside the character: for the eye, and as a number.

use std::path::Path;

use bonekit_core::{MOST_PIXELS, PICTURE, Pixels};
use bonekit_play::{Character, Frame};

use crate::look::PAPER;
use bonekit_hints::paint::{Canvas, View};

/// Px of the height on which the two are compared.
const FINE: usize = 160;

pub struct Read {
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
}

impl Read {
    pub fn pixels(&self) -> Pixels<'_> {
        Pixels {
            size: self.size,
            rgba: &self.rgba,
        }
    }
}

pub fn read(png: &[u8]) -> Result<Read, String> {
    let wrong =
        |e: png::DecodingError| format!("it is no PNG that can be read: {e}. Save it as PNG");
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info().map_err(wrong)?;
    let [w, h] = [reader.info().width, reader.info().height].map(|n| n as usize);
    let room = reader.output_buffer_size().filter(|_| w * h <= MOST_PIXELS);
    let mut bytes = vec![0; room.ok_or("it is too large")?];
    let info = reader.next_frame(&mut bytes).map_err(wrong)?;
    bytes.truncate(info.buffer_size());
    // Grey pictures stay grey.
    let rgba = match info.color_type {
        png::ColorType::GrayscaleAlpha => bytes
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        _ => bytes,
    };
    Ok(Read { size: [w, h], rgba })
}

/// The figure in the picture, cut out.
pub struct Figure {
    picture: Read,
    mask: Vec<bool>,
    low: [usize; 2],
    size: [usize; 2],
}

/// None if there is no such picture in the folder of the character.
pub fn figure(folder: &Path) -> Option<Result<Figure, String>> {
    let bytes = std::fs::read(folder.join(PICTURE)).ok()?;
    let cut = || {
        let picture = read(&bytes)?;
        // A picture without a plain background is shown whole.
        let mask = bonekit_core::figure(&picture.pixels());
        let mask = mask.unwrap_or(vec![true; picture.size[0] * picture.size[1]]);
        let on = |axis: usize| {
            let at = |i: usize| [i % picture.size[0], i / picture.size[0]][axis];
            let mut all = (0..mask.len()).filter(|i| mask[*i]).map(at);
            let first = all.next()?;
            Some(all.fold((first, first), |(a, b), n| (a.min(n), b.max(n))))
        };
        let nothing = || "nothing but its background was found in it".to_string();
        let (x, y) = (on(0).ok_or_else(nothing)?, on(1).ok_or_else(nothing)?);
        let (low, size) = ([x.0, y.0], [x.1 - x.0 + 1, y.1 - y.0 + 1]);
        Ok(Figure {
            picture,
            mask,
            low,
            size,
        })
    };
    Some(cut().map_err(|e: String| format!("{PICTURE}: {e}")))
}

impl Figure {
    /// Paints it as high as `to` says, from left, top and height, with its middle where the middle of `to` is.
    fn paint(&self, one: &mut Canvas, middle: f32, top: f32, high: f32) {
        let k = high / self.size[1] as f32;
        let left = middle - self.size[0] as f32 * k / 2.0;
        let mut sums = vec![[0.0f32; 4]; one.pixels.len()];
        // Several looks at each px, so that a smaller one stays smooth.
        let looks = (2.0 / k).ceil().clamp(2.0, 6.0) as usize;
        for y in 0..one.size[1] * looks {
            for x in 0..one.size[0] * looks {
                let at = |n: usize, from: f32| ((n as f32 + 0.5) / looks as f32 - from) / k;
                let (u, v) = (at(x, left), at(y, top));
                if u < 0.0 || v < 0.0 || u >= self.size[0] as f32 || v >= self.size[1] as f32 {
                    continue;
                }
                let i =
                    (v as usize + self.low[1]) * self.picture.size[0] + u as usize + self.low[0];
                if self.mask[i] {
                    let sum = &mut sums[y / looks * one.size[0] + x / looks];
                    let c = &self.picture.rgba[i * 4..][..4];
                    let solid = f32::from(c[3]) / 255.0;
                    (0..3).for_each(|n| sum[n] += f32::from(c[n]) * solid);
                    sum[3] += solid;
                }
            }
        }
        let all = (looks * looks) as f32;
        for (p, sum) in one.pixels.iter_mut().zip(sums) {
            for (p, s) in p.iter_mut().zip(&sum[..3]) {
                *p = ((s + f32::from(*p) * (all - sum[3])) / all).round() as u8;
            }
        }
    }

    /// The picture on its own canvas, as large as the character stands on the one beside it.
    pub fn beside(&self, size: usize, bounds: [[f32; 2]; 2], view: View) -> Canvas {
        let mut one = Canvas::new([size; 2], PAPER);
        let [low, high] = bounds.map(|p| view.pixel(p));
        // A wide picture is made smaller, so that it is seen whole.
        let most = size as f32 * 0.92 * self.size[1] as f32 / self.size[0] as f32;
        let tall = (high[1] - low[1]).min(most);
        self.paint(&mut one, size as f32 / 2.0, high[1] - tall, tall);
        one
    }

    /// In how many of 100 places the drawing looks like the picture, both made equally high.
    pub fn likeness(&self, c: &Character, frame: &Frame, bounds: [[f32; 2]; 2]) -> u32 {
        let [low, high] = bounds;
        let k = FINE as f32 / (high[1] - low[1]).max(1.0);
        let across = (high[0] - low[0]) * k;
        let own = self.size[0] as f32 * FINE as f32 / self.size[1] as f32;
        let wide = across.max(own).ceil() as usize + 2;
        let middle = wide as f32 / 2.0;
        // Seen on two papers, what differs is no figure.
        let two = [[0u8, 255, 0, 255], [255, 0, 255, 255]].map(|paper| {
            let mut picture = Canvas::new([wide, FINE], paper);
            self.paint(&mut picture, middle, 0.0, FINE as f32);
            let mut drawing = Canvas::new([wide, FINE], paper);
            let view = View {
                scale: [k; 2],
                shift: [middle - (low[0] + high[0]) / 2.0 * k, -low[1] * k],
            };
            drawing.draw(c, frame, view);
            [picture, drawing]
        });
        let solid = |which: usize, i: usize| {
            let [a, b] = [0, 1].map(|n: usize| two[n][which].pixels[i]);
            (a[1].abs_diff(b[1]) < 128).then_some([a[0], a[1], a[2]])
        };
        let (mut same, mut all) = (0, 0);
        for i in 0..wide * FINE {
            match (solid(0, i), solid(1, i)) {
                (None, None) => {}
                (Some(a), Some(b)) => {
                    all += 1;
                    same += u32::from(bonekit_core::looks_alike(a, b));
                }
                _ => all += 1,
            }
        }
        same * 100 / all.max(1)
    }
}
