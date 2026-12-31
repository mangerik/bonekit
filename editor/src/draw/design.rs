//! What is chosen in numbers and colours, at the right.

use bonekit_core::{Element, Ink, Scene, edit};
use eframe::egui::{
    self, Align2, Color32, FontSelection, Key, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, WidgetInfo, pos2, vec2,
};
use kurbo::{Affine, Point, Shape as _};

use super::{Draw, FIRST, name_of, shades};
use crate::clicks;
use crate::colours;
use crate::document::Document;
use crate::icons::icon;
use crate::look::{self, BRIGHT, MUTED, SIZE, SOFT, TEXT};
use crate::paint::Painter;
use crate::palette::{self, Chooser};

/// The colour of a new line around a shape.
const LINE: [u8; 3] = [0x17, 0x18, 0x1B];
/// So many colours of the drawing are shown at most.
const DOTS: usize = 16;

/// What a colour is chosen for.
#[derive(Clone, PartialEq, Debug)]
pub enum Target {
    /// Of what is chosen, or of the next shape.
    Fill,
    Stroke,
    /// One of a gradient, by its number: of the stroke, or else of the fill.
    Stop(bool, usize),
    /// Of the next shape, whatever is chosen.
    Next,
    /// One with a name, for all that have it.
    Named(String),
}

/// The card for a colour that is open, what it is for, and the button that opened it.
pub struct Open {
    pub target: Target,
    pub chooser: Chooser,
    pub from: Rect,
}

/// A colour of the drawing, by its name if it has one.
#[derive(Clone, PartialEq, Debug)]
pub struct Dot {
    pub rgb: [u8; 3],
    pub name: Option<String>,
}

/// The colours that are in the drawing: those with a name first, then the others in the order of the file.
pub fn dots(drawing: &str, scene: &Scene) -> Vec<Dot> {
    let named = colours::all(drawing).into_iter();
    let mut out: Vec<Dot> = named
        .map(|c| Dot {
            rgb: c.rgb,
            name: c.keys[0].split(' ').next().map(String::from),
        })
        .collect();
    let inks = scene
        .elements
        .iter()
        // A copy of another shape has the colours of that one.
        .filter(|e| !e.is_group() && e.kind != "use" && !e.path.is_empty());
    for ink in inks.flat_map(|e| [&e.fill, &e.stroke]) {
        if let Some(rgb) = ink.rgb.filter(|rgb| !out.iter().any(|d| d.rgb == *rgb)) {
            out.push(Dot { rgb, name: None });
        }
    }
    out
}

/// What all of them have in common, or that they differ.
#[derive(Clone, PartialEq, Debug)]
pub enum Common {
    One(Ink),
    Mixed,
}

impl Draw {
    /// The shapes that a colour is for.
    pub(super) fn leaves(&self, scene: &Scene) -> Vec<usize> {
        // All letters of words have their colour from the words, but for one that has its own.
        let own = |i: usize, one: usize| i == one || !super::layers::is_letter(scene, i);
        let of = |one: &usize| (*one, scene.whole(*one));
        let all = self.chosen.iter().map(of);
        let all = all.flat_map(|(one, whole)| whole.filter(move |i| own(*i, one)));
        all.filter(|i| {
            let e = &scene.elements[*i];
            e.words.is_some()
                || !e.is_group() && e.kind != "svg" && e.kind != "use" && !e.path.is_empty()
        })
        .collect()
    }

    pub(super) fn common(&self, scene: &Scene, stroke: bool) -> Common {
        let ink = |i: &usize| match stroke {
            true => scene.elements[*i].stroke.clone(),
            false => scene.elements[*i].fill.clone(),
        };
        let leaves = self.leaves(scene);
        let mut all = leaves.iter().map(ink);
        let Some(first) = all.next() else {
            return Common::Mixed;
        };
        let shade = |ink: &Ink| ink.gradient.as_ref().map(|_| ink.text.clone());
        let look = |ink: &Ink| (ink.rgb, ink.is_none(), ink.name.clone(), shade(ink));
        match all.all(|ink| look(&ink) == look(&first)) {
            true => Common::One(first),
            false => Common::Mixed,
        }
    }

    /// The colour in the round button of the tools.
    pub(super) fn now_filled(&self) -> Option<[u8; 3]> {
        let target = self.rail_target();
        match &self.scene {
            Some(_) if matches!(target, Target::Stop(..)) => self.now(&target),
            Some(scene) if target != Target::Next => {
                match self.common(scene, target == Target::Stroke) {
                    Common::One(ink) => ink.rgb,
                    Common::Mixed => None,
                }
            }
            _ => colours::read(&self.fill),
        }
    }

    /// What that button changes: the next shape while a tool draws, and a line has its colour in its stroke.
    pub(super) fn rail_target(&self) -> Target {
        let Some(scene) = self.scene.as_ref().filter(|_| !self.chosen.is_empty()) else {
            return Target::Next;
        };
        if ![super::Tool::Select, super::Tool::Points].contains(&self.tool) {
            return Target::Next;
        }
        let none = |stroke| matches!(self.common(scene, stroke), Common::One(ink) if ink.is_none());
        let stroke = none(false) && !none(true);
        // Another colour for all of it would take the gradient away without a word.
        match self.gradient(stroke) {
            Some(shade) => Target::Stop(stroke, self.stop(stroke, &shade)),
            None if stroke => Target::Stroke,
            None => Target::Fill,
        }
    }

    /// The colour that a gradient has at one of its places.
    fn now(&self, target: &Target) -> Option<[u8; 3]> {
        let Target::Stop(stroke, n) = target else {
            return None;
        };
        let shade = self.gradient(*stroke)?;
        shade.stops.get(*n).map(|s| shades::rgb(s.1))
    }

