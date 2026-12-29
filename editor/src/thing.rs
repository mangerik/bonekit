//! A drawn thing of a page, alive in the editor: it answers the pointer as `<bonekit-view>` does in a page, see `View` in
//! crates/web/bonekit.js. The same runtime moves both, so what is seen here is what a visitor sees.

use std::sync::Arc;

use bonekit_play::{Actor, Character, Look, Picture, TICK};
use eframe::egui::{
    self, Align2, Color32, Event, Key, PointerButton, Pos2, Rect, Response, Sense, TextEdit, Ui,
    UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use eframe::wgpu;
use kurbo::Vec2 as Point;

use crate::clicks;
use crate::look::{self, BOLD, BRIGHT, CHOSEN, EDGE, FAINT, MEDIUM, MUTED, SIZE, SOFT, TEXT};
use crate::paint::{Atlas, Canvas, Painter, View};
use crate::stage::Place;

/// The lasting states that a page knows by itself. The others are switched by its script.
const KNOWN: [&str; 6] = ["hover", "press", "focus", "on", "busy", "disabled"];
/// The value that a page gives by how far it has scrolled.
pub const SCROLL: &str = "scroll";
/// A long press: so many seconds, without moving more than so many px.
const LONG: f64 = 0.5;
const STILL: f32 = 10.0;
/// After so many ticks that look the same nothing has to be painted anew, because two of them are mixed.
const RESTED: u8 = 2;
/// How wide the thumb of the real slider is, see components/drawn.css.
const THUMB: f32 = 0.1625;
/// How high the bar is, and how far a row of it from the next one.
const BAR: f32 = 36.0;

/// Whether it is drawn for a page, `kind = "ui"`.
pub fn is_ui(c: &Character) -> bool {
    c.file.head.fitted.is_some()
}

/// The state that a click switches: `on`, as a checkbox does it, or the one that the page switches, such as `open`.
pub fn turns(c: &Character) -> Option<usize> {
    let own = || {
        let answers = c.state("hover").is_some() || c.state("press").is_some();
        let own = |s: &bonekit_play::State| !KNOWN.contains(&&s.clip.name[..]);
        c.states.iter().position(own).filter(|_| answers)
    };
    c.state("on").or_else(own)
}

/// The value that a slider gives, and whether it is one that can be pulled. Without a hover or a press it is progress.
pub fn slides(c: &Character) -> Option<(usize, bool)> {
    let value = c.values.iter().position(|v| v.name != SCROLL)?;
    let pulled = c.state("hover").is_some() || c.state("press").is_some();
    Some((value, pulled))
}

/// Whether it looks over the edge of a button with words, which the page draws. The guide says that this box means it.
pub fn peeks(c: &Character) -> bool {
    let [_, _, w, h] = fitted(c);
    let button = ["hover", "press", "focus"]
        .iter()
        .any(|s| c.state(s).is_some());
    let button = button || answers(c, "click");
    is_ui(c) && button && turns(c).is_none() && slides(c).is_none() && 3.0 * w == 5.0 * h
}

/// Whether its file or a clip of this name answers what somebody does.
pub fn answers(c: &Character, event: &str) -> bool {
    c.file.head.on.iter().any(|[e, _]| e == event) || c.clip(event).is_some()
}

/// The box that a page fits, or all of it.
fn fitted(c: &Character) -> [f64; 4] {
    c.file.head.fitted.unwrap_or_else(|| {
        let [low, high] = c.bounds.map(|p| p.map(f64::from));
        [low[0], low[1], high[0] - low[0], high[1] - low[1]]
    })
}

pub struct Thing {
    pub c: Arc<Character>,
    /// Nothing of it is seen while it rests, because it waits behind a button of the page.
    behind: bool,
    /// The words on that button, once somebody has looked them up.
    pub words: Option<String>,
    atlas: Atlas,
    actor: Actor,
    /// At the last tick and at the one before it.
    looks: [Look; 2],
    /// Seconds since the last tick, and how many ticks have looked the same.
    rest: f64,
    rested: u8,
    over: bool,
    down: bool,
    focus: bool,
    /// Where a press began, for how long it lasts, and whether that was answered.
    from: Option<Pos2>,
    held: f64,
    long: bool,
    /// What a click has switched on.
    pub turned: bool,
    /// The states that the person holds on, by their places in the file.
    pub pinned: Vec<bool>,
    pointer: Option<Pos2>,
    /// Since the pointer moved.
    still: f64,
    canvas: Option<Canvas>,
    /// What was painted last: where it stood, the px of a point, how far it could reach, and where the picture lies.
    painted: Option<(Place, f32, Rect, Rect)>,
}

/// Whether the first button was pressed and let go on it since the last picture, wherever the pointer is now.
fn went(response: &Response) -> [bool; 2] {
    let ctx = &response.ctx;
    let button = |event: &Event| match event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            ..
        } => Some((*pos, *pressed)),
        _ => None,
    };
    let events: Vec<_> = ctx.input(|i| i.events.iter().filter_map(button).collect());
    let on_it = |at: Pos2| {
        ctx.layer_id_at(at) == Some(response.layer_id)
            && ctx.viewport(|v| {
                // What is painted last lies on top, such as a bar.
                let all = v.prev_pass.widgets.get_layer(response.layer_id);
                let top = all.filter(|w| w.interact_rect.contains(at) && w.sense.senses_click());
                top.last().is_some_and(|w| w.id == response.id)
            })
    };
    [true, false].map(|way| {
        events
            .iter()
            .any(|(at, pressed)| *pressed == way && on_it(*at))
    })
}

