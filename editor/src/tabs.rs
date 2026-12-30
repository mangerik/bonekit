//! The row of tabs at the top of the window: the start screen, every character that is open, and the way to another one.
//! On a Mac it lies in the title bar, beside the buttons of the window. It paints what app.rs tells it and gives back what
//! was pressed.

use std::path::PathBuf;

use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    Align2, Color32, CornerRadius, Mesh, Painter, PointerButton, Pos2, Rect, Response, Sense,
    Shape, Stroke, StrokeKind, TextureId, Ui, UiBuilder, Vec2, ViewportCommand, pos2, vec2,
};

use crate::acp;
use crate::clicks;
use crate::icons::{icon, icon_full};
use crate::look::{self, BOLD, BRIGHT, HIT, MEDIUM, MUTED, NEWS, PANEL, SIZE, SOFT, TEXT};

/// How high the row is.
pub const HIGH: f32 = 34.0;
/// The small picture of a character.
pub const FACE: Vec2 = vec2(26.0, 20.0);
/// Between the upper edge of the window and a tab.
const ABOVE: f32 = 3.0;
/// The words stand this much above the middle of a tab, at the height of the buttons of a Mac.
const LIFT: f32 = 1.5;
const ROUND: f32 = 8.0;
/// Clearly lighter than the tab in view, which stands out by that and by its rim.
const GROUND: Color32 = look::HOVER;
const RIM: Color32 = look::white(0.17);
/// The three buttons of a window on a Mac, in points of the screen.
const LIGHTS: f32 = 78.0;
/// How wide a tab is. The one in view always has the usual width; with many of them the others go down to the least,
/// and then the row scrolls. A long name is cut at the most.
const USUAL: f32 = 148.0;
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
/// The box of the plus.
const PLUS: f32 = 26.0;
/// The button at an end of the row that says what is out of sight there, with its distance to the tabs.
const AWAY: f32 = 42.0;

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
    /// An agent makes it, and nothing of it can be seen yet.
    pub empty: bool,
    /// It needs a light ground.
    pub pale: bool,
    /// It was drawn facing left, and its file has it facing right.
    pub left: bool,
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

