//! How the editor looks: the colours and the letter of the demo page, and the few controls that everything is made of.

use std::sync::Arc;

use eframe::egui::epaint::text::VariationCoords;
use eframe::egui::{
    Align2, Color32, Context, DragValue, FontData, FontDefinitions, FontFamily, FontId, Mesh,
    Painter, Pos2, Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2,
    WidgetInfo, pos2, vec2,
};

pub const INK: Color32 = Color32::from_rgb(0x2b, 0x10, 0x26);
pub const DEEP: Color32 = Color32::from_rgb(0x4a, 0x2c, 0x42);
pub const BEDROCK: Color32 = Color32::from_rgb(0x38, 0x1c, 0x32);
pub const SOIL: Color32 = Color32::from_rgb(0x7c, 0x55, 0x58);
/// A joint, a key, or what is chosen, and nothing else.
pub const PIN: Color32 = Color32::from_rgb(0xff, 0xc5, 0x3d);
pub const SHEET: Color32 = Color32::from_rgb(0xf4, 0xfa, 0xf8);
/// Fields on a sheet.
pub const PALE: Color32 = Color32::from_rgb(0xdd, 0xec, 0xe9);
pub const SKY_TOP: Color32 = Color32::from_rgb(0x7f, 0xc3, 0xd0);
pub const SKY_LOW: Color32 = Color32::from_rgb(0xc4, 0xe5, 0xe3);
pub const SKY: Color32 = Color32::from_rgb(0xe3, 0xf3, 0xee);
pub const GRASS: Color32 = Color32::from_rgb(0x7f, 0xb8, 0x62);
pub const GRASS_LIGHT: Color32 = Color32::from_rgb(0xb9, 0xdb, 0x7c);
/// What somebody else has changed, and nothing else.
pub const NEWS: Color32 = Color32::from_rgb(0x4d, 0x7d, 0xff);
pub const HIT: Color32 = Color32::from_rgb(0xe8, 0x4c, 0x4c);
/// Text of less weight on dark ground.
pub const MIST: Color32 = Color32::from_rgb(0xe2, 0xcf, 0xda);

pub const TEXT: &str = "text";
pub const BOLD: &str = "bold";
pub const BLACK: &str = "black";

/// One variable font in three weights.
pub fn set_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::empty();
    for (name, weight) in [(TEXT, 650.0), (BOLD, 800.0), (BLACK, 900.0)] {
        let mut font = FontData::from_static(include_bytes!("../fonts/Nunito.ttf"));
        font.tweak.coords = VariationCoords::new([(*b"wght", weight)]);
        fonts.font_data.insert(name.into(), Arc::new(font));
        let family = FontFamily::Name(name.into());
        fonts.families.insert(family, vec![name.into()]);
    }
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts.families.insert(family, vec![TEXT.into()]);
    }
    ctx.set_fonts(fonts);
}

pub fn font(weight: &'static str, size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(weight.into()))
}

pub fn gradient(p: &Painter, r: Rect, stops: &[(f32, Color32)]) {
    let mut mesh = Mesh::default();
    for (i, (t, color)) in stops.iter().enumerate() {
        let y = r.top() + r.height() * t;
        band(
            &mut mesh,
            i,
            [pos2(r.left(), y), pos2(r.right(), y)],
            [*color; 2],
        );
    }
    p.add(Shape::mesh(mesh));
}

/// Adds the next pair of points to a strip of triangles.
pub fn band(mesh: &mut Mesh, i: usize, ends: [Pos2; 2], colors: [Color32; 2]) {
    mesh.colored_vertex(ends[0], colors[0]);
    mesh.colored_vertex(ends[1], colors[1]);
    if i > 0 {
        let n = 2 * i as u32;
        mesh.add_triangle(n - 2, n - 1, n);
        mesh.add_triangle(n - 1, n, n + 1);
    }
}

/// A joint or a key, as on the demo page: a round pin with an ink edge.
pub fn pin(p: &Painter, at: Pos2, r: f32, color: Color32) {
    p.circle_filled(at, r + 2.2, INK);
    p.circle_filled(at, r, color);
}

/// Where the keyboard is.
pub fn focus(p: &Painter, response: &Response, r: Rect, round: f32) {
    if response.has_focus() {
        p.rect_stroke(
            r.expand(4.0),
            round + 4.0,
            Stroke::new(3.0, SHEET),
            StrokeKind::Middle,
        );
        p.rect_stroke(
            r.expand(6.5),
            round + 6.5,
            Stroke::new(2.0, INK),
            StrokeKind::Middle,
        );
    }
}

/// Something to press, for the mouse, the keyboard and screen readers.
pub fn press(ui: &Ui, r: Rect, name: &str, chosen: Option<bool>) -> Response {
    press_in(ui, r, "", name, chosen)
}

/// The same for a name that may be in the window twice, in two different places.
fn press_in(ui: &Ui, r: Rect, place: &str, name: &str, chosen: Option<bool>) -> Response {
    let response = ui.interact(r, ui.scope_id().with((place, name)), Sense::click());
    say(response, name, chosen)
}

/// The same for something that can also be pulled.
pub fn press_and_drag(ui: &Ui, r: Rect, name: &str, chosen: Option<bool>) -> Response {
    let id = ui.scope_id().with(("", name));
    say(ui.interact(r, id, Sense::click_and_drag()), name, chosen)
}

fn say(response: Response, name: &str, chosen: Option<bool>) -> Response {
    response.widget_info(|| match chosen {
        Some(on) => WidgetInfo::selected(Role::Button, true, on, name),
        None => WidgetInfo::labeled(Role::Button, true, name),
    });
    response.on_hover_cursor(eframe::egui::CursorIcon::PointingHand)
}

