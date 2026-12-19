//! How the editor looks: graphite panels with one dark pixel between them, one letter, one set of icons, and the few
//! controls that everything is made of.

use std::sync::Arc;

use eframe::egui::epaint::text::VariationCoords;
use eframe::egui::{
    Align2, Color32, Context, CornerRadius, CursorIcon, DragValue, FontData, FontDefinitions,
    FontFamily, FontId, Mesh, Painter, Pos2, Rect, Response, Role, Sense, Shape, Stroke,
    StrokeKind, Ui, UiBuilder, Vec2, Visuals, WidgetInfo, pos2, vec2,
};

use crate::icons::icon;

/// Behind the stage.
pub const WELL: Color32 = Color32::from_rgb(0x17, 0x18, 0x1b);
pub const PANEL: Color32 = Color32::from_rgb(0x22, 0x23, 0x27);
pub const HEAD: Color32 = Color32::from_rgb(0x29, 0x2a, 0x2f);
/// What can be pressed, and what is on in a row of choices.
pub const RAISED: Color32 = Color32::from_rgb(0x30, 0x32, 0x38);
pub const FIELD: Color32 = Color32::from_rgb(0x19, 0x1a, 0x1d);
pub const LINE: Color32 = Color32::from_rgb(0x35, 0x37, 0x3d);
/// Around what is raised.
pub const EDGE: Color32 = Color32::from_rgb(0x3d, 0x40, 0x47);
/// Between two panels, and between two rows.
pub const GAP: Color32 = Color32::from_rgb(0x0f, 0x10, 0x12);
pub const ROW: Color32 = Color32::from_rgb(0x1c, 0x1d, 0x20);

pub const BRIGHT: Color32 = Color32::from_rgb(0xe6, 0xe7, 0xea);
pub const SOFT: Color32 = Color32::from_rgb(0xa4, 0xa7, 0xaf);
pub const FAINT: Color32 = Color32::from_rgb(0x7d, 0x81, 0x8b);

/// What is chosen, a key in hand, the second in view, and the one button that matters most. Nothing else.
pub const GOLD: Color32 = Color32::from_rgb(0xf4, 0xb6, 0x3f);
/// Behind a chosen row.
pub const GOLDEN: Color32 = Color32::from_rgb(0x3b, 0x32, 0x1c);
pub const ON_GOLD: Color32 = Color32::from_rgb(0x22, 0x18, 0x03);
/// What another program has changed, and nothing else.
pub const NEWS: Color32 = Color32::from_rgb(0x6f, 0xa8, 0xff);
pub const HIT: Color32 = Color32::from_rgb(0xff, 0x6f, 0x61);
pub const NEXT: Color32 = Color32::from_rgb(0x4f, 0xd0, 0xc4);
pub const GOOD: Color32 = Color32::from_rgb(0x5f, 0xd3, 0xa6);

/// The plain stage, its ground, and the dark edge of everything that is drawn over a character.
pub const SHEET: Color32 = Color32::from_rgb(0xe9, 0xee, 0xf2);
pub const GROUND: Color32 = Color32::from_rgb(0x5c, 0x6f, 0x86);
pub const INK: Color32 = Color32::from_rgb(0x1b, 0x10, 0x14);

pub const TEXT: &str = "text";
pub const MEDIUM: &str = "medium";
pub const BOLD: &str = "bold";

/// One variable font in three weights, and how the few ready-made things look: lists that scroll and the words that
/// appear beside the pointer.
pub fn set_style(ctx: &Context) {
    let mut fonts = FontDefinitions::empty();
    for (name, weight) in [(TEXT, 400.0), (MEDIUM, 500.0), (BOLD, 600.0)] {
        let mut font = FontData::from_static(include_bytes!("../fonts/IBMPlexSans.ttf"));
        font.tweak.coords = VariationCoords::new([(*b"wght", weight)]);
        fonts.font_data.insert(name.into(), Arc::new(font));
        let family = FontFamily::Name(name.into());
        fonts.families.insert(family, vec![name.into()]);
    }
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts.families.insert(family, vec![TEXT.into()]);
    }
    ctx.set_fonts(fonts);
    ctx.all_styles_mut(|style| {
        let mut look = Visuals::dark();
        look.window_fill = GAP;
        look.window_stroke = Stroke::new(1.0, EDGE);
        look.menu_corner_radius = CornerRadius::same(6);
        look.override_text_color = Some(BRIGHT);
        look.extreme_bg_color = FIELD;
        style.visuals = look;
        style.override_font_id = Some(font(TEXT, 12.0));
        style.spacing.scroll.bar_width = 6.0;
    });
}