    /// Opens the card for a colour, or closes it.
    pub(super) fn turn_colour(&mut self, target: Target, from: Rect, document: &Document) {
        if self.colour.as_ref().is_some_and(|c| c.target == target) {
            self.colour = None;
            return;
        }
        let first = colours::read(FIRST).expect("it is a colour");
        let (name, about, now) = match (&target, &self.scene) {
            (Target::Named(name), _) => {
                let all = colours::all(&document.drawing);
                let here = |k: &String| k.split(' ').next() == Some(name);
                let now = all.iter().find(|c| c.keys.iter().any(here));
                let about = "everywhere".into();
                (name.clone(), about, now.map_or(first, |c| c.rgb))
            }
            (Target::Stop(..), _) => (
                "Colour".into(),
                "of the gradient".into(),
                self.now(&target).unwrap_or(first),
            ),
            (target, Some(scene)) if !self.chosen.is_empty() && *target != Target::Next => {
                let stroke = *target == Target::Stroke;
                let (rgb, named) = match self.common(scene, stroke) {
                    Common::One(ink) => (ink.rgb, ink.name),
                    Common::Mixed => (None, None),
                };
                let what = if stroke { "Stroke" } else { "Fill" };
                let about = match named {
                    Some(name) => format!("of all \"{name}\""),
                    None => String::new(),
                };
                let usual = if stroke { LINE } else { first };
                (what.into(), about, rgb.unwrap_or(usual))
            }
            _ => (
                "New shapes".into(),
                String::new(),
                self.now_filled().unwrap_or(first),
            ),
        };
        self.colour = Some(Open {
            target,
            chooser: Chooser::new(name, about, now),
            from,
        });
    }

    /// The card with the colours, beside the button that opened it.
    pub(super) fn choose_colour(&mut self, ui: &mut Ui, sky: Rect, document: &mut Document) {
        let Some(open) = &self.colour else { return };
        let from = open.from;
        let right = from.right() + 14.0;
        let x = match right + palette::CARD.x < sky.right() && from.left() < sky.center().x {
            true => right,
            false => sky.right() - 10.0 - palette::CARD.x,
        };
        let low = (sky.bottom() - palette::CARD.y - 14.0).max(sky.top());
        let card = Rect::from_min_size(pos2(x, from.top().min(low)), palette::CARD);
        let away = ui.input(|i| {
            let at = i.pointer.interact_pos();
            i.pointer.any_pressed() && at.is_some_and(|at| !card.contains(at) && !from.contains(at))
        });
        if away {
            document.end_gesture();
            self.colour = None;
            return;
        }
        // Undo or somebody else may have changed it.
        let now = match (&open.target, &self.scene) {
            (Target::Named(name), _) => {
                let mut all = colours::all(&document.drawing).into_iter();
                let here = |k: &String| k.split(' ').next() == Some(name);
                all.find(|c| c.keys.iter().any(here)).map(|c| c.rgb)
            }
            (target @ Target::Stop(..), _) => self.now(target),
            (target, Some(scene)) if !self.chosen.is_empty() && *target != Target::Next => {
                match self.common(scene, *target == Target::Stroke) {
                    Common::One(ink) => ink.rgb,
                    Common::Mixed => None,
                }
            }
            _ => colours::read(&self.fill),
        };
        let open = self.colour.as_mut().expect("it is open");
        if let Some(now) = now {
            open.chooser.follow(now);
        }
        let target = open.target.clone();
        if let Some(new) = open.chooser.card(ui, card) {
            let now = ui.input(|i| i.time);
            self.colour_it(document, &target, new, now);
        }
        // One pull is one step to undo.
        if !ui.input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused() {
            document.end_gesture();
        }
    }

    /// Gives a colour to what it is for.
    fn colour_it(&mut self, document: &mut Document, target: &Target, new: [u8; 3], now: f64) {
        let hex = colours::hex(new);
        let named = |name: &str, only: Option<&str>| -> colours::Values {
            let all = colours::all(&document.drawing).into_iter();
            let keys = all.flat_map(|c| c.keys).filter(|k| {
                let (class, what) = k.split_once(' ').unwrap_or((k, ""));
                class == name && only.is_none_or(|o| o == what)
            });
            keys.map(|k| (k, hex.clone())).collect()
        };
        let stroke = match target {
            Target::Named(name) => {
                let values = named(name, None);
                return document.paint(&values);
            }
            Target::Stop(stroke, n) => return self.set_stop(document, *stroke, *n, new, now),
            target => *target == Target::Stroke,
        };
        let next = *target == Target::Next || self.chosen.is_empty();
        let Some(scene) = self.scene.clone().filter(|_| !next) else {
            self.fill = hex;
            return;
        };
        let what = if stroke { "stroke" } else { "fill" };
        let common = self.common(&scene, stroke);
        // A colour with a name stays one: it changes where it is said, for all that have it.
        if let Common::One(Ink {
            name: Some(name), ..
        }) = &common
        {
            let values = named(name, Some(what));
            if !values.is_empty() {
                return document.paint(&values);
            }
        }
        let leaves = self.leaves(&scene);
        let mut text = edit::set(&document.drawing, &leaves, what, &hex);
        let fresh = matches!(&common, Common::One(ink) if ink.is_none());
        if stroke && fresh {
            // As wide as it is seen well in this drawing.
            let size = scene.frame.map_or(512.0, |f| f.width().min(f.height()));
            let wide = format!("{}", (size / 128.0 * 100.0).round() / 100.0);
            text = text.and_then(|t| edit::set(&t, &leaves, "stroke-width", &wide));
        }
        if !stroke {
            self.fill = hex;
        }
        self.put(document, text, None, now);
    }

    fn set(&mut self, document: &mut Document, what: &str, value: &str, now: f64) {
        let Some(scene) = self.scene.clone() else {
            return;
        };
        let new = edit::set(&document.drawing, &self.leaves(&scene), what, value);
        self.put(document, new, None, now);
    }

