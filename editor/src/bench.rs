//! The mode in which joints are dragged over the drawing.
//!
//! Moving a joint changes nothing in a figure that stands still, so the limb swings while its joint is held. The points
//! come from the text of the file and not from the compiled character, so they follow the hand at once.

use std::f64::consts::TAU;

use bonekit_play::{Character, Pose};
use eframe::egui::{
    Align2, Color32, CursorIcon, Key, Modifiers, Painter, Pos2, Rect, Response, ScrollArea, Sense,
    Shape, Stroke, Ui, UiBuilder, pos2, vec2,
};

use crate::agent::{Changes, MOST_NAMES};
use crate::document::Document;
use crate::joints::{self, Joint, Kind};
use crate::look::{self, BLACK, BOLD, INK, MIST, PIN, SHEET, SOIL, TEXT};
use crate::stage::Place;

/// How near the pointer has to be to a point, in pixels.
const REACH: f32 = 18.0;
/// Seconds the limb goes on swinging after it was let go.
const SWING: f64 = 1.6;
const ROW: f32 = 25.0;

#[derive(Default)]
pub struct Bench {
    joints: Vec<Joint>,
    revision: u64,
    chosen: Option<String>,
    /// Where the point and the pointer were when the drag began.
    held: Option<([f64; 2], Pos2)>,
    /// When the limb began to swing and when it stops.
    swing: [f64; 2],
}

impl Bench {
    pub fn refresh(&mut self, document: &Document) {
        if self.revision != document.revision {
            self.revision = document.revision;
            let joints = joints::read(&document.text);
            // While the text cannot be read the points stay where they were.
            if !joints.is_empty() {
                self.joints = joints;
            }
        }
    }

    pub fn chosen(&self) -> Option<&Joint> {
        let name = self.chosen.as_ref()?;
        self.joints.iter().find(|j| j.name == *name)
    }

    pub fn joint(&self, name: &str) -> Option<&Joint> {
        self.joints.iter().find(|j| j.name == name)
    }

    /// Tips and bends show only with the limb they belong to.
    fn shows(&self, joint: &Joint) -> bool {
        match joint.kind {
            Kind::Bone | Kind::Ball => true,
            _ => self.chosen().is_some_and(|c| {
                c.name == joint.name || c.near.iter().any(|b| joint.near.contains(b))
            }),
        }
    }

    fn under(&self, at: Pos2, place: Place) -> Option<&Joint> {
        let near = |j: &&Joint| {
            let spot = place.at(j.at);
            match j.kind {
                // Anywhere along the line.
                Kind::Bend if (spot.x - at.x).abs() < BEND + 8.0 => (spot.y - at.y).abs() + 4.0,
                _ => spot.distance(at),
            }
        };
        let shown = self.joints.iter().filter(|j| self.shows(j));
        let nearest = shown.min_by(|a, b| near(a).total_cmp(&near(b)))?;
        (near(&nearest) < REACH).then_some(nearest)
    }

    /// Whether the hand is on a point, so that the view stays where it is.
    pub fn holds(&self, ui: &Ui, place: Place) -> bool {
        let pointer = ui.input(|i| i.pointer.press_origin().or(i.pointer.latest_pos()));
        self.held.is_some() || pointer.is_some_and(|at| self.under(at, place).is_some())
    }

    pub fn interact(&mut self, ui: &Ui, stage: &Response, place: Place, document: &mut Document) {
        let now = ui.input(|i| i.time);
        let (press, latest, alt) = ui.input(|i| {
            (
                i.pointer.press_origin(),
                i.pointer.latest_pos(),
                i.modifiers.alt,
            )
        });
        if stage
            .hover_pos()
            .is_some_and(|at| self.under(at, place).is_some())
        {
            ui.set_cursor_icon(CursorIcon::Grab);
        }
        if stage.is_pointer_button_down_on() && self.held.is_none() {
            let found = press.and_then(|at| Some((self.under(at, place)?, at)));
            if let Some((joint, at)) = found {
                let held = (joint.at, at);
                self.choose(joint.name.clone(), now);
                self.held = Some(held);
            }
        } else if stage.clicked() {
            self.chosen = None;
        }
        let Some((start, press)) = self.held else {
            return;
        };
        ui.set_cursor_icon(CursorIcon::Grabbing);
        self.swing[1] = now + SWING;
        if let Some(at) = latest
            && let Some(joint) = self.chosen()
            && stage.dragged()
        {
            let by = (at - press) / place.scale;
            let grain = if alt { 10.0 } else { 1.0 };
            let snap = |x: f64| (x * grain).round() / grain;
            let mut to = [start[0] + f64::from(by.x), start[1] + f64::from(by.y)].map(snap);
            if by.x == 0.0 && by.y == 0.0 {
                to = start;
            }
            let text = joint.moved(&document.text, to);
            document.drag(text);
        }
        if !stage.is_pointer_button_down_on() {
            self.held = None;
            document.end_gesture();
        }
        self.refresh(document);
    }

