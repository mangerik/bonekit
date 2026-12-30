//! A gradient under the hand: its colours in a bar at the right, and its two ends on the stage.

use bonekit_core::edit::{self, Gradient, Shade};
use bonekit_core::{Ink, Scene};
use eframe::egui::{
    self, Color32, EventFilter, Key, Mesh, Modifiers, Pos2, Rect, Sense, Shape, Stroke, StrokeKind,
    Ui, pos2, vec2,
};
use kurbo::{Affine, Point, Shape as _, Vec2};

use super::design::{Common, Target};
use super::points::Sketch;
use super::{Drag, Draw, HANDLE, Picture, Tool, Way};
use crate::colours;
use crate::document::Document;
use crate::look::{self, ACCENT};
use crate::paint::Painter;
use crate::palette;

/// So much of the way along the bar a stop goes with one press of an arrow key.
const STEP: f64 = 0.01;
/// How wide the handle of a stop is.
const CHIP: f32 = 16.0;

pub const KINDS: [&str; 3] = ["Flat", "Straight", "Round"];

/// A pull at one end.
pub struct Pull {
    pub one: usize,
    stroke: bool,
    end: usize,
    from: Point,
    was: [Point; 2],
    now: [Point; 2],
    round: bool,
    sketch: Option<Sketch>,
}

pub fn rgb(color: [f64; 4]) -> [u8; 3] {
    [0, 1, 2].map(|i| (color[i] * 255.0).round() as u8)
}

fn color32(color: [f64; 4]) -> Color32 {
    let [r, g, b, a] = color.map(|x| (x * 255.0).round() as u8);
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

fn what(stroke: bool) -> &'static str {
    if stroke { "stroke" } else { "fill" }
}

/// How long a straight one has to be at this angle to run over all of a box.
fn cover(size: kurbo::Size, way: Vec2) -> f64 {
    let way = way / way.hypot().max(1e-9);
    (size.width * way.x).abs() + (size.height * way.y).abs()
}

/// The same gradient at another angle. It goes round its middle, and covers as much of the shape as before.
fn turned([a, b]: [Point; 2], size: kurbo::Size, degrees: f64) -> [Point; 2] {
    let was = b - a;
    let angle = degrees.to_radians();
    let way = Vec2::new(libm::cos(angle), libm::sin(angle));
    let long = was.hypot() * cover(size, way) / cover(size, was).max(1e-9);
    let middle = a.midpoint(b);
    [middle - way * long / 2.0, middle + way * long / 2.0]
}

impl Draw {
    /// The one shape whose gradient has its ends on the stage.
    pub fn shaded(&self) -> Option<(usize, bool, &Gradient)> {
        let [one] = self.chosen[..] else { return None };
        let e = self.scene.as_ref()?.elements.get(one)?;
        if self.tool != Tool::Select || self.ends().is_some() {
            return None;
        }
        let of = |stroke: bool| {
            let ink = if stroke { &e.stroke } else { &e.fill };
            Some((one, stroke, ink.gradient.as_ref()?))
        };
        // Of two, the one whose colours were in hand last.
        of(self.on_stroke).or_else(|| of(!self.on_stroke))
    }

    /// Where the ends are, and where their handles are: beside another handle that is there already.
    fn shade_handles(&self, way: Way) -> Option<([Pos2; 2], [Pos2; 2])> {
        let (_, _, gradient) = self.shaded()?;
        let ends = match &self.drag {
            Some(Drag::Shade(pull)) => pull.now,
            _ => gradient.ends,
        };
        let ends = ends.map(|e| way.at(e));
        let hold = self.hold()?;
        let mut taken: Vec<Pos2> = hold.handles(way).map(|h| h.1).collect();
        taken.push(hold.stalk(way)[1]);
        taken.extend(self.round_handles(way).into_iter().flatten());
        let along = ends[1] - ends[0];
        let along = along / along.length().max(1e-3);
        let pulled = match &self.drag {
            Some(Drag::Shade(pull)) => Some(pull.end),
            _ => None,
        };
        let beside = |n: usize| {
            let by = if n == 0 { along } else { -along };
            let mut all = (0..5).map(|k| ends[n] + by * (HANDLE * 2.5 * k as f32));
            // The one in the hand stays there.
            let free = |at: &Pos2| {
                pulled == Some(n) || taken.iter().all(|t| t.distance(*at) > HANDLE * 2.0)
            };
            all.find(free).unwrap_or(ends[n])
        };
        Some((ends, [beside(0), beside(1)]))
    }