/// A word on the sky that can be pressed. What is on has ink around it. Gives the response and its right edge.
pub fn word(ui: &Ui, at: Pos2, name: &str, size: f32, chosen: Option<bool>) -> (Response, Rect) {
    let p = ui.painter();
    let on = chosen == Some(true);
    let text = p.layout_no_wrap(name.into(), font(BLACK, size), INK);
    let r = Rect::from_min_size(at, text.size() + vec2(24.0, 12.0));
    let response = press(ui, r, name, chosen);
    if on {
        p.rect_filled(r, 14.0, INK);
    } else if response.hovered() {
        p.rect_filled(r, 14.0, INK.gamma_multiply(0.14));
    }
    focus(p, &response, r, 14.0);
    let color = if on { PIN } else { INK };
    p.galley_with_override_text_color(r.min + vec2(12.0, 6.0), text, color);
    (response, r)
}

/// A word on the dark side. Gives the response and its right edge.
pub fn quiet_word(ui: &Ui, at: Pos2, name: &str, chosen: Option<bool>) -> (Response, Rect) {
    let p = ui.painter();
    let text = p.layout_no_wrap(name.into(), font(BOLD, 14.0), MIST);
    let r = Rect::from_min_size(at, text.size() + vec2(16.0, 8.0));
    let response = press(ui, r, name, chosen);
    let light = if response.hovered() { 0.3 } else { 0.14 };
    p.rect_filled(r, 9.0, MIST.gamma_multiply(light));
    focus(p, &response, r, 9.0);
    let color = if chosen == Some(true) {
        PIN
    } else {
        Color32::WHITE
    };
    p.galley_with_override_text_color(r.min + vec2(8.0, 4.0), text, color);
    (response, r)
}

/// A button on a card.
pub fn button(ui: &Ui, r: Rect, name: &str, strong: bool) -> bool {
    let response = press_in(ui, r, "card", name, None);
    let p = ui.painter();
    let (fill, color) = if strong { (INK, SHEET) } else { (PALE, INK) };
    let light = if response.hovered() { 0.12 } else { 0.0 };
    p.rect_filled(r, 12.0, fill.lerp_to_gamma(SKY_TOP, light));
    text(
        p,
        r.center(),
        Align2::CENTER_CENTER,
        name,
        BOLD,
        16.0,
        color,
    );
    focus(p, &response, r, 12.0);
    response.clicked()
}

/// A number that can be typed or dragged. `name` stands before it.
pub fn number(ui: &mut Ui, row: Rect, name: &str, value: &mut f64, decimals: usize) -> Response {
    let left = row.left_center();
    text(
        ui.painter(),
        left,
        Align2::LEFT_CENTER,
        name,
        TEXT,
        15.5,
        INK,
    );
    let r = row.with_min_x(row.right() - 90.0);
    ui.painter().rect_filled(r, 9.0, PALE);
    let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt(name));
    let style = inside.style_mut();
    style.override_font_id = Some(font(BOLD, 16.0));
    style.spacing.button_padding = vec2(8.0, 4.0);
    style.visuals.override_text_color = Some(INK);
    style.visuals.text_cursor.stroke.color = INK;
    style.visuals.selection.bg_fill = PIN.gamma_multiply(0.7);
    style.visuals.extreme_bg_color = PALE;
    let widgets = &mut style.visuals.widgets;
    for state in [
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
    ] {
        state.weak_bg_fill = Color32::TRANSPARENT;
        state.bg_fill = Color32::TRANSPARENT;
        state.bg_stroke = Stroke::NONE;
        state.expansion = 0.0;
    }
    let speed = if decimals == 2 { 0.01 } else { 1.0 };
    let field = DragValue::new(value).speed(speed).max_decimals(decimals);
    let response = inside.add_sized(r.size(), field);
    response.widget_info(|| {
        let mut info = WidgetInfo::drag_value(true, *value);
        info.label = Some(name.into());
        info
    });
    focus(ui.painter(), &response, r, 9.0);
    response
}

/// A small label over the stage.
pub fn tag(p: &Painter, at: Pos2, anchor: Align2, s: &str) {
    label(p, at, anchor, s, INK, PIN);
}

fn label(p: &Painter, at: Pos2, anchor: Align2, s: &str, ground: Color32, color: Color32) {
    let text = p.layout_no_wrap(s.into(), font(BLACK, 15.0), color);
    let r = anchor.anchor_size(at, text.size() + vec2(18.0, 8.0));
    p.rect_filled(r, 10.0, ground);
    p.galley(r.min + vec2(9.0, 4.0), text, color);
}

/// A ring around something that somebody else has changed, with its name if there is room for names.
pub fn news(p: &Painter, at: Pos2, name: Option<&str>) {
    p.circle_stroke(at, 15.0, Stroke::new(7.5, SHEET));
    p.circle_stroke(at, 15.0, Stroke::new(4.0, NEWS));
    if let Some(name) = name {
        label(
            p,
            at + vec2(22.0, 0.0),
            Align2::LEFT_CENTER,
            name,
            NEWS,
            Color32::WHITE,
        );
    }
}

/// A card over the sky.
pub fn card(p: &Painter, r: Rect) {
    p.rect_filled(r.translate(vec2(0.0, 5.0)), 18.0, INK.gamma_multiply(0.27));
    p.rect(r, 18.0, SHEET, Stroke::new(3.0, INK), StrokeKind::Inside);
}

pub fn text(
    p: &Painter,
    at: Pos2,
    anchor: Align2,
    s: &str,
    weight: &'static str,
    size: f32,
    color: Color32,
) -> Rect {
    p.text(at, anchor, s, font(weight, size), color)
}

/// All of a picture.
pub fn whole() -> Rect {
    Rect::from_min_size(Pos2::ZERO, Vec2::splat(1.0))
}