    pub fn choose(&mut self, name: String, now: f64) {
        if self.chosen.as_ref() != Some(&name) || now > self.swing[1] {
            self.swing[0] = now;
        }
        self.swing[1] = now + SWING;
        self.chosen = Some(name);
    }

    pub fn keys(&mut self, ui: &Ui, document: &mut Document) {
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.chosen = None;
        }
        let arrows = [
            (Key::ArrowLeft, [-1.0, 0.0]),
            (Key::ArrowRight, [1.0, 0.0]),
            (Key::ArrowUp, [0.0, -1.0]),
            (Key::ArrowDown, [0.0, 1.0]),
        ];
        for (key, way) in arrows {
            for (modifiers, by) in [(Modifiers::SHIFT, 10.0), (Modifiers::NONE, 1.0)] {
                let pressed = ui.input_mut(|i| i.consume_key(modifiers, key));
                if let Some(joint) = self.chosen().filter(|_| pressed) {
                    let to = [joint.at[0] + way[0] * by, joint.at[1] + way[1] * by];
                    document.edit(joint.moved(&document.text, to));
                    let name = joint.name.clone();
                    self.choose(name, ui.input(|i| i.time));
                }
            }
        }
        self.refresh(document);
    }

    pub fn swings(&self, now: f64) -> bool {
        now < self.swing[1]
    }

    /// The figure as it was drawn, with the limb in hand moving.
    pub fn pose(&self, c: &Character, now: f64) -> Pose {
        let mut pose = c.drawn();
        let Some(joint) = self.chosen().filter(|_| self.swings(now)) else {
            return pose;
        };
        // Comes to rest softly.
        let calm = ((self.swing[1] - now) / SWING * 2.0).min(1.0);
        let turn = calm * libm::sin((now - self.swing[0]) * TAU / 1.6);
        if joint.kind == Kind::Ball {
            let leg = joint.name.trim_end_matches(".ball");
            if let Some(leg) = c.legs.iter().position(|l| l.name == leg) {
                c.lift_heel(
                    &mut pose,
                    leg,
                    0.35 * (1.0 - turn * turn.signum()).min(calm),
                );
            }
        } else if let Some(bone) = c.bone(&joint.bone)
            && c.parents[bone].is_some()
        {
            pose.bones[bone].angle = 0.45 * turn;
        }
        pose
    }

    /// Points that somebody else has moved.
    pub fn news(&self, ui: &Ui, sky: Rect, place: Place, news: &Changes) {
        let p = ui.painter().with_clip_rect(sky);
        let few = news.joints.len() <= MOST_NAMES;
        for joint in self.joints.iter().filter(|j| news.joints.contains(&j.name)) {
            look::news(&p, place.at(joint.at), few.then_some(&joint.name));
        }
    }

    pub fn draw(&self, ui: &Ui, sky: Rect, place: Place) {
        let p = ui.painter().with_clip_rect(sky);
        let chosen = self.chosen();
        let hovered = ui.input(|i| i.pointer.hover_pos());
        let hovered = hovered.filter(|at| sky.contains(*at) && self.held.is_none());
        let hovered = hovered.and_then(|at| self.under(at, place));
        let part = |j: &Joint| chosen.is_some_and(|c| c.near.contains(&j.bone));
        for (color, width) in [(INK, 5.5), (SHEET, 2.2)] {
            for joint in &self.joints {
                let parent = joint.parent.as_ref().and_then(|p| self.joint(p));
                // Root only says where the character stands.
                let Some(parent) = parent.filter(|p| p.parent.is_some()) else {
                    continue;
                };
                let color = match (color == SHEET, part(joint)) {
                    (true, true) => PIN,
                    _ => color,
                };
                let ends = [place.at(parent.at), place.at(joint.at)];
                p.line_segment(ends, Stroke::new(width, color));
            }
        }
        for joint in self.joints.iter().filter(|j| self.shows(j)) {
            let big = [chosen, hovered].into_iter().flatten();
            let big = big.into_iter().any(|j| j.name == joint.name);
            mark(&p, joint, place.at(joint.at), big);
        }
        if let Some(joint) = hovered {
            let at = place.at(joint.at) + vec2(16.0, -14.0);
            look::tag(&p, at, Align2::LEFT_BOTTOM, &joint.name);
        } else if let Some(joint) = chosen {
            let at = place.at(joint.at) + vec2(16.0, -14.0);
            let text = match joint.kind {
                Kind::Bend => format!("{}", joint.at[1]),
                _ => format!("{}, {}", joint.at[0], joint.at[1]),
            };
            look::tag(&p, at, Align2::LEFT_BOTTOM, &text);
        }
    }

    pub fn card(&mut self, ui: &mut Ui, sky: Rect, document: &mut Document) {
        let Some(joint) = self.chosen().cloned() else {
            return;
        };
        let wide = 264.0;
        let about = ui.painter().layout(
            joint.about.clone(),
            look::font(TEXT, 14.0),
            SOIL,
            wide - 40.0,
        );
        let rows = if joint.kind == Kind::Bend { 1 } else { 2 };
        let high = 132.0 + about.size().y + 38.0 * rows as f32;
        let corner = pos2(sky.right() - 28.0 - wide, sky.top() + 72.0);
        let r = Rect::from_min_size(corner, vec2(wide, high));
        ui.interact(r, ui.scope_id().with("card"), Sense::click_and_drag());
        look::card(ui.painter(), r);
        let p = ui.painter().with_clip_rect(r.shrink(8.0));
        let at = r.min + vec2(20.0, 16.0);
        look::text(&p, at, Align2::LEFT_TOP, &joint.name, BLACK, 23.0, INK);
        let y = r.top() + 52.0 + about.size().y + 12.0;
        p.galley(r.min + vec2(20.0, 50.0), about, SOIL);
        let mut to = joint.at;
        let mut row = Rect::from_min_size(pos2(r.left() + 20.0, y), vec2(wide - 40.0, 30.0));
        let mut done = false;
        for (i, name) in ["Across", "Down"].into_iter().enumerate() {
            if i == 0 && joint.kind == Kind::Bend {
                continue;
            }
            let response = look::number(ui, row, name, &mut to[i], 1);
            done |= response.drag_stopped() || response.lost_focus();
            if response.dragged() || response.has_focus() {
                self.swing[1] = ui.input(|i| i.time) + SWING;
            }
            row = row.translate(vec2(0.0, 38.0));
        }
        if to != joint.at {
            document.drag(joint.moved(&document.text, to));
        }
        if done {
            document.end_gesture();
        }
        let hint = "Arrow keys move it by 1, with Shift by 10. Alt drags in tenths.";
        let font = look::font(TEXT, 13.0);
        let hint = ui.painter().layout(hint.into(), font, SOIL, wide - 40.0);
        ui.painter().galley(row.min + vec2(0.0, 2.0), hint, SOIL);
        self.refresh(document);
    }

    /// Every point as it is written in the file, in as many columns as there is room for.
    pub fn list(&mut self, ui: &mut Ui, r: Rect) {
        let mut pressed = None;
        let groups = [
            ("[bones]", Kind::Bone),
            ("ball in [legs]", Kind::Ball),
            ("tip in [chains] and [parts]", Kind::Tip),
            ("bends in [parts]", Kind::Bend),
        ];
        let mut lines: Vec<Result<&Joint, &str>> = vec![];
        for (title, kind) in groups {
            let mut some = self.joints.iter().filter(|j| j.kind == kind).peekable();
            if some.peek().is_some() {
                lines.push(Err(title));
                lines.extend(some.map(Ok));
            }
        }
        let bed = r.with_min_y(r.top() + 24.0);
        let columns = ((bed.width() - 24.0) / 206.0).floor().max(1.0) as usize;
        let rows = lines.len().div_ceil(columns);
        let wide = (bed.width() - 24.0) / columns as f32;
        let mut inside = ui.new_child(UiBuilder::new().max_rect(bed).id_salt("points"));
        ScrollArea::vertical()
            .auto_shrink(false)
            .show(&mut inside, |ui| {
                let size = vec2(bed.width(), ROW * rows as f32 + 14.0);
                let (whole, _) = ui.allocate_exact_size(size, Sense::hover());
                for (i, line) in lines.iter().enumerate() {
                    let (column, row) = ((i / rows) as f32, (i % rows) as f32);
                    let at = pos2(
                        whole.left() + 12.0 + wide * column,
                        whole.top() + 4.0 + ROW * row,
                    );
                    let cell = Rect::from_min_size(at, vec2(wide - 10.0, ROW - 2.0));
                    match line {
                        Err(title) => {
                            let at = cell.left_center() + vec2(8.0, 0.0);
                            let p = ui.painter();
                            look::text(p, at, Align2::LEFT_CENTER, title, BOLD, 13.5, MIST);
                        }
                        Ok(joint) if self.line(ui, cell, joint) => {
                            pressed = Some(joint.name.clone())
                        }
                        Ok(_) => {}
                    }
                }
            });
        if let Some(name) = pressed {
            self.choose(name, ui.input(|i| i.time));
        }
    }

    fn line(&self, ui: &Ui, cell: Rect, joint: &Joint) -> bool {
        let on = self.chosen.as_ref() == Some(&joint.name);
        let response = look::press(ui, cell, &joint.name, Some(on));
        let p = ui.painter();
        if on || response.hovered() {
            let strong = if on { 0.22 } else { 0.1 };
            p.rect_filled(cell, 8.0, PIN.gamma_multiply(strong));
        }
        look::focus(p, &response, cell, 8.0);
        let value = match joint.kind {
            Kind::Bend => format!("{}", joint.at[1]),
            _ => format!("{}, {}", joint.at[0], joint.at[1]),
        };
        let right = cell.right_center() - vec2(8.0, 0.0);
        let value = look::text(p, right, Align2::RIGHT_CENTER, &value, TEXT, 14.0, MIST);
        let names = p.with_clip_rect(cell.with_max_x(value.left() - 6.0).intersect(p.clip_rect()));
        let left = cell.left_center() + vec2(8.0, 0.0);
        let (weight, color) = if on {
            (BLACK, PIN)
        } else {
            (TEXT, Color32::WHITE)
        };
        look::text(
            &names,
            left,
            Align2::LEFT_CENTER,
            &joint.name,
            weight,
            14.5,
            color,
        );
        response.clicked()
    }
}

/// Half the length of the line that stands for a bend.
const BEND: f32 = 46.0;

fn mark(p: &Painter, joint: &Joint, at: Pos2, big: bool) {
    let grow = if big { 3.0 } else { 0.0 };
    match joint.kind {
        Kind::Bone => look::pin(p, at, 5.5 + grow, PIN),
        // A foot rests on it.
        Kind::Ball => {
            let half = 11.0 + grow;
            let ends = [at - vec2(half, 0.0), at + vec2(half, 0.0)];
            p.line_segment(ends, Stroke::new(9.0, INK));
            p.line_segment(ends, Stroke::new(4.5, SHEET));
        }
        Kind::Tip => {
            look::pin(p, at, 5.5 + grow, SHEET);
            p.circle_filled(at, 2.2, INK);
        }
        Kind::Bend => {
            let ends = [at - vec2(BEND, 0.0), at + vec2(BEND, 0.0)];
            p.line_segment(ends, Stroke::new(5.0, INK));
            p.extend(Shape::dashed_line(&ends, Stroke::new(2.2, SHEET), 7.0, 5.0));
            look::pin(p, ends[1], 4.5 + grow, SHEET);
        }
    }
}
