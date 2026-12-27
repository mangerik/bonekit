//! The character on its stage: a plain sheet, or a sky with grass for who wants to see it in a world.

use bonekit_play::{Character, Pose};
use eframe::egui::epaint::TextShape;
use eframe::egui::{
    Align2, Color32, ColorImage, CursorIcon, Id, Pos2, Rect, Response, Sense, Shadow, Shape,
    Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2,
};
use eframe::wgpu;

use crate::agent::Changes;
use crate::app::Shown;
use crate::icons::icon;
use crate::look::{
    self, ACCENT_LIGHT, BRIGHT, CHOSEN, EDGE, FAINT, GROUND, HIT, INK, LINE, MUTED, PANEL, SHEET,
    SIZE, SMALL, SOFT, TEXT, WELL,
};
use crate::paint::{Canvas, Painter, View, Wipe};
use crate::playback::Now;
use crate::settings;
use crate::show::{Pen, Stretch};

/// Pixels of the ground that stay in view under the feet.
const TURF: f32 = 14.0;
const MOST: f32 = 24.0;
/// The character takes this much of the plain sheet in height and in width, and everything that belongs to it, also what
/// is hidden most of the time, this much in width. The ground lies at `LOW`.
const TALL: f32 = 0.62;
const WIDE: f32 = 0.8;
const ALL: f32 = 1.02;
const LOW: f32 = 0.925;
/// How wide the rulers are.
pub const RULE: f32 = 20.0;
/// Between the edge of the stage and what floats over it.
const RIM: f32 = 14.0;
/// A row of the list of what is shown.
const ROW: f32 = look::ROW;
/// Between two dots of the dark ground.
const DOTS: f32 = 20.0;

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

/// A button beside the others, at `beside`, that brings the numbers into the place of the chat. True when it was pressed.
pub fn shows_numbers(ui: &Ui, r: Rect, beside: Rect) -> bool {
    let p = ui.painter().with_clip_rect(r);
    let words = p.layout_no_wrap("Numbers".into(), look::font(TEXT, SIZE), BRIGHT);
    let size = vec2(words.size().x + 40.0, beside.height());
    let card = Rect::from_min_size(beside.left_top() - vec2(size.x + 8.0, 0.0), size);
    look::float(&p, card);
    let response = look::press(ui, card, "Show the numbers", None);
    if response.hovered() {
        p.rect_filled(card.shrink(2.0), 6.0, CHOSEN);
    }
    let at = card.left_center() + vec2(16.0, 0.0);
    icon(&p, at, "sliders-horizontal", 14.0, SOFT);
    let at = pos2(card.left() + 30.0, card.center().y - words.size().y / 2.0);
    p.galley(at, words, BRIGHT);
    look::focus(&p, &response, card, 8.0);
    let about = "Show the numbers in the place of the chat";
    response.on_hover_text(about).clicked()
}

/// Why something of the plain sheet is off.
const WITH_SKY: &str = "Not with sky and grass";

/// One of the tools at the left of the stage.
pub struct Tool {
    pub picture: &'static str,
    pub name: &'static str,
    pub key: &'static str,
    /// Whether it is on, for one that stays on.
    pub on: Option<bool>,
    /// Why it cannot be used now.
    pub off: Option<&'static str>,
}

pub struct Stage {
    canvas: Option<Canvas>,
    /// For the pose of the key before.
    shadow: Option<Canvas>,
    /// 1 shows the whole character.
    zoom: f32,
    /// How far the view was dragged.
    moved: Vec2,
    /// So many px at the left of the stage lie under something else now.
    pub covered: f32,
    /// The bones are drawn: while the character is watched, and while it is posed.
    pub bones: [bool; 2],
    pub backdrop: Backdrop,
    pub shows: Shows,
    /// What is tried stands on a dark page.
    pub dark: bool,
    /// The list of what is shown is open.
    list: bool,
}