    /// The numbers and colours of what is chosen, or what counts for the next shape.
    pub fn panel(&mut self, ui: &mut Ui, r: Rect, document: &mut Document, painter: &Painter) {
        let Some(scene) = self.scene.clone() else {
            return;
        };
        let p = ui.painter().clone();
        let head = r.with_max_y(r.top() + 44.0);
        let mut why = None;
        match &self.chosen[..] {
            [] => look::head(&p, head, "pen-tool", &document.name, "nothing chosen"),
            [one] => {
                let e = &scene.elements[*one];
                let about = match &e.kind[..] {
                    _ if e.words.is_some() => "Words".into(),
                    "g" => {
                        let count = scene.whole(*one).filter(|i| !scene.elements[*i].is_group());
                        match count.count() {
                            1 => "1 shape".into(),
                            n => format!("{n} shapes"),
                        }
                    }
                    _ if e.round.is_some() => "Rectangle".into(),
                    "circle" => "Circle".into(),
                    "ellipse" => "Ellipse".into(),
                    "line" => "Line".into(),
                    "polygon" => "Polygon".into(),
                    "polyline" => "Line".into(),
                    "use" => "Copy of another shape".into(),
                    "path" => format!("{} points", self.count_points(&scene, *one)),
                    kind => kind.into(),
                };
                let picture = match e.is_group() {
                    _ if e.words.is_some() => "type",
                    true => "group",
                    false => "pen-tool",
                };
                look::head(&p, head, picture, &name_of(&scene, *one), &about);
                why = e.why.clone();
            }
            all => {
                let name = format!("{} shapes", all.len());
                look::head(&p, head, "group", &name, "moved together");
            }
        }
        // In a small window there are more rows than fit, so all below the name can be scrolled.
        let list = r.with_min_y(head.bottom());
        let mut inside = ui.new_child(UiBuilder::new().max_rect(list).id_salt("numbers"));
        inside.shrink_clip_rect(list);
        let area = ScrollArea::vertical().auto_shrink(false);
        let shown = area.show(&mut inside, |ui| {
            let r = Rect::from_min_size(ui.max_rect().min, list.size());
            let mut y = r.top();
            self.numbers(ui, r, &mut y, document, painter, &scene, why.as_deref());
            ui.allocate_rect(r.with_max_y(y), Sense::hover());
            follow_the_keyboard(ui);
        });
        look::fade(inside.painter(), &shown, look::PANEL);
        let now = ui.input(|i| i.time);
        self.words_list(ui, list, document, painter, now);
    }

    #[allow(clippy::too_many_arguments)]
    fn numbers(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        y: &mut f32,
        document: &mut Document,
        painter: &Painter,
        scene: &Scene,
        why: Option<&str>,
    ) {
        if let Some(why) = why {
            let p = ui.painter().clone();
            *y += 6.0;
            let says =
                format!("Stays in the file as it is, but Bonekit cannot show all of it: {why}.");
            look::note(&p, r, y, &says);
            look::section_ends(&p, r, y);
        }
        let now = ui.input(|i| i.time);
        ui.add_enabled_ui(self.broken.is_none() && !document.looks_back(), |ui| {
            if self.chosen.is_empty() || (self.nib.is_some() && self.held.is_none()) {
                self.next_shape(ui, r, y, document);
                self.point_numbers(ui, r, y, document, painter, now);
            } else {
                self.place_in_numbers(ui, r, y, document, now);
                if self.chosen.len() > 1 {
                    self.arrange(ui, r, y, document, painter, now);
                }
                self.words_in_numbers(ui, r, y, document, painter, now);
                self.colours(ui, r, y, document, scene, now);
                self.point_numbers(ui, r, y, document, painter, now);
                self.doings(ui, r, y, document, painter, scene, now);
            }
        });
    }

    fn place_in_numbers(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        y: &mut f32,
        document: &mut Document,
        now: f64,
    ) {
        let p = ui.painter().clone();
        look::section(&p, r, y, "Place", "", "");
        if let (Some(ends), [one]) = (self.ends(), &self.chosen[..]) {
            let one = *one;
            let mut numbers = [ends[0].x, ends[0].y, ends[1].x, ends[1].y];
            let names = [
                ("X", "X of the start"),
                ("Y", "Y of the start"),
                ("X", "X of the end"),
                ("Y", "Y of the end"),
            ];
            let places = [look::pair(r, y), look::pair(r, y)];
            let mut changed = false;
            for (n, (letter, name)) in names.into_iter().enumerate() {
                let place = places[n / 2][n % 2];
                changed |= look::field(ui, place, letter, name, "", &mut numbers[n], 1).changed();
            }
            if changed {
                let [a, b, c, d] = numbers;
                let new = edit::ends(&document.drawing, one, [Point::new(a, b), Point::new(c, d)]);
                self.put(document, new, None, now);
            }
            self.opacity(ui, r, y, document, now);
            return look::section_ends(&p, r, y);
        }
        let Some(hold) = self.hold() else {
            look::note(&p, r, y, "This covers no place that could be measured.");
            return look::section_ends(&p, r, y);
        };
        let corner = hold.upright();
        let [wide, high] = hold.sides();
        let [first, second] = [look::pair(r, y), look::pair(r, y)];
        let mut by = Affine::IDENTITY;
        for (n, (letter, name, was)) in [("X", "X", corner.x0), ("Y", "Y", corner.y0)]
            .into_iter()
            .enumerate()
        {
            let mut value = was;
            if look::field(ui, first[n], letter, name, "", &mut value, 1).changed() {
                let way = [(value - was, 0.0), (0.0, value - was)][n];
                by = Affine::translate(way);
            }
        }
        for (n, (letter, name, was)) in [("W", "Width", wide), ("H", "Height", high)]
            .into_iter()
            .enumerate()
        {
            let mut value = was;
            let changed = look::field(ui, second[n], letter, name, "", &mut value, 1).changed();
            // Something flat has no height that could grow.
            if changed && was > 1e-6 {
                let to = (value / was).max(1e-3);
                let even = ui.input(|i| i.modifiers.shift);
                let (a, b) = match (n, even) {
                    (_, true) => (to, to),
                    (0, _) => (to, 1.0),
                    _ => (1.0, to),
                };
                by = hold.sized(Point::new(hold.size.x0, hold.size.y0), a, b);
            }
        }
        // Several have no turn in common, so it counts from where they are.
        let was = if self.chosen.len() == 1 {
            hold.angle()
        } else {
            0.0
        };
        let mut turn = was;
        let row = look::row(r, y);
        if look::number(ui, row, "Turn", "Turn", "°", &mut turn, 1).changed() {
            by = hold.turned(turn - was);
        }
        if by != Affine::IDENTITY {
            self.place(document, by, now);
        }
        self.corners_in_numbers(ui, r, y, document, now);
        // Of several and of words it stands with their fill, where there is one.
        let scene = self.scene.clone().filter(|s| self.fades_below(s));
        if !scene.is_some_and(|scene| self.has_fill(&scene)) {
            self.opacity(ui, r, y, document, now);
        }
        look::section_ends(&p, r, y);
    }

