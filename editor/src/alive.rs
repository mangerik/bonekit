//! What a drawing has become: the two small pictures on its card, whether it still is the drawing of the person, whether
//! it looks to the left, and whether it can be seen on a dark ground.

use std::time::Duration;

use bonekit_core::Scene;
use bonekit_play::Character;
use eframe::egui::{Rect, pos2};
use eframe::wgpu;
use kurbo::{Affine, Point};

use crate::app::Shown;
use crate::chat::asked::Differs;
use crate::draw;
use crate::look;
use crate::paint::{Asked, Canvas, Painter, View};
use crate::playback::Playback;

/// How soon to look again whether the graphics card has answered.
pub const SOON: Duration = Duration::from_millis(30);
/// The longer side of the pictures that are compared, in pixels.
const LONG: f64 = 640.0;
/// How much of a small picture the drawing fills, and into how many fields each side is cut to find where it differs.
const FILLS: f64 = 0.74;
const FIELDS: usize = 16;
/// How far a colour may be off, of 255. Soft edges are laid a little differently.
const OFF: u8 = 40;

/// The group that holds the drawing in a mirror, and what turns it back. A game character faces right in its files, so
/// one that was drawn facing left lies in such a group.
pub fn mirrored(scene: &Scene) -> Option<(usize, Affine)> {
    let all = scene.elements.len();
    let one = scene
        .kids(0)
        .find(|i| scene.elements[*i].is_group() && 2 * scene.whole(*i).len() > all)?;
    let by = scene.elements[one].to();
    let [a, b, c, d, ..] = by.as_coeffs();
    let flat = b.abs() + c.abs() < 1e-6 && (a + d).abs() < 1e-6;
    (flat && a < 0.0).then(|| (one, by.inverse()))
}

/// Whether a character was drawn facing left. A mascot stays as it is drawn, also in its files.
pub fn faces_left(c: &Character, drawing: &str) -> bool {
    !c.is_mascot() && Scene::read(drawing, None).is_ok_and(|s| mirrored(&s).is_some())
}

/// Where a drawing lies, without what is hidden: left, top, right and bottom.
fn around(scene: &Scene) -> Option<[f64; 4]> {
    let boxes = scene.elements.iter().enumerate();
    let boxes = boxes.filter(|(i, _)| !scene.is(*i, |e| e.hidden));
    let boxes = boxes.filter_map(|(_, e)| {
        let points = e.mesh.points.iter();
        points
            .map(|p| kurbo::Rect::new(p[0], p[1], p[0], p[1]))
            .reduce(|a, b| a.union(b))
    });
    let all = boxes.reduce(|a, b| a.union(b))?;
    Some([all.x0, all.y0, all.x1, all.y1])
}

/// Where on the drawing the character stands, and whether it lies in a mirror in its files.
fn foot(shown: &Shown) -> (Point, bool) {
    let finished = &shown.finished;
    let now = Scene::read(&finished.texts[1], None).ok();
    let now = now.as_ref().filter(|_| !finished.character.is_mascot());
    let back = now.and_then(mirrored);
    let [x, y] = finished.origin;
    let foot = back.map_or(Affine::IDENTITY, |m| m.1) * Point::new(x, y);
    (foot, back.is_some())
}

/// Shows the character at the place of the drawing in a picture that holds this much of it.
fn over(seen: Rect, size: [u32; 2], foot: Point, left: bool) -> View {
    let [wide, high] = size.map(|n| n as f32);
    let scale = (wide / seen.width()).min(high / seen.height());
    let foot = pos2(foot.x as f32, foot.y as f32) - seen.center();
    View {
        scale: [if left { -scale } else { scale }, scale],
        shift: [wide / 2.0 + foot.x * scale, high / 2.0 + foot.y * scale],
    }
}

/// The drawing as it was and the character as drawn at the same place, on their way from the graphics card.
pub struct Comparing {
    both: [Asked; 2],
    got: [Option<Vec<u8>>; 2],
    size: [u32; 2],
    seen: [f64; 4],
}

