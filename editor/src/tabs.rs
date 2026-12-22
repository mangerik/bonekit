//! The row of tabs at the top of the window: the start screen, every character that is open, and the way to another one.
//! On a Mac it lies in the title bar, beside the buttons of the window. It paints what app.rs tells it and gives back what
//! was pressed.

use std::ops::RangeInclusive;
use std::path::PathBuf;

use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    Align2, Color32, CornerRadius, Mesh, Painter, PointerButton, Pos2, Rect, Response, Sense,
    Shape, Stroke, TextureId, Ui, UiBuilder, Vec2, ViewportCommand, pos2, vec2,
};

use crate::icons::icon;
use crate::look::{self, BOLD, BRIGHT, HIT, HOVER, MEDIUM, MUTED, NEWS, PANEL, SIZE, SOFT, TEXT};

/// How high the row is.
pub const HIGH: f32 = 34.0;
/// The small picture of a character.
pub const FACE: Vec2 = vec2(26.0, 20.0);
/// Between the upper edge of the window and a tab.
const ABOVE: f32 = 3.0;
/// The words stand this much above the middle of a tab, at the height of the buttons of a Mac.
const LIFT: f32 = 1.5;
const ROUND: f32 = 8.0;
const GROUND: Color32 = look::RAISED;
/// The three buttons of a window on a Mac, in points of the screen.
const LIGHTS: f32 = 78.0;
/// How wide a tab is. A long name is cut at the most, and with many tabs the least is where the row begins to scroll.
const LEAST: f32 = 112.0;
const MOST: f32 = 220.0;
const PAD: f32 = 9.0;
/// The place of the button that closes a tab, and that of the sign of its agent.
const CLOSE: f32 = 20.0;
const WORK: f32 = 20.0;
const HOME: f32 = 38.0;
const FADE: f32 = 24.0;
/// What stays free at the right end, to take the window by.
const FREE: f32 = 40.0;

/// How high the row is when everything in the window has this size. The buttons of a Mac do not become smaller with it.
pub fn high(size: f32) -> f32 {
    match cfg!(target_os = "macos") {
        true => HIGH.max(HIGH / size),
        false => HIGH,
    }
}

/// How it stands with the agent of a character, with its name.
#[derive(Clone, Debug, PartialEq)]
pub enum Work {
    None,
    Works(String),
    Asks(String),
    /// Since the tab was in view last, and whether something went wrong.
    Ended(String, bool),
}

impl Work {
    fn words(&self) -> Option<String> {
        match self {
            Work::None => None,
            Work::Works(agent) => Some(format!("{agent} is at work")),
            Work::Asks(agent) => Some(format!("{agent} asks you something")),
            Work::Ended(agent, false) => Some(format!("{agent} is done")),
            Work::Ended(agent, true) => Some(format!("{agent} has stopped with a problem")),
        }
    }
}

/// What a tab says about its character.
pub struct Sign<'a> {
    pub name: &'a str,
    pub path: Option<&'a PathBuf>,
    pub face: Option<TextureId>,
    pub unsaved: bool,
    pub work: Work,
}

impl Sign<'_> {
    /// All of it in words.
    fn words(&self) -> Vec<String> {
        let unsaved = self.unsaved.then(|| "not saved".to_string());
        unsaved.into_iter().chain(self.work.words()).collect()
    }
}

/// Counted from the start screen, which is 0.
pub enum Pressed {
    Tab(usize),
    Close(usize),
}

/// How far the row is scrolled.
#[derive(Default)]
pub struct Strip {
    shift: f32,
    /// The tab in view has to come into sight.
    follow: bool,
    /// How wide the row was.
    room: f32,
}

/// How wide each tab is, from how wide it would like to be: the widest give way first.
fn widths(wanted: &[f32], room: f32) -> Vec<f32> {
    if LEAST * wanted.len() as f32 > room {
        // The row scrolls. Half a tab at its end says that there are more.
        let seen = ((room / LEAST).floor() - 0.5).max(1.5);
        return vec![(room / seen).floor(); wanted.len()];
    }
    let cut = |most: f32| wanted.iter().map(move |w| w.clamp(LEAST, most));
    let (mut low, mut high) = (LEAST, MOST);
    if cut(high).sum::<f32>() > room {
        for _ in 0..20 {
            let middle = (low + high) / 2.0;
            match cut(middle).sum::<f32>() > room {
                true => high = middle,
                false => low = middle,
            }
        }
        high = low;
    }
    // Whole points, so that no name is blurred.
    cut(high).map(f32::floor).collect()
}