    /// Whether how much it is seen stands below the fill and not with the place.
    fn fades_below(&self, scene: &Scene) -> bool {
        match self.chosen[..] {
            [one] => scene.elements[one].words.is_some(),
            _ => self.chosen.len() > 1,
        }
    }

    /// Whether anything of what is chosen could be filled: a line is only its stroke.
    fn has_fill(&self, scene: &Scene) -> bool {
        let leaves = self.leaves(scene);
        leaves.iter().any(|i| scene.elements[*i].kind != "line")
    }

    /// How much of it is seen, in hundredths.
    fn opacity(&mut self, ui: &mut Ui, r: Rect, y: &mut f32, document: &mut Document, now: f64) {
        let Some(scene) = self.scene.clone() else {
            return;
        };
        let p = ui.painter().clone();
        let all = self.chosen.iter().map(|i| &scene.elements[*i]);
        let values: Vec<f64> = all.map(|e| e.opacity * 100.0).collect();
        let row = look::row(r, y);
        let place = look::beside(&p, row, "Opacity");
        if let Some(new) = look::common(ui, place, "Opacity", "%", &values, 0) {
            // Whole ones: a hand that pulls has no use for a third digit in the file.
            let seen = new.clamp(0.0, 100.0).round() / 100.0;
            let new = edit::fade(&document.drawing, &self.chosen, seen);
            self.put(document, new, None, now);
        }
        let faded = |i: &&usize| scene.elements[**i].opacity < 1.0;
        let parts = |i: &usize| {
            let mut parts: Vec<usize> = scene.whole(*i).map(|k| scene.elements[k].part).collect();
            parts.retain(|part| *part != 0);
            parts.dedup();
            parts.len() > 1
        };
        if self.chosen.iter().filter(faded).any(parts) {
            let says =
                "The character moves these parts one by one, so they show through each other.";
            look::note(&p, r, y, says);
        } else if self
            .chosen
            .iter()
            .filter(faded)
            .any(|i| scene.elements[*i].line.is_some())
        {
            let says = "The dark line lies behind all of this part, so it shows through.";
            look::note(&p, r, y, says);
        }
    }