/// How wide each tab is, from how wide it would like to be: the widest give way first. `on` is the one in view.
fn widths(wanted: &[f32], on: Option<usize>, room: f32) -> Vec<f32> {
    let least = |i| if Some(i) == on { USUAL } else { LEAST };
    let cut = |most: f32| {
        let one = move |(i, w): (usize, &f32)| w.max(USUAL).min(most.max(least(i)));
        wanted.iter().enumerate().map(one)
    };
    let (mut low, mut high) = (LEAST, MOST);
    if cut(low).sum::<f32>() > room {
        // The row scrolls. Half a tab at its end says that there are more.
        let left = room - on.map_or(0.0, |_| USUAL);
        let seen = ((left / LEAST).floor() - 0.5).max(1.5);
        low = (left / seen).max(LEAST);
        high = low;
    } else if cut(high).sum::<f32>() > room {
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

/// What a tab says that must not be missed, the most urgent first.
fn needs(sign: &Sign) -> Option<u8> {
    match sign.work {
        Work::Asks(_) => Some(0),
        Work::Ended(_, true) => Some(1),
        _ => sign.unsaved.then_some(2),
    }
}

impl Strip {
    pub fn follow(&mut self) {
        self.follow = true;
    }

    /// `on` is the tab in view. `taken` is the place of a button at the right end.
    pub fn ui(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        signs: &[Sign],
        on: usize,
        taken: f32,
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
        icon_full(&p, home.center() - vec2(0.0, LIFT), "house", 16.0, color);
        look::focus(&p, &response, home.shrink(2.0), 6.0);
        if response
            .on_hover_text(format!("Start screen   {keys}"))
            .clicked()
        {
            pressed = Some(Pressed::Tab(0));
        }

        let wanted: Vec<f32> = signs.iter().map(|s| wanted(&p, s)).collect();
        let row = r
            .with_min_x(home.right() + 4.0)
            .with_max_x(r.right() - taken - FREE - PLUS - 8.0);
        let widths = widths(&wanted, on.checked_sub(1), row.width());
        let all: f32 = widths.iter().sum();
        let hidden = (all - row.width()).max(0.0);
        if ui.rect_contains_pointer(row) {
            let wheel = ui.input(|i| i.smooth_scroll_delta());
            self.shift -= wheel.x + wheel.y;
        }
        // Nor may it get lost when the window is made narrow.
        let other = std::mem::replace(&mut self.room, row.width()) != row.width();
        let ends = |i: usize| {
            let start: f32 = widths[..i].iter().sum();
            [start, start + widths[i]]
        };
        // With a piece of the one beside it, and beside the buttons at the ends.
        let into_sight = |shift: f32, i: usize| {
            let [start, end] = ends(i);
            shift.max(end + AWAY - row.width()).min(start - AWAY)
        };
        if (std::mem::take(&mut self.follow) || other) && on > 0 {
            self.shift = into_sight(self.shift, on - 1);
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
        // Whoever is out of sight and needs somebody is told at that end of the row.
        let seen = [
            self.shift + if self.shift > 0.5 { AWAY } else { 0.0 },
            self.shift + row.width() - if self.shift < hidden - 0.5 { AWAY } else { 0.0 },
        ];
        for right in [false, true] {
            let away = |i: &usize| {
                let [_, end] = ends(*i);
                let work = if signs[*i].work == Work::None {
                    0.0
                } else {
                    WORK
                };
                match right {
                    true => end - 6.0 > seen[1],
                    false => end - 6.0 - CLOSE - work < seen[0],
                }
            };
            let mut all: Vec<usize> = (0..signs.len())
                .filter(|i| needs(&signs[*i]).is_some())
                .filter(away)
                .collect();
            all.sort_by_key(|i| needs(&signs[*i]));
            if !all.is_empty() && self::away(ui, row, right, &all, signs, calm) {
                self.shift = into_sight(self.shift, all[0]).clamp(0.0, hidden);
                ui.request_repaint();
            }
        }
        let end = (row.left() + all).min(row.right());
        let middle = pos2(end + 8.0 + PLUS / 2.0, home.center().y - LIFT);
        let plus = Rect::from_center_size(middle, Vec2::splat(PLUS));
        boxed(&p, plus);
        let name = "Open or make another one";
        if look::tool(ui, plus, "plus", name, "", None).clicked() {
            pressed = Some(Pressed::Tab(0));
        }
        if let Some(bar) = bar {
            let button = r.right() - taken..=r.right();
            let over = |x| (home.left()..=plus.right()).contains(&x) || button.contains(&x);
            title_bar(ui, &bar, over);
        }
        pressed
    }
}

/// The window is taken by the row, but not where it is `over` something to press: a click there that slips a little
/// stays a click.
fn title_bar(ui: &Ui, bar: &Response, over: impl Fn(f32) -> bool) {
    let from = ui.input(|i| i.pointer.press_origin());
    if clicks::twice(bar) {
        let large = ui.input(|i| i.viewport().maximized) == Some(true);
        ui.send_viewport_cmd(ViewportCommand::Maximized(!large));
    } else if bar.drag_started_by(PointerButton::Primary) && from.is_some_and(|from| !over(from.x))
    {
        ui.send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

/// A small box of its own in the row.
fn boxed(p: &Painter, r: Rect) {
    p.rect_filled(r, 7.0, look::RAISED);
    rim(p, r, 7);
}

/// Light on the upper edge.
fn rim(p: &Painter, r: Rect, round: u8) {
    let p = p.with_clip_rect(p.clip_rect().intersect(r.with_max_y(r.top() + 4.0)));
    let line = Stroke::new(1.0, RIM);
    p.rect_stroke(r, CornerRadius::same(round), line, StrokeKind::Inside);
}

/// The button at one end of the row that stands for the tabs out of sight there. It shows the most urgent of them, and
/// a press brings that one into sight.
fn away(ui: &Ui, row: Rect, right: bool, all: &[usize], signs: &[Sign], calm: bool) -> bool {
    let size = vec2(AWAY - 4.0, PLUS);
    let x = match right {
        true => row.right() - size.x,
        false => row.left(),
    };
    let r = Rect::from_min_size(
        pos2(x, row.center().y + ABOVE / 2.0 - LIFT - size.y / 2.0),
        size,
    );
    let words = |i: &usize| format!("{}: {}", signs[*i].name, signs[*i].words().join(", "));
    let list: Vec<String> = all.iter().map(words).collect();
    let name = format!("Out of sight, {}", list.join("; "));
    let response = look::press(ui, r, &name, None);
    let p = ui.painter();
    // The tabs end before it.
    let (behind, x, colors) = match right {
        true => (
            row.with_min_x(r.left() - 4.0),
            r.left() - 4.0 - FADE,
            [CLEAR, GROUND],
        ),
        false => (
            row.with_max_x(r.right() + 4.0),
            r.right() + 4.0,
            [GROUND, CLEAR],
        ),
    };
    p.rect_filled(behind, 0.0, GROUND);
    fade(
        p,
        Rect::from_x_y_ranges(x..=x + FADE, row.y_range()),
        colors,
    );
    boxed(p, r);
    if response.hovered() {
        p.rect_filled(r, 7.0, look::CHOSEN);
    }
    let (arrow, side) = match right {
        true => ("chevron-right", 1.0),
        false => ("chevron-left", -1.0),
    };
    let color = if response.hovered() { BRIGHT } else { SOFT };
    icon(p, r.center() + vec2(side * 9.0, 0.0), arrow, 14.0, color);
    let at = r.center() - vec2(side * 7.0, 0.0);
    let first = &signs[all[0]];
    match needs(first) {
        Some(2) => {
            p.circle_filled(at, 3.5, BRIGHT);
        }
        _ => agent(ui, at, &first.work, calm),
    }
    look::focus(p, &response, r, 7.0);
    response.on_hover_text(list.join("\n")).clicked()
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
        rim(p, r, top);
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
        p.rect_filled(r, 6.0, look::CHOSEN);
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
    // Many coloured pictures side by side are a noise, so only the one in view is full.
    match sign.face {
        Some(picture) => {
            let (size, tint) = if light { (1.0, 1.0) } else { (0.8, 0.45) };
            let place = Rect::from_center_size(face.center(), FACE * size);
            let tint = Color32::WHITE.gamma_multiply(tint);
            if sign.pale {
                p.rect_filled(place, 4.0, look::SHEET.gamma_multiply(size));
            }
            p.image(picture, place, look::facing(sign.left), tint);
        }
        None if sign.empty => {
            let place = Rect::from_center_size(face.center(), Vec2::splat(15.0));
            let corners = [
                place.left_top(),
                place.right_top(),
                place.right_bottom(),
                place.left_bottom(),
                place.left_top(),
            ];
            let stroke = Stroke::new(1.0, look::NEWS);
            p.extend(Shape::dashed_line(&corners, stroke, 2.6, 2.4));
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
    words.splice(0..0, sign.path.map(|path| acp::shown(path)));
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
pub fn fade(p: &Painter, r: Rect, [from, to]: [Color32; 2]) {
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
        assert_eq!(widths(&[160.0, 180.0], None, 900.0), [160.0, 180.0]);
        // Nobody is wider than the most or narrower than usual, with room.
        assert_eq!(widths(&[400.0, 90.0], None, 900.0), [MOST, USUAL]);
        let some = widths(&[90.0, 400.0, 210.0], None, 500.0);
        assert_eq!(some[0], USUAL);
        assert!(some[1] == some[2] && some.iter().sum::<f32>() <= 500.0);
        // The one in view stays as wide as usual.
        let some = widths(&[90.0; 5], Some(2), 620.0);
        assert!(some[2] == USUAL && some[0] < USUAL && some.iter().sum::<f32>() <= 620.0);
        // Then the row scrolls, with half a tab at its end.
        let some = widths(&[200.0; 10], Some(0), 700.0);
        assert!(some[0] >= USUAL && some[1] >= LEAST);
        let seen = (700.0 - USUAL) / some[1];
        assert!((seen.fract() - 0.5).abs() < 0.05, "{seen}");
    }
}