pub fn font(weight: &'static str, size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(weight.into()))
}

pub fn gradient(p: &Painter, r: Rect, stops: &[(f32, Color32)]) {
    let mut mesh = Mesh::default();
    for (i, (t, color)) in stops.iter().enumerate() {
        let y = r.top() + r.height() * t;
        mesh.colored_vertex(pos2(r.left(), y), *color);
        mesh.colored_vertex(pos2(r.right(), y), *color);
        if i > 0 {
            let n = 2 * i as u32;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n, n + 1);
        }
    }
    p.add(Shape::mesh(mesh));
}

/// A joint over the character: a dot with a dark edge.
pub fn pin(p: &Painter, at: Pos2, r: f32, color: Color32) {
    p.circle_filled(at, r + 1.4, INK);
    p.circle_filled(at, r, color);
}

/// A line over the character, with a dark edge on both sides.
pub fn bone(p: &Painter, ends: [Pos2; 2], width: f32, color: Color32) {
    p.line_segment(ends, Stroke::new(width + 2.8, INK.gamma_multiply(0.75)));
    p.line_segment(ends, Stroke::new(width, color));
}

/// A key of the timeline.
pub fn key(p: &Painter, at: Pos2, half: f32, fill: Color32, edge: Stroke) {
    let ways = [vec2(0.0, -half), vec2(half, 0.0), vec2(0.0, half)];
    let corners = [ways[0], ways[1], ways[2], -ways[1]].map(|w| at + w);
    p.add(Shape::convex_polygon(corners.to_vec(), fill, edge));
}