    pub(super) fn shade_at(&self, at: Pos2, way: Way) -> Option<usize> {
        let (_, shown) = self.shade_handles(way)?;
        // The far end lies on top.
        (0..2).rev().find(|n| shown[*n].distance(at) <= HANDLE)
    }

    pub(super) fn begin_shade(
        &self,
        scene: &Scene,
        document: &Document,
        end: usize,
        at: Point,
    ) -> Option<Drag> {
        let (one, stroke, gradient) = self.shaded()?;
        let by = self.moved_by.get(one).copied();
        Some(Drag::Shade(Pull {
            one,
            stroke,
            end,
            from: at,
            was: gradient.ends,
            now: gradient.ends,
            round: gradient.round,
            sketch: Sketch::of(document, scene, one, by.unwrap_or(Affine::IDENTITY)),
        }))
    }

    /// With Shift the line between the ends goes straight or halfway between.
    pub(super) fn pull_shade(&mut self, at: Point, grain: f64, shift: bool) {
        let Some(Drag::Shade(pull)) = &mut self.drag else {
            return;
        };
        let [end, other] = [pull.end, 1 - pull.end];
        let mut new = pull.was[end] + (at - pull.from);
        if shift && !(pull.round && end == 0) {
            let by = new - pull.was[other];
            let step = std::f64::consts::FRAC_PI_4;
            let angle = (libm::atan2(by.y, by.x) / step).round() * step;
            let way = Vec2::new(libm::cos(angle), libm::sin(angle));
            new = pull.was[other] + way * by.dot(way);
        }
        let to = |x: f64| (x / grain).round() * grain;
        let new = Point::new(to(new.x), to(new.y));
        let mut ends = pull.was;
        ends[end] = new;
        // The middle of a round one takes its edge along.
        if pull.round && end == 0 {
            ends[1] = pull.was[1] + (new - pull.was[0]);
        }
        if (ends[1] - ends[0]).hypot() > 2.0 * grain {
            pull.now = ends;
        }
    }

    fn shade_of(&self, pull: &Pull, text: &str, one: usize) -> Result<String, String> {
        let by = self.moved_by.get(pull.one).copied().unwrap_or_default();
        let new = Shade {
            round: pull.round,
            stops: None,
            ends: Some(pull.now.map(|e| by.inverse() * e)),
        };
        edit::shade(text, &[one], what(pull.stroke), &new)
    }

    pub(super) fn shade_goes(&mut self, document: &mut Document, pull: Pull, now: f64) {
        document.end_gesture();
        if pull.now != pull.was {
            let new = self.shade_of(&pull, &document.drawing, pull.one);
            self.put(document, new, None, now);
        }
        document.end_gesture();
    }

    /// The whole drawing with the gradient as it is pulled now.
    pub(super) fn shade_picture(&self, painter: &Painter, document: &Document) -> Option<Picture> {
        let Some(Drag::Shade(pull)) = &self.drag else {
            return None;
        };
        let Some(sketch) = &pull.sketch else {
            let new = self.shade_of(pull, &document.drawing, pull.one);
            return self.whole_picture(painter, document, new);
        };
        let small = sketch.read(self.shade_of(pull, &sketch.text, sketch.one))?;
        self.with_sketch(painter, &small, sketch)
    }

    pub(super) fn paint_shade(&self, p: &egui::Painter, way: Way) {
        let free = matches!(self.drag, None | Some(Drag::Shade(_)));
        let Some((_, _, gradient)) = self.shaded().filter(|_| free) else {
            return;
        };
        let Some((ends, shown)) = self.shade_handles(way) else {
            return;
        };
        p.line_segment(ends, Stroke::new(3.5, Color32::from_black_alpha(128)));
        p.line_segment(ends, Stroke::new(1.5, Color32::WHITE));
        let last = gradient.stops.len() - 1;
        for (at, stop) in shown.into_iter().zip([0, last]) {
            let [r, g, b] = rgb(gradient.stops[stop].1);
            p.circle_filled(at, 9.0, Color32::from_black_alpha(90));
            p.circle(
                at,
                7.0,
                Color32::from_rgb(r, g, b),
                Stroke::new(2.0, Color32::WHITE),
            );
        }
        if let Some(Drag::Shade(pull)) = &self.drag {
            let by = pull.now[1] - pull.now[0];
            let says = match pull.round {
                true => format!("Radius {}", look::figure(by.hypot(), 1)),
                false => format!("{}°", look::figure(libm::atan2(by.y, by.x).to_degrees(), 0)),
            };
            super::tag(p, shown[pull.end], &says);
        }
    }