/// What is drawn on the stage beside the character.
#[derive(Clone, Copy)]
pub struct Shows {
    pub hit: bool,
    pub body: bool,
    pub ground: bool,
    /// The pose of the key before, behind the one in hand.
    pub before: bool,
    pub grid: bool,
    pub rulers: bool,
    /// What an agent does, by its pointers.
    pub agent: bool,
    /// A small picture beside each move in the list.
    pub moves: bool,
}

impl Default for Stage {
    fn default() -> Self {
        Stage {
            canvas: None,
            shadow: None,
            zoom: 1.0,
            moved: Vec2::ZERO,
            covered: 0.0,
            bones: [false, true],
            backdrop: Backdrop::default(),
            shows: Shows {
                hit: true,
                body: false,
                ground: true,
                before: false,
                grid: false,
                rulers: false,
                agent: true,
                moves: true,
            },
            dark: false,
            list: false,
        }
    }
}

/// From the drawing to the window.
#[derive(Clone, Copy, PartialEq)]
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
    pub fn frame(&self, [x, y, wide, high]: [f64; 4]) -> Rect {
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

    /// What nothing lies over.
    pub fn free(&self, r: Rect) -> Rect {
        r.with_min_x(r.left() + self.covered)
    }

    /// The middle of the ground.
    fn home(&self, r: Rect) -> Pos2 {
        match self.backdrop {
            Backdrop::Plain => {
                let board = board(self.free(r));
                pos2(board.center().x, board.top() + board.height() * LOW)
            }
            Backdrop::Sky => pos2(r.center().x, r.bottom() - TURF),
        }
    }

    /// Where the character stands in `r`.
    pub fn place(&self, r: Rect, c: &Character, left: bool) -> Place {
        let [mut low, mut high] = c.bounds;
        // Where its strikes reach belongs to it too.
        let strikes = c.clips.iter().filter_map(|c| c.action.as_ref()?.hit);
        for [x, _, wide, _] in strikes {
            low[0] = low[0].min(x as f32);
            high[0] = high[0].max((x + wide) as f32);
        }
        let (tall, wide, all) = match self.backdrop {
            Backdrop::Plain => {
                let size = board(r).size();
                (size.y * TALL, size.x * WIDE, size.x * ALL)
            }
            Backdrop::Sky => {
                let wide = r.width() * 0.5;
                ((r.height() - 110.0).max(80.0), wide, 1.5 * wide)
            }
        };
        let [from, to] = usual(c);
        let scale = (tall / -from[1].min(-1.0))
            .min(wide / (to[0] - from[0]).max(1.0))
            .min(all / (high[0] - low[0]).max(1.0))
            * self.zoom;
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
    pub fn sheet(&self, r: Rect) -> Rect {
        let size = board(self.free(r)).size() * self.zoom;
        let foot = self.home(r) + self.moved;
        Rect::from_min_size(foot - vec2(size.x / 2.0, size.y * LOW), size)
    }

    /// What is shown on it is the same for all characters, only the view is their own.
    pub fn shows_like(&mut self, other: &Stage) {
        self.bones = other.bones;
        self.backdrop = other.backdrop;
        self.shows = other.shows;
        self.dark = other.dark;
    }

    /// Out of view. Its pictures are as large as the stage, and are painted again in the next frame that needs them.
    pub fn rest(&mut self) {
        self.canvas = None;
        self.shadow = None;
        self.list = false;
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

    /// What is behind the character, on a sheet of this colour. `name` and `about` stand above it.
    pub fn back(&self, ui: &Ui, r: Rect, name: &str, about: &str, color: Color32) {
        let p = ui.painter().with_clip_rect(r);
        let corner = match self.backdrop {
            Backdrop::Plain => {
                p.rect_filled(r, 0.0, WELL);
                dots(ui, &p, r);
                let sheet = self.sheet(r);
                let shade = Shadow {
                    offset: [0, 18],
                    blur: 80,
                    spread: 0,
                    color: Color32::from_black_alpha(115),
                };
                p.add(shade.as_shape(sheet, 4.0));
                let edge = Stroke::new(1.0, Color32::from_black_alpha(153));
                p.rect(sheet, 4.0, color, edge, StrokeKind::Outside);
                sheet.left_top() - vec2(0.0, 15.5)
            }
            Backdrop::Sky => {
                let stops = [(0.0, SKY_TOP), (0.62, SKY_LOW), (1.0, SKY)];
                look::gradient(&p, r, &stops);
                return;
            }
        };
        let side = Align2::LEFT_CENTER;
        let end = look::text(&p, corner, side, name, look::MEDIUM, SIZE, SOFT);
        let at = pos2(end.right() + 8.0, corner.y);
        look::text(&p, at, side, about, TEXT, SIZE, MUTED);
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
        look::hair_across(&p, sheet.x_range(), y, GROUND.gamma_multiply(0.35));
        if way == 0.0 {
            return;
        }
        // Small strokes under it, or nobody would see that it moves.
        let step = 24.0 * self.zoom;
        let mut x = sheet.left() - way.rem_euclid(step);
        while x < sheet.right() {
            let ends = [pos2(x, y), pos2(x - 5.0, y + 6.0)];
            p.line_segment(ends, Stroke::new(1.0, GROUND.gamma_multiply(0.3)));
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

    #[allow(clippy::too_many_arguments)]
    pub fn character(
        &mut self,
        ui: &Ui,
        r: Rect,
        painter: &Painter,
        shown: &Shown,
        now: &Now,
        place: Place,
        drawn: Option<(&Shown, Vec<Stretch>)>,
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
        if let Some((before, stretches)) = drawn {
            let mut clear = clear;
            for s in stretches {
                let atlas = if s.old { &before.atlas } else { &shown.atlas };
                let wipe = s.wipe.map(|w| Wipe {
                    middle: ((w.middle - r.min) * zoom).to_pos2(),
                    radius: w.radius * zoom,
                    soft: w.soft * zoom,
                });
                painter.draw_within(&s.frame, atlas, canvas, view, clear.take(), wipe);
            }
        } else {
            let frame = c.frame(&now.pose, now.playing);
            painter.draw(&frame, &shown.atlas, canvas, view, clear);
        }
        ui.painter()
            .image(canvas.id, r, look::whole(), Color32::WHITE);
    }

    /// The outlines of parts that are drawn just now.
    pub fn pens(&self, ui: &Ui, r: Rect, pens: Vec<Pen>) {
        let p = ui.painter().with_clip_rect(r);
        for pen in pens {
            let ends = [pen.points.first(), pen.points.last()];
            for at in ends.into_iter().flatten() {
                p.circle_filled(*at, pen.width / 2.0, pen.color);
            }
            p.add(Shape::line(pen.points, Stroke::new(pen.width, pen.color)));
        }
    }

    /// The boxes of the game: what touches walls, and what an attack hits. `clip` with the second in it.
    pub fn boxes(&self, ui: &Ui, r: Rect, c: &Character, place: Place, clip: Option<(usize, f64)>) {
        let p = ui.painter().with_clip_rect(r);
        // The name stands outside of the box, where the character is not: `left` or right of its upper corner.
        let draw = |frame: Rect, color: Color32, name: &str, left: bool| {
            let corners = [
                frame.left_top(),
                frame.right_top(),
                frame.right_bottom(),
                frame.left_bottom(),
                frame.left_top(),
            ];
            let line = Stroke::new(1.0, color);
            p.extend(Shape::dashed_line(&corners, line, 4.0, 3.0));
            let font = look::font(look::MEDIUM, 11.0);
            let text = p.layout_no_wrap(name.into(), font, color);
            let size = text.size();
            let beside = match left {
                true => frame.left_top() - vec2(size.x + 7.0, 0.0),
                false => frame.right_top() + vec2(7.0, 0.0),
            };
            let room = match self.backdrop {
                Backdrop::Plain => r.intersect(self.sheet(r)),
                Backdrop::Sky => r,
            };
            let at = match room.contains_rect(Rect::from_min_size(beside, size)) {
                true => beside,
                // Above the same corner if there is no room beside it.
                false if left => frame.left_top() - vec2(0.0, size.y + 4.0),
                false => frame.right_top() - vec2(size.x, size.y + 4.0),
            };
            p.galley(at, text, color);
        };
        if self.shows.body && !c.is_mascot() {
            let [wide, high] = c.file.head.collision;
            let body = place.frame([-wide / 2.0, -high, wide, high]);
            draw(body, GROUND, "Body", true);
        }
        let action = clip.and_then(|(i, second)| Some((c.clips[i].action.as_ref()?, second)));
        if let Some((action, second)) = action.filter(|_| self.shows.hit)
            && let Some(hit) = action.hit
        {
            let frame = place.frame(hit);
            let hits = |[a, b]: [f64; 2]| (a..=b).contains(&second);
            if action.active.is_some_and(hits) {
                p.rect_filled(frame, 2.0, HIT.gamma_multiply(0.06));
            }
            draw(frame, HIT, "Hit area", false);
        }
    }

    /// Lines in the units of the drawing over the sheet.
    pub fn grid(&self, ui: &Ui, r: Rect, place: Place) {
        if !self.shows.grid || self.backdrop != Backdrop::Plain {
            return;
        }
        let sheet = r.intersect(self.sheet(r));
        let p = ui.painter().with_clip_rect(sheet);
        let small = step(place) / 5.0;
        for axis in 0..2 {
            let ends = [place.back(sheet.min)[axis], place.back(sheet.max)[axis]];
            let from = (ends[0].min(ends[1]) / small).floor() as i32;
            let to = (ends[0].max(ends[1]) / small).ceil() as i32;
            for n in from..=to {
                let mut point = [0.0; 2];
                point[axis] = f64::from(n) * small;
                let at = place.at(point);
                let color = INK.gamma_multiply(if n % 5 == 0 { 0.14 } else { 0.05 });
                match axis {
                    0 => look::hair_down(&p, at.x, sheet.y_range(), color),
                    _ => look::hair_across(&p, sheet.x_range(), at.y, color),
                }
            }
        }
    }

    /// Two rulers in the units of the drawing, with the place of the pointer.
    pub fn rulers(&self, ui: &Ui, r: Rect, place: Place) {
        let p = ui.painter();
        let top = Rect::from_min_max(r.min - vec2(0.0, RULE), r.right_top());
        let left = Rect::from_min_max(r.min - vec2(RULE, 0.0), r.left_bottom());
        let corner = Rect::from_min_max(r.min - vec2(RULE, RULE), r.min);
        for strip in [top, left, corner] {
            p.rect_filled(strip, 0.0, PANEL);
        }
        look::hair_across(p, corner.left()..=r.right(), r.top() - 1.0, LINE);
        look::hair_down(p, r.left() - 1.0, corner.top()..=r.bottom(), LINE);
        let small = step(place) / 5.0;
        let mark = Stroke::new(1.0, EDGE);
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
            let here = Stroke::new(1.0, ACCENT_LIGHT);
            p.vline(at.x, top.y_range(), here);
            p.hline(left.x_range(), at.y, here);
        }
    }

    /// The tools at the left, as a bar that floats. None is a line between two of them. Gives the one that was pressed.
    pub fn rail(&self, ui: &Ui, r: Rect, tools: &[Option<Tool>]) -> Option<usize> {
        let high = |t: &Option<Tool>| if t.is_some() { 30.0 } else { 9.0 };
        let all: f32 = tools.iter().map(high).sum();
        let top = board(r).top();
        let card = Rect::from_min_size(
            pos2(r.left() + RIM, r.top() + (top - r.top()).max(RIM)),
            vec2(36.0, all + 6.0),
        );
        ui.interact(card, ui.scope_id().with("rail"), Sense::click_and_drag());
        look::float(&ui.painter().with_clip_rect(r), card);
        let mut y = card.top() + 4.0;
        let mut pressed = None;
        for (i, tool) in tools.iter().enumerate() {
            let place = Rect::from_min_size(pos2(card.left() + 4.0, y), vec2(28.0, 28.0));
            y += high(tool);
            match tool {
                None => {
                    let x = (card.left() + 9.0)..=(card.right() - 9.0);
                    look::hair_across(ui.painter(), x, place.top() + 3.0, EDGE);
                }
                Some(t) => {
                    if let Some(why) = t.off {
                        look::idle_tool(ui, place, t.picture, t.name, why);
                        continue;
                    }
                    if t.on == Some(true) {
                        let light = Color32::from_rgb(0x30, 0x30, 0x34);
                        ui.painter().rect_filled(place, 6.0, light);
                    }
                    if look::floating(ui, place, t.picture, t.name, t.key, t.on).clicked() {
                        pressed = Some(i);
                    }
                }
            }
        }
        pressed
    }

    /// What is shown on the stage: the bones, the hit area and the grid as buttons, and the rest in a list. `hits` if
    /// this clip has a hit area. `mode` is 0 while it is watched, 1 while it is posed, and None where the bones are what
    /// is worked on. A mascot runs into nothing and hits nothing, so it has neither of the two boxes. Gives the place of
    /// the buttons.
    pub fn switches(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        hits: bool,
        mode: Option<usize>,
        mascot: bool,
    ) -> Rect {
        let count = if mascot { 3 } else { 4 };
        let size = vec2(6.0 + 30.0 * count as f32, 32.0);
        let card = Rect::from_min_size(r.right_top() + vec2(-RIM - size.x, RIM), size);
        let sense = Sense::click_and_drag();
        ui.interact(card, ui.scope_id().with("switches"), sense);
        look::float(&ui.painter().with_clip_rect(r), card);
        let place = |i: usize| {
            let at = card.min + vec2(4.0 + 30.0 * i as f32, 2.0);
            Rect::from_min_size(at, vec2(28.0, 28.0))
        };
        let plain = self.backdrop == Backdrop::Plain;
        let bones = mode.map(|i| &mut self.bones[i]);
        let tools = [
            ("bone", "Bones", "B", bones),
            (
                "square-dashed",
                "Hit area",
                "",
                hits.then_some(&mut self.shows.hit),
            ),
            ("grid", "Grid", "", plain.then_some(&mut self.shows.grid)),
            ("eye", "Shown on the stage", "", Some(&mut self.list)),
        ];
        let tools = tools.into_iter().filter(|t| !mascot || t.1 != "Hit area");
        for (i, (picture, name, key, on)) in tools.enumerate() {
            let Some(on) = on else {
                let why = match (name, mode) {
                    ("Grid", _) => WITH_SKY,
                    (_, None) => "Not in Joints, where nothing plays",
                    _ => "This move hits nothing",
                };
                look::idle_tool(ui, place(i), picture, name, why);
                continue;
            };
            if look::floating(ui, place(i), picture, name, key, Some(*on)).clicked() {
                *on = !*on;
            }
        }
        let buttons = card;
        if !self.list {
            return buttons;
        }
        let mut sky = !plain;
        let Shows {
            body,
            ground,
            before,
            rulers,
            agent,
            moves,
            ..
        } = &mut self.shows;
        let (watched, pictured) = (*agent, *moves);
        let rows = [
            ("Body", body, true),
            ("Ground", ground, plain),
            ("Moment before", before, mode == Some(1)),
            ("Rulers", rulers, plain),
            ("Sky and grass", &mut sky, true),
            ("Agent at work", agent, true),
            ("Pictures of moves", moves, true),
        ];
        let skip = usize::from(mascot);
        let size = vec2(184.0, ROW * (rows.len() - skip) as f32 + 8.0);
        let at = pos2(card.right() - size.x, card.bottom() + 6.0);
        let card = Rect::from_min_size(at, size);
        ui.interact(card, ui.scope_id().with("shown"), sense);
        look::float(&ui.painter().with_clip_rect(r), card);
        let p = ui.painter();
        for (i, (name, on, there)) in rows.into_iter().skip(skip).enumerate() {
            let at = card.min + vec2(4.0, 4.0 + ROW * i as f32);
            let row = Rect::from_min_size(at, vec2(size.x - 8.0, ROW));
            let color = match (there, *on) {
                (false, _) => FAINT,
                (_, true) => BRIGHT,
                _ => SOFT,
            };
            if there {
                let response = look::press(ui, row, name, Some(*on));
                if response.hovered() {
                    p.rect_filled(row, 6.0, CHOSEN);
                }
                look::focus(p, &response, row, 6.0);
                if response.clicked() {
                    *on = !*on;
                }
            } else {
                let why = match name {
                    "Moment before" => "Only while you pose",
                    _ => WITH_SKY,
                };
                look::idle(ui, row, name, why);
            }
            let at = row.left_center() + vec2(10.0, 0.0);
            look::text(p, at, Align2::LEFT_CENTER, name, TEXT, SIZE, color);
            if *on {
                let at = row.right_center() - vec2(16.0, 0.0);
                icon(p, at, "check", 13.0, color);
            }
        }
        if self.shows.agent != watched {
            settings::set_agent(self.shows.agent);
        }
        if self.shows.moves != pictured {
            settings::set_moves(self.shows.moves);
        }
        if sky == plain {
            self.backdrop = if sky { Backdrop::Sky } else { Backdrop::Plain };
            settings::set_backdrop(self.backdrop);
        }
        buttons
    }

    /// How large the character is, and all of it again.
    pub fn zooms(&mut self, ui: &Ui, r: Rect, place: Place) {
        let size = vec2(142.0, 32.0);
        let card = Rect::from_min_size(r.max - size - vec2(RIM, RIM), size);
        let p = ui.painter();
        ui.interact(card, ui.scope_id().with("zooms"), Sense::click_and_drag());
        look::float(&p.with_clip_rect(r), card);
        let place_of = |x: f32| Rect::from_min_size(card.min + vec2(x, 2.0), vec2(28.0, 28.0));
        if look::floating(ui, place_of(4.0), "minus", "Smaller", "−", None).clicked() {
            self.zoom(r, 0.8, r.center());
        }
        let size = format!("{:.0}%", place.scale.y * 100.0);
        let middle = pos2(card.left() + 56.0, card.center().y);
        look::text(p, middle, Align2::CENTER_CENTER, &size, TEXT, SIZE, SOFT);
        if look::floating(ui, place_of(80.0), "plus", "Larger", "+", None).clicked() {
            self.zoom(r, 1.25, r.center());
        }
        if look::floating(ui, place_of(110.0), "maximize", "All of it", "0", None).clicked() {
            self.fit();
        }
    }

    /// The keys that help now, at the lower left, and above the zoom where the pointer is in the drawing.
    pub fn hints(&self, ui: &Ui, r: Rect, place: Place, keys: &[(&str, &str)]) {
        let p = ui.painter();
        let sky = self.backdrop == Backdrop::Sky;
        let y = r.bottom() - RIM - 9.0;
        let mut x = r.left() + RIM;
        let font = |text: &str, color| p.layout_no_wrap(text.into(), look::font(TEXT, SIZE), color);
        for (key, what) in keys.iter().filter(|_| !sky) {
            let what = font(what, MUTED);
            // Half a hint says nothing.
            let end = look::cap_width(p, key) + 6.0 + what.size().x;
            if x + end > r.right() - RIM - 142.0 - 20.0 {
                break;
            }
            let high = what.size().y / 2.0;
            x = look::keycap(p, pos2(x, y), key).right() + 6.0;
            let next = x + what.size().x + 14.0;
            p.galley(pos2(x, y - high), what, MUTED);
            x = next;
        }
        let pointer = ui.input(|i| i.pointer.hover_pos());
        if let Some(at) = pointer.filter(|at| r.contains(*at) && !sky) {
            let [x, y] = place.back(at).map(|n| look::figure(n, 0));
            let at = r.max - vec2(RIM + 2.0, RIM + 32.0 + 13.0);
            let text = format!("x {x}   y {y}");
            look::text(p, at, Align2::RIGHT_CENTER, &text, TEXT, SMALL, MUTED);
        }
    }

    /// Small marks on the parts and joints that somebody else has changed. Their names stand in the lists.
    #[allow(clippy::too_many_arguments)]
    pub fn news(
        &self,
        ui: &Ui,
        r: Rect,
        c: &Character,
        pose: &Pose,
        place: Place,
        news: &Changes,
        there: f32,
    ) {
        let mut p = ui.painter().with_clip_rect(r);
        p.set_opacity(there);
        let moves = c.moves(pose);
        let middle = |bone: usize| place.posed(carried(c, &moves, bone));
        // A part on a bone that has a mark itself needs none of its own.
        let parts = news.parts.values();
        let parts = parts.filter(|bones| !bones.iter().any(|b| news.joints.contains(b)));
        let parts = parts.filter_map(|b| b.iter().find_map(|b| c.bone(b)));
        let mut marks: Vec<Pos2> = parts.map(middle).collect();
        let joints = news.joints.iter().filter_map(|j| c.bone(j));
        let placed = c.placed(pose);
        marks.extend(joints.map(|b| place.posed(placed[b].translation())));
        let face = c.file.head.face.as_ref().filter(|_| news.face);
        marks.extend(face.and_then(|f| c.bone(&f.bone)).map(middle));
        for at in marks {
            look::news(&p, at);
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
        // Root only says where the character stands, and an effect is no limb.
        let quiet = effects(c);
        let limb = |(i, parent): &(usize, usize)| c.parents[*parent].is_some() && !quiet[*i];
        let links = || links().filter(limb);
        for (i, parent) in links() {
            look::bone(&p, [joints[parent], joints[i]], 1.5, Color32::WHITE);
        }
        for (at, _) in joints.iter().zip(&quiet).filter(|j| !j.1) {
            look::pin(&p, *at, 3.0, Color32::WHITE);
        }
    }
}

/// Where the plain sheet lies when all of it is in view: beside the tools, below its name, above the hints.
fn board(r: Rect) -> Rect {
    let wide = r.width() >= 700.0;
    let [left, right] = if wide { [92.0, 44.0] } else { [64.0, 24.0] };
    let [top, bottom] = if r.height() >= 520.0 {
        [76.0, 88.0]
    } else {
        [64.0, 60.0]
    };
    let max = r.max - vec2(right, bottom);
    let min = r.min + vec2(left, top);
    Rect::from_min_max(min, max.max(min + vec2(80.0, 80.0)))
}

/// The middle of what a bone carries, because its joint may lie at the edge of that.
pub fn carried(c: &Character, moves: &[kurbo::Affine], bone: usize) -> kurbo::Vec2 {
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
    at.to_vec2()
}

/// The box around what can be seen of it as it usually stands, as it was drawn: without flames and the like.
pub fn usual(c: &Character) -> [[f32; 2]; 2] {
    let shown = c.pose(c.clip("idle").unwrap_or(0), 0.0).shown;
    let skins = c.skins.iter();
    let skins = skins.filter(|s| s.switch.is_none_or(|part| shown[part]));
    let points = skins.flat_map(|s| &s.mesh.points);
    let start = [[f32::MAX; 2], [f32::MIN; 2]];
    let out = points.fold(start, |[a, b], p| {
        [
            [a[0].min(p[0]), a[1].min(p[1])],
            [b[0].max(p[0]), b[1].max(p[1])],
        ]
    });
    if out[0][0] > out[1][0] { c.bounds } else { out }
}

/// Bones that only carry what is hidden most of the time, such as a flame: they are drawn when somebody wants them.
pub fn effects(c: &Character) -> Vec<bool> {
    let shown = c.pose(c.clip("idle").unwrap_or(0), 0.0).shown;
    let carries = |i: usize| {
        let skins = c.skins.iter();
        let mut own = skins
            .filter(|s| s.weights.iter().any(|w| w.0 == i))
            .peekable();
        own.peek().is_some() && own.all(|s| s.switch.is_some_and(|part| !shown[part]))
    };
    (0..c.parents.len()).map(carries).collect()
}

/// Units between two numbers of the rulers, so that there is room for them.
fn step(place: Place) -> f64 {
    let steps = [5, 10, 20, 50, 100, 200, 500, 1000];
    let step = steps
        .into_iter()
        .find(|s| *s as f32 * place.scale.y >= 56.0);
    f64::from(step.unwrap_or(2000))
}

/// The faint dots of the dark ground: one small picture, repeated.
fn dots(ui: &Ui, p: &eframe::egui::Painter, r: Rect) {
    let side = (DOTS * ui.pixels_per_point()).round();
    let id = Id::unique(("dots", side as u32));
    let known = ui.ctx().data(|d| d.get_temp::<TextureHandle>(id));
    let picture = known.unwrap_or_else(|| {
        let n = side as usize;
        let wide = side / DOTS;
        let shade = |i: usize| {
            let at = vec2((i % n) as f32 + 0.5, (i / n) as f32 + 0.5);
            let far = (at - Vec2::splat(side / 2.0)).length();
            look::white(0.055).gamma_multiply((wide + 0.5 - far).clamp(0.0, 1.0))
        };
        let pixels = ColorImage::new([n, n], (0..n * n).map(shade).collect());
        let new = ui
            .ctx()
            .load_texture("dots", pixels, TextureOptions::NEAREST_REPEAT);
        ui.ctx().data_mut(|d| d.insert_temp(id, new.clone()));
        new
    });
    let from = pos2(-0.5, -0.5);
    let uv = Rect::from_min_size(from, r.size() / DOTS);
    p.image(picture.id(), r, uv, Color32::WHITE);
}

/// One of the two stages, small, to choose it.
pub fn small(p: &eframe::egui::Painter, r: Rect, sky: bool) {
    let sheet = r.shrink2(vec2(26.0, 18.0));
    let ground = sheet.bottom() - 18.0;
    if !sky {
        p.rect_filled(sheet, 0.0, SHEET);
        look::hair_across(p, sheet.x_range(), ground, GROUND.gamma_multiply(0.4));
        return;
    }
    let p = &p.with_clip_rect(p.clip_rect().intersect(sheet));
    look::gradient(p, sheet, &[(0.0, SKY_TOP), (0.6, SKY_LOW), (1.0, SKY)]);
    p.rect_filled(sheet.with_min_y(ground), 0.0, GRASS);
    look::hair_across(p, sheet.x_range(), ground, GRASS_LIGHT);
    for (x, pink) in [(0.16, true), (0.72, false), (0.86, true)] {
        let at = pos2(sheet.left() + sheet.width() * x, ground + 4.0);
        flower(p, at, pink);
    }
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
    p.circle_filled(head, 3.0, look::ACCENT_LIGHT);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_bones_that_only_carry_an_effect() {
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../godot/characters/naga.bonekit"
        );
        let c = Character::read(&std::fs::read(file).unwrap()).unwrap();
        let effects = effects(&c);
        let names = c.file.head.bones.iter().zip(&effects).filter(|(_, e)| **e);
        let names: Vec<_> = names.map(|(bone, _)| bone.name.as_str()).collect();
        assert_eq!(names, ["jet", "sparks", "batu", "kilat", "radius", "sisa"]);
    }
}
