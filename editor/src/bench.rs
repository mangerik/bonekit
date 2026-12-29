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

use crate::agent::Changes;
use crate::document::Document;
use crate::joints::{self, Joint, Kind};
use crate::look::{
    self, ACCENT, ACCENT_LIGHT, BRIGHT, FAINT, HOVER, INK, LINE, MEDIUM, MUTED, PANEL, SIZE, SMALL,
    SOFT, TEXT,
};
use crate::stage::Place;

/// How near the pointer has to be to a point, in pixels.
const REACH: f32 = 18.0;
/// Of points that lie on each other the hand takes the chosen one, which counts as nearer by so many pixels.
const AHEAD: f32 = 2.0;
/// Seconds the limb goes on swinging after it was let go.
const SWING: f64 = 1.6;
const ROW: f32 = look::ROW;
const TITLE: f32 = 40.0;
/// A point with its numbers needs this much.
const WIDE: f32 = 192.0;

#[derive(Default)]
pub struct Bench {
    joints: Vec<Joint>,
    revision: u64,
    chosen: Option<String>,
    /// Where the point and the pointer were when the drag began.
    held: Option<([f64; 2], Pos2)>,
    /// When the limb began to swing and when it stops.
    swing: [f64; 2],
    /// Points on their way from where they were, and how far they have come.
    moving: Option<(Vec<Joint>, f64)>,
    /// Where each point stands in the list, for who wants to point at it.
    pub places: Vec<(String, Pos2)>,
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

    /// What an agent has moved goes to its new place. `old` is the file before it.
    pub fn follow(&mut self, old: Option<(&str, f64)>) {
        self.moving = old.map(|(text, part)| {
            let was = self.moving.take().map(|m| m.0);
            (was.unwrap_or_else(|| joints::read(text)), part)
        });
    }

    /// Where a point is shown.
    fn seen(&self, joint: &Joint) -> [f64; 2] {
        let Some((old, part)) = &self.moving else {
            return joint.at;
        };
        let was = old.iter().find(|j| j.name == joint.name);
        let was = was.map_or(joint.at, |j| j.at);
        [0, 1].map(|i| was[i] + (joint.at[i] - was[i]) * part)
    }

    pub fn chosen(&self) -> Option<&Joint> {
        let name = self.chosen.as_ref()?;
        self.joints.iter().find(|j| j.name == *name)
    }

    pub fn joints(&self) -> impl Iterator<Item = &Joint> {
        self.joints.iter()
    }

    pub fn joint(&self, name: &str) -> Option<&Joint> {
        self.joints.iter().find(|j| j.name == name)
    }

    /// Tips and bends show only with the limb they belong to.
    fn shows(&self, joint: &Joint) -> bool {
        match joint.kind {
            Kind::Bone | Kind::Part | Kind::Ball => true,
            _ => self.chosen().is_some_and(|c| {
                c.name == joint.name || c.near.iter().any(|b| joint.near.contains(b))
            }),
        }
    }