impl Thing {
    pub fn new(painter: &Painter, c: Character) -> Thing {
        let atlas = painter.atlas(&c);
        Thing::of(Arc::new(c), atlas)
    }

    pub fn of(c: Arc<Character>, atlas: Atlas) -> Thing {
        let mut actor = Actor::new(&c, Point::ZERO, 7);
        let look = actor.look();
        let mut thing = Thing {
            behind: false,
            words: None,
            atlas,
            actor,
            looks: [look.clone(), look],
            rest: 0.0,
            rested: 0,
            over: false,
            down: false,
            focus: false,
            from: None,
            held: 0.0,
            long: false,
            turned: false,
            pinned: vec![false; c.states.len()],
            pointer: None,
            still: f64::INFINITY,
            canvas: None,
            painted: None,
            c,
        };
        if let Some((value, _)) = slides(&thing.c) {
            thing.give(value, 0.4);
        }
        // As in a page: what holds from the beginning is there in the first picture.
        (0..RESTED).for_each(|_| thing.tick());
        thing.behind = thing.unseen() || peeks(&thing.c);
        thing
    }

    fn unseen(&self) -> bool {
        let look = &self.looks[1];
        let pieces = look.pieces(&self.c, self.actor.effects());
        let frame = self.c.draw(&look.pose, &pieces);
        frame.indices.as_chunks::<3>().0.iter().all(|t| {
            let [a, b, c] = [0, 1, 2].map(|i| Pos2::from(frame.vertices[t[i] as usize].at));
            ((b - a).x * (c - a).y - (b - a).y * (c - a).x).abs() < 1e-3
        })
    }

    /// The button of the page before it, as components/drawn.css draws it, with its words if they are known.
    pub fn button(&self) -> Option<[f64; 4]> {
        let [x, y, w, h] = fitted(&self.c);
        self.behind
            .then_some([x - 0.7 * w, y + h - 0.02 * h, 2.4 * w, 1.3 * h])
    }

    /// Its box, and the button.
    pub fn room(&self) -> [f64; 4] {
        let [x, y, w, h] = fitted(&self.c);
        match self.button() {
            Some([left, top, wide, high]) => [left, y, wide, top + high - y],
            None => [x, y, w, h],
        }
    }

    /// Where it stands when it is fitted into `r`, as a page does it.
    pub fn fit(&self, r: Rect) -> Place {
        let [x, y, w, h] = self.room().map(|n| n as f32);
        let scale = (r.width() / w).min(r.height() / h);
        Place {
            foot: r.center() - vec2(x + w / 2.0, y + h / 2.0) * scale,
            scale: Vec2::splat(scale),
            origin: [0.0; 2],
        }
    }

    /// Goes on as one that was there before it, after a change of the files.
    pub fn follow(&mut self, before: &Thing) {
        self.turned = before.turned;
        for (i, state) in self.c.states.iter().enumerate() {
            let old = before.c.state(&state.clip.name);
            self.pinned[i] = old.is_some_and(|old| before.pinned[old]);
        }
        for (i, value) in before.c.values.iter().enumerate() {
            self.actor.set_value(&value.name, before.value(i));
        }
        self.feel();
        (0..RESTED).for_each(|_| self.tick());
    }

