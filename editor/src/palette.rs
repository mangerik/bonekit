//! The colours of a drawing on the stage: a dot for each, and a card to choose another one, with undo.

use eframe::egui::{
    self, Color32, Key, Mesh, Pos2, Rect, Response, Sense, Stroke, StrokeKind, TextEdit, Ui,
    UiBuilder, WidgetInfo, pos2, vec2,
};

use crate::colours::{self, Colour};
use crate::document::Document;
use crate::look::{self, BRIGHT, EDGE, MEDIUM, MUTED, SIZE, SMALL, TEXT};

/// The colours of the finished components, so that one's own go with them.
const USUAL: [[u8; 3]; 7] = [
    [0xF0, 0x4A, 0x1D],
    [0x63, 0x5B, 0xFF],
    [0x0B, 0x9D, 0x6C],
    [0xE8, 0x35, 0x6D],
    [0x85, 0x8A, 0x94],
    [0x17, 0x18, 0x1B],
    [0xFF, 0xFF, 0xFF],
];
/// Px from the edge of the stage to the dots, how wide their bar is, and from there to the card.
const LEFT: f32 = 14.0;
const BAR: f32 = 36.0;
const BESIDE: f32 = 8.0;
/// Px from one dot to the next one.
const STEP: f32 = 28.0;
pub const CARD: egui::Vec2 = vec2(228.0, 264.0);
const FIELD: egui::Vec2 = vec2(200.0, 124.0);

/// The colour that is being chosen.
struct Open {
    /// What it was called when it was opened: on its way it may look like another one, and is still this one alone.
    colour: Colour,
    chooser: Chooser,
}

/// The card on which one colour is chosen.
pub struct Chooser {
    /// Whose colour it is.
    pub name: String,
    /// What a change of it does, in a few words.
    pub about: String,
    /// Hue, saturation and value from 0 to 1. Grey and black have no hue of their own, so it is kept here.
    hsv: [f32; 3],
    typed: String,
}

#[derive(Default)]
pub struct Palette {
    open: Option<Open>,
}

fn rgb([h, s, v]: [f32; 3]) -> [u8; 3] {
    [5.0, 3.0, 1.0].map(|n| {
        let k = (n + h * 6.0) % 6.0;
        let part = v - v * s * k.min(4.0 - k).clamp(0.0, 1.0);
        (part * 255.0).round() as u8
    })
}

fn hsv(rgb: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = rgb.map(|n| f32::from(n) / 255.0);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let wide = most - least;
    let hue = match wide {
        0.0 => 0.0,
        _ if most == r => ((g - b) / wide).rem_euclid(6.0),
        _ if most == g => (b - r) / wide + 2.0,
        _ => (r - g) / wide + 4.0,
    };
    [hue / 6.0, if most > 0.0 { wide / most } else { 0.0 }, most]
}

/// A colour that makes a calm gradient with this one: a little further round the circle of colours. Grey has no place on
/// it, so that gets darker, or lighter if it is dark.
pub fn next_to(one: [u8; 3]) -> [u8; 3] {
    let [h, s, v] = hsv(one);
    if s < 0.12 {
        return rgb([h, s, if v > 0.4 { v - 0.25 } else { v + 0.3 }]);
    }
    rgb([(h + 0.07) % 1.0, s * 0.92, v])
}