    fn under(&self, at: Pos2, place: Place) -> Option<&Joint> {
        let near = |j: &&Joint| {
            let spot = place.at(j.at);
            let far = match j.kind {
                // Anywhere along the line.
                Kind::Bend if (spot.x - at.x).abs() < BEND + 8.0 => (spot.y - at.y).abs() + 4.0,
                _ => spot.distance(at),
            };
            match self.chosen.as_ref() == Some(&j.name) {
                true => far - AHEAD,
                false => far,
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
            // A click beside every joint lets go of the one that was chosen.
            let at = stage.interact_pointer_pos();
            if at.is_none_or(|at| self.under(at, place).is_none()) {
                self.chosen = None;
            }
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

    /// `left` is a drawing that stands in a mirror. There the arrows still go the way they point.
    pub fn keys(&mut self, ui: &Ui, left: bool, document: &mut Document) {
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.chosen = None;
        }
        let right = if left { -1.0 } else { 1.0 };
        let arrows = [
            (Key::ArrowLeft, [-right, 0.0]),
            (Key::ArrowRight, [right, 0.0]),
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
    pub fn news(&self, ui: &Ui, sky: Rect, place: Place, news: &Changes, there: f32) {
        let mut p = ui.painter().with_clip_rect(sky);
        p.set_opacity(there);
        for joint in self.joints.iter().filter(|j| news.joints.contains(&j.name)) {
            look::news(&p, place.at(self.seen(joint)));
        }
    }

    pub fn draw(&self, ui: &Ui, sky: Rect, place: Place) {
        let p = ui.painter().with_clip_rect(sky);
        let chosen = self.chosen();
        let hovered = ui.input(|i| i.pointer.hover_pos());
        let hovered = hovered.filter(|at| sky.contains(*at) && self.held.is_none());
        let hovered = hovered.and_then(|at| self.under(at, place));
        let part = |j: &Joint| chosen.is_some_and(|c| c.near.contains(&j.bone));
        for joint in &self.joints {
            let parent = joint.parent.as_ref().and_then(|p| self.joint(p));
            // Root only says where the character stands.
            let Some(parent) = parent.filter(|p| p.parent.is_some()) else {
                continue;
            };
            let color = if part(joint) { ACCENT } else { Color32::WHITE };
            look::bone(
                &p,
                [place.at(self.seen(parent)), place.at(self.seen(joint))],
                1.5,
                color,
            );
        }
        for joint in self.joints.iter().filter(|j| self.shows(j)) {
            let mut hot = [chosen, hovered].into_iter().flatten();
            let hot = hot.any(|j| j.name == joint.name);
            mark(&p, joint, place.at(self.seen(joint)), hot);
        }
        if let Some(joint) = hovered {
            let at = place.at(self.seen(joint)) + vec2(16.0, -14.0);
            look::tag(&p, at, Align2::LEFT_BOTTOM, &joint.name);
        } else if let Some(joint) = chosen {
            let at = place.at(self.seen(joint)) + vec2(16.0, -14.0);
            let text = match joint.kind {
                Kind::Bend => format!("{}", joint.at[1]),
                _ => format!("{}, {}", joint.at[0], joint.at[1]),
            };
            look::tag(&p, at, Align2::LEFT_BOTTOM, &text);
        }
    }

    /// The numbers of the point in hand.
    pub fn panel(&mut self, ui: &mut Ui, r: Rect, document: &mut Document) {
        let p = ui.painter().with_clip_rect(r);
        let head = r.with_max_y(r.top() + 44.0);
        let mut y = head.bottom();
        let Some(joint) = self.chosen().cloned() else {
            look::head(&p, head, "bone", "Joints", "");
            y += 6.0;
            let says = "Take a point on the stage, or one of the list.";
            return look::note(&p, r, &mut y, says);
        };
        look::head(&p, head, "bone", &joint.name, "");
        look::section(&p, r, &mut y, "Point", "", "drawing units");
        let mut to = joint.at;
        let mut done = false;
        let places = look::pair(r, &mut y);
        for (i, place) in places.into_iter().enumerate() {
            let (letter, name) = [("X", "Across"), ("Y", "Down")][i];
            if i == 0 && joint.kind == Kind::Bend {
                continue;
            }
            // A bend is only a height, which then has the row for itself.
            let place = match joint.kind {
                Kind::Bend => place.with_min_x(places[0].left()),
                _ => place,
            };
            let response = look::field(ui, place, letter, name, "", &mut to[i], 1);
            done |= response.drag_stopped() || response.lost_focus();
            if response.dragged() || response.has_focus() {
                self.swing[1] = ui.input(|i| i.time) + SWING;
            }
        }
        let keys = "Arrow keys move it by 1, with Shift by 10. Alt drags in tenths.";
        let mut about = joint.about.clone();
        if let Some(first) = about.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        look::note(&p, r, &mut y, &format!("{about}. {keys}"));
        if to != joint.at {
            document.drag(joint.moved(&document.text, to));
        }
        if done {
            document.end_gesture();
        }
        self.refresh(document);
    }

    /// Every point as it is written in the file. The groups stand below the left column, as those of the timeline do, and
    /// their points beside them, in as many columns as there is room for. `names` is where the left column ends.
    pub fn list(&mut self, ui: &mut Ui, r: Rect, names: f32) {
        let p = ui.painter().clone();
        p.rect_filled(r, 0.0, PANEL);
        let head = r.with_max_y(r.top() + TITLE);
        let count = self.joints.len().to_string();
        look::title(&p, head, None, "Points", &count);
        look::hair_across(&p, r.x_range(), head.bottom() - 1.0, LINE);
        look::hair_down(&p, names - 1.0, head.bottom()..=r.bottom(), LINE);
        let bed = r.with_min_y(head.bottom());
        let groups = [
            ("Bones", "[bones]", Kind::Bone),
            ("Parts", "[parts]", Kind::Part),
            ("Balls of the feet", "[legs]", Kind::Ball),
            ("Tips", "[chains], [parts]", Kind::Tip),
            ("Bends", "[parts]", Kind::Bend),
        ];
        let groups = groups.map(|(name, place, kind)| {
            let some: Vec<&Joint> = self.joints.iter().filter(|j| j.kind == kind).collect();
            (name, place, some)
        });
        let inner = bed.right() - names - 12.0;
        let columns = (inner / WIDE).floor().max(1.0) as usize;
        let wide = inner / columns as f32;
        let high = |n: usize| n.div_ceil(columns) as f32 * ROW + 13.0;
        let all: f32 = groups
            .iter()
            .filter(|g| !g.2.is_empty())
            .map(|g| high(g.2.len()))
            .sum();
        let mut pressed = None;
        let mut places = vec![];
        let mut inside = ui.new_child(UiBuilder::new().max_rect(bed).id_salt("points"));
        inside.shrink_clip_rect(bed);
        let area = ScrollArea::vertical().auto_shrink(false);
        let shown = area.show(&mut inside, |ui| {
            let (whole, _) = ui.allocate_exact_size(vec2(bed.width(), all), Sense::hover());
            let p = ui.painter().clone();
            let mut y = whole.top();
            for (name, place, points) in groups.iter().filter(|g| !g.2.is_empty()) {
                if y > whole.top() {
                    look::hair_across(&p, bed.x_range(), y - 1.0, LINE);
                }
                let middle = y + 6.0 + ROW / 2.0;
                let at = pos2(bed.left() + look::RIM, middle);
                let end = look::text(&p, at, Align2::LEFT_CENTER, name, TEXT, SIZE, SOFT);
                let at = pos2(end.right() + 8.0, middle);
                let count = points.len().to_string();
                look::text(&p, at, Align2::LEFT_CENTER, &count, TEXT, 12.0, MUTED);
                let at = pos2(names - look::RIM, middle);
                look::text(&p, at, Align2::RIGHT_CENTER, place, TEXT, SMALL, FAINT);
                for (i, joint) in points.iter().enumerate() {
                    let (column, row) = ((i % columns) as f32, (i / columns) as f32);
                    let at = pos2(names + 6.0 + wide * column, y + 6.0 + ROW * row);
                    let cell = Rect::from_min_size(at, vec2(wide - 6.0, ROW));
                    if bed.contains(cell.center_bottom()) {
                        let at = cell.left_center() + vec2(wide * 0.55, 4.0);
                        places.push((joint.name.clone(), at));
                    }
                    if self.line(ui, cell, joint) {
                        pressed = Some(joint.name.clone());
                    }
                }
                y += high(points.len());
            }
        });
        look::fade(inside.painter(), &shown, PANEL);
        self.places = places;
        if let Some(name) = pressed {
            self.choose(name, ui.input(|i| i.time));
        }
    }

    fn line(&self, ui: &Ui, cell: Rect, joint: &Joint) -> bool {
        let on = self.chosen.as_ref() == Some(&joint.name);
        let response = look::press(ui, cell, &joint.name, Some(on));
        let p = ui.painter();
        if on || response.hovered() {
            p.rect_filled(cell, 6.0, HOVER);
        }
        look::focus(p, &response, cell, 6.0);
        let one = |n: f64| look::figure(n, 1);
        let value = match joint.kind {
            Kind::Bend => one(joint.at[1]),
            _ => format!("{}, {}", one(joint.at[0]), one(joint.at[1])),
        };
        // Right of the name and not at the far end, or the eye would lose the row between them.
        let right = cell.right_center() - vec2(12.0, 0.0);
        let color = if on { ACCENT_LIGHT } else { MUTED };
        let value = look::text(p, right, Align2::RIGHT_CENTER, &value, TEXT, SIZE, color);
        let names = p.with_clip_rect(cell.with_max_x(value.left() - 6.0).intersect(p.clip_rect()));
        let left = cell.left_center() + vec2(8.0, 0.0);
        let (weight, color) = if on { (MEDIUM, BRIGHT) } else { (TEXT, SOFT) };
        let side = Align2::LEFT_CENTER;
        look::text(&names, left, side, &joint.name, weight, SIZE, color);
        response.clicked()
    }
}

/// Half the length of the line that stands for a bend.
const BEND: f32 = 46.0;

fn mark(p: &Painter, joint: &Joint, at: Pos2, hot: bool) {
    let grow = if hot { 2.0 } else { 0.0 };
    let color = if hot { ACCENT } else { Color32::WHITE };
    match joint.kind {
        Kind::Bone | Kind::Part => look::pin(p, at, 3.4 + grow, color),
        // A foot rests on it.
        Kind::Ball => {
            let half = vec2(10.0 + grow, 0.0);
            look::bone(p, [at - half, at + half], 3.4, color);
        }
        Kind::Tip => {
            look::pin(p, at, 3.8 + grow, color);
            p.circle_filled(at, 1.5, INK);
        }
        Kind::Bend => {
            let ends = [at - vec2(BEND, 0.0), at + vec2(BEND, 0.0)];
            p.line_segment(ends, Stroke::new(3.6, INK.gamma_multiply(0.75)));
            p.extend(Shape::dashed_line(&ends, Stroke::new(1.4, color), 6.0, 4.0));
            look::pin(p, ends[1], 3.0 + grow, color);
        }
    }
}
