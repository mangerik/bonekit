//! The shapes and groups of a drawing on the left, those in front above, each with a small picture.

use std::collections::HashSet;

use bonekit_core::Scene;
use bonekit_play::{Batch, Frame, Layer};
use eframe::egui::{
    self, Align2, Color32, FontSelection, Key, Pos2, Rect, ScrollArea, Sense, Stroke, StrokeKind,
    Ui, UiBuilder, WidgetInfo, pos2, vec2,
};
use eframe::wgpu;

use super::{Picture, name_of};
use crate::clicks;
use crate::icons::icon;
use crate::look::{
    self, ACCENT_LIGHT, BRIGHT, FAINT, HIT, HOVER, MEDIUM, MUTED, NEWS, SIZE, SOFT, TEXT,
};
use crate::paint::{Canvas, Painter, View};

const ROW: f32 = 29.0;
const STEP: f32 = 14.0;
/// A small picture, and how many of them lie beside each other in the one that holds them all.
const SMALL: f32 = 22.0;
const ACROSS: usize = 24;

/// What was done in the list.
pub enum Act {
    /// Chosen, and with true beside what is chosen already.
    Choose(usize, bool),
    Hide(usize, bool),
    Lock(usize, bool),
    Rename(usize, String),
    /// What is chosen goes into this group, behind that element or in front of everything.
    Order(usize, Option<usize>),
}

/// What lies in front of what, which only a character knows better than the file.
#[derive(Default)]
pub struct Order {
    /// For each element, the larger the more in front.
    pub rank: Vec<usize>,
    /// Those whose place is in the group at the end.
    pub away: Vec<bool>,
}

/// The name of the group at the end.
const AWAY: &str = "Not shown now";

#[derive(Default)]
pub struct Layers {
    /// Groups that are open, by their name or their number.
    open: HashSet<String>,
    /// The group at the end with what is not seen while the character stands.
    away: bool,
    /// Which one is typed a name for.
    naming: Option<(usize, String)>,
    /// What was chosen when the list was shown last.
    seen: Vec<usize>,
    /// Which one is pulled to another place.
    pulled: Option<usize>,
    pointed: Option<usize>,
    /// What an agent has or has just changed, and whether it is still at it.
    pub marked: (Vec<usize>, bool),
    /// The drawing stands on a light ground, and so do its small pictures.
    pub light: bool,
    /// All small pictures in one, and whether they are those of the drawing as it is.
    pictures: Option<Canvas>,
    painted: bool,
}

/// Whether it is a letter of words, which are one thing in the list.
pub fn is_letter(scene: &Scene, i: usize) -> bool {
    scene.elements[scene.elements[i].up].words.is_some()
}

fn key(scene: &Scene, i: usize) -> String {
    let id = scene.elements[i].id.clone();
    id.unwrap_or_else(|| format!("#{i}"))
}

impl Layers {
    /// The drawing is another one.
    pub fn changed(&mut self) {
        self.painted = false;
        self.pulled = None;
        self.pointed = None;
    }

    /// The same for a change that came from the agent. A name goes on being typed.
    pub fn moved(&mut self, there: impl Fn(usize) -> Option<usize>) {
        self.changed();
        let naming = self.naming.take();
        self.naming = naming.and_then(|(i, name)| Some((there(i)?, name)));
    }

    /// Whether a row is pulled to another place.
    pub fn pulls(&self) -> bool {
        self.pulled.is_some()
    }

    /// The one that the pointer is on in the list.
    pub fn pointed(&self) -> Option<usize> {
        self.pointed
    }

    pub fn name(&mut self, scene: &Scene, i: usize) {
        self.naming = Some((i, name_of(scene, i)));
    }