    pub fn value(&self, i: usize) -> f64 {
        self.actor.value(i)
    }

    pub fn is_on(&self, state: usize) -> bool {
        self.actor.is_on(state)
    }

    pub fn give(&mut self, value: usize, number: f64) {
        if self.actor.value(value) != number {
            let c = Arc::clone(&self.c);
            self.actor.set_value(&c.values[value].name, number);
            self.rested = 0;
        }
    }

    /// Has had this number from the beginning.
    pub fn begin_at(&mut self, value: usize, number: f64) {
        self.give(value, number);
        // Long enough for every way to a number, and it ends for one that never rests.
        (0..120).for_each(|_| self.tick());
    }

    /// Whether it moves, or will with the next tick.
    pub fn awake(&self) -> bool {
        self.rested < RESTED
    }

    fn off(&self) -> bool {
        self.c.state("disabled").is_some_and(|i| self.pinned[i])
    }

    /// Plays what the file answers, or the clip of this name.
    fn answer(&mut self, what: &str) {
        if !self.off() && (self.actor.react(what) || self.actor.play(what)) {
            self.rested = 0;
        }
    }

    /// Plays the clip of this name.
    pub fn play(&mut self, clip: &str) {
        self.answer(clip);
    }

    /// Only what the file says about it.
    pub fn react(&mut self, event: &str) -> bool {
        let yes = !self.off() && self.actor.react(event);
        if yes {
            self.rested = 0;
        }
        yes
    }

    pub fn click(&mut self) {
        if !self.off() {
            self.turned ^= turns(&self.c).is_some();
            self.answer("click");
        }
    }

    /// Takes what the pointer and the keyboard do with the place where it stands.
    pub fn touch(&mut self, response: &Response) {
        let inside = response.contains_pointer();
        let on_it = response.is_pointer_button_down_on() && inside;
        let down = on_it && response.ctx.input(|i| i.pointer.primary_down());
        let over = response.hovered() || on_it;
        if over && !self.over {
            self.answer("hover");
        }
        let focus = response.has_focus();
        if focus && !self.focus {
            self.answer("focus");
        }
        let was = self.down;
        // A quick finger presses, lets go and is away again before the next picture.
        let [pressed, released] = went(response);
        let tapped = !was && !down && (response.clicked() || (pressed && released));
        if tapped && pressed {
            self.answer("press");
            self.answer("release");
        }
        if down && !was {
            (self.held, self.long) = (0.0, false);
            self.from = response.interact_pointer_pos();
            self.answer("press");
        }
        (self.over, self.down, self.focus) = (over, down, focus);
        if was && !down && !self.long {
            self.answer("release");
        }
        // A long press that was answered is no click any more. egui itself takes no slow press for a click, a page does.
        if (was && !down && (inside || released) && !self.long) || tapped {
            self.click();
        }
        if clicks::twice(response) && !self.long {
            self.react("double_click");
        }
        self.feel();
    }

    /// The same for one tick of a film, whose pointer is at a point of the drawing.
    pub fn led(&mut self, at: Option<Pos2>, down: bool) {
        let [x, y, w, h] = self.room().map(|n| n as f32);
        let room = Rect::from_min_size(pos2(x, y), vec2(w, h));
        let over = down || at.is_some_and(|at| room.contains(at));
        if over && !self.over {
            self.answer("hover");
        }
        let was = self.down;
        if down && !was {
            (self.held, self.long, self.from) = (0.0, false, at);
            self.answer("press");
        }
        (self.over, self.down) = (over, down);
        if was && !down && !self.long {
            self.answer("release");
            self.click();
        }
        self.feel();
        let units = Place {
            foot: Pos2::ZERO,
            scale: Vec2::splat(1.0),
            origin: [0.0; 2],
        };
        self.pass(TICK, at, units, false);
    }

    /// What there is to see after the last tick.
    pub fn seen(&self) -> (Look, Vec<Picture>) {
        (self.looks[1].clone(), self.actor.effects().to_vec())
    }

    /// Where the thumb of a slider is at this number, in units of the drawing.
    pub fn thumb(&self, number: f64) -> Pos2 {
        let [x, y, w, h] = self.room().map(|n| n as f32);
        let thumb = THUMB * w;
        pos2(
            x + thumb / 2.0 + (w - thumb) * number as f32,
            y + h / 2.0,
        )
    }