    fn next_shape(&mut self, ui: &mut Ui, r: Rect, y: &mut f32, document: &mut Document) {
        let p = ui.painter().clone();
        look::section(&p, r, y, "Colour", "of the next shape", "");
        let ink = Ink {
            text: self.fill.clone(),
            rgb: colours::read(&self.fill),
            ..Ink::default()
        };
        let now = ui.input(|i| i.time);
        let row = look::row(r, y);
        self.ink(ui, row, "Fill", &Common::One(ink), document, now);
        self.dot_rows(ui, r, y, document, now);
        look::section_ends(&p, r, y);
        let named: Vec<Dot> = self
            .dots
            .iter()
            .filter(|d| d.name.is_some())
            .cloned()
            .collect();
        if !named.is_empty() {
            look::section(&p, r, y, "Colours with a name", "", "");
            for dot in named {
                let name = dot.name.unwrap_or_default();
                let row = look::row(r, y);
                let target = Target::Named(name.clone());
                let on = self.colour.as_ref().is_some_and(|c| c.target == target);
                let says = format!("Change {name} everywhere");
                let response = look::press(ui, row, &says, Some(on));
                let light = on || response.hovered();
                let color = if light { BRIGHT } else { SOFT };
                look::text(
                    &p,
                    row.left_center(),
                    Align2::LEFT_CENTER,
                    &name,
                    TEXT,
                    SIZE,
                    color,
                );
                let well = row
                    .with_min_x(row.left() + look::LABEL)
                    .shrink2(vec2(0.0, 1.0));
                look::well(&p, well);
                swatch(&p, well, Some(dot.rgb));
                let at = well.left_center() + vec2(30.0, 0.0);
                let hex = colours::hex(dot.rgb);
                look::text(&p, at, Align2::LEFT_CENTER, &hex, TEXT, SIZE, BRIGHT);
                look::focus(&p, &response, row.expand2(vec2(4.0, 0.0)), 6.0);
                if response.on_hover_text(says).clicked() {
                    self.turn_colour(target, well, document);
                }
            }
            look::section_ends(&p, r, y);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn colours(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        y: &mut f32,
        document: &mut Document,
        scene: &Scene,
        now: f64,
    ) {
        let p = ui.painter().clone();
        let leaves = self.leaves(scene);
        if leaves.is_empty() {
            let copy = |i: &usize| scene.elements[*i].kind == "use";
            if self.chosen.iter().any(copy) {
                look::section(&p, r, y, "Colour", "", "");
                let says = "This is a copy of another shape in the file, and it has the colours of that one.";
                look::note(&p, r, y, says);
                look::section_ends(&p, r, y);
            }
            return;
        }
        let [fill, stroke] = [false, true].map(|s| self.common(scene, s));
        let filled = self.has_fill(scene);
        if filled {
            let head = look::section(&p, r, y, "Fill", "", "");
            let none = matches!(&fill, Common::One(ink) if ink.is_none());
            if !none {
                self.kinds(ui, head, &fill, false, document, now);
            }
            if let Some(shade) = self.gradient(false) {
                self.shade_rows(ui, r, y, document, false, &shade, now);
            } else {
                let row = look::row(r, y);
                self.ink(ui, row, "Fill", &fill, document, now);
                self.dot_rows(ui, r, y, document, now);
            }
            if self.fades_below(scene) {
                self.opacity(ui, r, y, document, now);
            }
            self.named(ui, r, y, &fill, "fill", document, now);
            look::section_ends(&p, r, y);
        }
        let head = look::section(&p, r, y, "Stroke", "", "");
        let shade = self.gradient(true);
        if !matches!(&stroke, Common::One(ink) if ink.is_none()) {
            self.kinds(ui, head, &stroke, true, document, now);
        }
        if let Some(shade) = &shade {
            self.shade_rows(ui, r, y, document, true, shade, now);
        } else {
            let row = look::row(r, y);
            self.ink(ui, row, "Stroke", &stroke, document, now);
        }
        let drawn: Vec<usize> = leaves
            .into_iter()
            .filter(|i| !scene.elements[*i].stroke.is_none())
            .collect();
        if !drawn.is_empty() {
            self.outline(ui, r, y, document, scene, &drawn, now);
        }
        if !filled && shade.is_none() {
            self.dot_rows(ui, r, y, document, now);
        }
        self.named(ui, r, y, &stroke, "stroke", document, now);
        look::section_ends(&p, r, y);
    }

    /// How wide the lines are, and their ends and corners where they have some.
    #[allow(clippy::too_many_arguments)]
    fn outline(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        y: &mut f32,
        document: &mut Document,
        scene: &Scene,
        drawn: &[usize],
        now: f64,
    ) {
        let p = ui.painter().clone();
        let all = || drawn.iter().map(|i| &scene.elements[*i]);
        let widths: Vec<f64> = all().map(|e| e.width).collect();
        let row = look::row(r, y);
        let place = look::beside(&p, row, "Width");
        if let Some(wide) = look::common(ui, place, "Width of the stroke", "", &widths, 1) {
            let value = format!("{}", (wide.max(0.0) * 100.0).round() / 100.0);
            let new = edit::set(&document.drawing, drawn, "stroke-width", &value);
            self.put(document, new, None, now);
        }
        // Which of these all of them have.
        let on = |of: fn(&Element) -> &str, among: [&str; 3]| {
            let first = drawn.first().map(|i| of(&scene.elements[*i]))?;
            let same = all().all(|e| of(e) == first);
            among.iter().position(|a| same && *a == first)
        };
        if all().any(|e| is_open(e) || !e.dashes.is_empty()) {
            let row = look::row(r, y);
            let place = look::beside(&p, row, "Ends");
            let values = ["butt", "round", "square"];
            let names = ["Flat ends", "Round ends", "Square ends"];
            let now_on = on(|e| &e.cap, values);
            if let Some(n) = look::pick(ui, place, &names, now_on, paint_end) {
                document.end_gesture();
                let new = edit::set(&document.drawing, drawn, "stroke-linecap", values[n]);
                self.put(document, new, None, now);
                document.end_gesture();
            }
        }
        if all().any(|e| !["line", "circle", "ellipse"].contains(&&e.kind[..])) {
            let row = look::row(r, y);
            let place = look::beside(&p, row, "Corners");
            let values = ["miter", "round", "bevel"];
            let names = ["Pointed corners", "Round corners", "Cut corners"];
            let now_on = on(|e| &e.join, values);
            if let Some(n) = look::pick(ui, place, &names, now_on, paint_corner) {
                document.end_gesture();
                let new = edit::join(&document.drawing, drawn, values[n]);
                self.put(document, new, None, now);
                document.end_gesture();
            }
        }
        self.dashes(ui, r, y, document, scene, drawn, now);
    }

    /// How long the dashes of the lines are, and the gaps between them.
    #[allow(clippy::too_many_arguments)]
    fn dashes(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        y: &mut f32,
        document: &mut Document,
        scene: &Scene,
        drawn: &[usize],
        now: f64,
    ) {
        let p = ui.painter().clone();
        let two = |i: &usize| match scene.elements[*i].dashes[..] {
            [dash, gap, ..] => [dash, gap],
            _ => [0.0, 0.0],
        };
        let row = look::row(r, y);
        let place = look::beside(&p, row, "Dashes");
        let wide = (place.width() - 6.0) / 2.0;
        let left = place.with_max_x(place.left() + wide);
        let right = place.with_min_x(place.right() - wide);
        let mut new = None;
        for (n, (place, name, nothing)) in [
            (left, "Length of the dashes", "None"),
            (right, "Gap between the dashes", "Gap"),
        ]
        .into_iter()
        .enumerate()
        {
            let values: Vec<f64> = drawn.iter().map(|i| two(i)[n]).collect();
            // A dash of no length is a dot, where its ends are round.
            let dots = n == 0 && drawn.iter().any(|i| two(i)[1] > 0.0);
            let nothing = if dots { "" } else { nothing };
            if let Some(to) = look::common_or(ui, place, name, "", &values, 1, nothing) {
                new = Some((n, (to.max(0.0) * 100.0).round() / 100.0));
            }
        }
        if let Some((n, to)) = new {
            let of = |i: &usize| {
                let e = &scene.elements[*i];
                let mut all = two(i);
                all[n] = to;
                // The first number of the two is good for both.
                if e.dashes.is_empty() {
                    all = [to, to];
                }
                let seen = all[1] > 0.0 && (all[0] > 0.0 || e.cap != "butt");
                // So short that the line would have thousands of them, nobody sees them, and no build takes them.
                // The dashes count in its own units, which may be stretched one way and not the other.
                let place = e.to();
                let long = match place.determinant() != 0.0 {
                    true => (place.inverse() * &e.path).perimeter(1e-3),
                    false => 0.0,
                };
                let more = (long / 1500.0).ceil() - all[0] - all[1];
                all[n] += if seen { more.max(0.0) } else { 0.0 };
                (*i, seen.then_some(all))
            };
            let which: Vec<_> = drawn.iter().map(of).collect();
            self.put(document, edit::dash(&document.drawing, &which), None, now);
        }
        if drawn.iter().any(|i| scene.elements[*i].dashes.len() > 2) {
            let says = "These have more than two lengths. A number here makes them two.";
            look::note(&p, r, y, says);
        }
    }

    /// One colour, or a gradient of one of two kinds, in the heading of the section.
    fn kinds(
        &mut self,
        ui: &mut Ui,
        head: Rect,
        ink: &Common,
        stroke: bool,
        document: &mut Document,
        now: f64,
    ) {
        let r = head
            .with_min_x(head.left() + look::LABEL)
            .expand2(vec2(0.0, 1.0));
        let on = Draw::kind_of(ink);
        let paint = |p: &egui::Painter, n: usize, cell: Rect, color: Color32| {
            let says = shades::KINDS[n];
            look::text(
                p,
                cell.center(),
                Align2::CENTER_CENTER,
                says,
                TEXT,
                SIZE,
                color,
            );
        };
        let names = match stroke {
            true => ["Flat stroke", "Straight stroke", "Round stroke"],
            false => shades::KINDS,
        };
        let pressed = ui.push_id(("kinds", stroke), |ui| look::pick(ui, r, &names, on, paint));
        if let Some(kind) = pressed.inner.filter(|n| Some(*n) != on) {
            self.turn_kind(document, stroke, kind, now);
        }
    }

    /// Says that a colour has a name, and gives a way out of it.
    #[allow(clippy::too_many_arguments)]
    fn named(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        y: &mut f32,
        ink: &Common,
        what: &str,
        document: &mut Document,
        now: f64,
    ) {
        let Common::One(Ink {
            name: Some(name),
            rgb: Some(rgb),
            ..
        }) = ink
        else {
            return;
        };
        let p = ui.painter().clone();
        let says =
            format!("The {what} is the colour \"{name}\". A change goes to all that have it.");
        look::note(&p, r, y, &says);
        let button = "Change it only here";
        let size = vec2(look::button_width(&p, button, false), look::BUTTON);
        let place = Rect::from_min_size(pos2(r.left() + 2.0, *y + 4.0), size);
        let press = ui.push_id(what, |ui| {
            look::button(ui, place, None, button, look::Weight::Quiet)
        });
        if press
            .inner
            .on_hover_text("Gives this shape a colour of its own, without the name")
            .clicked()
        {
            document.end_gesture();
            self.set(document, what, &colours::hex(*rgb), now);
            document.end_gesture();
        }
        *y += look::BUTTON + 8.0;
    }

    /// One colour: its dot, which opens the card, its code, and the button that takes it away.
    fn ink(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        label: &str,
        ink: &Common,
        document: &mut Document,
        now: f64,
    ) {
        let p = ui.painter().clone();
        // What is chosen has a section for each of its two colours, which says which one it is.
        let says = if self.chosen.is_empty() {
            label
        } else {
            "Colour"
        };
        look::beside(&p, row, says);
        let stroke = label == "Stroke";
        let target = if stroke { Target::Stroke } else { Target::Fill };
        let well = row
            .with_min_x(row.left() + look::LABEL)
            .shrink2(vec2(0.0, 1.0));
        look::well(&p, well);
        let end = Rect::from_center_size(well.right_center() - vec2(13.0, 0.0), vec2(24.0, 24.0));
        if matches!(ink, Common::One(ink) if ink.is_none()) {
            let response = look::press(ui, well, &format!("Add a {}", label.to_lowercase()), None);
            if response.hovered() {
                p.rect_filled(well, 6.0, look::HOVER);
            }
            let at = well.left_center() + vec2(8.0, 0.0);
            look::text(&p, at, Align2::LEFT_CENTER, "None", TEXT, SIZE, MUTED);
            icon(&p, end.center(), "plus", 13.0, MUTED);
            look::focus(&p, &response, well, 6.0);
            if response.clicked() {
                let new = match stroke {
                    true => LINE,
                    false => colours::read(&self.fill).unwrap_or(LINE),
                };
                document.end_gesture();
                self.colour_it(document, &target, new, now);
                document.end_gesture();
            }
            return;
        }
        let rgb = match ink {
            Common::One(ink) => ink.rgb,
            Common::Mixed => None,
        };
        let name = format!("Choose the {}", label.to_lowercase());
        if self.square(ui, well, &name, rgb, &target) {
            self.turn_colour(target.clone(), well, document);
        }
        let new = self.chosen.is_empty();
        if !new {
            let name = format!("Take the {} away", label.to_lowercase());
            if look::tool(ui, end, "minus", &name, "", None).clicked() {
                document.end_gesture();
                self.set(document, target.what(), "none", now);
                document.end_gesture();
                return;
            }
        }
        let place = Rect::from_min_max(
            pos2(well.left() + 30.0, well.top()),
            pos2(end.left(), well.bottom()),
        );
        let hint = match ink {
            Common::Mixed => look::MIXED,
            _ => "Gradient",
        };
        let name = format!("{label} as text");
        if let Some((new, done)) = self.code(ui, place, &name, hint, rgb) {
            self.colour_it(document, &target, new, now);
            if done {
                document.end_gesture();
            }
        }
    }

    /// The dot of a colour at the left end of its field. True when it was pressed.
    pub(super) fn square(
        &self,
        ui: &Ui,
        well: Rect,
        name: &str,
        rgb: Option<[u8; 3]>,
        target: &Target,
    ) -> bool {
        let square = Rect::from_min_size(well.min, vec2(26.0, well.height()));
        let open = self.colour.as_ref().is_some_and(|c| c.target == *target);
        let response = look::press(ui, square, name, Some(open));
        swatch(ui.painter(), well, rgb);
        look::focus(ui.painter(), &response, square, 6.0);
        response.clicked()
    }

    /// The code of a colour, to type another one. Gives it, and whether it was the last word.
    pub(super) fn code(
        &mut self,
        ui: &mut Ui,
        place: Rect,
        name: &str,
        hint: &str,
        rgb: Option<[u8; 3]>,
    ) -> Option<([u8; 3], bool)> {
        let mine = self.typed.iter().position(|t| t.0 == name);
        let mine = mine.map(|n| self.typed.remove(n).1);
        let mut typed = mine.unwrap_or_else(|| rgb.map_or(String::new(), colours::hex));
        let edit = egui::TextEdit::singleline(&mut typed)
            .id(ui.scope_id().with(("code", name)))
            .font(FontSelection::FontId(look::font(TEXT, SIZE)))
            .text_color(BRIGHT)
            .hint_text(egui::RichText::new(hint).color(MUTED))
            .frame(egui::Frame::NONE)
            .char_limit(7)
            .align(Align2::LEFT_CENTER);
        let edit = ui.put(place, edit);
        edit.widget_info(|| WidgetInfo::labeled(egui::Role::TextInput, true, name));
        let read = colours::read(&typed);
        let mut new = None;
        if edit.changed() && typed.trim_start_matches('#').len() == 6 {
            new = read.map(|c| (c, false));
        }
        // Three digits are a colour too, but only when nothing follows them.
        if edit.lost_focus() {
            new = read.filter(|c| Some(*c) != rgb).map(|c| (c, true)).or(new);
        }
        if edit.has_focus() {
            if new.is_none() && read.is_some_and(|c| Some(c) != rgb) {
                clicks::unfinished(ui.ctx(), place);
            }
            self.typed.push((name.into(), typed));
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                ui.memory_mut(|m| m.surrender_focus(edit.id));
            }
        }
        new
    }

    /// The colours of the drawing, to take one.
    fn dot_rows(&mut self, ui: &mut Ui, r: Rect, y: &mut f32, document: &mut Document, now: f64) {
        let stroke = self
            .colour
            .as_ref()
            .is_some_and(|c| c.target == Target::Stroke);
        let common = match (&self.scene, self.chosen.is_empty()) {
            (Some(scene), false) => self.common(scene, stroke),
            _ => Common::One(Ink {
                rgb: colours::read(&self.fill),
                ..Ink::default()
            }),
        };
        let here = match common {
            Common::One(ink) => ink.rgb,
            Common::Mixed => None,
        };
        // In the column of the fields, as many as fit there.
        let left = r.left() + look::RIM + look::LABEL;
        let fit = (((r.right() - look::RIM - left) / 27.0) as usize).max(1);
        let all: Vec<Dot> = self.dots.iter().take(DOTS).cloned().collect();
        if all.is_empty() {
            return;
        }
        *y += 3.0;
        for line in all.chunks(fit) {
            for (n, dot) in line.iter().enumerate() {
                let at = pos2(left + 11.0 + 27.0 * n as f32, *y + 13.0);
                let hex = colours::hex(dot.rgb);
                let says = match &dot.name {
                    Some(name) => format!("{name}   {hex}"),
                    None => hex.clone(),
                };
                let name = format!("Take {says}");
                let response = palette::dot(ui, at, &name, dot.rgb, here == Some(dot.rgb));
                if response.on_hover_text(says).clicked() {
                    self.take(document, dot, stroke, now);
                }
            }
            *y += 28.0;
        }
    }

    /// Gives what is chosen a colour of the drawing, by its name if it has one.
    fn take(&mut self, document: &mut Document, dot: &Dot, stroke: bool, now: f64) {
        let hex = colours::hex(dot.rgb);
        document.end_gesture();
        let scene = self.scene.clone().filter(|_| !self.chosen.is_empty());
        if let Some(scene) = scene {
            let what = if stroke { "stroke" } else { "fill" };
            let leaves = self.leaves(&scene);
            let new = match &dot.name {
                Some(name) => edit::set_named(&document.drawing, &leaves, what, name, &hex),
                None => edit::set(&document.drawing, &leaves, what, &hex),
            };
            self.put(document, new, None, now);
        }
        if !stroke {
            self.fill = hex;
        }
        document.end_gesture();
    }

    /// What can be done with it, for who does not know the keys.
    #[allow(clippy::too_many_arguments)]
    fn doings(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        y: &mut f32,
        document: &mut Document,
        painter: &Painter,
        scene: &Scene,
        now: f64,
    ) {
        let p = ui.painter().clone();
        *y += 8.0;
        let [copy, delete] = [look::keys("Ctrl+D"), "Delete".to_string()];
        let held = self.chosen.iter().all(|i| scene.elements[*i].locked);
        let hold = if held {
            ("lock", "Unlock")
        } else {
            ("lock-open", "Lock")
        };
        let is_apart = |one: usize| {
            let e = &scene.elements[one];
            e.is_group() && e.words.is_none()
        };
        let one_group = matches!(self.chosen[..], [one] if is_apart(one));
        let [group, apart] = [look::keys("Ctrl+G"), look::keys("Ctrl+Shift+G")];
        let group = match one_group {
            true => ("ungroup", "Take the group apart", &apart[..]),
            false => ("group", "Group", &group[..]),
        };
        let tools = [
            group,
            ("bring-to-front", "To the front", "]"),
            ("send-to-back", "To the back", "["),
            ("copy", "Duplicate", &copy[..]),
            (hold.0, hold.1, ""),
            ("trash-2", "Delete", &delete[..]),
        ];
        for (n, (picture, name, key)) in tools.into_iter().enumerate() {
            let at = pos2(r.left() + look::RIM - 6.0 + 32.0 * n as f32, *y);
            let place = Rect::from_min_size(at, vec2(28.0, 28.0));
            if !look::tool(ui, place, picture, name, key, None).clicked() {
                continue;
            }
            match n {
                0 if one_group => self.ungroup(document, painter, now),
                0 => self.group(document, painter, now),
                1 => self.order(document, true, true, painter, now),
                2 => self.order(document, false, true, painter, now),
                3 => self.duplicate(document, painter, now),
                4 => {
                    document.end_gesture();
                    let new = edit::lock(&document.drawing, &self.chosen, !held);
                    self.put(document, new, None, now);
                    document.end_gesture();
                }
                _ => self.remove(document, now),
            }
        }
        if self.has_words() {
            let name = "Make plain shapes";
            let wide = look::button_width(&p, name, false);
            // Below the others, which leave no room for it in this column.
            *y += 32.0;
            let at = pos2(r.left() + look::RIM - 14.0, *y);
            let place = Rect::from_min_size(at, vec2(wide, 28.0));
            let says = "They look the same, but nobody can type them any more. For changing single letters";
            let button = look::button(ui, place, None, name, look::Weight::Quiet);
            if button.on_hover_text(says).clicked() {
                self.plain_shapes(document, now);
            }
        }
        *y += 28.0;
        look::section_ends(&p, r, y);
    }
}

impl Target {
    fn what(&self) -> &'static str {
        match self {
            Target::Stroke | Target::Stop(true, _) => "stroke",
            _ => "fill",
        }
    }
}

