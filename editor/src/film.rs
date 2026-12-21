//! A film beside a message. Agents see pictures, so what goes out is a sheet of moments, cut by `bonekit look` from the
//! part between two handles. The film itself stays on this computer.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use eframe::egui::{
    self, Align2, Color32, ColorImage, CursorIcon, Rect, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Ui, pos2, vec2,
};

use crate::acp;
use crate::attach::{Picture, Small, smaller};
use crate::icons::icon;
use crate::look::{self, ACCENT_LIGHT, BRIGHT, LINE, MUTED, RAISED, SMALL, SOFT, TEXT};

/// Seconds at most, as `bonekit look` takes them, and at least.
const LONGEST: f64 = 10.0;
const SHORTEST: f64 = 0.2;
/// On the sheet that goes out, and in the strip.
pub const MOMENTS: usize = 16;
const FRAMES: usize = 8;
/// How high the strip is with its line of words.
pub const STRIP: f32 = 62.0;
const HANDLE: f32 = 9.0;
/// The part of a picture at the top in which `bonekit look` writes its second.
const SECONDS: f32 = 0.2;

/// Whether a file has the name of a film, also of one that `bonekit look` will refuse with a reason.
pub fn is_film(path: &Path) -> bool {
    let end = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    ["mp4", "mov", "m4v", "webm", "mkv", "avi"].contains(&&end[..])
}

/// What the first look finds out.
struct Found {
    length: f64,
    frames: Vec<ColorImage>,
}

/// A sheet on its way from `bonekit look`.
type Cut = Receiver<Result<Small, String>>;

pub struct Film {
    pub name: String,
    /// The copy that the agent may look at too.
    pub file: PathBuf,
    bonekit: PathBuf,
    finding: Option<Receiver<Result<Found, String>>>,
    length: f64,
    frames: Vec<TextureHandle>,
    pub part: [f64; 2],
    /// The sheet with the part that is on it.
    sheet: Option<([f64; 2], Arc<Picture>)>,
    cutting: Option<([f64; 2], Cut)>,
    dragged: bool,
}

/// A strip was pressed.
pub enum Press {
    Show,
    Remove,
}

impl Film {
    /// Copies the film into `folder`, where the agent can look closer at it, and finds out how long it is.
    pub fn open(path: &Path, folder: &Path, bonekit: &Path, ctx: &egui::Context) -> Film {
        let end = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        let file = folder.join(format!("film.{end}"));
        let (from, to, program) = (path.to_path_buf(), file.clone(), bonekit.to_path_buf());
        let finding = beside(ctx, move || {
            let failed = |e| format!("it cannot be read: {e}");
            if let Some(folder) = to.parent() {
                std::fs::create_dir_all(folder).map_err(failed)?;
            }
            std::fs::copy(&from, &to).map_err(failed)?;
            find(&program, &to)
        });
        Film {
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            file,
            bonekit: bonekit.into(),
            finding: Some(finding),
            length: 0.0,
            frames: vec![],
            part: [0.0; 2],
            sheet: None,
            cutting: None,
            dragged: false,
        }
    }

    /// Takes what is found, and cuts the sheet anew once the hand rests. Says why if the film cannot be used.
    pub fn refresh(&mut self, ctx: &egui::Context) -> Result<(), String> {
        if let Some(found) = self.finding.as_ref().and_then(|f| f.try_recv().ok()) {
            self.finding = None;
            let found = found.map_err(|e| format!("{}: {e}", self.name))?;
            let load = |c| ctx.load_texture("film", c, TextureOptions::LINEAR);
            self.frames = found.frames.into_iter().map(load).collect();
            self.length = found.length;
            self.part = [0.0, found.length.min(LONGEST)];
        }
        if let Some(Ok(cut)) = self.cutting.as_ref().map(|c| c.1.try_recv()) {
            let (part, _) = self.cutting.take().expect("it was just looked at");
            let small = cut.map_err(|e| format!("{}: {e}", self.name))?;
            self.sheet = Some((part, Arc::new(small.picture(&self.name, ctx))));
        }
        let old = self.sheet.as_ref().is_none_or(|s| s.0 != self.part);
        if self.length > 0.0 && old && self.cutting.is_none() && !self.dragged {
            let (program, file, part) = (self.bonekit.clone(), self.file.clone(), self.part);
            let cut = beside(ctx, move || {
                let sheet = file.with_extension("png");
                let words = order(&file, part, MOMENTS, 320);
                look(&program, &words, Some(&sheet))?;
                let picture = image::open(&sheet).map_err(|e| e.to_string())?.into_rgba8();
                smaller(picture)
            });
            self.cutting = Some((self.part, cut));
        }
        Ok(())
    }

    /// The sheet, if it shows the part between the handles.
    pub fn sheet(&self) -> Option<&Arc<Picture>> {
        self.sheet
            .as_ref()
            .filter(|s| s.0 == self.part)
            .map(|s| &s.1)
    }