    /// Which of the kinds it is, or none while the shapes have different ones.
    pub(super) fn kind_of(ink: &Common) -> Option<usize> {
        match ink {
            Common::One(Ink {
                gradient: Some(gradient),
                ..
            }) => Some(1 + usize::from(gradient.round)),
            Common::One(ink) if ink.rgb.is_some() => Some(0),
            _ => None,
        }
    }

    /// Makes a gradient of a colour, or one colour of a gradient.
    pub(super) fn turn_kind(
        &mut self,
        document: &mut Document,
        stroke: bool,
        kind: usize,
        now: f64,
    ) {
        let Some(scene) = self.scene.clone() else {
            return;
        };
        let leaves = self.leaves(&scene);
        let ink = |i: &usize| match stroke {
            true => &scene.elements[*i].stroke,
            false => &scene.elements[*i].fill,
        };
        // Of several with different colours, the first one that has any.
        let had = leaves.iter().map(ink).find_map(|i| i.gradient.as_ref());
        let color = leaves.iter().map(ink).find_map(|i| i.rgb);
        let color = had.map(|g| rgb(g.stops[0].1)).or(color);
        let color = color.or(colours::read(&self.fill)).unwrap_or([0; 3]);
        let text = &document.drawing;
        let new = if kind == 0 {
            edit::flat(text, &leaves, what(stroke), &colours::hex(color))
        } else {
            let of = |c: [u8; 3]| {
                let [r, g, b] = c.map(|x| f64::from(x) / 255.0);
                [r, g, b, 1.0]
            };
            let fresh = [(0.0, of(color)), (1.0, of(palette::next_to(color)))];
            let new = Shade {
                round: kind == 2,
                stops: Some(had.map_or(&fresh[..], |g| &g.stops)),
                ends: None,
            };
            edit::shade(text, &leaves, what(stroke), &new)
        };
        self.take_stop(stroke, 0);
        self.colour = None;
        document.end_gesture();
        self.put(document, new, None, now);
        document.end_gesture();
    }

    pub fn gradient(&self, stroke: bool) -> Option<Gradient> {
        let scene = self.scene.as_ref().filter(|_| !self.chosen.is_empty())?;
        match self.common(scene, stroke) {
            Common::One(ink) => ink.gradient,
            Common::Mixed => None,
        }
    }

    pub(super) fn set_stops(
        &mut self,
        document: &mut Document,
        stroke: bool,
        round: bool,
        stops: &[(f64, [f64; 4])],
        now: f64,
    ) {
        let Some(scene) = self.scene.clone() else {
            return;
        };
        let new = Shade {
            round,
            stops: Some(stops),
            ends: None,
        };
        let new = edit::shade(&document.drawing, &self.leaves(&scene), what(stroke), &new);
        self.put(document, new, None, now);
    }

    /// Gives one colour of the gradient another one, as clear as it was.
    pub(super) fn set_stop(
        &mut self,
        document: &mut Document,
        stroke: bool,
        n: usize,
        new: [u8; 3],
        now: f64,
    ) {
        let Some(mut gradient) = self.gradient(stroke) else {
            return;
        };
        if let Some(stop) = gradient.stops.get_mut(n) {
            for (old, new) in stop.1.iter_mut().zip(new) {
                *old = f64::from(new) / 255.0;
            }
            self.set_stops(document, stroke, gradient.round, &gradient.stops, now);
        }
    }

    /// Which colour of the gradient is in hand.
    pub(super) fn stop(&self, stroke: bool, gradient: &Gradient) -> usize {
        self.stops[usize::from(stroke)].min(gradient.stops.len() - 1)
    }

    fn take_stop(&mut self, stroke: bool, n: usize) {
        self.stops[usize::from(stroke)] = n;
        self.on_stroke = stroke;
    }

