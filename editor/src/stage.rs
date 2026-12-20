//! The character on its stage: a plain sheet, or a sky with grass for who wants to see it in a world.

use bonekit_play::{Character, Pose};
use eframe::egui::epaint::TextShape;
use eframe::egui::{
    Align2, Color32, CursorIcon, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2,
    vec2,
};
use eframe::wgpu;

use crate::agent::{Changes, MOST_NAMES};
use crate::app::Shown;
use crate::icons::icon;
use crate::look::{
    self, BRIGHT, CHOSEN, FAINT, GOLD, GROUND, MUTED, SHEET, SIZE, SMALL, SOFT, TEXT, WELL,
};
use crate::paint::{Canvas, Painter, View};
use crate::playback::Now;
use crate::settings;

/// Pixels of the ground that stay in view under the feet.
const TURF: f32 = 14.0;
const MOST: f32 = 24.0;
/// The character takes this much of the plain sheet in height, its box in width, and the ground lies here in it.
const TALL: f32 = 0.74;
const WIDE: f32 = 0.6;
const LOW: f32 = 0.92;
/// Around the sheet, with room for its name at the top.
const RIM: [f32; 2] = [32.0, 18.0];
/// How wide the rulers are.
pub const RULE: f32 = 20.0;
/// A row of the list of what is shown.
const ROW: f32 = look::LANE;
const STRIP: Color32 = Color32::from_rgb(0x1d, 0x1e, 0x22);
const BODY: Color32 = Color32::from_rgb(0x2f, 0x9e, 0x74);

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
    pub shows: Shows,
    /// The list of what is shown is open. None while nobody has said so, then it goes by the room there is.
    list: Option<bool>,
}

/// What is drawn on the stage beside the character.
#[derive(Clone, Copy)]
pub struct Shows {
    pub hit: bool,
    pub body: bool,
    pub ground: bool,
    /// The pose of the key before, behind the one in hand.
    pub before: bool,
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
            shows: Shows {
                hit: true,
                body: false,
                ground: true,
                before: true,
            },
            list: None,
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

    /// The point of the drawing that lies here, as character.toml counts.
    pub fn back(&self, at: Pos2) -> [f64; 2] {
        let by = (at - self.foot) / self.scale;
        [
            self.origin[0] + f64::from(by.x),
            self.origin[1] + f64::from(by.y),
        ]
    }

    /// A box that is counted from the point under the character.
    fn frame(&self, [x, y, wide, high]: [f64; 4]) -> Rect {
        let corner = self.posed(kurbo::Vec2::new(x, y));
        Rect::from_two_pos(corner, self.posed(kurbo::Vec2::new(x + wide, y + high)))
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
        let end = look::text(&p, corner, bottom, name, look::MEDIUM, SMALL, look::BRIGHT);
        let at = pos2(end.right() + 8.0, corner.y);
        look::text(&p, at, bottom, about, look::TEXT, SMALL, look::SOFT);
    }

