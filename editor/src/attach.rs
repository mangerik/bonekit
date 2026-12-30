//! What goes along with a message beside the words: a picture, made smaller and written anew.

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use eframe::egui::{
    self, Align2, Color32, ColorImage, Rect, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui,
    Vec2, pos2, vec2,
};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::metadata::Orientation;
use image::{
    DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageReader, Limits, RgbaImage,
};

use crate::icons::icon;
use crate::look::{self, BRIGHT, CHOSEN, EDGE, MEDIUM, MUTED, SIZE, SMALL, SOFT, TEXT};

/// Px of the longer side. Agents make larger ones smaller themselves.
const LARGEST: u32 = 1568;
/// Px across that are read at most. No camera makes more.
const MOST: u32 = 20_000;
/// Bytes of a picture that goes out. Some agents refuse more than 5 MB as text, which is a third longer.
const HEAVIEST: usize = 3_500_000;
/// With one message.
pub const MOST_PICTURES: usize = 4;
pub const READS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];
/// The height of a chip with a name, and of one without.
pub const CHIP: f32 = 44.0;

/// A picture as it goes to the agent.
pub struct Picture {
    pub name: String,
    pub bytes: Vec<u8>,
    pub kind: &'static str,
    pub size: [usize; 2],
    pub texture: TextureHandle,
}

impl Picture {
    /// One that was sent before, with the same bytes.
    pub fn sent(name: &str, bytes: Vec<u8>, ctx: &egui::Context) -> Option<Picture> {
        let pixels = image::load_from_memory(&bytes).ok()?.into_rgba8();
        let size = [pixels.width() as usize, pixels.height() as usize];
        let small = Small {
            kind: match bytes.starts_with(b"\x89PNG") {
                true => "image/png",
                false => "image/jpeg",
            },
            colors: ColorImage::from_rgba_unmultiplied(size, &pixels),
            bytes,
        };
        Some(small.picture(name, ctx))
    }

    /// Its pixels, and itself as PNG, which is what lies in the folder of a character made after it.
    pub fn png(&self) -> Result<(RgbaImage, Vec<u8>), String> {
        let failed = |e: image::ImageError| format!("{}: {e}", self.name);
        let pixels = image::load_from_memory(&self.bytes).map_err(failed)?;
        let pixels = pixels.into_rgba8();
        let mut bytes = self.bytes.clone();
        if self.kind != "image/png" {
            bytes.clear();
            let (wide, high) = pixels.dimensions();
            let png = PngEncoder::new(&mut bytes);
            png.write_image(&pixels, wide, high, ExtendedColorType::Rgba8)
                .map_err(failed)?;
        }
        Ok((pixels, bytes))
    }
}

/// What the thread gives back: the bytes, their kind, and the same to show.
pub struct Small {
    bytes: Vec<u8>,
    kind: &'static str,
    colors: ColorImage,
}

impl Small {
    pub fn picture(self, name: &str, ctx: &egui::Context) -> Picture {
        Picture {
            name: name.into(),
            bytes: self.bytes,
            kind: self.kind,
            size: self.colors.resolution(),
            texture: ctx.load_texture("attached", self.colors, TextureOptions::LINEAR),
        }
    }
}

enum State {
    Reading(Receiver<Result<Small, String>>),
    Ready(Arc<Picture>),
}

pub struct Attached {
    pub name: String,
    state: State,
}

/// A chip was pressed.
pub enum Press {
    Show(usize),
    Remove(usize),
}

/// Whether a file has the name of a picture, also of one that cannot be read here.
pub fn is_picture(path: &Path) -> bool {
    let end = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    READS.contains(&&end[..])
        || ["heic", "heif", "avif", "gif", "bmp", "tif", "tiff"].contains(&&end[..])
}

impl Attached {
    /// Reads a file beside the window: a photo has many millions of pixels.
    pub fn file(path: &Path, ctx: &egui::Context) -> Attached {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let path = path.to_path_buf();
        Attached::read(name, ctx, move || read(&path))
    }

