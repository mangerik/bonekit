//! The character on its stage: a plain sheet, or a sky with grass for who wants to see it in a world.

use bonekit_play::{Character, Pose};
use eframe::egui::{
    Color32, CursorIcon, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use eframe::wgpu;

use crate::agent::{Changes, MOST_NAMES};
use crate::app::Shown;
use crate::look::{self, GROUND, SHEET, WELL};
use crate::paint::{Canvas, Painter, View};
use crate::playback::Now;

/// Pixels of the ground that stay in view under the feet.
const TURF: f32 = 14.0;
const MOST: f32 = 24.0;
/// The character takes this much of the plain sheet in height, its box in width, and the ground lies here in it.
const TALL: f32 = 0.74;
const WIDE: f32 = 0.6;
const LOW: f32 = 0.92;
/// Around the sheet, with room for its name at the top.
const RIM: [f32; 2] = [38.0, 22.0];

const SKY_TOP: Color32 = Color32::from_rgb(0x7f, 0xc3, 0xd0);
const SKY_LOW: Color32 = Color32::from_rgb(0xc4, 0xe5, 0xe3);
const SKY: Color32 = Color32::from_rgb(0xe3, 0xf3, 0xee);
const GRASS: Color32 = Color32::from_rgb(0x7f, 0xb8, 0x62);
const GRASS_LIGHT: Color32 = Color32::from_rgb(0xb9, 0xdb, 0x7c);

/// What the character stands on.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Backdrop {
    #[default]
    Plain,
    Sky,
}

pub struct Stage {
    canvas: Option<Canvas>,
    /// For the pose of the key before.
    shadow: Option<Canvas>,
    /// 1 shows the whole character.
    zoom: f32,
    /// How far the view was dragged.
    moved: Vec2,
    pub bones: bool,
    pub backdrop: Backdrop,
}

impl Default for Stage {
    fn default() -> Self {
        Stage {
            canvas: None,
            shadow: None,
            zoom: 1.0,
            moved: Vec2::ZERO,
            bones: false,
            backdrop: Backdrop::default(),
        }
    }
}

/// From the drawing to the window.
#[derive(Clone, Copy)]
pub struct Place {
    pub foot: Pos2,
    /// Negative x while it faces left.
    pub scale: Vec2,
    /// The point of the drawing that stands at `foot`.
    pub origin: [f64; 2],
}

impl Place {
    /// A point of the drawing, as character.toml counts.
    pub fn at(&self, p: [f64; 2]) -> Pos2 {
        let from = [p[0] - self.origin[0], p[1] - self.origin[1]];
        self.posed(kurbo::Vec2::new(from[0], from[1]))
    }

    /// A point counted from the one under the character, as poses count.
    pub fn posed(&self, p: kurbo::Vec2) -> Pos2 {
        self.foot + vec2(p.x as f32, p.y as f32) * self.scale
    }
}

impl Stage {
    pub fn on(backdrop: Backdrop) -> Stage {
        Stage {
            backdrop,
            ..Stage::default()
        }
    }

    pub fn fit(&mut self) {
        self.zoom = 1.0;
        self.moved = Vec2::ZERO;
    }

    /// The middle of the ground.
    fn home(&self, r: Rect) -> Pos2 {
        match self.backdrop {
            Backdrop::Plain => {
                let side = side(r);
                let top = r.top() + RIM[0] + (r.height() - RIM[0] - RIM[1] - side) / 2.0;
                pos2(r.center().x, top + side * LOW)
            }
            Backdrop::Sky => pos2(r.center().x, r.bottom() - TURF),
        }
    }

    /// Where the character stands in `r`.
    pub fn place(&self, r: Rect, c: &Character, left: bool) -> Place {
        let [low, high] = c.bounds;
        let (tall, wide) = match self.backdrop {
            Backdrop::Plain => (side(r) * TALL, side(r) * WIDE),
            Backdrop::Sky => ((r.height() - 110.0).max(80.0), r.width() * 0.5),
        };
        let scale = (tall / -low[1]).min(wide / (high[0] - low[0])) * self.zoom;
        let middle = (low[0] + high[0]) / 2.0 * scale;
        let middle = if left { -middle } else { middle };
        let foot = self.home(r) - vec2(middle, 0.0);
        Place {
            foot: foot + self.moved,
            scale: vec2(if left { -scale } else { scale }, scale),
            origin: [0.0; 2],
        }
    }

    /// The plain sheet, which is moved and made larger with the character.
    fn sheet(&self, r: Rect) -> Rect {
        let side = side(r) * self.zoom;
        let foot = self.home(r) + self.moved;
        Rect::from_min_size(foot - vec2(side / 2.0, side * LOW), Vec2::splat(side))
    }