    /// Paints the small pictures again after a change. All of them are one picture for the graphics card.
    pub fn paint(&mut self, painter: &Painter, scene: &Scene, picture: &Picture, zoom: f32) {
        // Twice as large as they are seen, because edges are made for larger sizes.
        let side = (SMALL * zoom * 2.0).round();
        let count = scene.elements.len();
        let rows = count.div_ceil(ACROSS).min((8192.0 / side) as usize);
        let size = [(ACROSS as f32 * side) as u32, (rows as f32 * side) as u32];
        let fits = self.pictures.as_ref().is_some_and(|c| c.size() == size);
        if self.painted && fits {
            return;
        }
        let mut frame = Frame::default();
        for i in 1..count.min(rows * ACROSS) {
            let shown = |k: &usize| {
                // Hidden shapes in a group do not count, but one that is hidden itself has its picture.
                let mut at = *k;
                while at != i {
                    if scene.elements[at].hidden {
                        return false;
                    }
                    at = scene.elements[at].up;
                }
                true
            };
            let all: Vec<usize> = scene.whole(i).filter(shown).collect();
            let points = all.iter().flat_map(|k| picture.of[*k][0].clone());
            let mut around = Rect::NOTHING;
            for n in points {
                let v = &picture.vertices[n];
                if v.solid > 0.0 {
                    around.extend_with(v.at.into());
                }
            }
            if !around.is_positive() {
                continue;
            }
            let scale = side * 0.92 / around.width().max(around.height());
            let cell = vec2((i % ACROSS) as f32 + 0.5, (i / ACROSS) as f32 + 0.5) * side;
            for k in all {
                let [points, corners] = picture.of[k].clone();
                let base = frame.vertices.len() as u32;
                let first = points.start as u32;
                frame
                    .vertices
                    .extend(picture.vertices[points].iter().map(|v| {
                        let at = (Pos2::from(v.at) - around.center()) * scale + cell;
                        bonekit_play::Vertex {
                            at: at.into(),
                            ..*v
                        }
                    }));
                let corners = &picture.indices[corners];
                frame
                    .indices
                    .extend(corners.iter().map(|n| n - first + base));
            }
        }
        frame.batches.push(Batch {
            layer: Layer::Body,
            alpha: 1.0,
            group: None,
            first: 0,
            count: frame.indices.len() as u32,
        });
        if !fits {
            self.pictures = Some(painter.canvas(size));
        }
        let canvas = self.pictures.as_mut().expect("made above");
        let view = View {
            scale: [1.0; 2],
            shift: [0.0; 2],
        };
        let clear = Some(wgpu::Color::TRANSPARENT);
        painter.draw(&frame, &picture.atlas, canvas, view, clear);
        self.painted = true;
    }

    /// Those in view with their depth, the ones in front first. The number 0 stands for the group at the end.
    fn rows(&self, scene: &Scene, order: &Order) -> Vec<(usize, usize)> {
        let mut out = vec![];
        self.inside(scene, order, 0, 0, &mut out);
        if order.away.contains(&true) {
            out.push((0, 0));
            if self.away {
                let away = |i: &usize| order.away[*i];
                for i in (1..scene.elements.len()).filter(away) {
                    out.push((i, 1));
                    if self.open.contains(&key(scene, i)) {
                        self.inside(scene, order, i, 2, &mut out);
                    }
                }
            }
        }
        out
    }

    fn inside(
        &self,
        scene: &Scene,
        order: &Order,
        of: usize,
        deep: usize,
        out: &mut Vec<(usize, usize)>,
    ) {
        let mut kids: Vec<usize> = scene.kids(of).filter(|i| !order.away[*i]).collect();
        kids.sort_by_key(|i| std::cmp::Reverse((order.rank[*i], *i)));
        for i in kids {
            out.push((i, deep));
            if scene.elements[i].words.is_none() && self.open.contains(&key(scene, i)) {
                self.inside(scene, order, i, deep + 1, out);
            }
        }
    }