    /// The arrow keys, Delete and Escape, while a stop of the bar has the keyboard. All others do what they always do.
    pub(super) fn stop_keys(&mut self, ui: &Ui, document: &mut Document, now: f64) -> bool {
        let Some(stroke) = self.stop_held else {
            return false;
        };
        let Some(gradient) = self.gradient(stroke) else {
            return false;
        };
        let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        let [left, right] = [Key::ArrowLeft, Key::ArrowRight].map(pressed);
        if left || right {
            let by = if left { -STEP } else { STEP };
            let to = gradient.stops[self.stop(stroke, &gradient)].0 + by;
            self.move_stop(document, stroke, &gradient, to, now);
        }
        // Both are caught here: they would take the shape away.
        let [delete, back] = [Key::Delete, Key::Backspace].map(pressed);
        if delete || back {
            self.drop_stop(document, stroke, &gradient, now);
        }
        // Escape lets go of the stop, and the next one of the shape.
        left || right || delete || back || pressed(Key::Escape)
    }

    /// Between its neighbours: the order of the colours stays.
    fn move_stop(
        &mut self,
        document: &mut Document,
        stroke: bool,
        gradient: &Gradient,
        to: f64,
        now: f64,
    ) {
        let mut stops = gradient.stops.clone();
        let n = self.stop(stroke, gradient);
        let low = if n > 0 { stops[n - 1].0 } else { 0.0 };
        let high = stops.get(n + 1).map_or(1.0, |s| s.0);
        let to = ((to / STEP).round() * STEP).clamp(low, high.max(low));
        if to != stops[n].0 {
            stops[n].0 = to;
            self.set_stops(document, stroke, gradient.round, &stops, now);
        }
    }

    fn drop_stop(&mut self, document: &mut Document, stroke: bool, gradient: &Gradient, now: f64) {
        if gradient.stops.len() < 3 {
            return self.say("A gradient needs two colours. Flat makes it one", now);
        }
        let mut stops = gradient.stops.clone();
        let n = self.stop(stroke, gradient);
        stops.remove(n);
        self.colour = None;
        document.end_gesture();
        self.set_stops(document, stroke, gradient.round, &stops, now);
        document.end_gesture();
        self.take_stop(stroke, n.saturating_sub(1));
    }

