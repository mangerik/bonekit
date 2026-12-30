//! How round the corners of a rectangle are: as a number at the right, and pulled on the stage.

use bonekit_core::points::Curve;
use bonekit_core::{Element, Scene, edit};
use eframe::egui::{self, Align2, Color32, Pos2, Stroke, Ui, pos2, vec2};
use kurbo::{Affine, BezPath, Point, Vec2};

use super::points::Sketch;
use super::{Drag, Draw, HANDLE, Picture, Tool, Way};
use crate::document::Document;
use crate::look::{self, ACCENT, MUTED, SIZE, TEXT};
use crate::paint::Painter;

/// Px of the window from a corner to its handle at least, so that it does not lie on the one that sizes.
const AWAY: f64 = 14.0;
/// Px that a side needs, so that the handles do not lie on each other.
const LEAST: f64 = 56.0;

/// Which way is out at each corner, clockwise from the one at the top left.
const OUT: [[f64; 2]; 4] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];

/// A pull at one of the handles.
pub struct Pull {
    pub one: usize,
    corner: usize,
    /// How far in from the corner the hand was at first, and how round it was then, as seen in the drawing.
    from: f64,
    was: f64,
    pub now: f64,
    sketch: Option<Sketch>,
}

/// How much wider and higher something is in the drawing than in its own coordinates.
pub(super) fn stretch(e: &Element) -> Vec2 {
    let [a, b, c, d, ..] = e.to().as_coeffs();
    Vec2::new(libm::hypot(a, b), libm::hypot(c, d))
}

/// How round the corners of a rectangle are in the drawing.
fn radius(e: &Element) -> Option<f64> {
    Some(e.round?[0].x * stretch(e).x)
}

/// The same for the numbers of the file, so that they are round and not oval also in something that was stretched.
fn in_file(e: &Element, radius: f64) -> Vec2 {
    let by = stretch(e);
    Vec2::new(radius / by.x.max(1e-9), radius / by.y.max(1e-9))
}

/// The most that fits.
fn most(e: &Element) -> f64 {
    let size = e.bounds.map_or(Vec2::ZERO, |b| b.size().to_vec2());
    let by = stretch(e);
    (size.x * by.x).min(size.y * by.y) / 2.0
}

impl Draw {
    /// The rectangle whose corners can be pulled on the stage.
    fn rounded(&self) -> Option<(usize, &Element)> {
        let [one] = self.chosen[..] else { return None };
        let e = self.scene.as_ref()?.elements.get(one)?;
        (self.tool == Tool::Select && e.round.is_some()).then_some((one, e))
    }

    /// Where the handles are, or none in something too small for them.
    pub(super) fn round_handles(&self, way: Way) -> Option<[Pos2; 4]> {
        let (_, e) = self.rounded()?;
        let r = e.bounds?;
        let by = stretch(e);
        let px = f64::from(way.scale);
        if (r.width() * by.x).min(r.height() * by.y) * px < LEAST {
            return None;
        }
        let round = match &self.drag {
            Some(Drag::Round(pull)) => pull.now,
            _ => radius(e)?,
        };
        let far = in_file(e, round.max(AWAY / px));
        let middle = r.center();
        Some(OUT.map(|[x, y]| {
            let half = Vec2::new(r.width() / 2.0, r.height() / 2.0);
            let at = middle + Vec2::new(x * (half.x - far.x), y * (half.y - far.y));
            way.at(e.to() * at)
        }))
    }

    /// The handle at this place of the window.
    pub(super) fn round_at(&self, at: Pos2, way: Way) -> Option<usize> {
        let all = self.round_handles(way)?;
        all.iter().position(|h| h.distance(at) <= HANDLE)
    }

    /// How far in from a corner a place is, as seen in the drawing.
    fn inward(e: &Element, corner: usize, at: Point) -> f64 {
        let Some(r) = e.bounds else { return 0.0 };
        let [x, y] = OUT[corner];
        let by = stretch(e);
        let from = e.to().inverse() * at - r.center();
        let x = (r.width() / 2.0 - from.x * x) * by.x;
        let y = (r.height() / 2.0 - from.y * y) * by.y;
        (x + y) / 2.0
    }

    pub(super) fn begin_round(
        &self,
        scene: &Scene,
        document: &Document,
        corner: usize,
        at: Point,
    ) -> Option<Drag> {
        let (one, e) = self.rounded()?;
        let was = radius(e)?;
        let by = self.moved_by.get(one).copied();
        Some(Drag::Round(Pull {
            one,
            corner,
            from: Draw::inward(e, corner, at),
            was,
            now: was,
            sketch: Sketch::of(document, scene, one, by.unwrap_or(Affine::IDENTITY)),
        }))
    }