    /// Says to the drawing which states hold now.
    pub fn feel(&mut self) {
        let c = Arc::clone(&self.c);
        let turns = turns(&c);
        for (i, state) in c.states.iter().enumerate() {
            let name = &state.clip.name[..];
            let free = !self.off();
            let now = match name {
                "hover" => free && self.over,
                "press" => free && self.down,
                "focus" => free && self.focus,
                _ => turns == Some(i) && self.turned,
            };
            let on = now || self.pinned[i];
            if on != self.actor.is_on(i) {
                self.actor.set(name, on);
                self.rested = 0;
            }
        }
    }

    /// Lets time pass. It follows `pointer`, wherever that is in the window, if its file says so.
    pub fn pass(&mut self, dt: f64, pointer: Option<Pos2>, place: Place, calm: bool) {
        self.still = match pointer == self.pointer {
            true => self.still + dt,
            false => 0.0,
        };
        self.pointer = pointer;
        if self.actor.reduced_motion != calm {
            self.actor.reduced_motion = calm;
            self.rested = 0;
        }
        if self.down {
            self.held += dt;
            let far = |from: Pos2| pointer.is_some_and(|at| at.distance(from) > STILL);
            if self.from.is_some_and(far) {
                self.from = None;
            }
            if self.held >= LONG && !self.long && self.from.is_some() {
                self.long = self.react("hold");
                // One press asks once.
                self.from = None;
            }
        }
        let follow = self.c.file.head.follow.as_ref();
        let heeds = follow.is_some_and(|f| self.still < f.forget) && !calm && !self.off();
        let to = pointer.filter(|_| heeds).map(|at| {
            let at = (at - place.foot) / place.scale * self.actor.size as f32;
            Point::new(at.x.into(), at.y.into())
        });
        if follow.is_some() {
            self.actor.look_at(to);
            // Also in the moment in which it has seen enough.
            if follow.is_some_and(|f| self.still < f.forget + 2.0 * dt) {
                self.rested = 0;
            }
        }
        self.rest += dt;
        while self.rest >= TICK {
            self.rest -= TICK;
            if self.awake() {
                self.tick();
            }
        }
    }

    fn tick(&mut self) {
        self.actor.tick(TICK);
        while self.actor.signal().is_some() {}
        self.looks.swap(0, 1);
        self.looks[1] = self.actor.look();
        self.rested = match self.actor.rests() {
            true => self.rested + 1,
            false => 0,
        };
    }

    /// Paints it as far as `p` reaches, and the button that it is behind.
    pub fn paint(&mut self, painter: &Painter, p: &egui::Painter, place: Place) {
        let Some(button) = self.button() else {
            return self.draw(painter, p, place);
        };
        let r = place.frame(button);
        let above = p
            .clip_rect()
            .intersect(Rect::everything_above(r.top() + 1.0));
        self.draw(painter, &p.with_clip_rect(above), place);
        pill(p, r, self.words.as_deref());
    }

    /// A field at the lower left of `r` for the words on the button. Gives them when they were changed.
    pub fn field(&mut self, ui: &mut Ui, r: Rect) -> Option<String> {
        let words = self.words.as_mut()?;
        let name = "Words on the button";
        let p = ui.painter().with_clip_rect(r);
        let says = p.layout_no_wrap(name.into(), look::font(TEXT, SIZE), SOFT);
        let size = vec2(says.size().x + 180.0, 40.0);
        let card = Rect::from_min_size(r.left_bottom() + vec2(14.0, -14.0 - size.y), size);
        ui.interact(
            card,
            ui.scope_id().with("words card"),
            Sense::click_and_drag(),
        );
        look::float(&p, card);
        let at = pos2(card.left() + 12.0, card.center().y - says.size().y / 2.0);
        let left = at.x + says.size().x + 10.0;
        p.galley(at, says, SOFT);
        let place = Rect::from_x_y_ranges(left..=card.right() - 6.0, card.y_range().shrink(6.0));
        p.rect_filled(place, 6.0, look::FIELD);
        let inner = place.shrink2(vec2(8.0, 5.0));
        let mut inside = ui.new_child(UiBuilder::new().max_rect(inner).id_salt("words"));
        let edit = TextEdit::singleline(words)
            .frame(egui::Frame::NONE)
            .font(look::font(TEXT, SIZE))
            .desired_width(inner.width())
            .char_limit(60);
        let edit = inside.add(edit);
        edit.widget_info(|| WidgetInfo::labeled(egui::Role::TextInput, true, name));
        edit.changed().then(|| words.clone())
    }