impl Strip {
    pub fn follow(&mut self) {
        self.follow = true;
    }

    /// `on` is the tab in view.
    pub fn ui(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        signs: &[Sign],
        on: usize,
        calm: bool,
    ) -> Option<Pressed> {
        let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt("tabs"));
        inside.shrink_clip_rect(r);
        let ui = &mut inside;
        let p = ui.painter().clone();
        p.rect_filled(r, 0.0, GROUND);
        let mut left = r.left() + 8.0;
        let bar = cfg!(target_os = "macos").then(|| {
            let id = ui.scope_id().with("bar");
            ui.interact(r, id, Sense::click_and_drag())
        });
        if bar.is_some() && ui.input(|i| i.viewport().fullscreen) != Some(true) {
            left = r.left() + LIGHTS / ui.ctx().zoom_factor();
        }
        let mut pressed = None;
        let r = r.with_min_y(r.bottom() - HIGH);
        let tab = |x: f32, wide: f32| {
            Rect::from_min_max(pos2(x, r.top() + ABOVE), pos2(x + wide, r.bottom()))
        };
        let home = tab(left, HOME);
        let keys = look::keys("Ctrl+1");
        let response = look::press(ui, home, "Home", Some(on == 0));
        let light = ground(&p, home, on == 0, response.hovered());
        let color = if light { BRIGHT } else { SOFT };
        icon(&p, home.center() - vec2(0.0, LIFT), "house", 16.0, color);
        look::focus(&p, &response, home.shrink(2.0), 6.0);
        if response
            .on_hover_text(format!("All characters   {keys}"))
            .clicked()
        {
            pressed = Some(Pressed::Tab(0));
        }

        let wanted: Vec<f32> = signs.iter().map(|s| wanted(&p, s)).collect();
        let row = r
            .with_min_x(home.right() + 4.0)
            .with_max_x(r.right() - FREE - 32.0);
        let widths = widths(&wanted, row.width());
        let all: f32 = widths.iter().sum();
        let hidden = (all - row.width()).max(0.0);
        if ui.rect_contains_pointer(row) {
            let wheel = ui.input(|i| i.smooth_scroll_delta());
            self.shift -= wheel.x + wheel.y;
        }
        // Nor may it get lost when the window is made narrow.
        let other = std::mem::replace(&mut self.room, row.width()) != row.width();
        if (std::mem::take(&mut self.follow) || other) && on > 0 {
            let start: f32 = widths[..on - 1].iter().sum();
            let end = start + widths[on - 1];
            // With a piece of the one beside it.
            self.shift = self.shift.max(end + FADE - row.width()).min(start - FADE);
        }
        self.shift = self.shift.clamp(0.0, hidden);
        let mut list = ui.new_child(UiBuilder::new().max_rect(row).id_salt("row"));
        // The tab in view reaches a little into what is beside it.
        list.shrink_clip_rect(match hidden > 0.0 {
            true => row,
            false => row.expand2(vec2(ROUND, 0.0)),
        });
        let mut x = row.left() - self.shift;
        for (i, (sign, wide)) in signs.iter().zip(&widths).enumerate() {
            let place = tab(x, *wide);
            x += wide;
            let beside = i + 1 == on || i + 2 == on || i + 1 == signs.len();
            if !beside {
                let y = place.center().y - LIFT;
                let p = list.painter();
                look::hair_down(p, place.right() - 0.5, (y - 7.0)..=(y + 7.0), look::EDGE);
            }
            if list.clip_rect().intersects(place)
                && let Some(new) = one(&list, place, i + 1, sign, i + 1 == on, calm)
            {
                pressed = Some(new);
            }
        }
        if self.shift > 0.5 {
            fade(&p, row.with_max_x(row.left() + FADE), [GROUND, CLEAR]);
        }
        if self.shift < hidden - 0.5 {
            fade(&p, row.with_min_x(row.right() - FADE), [CLEAR, GROUND]);
        }
        let end = (row.left() + all).min(row.right());
        let middle = pos2(end + 20.0, home.center().y - LIFT);
        let plus = Rect::from_center_size(middle, vec2(26.0, 26.0));
        let name = "Open or make another character";
        if look::tool(ui, plus, "plus", name, "", None).clicked() {
            pressed = Some(Pressed::Tab(0));
        }
        if let Some(bar) = bar {
            title_bar(ui, &bar, home.left()..=plus.right());
        }
        pressed
    }
}