/// Where the keyboard is.
pub fn focus(p: &Painter, response: &Response, r: Rect, round: f32) {
    if response.has_focus() {
        let edge = Stroke::new(1.5, BRIGHT);
        p.rect_stroke(r, round, edge, StrokeKind::Inside);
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
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// An icon that can be pressed. Its name, and its key if it has one, appear beside the pointer.
pub fn tool(
    ui: &Ui,
    r: Rect,
    picture: &str,
    name: &str,
    key: &str,
    chosen: Option<bool>,
) -> Response {
    let response = press(ui, r, name, chosen);
    let p = ui.painter();
    let on = chosen == Some(true);
    if on || response.hovered() {
        p.rect_filled(r, 6.0, if on { GOLDEN } else { RAISED });
    }
    let color = match (on, response.hovered()) {
        (true, _) => GOLD,
        (_, true) => BRIGHT,
        _ => SOFT,
    };
    icon(p, r.center(), picture, 15.0, color);
    focus(p, &response, r, 6.0);
    let words = match key {
        "" => name.to_string(),
        key => format!("{name}   {key}"),
    };
    response.on_hover_text(words)
}

/// An icon for something that cannot be done right now.
pub fn idle_tool(p: &Painter, r: Rect, picture: &str) {
    icon(p, r.center(), picture, 15.0, LINE);
}

/// How wide a button with this name has to be.
pub fn button_width(p: &Painter, name: &str, picture: bool) -> f32 {
    let text = p.layout_no_wrap(name.into(), font(BOLD, 12.0), BRIGHT);
    text.size().x.ceil() + if picture { 42.0 } else { 20.0 }
}

/// A button with words. The strong one is gold.
pub fn button(ui: &Ui, r: Rect, picture: Option<&str>, name: &str, strong: bool) -> Response {
    let response = press_in(ui, r, "button", name, None);
    let p = ui.painter();
    let light = if response.hovered() { 0.14 } else { 0.0 };
    let (fill, color, weight) = match strong {
        true => (GOLD, ON_GOLD, BOLD),
        false => (RAISED, BRIGHT, TEXT),
    };
    p.rect_filled(r, 6.0, fill.lerp_to_gamma(Color32::WHITE, light));
    if !strong {
        p.rect_stroke(r, 6.0, Stroke::new(1.0, EDGE), StrokeKind::Inside);
    }
    let p = p.with_clip_rect(p.clip_rect().intersect(r));
    let words = p.layout_no_wrap(name.into(), font(weight, 12.0), color);
    let wide = words.size().x + if picture.is_some() { 22.0 } else { 0.0 };
    let mut at = r.center() - vec2(wide, words.size().y) / 2.0;
    if let Some(picture) = picture {
        icon(&p, pos2(at.x + 7.5, r.center().y), picture, 15.0, color);
        at.x += 22.0;
    }
    p.galley(at, words, color);
    focus(&p, &response, r, 6.0);
    response
}

/// The title of a panel, on a strip of its own. Gives the place right of the words.
pub fn title(p: &Painter, r: Rect, picture: Option<&str>, name: &str, about: &str) -> Pos2 {
    p.rect_filled(r, 0.0, HEAD);
    let mut x = r.left() + 10.0;
    if let Some(picture) = picture {
        icon(p, pos2(x + 7.0, r.center().y), picture, 14.0, GOLD);
        x += 20.0;
    }
    let at = pos2(x, r.center().y);
    let end = text(p, at, Align2::LEFT_CENTER, name, MEDIUM, 12.0, BRIGHT);
    let at = pos2(end.right() + 6.0, r.center().y);
    text(p, at, Align2::LEFT_CENTER, about, TEXT, 12.0, FAINT).right_center()
}

/// The heading of a group that can be folded. Closed ones say how much is in them. True when it was pressed.
pub fn fold(ui: &Ui, r: Rect, title: &str, count: usize, open: bool) -> bool {
    let response = press(ui, r, &format!("{title}, {count}"), Some(open));
    let p = ui.painter();
    let color = if response.hovered() { BRIGHT } else { FAINT };
    let picture = if open {
        "chevron-down"
    } else {
        "chevron-right"
    };
    let y = r.center().y;
    icon(p, pos2(r.left() + 14.0, y), picture, 12.0, color);
    let at = pos2(r.left() + 24.0, y);
    text(p, at, Align2::LEFT_CENTER, title, TEXT, 11.0, color);
    if !open {
        let at = pos2(r.right() - 12.0, y);
        let count = count.to_string();
        text(p, at, Align2::RIGHT_CENTER, &count, TEXT, 11.0, FAINT);
    }
    focus(p, &response, r, 0.0);
    response.clicked()
}

/// The ground of something to type in, or of something that only looks like it.
pub fn well(p: &Painter, r: Rect) {
    p.rect(r, 5.0, FIELD, Stroke::new(1.0, LINE), StrokeKind::Inside);
}

/// A number that can be typed or dragged. `name` stands before it and `unit` at its end.
pub fn number(
    ui: &mut Ui,
    row: Rect,
    name: &str,
    unit: &str,
    value: &mut f64,
    decimals: usize,
) -> Response {
    let p = ui.painter().clone();
    let left = row.left_center();
    text(&p, left, Align2::LEFT_CENTER, name, TEXT, 12.0, SOFT);
    let r = row.with_min_x(row.left() + 104.0);
    well(&p, r);
    let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt(name));
    let style = inside.style_mut();
    style.override_font_id = Some(font(TEXT, 12.0));
    style.spacing.button_padding = vec2(8.0, 2.0);
    style.visuals.override_text_color = Some(BRIGHT);
    style.visuals.text_cursor.stroke.color = GOLD;
    style.visuals.selection.bg_fill = GOLD.gamma_multiply(0.35);
    style.visuals.extreme_bg_color = Color32::TRANSPARENT;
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
    if !response.has_focus() {
        // The field stands in the middle by itself, and numbers below each other are read from the left.
        well(&p, r);
        let at = r.left_center() + vec2(8.0, 0.0);
        let shown = figure(*value, decimals);
        text(&p, at, Align2::LEFT_CENTER, &shown, TEXT, 12.0, BRIGHT);
    }
    let at = r.right_center() - vec2(8.0, 0.0);
    text(&p, at, Align2::RIGHT_CENTER, unit, TEXT, 11.0, FAINT);
    if response.has_focus() || response.hovered() || response.dragged() {
        let edge = if response.hovered() && !response.has_focus() {
            Stroke::new(1.0, EDGE)
        } else {
            Stroke::new(1.5, GOLD)
        };
        p.rect_stroke(r, 5.0, edge, StrokeKind::Inside);
    }
    response
}

/// A number as people write it, with the minus that belongs to figures.
pub fn figure(value: f64, decimals: usize) -> String {
    let grain = 10f64.powi(decimals as i32);
    // Adding 0 makes 0 of -0.
    let value = (value * grain).round() / grain + 0.0;
    format!("{value}").replace('-', "−")
}

/// A small label over the stage.
pub fn tag(p: &Painter, at: Pos2, anchor: Align2, s: &str) {
    let edge = Stroke::new(1.0, GOLD);
    label(p, at, anchor, s, Color32::from_rgb(0x16, 0x17, 0x1a), edge);
}

fn label(p: &Painter, at: Pos2, anchor: Align2, s: &str, ground: Color32, edge: Stroke) {
    let text = p.layout_no_wrap(s.into(), font(BOLD, 12.0), Color32::WHITE);
    let r = anchor.anchor_size(at, text.size() + vec2(14.0, 6.0));
    p.rect(r, 4.0, ground, edge, StrokeKind::Inside);
    p.galley(r.min + vec2(7.0, 3.0), text, Color32::WHITE);
}

/// A ring around something that another program has changed, with its name if there is room for names.
pub fn news(p: &Painter, at: Pos2, name: Option<&str>) {
    p.circle_stroke(at, 12.0, Stroke::new(4.5, INK.gamma_multiply(0.75)));
    p.circle_stroke(at, 12.0, Stroke::new(2.0, NEWS));
    if let Some(name) = name {
        let at = at + vec2(18.0, 0.0);
        let ground = Color32::from_rgb(0x1f, 0x3f, 0x78);
        let edge = Stroke::new(1.0, NEWS);
        label(p, at, Align2::LEFT_CENTER, name, ground, edge);
    }
}

/// Something that floats over the stage or asks a question.
pub fn float(p: &Painter, r: Rect) {
    for (grow, strength) in [(1.0, 0.25), (4.0, 0.12), (9.0, 0.07)] {
        let shade = r.translate(vec2(0.0, 4.0)).expand(grow);
        p.rect_filled(shade, 8.0 + grow, Color32::BLACK.gamma_multiply(strength));
    }
    p.rect(r, 8.0, HEAD, Stroke::new(1.0, EDGE), StrokeKind::Inside);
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

/// The sign of the program, as in its icon: two joints and a bone.
pub fn sign(p: &Painter, r: Rect) {
    let k = r.width() / 22.0;
    p.rect_filled(r, 6.0 * k, GOLD);
    let half = vec2(3.6, -3.6) * k;
    let ends = [r.center() - half, r.center() + half];
    p.line_segment(ends, Stroke::new(1.8 * k, ON_GOLD));
    for at in ends {
        p.circle_filled(at, 2.5 * k, ON_GOLD);
        p.circle_filled(at, 0.9 * k, GOLD);
    }
}

/// All of a picture.
pub fn whole() -> Rect {
    Rect::from_min_size(Pos2::ZERO, Vec2::splat(1.0))
}

/// How a key is written on this system.
pub fn keys(name: &str) -> String {
    match cfg!(target_os = "macos") {
        true => name.replace("Ctrl", "Cmd"),
        false => name.into(),
    }
}