/// Whether its line has ends that are seen.
fn is_open(e: &Element) -> bool {
    use kurbo::PathEl::{ClosePath, MoveTo};
    let steps = e.path.elements();
    let ends = |i: usize| matches!(steps.get(i + 1), None | Some(MoveTo(_)));
    match &e.kind[..] {
        "line" | "polyline" => true,
        "path" => (0..steps.len()).any(|i| ends(i) && steps[i] != ClosePath),
        _ => false,
    }
}

/// The end of a wide line, and where its path ends in it.
fn paint_end(p: &egui::Painter, which: usize, cell: Rect, color: Color32) {
    let end = cell.center() + vec2(4.0, 0.0);
    let far = if which == 0 { 0.0 } else { 4.0 };
    let bar = Rect::from_min_max(end - vec2(13.0, 4.0), end + vec2(far, 4.0));
    let round = if which == 1 { 4 } else { 0 };
    let round = egui::CornerRadius {
        ne: round,
        se: round,
        ..Default::default()
    };
    p.rect_filled(bar, round, color.gamma_multiply(0.4));
    p.line_segment([end - vec2(13.0, 0.0), end], Stroke::new(1.5, color));
}

/// The corner of a wide line.
fn paint_corner(p: &egui::Painter, which: usize, cell: Rect, color: Color32) {
    let c = cell.center();
    let [long, wide] = [6.0, 4.0];
    let first = c - vec2(long, long);
    let across = Rect::from_min_max(first + vec2(wide, 0.0), c + vec2(long, wide - long));
    let down = Rect::from_min_max(first + vec2(0.0, wide), c + vec2(wide - long, long));
    let middle = Rect::from_min_size(first, vec2(wide, wide));
    p.rect_filled(across, 0.0, color);
    p.rect_filled(down, 0.0, color);
    match which {
        0 => _ = p.rect_filled(middle, 0.0, color),
        1 => {
            let round = egui::CornerRadius {
                nw: wide as u8,
                ..Default::default()
            };
            p.rect_filled(middle, round, color);
        }
        _ => {
            let all = [
                middle.right_top(),
                middle.right_bottom(),
                middle.left_bottom(),
            ];
            p.add(egui::Shape::convex_polygon(
                all.to_vec(),
                color,
                Stroke::NONE,
            ));
        }
    }
}