/// The window is taken by the row, but not by what stands `between`: a click there that slips a little
/// stays a click.
fn title_bar(ui: &Ui, bar: &Response, between: RangeInclusive<f32>) {
    let from = ui.input(|i| i.pointer.press_origin());
    if bar.double_clicked() {
        let large = ui.input(|i| i.viewport().maximized) == Some(true);
        ui.send_viewport_cmd(ViewportCommand::Maximized(!large));
    } else if bar.drag_started_by(PointerButton::Primary)
        && from.is_some_and(|from| !between.contains(&from.x))
    {
        ui.send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

fn wanted(p: &Painter, sign: &Sign) -> f32 {
    let name = p.layout_no_wrap(sign.name.into(), look::font(MEDIUM, SIZE), BRIGHT);
    let work = if sign.work == Work::None { 0.0 } else { WORK };
    (PAD + FACE.x + 6.0 + name.size().x + 8.0 + work + CLOSE + 6.0).ceil()
}

/// Behind a tab: the one in view is one piece with what lies below the row. Gives whether its words are bright.
fn ground(p: &Painter, r: Rect, on: bool, under_pointer: bool) -> bool {
    if on {
        let top = ROUND as u8;
        let corners = CornerRadius {
            nw: top,
            ne: top,
            sw: 0,
            se: 0,
        };
        p.rect_filled(r, corners, PANEL);
        // Its feet go out in a curve.
        for (x, middle) in [
            (r.left() - ROUND, r.left() - ROUND),
            (r.right(), r.right() + ROUND),
        ] {
            let foot = Rect::from_min_size(pos2(x, r.bottom() - ROUND), Vec2::splat(ROUND));
            let p = p.with_clip_rect(p.clip_rect().intersect(foot));
            p.rect_filled(foot, 0.0, PANEL);
            p.circle_filled(pos2(middle, foot.top()), ROUND, GROUND);
        }
    } else if under_pointer {
        let r = r.with_max_y(r.bottom() - 3.0).shrink2(vec2(2.0, 0.0));
        p.rect_filled(r, 6.0, HOVER);
    }
    on || under_pointer
}

fn one(ui: &Ui, r: Rect, n: usize, sign: &Sign, on: bool, calm: bool) -> Option<Pressed> {
    let mut words = sign.words();
    let label = [&[sign.name.to_string()], &words[..]].concat().join(", ");
    // Two characters may have the same name.
    let place = format!("tab {n}");
    let response = look::press_in(ui, r, &place, &label, Some(on));
    let here = ui.rect_contains_pointer(r);
    let middle = r.center().y - LIFT;
    let button = Rect::from_center_size(
        pos2(r.right() - 6.0 - CLOSE / 2.0, middle),
        Vec2::splat(CLOSE),
    );
    let close = look::press_in(ui, button, &place, &format!("Close {}", sign.name), None);
    let p = ui.painter();
    let light = ground(p, r, on, here);
    let face = Rect::from_min_size(pos2(r.left() + PAD, middle - FACE.y / 2.0), FACE);
    match sign.face {
        Some(picture) => {
            let tint = if light { 1.0 } else { 0.75 };
            let tint = Color32::WHITE.gamma_multiply(tint);
            p.image(picture, face, look::whole(), tint);
        }
        None => icon(p, face.center(), "bone", 14.0, MUTED),
    }
    // Without anything in its place the name may go on to the end.
    let free = !on && !here && !sign.unsaved && !close.has_focus();
    let mut right = if free { r.right() - 6.0 } else { button.left() };
    if sign.work != Work::None {
        right -= WORK;
        agent(ui, pos2(right + WORK / 2.0, middle), &sign.work, calm);
    }
    let (weight, color) = match (on, light) {
        (true, _) => (MEDIUM, BRIGHT),
        (_, true) => (TEXT, BRIGHT),
        _ => (TEXT, SOFT),
    };
    let start = face.right() + 6.0;
    let mut job = LayoutJob::simple_singleline(sign.name.into(), look::font(weight, SIZE), color);
    job.wrap = TextWrapping::truncate_at_width((right - 2.0 - start).max(0.0));
    let name = p.layout_job(job);
    p.galley(pos2(start, middle - name.size().y / 2.0), name, color);
    closing(p, &close, on || here, sign.unsaved);
    look::focus(p, &response, r.shrink(2.0), 6.0);
    if close.clicked() {
        return Some(Pressed::Close(n));
    }
    let keys = look::keys("Ctrl+W");
    close.on_hover_text(match on {
        true => format!("Close   {keys}"),
        false => "Close".into(),
    });
    words.splice(0..0, sign.path.map(|path| path.display().to_string()));
    let about = words.join("\n");
    (response.on_hover_text(about).clicked()).then_some(Pressed::Tab(n))
}

/// The button that closes a tab. What is not saved is a dot in its place until the pointer comes.
fn closing(p: &Painter, button: &Response, seen: bool, unsaved: bool) {
    let r = button.rect;
    if button.hovered() {
        p.rect_filled(r, 5.0, look::CHOSEN);
    }
    // The dot gives way only to who is about to press it.
    if unsaved && !button.hovered() && !button.has_focus() {
        p.circle_filled(r.center(), 3.5, BRIGHT);
    } else if seen || button.has_focus() {
        let color = if button.hovered() { BRIGHT } else { MUTED };
        icon(p, r.center(), "x", 12.0, color);
    }
    look::focus(p, button, r, 5.0);
}

/// The agent of a character: a ring that turns while it works, a question, and a check when it is done.
fn agent(ui: &Ui, at: Pos2, work: &Work, calm: bool) {
    let p = ui.painter();
    match work {
        Work::None => {}
        Work::Works(_) => {
            const R: f32 = 5.0;
            p.circle_stroke(at, R, Stroke::new(1.5, NEWS.gamma_multiply(0.3)));
            let turn = match calm {
                true => -0.25,
                false => ui.input(|i| i.time).rem_euclid(1.1) as f32 / 1.1,
            };
            let arc = (0..=10).map(|i| {
                let angle = (turn + i as f32 / 40.0) * std::f32::consts::TAU;
                at + Vec2::angled(angle) * R
            });
            p.add(Shape::line(arc.collect(), Stroke::new(1.5, NEWS)));
            if !calm {
                ui.request_repaint_after(std::time::Duration::from_millis(33));
            }
        }
        Work::Asks(_) => {
            p.circle_filled(at, 7.0, NEWS);
            let ink = look::INK;
            look::text(p, at, Align2::CENTER_CENTER, "?", BOLD, 11.0, ink);
        }
        Work::Ended(_, false) => icon(p, at, "check", 14.0, NEWS),
        Work::Ended(_, true) => icon(p, at, "triangle-alert", 13.0, HIT),
    }
}

const CLEAR: Color32 = Color32::TRANSPARENT;

/// From one colour at the left to another one at the right.
fn fade(p: &Painter, r: Rect, [from, to]: [Color32; 2]) {
    let mut mesh = Mesh::default();
    for (x, color) in [(r.left(), from), (r.right(), to)] {
        mesh.colored_vertex(pos2(x, r.top()), color);
        mesh.colored_vertex(pos2(x, r.bottom()), color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    p.add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_names_give_way_first() {
        assert_eq!(widths(&[130.0, 150.0], 900.0), [130.0, 150.0]);
        // Nobody is wider than the most, also with room.
        assert_eq!(widths(&[400.0], 900.0), [MOST]);
        let some = widths(&[120.0, 400.0, 210.0], 450.0);
        assert_eq!(some[0], 120.0);
        assert!(some[1] == some[2] && some.iter().sum::<f32>() <= 450.0);
        // Then the row scrolls.
        let some = widths(&[200.0; 10], 700.0);
        assert!(some[0] >= LEAST && (700.0 / some[0] - 5.5).abs() < 0.05);
    }
}