    /// One that rests is not painted again.
    fn draw(&mut self, painter: &Painter, p: &egui::Painter, place: Place) {
        let zoom = p.pixels_per_point();
        let reach = p.clip_rect();
        let same = |old: &&(Place, f32, Rect, Rect)| (old.0, old.1, old.2) == (place, zoom, reach);
        if let (false, Some(old), Some(canvas)) = (
            self.awake(),
            self.painted.as_ref().filter(same),
            &self.canvas,
        ) {
            p.image(canvas.id, old.3, look::whole(), Color32::WHITE);
            return;
        }
        self.painted = None;
        let look = self.looks[0].towards(&self.looks[1], (self.rest / TICK).min(1.0));
        let pieces = look.pieces(&self.c, self.actor.effects());
        let frame = self.c.draw(&look.pose, &pieces);
        let own = [look.stretch.x, look.stretch.y].map(|n| (n / self.actor.size) as f32);
        let scale = [0, 1].map(|i| own[i] * place.scale[i] * zoom);
        let shift = [place.foot.x * zoom, place.foot.y * zoom];
        // Only what is drawn gets a canvas, on whole px of the screen, so that nothing is blurred.
        let mut all = Rect::NOTHING;
        for v in &frame.vertices {
            let [x, y] = [0, 1].map(|i| v.at[i] * scale[i] + shift[i]);
            all.extend_with(pos2(x, y));
        }
        let all = all.expand(2.0).intersect(reach * zoom);
        if !all.is_positive() {
            return;
        }
        let corner = all.min.floor();
        let size = all.max.ceil() - corner;
        let size = [size.x as u32, size.y as u32];
        let has = self.canvas.as_ref().map_or([0; 2], Canvas::size);
        if has[0] < size[0] || has[1] < size[1] {
            // In steps, or something that swings would need another one in every frame.
            let size = [0, 1].map(|i| size[i].max(has[i]).next_multiple_of(64));
            self.canvas = Some(painter.canvas(size));
        }
        let Some(canvas) = &mut self.canvas else {
            return;
        };
        let view = View {
            scale,
            shift: [shift[0] - corner.x, shift[1] - corner.y],
        };
        let clear = Some(wgpu::Color::TRANSPARENT);
        painter.draw(&frame, &self.atlas, canvas, view, clear);
        let [wide, high] = canvas.size().map(|n| n as f32 / zoom);
        let r = Rect::from_min_size(corner / zoom, vec2(wide, high));
        p.image(canvas.id, r, look::whole(), Color32::WHITE);
        self.painted = Some((place, zoom, reach, r));
    }