    pub(super) fn pull_round(&mut self, at: Point, grain: f64) {
        let Some((_, e)) = self.rounded() else { return };
        let Some(Drag::Round(pull)) = &self.drag else {
            return;
        };
        let new = pull.was + Draw::inward(e, pull.corner, at) - pull.from;
        let new = ((new / grain).round() * grain).clamp(0.0, most(e));
        if let Some(Drag::Round(pull)) = &mut self.drag {
            pull.now = new;
        }
    }

    pub(super) fn round_goes(&mut self, document: &mut Document, pull: Pull, now: f64) {
        document.end_gesture();
        let one = self.scene.as_ref().and_then(|s| s.elements.get(pull.one));
        if let Some(e) = one.filter(|_| pull.now != pull.was) {
            let which = [(pull.one, in_file(e, pull.now))];
            self.put(document, edit::round(&document.drawing, &which), None, now);
        }
        document.end_gesture();
    }

    /// The whole drawing with the corners as they are pulled now.
    pub(super) fn round_picture(&self, painter: &Painter, document: &Document) -> Option<Picture> {
        let Some(Drag::Round(pull)) = &self.drag else {
            return None;
        };
        let (_, e) = self.rounded()?;
        // Without one, something around the shape changes how it looks.
        let Some(sketch) = &pull.sketch else {
            let which = [(pull.one, in_file(e, pull.now))];
            return self.whole_picture(painter, document, edit::round(&document.drawing, &which));
        };
        let which = [(sketch.one, in_file(e, pull.now))];
        let small = sketch.read(edit::round(&sketch.text, &which))?;
        self.with_sketch(painter, &small, sketch)
    }

    /// The edge of the rectangle while its corners are pulled.
    pub(super) fn round_edge(&self) -> Option<BezPath> {
        let Some(Drag::Round(pull)) = &self.drag else {
            return None;
        };
        let (_, e) = self.rounded()?;
        let curve = Curve::rectangle(e.bounds?, in_file(e, pull.now));
        Some(e.to() * curve.path())
    }

    /// The handles, while the pointer is over the shape or pulls at one.
    pub(super) fn paint_round(&self, ui: &Ui, p: &egui::Painter, way: Way) {
        let pulls = matches!(self.drag, Some(Drag::Round(_)));
        let Some(handles) = self.round_handles(way) else {
            return;
        };
        let over = ui.input(|i| i.pointer.hover_pos()).is_some_and(|at| {
            let e = self.rounded().map(|r| r.1);
            let r = e.and_then(|e| Some((e.to(), e.bounds?.inflate(1e-9, 1e-9))));
            r.is_some_and(|(to, r)| r.contains(to.inverse() * way.back(at)))
        });
        if !pulls && (!over || self.drag.is_some()) {
            return;
        }
        for at in handles {
            p.circle(at, 3.5, Color32::WHITE, Stroke::new(1.5, ACCENT));
        }
        if let Some(Drag::Round(pull)) = &self.drag {
            let says = format!("Radius {}", look::figure(pull.now, 1));
            super::tag(p, handles[pull.corner], &says);
        }
    }

    /// The number of what is chosen, if all of it has such corners.
    pub(super) fn corners_in_numbers(
        &mut self,
        ui: &mut Ui,
        r: egui::Rect,
        y: &mut f32,
        document: &mut Document,
        now: f64,
    ) {
        let Some(scene) = self.scene.clone() else {
            return;
        };
        let all = self.chosen.iter().map(|i| &scene.elements[*i]);
        let p = ui.painter().with_clip_rect(r);
        let values: Option<Vec<f64>> = match &self.drag {
            Some(Drag::Round(pull)) => Some(vec![pull.now]),
            _ => all.clone().map(radius).collect(),
        };
        let Some(values) = values else {
            // Other shapes with corners say why theirs stay as they are. A free form has too many ways to have some.
            if all.into_iter().all(|e| e.kind == "polygon") {
                let row = look::row(r, y);
                let place = look::beside(&p, row, "Corners");
                let at = pos2(place.left(), place.center().y) + vec2(8.0, 0.0);
                let says = "Only on rectangles";
                look::text(&p, at, Align2::LEFT_CENTER, says, TEXT, SIZE, MUTED);
            }
            return;
        };
        let row = look::row(r, y);
        let place = look::beside(&p, row, "Corners");
        let name = "How round the corners are";
        if let Some(new) = look::common(ui, place, name, "", &values, 1) {
            let of = |i: &usize| {
                let e = &scene.elements[*i];
                (*i, in_file(e, new.clamp(0.0, most(e))))
            };
            let which: Vec<_> = self.chosen.iter().map(of).collect();
            self.put(document, edit::round(&document.drawing, &which), None, now);
        }
    }
}