    /// Zooms towards a point of the window.
    pub fn zoom(&mut self, r: Rect, by: f32, at: Pos2) {
        let new = (self.zoom * by).clamp(0.4, MOST);
        let by = new / self.zoom;
        self.zoom = new;
        // What lies under the pointer stays there.
        let from = at - self.home(r) - self.moved;
        self.moved += from * (1.0 - by);
    }

    /// The sky takes the wheel, and the hand that moves the view unless that holds something else.
    pub fn interact(&mut self, ui: &Ui, r: Rect, held: bool) -> Response {
        let response = ui.interact(r, ui.scope_id().with("stage"), Sense::click_and_drag());
        if response.dragged() && !held {
            self.moved += response.drag_delta();
            ui.set_cursor_icon(CursorIcon::Grabbing);
        }
        if response.double_clicked() && !held {
            self.fit();
        }
        if let Some(at) = response.hover_pos() {
            let (wheel, pinch) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
            let by = pinch * (wheel / 240.0).exp2();
            if by != 1.0 {
                self.zoom(r, by, at);
            }
        }
        response
    }

    /// What is behind the character. `name` and `about` stand above it.
    pub fn back(&self, ui: &Ui, r: Rect, name: &str, about: &str) {
        let p = ui.painter().with_clip_rect(r);
        let corner = match self.backdrop {
            Backdrop::Plain => {
                p.rect_filled(r, 0.0, WELL);
                let sheet = self.sheet(r);
                for (grow, strength) in [(2.0, 0.3), (8.0, 0.14), (18.0, 0.08)] {
                    let shade = sheet.translate(vec2(0.0, grow)).expand(grow);
                    p.rect_filled(shade, grow, Color32::BLACK.gamma_multiply(strength));
                }
                p.rect_filled(sheet, 0.0, SHEET);
                let edge = Stroke::new(1.0, Color32::BLACK);
                p.rect_stroke(sheet, 0.0, edge, StrokeKind::Outside);
                sheet.left_top() - vec2(0.0, 8.0)
            }
            Backdrop::Sky => {
                let stops = [(0.0, SKY_TOP), (0.62, SKY_LOW), (1.0, SKY)];
                look::gradient(&p, r, &stops);
                return;
            }
        };
        let bottom = eframe::egui::Align2::LEFT_BOTTOM;
        let end = look::text(&p, corner, bottom, name, look::MEDIUM, 11.0, look::BRIGHT);
        let at = pos2(end.right() + 8.0, corner.y);
        look::text(&p, at, bottom, about, look::TEXT, 11.0, look::SOFT);
    }

    /// What it stands on. It passes under a character that walks, so its feet stand still on it.
    pub fn ground(&self, ui: &Ui, r: Rect, way: f32) {
        match self.backdrop {
            Backdrop::Plain => self.line(ui, r, way),
            Backdrop::Sky => self.turf(ui, r, way),
        }
    }

    fn line(&self, ui: &Ui, r: Rect, way: f32) {
        let sheet = self.sheet(r);
        let p = ui.painter().with_clip_rect(r.intersect(sheet));
        let y = sheet.top() + sheet.height() * LOW;
        p.hline(sheet.x_range(), y, Stroke::new(1.0, GROUND));
        // Small strokes under it, or nobody would see that it moves.
        let step = 24.0 * self.zoom;
        let mut x = sheet.left() - way.rem_euclid(step);
        while x < sheet.right() {
            let ends = [pos2(x, y), pos2(x - 5.0, y + 6.0)];
            p.line_segment(ends, Stroke::new(1.0, GROUND.gamma_multiply(0.45)));
            x += step;
        }
    }

    fn turf(&self, ui: &Ui, r: Rect, way: f32) {
        let p = ui.painter().with_clip_rect(r);
        let y = r.bottom() - TURF + 8.0;
        let shift = way.rem_euclid(22.0);
        let mut x = r.left() - 22.0 - shift;
        while x < r.right() + 24.0 {
            p.circle_filled(pos2(x, y + 3.0), 11.0, GRASS);
            x += 22.0;
        }
        p.rect_filled(r.with_min_y(y - 8.0), 0.0, GRASS);
        p.rect_filled(r.with_min_y(y - 10.0).with_max_y(y - 6.0), 0.0, GRASS_LIGHT);
        let mut x = r.left() - 240.0 - way.rem_euclid(1200.0);
        let mut n = 0;
        while x < r.right() + 60.0 {
            flower(&p, pos2(x, y - 9.0), n % 3 == 1);
            x += [170.0, 310.0, 240.0, 290.0, 190.0][n % 5];
            n += 1;
        }
    }