    /// What the agent has to know about the sheet.
    pub fn words(&self) -> String {
        let [from, to] = self.part;
        format!(
            "The last picture is a sheet of {MOMENTS} moments of a film, from {from:.2} to {to:.2} s, each with its second. For a closer look at a part of it call look with the folder \"{}\", from, to and moments",
            acp::plain(&self.file).display()
        )
    }

    /// The film as a strip, with a handle at the beginning and at the end of what goes out.
    pub fn ui(&mut self, ui: &mut Ui, r: Rect) -> Option<Press> {
        let p = ui.painter().with_clip_rect(r.expand(2.0));
        let strip = r.with_max_y(r.top() + 40.0).with_max_x(r.right() - 22.0);
        let mut out = None;
        p.rect_filled(strip, 4.0, RAISED);
        let cross =
            Rect::from_center_size(pos2(r.right() - 9.0, strip.center().y), vec2(18.0, 24.0));
        let close = look::press(ui, cross, &format!("Remove {}", self.name), None);
        icon(
            &p,
            cross.center(),
            "x",
            12.0,
            if close.hovered() { BRIGHT } else { MUTED },
        );
        if close.clicked() {
            out = Some(Press::Remove);
        }
        let below = pos2(r.left(), strip.bottom() + 12.0);
        if self.frames.is_empty() {
            look::text(
                &p,
                below,
                Align2::LEFT_CENTER,
                "The film is being read",
                TEXT,
                SMALL,
                MUTED,
            );
            return out;
        }
        let wide = strip.width() / self.frames.len() as f32;
        for (i, frame) in self.frames.iter().enumerate() {
            let cell = Rect::from_min_size(
                strip.min + vec2(wide * i as f32, 0.0),
                vec2(wide, strip.height()),
            );
            // The middle of the picture, cut to the cell.
            let [w, h] = frame.resolution().map(|n| n as f32);
            let h = h * (1.0 - SECONDS);
            let k = (cell.width() / w).max(cell.height() / h);
            let part = vec2(cell.width() / (w * k), cell.height() / (h * k));
            let part = part * vec2(1.0, 1.0 - SECONDS);
            let middle = pos2(0.5, (1.0 + SECONDS) / 2.0);
            p.image(
                frame.id(),
                cell,
                Rect::from_center_size(middle, part),
                Color32::WHITE,
            );
        }
        let x = |second: f64| strip.left() + strip.width() * (second / self.length) as f32;
        let [a, b] = self.part.map(x);
        for side in [strip.with_max_x(a), strip.with_min_x(b)] {
            p.rect_filled(side, 0.0, Color32::BLACK.gamma_multiply(0.65));
        }
        let inner = Rect::from_x_y_ranges(a..=b, strip.y_range());
        p.rect_stroke(
            inner,
            3.0,
            Stroke::new(2.0, ACCENT_LIGHT),
            StrokeKind::Inside,
        );
        let seconds = |by: f32| f64::from(by / strip.width()) * self.length;
        // The middle first, so that the handles lie over it.
        let middle = ui.interact(inner, ui.scope_id().with("film part"), Sense::drag());
        let middle = middle.on_hover_cursor(CursorIcon::Grab);
        let ends = [(a, "Beginning of the film"), (b, "End of the film")].map(|(x, name)| {
            let grip = Rect::from_center_size(
                pos2(x, strip.center().y),
                vec2(HANDLE + 6.0, strip.height()),
            );
            let response = look::press_and_drag(ui, grip, name, None);
            let bar = Rect::from_center_size(grip.center(), vec2(4.0, 18.0));
            p.rect_filled(
                bar,
                2.0,
                if response.hovered() {
                    BRIGHT
                } else {
                    ACCENT_LIGHT
                },
            );
            response.on_hover_cursor(CursorIcon::ResizeHorizontal)
        });
        let by = [ends[0].drag_delta().x, ends[1].drag_delta().x].map(seconds);
        let all = seconds(middle.drag_delta().x);
        self.dragged = middle.dragged() || ends.iter().any(|e| e.dragged());
        if self.dragged {
            self.part = moved(self.part, [by[0] + all, by[1] + all], self.length);
        }
        let round = |n: f64| (n * 100.0).round() / 100.0;
        if middle.drag_stopped() || ends.iter().any(|e| e.drag_stopped()) {
            self.part = self.part.map(round);
        }
        let says = format!(
            "{:.2} to {:.2} of {:.2} s",
            self.part[0], self.part[1], self.length
        );
        let end = look::text(&p, below, Align2::LEFT_CENTER, &says, TEXT, SMALL, SOFT);
        let ready = self.sheet().is_some();
        let what = if ready {
            "See what goes out"
        } else {
            "Being cut"
        };
        let font = look::font(TEXT, SMALL);
        let text = p.layout_no_wrap(what.into(), font, if ready { BRIGHT } else { MUTED });
        let place =
            Rect::from_min_size(pos2(strip.right() - text.size().x, end.top()), text.size());
        if ready {
            let response = look::press(ui, place.expand2(vec2(4.0, 3.0)), what, None);
            let line = if response.hovered() { SOFT } else { LINE };
            p.hline(place.x_range(), place.bottom(), Stroke::new(1.0, line));
            let about = "The agent gets these moments and not the film, and imitates the movement by eye: the order of the poses, the timing, the weight. It is no exact copy.";
            if response.on_hover_text(about).clicked() {
                out = Some(Press::Show);
            }
        }
        p.galley(place.min, text, BRIGHT);
        out
    }
}

