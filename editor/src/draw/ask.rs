//! What an agent is asked for at the canvas itself: the words at the selection, the blue line around what the agent has, and
//! its answer in the same place, with before and after. The chat shows the same state, which stands in `chat::asked`.

use std::sync::Arc;

use bonekit_core::{Lines, Scene, around};
use bonekit_play::Layer;
use eframe::egui::text::LayoutJob;
use eframe::egui::{
    self, Align2, Color32, FontSelection, Key, KeyboardShortcut, Modifiers, Pos2, Rect, Role,
    Sense, Shape, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use kurbo::{Affine, Point};

use super::{Draw, Picture, RIM, Tool, Way, found, framed, hold_of};
use crate::chat::asked::{Asked, Asks, Came, few};
use crate::chat::{Chat, Message, State};
use crate::chat_panel::{service, spinner};
use crate::document::Document;
use crate::icons::{icon, icon_with};
use crate::look::{
    self, ACCENT_LIGHT, BRIGHT, MEDIUM, MUTED, NEWS, SIZE, SMALL, SOFT, TEXT, Weight,
};
use crate::paint::{Canvas, Painter};
use crate::pointer;
use crate::show::Show;

const WIDE: f32 = 308.0;
const HIGH: f32 = 46.0;
const PAD: f32 = 14.0;
/// One of the two small pictures, and how much of it is left for its name.
const SMALL_ONE: Vec2 = vec2(128.0, 104.0);
const NAME: f32 = 20.0;
/// Between the selection and the box, and above it where the handle that turns it stands.
const GAP: f32 = 14.0;
/// How far outside of a part its blue line runs, in points of the window.
const AWAY: f32 = 3.5;
/// How long it is said that something cannot be touched, in seconds.
const REFUSES: f64 = 4.0;
/// On the button, and the words that it begins with.
const MAKE_IT_MOVE: &str = "Make it move";
/// The most lines of words that the box shows at once.
const ROWS: f32 = 4.0;

struct Prompt {
    words: String,
    /// The card whose answer goes when this is sent.
    again: Option<usize>,
    /// It brings the drawing alive.
    whole: bool,
    /// It gets the keyboard in the next picture.
    begins: bool,
}

/// What makes a line or a picture another one.
type Key3 = (u64, Vec<usize>, u32);

/// Which answer, which drawing and how fine the small pictures were made for.
type Kept = (usize, u64, u32);

#[derive(Default)]
pub struct Ask {
    prompt: Option<Prompt>,
    /// When the hand was at something that the agent has.
    refused: Option<f64>,
    /// What the last answer has changed, and for which card and which drawing that was found.
    marks: Vec<usize>,
    marks_of: Option<(usize, u64)>,
    line: Option<(Key3, Vec<Vec<Point>>)>,
    small: Option<(Kept, [Option<Canvas>; 2])>,
    /// "Before" is held down.
    holds: bool,
    /// Where a box of this size is, counted from the part.
    side: Option<(Vec2, Vec2)>,
    /// The message whose words were read here.
    read: Option<usize>,
    /// The last message was written here, so its answer is shown here, also if it is only words.
    here: bool,
    /// How much room a box at the lower edge takes.
    pub low: f32,
    /// Where the box lies in this picture.
    lies: Option<Rect>,
    /// The pointer of the agent is on the canvas and says what it does.
    pub pointed: bool,
}

impl Ask {
    pub fn open(&mut self, lent: bool, now: f64) {
        if lent {
            return self.refuse(now);
        }
        match &mut self.prompt {
            Some(prompt) => prompt.begins = true,
            None => self.begin(String::new(), None),
        }
    }

    fn begin(&mut self, words: String, again: Option<usize>) {
        self.side = None;
        self.prompt = Some(Prompt {
            words,
            again,
            whole: false,
            begins: true,
        });
    }

    /// Whether somebody writes at the canvas.
    pub fn prompts(&self) -> bool {
        self.prompt.is_some()
    }

    pub fn refuse(&mut self, now: f64) {
        self.refused = Some(now);
    }

    pub fn lies(&self) -> Option<Rect> {
        self.lies
    }

    /// For the list of the layers: which ones are blue, and whether the agent is still at them.
    pub fn marked(&self, lent: &[usize]) -> (Vec<usize>, bool) {
        match lent.is_empty() {
            true => (self.marks.clone(), false),
            false => (lent.to_vec(), true),
        }
    }
}

fn words(ui: &Ui, text: &str, color: Color32, wide: f32, rows: usize) -> Arc<egui::Galley> {
    let mut job = LayoutJob::simple(text.into(), look::font(TEXT, SIZE), color, wide);
    job.wrap.max_rows = rows;
    ui.painter().layout_job(job)
}

/// The parts that stay in the drawing with all in them, or what an answer has made.
fn meant(asked: &Asked, scene: &Scene, changed: &[usize]) -> Vec<usize> {
    let own = |i: &usize| {
        let id = scene.elements[*i].id.as_ref();
        id.is_some_and(|id| asked.asks.parts.contains(id))
    };
    let mut all: Vec<usize> = (1..scene.elements.len()).filter(own).collect();
    let more = changed
        .iter()
        .filter(|c| !all.iter().any(|a| scene.within(**c, *a)));
    let more: Vec<usize> = more.copied().collect();
    all.extend(more);
    all
}

impl Draw {
    /// Finds again what the last answer has changed, after each change of the drawing.
    pub fn follow_answer(&mut self, document: &Document, chat: &Chat) {
        let card = chat.answered_last().filter(|(_, c, a)| {
            let open = matches!(c.state, State::Open | State::Asks);
            // All of a drawing that has begun to move is new, which a line around everything does not say better.
            open && a.made.is_none()
                && matches!(a.came, Came::Fine)
                && !document.looks_back()
                && !document.is_lent()
        });
        let of = card.map(|(i, ..)| (i, document.revision));
        if self.ask.marks_of == of {
            return;
        }
        self.ask.marks_of = of;
        self.ask.marks.clear();
        let (Some((_, c, asked)), Some(new)) = (card, &self.read) else {
            return;
        };
        let Some([_, after]) = &asked.scenes else {
            return;
        };
        let find = |i: usize| found(i, (after, &c.after[1]), (new, &document.drawing));
        let all = meant(asked, after, &asked.changed[1]);
        self.ask.marks = all.into_iter().filter_map(find).collect();
    }

    /// The blue line around what the agent has or has just changed, at every place where it is seen.
    pub(super) fn blue_line(&mut self, ui: &Ui, p: &egui::Painter, way: Way, show: &Show) {
        let (which, busy) = self.ask.marked(&self.lent);
        let (Some(own), Some(stands)) = (self.scene.clone(), self.stands()) else {
            return;
        };
        let moves = |i: &usize| self.chosen.iter().any(|c| own.within(*i, *c));
        // It would stay behind what the hand moves.
        let moves = self.drag.is_some() && which.iter().any(moves);
        // While a change is on its way, the part has its line around what is still seen of it. Everything else gets its
        // line when it is there.
        let before = self.stood_before(show);
        if before.is_some() && !busy {
            return;
        }
        let names: Vec<Option<String>> = which
            .iter()
            .filter_map(|i| own.elements.get(*i))
            .map(|e| e.id.clone())
            .collect();
        let which: Vec<usize> = match &before {
            Some(before) => {
                let all = before.scene.elements.iter().enumerate();
                let all = all.filter(|(_, e)| e.id.is_some() && names.contains(&e.id));
                all.map(|(i, _)| i).collect()
            }
            None => which.iter().filter_map(|i| self.ahead_of(*i)).collect(),
        };
        let is_before = before.is_some();
        let stands = before.unwrap_or(stands);
        let scene = &*stands.scene;
        let which: Vec<usize> = which
            .into_iter()
            .filter(|i| *i < scene.elements.len())
            .collect();
        if which.is_empty() || moves {
            return;
        }
        let key = (
            Arc::as_ptr(&stands.scene) as u64,
            which,
            way.scale.to_bits(),
        );
        if self.ask.line.as_ref().is_none_or(|l| l.0 != key) {
            let seen = self.stand_seen(scene, |i| match is_before {
                true => found(i, (&own, &self.text), (scene, &stands.text)),
                false => self.ahead_of(i),
            });
            let steps = stands.picture.steps.iter().filter(|s| {
                let within = key.1.iter().any(|w| scene.within(s.element, *w));
                within && !matches!(s.layer, Layer::Mask(_)) && seen[s.element]
            });
            let shapes = steps.filter_map(|s| {
                let e = &scene.elements[s.element];
                let mesh = if s.line { e.line.as_ref()? } else { &e.mesh };
                Some((mesh, s.again.unwrap_or(Affine::IDENTITY)))
            });
            let shapes: Vec<_> = shapes.collect();
            let rings = around(&shapes, f64::from(AWAY / way.scale));
            let rings = rings.into_iter();
            let rings = rings.map(|r| r.into_iter().map(|[x, y]| Point::new(x, y)).collect());
            self.ask.line = Some((key, rings.collect()));
        }
        let Some((_, rings)) = &self.ask.line else {
            return;
        };
        let clear = match busy {
            // It breathes while the agent is at it.
            true => {
                let time = ui.input(|i| i.time);
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(60));
                0.72 + 0.28 * libm::sin(time * 3.6) as f32
            }
            false => 1.0,
        };
        let ground = if self.light() {
            look::SHEET
        } else {
            look::WELL
        };
        for ring in rings {
            let line: Vec<Pos2> = ring.iter().map(|at| way.at(*at)).collect();
            p.add(Shape::closed_line(line.clone(), Stroke::new(4.5, ground)));
            let blue = Stroke::new(1.75, NEWS.gamma_multiply(clear));
            p.add(Shape::closed_line(line, blue));
        }
    }

    /// Where these are in the window, with their second places.
    fn area(&self, which: &[usize], way: Way) -> Option<Rect> {
        let scene = self.scene.as_ref()?;
        let boxes = which.iter().filter(|i| **i < scene.elements.len());
        let boxes = boxes
            .filter_map(|i| hold_of(scene, *i))
            .map(|h| h.upright());
        let all = boxes.reduce(|a, b| a.union(b))?;
        let [min, max] = [(all.x0, all.y0), (all.x1, all.y1)].map(|p| way.at(p.into()));
        Some(Rect::from_min_max(min, max))
    }

    /// The place of a box of this size beside what it is about, or at the lower edge.
    fn beside(&mut self, sky: Rect, size: Vec2, of: Option<Rect>) -> Rect {
        let free = Rect::from_min_max(
            sky.min + vec2(RIM + 38.0 + 12.0, RIM + 34.0 + 12.0),
            sky.max - vec2(RIM, RIM + 34.0 + 12.0),
        );
        let last = (free.max - size).max(free.min);
        let Some(of) = of.filter(|r| r.intersects(sky)) else {
            self.ask.low = size.y + 12.0;
            let middle = free.center().x - size.x / 2.0;
            return Rect::from_min_size(pos2(middle, last.y), size);
        };
        let around = Rect::from_min_max(of.min - vec2(GAP, GAP + 24.0), of.max + vec2(GAP, GAP));
        let at = |p: Pos2| Rect::from_min_size(p.clamp(free.min, last), size);
        // It stays at its side while the hand goes on drawing.
        if let Some((_, by)) = self.ask.side.filter(|s| s.0 == size) {
            return at(of.min + by);
        }
        let [left, right] = [of.left(), of.right() - size.x];
        let [top, bottom] = [of.top(), of.bottom() - size.y];
        let middle = of.center() - size / 2.0;
        let mut places = vec![];
        for y in [around.top() - size.y, around.bottom()] {
            places.extend([middle.x, right, left].map(|x| at(pos2(x, y))));
        }
        for x in [around.right(), around.left() - size.x] {
            places.extend([middle.y, top, bottom].map(|y| at(pos2(x, y))));
        }
        // Where the canvas is full on all sides of it, a free place a little further away.
        let steps = |n: usize| n as f32 / 11.0;
        for n in 0..144 {
            places.push(at(
                free.min + (last - free.min) * vec2(steps(n % 12), steps(n / 12))
            ));
        }
        let over = |a: Rect, b: Rect| {
            let both = a.intersect(b);
            if both.is_positive() { both.area() } else { 0.0 }
        };
        let way = self.way(sky);
        let shapes = self.scene.iter().flat_map(|s| {
            let all = s.kids(self.inside).filter(|i| self.is_seen(s, *i));
            all.filter_map(|i| self.area(&[i], way))
        });
        let shapes: Vec<Rect> = shapes.collect();
        let hand = self.area(&self.chosen, way);
        // Least of the part itself, then of what is in hand, and then of the rest of the drawing. A point further away is
        // as bad as a hundred square points of the drawing.
        let bad = |r: &Rect| {
            let rest: f32 = shapes.iter().map(|s| over(*r, *s)).sum();
            let away = (around.min - r.max).max(r.min - around.max).max(Vec2::ZERO);
            let hand = hand.map_or(0.0, |h| over(*r, h));
            100.0 * over(*r, of) + 5.0 * hand + rest + 100.0 * away.length()
        };
        let best = places.into_iter().min_by(|a, b| bad(a).total_cmp(&bad(b)));
        let best = best.expect("there are always some places");
        self.ask.side = Some((size, best.min - of.min));
        best
    }

    /// Everything about asking, over the canvas. `view` is what the agent hears about the window. Says whether the
    /// person wants to see the chat.
    #[allow(clippy::too_many_arguments)]
    pub fn asking(
        &mut self,
        ui: &mut Ui,
        sky: Rect,
        document: &mut Document,
        painter: &Painter,
        chat: &mut Chat,
        view: Option<String>,
        may: bool,
    ) -> bool {
        self.ask.low = 0.0;
        self.ask.lies = None;
        let place = egui::UiBuilder::new().max_rect(sky).id_salt("ask");
        let mut inside = ui.new_child(place);
        inside.set_clip_rect(sky);
        let ui = &mut inside;
        if self.ask.holds && !ui.input(|i| i.pointer.any_down()) {
            self.ask.holds = false;
            document.look_back(None);
        }
        if document.is_lent() || chat.busy() {
            if document.is_lent() {
                self.ask.prompt = None;
            }
            return self.at_work(ui, sky, document, chat);
        }
        self.ask.refused = None;
        // What a drawing has become stands on the card in the chat, with the thing that moves.
        let card = chat.answered_last().filter(|(_, _, a)| a.made.is_none());
        let card = card.map(|(i, c, _)| (i, c.state));
        let asks = matches!(card, Some((_, State::Asks)));
        if self.ask.prompt.is_some() && !asks && !document.looks_back() {
            return self.prompt(ui, sky, document, painter, chat, view, may);
        }
        if let Some((i, State::Open | State::Asks)) = card {
            return self.answer(ui, sky, document, painter, chat, i);
        }
        if card.is_none()
            && let Some((at, says, bad)) = chat.only_said()
            && self.ask.read != Some(at)
            && (bad || self.ask.here)
        {
            let says = says.to_string();
            return self.only_said(ui, sky, chat, at, &says, bad);
        }
        if !document.looks_back() {
            self.offer(ui, sky, may);
            if document.is_drawing() && may {
                self.offer_life(ui, sky);
            }
        }
        false
    }

    /// A small button at the selection.
    fn offer(&mut self, ui: &Ui, sky: Rect, may: bool) {
        let still = self.drag.is_none() && !self.letters.types();
        let shown = may && self.tool == Tool::Select && still && self.broken.is_none();
        let Some(of) = self.area(&self.chosen, self.way(sky)).filter(|_| shown) else {
            return;
        };
        let size = Vec2::splat(30.0);
        let right = of.right() + GAP;
        let x = match right + size.x < sky.right() - RIM {
            true => right,
            false => of.left() - GAP - size.x,
        };
        let low = sky.top() + RIM + 46.0;
        let y = of.top().clamp(low, (sky.bottom() - RIM - 80.0).max(low));
        let r = Rect::from_min_size(pos2(x, y), size);
        if !sky.contains_rect(r) {
            return;
        }
        look::float(ui.painter(), r);
        let key = look::keys("Ctrl+K");
        if look::floating(ui, r.shrink(1.0), "sparkles", "Ask the AI", &key, None).clicked() {
            self.ask.begin(String::new(), None);
        }
    }

    /// A drawing that does not move yet says how it can.
    fn offer_life(&mut self, ui: &Ui, sky: Rect) {
        let drawn = self
            .scene
            .as_ref()
            .is_some_and(|s| s.elements.iter().any(|e| !e.path.is_empty()));
        if !drawn || self.drag.is_some() || self.nib.is_some() || self.broken.is_some() {
            return;
        }
        let size = vec2(
            look::button_width(ui.painter(), MAKE_IT_MOVE, true),
            look::BUTTON,
        );
        let r = self.beside(sky, size + Vec2::splat(6.0), None);
        look::float(ui.painter(), r);
        let place = Rect::from_center_size(r.center(), size);
        let button = look::button(ui, place, Some("sparkles"), MAKE_IT_MOVE, Weight::Quiet);
        let about = "Your agent gives it joints and moves. The drawing stays as it is, and you can take it back.";
        if button.on_hover_text(about).clicked() {
            self.ask.begin(MAKE_IT_MOVE.into(), None);
            self.chosen.clear();
            if let Some(prompt) = &mut self.ask.prompt {
                prompt.whole = true;
            }
        }
    }

    /// The agent has something, or answers in the chat.
    fn at_work(&mut self, ui: &mut Ui, sky: Rect, document: &Document, chat: &mut Chat) -> bool {
        let now = ui.input(|i| i.time);
        self.ask.refused.take_if(|at| now - *at > REFUSES);
        let refused = self.ask.refused.is_some();
        let Some((name, _)) = chat.at_work().map(|(n, s)| (n.to_string(), s)) else {
            return false;
        };
        // What is only talked about in the chat is not shown here, unless somebody wants to ask for something.
        if !document.is_lent() && self.ask.prompt.is_none() && !refused {
            return false;
        }
        let asking = chat
            .asking()
            .map(|(a, w, _)| (few(&a.names), w.to_string()));
        let (part, wish) = asking.unwrap_or_default();
        let waits = chat.asks();
        let says = match () {
            () if chat.stopping() => format!("{name} is asked to stop"),
            () if waits => format!("{name} asks you something"),
            () if refused && !part.is_empty() => format!("{name} is working on {part}"),
            () if refused || !document.is_lent() => format!("{name} is working on this"),
            () => wish,
        };
        let way = self.way(sky);
        // All of the drawing is no place to stand beside. There the box says what the agent does as well.
        let whole = document.is_all_lent();
        let of = self.area(&self.lent, way).filter(|_| !whole);
        let more = if whole { 18.0 } else { 0.0 };
        let r = self.beside(sky, vec2(WIDE, HIGH + more), of);
        let mut chats = false;
        self.ground(ui, r);
        if refused {
            let edge = Stroke::new(1.0, NEWS);
            ui.painter().rect_stroke(r, 10.0, edge, StrokeKind::Outside);
        }
        spinner(ui, r.left_center() + vec2(20.0, 0.0));
        if whole {
            let seconds = chat.asking().map_or(0, |a| a.2);
            let does = chat
                .doing()
                .map_or(name.clone(), |(n, does)| format!("{n} {does}"));
            let now = format!("{does}, {seconds} s");
            let line = words(ui, &now, SOFT, WIDE - 50.0, 1);
            self.line(ui, pos2(r.left() + 36.0, r.bottom() - 29.0), line, &now);
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(500));
        }
        let button = if waits { "See it" } else { "Stop" };
        let wide = look::button_width(ui.painter(), button, false);
        let place = Rect::from_min_size(
            pos2(r.right() - 9.0 - wide, r.top() + 9.0),
            vec2(wide, look::BUTTON),
        );
        let text = words(ui, &says, BRIGHT, place.left() - r.left() - 36.0 - 8.0, 1);
        self.line(
            ui,
            pos2(r.left() + 36.0, r.center().y - (text.size().y + more) / 2.0),
            text,
            &says,
        );
        if look::button(ui, place, None, button, Weight::Ghost).clicked() {
            match waits {
                true => chats = true,
                false => chat.stop(),
            }
        }
        if let (Some(of), Some((name, does)), false) = (of, chat.doing(), self.ask.pointed) {
            let p = ui.painter();
            let wide = pointer::wide(p, Some(&name), &does);
            let size = vec2(wide, pointer::HIGH);
            let low = Rect::from_min_size(of.right_bottom() + vec2(2.0, 6.0), size);
            let high = Rect::from_min_size(of.left_top() - vec2(2.0, 6.0) - size, size);
            let free = |t: &Rect| sky.contains_rect(*t) && !t.intersects(r);
            if let Some(at) = [low, high].into_iter().find(free) {
                pointer::name_tag(p, at, &name, &does);
            }
        }
        chats
    }

    /// The box, which takes what is pressed on it.
    fn ground(&mut self, ui: &Ui, r: Rect) {
        self.ask.lies = Some(r);
        ui.interact(r, ui.scope_id().with("box"), Sense::click_and_drag());
        look::float(ui.painter(), r);
    }

    fn line(&self, ui: &Ui, at: Pos2, text: Arc<egui::Galley>, says: &str) {
        let place = Rect::from_min_size(at, text.size());
        let response = ui.interact(place, ui.scope_id().with(("says", says)), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, says));
        if text.elided {
            response.on_hover_text(says);
        }
        ui.painter().galley(at, text, BRIGHT);
    }

    /// The words that somebody writes at the selection.
    #[allow(clippy::too_many_arguments)]
    fn prompt(
        &mut self,
        ui: &mut Ui,
        sky: Rect,
        document: &mut Document,
        painter: &Painter,
        chat: &mut Chat,
        view: Option<String>,
        may: bool,
    ) -> bool {
        let of = self.area(&self.chosen, self.way(sky));
        chat.look();
        if chat.agent().is_none() {
            return self.nobody(ui, sky, of, chat);
        }
        let Some(mut prompt) = self.ask.prompt.take() else {
            return false;
        };
        let stand = chat.stand(Some(document), ui.ctx());
        let inner = WIDE - 36.0 - 46.0;
        let text = words(ui, &format!("{} ", prompt.words), BRIGHT, inner, usize::MAX);
        let row = text.size().y / text.rows.len().max(1) as f32;
        let high = text.size().y.min(ROWS * row).max(row);
        let cost = if stand.is_some() { 20.0 } else { 0.0 };
        let r = self.beside(sky, vec2(WIDE, (high + 29.0).max(HIGH) + cost), of);
        self.ground(ui, r);
        icon(
            ui.painter(),
            r.min + vec2(20.0, 23.0),
            "sparkles",
            15.0,
            ACCENT_LIGHT,
        );
        let place = Rect::from_min_size(r.min + vec2(36.0, 23.0 - row / 2.0), vec2(inner, high));
        let mut field = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(place)
                .scope_id(ui.scope_id().with("words")),
        );
        field.shrink_clip_rect(place.expand(1.0));
        let area = egui::ScrollArea::vertical()
            .auto_shrink(false)
            .max_height(high);
        let edit = area.show(&mut field, |ui| {
            let edit = egui::TextEdit::multiline(&mut prompt.words)
                .font(FontSelection::FontId(look::font(TEXT, SIZE)))
                .text_color(BRIGHT)
                .frame(egui::Frame::NONE)
                .desired_width(inner)
                .desired_rows(1)
                .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter));
            ui.add(edit)
        });
        let edit = edit.inner;
        let name = "What should change here";
        edit.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, name));
        if std::mem::take(&mut prompt.begins) {
            edit.request_focus();
        }
        if prompt.words.is_empty() {
            let hint = match self.chosen.is_empty() {
                true if prompt.whole => "Say how it should move, such as: make it walk".to_string(),
                true => "Say what to draw or to change".to_string(),
                false => {
                    let names: Vec<String> = self.chosen_names().collect();
                    format!("What should change at {}?", few(&names))
                }
            };
            let hint = words(ui, &hint, MUTED, inner, 1);
            ui.painter().galley(place.min, hint, MUTED);
        }
        let empty = prompt.words.trim().is_empty();
        if let Some(stand) = &stand {
            let at = pos2(r.left() + 36.0, r.bottom() - 16.0);
            service::line(ui, at, WIDE - 50.0, stand, false);
        }
        let send = Rect::from_min_size(pos2(r.right() - 37.0, r.top() + 9.0), Vec2::splat(28.0));
        let response = look::press(ui, send, "Ask for it", None);
        let (fill, color) = match (empty, response.hovered()) {
            (true, _) => (look::CHOSEN, MUTED),
            (_, true) => (look::ACCENT_HOVER, look::ON_ACCENT),
            _ => (look::ACCENT, look::ON_ACCENT),
        };
        let p = ui.painter();
        look::solid(p, send, 8.0, fill);
        icon_with(p, send.center(), "arrow-up", 15.0, 2.0, color);
        look::focus(p, &response, send, 8.0);
        let sent = response.on_hover_text("Ask for it   Enter").clicked();
        let (enter, escape) = ui.input(|i| {
            let enter = i.key_pressed(Key::Enter) && i.modifiers.is_none();
            (enter, i.key_pressed(Key::Escape))
        });
        let had = edit.has_focus() || edit.lost_focus();
        if had && escape || edit.lost_focus() && empty && !sent && !enter {
            return false;
        }
        let words = prompt.words.trim().to_string();
        let (again, whole) = (prompt.again, prompt.whole);
        self.ask.prompt = Some(prompt);
        if empty || !may || !(sent || had && enter) {
            return false;
        }
        self.send(ui, document, painter, chat, view, words, again, whole)
    }

    #[allow(clippy::too_many_arguments)]
    fn send(
        &mut self,
        ui: &Ui,
        document: &mut Document,
        painter: &Painter,
        chat: &mut Chat,
        view: Option<String>,
        words: String,
        again: Option<usize>,
        whole: bool,
    ) -> bool {
        let mut asks = self.asks();
        if let Some(item) = again {
            let back = |chat: &Chat| {
                let last = chat.answered_last();
                last.is_some_and(|(_, c, _)| c.state == State::Back)
            };
            // It is back already when the save after it has failed.
            if !back(chat) {
                chat.take_back(item, document, false);
            }
            if !back(chat) {
                return false;
            }
            self.refresh(document, painter);
            asks = Asks {
                again: true,
                ..self.asks()
            };
        }
        if whole {
            asks = Asks {
                whole,
                again: asks.again,
                ..Asks::default()
            };
        }
        chat.send(
            Message {
                text: words,
                view,
                pictures: vec![],
                film: None,
                asks: Some(asks),
            },
            document,
            ui.ctx(),
        );
        self.ask.here = true;
        // Bonekit AI says in the column at the right why it does not begin.
        let held = !document.is_lent() && chat.unread.is_none() && chat.unnamed.is_none();
        // What could not be saved was not sent, and the words stay for the next time.
        let failed = held && document.unsaved();
        if document.is_lent() || held && !failed {
            self.ask.prompt = None;
        }
        self.refresh(document, painter);
        held
    }

    /// There is no agent, and here is how to get one.
    fn nobody(&mut self, ui: &Ui, sky: Rect, of: Option<Rect>, chat: &Chat) -> bool {
        let several = !chat.found.agents.is_empty();
        let [title, says, button] = match several {
            true => [
                "Who should do the work?",
                "There is more than one agent on this computer. Choose one, then ask again here.",
                "Choose one",
            ],
            false => [
                "No agent is connected yet",
                "An agent such as Claude Code changes the part that you choose. Connect one, then ask again here.",
                "Connect one",
            ],
        };
        let text = words(ui, says, SOFT, WIDE - 2.0 * PAD, 4);
        let r = self.beside(
            sky,
            vec2(WIDE, 40.0 + text.size().y + 14.0 + 28.0 + PAD),
            of,
        );
        self.ground(ui, r);
        icon(
            ui.painter(),
            r.min + vec2(20.0, 21.0),
            "sparkles",
            15.0,
            ACCENT_LIGHT,
        );
        let head = words(ui, title, BRIGHT, WIDE - 50.0, 1);
        self.line(
            ui,
            r.min + vec2(36.0, 21.0 - head.size().y / 2.0),
            head,
            title,
        );
        let y = r.top() + 40.0;
        let high = text.size().y;
        self.line(ui, pos2(r.left() + PAD, y), text, says);
        let row = pos2(r.left() + PAD, y + high + 14.0);
        match buttons(
            ui,
            row,
            &[(button, Weight::Solid), ("Not now", Weight::Quiet)],
        ) {
            Some(0) => {
                self.ask.prompt = None;
                return true;
            }
            Some(_) => self.ask.prompt = None,
            None if ui.input(|i| i.key_pressed(Key::Escape)) => self.ask.prompt = None,
            None => {}
        }
        false
    }

    /// Only words came of a message that was about no part.
    fn only_said(
        &mut self,
        ui: &Ui,
        sky: Rect,
        chat: &Chat,
        at: usize,
        why: &str,
        bad: bool,
    ) -> bool {
        let text = words(ui, why, BRIGHT, WIDE - 36.0 - PAD, 6);
        let high = 14.0 + text.size().y + 12.0 + 28.0 + PAD;
        let r = self.beside(sky, vec2(WIDE, high), None);
        self.ground(ui, r);
        let sign = r.min + vec2(20.0, 23.0);
        match bad {
            true => icon(ui.painter(), sign, "triangle-alert", 14.0, look::HIT),
            false => icon(ui.painter(), sign, "sparkles", 15.0, ACCENT_LIGHT),
        }
        let y = r.top() + 14.0 + text.size().y + 12.0;
        self.line(ui, r.min + vec2(36.0, 14.0), text, why);
        let row = pos2(r.left() + PAD, y);
        match buttons(
            ui,
            row,
            &[("Ask again", Weight::Ghost), ("Close", Weight::Quiet)],
        ) {
            Some(0) => {
                self.ask.read = Some(at);
                self.ask
                    .begin(chat.last_wish().unwrap_or_default().into(), None);
            }
            Some(_) => self.ask.read = Some(at),
            None => {}
        }
        false
    }

    /// The answer: before and after, and what may become of it.
    fn answer(
        &mut self,
        ui: &Ui,
        sky: Rect,
        document: &mut Document,
        painter: &Painter,
        chat: &mut Chat,
        item: usize,
    ) -> bool {
        let Some((_, c, asked)) = chat.answered_last() else {
            return false;
        };
        let asks = c.state == State::Asks;
        let fine = matches!(asked.came, Came::Fine);
        let wide = WIDE - 2.0 * PAD;
        let mut says: Vec<(String, Color32)> = vec![];
        if asks {
            let why =
                "You have changed character.toml since. Taking this back takes that back too.";
            says.push((why.into(), BRIGHT));
        } else {
            says.extend(asked.says().into_iter().map(|s| (s, SOFT)));
            if matches!(asked.came, Came::Same) {
                let last = chat.last_words().filter(|w| !w.is_empty());
                says.extend(last.map(|w| (w.to_string(), SOFT)));
            }
        }
        let lines: Vec<_> = says
            .iter()
            .map(|(s, color)| words(ui, s, *color, wide, 4))
            .collect();
        let told: f32 = lines.iter().map(|l| l.size().y + 6.0).sum();
        let gap = if lines.is_empty() { 0.0 } else { 6.0 };
        let pictures = fine && !asks && asked.scenes.is_some();
        let small = if pictures { SMALL_ONE.y + 14.0 } else { 4.0 };
        let size = vec2(WIDE, HIGH + small + told + gap + look::BUTTON + PAD);
        // What was changed may be gone, and then the box stays where the part was.
        let way = self.way(sky);
        let of = self.area(&self.ask.marks, way).or_else(|| {
            let i = *asked.asks.which.first()?;
            let e = hold_of(&asked.scenes.as_ref()?[0], i)?.upright();
            let [min, max] = [(e.x0, e.y0), (e.x1, e.y1)].map(|p| way.at(p.into()));
            Some(Rect::from_min_max(min, max))
        });
        let r = self.beside(sky, size, of);
        self.ground(ui, r);
        let sign = r.min + vec2(20.0, 23.0);
        match asked.came {
            Came::Refused(..) => icon(ui.painter(), sign, "triangle-alert", 14.0, look::HIT),
            _ => icon(
                ui.painter(),
                sign,
                "check",
                15.0,
                if fine { NEWS } else { MUTED },
            ),
        }
        let title = words(ui, &asked.words, BRIGHT, WIDE - 50.0, 1);
        self.line(
            ui,
            r.min + vec2(36.0, 23.0 - title.size().y / 2.0),
            title,
            &asked.words,
        );
        let wish = asked.words.clone();
        let theirs = match &asked.came {
            Came::Refused(_, files) if Scene::read(&files[1], None).is_ok() => Some(files.clone()),
            _ => None,
        };
        let mut y = r.top() + HIGH;
        let mut held = false;
        if pictures {
            self.small_ones(ui, document, painter, chat, item);
            let first = Rect::from_min_size(pos2(r.left() + PAD, y), SMALL_ONE);
            let second = first.translate(vec2(wide - SMALL_ONE.x, 0.0));
            held = self.small_one(ui, first, 0, "Before");
            self.small_one(ui, second, 1, "After");
            let middle = pos2(r.center().x, first.center().y);
            icon(ui.painter(), middle, "arrow-right", 12.0, MUTED);
        }
        y += small;
        for (line, (s, _)) in lines.into_iter().zip(&says) {
            let high = line.size().y;
            self.line(ui, pos2(r.left() + PAD, y), line, s);
            y += high + 6.0;
        }
        y += gap;
        let row = pos2(r.left() + PAD, y);
        let pressed = match (asks, fine) {
            (true, _) => {
                let all = [
                    ("Take all of it back", Weight::Ghost),
                    ("Keep", Weight::Ghost),
                ];
                buttons(ui, row, &all).map(|i| ["sure", "Keep"][i])
            }
            (_, true) => {
                let all = [
                    ("Keep", Weight::Solid),
                    ("Take back", Weight::Ghost),
                    ("Ask again", Weight::Quiet),
                ];
                buttons(ui, row, &all).map(|i| all[i].0)
            }
            _ => {
                let all = [("Close", Weight::Ghost), ("Ask again", Weight::Quiet)];
                let pressed = buttons(ui, row, &all).map(|i| all[i].0);
                if theirs.is_some() {
                    let name = "Its answer";
                    let size = vec2(look::button_width(ui.painter(), name, true), look::BUTTON);
                    let place = Rect::from_min_size(pos2(r.right() - PAD - size.x, y), size);
                    let button = look::button(ui, place, Some("eye"), name, Weight::Quiet);
                    held = button.is_pointer_button_down_on();
                }
                pressed
            }
        };
        if held && !self.ask.holds {
            self.ask.holds = true;
            let before = theirs.unwrap_or_else(|| before(document, chat));
            document.look_back(Some(before));
        }
        match pressed {
            Some("Keep" | "Close") => chat.keep(item, document),
            Some("Take back") => chat.take_back(item, document, false),
            Some("sure") => chat.take_back(item, document, true),
            Some(_) => {
                if let (Some((_, _, asked)), Some(scene)) = (chat.answered_last(), &self.scene) {
                    self.chosen = asked.asks.again(scene).which;
                }
                let made = chat.made_last().is_some();
                self.ask.begin(wish, fine.then_some(item));
                if let Some(prompt) = &mut self.ask.prompt {
                    prompt.whole = made;
                }
                if !fine {
                    chat.keep(item, document);
                }
            }
            None => {}
        }
        false
    }

    /// The part before and after, as the drawing is now.
    fn small_ones(
        &mut self,
        ui: &Ui,
        document: &Document,
        painter: &Painter,
        chat: &Chat,
        item: usize,
    ) {
        let zoom = ui.pixels_per_point();
        let key = (item, document.revision, zoom.to_bits());
        let still = self.drag.is_none() && !document.in_gesture() && !document.looks_back();
        if self
            .ask
            .small
            .as_ref()
            .is_some_and(|s| s.0 == key || !still)
        {
            return;
        }
        let (Some(now), Some(picture)) = (self.scene.clone(), &self.picture) else {
            return;
        };
        let Some((_, _, asked)) = chat.answered_last() else {
            return;
        };
        let [data, drawing] = before(document, chat);
        let lines = (!data.is_empty()).then(|| Lines::of(&data));
        let old = Scene::read(&drawing, lines.as_ref()).ok();
        let old = old.map(|s| self.laid(Arc::new(s)));
        let covers = |scene: &Scene, which: &[usize]| {
            let all = which.iter().filter(|i| **i < scene.elements.len());
            let all = all.filter_map(|i| hold_of(scene, *i)).map(|h| h.upright());
            all.reduce(|a, b| a.union(b))
        };
        let was = old.as_ref().zip(asked.scenes.as_ref());
        let was = was.and_then(|((scene, ..), [first, _])| {
            let c = chat.answered_last()?.1;
            let find = |i: usize| found(i, (first, &c.before[1]), (scene, &drawing));
            let all = meant(asked, first, &asked.changed[0]);
            covers(scene, &all.into_iter().filter_map(find).collect::<Vec<_>>())
        });
        let all = [covers(&now, &self.ask.marks), was];
        let Some(all) = all.into_iter().flatten().reduce(|a, b| a.union(b)) else {
            return;
        };
        let frame = Rect::from_min_max(
            pos2(all.x0 as f32, all.y0 as f32),
            pos2(all.x1 as f32, all.y1 as f32),
        );
        let frame = frame.expand(0.2 * frame.width().max(frame.height()));
        // What is new, and a part that is much of the drawing, are shown with all of it, instead of cutting through a
        // face.
        let all: Vec<usize> = now.kids(0).filter(|i| self.is_seen(&now, *i)).collect();
        let whole = covers(&now, &all).map(|a| {
            Rect::from_min_max(
                pos2(a.x0 as f32, a.y0 as f32),
                pos2(a.x1 as f32, a.y1 as f32),
            )
        });
        let long = |r: Rect| r.width().max(r.height());
        let frame = match whole {
            Some(whole) if asked.asks.parts.is_empty() || long(frame) > 0.35 * long(whole) => {
                let whole = whole.union(frame);
                whole.expand(0.04 * long(whole))
            }
            _ => frame,
        };
        let size = (vec2(SMALL_ONE.x, SMALL_ONE.y - NAME) * zoom).round();
        // Twice as large as they are seen, because edges are made for larger sizes.
        let size = [size.x as u32 * 2, size.y as u32 * 2];
        let draw =
            |seen: Vec<bool>, picture: &Picture| framed(painter, picture, |i| seen[i], size, frame);
        let after = draw(self.stand_seen(&now, Some), picture);
        let before = old.and_then(|(scene, _, steps)| {
            let picture = Picture::new(painter, &scene, steps);
            // What is in hand has other numbers there.
            let there = |i: usize| found(i, (&now, &self.text), (&scene, &drawing));
            draw(self.stand_seen(&scene, there), &picture)
        });
        self.ask.small = Some((key, [before, after]));
    }

    /// One of the two small pictures. Says whether it is held down.
    fn small_one(&self, ui: &Ui, r: Rect, which: usize, name: &str) -> bool {
        let p = ui.painter();
        let first = which == 0;
        let response = match first {
            true => look::press(ui, r, name, None).on_hover_text("Hold it to see it on the canvas"),
            false => {
                let response = ui.interact(r, ui.scope_id().with(name), Sense::hover());
                response.widget_info(|| WidgetInfo::labeled(Role::Label, true, name));
                response
            }
        };
        let ground = if self.light() {
            look::SHEET
        } else {
            look::WELL
        };
        p.rect_filled(r, 8.0, ground);
        let small = self.ask.small.as_ref().and_then(|s| s.1[which].as_ref());
        if let Some(canvas) = small {
            let place = r.with_max_y(r.bottom() - NAME).shrink(1.0);
            p.image(canvas.id, place, look::whole(), Color32::WHITE);
        }
        let held = first && response.is_pointer_button_down_on();
        let edge = match first && !held && !response.hovered() {
            true => Stroke::new(1.0, look::EDGE),
            false => Stroke::new(1.5, NEWS),
        };
        p.rect_stroke(r, 8.0, edge, StrokeKind::Inside);
        let color = match (first && !held, self.light()) {
            (true, false) => MUTED,
            (false, false) => BRIGHT,
            (_, true) => look::INK,
        };
        let at = pos2(r.center().x, r.bottom() - 11.0);
        look::text(p, at, Align2::CENTER_CENTER, name, MEDIUM, SMALL, color);
        held
    }
}

/// Both files as they are now, without the last answer.
fn before(document: &Document, chat: &Chat) -> [String; 2] {
    let Some((_, c, _)) = chat.answered_last() else {
        return [document.text.clone(), document.drawing.clone()];
    };
    let without = document.without(&c.after, &c.before);
    without.map_or_else(|| c.before.clone(), |w| w.0)
}

/// Buttons beside each other. Gives which one was pressed.
fn buttons(ui: &Ui, at: Pos2, all: &[(&str, Weight)]) -> Option<usize> {
    let mut x = at.x;
    let mut pressed = None;
    for (i, (name, weight)) in all.iter().enumerate() {
        let size = vec2(look::button_width(ui.painter(), name, false), look::BUTTON);
        let r = Rect::from_min_size(pos2(x, at.y), size);
        x = r.right() + 8.0;
        if look::button(ui, r, None, name, *weight).clicked() {
            pressed = Some(i);
        }
    }
    pressed
}