    /// The bar with the colours, a row for those at the ends and for the one in hand, and the angle.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn shade_rows(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        y: &mut f32,
        document: &mut Document,
        stroke: bool,
        gradient: &Gradient,
        now: f64,
    ) {
        let last = gradient.stops.len() - 1;
        let whose = if stroke { " of the stroke" } else { "" };
        self.bar(ui, r, y, document, stroke, gradient, now);
        let picked = Some(self.stop(stroke, gradient)).filter(|n| 0 < *n && *n < last);
        let rows = [(0, "From"), (picked.unwrap_or(0), "Between"), (last, "To")];
        for (n, label) in rows {
            if n != 0 || label == "From" {
                self.stop_row(
                    ui,
                    look::row(r, y),
                    document,
                    stroke,
                    gradient,
                    n,
                    label,
                    now,
                );
            }
        }
        if let Some(n) = picked {
            let row = look::row(r, y);
            let place = look::beside(&ui.painter().clone(), row, "At");
            let end =
                Rect::from_center_size(place.right_center() - vec2(13.0, 0.0), vec2(24.0, 24.0));
            let field = place.with_max_x(end.left() - 4.0);
            let at = [gradient.stops[n].0 * 100.0];
            if let Some(new) = look::common(
                ui,
                field,
                &format!("Place of the colour{whose}"),
                "%",
                &at,
                0,
            ) {
                self.move_stop(document, stroke, gradient, new / 100.0, now);
            }
            if look::tool(
                ui,
                end,
                "minus",
                &format!("Take this colour away{whose}"),
                "",
                None,
            )
            .clicked()
            {
                self.drop_stop(document, stroke, gradient, now);
            }
        }
        let leaves = self.scene.as_ref().map(|s| self.leaves(s));
        // The angle is that of one shape, also if it is alone in its group.
        if let (Some([one]), false) = (leaves.as_deref(), gradient.round) {
            let one = *one;
            let by = gradient.ends[1] - gradient.ends[0];
            let row = look::row(r, y);
            let mut angle = libm::atan2(by.y, by.x).to_degrees();
            if look::number(
                ui,
                row,
                "Angle",
                &format!("Angle of the gradient{whose}"),
                "°",
                &mut angle,
                0,
            )
            .changed()
            {
                let e = self.scene.as_ref().and_then(|s| s.elements.get(one));
                let size = e.map(|e| match e.bounds.filter(|_| e.words.is_some()) {
                    Some(r) => e.to().transform_rect_bbox(r).size(),
                    None => e.path.bounding_box().size(),
                });
                let size = size.unwrap_or_default();
                let back = self
                    .moved_by
                    .get(one)
                    .copied()
                    .unwrap_or_default()
                    .inverse();
                let new = Shade {
                    round: false,
                    stops: None,
                    ends: Some(turned(gradient.ends, size, angle).map(|e| back * e)),
                };
                let new = edit::shade(&document.drawing, &[one], what(stroke), &new);
                self.put(document, new, None, now);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn bar(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        y: &mut f32,
        document: &mut Document,
        stroke: bool,
        gradient: &Gradient,
        now: f64,
    ) {
        let p = ui.painter().clone();
        let row = Rect::from_min_size(pos2(r.left(), *y), vec2(r.width(), 26.0));
        let bar = row.shrink2(vec2(look::RIM, 4.0));
        *y += 34.0;
        let id = ui.scope_id().with(("bar", stroke));
        let ground = ui.interact(bar, id, Sense::click());
        let whose = if stroke { " of the stroke" } else { "" };
        let add = format!("Add a colour{}", if stroke { " to the stroke" } else { "" });
        ground.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &add));
        // What is seen through lies on a pattern of squares.
        if gradient.stops.iter().any(|s| s.1[3] < 1.0) {
            p.rect_filled(bar, 3.0, Color32::from_gray(150));
            let side = bar.height() / 2.0;
            for n in 0..(bar.width() / side) as usize {
                let at = bar.min + vec2(n as f32, (n % 2) as f32) * side;
                p.rect_filled(
                    Rect::from_min_size(at, vec2(side, side)),
                    0.0,
                    Color32::from_gray(210),
                );
            }
        }
        let track = bar.x_range().shrink(CHIP / 2.0);
        let x = |place: f64| track.min + track.span() * place as f32;
        let mut mesh = Mesh::default();
        let mut stops = vec![(bar.left(), gradient.stops[0].1)];
        stops.extend(gradient.stops.iter().map(|s| (x(s.0), s.1)));
        stops.push((bar.right(), gradient.stops[gradient.stops.len() - 1].1));
        for (n, (x, color)) in stops.iter().enumerate() {
            for y in [bar.top(), bar.bottom()] {
                mesh.colored_vertex(pos2(*x, y), color32(*color));
            }
            if n > 0 {
                let at = n as u32 * 2;
                mesh.add_triangle(at - 2, at - 1, at);
                mesh.add_triangle(at - 1, at, at + 1);
            }
        }
        p.add(Shape::mesh(mesh));
        p.rect_stroke(
            bar,
            0.0,
            Stroke::new(1.0, look::white(0.15)),
            StrokeKind::Inside,
        );
        look::focus(&p, &ground, bar.expand(2.0), 3.0);

        let mut held = None;
        let mut moved = None;
        let count = gradient.stops.len();
        for (n, (place, color)) in gradient.stops.iter().enumerate() {
            let chip = Rect::from_center_size(pos2(x(*place), bar.center().y), vec2(CHIP, 24.0));
            let name = format!("Colour {} of {count}{whose}", n + 1);
            let response =
                look::press_and_drag(ui, chip, &name, Some(self.stop(stroke, gradient) == n));
            let [a, b, c] = rgb(*color);
            let edge = if self.stop(stroke, gradient) == n {
                ACCENT
            } else {
                Color32::from_black_alpha(140)
            };
            p.rect_filled(chip.expand(1.5), 6.5, edge);
            let white = Stroke::new(2.0, Color32::WHITE);
            p.rect(
                chip,
                5.0,
                Color32::from_rgb(a, b, c),
                white,
                StrokeKind::Inside,
            );
            look::focus(&p, &response, chip.expand(3.0), 7.0);
            if response.clicked() || response.drag_started() {
                self.take_stop(stroke, n);
                response.request_focus();
            }
            if response.dragged()
                && let Some(at) = response.interact_pointer_pos()
            {
                moved = Some(f64::from((at.x - track.min) / track.span()));
            }
            if response.has_focus() {
                self.take_stop(stroke, n);
                held = Some(stroke);
                let keep = EventFilter {
                    horizontal_arrows: true,
                    ..EventFilter::default()
                };
                ui.memory_mut(|m| m.set_focus_lock_filter(response.id, keep));
            }
            if response.drag_stopped() {
                document.end_gesture();
            }
        }
        if held.is_some() || self.stop_held == Some(stroke) {
            self.stop_held = held;
        }
        if let Some(to) = moved {
            self.move_stop(document, stroke, gradient, to, now);
        } else if ground.clicked() {
            // By the keyboard it comes where the most room is.
            let places: Vec<f64> = gradient.stops.iter().map(|s| s.0).collect();
            let gaps = places.windows(2).map(|w| (w[0] + w[1]) / 2.0);
            let widest = gaps.zip(places.windows(2)).max_by(|a, b| {
                let wide = |w: &[f64]| w[1] - w[0];
                wide(a.1).total_cmp(&wide(b.1))
            });
            let at = match ground.interact_pointer_pos() {
                Some(at) => f64::from((at.x - track.min) / track.span()),
                None => widest.map_or(0.5, |w| w.0),
            };
            let at = (at.clamp(0.0, 1.0) / STEP).round() * STEP;
            let n = places.iter().filter(|p| **p <= at).count();
            let mut stops = gradient.stops.clone();
            stops.insert(n, (at, gradient.at(at)));
            document.end_gesture();
            self.set_stops(document, stroke, gradient.round, &stops, now);
            document.end_gesture();
            self.take_stop(stroke, n);
        }
        ground.on_hover_text("Press to add a colour here");
    }

    /// One colour of the gradient: its dot, its code, and how much of it is seen.
    #[allow(clippy::too_many_arguments)]
    fn stop_row(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        document: &mut Document,
        stroke: bool,
        gradient: &Gradient,
        n: usize,
        label: &str,
        now: f64,
    ) {
        let p = ui.painter().clone();
        look::beside(&p, row, label);
        let (_, color) = gradient.stops[n];
        let well = row.with_min_x(row.left() + look::LABEL);
        let well = well.shrink2(vec2(0.0, 1.0));
        let part = well.with_min_x(well.right() - 62.0);
        look::well(&p, well);
        // Two lines, one below the other, may both have a gradient.
        let whose = if stroke { " of the stroke" } else { "" };
        let target = Target::Stop(stroke, n);
        let name = format!("Choose the colour {label}{whose}");
        if self.square(ui, well, &name, Some(rgb(color)), &target) {
            self.take_stop(stroke, n);
            self.turn_colour(target, well, document);
        }
        let place = Rect::from_min_max(well.min + vec2(30.0, 0.0), part.left_bottom());
        let name = format!("{label}{whose} as text");
        if let Some((new, done)) = self.code(ui, place, &name, "", Some(rgb(color))) {
            self.set_stop(document, stroke, n, new, now);
            if done {
                document.end_gesture();
            }
        }
        let name = format!("Opacity of {label}{whose}");
        if let Some(seen) = look::common(ui, part, &name, "%", &[color[3] * 100.0], 0) {
            let mut stops = gradient.stops.clone();
            stops[n].1[3] = seen.clamp(0.0, 100.0).round() / 100.0;
            self.set_stops(document, stroke, gradient.round, &stops, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_turns_round_its_middle_and_covers_the_shape_as_before() {
        let size = kurbo::Size::new(200.0, 60.0);
        let flat = [Point::new(0.0, 30.0), Point::new(200.0, 30.0)];
        let [a, b] = turned(flat, size, 90.0);
        assert!((a - Point::new(100.0, 0.0)).hypot() < 1e-9, "{a:?}");
        assert!((b - Point::new(100.0, 60.0)).hypot() < 1e-9, "{b:?}");
        let back = turned([a, b], size, 0.0);
        assert!((back[0] - flat[0]).hypot() < 1e-9 && (back[1] - flat[1]).hypot() < 1e-9);
    }
}