fn color([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// A dot, with a rim so that white and black are seen on every ground.
pub fn dot(ui: &Ui, at: Pos2, name: &str, rgb: [u8; 3], on: bool) -> Response {
    let r = Rect::from_center_size(at, vec2(24.0, 24.0));
    let response = look::press_in(ui, r, "colour", name, Some(on));
    let p = ui.painter();
    p.circle(at, 8.0, color(rgb), Stroke::new(1.0, look::white(0.28)));
    if on || response.hovered() {
        p.circle_stroke(at, 11.0, Stroke::new(1.5, if on { BRIGHT } else { MUTED }));
    }
    look::focus(p, &response, r, 12.0);
    response
}

impl Palette {
    /// How many px of the stage, from its left edge, the open card takes. The rim of the sheet keeps the rest of the way.
    pub fn covers(&self) -> f32 {
        match self.open {
            Some(_) => LEFT + BAR + BESIDE + CARD.x - 40.0,
            None => 0.0,
        }
    }

    /// At the left edge of the stage, below `top`. The drawing can be tried while a colour is chosen.
    pub fn ui(&mut self, ui: &mut Ui, sky: Rect, top: f32, drawing: Rect, document: &mut Document) {
        let all = colours::all(&document.drawing);
        if all.is_empty() || !document.is_folder() {
            self.open = None;
            return;
        }
        let original = document.original_colours();
        let rows = all.len() + usize::from(!original.is_empty());
        let size = vec2(BAR, 8.0 + STEP * rows as f32);
        let bar = Rect::from_min_size(pos2(sky.left() + LEFT, top), size);
        ui.interact(bar, ui.scope_id().with("colours"), Sense::click_and_drag());
        look::float(&ui.painter().with_clip_rect(sky), bar);
        let mut pressed = false;
        for (i, colour) in all.iter().enumerate() {
            let at = pos2(bar.center().x, bar.top() + 4.0 + STEP * (i as f32 + 0.5));
            let is = |o: &Open| o.colour.keys.iter().any(|k| colour.keys.contains(k));
            let on = self.open.as_ref().is_some_and(is);
            let name = format!("Colour {}", colour.name());
            let response = dot(ui, at, &name, colour.rgb, on);
            pressed |= response.clicked();
            if response
                .on_hover_text(format!("{}   {}", colour.name(), colours::hex(colour.rgb)))
                .clicked()
            {
                self.open = (!on).then(|| Open {
                    colour: colour.clone(),
                    chooser: Chooser::new(colour.name(), "in drawing.svg".into(), colour.rgb),
                });
            }
        }
        if !original.is_empty() {
            let at = pos2(bar.center().x, bar.bottom() - 4.0 - STEP * 0.5);
            let r = Rect::from_center_size(at, vec2(STEP, STEP));
            let name = "Back to the original colours";
            if look::tool(ui, r, "rotate-ccw", name, "", None).clicked() {
                document.end_gesture();
                document.paint(&original);
                document.end_gesture();
                self.open = None;
            }
        }
        let Some(open) = &mut self.open else { return };
        // Undo, an agent or another program may have changed it, or taken it away.
        let Some(now) = all
            .iter()
            .find(|c| c.keys.iter().any(|k| open.colour.keys.contains(k)))
        else {
            self.open = None;
            return;
        };
        open.chooser.follow(now.rgb);
        let low = (sky.bottom() - CARD.y - 14.0).max(sky.top());
        let corner = pos2(bar.right() + BESIDE, bar.top().min(low));
        let card = Rect::from_min_size(corner, CARD);
        let away = ui.input(|i| {
            let at = i.pointer.interact_pos();
            let own = [card, bar, drawing];
            i.pointer.any_pressed() && at.is_some_and(|at| !own.iter().any(|r| r.contains(at)))
        });
        let escape = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        if (away && !pressed) || escape {
            document.end_gesture();
            self.open = None;
            return;
        }
        if let Some(new) = open.chooser.card(ui, card) {
            let values: Vec<_> = open
                .colour
                .keys
                .iter()
                .map(|k| (k.clone(), colours::hex(new)))
                .collect();
            document.paint(&values);
        }
        // One pull is one step to undo.
        if !ui.input(|i| i.pointer.any_down()) {
            document.end_gesture();
        }
    }
}

impl Chooser {
    pub fn new(name: String, about: String, now: [u8; 3]) -> Chooser {
        Chooser {
            name,
            about,
            hsv: hsv(now),
            typed: colours::hex(now),
        }
    }

    /// Somebody else may have changed the colour.
    pub fn follow(&mut self, now: [u8; 3]) {
        if now != rgb(self.hsv) {
            self.hsv = hsv(now);
            self.typed = colours::hex(now);
        }
    }

    /// Gives the colour when it was changed.
    pub fn card(&mut self, ui: &mut Ui, card: Rect) -> Option<[u8; 3]> {
        let p = ui.painter().clone();
        ui.interact(
            card,
            ui.scope_id().with("colour card"),
            Sense::click_and_drag(),
        );
        look::float(&p, card);
        let left = card.left() + 14.0;
        let at = pos2(left, card.top() + 18.0);
        look::text(
            &p,
            at,
            egui::Align2::LEFT_CENTER,
            &self.name,
            MEDIUM,
            SIZE,
            BRIGHT,
        );
        let before = self.hsv;
        let mut new = None;

        // Across it gets stronger, and down it gets darker.
        let field = Rect::from_min_size(pos2(left, card.top() + 36.0), FIELD);
        let pure = color(rgb([self.hsv[0], 1.0, 1.0]));
        for corners in [
            [Color32::WHITE, pure, pure, Color32::WHITE],
            [
                Color32::TRANSPARENT,
                Color32::TRANSPARENT,
                Color32::BLACK,
                Color32::BLACK,
            ],
        ] {
            p.add(sheet(field, corners));
        }
        if let Some(at) = pulled(ui, field, "Strength and brightness") {
            self.hsv[1] = at.x;
            self.hsv[2] = 1.0 - at.y;
        }
        let line = Rect::from_min_size(field.left_bottom() + vec2(0.0, 12.0), vec2(FIELD.x, 12.0));
        for n in 0..6 {
            let x = |n: usize| line.left() + line.width() * n as f32 / 6.0;
            let part = Rect::from_x_y_ranges(x(n)..=x(n + 1), line.y_range());
            let [a, b] = [n, n + 1].map(|n| color(rgb([n as f32 / 6.0, 1.0, 1.0])));
            p.add(sheet(part, [a, b, b, a]));
        }
        if let Some(at) = pulled(ui, line, "Hue") {
            // At the very end it would be the first one again, and the handle would jump.
            self.hsv[0] = at.x.min(0.999);
        }
        let handle = |at: Pos2, fill| {
            p.circle(at, 6.0, fill, Stroke::new(2.0, Color32::WHITE));
            p.circle_stroke(at, 7.5, Stroke::new(1.0, Color32::from_black_alpha(90)));
        };
        let at = field.min + vec2(self.hsv[1], 1.0 - self.hsv[2]) * FIELD;
        handle(at, color(rgb(self.hsv)));
        let at = pos2(line.left() + self.hsv[0] * line.width(), line.center().y);
        handle(at, color(rgb([self.hsv[0], 1.0, 1.0])));
        if self.hsv != before {
            new = Some(rgb(self.hsv));
        }

        let y = line.bottom() + 24.0;
        for (i, one) in USUAL.into_iter().enumerate() {
            let at = pos2(left + 10.0 + i as f32 * 30.0, y);
            let same = one == rgb(self.hsv);
            if dot(ui, at, &format!("Take {}", colours::hex(one)), one, same).clicked() {
                self.hsv = hsv(one);
                new = Some(one);
            }
        }
        let place = Rect::from_min_size(pos2(left, y + 18.0), vec2(92.0, look::BUTTON));
        p.rect(
            place,
            6.0,
            look::FIELD,
            Stroke::new(1.0, EDGE),
            StrokeKind::Inside,
        );
        let inner = place.shrink2(vec2(8.0, 6.0));
        let mut inside = ui.new_child(UiBuilder::new().max_rect(inner).id_salt("hex"));
        let edit = TextEdit::singleline(&mut self.typed)
            .frame(egui::Frame::NONE)
            .font(look::font(TEXT, SIZE))
            .desired_width(inner.width())
            .char_limit(7);
        let edit = inside.add(edit);
        edit.widget_info(|| WidgetInfo::labeled(egui::Role::TextInput, true, "Colour as text"));
        if edit.changed()
            && let Some(typed) = colours::read(&self.typed)
        {
            self.hsv = hsv(typed);
            new = Some(typed);
        } else if new.is_some() || (!edit.has_focus() && colours::read(&self.typed).is_none()) {
            self.typed = colours::hex(new.unwrap_or(rgb(self.hsv)));
        }
        let at = place.right_center() + vec2(10.0, 0.0);
        look::text(
            &p,
            at,
            egui::Align2::LEFT_CENTER,
            &self.about,
            TEXT,
            SMALL,
            MUTED,
        );
        new
    }
}

/// Four corners with a colour each, from the upper left one around.
fn sheet(r: Rect, corners: [Color32; 4]) -> Mesh {
    let mut mesh = Mesh::default();
    let places = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
    ];
    for (at, color) in places.into_iter().zip(corners) {
        mesh.colored_vertex(at, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    mesh
}

/// Where in it the pointer pulls, from 0 to 1.
fn pulled(ui: &Ui, r: Rect, name: &str) -> Option<egui::Vec2> {
    let id = ui.scope_id().with(name);
    let response = ui.interact(r.expand(4.0), id, Sense::drag());
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Slider, true, name));
    let at = response.interact_pointer_pos()?;
    let part = (at - r.min) / r.size();
    let held = response.is_pointer_button_down_on();
    held.then(|| part.clamp(egui::Vec2::ZERO, egui::Vec2::splat(1.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_colour_comes_back_from_its_hue() {
        for n in 0..4096_u32 {
            let one = [n >> 8, n >> 4 & 15, n & 15].map(|n| n as u8 * 17);
            assert_eq!(rgb(hsv(one)), one);
        }
        for one in USUAL {
            assert_eq!(rgb(hsv(one)), one);
        }
    }
}