    /// It on the stage: the mouse does with it what a visitor does, and pulls its value if it is a slider.
    pub fn stand(&mut self, ui: &Ui, painter: &Painter, r: Rect, place: Place, calm: bool) {
        let own = place.frame(self.room());
        let sense = Sense::click_and_drag();
        let response = ui.interact(own, ui.scope_id().with("thing"), sense);
        let name = "The drawing, to try it";
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, name));
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        self.touch(&response);
        if let Some((value, true)) = slides(&self.c).filter(|_| !self.off()) {
            let thumb = THUMB * own.width();
            if let Some(at) = response.interact_pointer_pos()
                && response.is_pointer_button_down_on()
            {
                let part = (at.x - own.left() - thumb / 2.0) / (own.width() - thumb);
                self.give(value, f64::from(part.clamp(0.0, 1.0)));
            }
            self.keys(ui, &response, value);
        }
        // The wheel is the scrolling of the page for a drawing that goes along with it.
        let rolls = self.c.values.iter().position(|v| v.name == SCROLL);
        if let Some(value) = rolls.filter(|_| response.hovered()) {
            let wheel = ui.input(|i| i.smooth_scroll_delta().y);
            let to = self.value(value) - f64::from(wheel) / 400.0;
            self.give(value, to.clamp(0.0, 1.0));
        }
        let dt = f64::from(ui.input(|i| i.stable_dt).min(0.1));
        self.pass(dt, ui.input(|i| i.pointer.hover_pos()), place, calm);
        self.paint(painter, &ui.painter().with_clip_rect(r), place);
        look::focus(ui.painter(), &response, own.expand(4.0), 8.0);
        if self.awake() || self.down {
            ui.ctx().request_repaint();
        }
    }

    /// The arrow keys, for the one that has the keyboard.
    fn keys(&mut self, ui: &Ui, response: &Response, value: usize) {
        if !response.has_focus() {
            return;
        }
        let keep = egui::EventFilter {
            horizontal_arrows: true,
            ..Default::default()
        };
        ui.memory_mut(|m| m.set_focus_lock_filter(response.id, keep));
        let by = ui.input(|i| {
            let times = |key| i.num_presses(key) as f64;
            times(Key::ArrowRight) - times(Key::ArrowLeft)
        });
        if by != 0.0 {
            self.give(value, (self.value(value) + 0.05 * by).clamp(0.0, 1.0));
        }
    }

    /// The bar over the stage: what this drawing has, by name, and nothing else. `dark` is the ground behind it. Gives
    /// its place.
    pub fn bar(&mut self, ui: &Ui, r: Rect, dark: &mut bool) -> Rect {
        const EVENTS: [(&str, &str); 4] = [
            ("click", "Click"),
            ("double_click", "Double click"),
            ("hold", "Long press"),
            ("seen", "Comes into view"),
        ];
        const GROUNDS: [&str; 2] = ["Light", "Dark"];
        enum Item {
            State(usize),
            Event(&'static str, &'static str),
            Value(usize),
            Ground,
        }
        let c = Arc::clone(&self.c);
        let p = ui.painter().with_clip_rect(r);
        let wide = |text: &str| {
            let text = p.layout_no_wrap(text.into(), look::font(MEDIUM, SIZE), BRIGHT);
            text.size().x
        };
        let state = |i: usize| said(&c.states[i].clip.name);
        // A click on what it switches is the name of that state, so there is no other button for it.
        let events = EVENTS.iter().filter(|(e, _)| answers(&c, e));
        let groups = [
            (0..c.states.len()).map(Item::State).collect::<Vec<_>>(),
            events.map(|(e, name)| Item::Event(e, name)).collect(),
            (0..c.values.len()).map(Item::Value).collect(),
            vec![Item::Ground],
        ];
        let long = |item: &Item| match item {
            Item::State(i) => wide(&state(*i)) + 20.0,
            Item::Event(_, name) => wide(name) + 20.0,
            Item::Value(i) => wide(&said(&c.values[*i].name)) + 172.0,
            Item::Ground => look::choices_width(&p, &GROUNDS, false),
        };
        // Into rows, as many as it takes. A line stands between two groups of the same row.
        let most = r.width() - 28.0;
        // Each with its width, and whether a line stands before it. Then how wide the row is.
        type Row = (Vec<(Item, f32, bool)>, f32);
        let mut rows: Vec<Row> = vec![(vec![], 8.0)];
        for group in groups.into_iter().filter(|g| !g.is_empty()) {
            for (n, item) in group.into_iter().enumerate() {
                let size = long(&item);
                let row = rows.last_mut().expect("it begins with one");
                let first = n == 0 && !row.0.is_empty();
                let gap = if first { 15.0 } else { 2.0 };
                if row.1 + gap + size > most && !row.0.is_empty() {
                    rows.push((vec![(item, size, false)], 8.0 + size));
                } else {
                    row.0.push((item, size, first));
                    row.1 += gap + size;
                }
            }
        }
        let widest = rows.iter().map(|r| r.1).fold(0.0, f32::max);
        let size = vec2(widest, 4.0 + (BAR - 4.0) * rows.len() as f32);
        let corner = pos2((r.center().x - size.x / 2.0).round(), r.top() + 14.0);
        let card = Rect::from_min_size(corner, size);
        ui.interact(card, ui.scope_id().with("try bar"), Sense::click_and_drag());
        look::float(&p, card);
        for (n, (row, _)) in rows.into_iter().enumerate() {
            let y = card.top() + 4.0 + (BAR - 4.0) * n as f32;
            let mut x = card.left() + 4.0;
            for (item, size, first) in row {
                if first {
                    look::hair_down(&p, x + 7.0, (y + 6.0)..=(y + 22.0), EDGE);
                    x += 13.0;
                }
                let place = Rect::from_min_size(pos2(x, y), vec2(size, 28.0));
                x += size + 2.0;
                match item {
                    Item::State(i) => {
                        let on = self.is_on(i);
                        let turns = turns(&c) == Some(i);
                        let about = match turns {
                            true => "A click on the drawing switches it too",
                            false => "Holds it on until you press this again",
                        };
                        let response = chip(ui, place, &state(i), Some(on));
                        if response.on_hover_text(about).clicked() {
                            match turns {
                                true => self.turned = !self.turned,
                                false => self.pinned[i] = !self.pinned[i],
                            }
                        }
                    }
                    Item::Event(event, name) => {
                        if chip(ui, place, name, None).clicked() {
                            match event {
                                "click" => self.click(),
                                _ => drop(self.react(event)),
                            }
                        }
                    }
                    Item::Value(i) => self.dial(ui, place, i),
                    Item::Ground => {
                        let on = usize::from(*dark);
                        if let Some(one) = look::choices(ui, place, &GROUNDS, &[], &[], on) {
                            *dark = one == 1;
                        }
                    }
                }
            }
        }
        self.feel();
        card
    }

    /// A value with its number, to pull.
    fn dial(&mut self, ui: &Ui, r: Rect, i: usize) {
        let name = said(&self.c.values[i].name);
        let p = ui.painter();
        let at = r.left_center() + vec2(8.0, 0.0);
        let end = look::text(p, at, Align2::LEFT_CENTER, &name, MEDIUM, SIZE, SOFT);
        let line = Rect::from_x_y_ranges(
            (end.right() + 14.0)..=(r.right() - 58.0),
            (r.center().y - 1.5)..=(r.center().y + 1.5),
        );
        let hand = line.expand2(vec2(8.0, 12.0));
        let id = ui.scope_id().with(("value", i));
        let response = ui.interact(hand, id, Sense::click_and_drag());
        if let Some(at) = response.interact_pointer_pos()
            && response.is_pointer_button_down_on()
        {
            let part = (at.x - line.left()) / line.width();
            self.give(i, f64::from(part.clamp(0.0, 1.0)));
        }
        self.keys(ui, &response, i);
        let value = self.value(i);
        response.widget_info(|| WidgetInfo::slider(true, value, &name));
        let x = line.left() + line.width() * value as f32;
        p.rect_filled(line, 1.5, FAINT);
        p.rect_filled(line.with_max_x(x), 1.5, BRIGHT);
        p.circle_filled(pos2(x, line.center().y), 5.5, BRIGHT);
        look::focus(p, &response, hand, 6.0);
        let at = r.right_center() - vec2(6.0, 0.0);
        let says = format!("{:.0}%", 100.0 * value);
        look::text(p, at, Align2::RIGHT_CENTER, &says, TEXT, SIZE, MUTED);
    }
}