    /// Takes a picture from the clipboard.
    pub fn pasted(picture: &ColorImage, ctx: &egui::Context) -> Attached {
        let [wide, high] = picture.resolution().map(|n| n as u32);
        let colors = picture
            .pixels()
            .iter()
            .flat_map(|c| c.to_srgba_unmultiplied())
            .collect();
        let picture = RgbaImage::from_raw(wide, high, colors);
        Attached::read("Pasted picture".into(), ctx, move || {
            picture.ok_or("it is empty".to_string())
        })
    }

    fn read(
        name: String,
        ctx: &egui::Context,
        from: impl FnOnce() -> Result<RgbaImage, String> + Send + 'static,
    ) -> Attached {
        let (post, inbox) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = post.send(from().and_then(smaller));
            ctx.request_repaint();
        });
        let state = State::Reading(inbox);
        Attached { name, state }
    }

    /// Looks whether it is read by now. Says why if it cannot be.
    pub fn refresh(&mut self, ctx: &egui::Context) -> Result<(), String> {
        let State::Reading(inbox) = &self.state else {
            return Ok(());
        };
        let Ok(found) = inbox.try_recv() else {
            return Ok(());
        };
        let small = found.map_err(|e| format!("{}: {e}", self.name))?;
        self.state = State::Ready(Arc::new(small.picture(&self.name, ctx)));
        Ok(())
    }

    pub fn picture(&self) -> Option<&Arc<Picture>> {
        match &self.state {
            State::Ready(picture) => Some(picture),
            State::Reading(_) => None,
        }
    }

    /// One that was read before.
    pub fn again(picture: Arc<Picture>) -> Attached {
        Attached {
            name: picture.name.clone(),
            state: State::Ready(picture),
        }
    }
}

fn read(path: &Path) -> Result<RgbaImage, String> {
    let end = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    if !READS.contains(&&end[..]) {
        return Err(format!(
            "{} pictures cannot be read here. Save it as PNG or JPEG",
            end.to_uppercase()
        ));
    }
    let damaged = |_| "it is damaged, or no picture".to_string();
    let reader = ImageReader::open(path).and_then(ImageReader::with_guessed_format);
    let mut reader = reader.map_err(|e| format!("it cannot be read: {e}"))?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MOST);
    limits.max_image_height = Some(MOST);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(damaged)?;
    // A phone stores every photo in one way and notes how it was held.
    let turned = decoder.orientation().map_err(damaged)?;
    let picture = DynamicImage::from_decoder(decoder).map_err(damaged)?;
    Ok(turn(picture.into_rgba8(), turned))
}

/// One kind of picture from here on: the library brings its code once for each kind that is used.
fn turn(p: RgbaImage, way: Orientation) -> RgbaImage {
    use image::imageops::{flip_horizontal, flip_vertical, rotate90, rotate180, rotate270};
    match way {
        Orientation::NoTransforms => p,
        Orientation::Rotate90 => rotate90(&p),
        Orientation::Rotate180 => rotate180(&p),
        Orientation::Rotate270 => rotate270(&p),
        Orientation::FlipHorizontal => flip_horizontal(&p),
        Orientation::FlipVertical => flip_vertical(&p),
        Orientation::Rotate90FlipH => flip_horizontal(&rotate90(&p)),
        Orientation::Rotate270FlipH => flip_horizontal(&rotate270(&p)),
    }
}