/// The part after its ends were pulled. It stays in the film, and neither too short nor too long: the end that was not
/// pulled gives way.
fn moved(part: [f64; 2], by: [f64; 2], length: f64) -> [f64; 2] {
    let [mut a, mut b] = part;
    let least = SHORTEST.min(length);
    if by[0] == by[1] {
        let by = by[0].clamp(-a, length - b);
        return [a + by, b + by];
    }
    if by[0] != 0.0 {
        a = (a + by[0]).clamp(0.0, length - least);
        b = b.clamp(a + least, a + LONGEST);
    } else {
        b = (b + by[1]).clamp(least, length);
        a = a.clamp((b - LONGEST).max(0.0), b - least);
    }
    [a, b]
}

fn beside<T: Send + 'static>(
    ctx: &egui::Context,
    work: impl FnOnce() -> T + Send + 'static,
) -> Receiver<T> {
    let (post, inbox) = channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let _ = post.send(work());
        ctx.request_repaint();
    });
    inbox
}

fn order(file: &Path, part: [f64; 2], moments: usize, size: usize) -> Vec<String> {
    let mut words = vec!["look".into(), file.display().to_string()];
    for (name, value) in [
        ("--from", format!("{:.3}", part[0])),
        ("--to", format!("{:.3}", part[1])),
        ("--moments", moments.to_string()),
        ("--size", size.to_string()),
    ] {
        words.extend([name.into(), value]);
    }
    words
}

/// What `bonekit look` says, or why it does not.
fn look(bonekit: &Path, words: &[String], out: Option<&Path>) -> Result<String, String> {
    let mut words = words.to_vec();
    if let Some(out) = out {
        words.extend(["-o".into(), out.display().to_string()]);
    }
    let file = words[1].clone();
    acp::ask_bonekit(bonekit, &words).map_err(|text| {
        // Without the folder of the copy, which nobody knows.
        let text = text.trim().trim_start_matches("error: ");
        text.strip_prefix(&format!("{file}: "))
            .unwrap_or(text)
            .to_string()
    })
}

/// How long the film is, and some pictures of it for the strip.
fn find(bonekit: &Path, file: &Path) -> Result<Found, String> {
    let says = look(bonekit, &order(file, [0.0, 0.01], 1, 100), None)?;
    let length = says
        .split_once("a film of ")
        .and_then(|(_, rest)| rest.split_once(" s with "));
    let length: f64 = length
        .and_then(|l| l.0.parse().ok())
        .ok_or("bonekit look did not say how long it is")?;
    let mut frames = vec![];
    for i in 0..FRAMES {
        // One by one, because a long film cannot be looked at whole.
        let second = length * (i as f64 + 0.5) / FRAMES as f64;
        let picture = file.with_extension(format!("{i}.png"));
        look(
            bonekit,
            &order(file, [second, second + 0.01], 1, 120),
            Some(&picture),
        )?;
        let seen = image::open(&picture).map_err(|e| e.to_string())?.to_rgba8();
        let size = [seen.width() as usize, seen.height() as usize];
        frames.push(ColorImage::from_rgba_unmultiplied(size, &seen));
    }
    Ok(Found { length, frames })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_stays_in_the_film() {
        let close = |a: [f64; 2], b: [f64; 2]| {
            assert!(
                (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9,
                "{a:?} {b:?}"
            );
        };
        close(moved([0.0, 3.0], [0.5, 0.0], 3.0), [0.5, 3.0]);
        close(moved([0.0, 3.0], [-1.0, 0.0], 3.0), [0.0, 3.0]);
        close(moved([0.0, 3.0], [5.0, 0.0], 3.0), [2.8, 3.0]);
        close(moved([1.0, 2.0], [0.0, -1.5], 3.0), [0.3, 0.5]);
        // Never more than ten seconds: the other end comes along.
        close(moved([0.0, 10.0], [0.0, 4.0], 60.0), [4.0, 14.0]);
        close(moved([20.0, 30.0], [-5.0, 0.0], 60.0), [15.0, 25.0]);
        close(moved([20.0, 30.0], [50.0, 50.0], 60.0), [50.0, 60.0]);
        close(moved([0.0, 0.1], [0.05, 0.0], 0.1), [0.0, 0.1]);
    }
}