/// The button of a page, with its words if they are known.
pub fn pill(p: &egui::Painter, r: Rect, words: Option<&str>) {
    p.rect_filled(r, r.height() / 2.0, look::BUTTON_OF_A_PAGE);
    if let Some(words) = words {
        // As large as in the page, and smaller where they are long. No letter gets larger than the atlas likes.
        let of = |size| p.layout_no_wrap(words.into(), look::font(BOLD, size), Color32::WHITE);
        let size = (0.35 * r.height()).min(120.0);
        let room = r.width() - r.height();
        let wide = of(size).size().x.max(1.0);
        let text = of(size * (room / wide).min(1.0));
        let at = r.center() - text.size() / 2.0;
        p.with_clip_rect(p.clip_rect().intersect(r))
            .galley(at, text, Color32::WHITE);
    }
}

fn chip(ui: &Ui, r: Rect, name: &str, on: Option<bool>) -> Response {
    let response = look::press_in(ui, r, "try", name, on);
    let p = ui.painter();
    if on == Some(true) || response.hovered() {
        p.rect_filled(r, 6.0, CHOSEN);
    }
    let light = on == Some(true) || response.hovered() || on.is_none();
    let color = if light { BRIGHT } else { SOFT };
    let middle = r.center();
    look::text(p, middle, Align2::CENTER_CENTER, name, MEDIUM, SIZE, color);
    look::focus(p, &response, r, 6.0);
    response
}

/// A name of the file as a person reads it: `is_open` is "Is open".
pub fn said(name: &str) -> String {
    let mut words = name.replace(['_', '-'], " ");
    if let Some(first) = words.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    words
}