/// The small square of a colour at the left end of its field. Without one, a line across.
fn swatch(p: &egui::Painter, well: Rect, rgb: Option<[u8; 3]>) {
    let r = Rect::from_center_size(well.left_center() + vec2(14.0, 0.0), vec2(14.0, 14.0));
    let edge = Stroke::new(1.0, look::white(0.22));
    match rgb {
        Some([a, b, c]) => {
            p.rect(r, 4.0, Color32::from_rgb(a, b, c), edge, StrokeKind::Inside);
        }
        None => {
            p.rect_stroke(r, 4.0, edge, StrokeKind::Inside);
            p.line_segment(
                [
                    r.left_bottom() + vec2(3.0, -3.0),
                    r.right_top() + vec2(-3.0, 3.0),
                ],
                edge,
            );
        }
    }
}

/// Whoever goes through the numbers with the keyboard sees the one that is in hand.
fn follow_the_keyboard(ui: &Ui) {
    let id = ui.scope_id().with("focused");
    let now = ui.memory(|m| m.focused());
    let before = ui.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default(id), now));
    let Some(row) = now.filter(|_| now != before) else {
        return;
    };
    let seen = ui.clip_rect();
    if let Some(row) = ui.ctx().read_response(row) {
        // What lies outside for another reason, such as the chat below, shows itself there and is not one of these.
        let ours = !row.interact_rect.is_positive() || seen.contains_rect(row.interact_rect);
        let beside = seen.x_range().contains(row.rect.center().x);
        if ours && beside && !seen.contains_rect(row.rect) {
            look::into_view(ui, row.rect);
        }
    }
}