/// Paints both, so that what is different can be counted.
pub fn compare(painter: &Painter, before: &Scene, shown: &Shown) -> Option<Comparing> {
    let [x0, y0, x1, y1] = around(before)?;
    // Some room, for what has grown.
    let room = 0.05 * (x1 - x0).max(y1 - y0).max(1.0);
    let [x0, y0, x1, y1] = [x0 - room, y0 - room, x1 + room, y1 + room];
    let scale = LONG / (x1 - x0).max(y1 - y0);
    let size = [x1 - x0, y1 - y0].map(|n| (n * scale).ceil().max(1.0) as u32);
    let seen = Rect::from_min_max(pos2(x0 as f32, y0 as f32), pos2(x1 as f32, y1 as f32));
    let was = draw::part_of(painter, before, size, seen)?;

    let finished = &shown.finished;
    let c = &finished.character;
    let (foot, back) = foot(shown);
    // Every bone as it is drawn, and in view what is in view while it stands. The shadow is no part of the drawing.
    let mut pose = c.drawn();
    for (shown, rest) in pose.shown.iter_mut().zip(c.rest().shown) {
        *shown &= rest;
    }
    let pieces = c.pieces(&pose, (Affine::scale(0.0), 0.0), &[]);
    let frame = c.draw(&pose, &pieces);
    let view = over(seen, size, foot, back);
    let mut canvas = painter.canvas(size);
    let clear = Some(wgpu::Color::TRANSPARENT);
    painter.draw(&frame, &shown.atlas, &mut canvas, view, clear);
    Some(Comparing {
        both: [&was, &canvas].map(|c| painter.ask(c)),
        got: [None, None],
        size,
        seen: [x0, y0, x1, y1],
    })
}

impl Comparing {
    /// None until both have arrived.
    pub fn answer(&mut self) -> Option<Differs> {
        for (got, asked) in self.got.iter_mut().zip(&self.both) {
            if got.is_none() {
                *got = asked.answer();
            }
        }
        let [Some(was), Some(now)] = &self.got else {
            return None;
        };
        Some(count(was, now, self.size, self.seen))
    }
}

fn count(was: &[u8], now: &[u8], size: [u32; 2], [x0, y0, x1, y1]: [f64; 4]) -> Differs {
    let (mut drawn, mut off) = (0_u32, 0_u32);
    let mut fields = [0_u32; FIELDS * FIELDS];
    let field = |n: usize, long: u32| n * FIELDS / long as usize;
    for (i, (a, b)) in was.chunks(4).zip(now.chunks(4)).enumerate() {
        if a[3] < 128 && b[3] < 128 {
            continue;
        }
        drawn += 1;
        if a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > OFF) {
            off += 1;
            let [x, y] = [i % size[0] as usize, i / size[0] as usize];
            fields[field(y, size[1]) * FIELDS + field(x, size[0])] += 1;
        }
    }
    // Around the fields in which much is different. A soft edge somewhere else would stretch it over everything.
    let most = fields.iter().max().copied().unwrap_or(0);
    let mut at = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for (i, _) in fields.iter().enumerate().filter(|(_, n)| 4 * **n > most) {
        let end = |n: usize, from: f64, to: f64| from + (to - from) * n as f64 / FIELDS as f64;
        let [x, y] = [i % FIELDS, i / FIELDS];
        at[0] = at[0].min(end(x, x0, x1));
        at[1] = at[1].min(end(y, y0, y1));
        at[2] = at[2].max(end(x + 1, x0, x1));
        at[3] = at[3].max(end(y + 1, y0, y1));
    }
    Differs {
        part: f64::from(off) / f64::from(drawn.max(1)),
        at,
    }
}

/// Whether something gets the light ground by itself. Its picture tells that a moment after it was painted.
#[derive(Default)]
pub struct Ground {
    pub light: bool,
    asked: Option<Asked>,
}

impl Ground {
    pub fn ask(&mut self, painter: &Painter, canvas: &Canvas) {
        self.asked = Some(painter.ask(canvas));
    }

    pub fn waits(&self) -> bool {
        self.asked.is_some()
    }

    /// Takes the answer if it is there.
    pub fn look(&mut self) {
        if let Some(pixels) = self.asked.as_ref().and_then(Asked::answer) {
            self.asked = None;
            self.light = wants_light(lost_in_the_dark(&pixels), self.light);
        }
    }
}