/// As it goes out. Written anew, it has nothing in it that the camera added, such as the place.
pub fn smaller(picture: RgbaImage) -> Result<Small, String> {
    let [wide, high] = [picture.width(), picture.height()];
    let picture = match wide.max(high) > LARGEST {
        true => {
            let k = f64::from(LARGEST) / f64::from(wide.max(high));
            let [w, h] = [wide, high].map(|n| ((f64::from(n) * k).round() as u32).max(1));
            image::imageops::resize(&picture, w, h, image::imageops::FilterType::Triangle)
        }
        false => picture,
    };
    let (wide, high) = picture.dimensions();
    let solid = picture.pixels().all(|p| p[3] == 255);
    let plain: Vec<u8> = picture.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect();
    let failed = |e: image::ImageError| format!("it cannot be written anew: {e}");
    let (mut bytes, mut kind) = (vec![], "image/png");
    let (colors, form) = match solid {
        true => (&plain[..], ExtendedColorType::Rgb8),
        false => (&picture.as_raw()[..], ExtendedColorType::Rgba8),
    };
    let png = PngEncoder::new(&mut bytes);
    png.write_image(colors, wide, high, form).map_err(failed)?;
    // A photo. Nobody sees a difference, and it is a tenth as long. Only noise needs more than one try.
    for quality in [90, 75, 50] {
        if bytes.len() > HEAVIEST {
            bytes.clear();
            let jpeg = JpegEncoder::new_with_quality(&mut bytes, quality);
            jpeg.write_image(&plain, wide, high, ExtendedColorType::Rgb8)
                .map_err(failed)?;
            kind = "image/jpeg";
        }
    }
    let shape = [wide as usize, high as usize];
    let colors = ColorImage::from_rgba_unmultiplied(shape, &picture);
    Ok(Small {
        bytes,
        kind,
        colors,
    })
}

/// The part of a texture that fills a place of this shape.
fn middle(size: [usize; 2], place: Vec2) -> Rect {
    let [w, h] = size.map(|n| n as f32);
    let k = (w / place.x).min(h / place.y);
    let part = vec2(place.x * k / w, place.y * k / h);
    Rect::from_center_size(pos2(0.5, 0.5), part)
}

/// A small place that shows a picture. True when it was pressed.
pub fn thumb(ui: &Ui, r: Rect, picture: &Picture, name: &str) -> bool {
    let response = look::press(ui, r, name, None);
    egui::Image::new((picture.texture.id(), r.size()))
        .uv(middle(picture.size, r.size()))
        .corner_radius(5)
        .paint_at(ui, r);
    if response.hovered() {
        ui.painter()
            .rect_stroke(r, 5.0, Stroke::new(1.5, SOFT), StrokeKind::Inside);
    }
    look::focus(ui.painter(), &response, r, 5.0);
    response.on_hover_text("What the agent gets").clicked()
}

/// What is attached, in a row. With names where there is room for them.
pub fn chips(ui: &mut Ui, row: Rect, all: &[Attached], names: bool) -> Option<Press> {
    let mut x = row.left();
    let mut out = None;
    for (i, one) in all.iter().enumerate() {
        // Two files may have the same name.
        let ui = &ui.new_child(egui::UiBuilder::new().max_rect(row).id_salt(("chip", i)));
        let p = ui.painter().with_clip_rect(row.expand(1.0));
        let about = match one.picture() {
            Some(p) => format!("Picture, {} x {}", p.size[0], p.size[1]),
            None => "Is being read".into(),
        };
        let words = |text: &str, weight, size, color| {
            p.layout_no_wrap(text.into(), look::font(weight, size), color)
        };
        let short: String = match one.name.chars().count() {
            0..=24 => one.name.clone(),
            _ => one.name.chars().take(22).chain("...".chars()).collect(),
        };
        let lines = [
            words(&short, MEDIUM, SIZE, BRIGHT),
            words(&about, TEXT, SMALL, MUTED),
        ];
        // Four without names fit into the narrowest chat.
        let text = if names {
            lines[0].size().x.max(lines[1].size().x) + 9.0
        } else {
            0.0
        };
        let chip = Rect::from_min_size(pos2(x, row.top()), vec2(40.0 + text + 20.0, CHIP));
        p.rect_filled(chip, 8.0, CHOSEN.gamma_multiply(0.7));
        let square = Rect::from_min_size(chip.min + vec2(4.0, 4.0), vec2(36.0, 36.0));
        p.rect_filled(square, 5.0, CHOSEN);
        match one.picture() {
            Some(picture) => {
                if thumb(ui, square, picture, &format!("{}, {about}", one.name)) {
                    out = Some(Press::Show(i));
                }
            }
            None => icon(&p, square.center(), "image", 15.0, MUTED),
        }
        if names {
            let [name, about] = lines;
            p.galley(chip.min + vec2(49.0, 7.0), name, BRIGHT);
            p.galley(chip.min + vec2(49.0, 23.0), about, MUTED);
        }
        let cross = Rect::from_center_size(chip.right_center() - vec2(11.0, 0.0), vec2(18.0, 24.0));
        let close = look::press(ui, cross, &format!("Remove {}", one.name), None);
        let color = if close.hovered() { BRIGHT } else { MUTED };
        icon(&p, cross.center(), "x", 12.0, color);
        look::focus(&p, &close, cross, 4.0);
        if close.clicked() {
            out = Some(Press::Remove(i));
        }
        x = chip.right() + 6.0;
    }
    out
}