    pub fn character(
        &mut self,
        ui: &Ui,
        r: Rect,
        painter: &Painter,
        shown: &Shown,
        now: &Now,
        place: Place,
    ) {
        let zoom = ui.pixels_per_point();
        let size = [r.width(), r.height()].map(|n| (n * zoom).round().max(1.0) as u32);
        if self.canvas.as_ref().is_none_or(|c| c.size() != size) {
            self.canvas = Some(painter.canvas(size));
        }
        let canvas = self.canvas.as_mut().expect("made above");
        let view = View {
            scale: (place.scale * zoom).into(),
            shift: ((place.foot - r.min) * zoom).into(),
        };
        let c = &shown.finished.character;
        let clear = Some(wgpu::Color::TRANSPARENT);
        if let Some(pose) = &now.shadow {
            if self.shadow.as_ref().is_none_or(|c| c.size() != size) {
                self.shadow = Some(painter.canvas(size));
            }
            let canvas = self.shadow.as_mut().expect("made above");
            painter.draw(&c.frame(pose, None), &shown.atlas, canvas, view, clear);
            let faint = Color32::WHITE.gamma_multiply(0.24);
            ui.painter().image(canvas.id, r, look::whole(), faint);
        }
        let frame = c.frame(&now.pose, now.playing);
        painter.draw(&frame, &shown.atlas, canvas, view, clear);
        ui.painter()
            .image(canvas.id, r, look::whole(), Color32::WHITE);
    }

    /// Rings around the parts and joints that somebody else has changed.
    pub fn news(&self, ui: &Ui, r: Rect, c: &Character, pose: &Pose, place: Place, news: &Changes) {
        let p = ui.painter().with_clip_rect(r);
        let moves = c.moves(pose);
        // In the middle of what a bone carries, because a joint may lie at the edge of it.
        let middle = |bone: usize| {
            let mut sum = (Vec2::ZERO, 0.0);
            for skin in &c.skins {
                for (_, first, values) in skin.weights.iter().filter(|w| w.0 == bone) {
                    for (i, _) in values.iter().enumerate().filter(|(_, w)| **w > 0.5) {
                        sum = (sum.0 + Vec2::from(skin.mesh.points[first + i]), sum.1 + 1.0);
                    }
                }
            }
            let at = if sum.1 > 0.0 {
                let at = sum.0 / sum.1;
                moves[bone] * kurbo::Point::new(at.x.into(), at.y.into())
            } else {
                moves[bone] * c.joints[bone].to_point()
            };
            place.posed(at.to_vec2())
        };
        let mut marks: Vec<(Pos2, &str)> = vec![];
        for (part, bones) in &news.parts {
            let bones = bones.iter().filter_map(|b| c.bone(b));
            marks.extend(bones.take(1).map(|b| (middle(b), &part[..])));
        }
        let joints = news.joints.iter().filter_map(|j| Some((c.bone(j)?, j)));
        let placed = c.placed(pose);
        marks.extend(joints.map(|(b, name)| (place.posed(placed[b].translation()), &name[..])));
        let face = c.file.head.face.as_ref().filter(|_| news.face);
        if let Some(bone) = face.and_then(|f| c.bone(&f.bone)) {
            marks.push((middle(bone), "face"));
        }
        let few = marks.len() <= MOST_NAMES;
        for (at, name) in marks {
            look::news(&p, at, few.then_some(name));
        }
    }

    /// Every bone as a line from its joint to the next ones.
    pub fn skeleton(&self, ui: &Ui, r: Rect, c: &Character, pose: &Pose, place: Place) {
        let p = ui.painter().with_clip_rect(r);
        let joints: Vec<Pos2> = c
            .placed(pose)
            .iter()
            .map(|m| place.posed(m.translation()))
            .collect();
        let links = || {
            c.parents
                .iter()
                .enumerate()
                .filter_map(|(i, p)| Some((i, (*p)?)))
        };
        // Root only says where the character stands.
        let links = || links().filter(|(_, parent)| c.parents[*parent].is_some());
        for (i, parent) in links() {
            look::bone(&p, [joints[parent], joints[i]], 1.6, Color32::WHITE);
        }
        for at in &joints {
            look::pin(&p, *at, 2.6, Color32::WHITE);
        }
    }
}

/// How high and wide the plain sheet is when all of it is in view.
fn side(r: Rect) -> f32 {
    (r.height() - RIM[0] - RIM[1])
        .min(r.width() - 2.0 * RIM[1])
        .max(80.0)
}

fn flower(p: &eframe::egui::Painter, at: Pos2, pink: bool) {
    let leaf = Color32::from_rgb(0x5d, 0x9c, 0x52);
    let head = at - vec2(0.0, 13.0);
    p.line_segment([at + vec2(0.0, 4.0), head], Stroke::new(2.5, leaf));
    let petal = if pink {
        Color32::from_rgb(0xf4, 0xb6, 0xb6)
    } else {
        Color32::WHITE
    };
    for i in 0..5 {
        let way = Vec2::angled(std::f32::consts::TAU * i as f32 / 5.0 - 1.57);
        p.circle_filled(head + 4.6 * way, 3.8, petal);
    }
    p.circle_filled(head, 3.0, look::GOLD);
}