    /// What it stands on. It passes under a character that walks, so its feet stand still on it.
    pub fn ground(&self, ui: &Ui, r: Rect, way: f32) {
        match self.backdrop {
            Backdrop::Plain if self.shows.ground => self.line(ui, r, way),
            Backdrop::Plain => {}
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

    /// The boxes of the game: what touches walls, and what an attack hits. `clip` with the second in it.
    pub fn boxes(&self, ui: &Ui, r: Rect, c: &Character, place: Place, clip: Option<(usize, f64)>) {
        let p = ui.painter().with_clip_rect(r);
        let draw = |r: Rect, color: Color32, name: &str| {
            let corners = [
                r.left_top(),
                r.right_top(),
                r.right_bottom(),
                r.left_bottom(),
                r.left_top(),
            ];
            p.extend(eframe::egui::Shape::dashed_line(
                &corners,
                Stroke::new(1.4, color),
                6.0,
                4.0,
            ));
            let text =
                p.layout_no_wrap(name.into(), look::font(look::MEDIUM, SMALL), Color32::WHITE);
            let size = text.size() + vec2(12.0, 5.0);
            let tag = Rect::from_min_size(r.right_top() - size, size);
            p.rect_filled(tag, 3.0, color);
            p.galley(tag.min + vec2(6.0, 2.5), text, Color32::WHITE);
        };
        if self.shows.body {
            let [wide, high] = c.file.head.collision;
            draw(place.frame([-wide / 2.0, -high, wide, high]), BODY, "Body");
        }
        let action = clip.and_then(|(i, second)| Some((c.clips[i].action.as_ref()?, second)));
        if let Some((action, second)) = action.filter(|_| self.shows.hit)
            && let Some(hit) = action.hit
        {
            let frame = place.frame(hit);
            let red = Color32::from_rgb(0xe2, 0x4a, 0x3b);
            if action
                .active
                .is_some_and(|[a, b]| (a..=b).contains(&second))
            {
                p.rect_filled(frame, 0.0, red.gamma_multiply(0.12));
            }
            draw(frame, red, "Hit area");
        }
    }

    /// Two rulers in the units of the drawing, with the place of the pointer.
    pub fn rulers(&self, ui: &Ui, r: Rect, place: Place) {
        let p = ui.painter();
        let top = Rect::from_min_max(r.min - vec2(0.0, RULE), r.right_top());
        let left = Rect::from_min_max(r.min - vec2(RULE, 0.0), r.left_bottom());
        let corner = Rect::from_min_max(r.min - vec2(RULE, RULE), r.min);
        for strip in [top, left, corner] {
            p.rect_filled(strip, 0.0, STRIP);
        }
        let line = Stroke::new(1.0, look::LINE);
        p.hline(corner.left()..=r.right(), r.top() - 0.5, line);
        p.vline(r.left() - 0.5, corner.top()..=r.bottom(), line);
        let steps = [5, 10, 20, 50, 100, 200, 500, 1000];
        let scale = place.scale.y;
        let step = steps.into_iter().find(|s| *s as f32 * scale >= 56.0);
        let step = step.unwrap_or(2000);
        let small = f64::from(step) / 5.0;
        let mark = Stroke::new(1.0, Color32::from_rgb(0x4a, 0x4d, 0x55));
        for (axis, strip) in [(0, top), (1, left)] {
            let p = p.with_clip_rect(strip);
            let ends = [place.back(r.min)[axis], place.back(r.max)[axis]];
            let from = (ends[0].min(ends[1]) / small).floor() as i32;
            let to = (ends[0].max(ends[1]) / small).ceil() as i32;
            for n in from..=to {
                let value = f64::from(n) * small;
                let mut point = [0.0; 2];
                point[axis] = value;
                let at = place.at(point);
                let whole = n % 5 == 0;
                let long = if whole { 9.0 } else { 5.0 };
                match axis {
                    0 => p.vline(at.x, (strip.bottom() - long)..=strip.bottom(), mark),
                    _ => p.hline((strip.right() - long)..=strip.right(), at.y, mark),
                };
                if !whole {
                    continue;
                }
                let text = look::figure(value, 0);
                let text = p.layout_no_wrap(text, look::font(TEXT, 9.5), MUTED);
                match axis {
                    0 => p.galley(pos2(at.x + 4.0, strip.top() + 1.0), text, MUTED),
                    _ => {
                        let corner = pos2(strip.left() + 1.0, at.y - 4.0);
                        let turned = TextShape::new(corner, text, MUTED);
                        p.add(turned.with_angle(-std::f32::consts::FRAC_PI_2));
                    }
                }
            }
        }
        if let Some(at) = ui
            .input(|i| i.pointer.hover_pos())
            .filter(|at| r.contains(*at))
        {
            let here = Stroke::new(1.0, GOLD);
            p.vline(at.x, top.y_range(), here);
            p.hline(left.x_range(), at.y, here);
        }
    }

    /// The list of what is drawn beside the character, with a switch for each. `hits` if this clip has a hit area, and
    /// `poses` if there may be a moment before. Only who watches can turn it round: a character that is posed faces as it
    /// was drawn, and its bones are always in view.
    pub fn switches(
        &mut self,
        ui: &Ui,
        r: Rect,
        hits: bool,
        [watches, poses]: [bool; 2],
        left: &mut bool,
    ) {
        let open = self.list.unwrap_or(r.width() > 760.0);
        let eye = Rect::from_min_size(r.right_top() + vec2(-38.0, 10.0), vec2(28.0, 28.0));
        let p = ui.painter();
        if !open {
            look::float(p, eye);
            let response = look::tool(ui, eye, "eye", "Shown on the stage", "", None);
            if response.clicked() {
                self.list = Some(true);
            }
            return;
        }
        let plain = self.backdrop == Backdrop::Plain;
        let high = 34.0 + ROW * 7.0 + 4.0;
        let card = Rect::from_min_size(r.right_top() + vec2(-180.0, 10.0), vec2(170.0, high));
        ui.interact(
            card,
            ui.scope_id().with("switches"),
            Sense::click_and_drag(),
        );
        look::float(p, card);
        let at = card.min + vec2(12.0, 16.0);
        look::text(
            p,
            at,
            Align2::LEFT_CENTER,
            "Shown on the stage",
            TEXT,
            SMALL,
            MUTED,
        );
        let close = Rect::from_center_size(card.right_top() + vec2(-14.0, 16.0), vec2(20.0, 20.0));
        if look::tool(ui, close, "chevron-down", "Fold the list", "", None).clicked() {
            self.list = Some(false);
        }
        let mut sky = !plain;
        let Shows {
            hit,
            body,
            ground,
            before,
        } = &mut self.shows;
        let rows = [
            ("Bones", &mut self.bones, watches),
            ("Hit area", hit, hits),
            ("Body", body, true),
            ("Ground", ground, plain),
            ("Moment before", before, poses),
            ("Facing left", left, watches),
            ("Sky and grass", &mut sky, true),
        ];
        for (i, (name, on, there)) in rows.into_iter().enumerate() {
            let at = card.min + vec2(4.0, 32.0 + ROW * i as f32);
            let row = Rect::from_min_size(at, vec2(162.0, ROW));
            let y = row.center().y;
            let lit = *on && there;
            let mut words = match (there, lit) {
                (false, _) => FAINT,
                (_, true) => BRIGHT,
                _ => MUTED,
            };
            if there {
                let response = look::press(ui, row, name, Some(*on));
                if response.hovered() {
                    words = BRIGHT;
                    p.rect_filled(row, 6.0, CHOSEN);
                }
                look::focus(p, &response, row, 6.0);
                if response.clicked() {
                    *on = !*on;
                }
            }
            let at = pos2(row.left() + 8.0, y);
            look::text(p, at, Align2::LEFT_CENTER, name, TEXT, SIZE, words);
            let eye = if *on { "eye" } else { "eye-off" };
            let color = if there { SOFT } else { FAINT };
            icon(p, pos2(row.right() - 14.0, y), eye, 13.0, color);
        }
        if sky == plain {
            self.backdrop = if sky { Backdrop::Sky } else { Backdrop::Plain };
            settings::set_backdrop(self.backdrop);
        }
    }

    /// How large the character is, and all of it again.
    pub fn zooms(&mut self, ui: &Ui, r: Rect, place: Place) {
        let card = Rect::from_min_size(r.max - vec2(138.0, 40.0), vec2(128.0, 30.0));
        let p = ui.painter();
        ui.interact(card, ui.scope_id().with("zooms"), Sense::click_and_drag());
        look::float(p, card);
        let place_of = |x: f32| {
            let middle = pos2(card.left() + x, card.center().y);
            Rect::from_center_size(middle, vec2(26.0, 24.0))
        };
        if look::tool(ui, place_of(16.0), "minus", "Smaller", "−", None).clicked() {
            self.zoom(r, 0.8, r.center());
        }
        let size = format!("{:.0}%", place.scale.y * 100.0);
        let middle = pos2(card.left() + 50.0, card.center().y);
        look::text(p, middle, Align2::CENTER_CENTER, &size, TEXT, SIZE, BRIGHT);
        if look::tool(ui, place_of(84.0), "plus", "Larger", "+", None).clicked() {
            self.zoom(r, 1.25, r.center());
        }
        if look::tool(ui, place_of(111.0), "maximize", "All of it", "0", None).clicked() {
            self.fit();
        }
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