/// How much of what is on this picture can hardly be told from the dark ground of the canvas, from 0 to 1.
fn lost_in_the_dark(pixels: &[u8]) -> f64 {
    let bright = |rgb: [f64; 3]| {
        let [r, g, b] = rgb.map(|c| libm::pow(c, 2.2));
        0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
    };
    let ground =
        bright([look::WELL.r(), look::WELL.g(), look::WELL.b()].map(|n| f64::from(n) / 255.0));
    let (mut all, mut lost) = (0.0, 0.0);
    for p in pixels.chunks(4).filter(|p| p[3] > 20) {
        let alpha = f64::from(p[3]) / 255.0;
        let colour = [p[0], p[1], p[2]].map(|n| (f64::from(n) / 255.0 / alpha).min(1.0));
        all += alpha;
        if bright(colour) / ground < 2.2 {
            lost += alpha;
        }
    }
    if all > 0.0 { lost / all } else { 0.0 }
}

/// Whether a drawing gets the light ground by itself. One that has it keeps it until much of it could be seen without.
fn wants_light(lost: f64, has: bool) -> bool {
    lost > if has { 0.35 } else { 0.6 }
}

/// What of a drawing such a picture shows: all of it with some room around, in the shape of the picture.
fn frame(scene: &Scene, size: [u32; 2]) -> Rect {
    let [x0, y0, x1, y1] = around(scene).unwrap_or([0.0, 0.0, 1.0, 1.0]);
    let [wide, high] = size.map(f64::from);
    let scale = (wide / (x1 - x0).max(1.0)).min(high / (y1 - y0).max(1.0)) * FILLS;
    let half = [wide / scale / 2.0, high / scale / 2.0];
    let [x, y] = [(x0 + x1) / 2.0, (y0 + y1) / 2.0];
    Rect::from_min_max(
        pos2((x - half[0]) as f32, (y - half[1]) as f32),
        pos2((x + half[0]) as f32, (y + half[1]) as f32),
    )
}

/// The two small pictures on the card: the drawing before, and the thing that moves.
pub struct Alive {
    /// The card, and the size in pixels.
    of: (usize, [u32; 2]),
    pub before: Option<Canvas>,
    /// The drawing was one of dark lines. What it is now may be bright, if the agent has filled it.
    pub ground: Ground,
    /// What of the drawing lies in that picture.
    frame: Rect,
    /// Where on it the character stands, in this version.
    foot: (u64, Point),
    pub now: Canvas,
    play: Playback,
}

impl Alive {
    /// Where on the picture of the drawing it differs from what it is now, from 0 to 1 in both directions.
    pub fn mark(&self, differs: Differs) -> Option<Rect> {
        let [x0, y0, x1, y1] = differs.at.map(|n| n as f32);
        let to = |x: f32, y: f32| ((pos2(x, y) - self.frame.min) / self.frame.size()).to_pos2();
        differs
            .matters()
            .then(|| Rect::from_min_max(to(x0, y0), to(x1, y1)))
    }

    /// Paints the next moment. `clip` is the one that was asked for.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        old: Option<Alive>,
        painter: &Painter,
        item: usize,
        size: [u32; 2],
        before: &Scene,
        shown: &Shown,
        clip: &str,
        left: bool,
        dt: f64,
    ) -> Alive {
        let c = &shown.finished.character;
        let of = (item, size);
        let mut alive = old.filter(|a| a.of == of).unwrap_or_else(|| {
            let frame = frame(before, size);
            let before = draw::part_of(painter, before, size, frame);
            let mut ground = Ground::default();
            if let Some(before) = &before {
                ground.ask(painter, before);
            }
            Alive {
                of,
                ground,
                before,
                frame,
                foot: (shown.version, foot(shown).0),
                now: painter.canvas(size),
                play: Playback::default(),
            }
        });
        alive.ground.look();
        let clip = c.clip(clip).or(c.clip("idle")).unwrap_or(0);
        if alive.play.clip != clip {
            alive.play.choose(clip);
        }
        alive.play.pass(dt);
        if alive.foot.0 != shown.version {
            alive.foot = (shown.version, foot(shown).0);
        }
        // Where the drawing lies in the picture beside it, so that the two can be compared.
        let view = over(alive.frame, size, alive.foot.1, left);
        let now = alive.play.now(c);
        let clear = Some(wgpu::Color::TRANSPARENT);
        let frame = c.frame(&now.pose, now.playing);
        painter.draw(&frame, &shown.atlas, &mut alive.now, view, clear);
        alive
    }
}