/// A picture as large as the window allows, exactly as the agent gets it. True when it is to be closed.
pub fn large(ui: &mut Ui, whole: Rect, picture: &Picture) -> bool {
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(whole).id_salt("large"));
    let ui = &mut inside;
    let behind = look::press(ui, whole, "Close the picture", None);
    let p = ui.painter();
    p.rect_filled(whole, 0.0, Color32::BLACK.gamma_multiply(0.75));
    let [w, h] = picture.size.map(|n| n as f32);
    let room = whole.shrink2(vec2(60.0, 60.0));
    let k = (room.width() / w).min(room.height() / h).min(1.0);
    let r = Rect::from_center_size(room.center(), vec2(w, h) * k);
    p.image(picture.texture.id(), r, look::whole(), Color32::WHITE);
    p.rect_stroke(r, 0.0, Stroke::new(1.0, EDGE), StrokeKind::Outside);
    let says = format!(
        "This goes to the agent: {} x {}, {} KB, without what a camera adds to it",
        picture.size[0],
        picture.size[1],
        picture.bytes.len().div_ceil(1024)
    );
    let at = pos2(whole.center().x, r.bottom() + 22.0);
    look::text(p, at, Align2::CENTER_CENTER, &says, TEXT, SIZE, BRIGHT);
    behind.clicked() || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_a_picture_small_and_forgets_where_it_was_taken() {
        let folder = std::env::temp_dir().join(format!("bonekit-attach-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("photo.JPG");
        // As a phone writes it: lying on its side, with a note that says so and a word about the place.
        let wide = image::RgbImage::from_fn(2000, 1000, |x, _| {
            image::Rgb([if x < 1000 { 250 } else { 5 }, 60, 60])
        });
        let mut jpeg = vec![];
        wide.write_with_encoder(JpegEncoder::new_with_quality(&mut jpeg, 90))
            .unwrap();
        let mut note =
            b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0".to_vec();
        note.extend(b"Jalan Rahasia 7");
        let long = (note.len() + 2) as u16;
        let part: Vec<u8> = [&[0xff, 0xe1][..], &long.to_be_bytes(), &note].concat();
        jpeg.splice(2..2, part);
        std::fs::write(&file, &jpeg).unwrap();
        let small = smaller(read(&file).unwrap()).unwrap();
        assert_eq!(
            (small.colors.resolution(), small.kind),
            ([784, 1568], "image/png")
        );
        let top = small.colors.pixels()[784 * 10 + 400];
        assert!(top.r() > 200, "turned as the phone was held: {top:?}");
        assert!(!small.bytes.windows(7).any(|w| w == b"Rahasia"));
        // What is too heavy as PNG goes out as JPEG.
        let mut n = 1u32;
        let noise = image::RgbImage::from_fn(1500, 1500, |_, _| {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            image::Rgb([(n >> 24) as u8, (n >> 16) as u8, (n >> 8) as u8])
        });
        let small = smaller(DynamicImage::from(noise).into_rgba8()).unwrap();
        assert!(
            small.kind == "image/jpeg" && small.bytes.len() < HEAVIEST,
            "{}",
            small.bytes.len()
        );
        // Files that are none.
        std::fs::write(&file, &jpeg[..500]).unwrap();
        assert!(read(&file).is_err());
        let heic = folder.join("photo.heic");
        assert!(read(&heic).unwrap_err().contains("PNG or JPEG") && is_picture(&heic));
        assert!(!is_picture(&folder.join("character.toml")));
        crate::own::remove(folder).unwrap();
    }
}