    /// `gone` says which are not seen now, and `coming` which an agent has written that are not there yet, and at which
    /// it is just now.
    #[allow(clippy::too_many_arguments)]
    pub fn ui(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        scene: &Scene,
        chosen: &[usize],
        gone: &[bool],
        order: &Order,
        coming: &[(bool, bool)],
    ) -> Option<Act> {
        // What was taken on the stage comes into view, once.
        let new = self.seen != chosen;
        if new {
            self.seen = chosen.to_vec();
            for i in chosen {
                self.away |= order.away[*i];
                let mut at = scene.elements[*i].up;
                while at != 0 {
                    self.away |= order.away[at];
                    self.open.insert(key(scene, at));
                    at = scene.elements[at].up;
                }
            }
        }
        // The words of a letter are marked as well.
        let mut marked = vec![false; scene.elements.len()];
        for i in chosen {
            marked[*i] = true;
            let mut at = scene.elements[*i].up;
            while at != 0 {
                marked[at] |= scene.elements[at].words.is_some();
                at = scene.elements[at].up;
            }
        }
        self.pointed = None;
        let mut rows = self.rows(scene, order);
        rows.retain(|(i, _)| !coming[*i].0);
        let mut act = None;
        let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt("layers"));
        inside.shrink_clip_rect(r);
        let area = ScrollArea::vertical().auto_shrink(false);
        let shown = area.show(&mut inside, |ui| {
            let size = vec2(r.width(), ROW * rows.len() as f32 + 40.0);
            let (whole, _) = ui.allocate_exact_size(size, Sense::hover());
            let place = |n: usize| {
                let y = whole.top() + ROW * n as f32;
                let row = Rect::from_min_size(pos2(whole.left(), y), vec2(r.width(), ROW));
                row.shrink2(vec2(6.0, 0.5))
            };
            for (n, (i, deep)) in rows.iter().enumerate() {
                let row = place(n);
                if *i == 0 {
                    let count = order.away.iter().filter(|a| **a).count();
                    self.end(ui, row, count);
                    continue;
                }
                let on = marked[*i];
                if on && new {
                    look::into_view(ui, row);
                }
                if coming[*i].1 && ui.is_rect_visible(row) {
                    ui.painter()
                        .rect_filled(row, 6.0, NEWS.gamma_multiply(0.14));
                }
                if !ui.is_rect_visible(row) {
                    // Whoever goes with the keyboard or listens finds it too.
                    let name = name_of(scene, *i);
                    if self.press(ui, row, *i, &name, on).clicked() {
                        act = Some(Act::Choose(*i, ui.input(|i| i.modifiers.shift)));
                    }
                    continue;
                }
                if let Some(done) = self.row(ui, row, scene, *i, *deep, on, gone[*i]) {
                    act = Some(done);
                }
            }
            if let Some(done) = self.pull(ui, scene, &rows, chosen, place) {
                act = Some(done);
            }
        });
        look::fade(inside.painter(), &shown, look::PANEL);
        act
    }

    fn press(&self, ui: &Ui, r: Rect, i: usize, name: &str, on: bool) -> egui::Response {
        // Two shapes may have the same name, and the number says which one is meant.
        let id = ui.scope_id().with(("layer", i));
        let response = ui.interact(r, id, Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, on, name));
        if response.gained_focus() {
            look::into_view(ui, r);
        }
        response
    }

    /// The row of the group at the end.
    fn end(&mut self, ui: &Ui, r: Rect, count: usize) {
        let says = format!("{} {AWAY}", if self.away { "Close" } else { "Open" });
        let response = look::press(ui, r, &says, Some(self.away));
        let p = ui.painter();
        let light = response.hovered();
        if light {
            p.rect_filled(r, 6.0, HOVER);
        }
        let color = if light { BRIGHT } else { MUTED };
        let y = r.center().y;
        let picture = match self.away {
            true => "chevron-down",
            false => "chevron-right",
        };
        icon(p, pos2(r.left() + 14.0, y), picture, 12.0, color);
        let font = look::font(TEXT, SIZE);
        let left = pos2(r.left() + 26.0, y);
        p.text(left, Align2::LEFT_CENTER, AWAY, font.clone(), color);
        let right = pos2(r.right() - 10.0, y);
        p.text(right, Align2::RIGHT_CENTER, count, font, MUTED);
        look::focus(p, &response, r, 6.0);
        let about =
            "Other faces, closed eyes and pictures for effects. Press one to see it on the canvas";
        if response.on_hover_text(about).clicked() {
            self.away = !self.away;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn row(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        scene: &Scene,
        i: usize,
        deep: usize,
        on: bool,
        away: bool,
    ) -> Option<Act> {
        let e = &scene.elements[i];
        let name = name_of(scene, i);
        let p = ui.painter().clone();
        let y = r.center().y;
        let mut x = r.left() + 8.0 + STEP * deep as f32;
        let mut act = None;
        let response = self.press(ui, r, i, &name, on);
        let light = response.hovered();
        if light {
            self.pointed = Some(i);
        }
        if on || light {
            p.rect_filled(r, 6.0, HOVER);
        }
        if response.clicked() {
            act = Some(Act::Choose(i, ui.input(|i| i.modifiers.shift)));
        }
        if clicks::twice(&response) {
            self.name(scene, i);
        }
        if response.drag_started() {
            if !on {
                act = Some(Act::Choose(i, false));
            }
            self.pulled = Some(i);
        }
        let gone = away || scene.is(i, |e| e.hidden);
        if away && light {
            let says = "Not seen while it stands. Press it, and it is shown here";
            response.clone().on_hover_text(says);
        }
        if e.words.is_none() && scene.kids(i).next().is_some() {
            let open = self.open.contains(&key(scene, i));
            let place = Rect::from_center_size(pos2(x + 6.0, y), vec2(18.0, ROW));
            let what = if open { "Close" } else { "Open" };
            let says = format!("{what} {name}");
            let arrow = look::press_as(ui, place, ("arrow", i), &says, None);
            let picture = match open {
                true => "chevron-down",
                false => "chevron-right",
            };
            let color = match (arrow.hovered(), on) {
                (true, _) => BRIGHT,
                (_, true) => SOFT,
                _ => MUTED,
            };
            icon(&p, place.center(), picture, 12.0, color);
            look::focus(&p, &arrow, place, 3.0);
            if arrow.clicked() {
                let key = key(scene, i);
                if !self.open.remove(&key) {
                    self.open.insert(key);
                }
                act = None;
            }
        }
        x += 18.0;
        let small = Rect::from_center_size(pos2(x + SMALL / 2.0, y), vec2(SMALL, SMALL));
        if e.words.is_some() {
            let color = if gone { FAINT } else { SOFT };
            icon(&p, small.center(), "type", 14.0, color);
        } else if let Some(canvas) = &self.pictures {
            let rows = canvas.size()[1] as f32 / canvas.size()[0] as f32 * ACROSS as f32;
            let at = pos2((i % ACROSS) as f32, (i / ACROSS) as f32);
            let part = |at: Pos2| pos2(at.x / ACROSS as f32, at.y / rows);
            let uv = Rect::from_min_max(part(at), part(at + vec2(1.0, 1.0)));
            let faint = if gone { 0.35 } else { 1.0 };
            if self.light {
                p.rect_filled(small, 4.0, look::SHEET.gamma_multiply(faint));
            }
            p.image(canvas.id, small, uv, Color32::WHITE.gamma_multiply(faint));
        }
        x += SMALL + 9.0;
        // From the right: what is held, what is hidden, and what is not understood.
        let mut right = r.right() - 4.0;
        // On a closed group for what is in it.
        let closed = !self.open.contains(&key(scene, i));
        let (marked, busy) = &self.marked;
        let is = |m: &usize| *m == i || closed && scene.within(*m, i);
        if marked.iter().any(is) {
            let middle = pos2(right - 11.0, y);
            match busy {
                true => crate::chat_panel::spinner(ui, middle),
                false => _ = p.circle_filled(middle, 3.0, NEWS),
            }
            right -= 22.0;
        }
        let states = [
            (e.locked, "lock", "lock-open", "Unlock", "Lock"),
            (e.hidden, "eye-off", "eye", "Show", "Hide"),
        ];
        for (n, (set, yes, no, undo, do_)) in states.into_iter().enumerate() {
            let place = Rect::from_center_size(pos2(right - 11.0, y), vec2(22.0, 24.0));
            let says = format!("{} {name}", if set { undo } else { do_ });
            let button = look::press_as(ui, place, (yes, i), &says, Some(set));
            if set || light || button.hovered() || button.has_focus() {
                let color = match button.hovered() {
                    true => BRIGHT,
                    false => MUTED,
                };
                icon(&p, place.center(), if set { yes } else { no }, 13.0, color);
                right -= 22.0;
            } else if n == 0 {
                // Its place stays free, so that the one beside it does not jump.
                right -= 22.0;
            }
            look::focus(&p, &button, place, 4.0);
            if button.on_hover_text(says).clicked() {
                act = Some(match n {
                    0 => Act::Lock(i, !set),
                    _ => Act::Hide(i, !set),
                });
            }
        }
        if let Some(why) = &e.why {
            let place = Rect::from_center_size(pos2(right - 9.0, y), vec2(18.0, 18.0));
            icon(&p, place.center(), "triangle-alert", 12.0, HIT);
            let id = ui.scope_id().with(("why", i));
            let says =
                format!("Stays in the file as it is, but Bonekit cannot show all of it: {why}");
            let sign = ui.interact(place, id, Sense::hover());
            sign.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, &says));
            sign.on_hover_text(says);
            right -= 20.0;
        }
        if let Some((_, typed)) = self.naming.as_mut().filter(|n| n.0 == i) {
            let place =
                Rect::from_min_max(pos2(x - 6.0, r.top() + 2.0), pos2(right, r.bottom() - 2.0));
            p.rect(
                place,
                5.0,
                look::FIELD,
                Stroke::new(1.0, look::EDGE),
                StrokeKind::Inside,
            );
            let edit = egui::TextEdit::singleline(typed)
                .font(FontSelection::FontId(look::font(TEXT, SIZE)))
                .text_color(BRIGHT)
                .frame(egui::Frame::NONE)
                .align(Align2::LEFT_CENTER);
            let edit = ui.put(place.shrink2(vec2(6.0, 2.0)), edit);
            edit.widget_info(|| WidgetInfo::labeled(egui::Role::TextInput, true, "Name"));
            let (enter, escape) =
                ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
            if edit.lost_focus() || enter || escape {
                let typed = typed.trim().to_string();
                self.naming = None;
                if !escape && !typed.is_empty() && typed != name {
                    return Some(Act::Rename(i, typed));
                }
            } else {
                clicks::unfinished(ui.ctx(), place);
                edit.request_focus();
            }
            return act;
        }
        let (weight, color) = match (on, gone) {
            (true, _) => (MEDIUM, BRIGHT),
            (_, true) => (TEXT, FAINT),
            _ => (TEXT, if light { BRIGHT } else { SOFT }),
        };
        let mut job =
            egui::text::LayoutJob::simple_singleline(name, look::font(weight, SIZE), color);
        job.wrap = egui::text::TextWrapping::truncate_at_width((right - x).max(0.0));
        let words = p.layout_job(job);
        p.galley(pos2(x, y - words.size().y / 2.0), words, color);
        look::focus(&p, &response, r, 6.0);
        act
    }

    /// While a row is pulled, a line shows where it would go.
    fn pull(
        &mut self,
        ui: &Ui,
        scene: &Scene,
        rows: &[(usize, usize)],
        chosen: &[usize],
        place: impl Fn(usize) -> Rect,
    ) -> Option<Act> {
        self.pulled?;
        let (at, down) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.any_down()));
        let done = !down;
        if done {
            self.pulled = None;
        }
        let at = at?;
        let n = ((at.y - place(0).top()) / ROW).clamp(0.0, rows.len() as f32 - 0.01);
        let (i, deep) = rows[n as usize];
        let part = n.fract();
        let row = place(n as usize);
        if i == 0 {
            return None;
        }
        let e = &scene.elements[i];
        let free = |i: usize| !chosen.iter().any(|c| scene.within(i, *c));
        let into = e.is_group() && e.words.is_none() && (0.3..0.7).contains(&part);
        let open = self.open.contains(&key(scene, i)) && part >= 0.7 && e.words.is_none();
        let (into, below, line) = if into || (e.is_group() && open) {
            (i, None, None)
        } else if part < 0.5 {
            // In front of it, which is before the next one that lies in front.
            let mut front = scene.kids(e.up).filter(|k| *k > i && free(*k));
            (e.up, front.next(), Some(row.top()))
        } else {
            // Behind it. If it goes along itself, the next one that stays counts.
            let mut from = scene.kids(e.up).filter(|k| *k >= i && free(*k));
            (e.up, from.next(), Some(row.bottom()))
        };
        if !free(into) {
            return None;
        }
        let p = ui.painter();
        let stroke = Stroke::new(1.5, ACCENT_LIGHT);
        match line {
            Some(y) => {
                let left = row.left() + 8.0 + STEP * deep as f32;
                p.circle_stroke(pos2(left, y), 2.5, stroke);
                p.hline((left + 2.5)..=row.right(), y, stroke);
            }
            None => {
                p.rect_stroke(row, 6.0, stroke, StrokeKind::Inside);
            }
        }
        // Where it lies already.
        let moves = !(below.is_some_and(|b| !free(b)));
        (done && moves).then_some(Act::Order(into, below))
    }
}
