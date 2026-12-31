//! How the editor looks: neutral dark regions with one hairline between them, one letter, one set of icons, and the few
//! controls that everything is made of.

use std::sync::Arc;

use eframe::egui::epaint::text::VariationCoords;
use eframe::egui::epaint::{FontColorTransferFunction, RectShape};
use eframe::egui::scroll_area::ScrollAreaOutput;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    Align2, Color32, Context, CornerRadius, CursorIcon, DragValue, FontData, FontDefinitions,
    FontFamily, FontId, Key, Mesh, Painter, Pos2, Rangef, Rect, Response, Role, ScrollArea, Sense,
    Shadow, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, Visuals, WidgetInfo, pos2, vec2,
};

use crate::clicks::Clicks;
pub use crate::icons::icon_full as icon_of;
use crate::icons::{self, icon, icon_full};

/// Behind the stage.
pub const WELL: Color32 = Color32::from_rgb(0x0e, 0x0e, 0x0f);
pub const PANEL: Color32 = Color32::from_rgb(0x15, 0x15, 0x16);
/// The chat, over the full height at the right.
pub const DOCK: Color32 = Color32::from_rgb(0x13, 0x13, 0x14);
/// What lies over something else: a card, a bubble, a floating bar.
pub const RAISED: Color32 = Color32::from_rgb(0x1c, 0x1c, 0x1e);
/// Where something is typed. It has no outline.
pub const FIELD: Color32 = Color32::from_rgb(0x1e, 0x1e, 0x21);
/// Under the pointer, and behind a chosen row.
pub const HOVER: Color32 = Color32::from_rgb(0x23, 0x23, 0x26);
/// The one that is on in a row of choices, and the quiet button.
pub const CHOSEN: Color32 = Color32::from_rgb(0x2c, 0x2c, 0x30);
/// Where that one is lit from above, and the quiet button under the pointer.
pub const LIT: Color32 = Color32::from_rgb(0x36, 0x36, 0x3a);
/// Between two regions.
pub const LINE: Color32 = white(0.065);
/// Around what floats.
pub const EDGE: Color32 = white(0.11);

pub const BRIGHT: Color32 = Color32::from_rgb(0xed, 0xed, 0xee);
pub const SOFT: Color32 = Color32::from_rgb(0xa6, 0xa6, 0xab);
pub const MUTED: Color32 = Color32::from_rgb(0x74, 0x74, 0x7a);
/// What cannot be pressed now, and signs that only repeat what a word says.
pub const FAINT: Color32 = Color32::from_rgb(0x4c, 0x4c, 0x52);
/// On the one light button.
pub const ON_LIGHT: Color32 = Color32::from_rgb(0x11, 0x11, 0x13);

/// The one accent: the button that matters most, what is on, and the outline of what is chosen. White on it has 5.1 : 1.
pub const ACCENT: Color32 = Color32::from_rgb(0xc5, 0x41, 0x1f);
pub const ON_ACCENT: Color32 = Color32::WHITE;
/// The same under the pointer, and while it is pressed.
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0xcf, 0x48, 0x24);
pub const ACCENT_PRESSED: Color32 = Color32::from_rgb(0xa8, 0x36, 0x18);
/// The same for words, icons and thin lines on a dark ground, where the accent itself has only 3.6 : 1. This has at least
/// 4.5 : 1 on every ground here.
pub const ACCENT_LIGHT: Color32 = Color32::from_rgb(0xf2, 0x7c, 0x4e);
/// A dark ground for words in that lighter step.
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0x2a, 0x16, 0x10);
/// What another program has changed, and nothing else.
pub const NEWS: Color32 = Color32::from_rgb(0x73, 0xa7, 0xff);
/// When and where an attack hits, and what is wrong.
pub const HIT: Color32 = Color32::from_rgb(0xe8, 0x69, 0x5c);
/// When the next strike may be asked for: beside the red, and no colour of its own.
pub const NEXT: Color32 = Color32::from_rgb(0x8a, 0x8a, 0x90);
/// A small dot for what is fine.
pub const GOOD: Color32 = Color32::from_rgb(0x5f, 0xbf, 0x8a);
/// Something that waits for somebody.
pub const WAITS: Color32 = Color32::from_rgb(0xe8, 0xb3, 0x4b);

/// The plain stage, its ground, and the dark edge of everything that is drawn over a character.
pub const SHEET: Color32 = Color32::from_rgb(0xe9, 0xee, 0xf2);
/// The dark page under what is drawn for one.
pub const PAGE: Color32 = Color32::from_rgb(0x17, 0x18, 0x1b);
/// `--button` of components/drawn.css.
pub const BUTTON_OF_A_PAGE: Color32 = Color32::from_rgb(0x63, 0x5B, 0xFF);
pub const GROUND: Color32 = Color32::from_rgb(0x5c, 0x6f, 0x86);
pub const INK: Color32 = Color32::from_rgb(0x12, 0x1c, 0x1f);

/// Everything is written in this size, but for headings of groups and small notes.
pub const SIZE: f32 = 12.5;
pub const SMALL: f32 = 11.5;
/// The title of a page: of the characters, and of each part of the settings.
pub const TITLE: f32 = 20.0;
/// How high a row of a list is, a row of the timeline and a field, and a button.
pub const ROW: f32 = 28.0;
pub const LANE: f32 = 26.0;
pub const BUTTON: f32 = 28.0;
/// The button that a whole page or card leads to.
pub const LARGE: f32 = 38.0;
/// A card that holds a group of choices: its corners, and what is free at its sides. A tile in it has rounder corners
/// than a button.
pub const CARD: f32 = 20.0;
pub const PAD: f32 = 16.0;
pub const TILE: f32 = 12.0;

/// White that lets through what is behind it.
pub const fn white(part: f32) -> Color32 {
    let n = (part * 255.0 + 0.5) as u8;
    Color32::from_rgba_premultiplied(n, n, n, n)
}

pub const TEXT: &str = "text";
pub const MEDIUM: &str = "medium";
pub const BOLD: &str = "bold";

/// One variable font in three weights, how the few ready-made things look: lists that scroll and the words that appear
/// beside the pointer, and what counts as a click.
pub fn set_style(ctx: &Context) {
    let mut fonts = FontDefinitions::empty();
    for (name, weight) in [(TEXT, 400.0), (MEDIUM, 500.0), (BOLD, 600.0)] {
        let mut font = FontData::from_static(include_bytes!("../fonts/Inter.ttf"));
        font.tweak.coords = VariationCoords::new([(*b"wght", weight)]);
        fonts.font_data.insert(name.into(), Arc::new(font));
        let family = FontFamily::Name(name.into());
        fonts.families.insert(family, vec![name.into()]);
    }
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts.families.insert(family, vec![TEXT.into()]);
    }
    ctx.set_fonts(fonts);
    // A press counts as a click however long it is held, as elsewhere. egui allows 0.8 seconds and measures them from
    // picture to picture, so that a computer that is slow to paint loses quick clicks too.
    ctx.options_mut(|o| o.input_options.max_click_duration = f64::INFINITY);
    ctx.add_plugin(Clicks::default());
    ctx.all_styles_mut(|style| {
        let mut look = Visuals::dark();
        look.window_fill = RAISED;
        look.window_stroke = Stroke::new(1.0, EDGE);
        look.window_shadow = SHADOW;
        look.popup_shadow = SHADOW;
        look.menu_corner_radius = CornerRadius::same(6);
        look.override_text_color = Some(BRIGHT);
        look.extreme_bg_color = FIELD;
        look.text_cursor.stroke = Stroke::new(1.0, BRIGHT);
        look.selection.bg_fill = white(0.2);
        // Letters as thick as they are drawn. egui makes light ones on a dark ground a seventh heavier.
        look.text_options.color_transfer_function = FontColorTransferFunction::Off;
        style.visuals = look;
        style.override_font_id = Some(font(TEXT, SIZE));
        style.spacing.scroll.bar_width = 6.0;
    });
}

/// On a fine screen letters keep their exact shape. On a coarse one their lines are moved onto whole pixels.
pub fn fit_letters(ctx: &Context) {
    let coarse = ctx.pixels_per_point() < 1.5;
    if ctx.global_style().visuals.text_options.font_hinting != coarse {
        ctx.all_styles_mut(|s| s.visuals.text_options.font_hinting = coarse);
    }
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

/// Lets the first and the last row of a list go out softly while there is more above or below, so that nothing looks cut
/// off.
pub fn fade<R>(p: &Painter, list: &ScrollAreaOutput<R>, ground: Color32) {
    let seen = list.inner_rect;
    let above = list.state.clamped_offset().y;
    let below = list.content_size.y - above - seen.height();
    let clear = ground.gamma_multiply(0.0);
    if above > 1.0 {
        let r = seen.with_max_y(seen.top() + FADE);
        gradient(p, r, &[(0.0, ground), (1.0, clear)]);
    }
    if below > 1.0 {
        let r = seen.with_min_y(seen.bottom() - FADE);
        gradient(p, r, &[(0.0, clear), (1.0, ground)]);
    }
}

const FADE: f32 = 20.0;

/// A row that has to come into view, with one more above and below it, where the list goes out.
pub fn into_view(ui: &Ui, row: Rect) {
    ui.scroll_to_rect(row.expand2(vec2(0.0, row.height())), None);
}

/// A joint over the character: a small dot with a dark edge.
pub fn pin(p: &Painter, at: Pos2, r: f32, color: Color32) {
    ring(p, at, r, color, edge_of(color));
}

/// What is in hand has a light edge. With a dark one an orange line gets lost on brown skin and on an orange cat.
fn edge_of(color: Color32) -> Color32 {
    if color == ACCENT { Color32::WHITE } else { INK }
}

/// The same with an edge of another colour.
pub fn ring(p: &Painter, at: Pos2, r: f32, color: Color32, edge: Color32) {
    p.circle_filled(at, r + 0.75, edge);
    p.circle_filled(at, r - 0.75, color);
}

/// A thin line over the character, with an edge on both sides.
pub fn bone(p: &Painter, ends: [Pos2; 2], width: f32, color: Color32) {
    let part = if color == ACCENT { 0.9 } else { 0.55 };
    let edge = edge_of(color).gamma_multiply(part);
    p.line_segment(ends, Stroke::new(width + 2.5, edge));
    p.line_segment(ends, Stroke::new(width, color));
}

/// A key with round corners, `size` px from one to the other.
pub fn diamond(p: &Painter, at: Pos2, size: f32, color: Color32) {
    icon_full(p, at, "diamond", size * 1.08, color);
}

/// Where the keyboard is, around something in the accent, on which the usual line would not be seen.
fn focus_around(p: &Painter, response: &Response, r: Rect, round: f32) {
    if response.has_focus() {
        let edge = Stroke::new(1.5, BRIGHT);
        p.rect_stroke(r.expand(2.0), round + 2.0, edge, StrokeKind::Outside);
    }
}

/// Where the keyboard is.
pub fn focus(p: &Painter, response: &Response, r: Rect, round: f32) {
    if response.has_focus() {
        let edge = Stroke::new(1.0, white(0.35));
        p.rect_stroke(r, round, edge, StrokeKind::Inside);
    }
}

/// Something to press, for the mouse, the keyboard and screen readers.
pub fn press(ui: &Ui, r: Rect, name: &str, chosen: Option<bool>) -> Response {
    press_in(ui, r, "", name, chosen)
}

/// The same for a name that may be in the window twice, in two different places.
pub fn press_in(ui: &Ui, r: Rect, place: &str, name: &str, chosen: Option<bool>) -> Response {
    press_as(ui, r, (place, name), name, chosen)
}

/// The same for one whose name changes. A press ends only where it began, so `id` has to stay.
pub fn press_as(
    ui: &Ui,
    r: Rect,
    id: impl eframe::egui::AsIdSalt,
    name: &str,
    chosen: Option<bool>,
) -> Response {
    let response = ui.interact(r, ui.scope_id().with(id), Sense::click());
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
        p.rect_filled(r, 6.0, if on { RAISED } else { HOVER });
    }
    let color = if on || response.hovered() {
        BRIGHT
    } else {
        SOFT
    };
    icon(p, r.center(), picture, 15.0, color);
    focus(p, &response, r, 6.0);
    let words = match key {
        "" => name.to_string(),
        key => format!("{name}   {key}"),
    };
    response.on_hover_text(words)
}

/// The same in a bar that floats, which is as light as a tool that is on elsewhere.
pub fn floating(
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
    if response.hovered() {
        p.rect_filled(r, 6.0, CHOSEN);
    }
    let color = match on || response.hovered() {
        true => BRIGHT,
        false => SOFT,
    };
    icon(p, r.center(), picture, 15.0, color);
    focus(p, &response, r, 6.0);
    response.on_hover_text(match key {
        "" => name.to_string(),
        key => format!("{name}   {key}"),
    })
}

/// An icon for something that cannot be done right now, and `why` not.
pub fn idle_tool(ui: &Ui, r: Rect, picture: &str, name: &str, why: &str) {
    icon(ui.painter(), r.center(), picture, 15.0, FAINT);
    idle(ui, r, name, why);
}

/// Says beside the pointer what this is and why it is off.
pub fn idle(ui: &Ui, r: Rect, name: &str, why: &str) {
    let response = ui.interact(r, ui.scope_id().with(("idle", name)), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, false, name));
    response.on_hover_text(format!("{name}\n{why}"));
}

/// How much a button stands out.
#[derive(Clone, Copy, PartialEq)]
pub enum Weight {
    /// Filled with the accent: what matters most here. One in each place.
    Solid,
    /// The quiet one beside it.
    Ghost,
    /// Only words.
    Quiet,
}

/// An arrow that leads on stands behind the words, any other icon in front of them.
const ONWARD: &str = "arrow-right";

/// How wide a button with this name has to be.
pub fn button_width(p: &Painter, name: &str, picture: bool) -> f32 {
    let text = p.layout_no_wrap(name.into(), font(MEDIUM, SIZE), BRIGHT);
    text.size().x + if picture { 50.0 } else { 28.0 }
}

/// How large a button of the height [`LARGE`] with this name has to be.
pub fn large(p: &Painter, name: &str, picture: bool) -> Vec2 {
    let text = p.layout_no_wrap(name.into(), font(MEDIUM, LARGE_SIZE), BRIGHT);
    let more = if picture { 68.0 } else { 44.0 };
    vec2(text.size().x + more, LARGE)
}

const LARGE_SIZE: f32 = 13.5;

/// A button with words. One that is as high as [`LARGE`] gets larger ones.
pub fn button(ui: &Ui, r: Rect, picture: Option<&str>, name: &str, weight: Weight) -> Response {
    let response = press_in(ui, r, "button", name, None);
    let p = ui.painter();
    let (light, down) = (response.hovered(), response.is_pointer_button_down_on());
    let large = r.height() >= LARGE;
    let (round, size, gap) = match large {
        true => (10.0, LARGE_SIZE, 24.0),
        false => (8.0, SIZE, 22.0),
    };
    let (fill, color) = match weight {
        Weight::Solid if down => (ACCENT_PRESSED, ON_ACCENT),
        Weight::Solid if light => (ACCENT_HOVER, ON_ACCENT),
        Weight::Solid => (ACCENT, ON_ACCENT),
        Weight::Ghost if light && !down => (LIT, BRIGHT),
        Weight::Ghost => (CHOSEN, BRIGHT),
        Weight::Quiet if light => (white(0.06), BRIGHT),
        Weight::Quiet => (Color32::TRANSPARENT, SOFT),
    };
    match weight {
        Weight::Quiet => _ = p.rect_filled(r, round, fill),
        _ => solid(p, r, round, fill),
    }
    let q = p.with_clip_rect(p.clip_rect().intersect(r));
    let words = q.layout_no_wrap(name.into(), font(MEDIUM, size), color);
    let wide = words.size().x + if picture.is_some() { gap } else { 0.0 };
    let mut at = r.center() - vec2(wide, words.size().y) / 2.0;
    if let Some(picture) = picture {
        let x = match picture {
            ONWARD => at.x + wide - 7.5,
            _ => at.x + 7.5,
        };
        icon(&q, pos2(x, r.center().y), picture, 15.0, color);
        if picture != ONWARD {
            at.x += gap;
        }
    }
    q.galley(at, words, color);
    match weight {
        Weight::Solid => focus_around(p, &response, r, round),
        _ => focus(p, &response, r, round),
    }
    response
}

/// The way back beside a button of the height [`LARGE`]: as high as wide, with an arrow only.
pub fn back(ui: &Ui, r: Rect) -> Response {
    let response = press_in(ui, r, "button", "Back", None);
    let p = ui.painter();
    let light = response.hovered() && !response.is_pointer_button_down_on();
    solid(p, r, 10.0, if light { LIT } else { CHOSEN });
    icon(p, r.center(), "arrow-left", 15.0, BRIGHT);
    focus(p, &response, r, 10.0);
    response.on_hover_text("Back")
}

/// The body of a button: a small shadow below it, and its rim a little lighter than its middle.
pub fn solid(p: &Painter, r: Rect, round: f32, fill: Color32) {
    let shade = Shadow {
        offset: [0, 2],
        blur: 6,
        spread: 0,
        color: Color32::from_black_alpha(110),
    };
    p.add(shade.as_shape(r, round));
    p.rect_filled(r, round, fill.lerp_to_gamma(Color32::WHITE, 0.04));
    let middle = RectShape::filled(r.shrink(3.0), round - 2.0, fill);
    p.add(middle.with_blur_width(5.0));
}

/// The ground of a card that holds a group of choices, on a page.
pub fn card(r: Rect) -> Shape {
    let edge = Stroke::new(1.0, LINE);
    RectShape::new(r, CARD, RAISED, edge, StrokeKind::Inside).into()
}

/// How much of a tile its words take, below its picture.
pub const UNDER: f32 = 46.0;

/// A choice that shows what it is: a picture with its name and a few words below it, and an outline in the accent when it
/// is the one. `paint` fills the picture, inside its corners.
pub fn tile(
    ui: &Ui,
    r: Rect,
    name: &str,
    about: &str,
    chosen: bool,
    paint: impl FnOnce(&Painter, Rect),
) -> Response {
    let response = press(ui, r, name, Some(chosen));
    let p = ui.painter();
    let picture = r.with_max_y(r.bottom() - UNDER);
    p.rect_filled(picture, TILE, WELL);
    paint(&p.with_clip_rect(p.clip_rect().intersect(picture)), picture);
    let edge = match (chosen, response.hovered()) {
        (true, _) => Stroke::new(1.5, ACCENT),
        (_, true) => Stroke::new(1.0, white(0.3)),
        _ => Stroke::new(1.0, EDGE),
    };
    p.rect_stroke(picture, TILE, edge, StrokeKind::Inside);
    focus_around(p, &response, picture, TILE);
    let light = chosen || response.hovered();
    let color = if light { BRIGHT } else { SOFT };
    let at = pos2(r.center().x, picture.bottom() + 18.0);
    text(p, at, Align2::CENTER_CENTER, name, MEDIUM, SIZE, color);
    let at = at + vec2(0.0, 17.0);
    text(p, at, Align2::CENTER_CENTER, about, TEXT, SMALL, MUTED);
    response
}

/// How high a key is.
const CAP: f32 = 22.0;

pub fn cap_width(p: &Painter, key: &str) -> f32 {
    let words = p.layout_no_wrap(key.into(), font(TEXT, SMALL), SOFT);
    (words.size().x + 12.0).max(CAP)
}

/// A key of the keyboard, with its left end in the middle at `at`. Gives its place.
pub fn keycap(p: &Painter, at: Pos2, key: &str) -> Rect {
    let words = p.layout_no_wrap(key.into(), font(TEXT, SMALL), SOFT);
    let size = vec2(cap_width(p, key), CAP);
    let r = Rect::from_min_size(at - vec2(0.0, CAP / 2.0), size);
    p.rect_filled(r, 6.0, CHOSEN);
    p.rect_stroke(r, 6.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
    p.galley(r.center() - words.size() / 2.0, words, SOFT);
    r
}

/// The keys of "Ctrl+Shift+Z" or "Left, Right", each of the ways to press them by itself.
pub fn caps(keys: &str) -> Vec<Vec<&str>> {
    let ways = keys.split(", ");
    ways.map(|way| match way {
        "+" => vec![way],
        _ => way.split('+').collect(),
    })
    .collect()
}

/// The same as caps that end at `right`. Those of two ways stand a little apart.
pub fn keycaps(p: &Painter, right: Pos2, keys: &str) {
    let mut x = right.x;
    for way in caps(keys).iter().rev() {
        for key in way.iter().rev() {
            x -= cap_width(p, key);
            keycap(p, pos2(x, right.y), key);
            x -= 4.0;
        }
        x -= 8.0;
    }
}

/// Choices of which one is on, each with its icon and its key if it has them. Gives the one that was pressed. `r` is 28 high.
pub fn choices(
    ui: &Ui,
    r: Rect,
    names: &[&str],
    pictures: &[&str],
    keys: &[&str],
    on: usize,
) -> Option<usize> {
    let p = ui.painter();
    p.rect_filled(r, 8.0, WELL);
    let inner = r.shrink(2.0);
    let wide = |name: &str| p.layout_no_wrap(name.into(), font(MEDIUM, SIZE), BRIGHT);
    let mut x = inner.left();
    let mut pressed = None;
    for (i, name) in names.iter().enumerate() {
        let picture = pictures.get(i);
        let more = if picture.is_some() { 19.0 } else { 0.0 };
        let size = vec2(wide(name).size().x + 24.0 + more, inner.height());
        let cell = Rect::from_min_size(pos2(x, inner.top()), size);
        x = cell.right() + 2.0;
        let response = press(ui, cell, name, Some(i == on));
        if i == on {
            let shade = Shadow {
                offset: [0, 1],
                blur: 3,
                spread: 0,
                color: Color32::from_black_alpha(102),
            };
            p.add(shade.as_shape(cell, 6.0));
            // Lit from above: the line at the top follows the corners.
            p.rect_filled(cell, 6.0, LIT);
            p.rect_filled(cell.with_min_y(cell.top() + 1.0), 6.0, CHOSEN);
        }
        let color = match i == on || response.hovered() {
            true => BRIGHT,
            false => MUTED,
        };
        let at = cell.left_center() + vec2(12.0, 0.0);
        if let Some(picture) = picture {
            icon(p, at + vec2(6.5, 0.0), picture, 13.0, color);
        }
        let at = at + vec2(more, 0.0);
        text(p, at, Align2::LEFT_CENTER, name, MEDIUM, SIZE, color);
        focus(p, &response, cell, 6.0);
        let response = match keys.get(i) {
            Some(key) => response.on_hover_text(format!("{name}   {key}")),
            None => response,
        };
        if response.clicked() {
            pressed = Some(i);
        }
    }
    pressed
}

/// The same where only one can be on now. Beside the others stands `why`.
pub fn only_one(ui: &Ui, r: Rect, names: &[&str], on: usize, why: &str) {
    let p = ui.painter();
    p.rect_filled(r, 8.0, WELL);
    let inner = r.shrink(2.0);
    let mut x = inner.left();
    for (i, name) in names.iter().enumerate() {
        let color = if i == on { BRIGHT } else { FAINT };
        let words = p.layout_no_wrap((*name).into(), font(MEDIUM, SIZE), color);
        let size = vec2(words.size().x + 24.0, inner.height());
        let cell = Rect::from_min_size(pos2(x, inner.top()), size);
        x = cell.right() + 2.0;
        if i == on {
            press(ui, cell, name, Some(true));
            p.rect_filled(cell, 6.0, CHOSEN);
        } else {
            idle(ui, cell, name, why);
        }
        p.galley(cell.center() - words.size() / 2.0, words, color);
    }
}

/// An entry of the column at the left of a page, with an icon, and with a few quiet words at its right end.
pub fn entry(ui: &Ui, r: Rect, picture: &str, name: &str, right: &str, on: bool) -> Response {
    let response = press(ui, r, name, Some(on));
    let p = ui.painter().with_clip_rect(ui.clip_rect().intersect(r));
    if on || response.hovered() {
        p.rect_filled(r, 6.0, HOVER);
    }
    let light = on || response.hovered();
    let color = if light { BRIGHT } else { SOFT };
    let sign = if on { BRIGHT } else { MUTED };
    icon(&p, r.left_center() + vec2(17.0, 0.0), picture, 15.0, sign);
    let at = r.right_center() - vec2(10.0, 0.0);
    let end = text(&p, at, Align2::RIGHT_CENTER, right, TEXT, SMALL, MUTED);
    let left = r.left() + 34.0;
    let weight = if on { MEDIUM } else { TEXT };
    let mut job = LayoutJob::simple_singleline(name.into(), font(weight, SIZE), color);
    job.wrap.max_width = (end.left() - 8.0 - left).max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let words = p.layout_job(job);
    p.galley(
        pos2(left, r.center().y - words.size().y / 2.0),
        words,
        color,
    );
    focus(&p, &response, r, 6.0);
    response
}

/// Something that is on or off. `r` is as large as [`SWITCH`]. True when it was pressed.
pub fn switch(ui: &Ui, r: Rect, name: &str, on: bool) -> bool {
    let response = press(ui, r, name, Some(on));
    let p = ui.painter();
    let (ground, knob) = match (on, response.hovered()) {
        (true, false) => (ACCENT, ON_ACCENT),
        (true, true) => (ACCENT_HOVER, ON_ACCENT),
        (false, false) => (CHOSEN, SOFT),
        (false, true) => (FAINT, BRIGHT),
    };
    p.rect_filled(r, r.height() / 2.0, ground);
    let x = if on { r.right() - 9.0 } else { r.left() + 9.0 };
    p.circle_filled(pos2(x, r.center().y), 6.0, knob);
    focus(p, &response, r.expand(2.0), r.height() / 2.0 + 2.0);
    response.clicked()
}

pub const SWITCH: Vec2 = vec2(32.0, 18.0);

/// How wide these choices are.
pub fn choices_width(p: &Painter, names: &[&str], pictures: bool) -> f32 {
    let more = if pictures { 45.0 } else { 26.0 };
    let one = |name: &&str| p.layout_no_wrap((*name).into(), font(MEDIUM, SIZE), BRIGHT);
    let all: f32 = names.iter().map(|n| one(n).size().x + more).sum();
    all + 2.0
}

/// What was pressed in a list that floats.
pub enum Pressed {
    Row(usize),
    /// Somewhere else, which closes the list.
    Beside,
}

/// In the place of the keys: this row is the one in use.
pub const ON: &str = "in use";

/// In the place of an icon: this row is the title of those below it, and nothing to press.
pub const HEAD: &str = "a title";

/// A list that floats inside `r`, below `from` or above it if there is no room. Each row is a name, an icon if it has
/// one, and its keys. Those begin with [`ON`] for the one in use. A line stands above row `line`, and above a title.
pub fn list(
    ui: &mut Ui,
    r: Rect,
    from: Rect,
    rows: &[(&str, &str, &str)],
    line: usize,
) -> Option<Pressed> {
    const RIM: f32 = 4.0;
    let p = ui.painter();
    let long = |row: &(&str, &str, &str)| {
        let [name, _, keys] = [row.0, row.1, row.2].map(|s| {
            let text = p.layout_no_wrap(s.into(), font(TEXT, SIZE), BRIGHT);
            text.size().x
        });
        name + if keys > 0.0 { keys + 24.0 } else { 0.0 }
    };
    let wide = rows.iter().map(long).fold(0.0, f32::max) + 48.0;
    let gap = 2.0 * RIM + 1.0;
    let parted = |i: usize| i > 0 && (i == line || rows[i].1 == HEAD);
    let gaps = (0..rows.len()).filter(|i| parted(*i)).count();
    let all = rows.len() as f32 * ROW + gaps as f32 * gap;
    let [below, above] = [r.bottom() - from.bottom(), from.top() - r.top()];
    let down = all + 20.0 <= below || below >= above;
    let size = vec2(
        wide.clamp(200.0, 320.0).min(r.width() - 12.0),
        (all + 2.0 * RIM).min(below.max(above) - 10.0),
    );
    let y = match down {
        true => from.bottom() + 4.0,
        false => from.top() - 4.0 - size.y,
    };
    let x = from
        .left()
        .min(r.right() - 6.0 - size.x)
        .max(r.left() + 6.0);
    let whole = Rect::from_min_size(pos2(x, y), size);
    // Nothing behind it is pressed, and a press beside it closes it.
    let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt("list"));
    let ui = &mut inside;
    let behind = ui.interact(r, ui.scope_id().with("behind"), Sense::click_and_drag());
    ui.interact(whole, ui.scope_id().with("whole"), Sense::click_and_drag());
    float(ui.painter(), whole);
    let inner = whole.shrink(RIM);
    let mut page = ui.new_child(UiBuilder::new().max_rect(inner).id_salt("rows"));
    page.shrink_clip_rect(inner);
    let mut pressed = None;
    ScrollArea::vertical()
        .auto_shrink(false)
        .show(&mut page, |ui| {
            let (page, _) = ui.allocate_exact_size(vec2(inner.width(), all), Sense::hover());
            let p = ui.painter().clone();
            let mut y = page.top();
            for (i, (name, picture, keys)) in rows.iter().enumerate() {
                if parted(i) {
                    y += gap;
                    let x = (whole.left() + 1.0)..=(whole.right() - 1.0);
                    let p = p.with_clip_rect(whole);
                    hair_across(&p, x, y - RIM - 1.0, LINE);
                }
                let place = Rect::from_min_size(pos2(page.left(), y), vec2(page.width(), ROW));
                y += ROW;
                if *picture == HEAD {
                    let at = place.left_center() + vec2(8.0, 0.0);
                    text(&p, at, Align2::LEFT_CENTER, name, MEDIUM, SMALL, MUTED);
                    let at = place.right_center() - vec2(10.0, 0.0);
                    text(&p, at, Align2::RIGHT_CENTER, keys, TEXT, SMALL, MUTED);
                    let title =
                        ui.interact(place, ui.scope_id().with((i, "title")), Sense::hover());
                    let says = format!("{name} {keys}");
                    title.widget_info(|| WidgetInfo::labeled(Role::Label, true, says.trim()));
                    continue;
                }
                let response = press(ui, place, name, None);
                if response.hovered() {
                    p.rect_filled(place, 6.0, CHOSEN);
                }
                if !picture.is_empty() {
                    let at = place.left_center() + vec2(15.0, 0.0);
                    icon(&p, at, picture, 14.0, SOFT);
                }
                let at = place.left_center() + vec2(30.0, 0.0);
                text(&p, at, Align2::LEFT_CENTER, name, TEXT, SIZE, BRIGHT);
                let at = place.right_center() - vec2(10.0, 0.0);
                let (keys, at) = match keys.strip_prefix(ON) {
                    Some(keys) => {
                        icon(&p, at - vec2(6.0, 0.0), "check", 14.0, SOFT);
                        (keys, at - vec2(22.0, 0.0))
                    }
                    None => (*keys, at),
                };
                text(&p, at, Align2::RIGHT_CENTER, keys, TEXT, SIZE, MUTED);
                focus(&p, &response, place, 6.0);
                if response.clicked() {
                    pressed = Some(Pressed::Row(i));
                }
            }
        });
    let closed = behind.clicked() || ui.input(|i| i.key_pressed(Key::Escape));
    pressed.or(closed.then_some(Pressed::Beside))
}

/// The line between two regions: one px, and sharp on every screen.
pub fn hair_across(p: &Painter, x: impl Into<Rangef>, y: f32, color: Color32) {
    p.rect_filled(Rect::from_x_y_ranges(x, y..=y + 1.0), 0.0, color);
}

pub fn hair_down(p: &Painter, x: f32, y: impl Into<Rangef>, color: Color32) {
    p.rect_filled(Rect::from_x_y_ranges(x..=x + 1.0, y), 0.0, color);
}

/// The title of a panel. Gives the place right of the words.
pub fn title(p: &Painter, r: Rect, picture: Option<&str>, name: &str, about: &str) -> Pos2 {
    let mut x = r.left() + 14.0;
    if let Some(picture) = picture {
        icon(p, pos2(x + 7.5, r.center().y), picture, 15.0, ACCENT_LIGHT);
        x += 24.0;
    }
    let at = pos2(x, r.center().y);
    let end = text(p, at, Align2::LEFT_CENTER, name, BOLD, SIZE, BRIGHT);
    let at = pos2(end.right() + 8.0, r.center().y);
    text(p, at, Align2::LEFT_CENTER, about, TEXT, 12.0, MUTED).right_center()
}

/// The head of the panel of the numbers: what is in hand, and where it belongs.
pub fn head(p: &Painter, r: Rect, picture: &str, name: &str, about: &str) {
    let p = p.with_clip_rect(r);
    let y = r.top() + 21.5;
    let mut x = r.left() + RIM;
    icon(&p, pos2(x + 7.5, y), picture, 15.0, ACCENT_LIGHT);
    x += 24.0;
    let end = text(
        &p,
        pos2(x, y),
        Align2::LEFT_CENTER,
        name,
        BOLD,
        SIZE,
        BRIGHT,
    );
    let at = pos2(end.right() + 9.0, y);
    text(&p, at, Align2::LEFT_CENTER, about, TEXT, SIZE, MUTED);
    hair_across(&p, r.x_range(), r.bottom() - 1.0, LINE);
}

/// The heading of a group that can be folded, with its arrow at the left end of `r`. Closed ones say how much is in
/// them. True when it was pressed.
pub fn fold(ui: &Ui, r: Rect, title: &str, count: usize, open: bool) -> bool {
    let response = press(ui, r, &format!("{title}, {count}"), Some(open));
    let p = ui.painter();
    let color = if response.hovered() { SOFT } else { MUTED };
    let picture = if open {
        "chevron-down"
    } else {
        "chevron-right"
    };
    let y = r.center().y;
    icon(p, pos2(r.left() + 6.0, y), picture, 12.0, color);
    let at = pos2(r.left() + 18.0, y);
    text(p, at, Align2::LEFT_CENTER, title, TEXT, SMALL, color);
    if !open {
        let count = count.to_string();
        let at = r.right_center();
        text(p, at, Align2::RIGHT_CENTER, &count, TEXT, SMALL, FAINT);
    }
    focus(p, &response, r.expand2(vec2(4.0, 0.0)), 6.0);
    response.clicked()
}

/// How wide the labels of the numbers are.
pub const LABEL: f32 = 86.0;
/// Beside everything in the panel of the numbers.
pub const RIM: f32 = 14.0;

/// The heading of a section in the panel of the numbers, with a few words behind it and at its right end. Moves `y` to
/// where the first row begins, and gives the place of the heading.
pub fn section(p: &Painter, r: Rect, y: &mut f32, name: &str, behind: &str, right: &str) -> Rect {
    let row = Rect::from_min_size(pos2(r.left(), *y + 10.0), vec2(r.width(), 24.0));
    let row = row.shrink2(vec2(RIM, 0.0));
    let left = row.left_center();
    let end = text(p, left, Align2::LEFT_CENTER, name, MEDIUM, SIZE, BRIGHT);
    let at = pos2(end.right() + 7.0, left.y);
    text(p, at, Align2::LEFT_CENTER, behind, TEXT, SIZE, MUTED);
    let at = row.right_center();
    text(p, at, Align2::RIGHT_CENTER, right, TEXT, SIZE, MUTED);
    *y += 38.0;
    row
}

/// The line below a section.
pub fn section_ends(p: &Painter, r: Rect, y: &mut f32) {
    hair_across(p, r.x_range(), *y + 10.0, LINE);
    *y += 11.0;
}

/// The next row of a section, 28 high.
pub fn row(r: Rect, y: &mut f32) -> Rect {
    let row = Rect::from_min_size(pos2(r.left(), *y), vec2(r.width(), ROW));
    *y += ROW + 2.0;
    row.shrink2(vec2(RIM, 0.0))
}

/// Two choices that share the right side of a row. Neither is on while several things say different ones. Gives the one
/// that was pressed.
pub fn two(ui: &Ui, row: Rect, label: &str, names: [&str; 2], on: [bool; 2]) -> Option<usize> {
    let p = ui.painter();
    text(
        p,
        row.left_center(),
        Align2::LEFT_CENTER,
        label,
        TEXT,
        SIZE,
        SOFT,
    );
    let r = row.with_min_x(row.left() + LABEL);
    p.rect_filled(r, 8.0, WELL);
    let inner = r.shrink(2.0);
    let half = inner.width() / 2.0;
    let mut pressed = None;
    for (n, name) in names.into_iter().enumerate() {
        let left = inner.left() + half * n as f32;
        let cell = inner.with_min_x(left).with_max_x(left + half);
        let response = press(ui, cell, name, Some(on[n]));
        if on[n] {
            p.rect_filled(cell, 6.0, LIT);
            p.rect_filled(cell.with_min_y(cell.top() + 1.0), 6.0, CHOSEN);
        }
        let color = if on[n] || response.hovered() {
            BRIGHT
        } else {
            MUTED
        };
        text(
            p,
            cell.center(),
            Align2::CENTER_CENTER,
            name,
            MEDIUM,
            SIZE,
            color,
        );
        focus(p, &response, cell, 6.0);
        if response.clicked() {
            pressed = Some(n);
        }
    }
    pressed
}

/// A few choices beside each other in this place, each as a word or as what `paint` draws. None is on while several things
/// say different ones. Gives the one that was pressed.
pub fn pick(
    ui: &Ui,
    r: Rect,
    names: &[&str],
    on: Option<usize>,
    paint: impl Fn(&Painter, usize, Rect, Color32),
) -> Option<usize> {
    let p = ui.painter();
    p.rect_filled(r, 7.0, FIELD);
    let inner = r.shrink(2.0);
    let wide = inner.width() / names.len() as f32;
    let mut pressed = None;
    for (n, name) in names.iter().enumerate() {
        let left = inner.left() + wide * n as f32;
        let cell = inner.with_min_x(left).with_max_x(left + wide);
        let chosen = on == Some(n);
        let response = press(ui, cell, name, Some(chosen));
        if chosen {
            p.rect_filled(cell, 6.0, LIT);
            p.rect_filled(cell.with_min_y(cell.top() + 1.0), 6.0, CHOSEN);
        }
        let light = chosen || response.hovered();
        paint(p, n, cell, if light { BRIGHT } else { MUTED });
        focus(p, &response, cell, 6.0);
        if response.on_hover_text(*name).clicked() {
            pressed = Some(n);
        }
    }
    pressed
}

/// A few small words under the rows of a section.
pub fn note(p: &Painter, r: Rect, y: &mut f32, says: &str) {
    let mut job = LayoutJob::single_section(
        says.into(),
        TextFormat {
            font_id: font(TEXT, 12.0),
            color: MUTED,
            line_height: Some(16.8),
            ..Default::default()
        },
    );
    job.wrap.max_width = r.width() - 2.0 * RIM;
    let text = p.layout_job(job);
    let high = text.size().y;
    p.galley(pos2(r.left() + RIM, *y + 3.5), text, MUTED);
    *y += 6.0 + high;
}

/// The ground of something to type in, or of something that only looks like it.
pub fn well(p: &Painter, r: Rect) {
    p.rect_filled(r, 6.0, FIELD);
}

/// A number that can be typed or dragged, in a row of the panel. `label` stands before it, `unit` at its end, and `name`
/// is for who does not see where it stands.
#[allow(clippy::too_many_arguments)]
pub fn number(
    ui: &mut Ui,
    row: Rect,
    label: &str,
    name: &str,
    unit: &str,
    value: &mut f64,
    decimals: usize,
) -> Response {
    let r = beside(ui.painter(), row, label);
    field(ui, r, "", name, unit, value, decimals)
}

/// The places of two numbers beside each other, each with its letter in the field. They are the next row of a section.
pub fn pair(r: Rect, y: &mut f32) -> [Rect; 2] {
    let wide = (r.width() - 2.0 * RIM - 6.0) / 2.0;
    let left = Rect::from_min_size(pos2(r.left() + RIM, *y), vec2(wide, LANE));
    *y += LANE + 2.0;
    [left, left.translate(vec2(wide + 6.0, 0.0))]
}

/// The field of a number, with a letter in it if it has one.
pub fn field(
    ui: &mut Ui,
    r: Rect,
    letter: &str,
    name: &str,
    unit: &str,
    value: &mut f64,
    decimals: usize,
) -> Response {
    field_of(ui, r, letter, name, unit, value, decimals, "")
}

/// What stands in a field while several things say different ones.
pub const MIXED: &str = "Mixed";

/// The number that several things have in common, or that they differ. Gives a new one for all of them. While they differ,
/// a pull begins at `first`.
pub fn common(
    ui: &mut Ui,
    r: Rect,
    name: &str,
    unit: &str,
    values: &[f64],
    decimals: usize,
) -> Option<f64> {
    common_or(ui, r, name, unit, values, decimals, "")
}

/// The same, with a word in the place of a 0.
pub fn common_or(
    ui: &mut Ui,
    r: Rect,
    name: &str,
    unit: &str,
    values: &[f64],
    decimals: usize,
    nothing: &str,
) -> Option<f64> {
    let first = *values.first()?;
    let mixed = values.iter().any(|v| (v - first).abs() > 1e-6);
    // Next to the first one, so that typing the very same number is a change too.
    let mut value = if mixed { first + 1e-7 } else { first };
    let instead = match first {
        _ if mixed => MIXED,
        0.0 => nothing,
        _ => "",
    };
    let changed = field_of(ui, r, "", name, unit, &mut value, decimals, instead).changed();
    changed.then_some(value)
}

/// The words before a field in a row, and the place of the field.
pub fn beside(p: &Painter, row: Rect, says: &str) -> Rect {
    let left = row.left_center();
    text(p, left, Align2::LEFT_CENTER, says, TEXT, SIZE, SOFT);
    row.with_min_x(row.left() + LABEL)
        .shrink2(vec2(0.0, (ROW - LANE) / 2.0))
}

/// `instead` stands in the field in place of the number as long as nobody changes it, if it says anything.
#[allow(clippy::too_many_arguments)]
fn field_of(
    ui: &mut Ui,
    r: Rect,
    letter: &str,
    name: &str,
    unit: &str,
    value: &mut f64,
    decimals: usize,
    instead: &str,
) -> Response {
    let p = ui.painter().clone();
    well(&p, r);
    // By its name and not by how many come before it: half a number may be a mistake, and the card that says so would take
    // the keyboard away.
    let id = ui.scope_id().with(("field", name));
    let mut inside = ui.new_child(UiBuilder::new().max_rect(r).scope_id(id));
    let style = inside.style_mut();
    style.override_font_id = Some(font(TEXT, SIZE));
    style.spacing.button_padding = vec2(8.0, 2.0);
    style.visuals.override_text_color = Some(BRIGHT);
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
    // While somebody types, the character follows a little later and may refuse half a number. The field would take that
    // for a change by somebody else and drop what was typed, so it gets back what it said last.
    let typed = ui.scope_id().with(("typed", name));
    let mut held = ui.data(|d| d.get_temp(typed)).unwrap_or(*value);
    let first = *value;
    let mut field = DragValue::new(&mut held)
        .speed(speed)
        .max_decimals(decimals);
    if !instead.is_empty() {
        field = field.custom_formatter(|_, _| String::new());
    }
    let response = inside.add_sized(r.size(), field);
    if response.changed() {
        *value = held;
    }
    let types = response.has_focus();
    ui.data_mut(|d| match types {
        true => _ = d.insert_temp(typed, held),
        false => d.remove::<f64>(typed),
    });
    response.widget_info(|| {
        let mut info = WidgetInfo::drag_value(true, *value);
        info.label = Some(name.into());
        if !instead.is_empty() && *value == first {
            info.value = None;
            info.current_text_value = Some(instead.into());
        }
        info
    });
    if !response.has_focus() {
        // The field stands in the middle by itself, and numbers below each other are read from the left.
        let light = response.hovered() || response.dragged();
        p.rect_filled(r, 6.0, if light { HOVER } else { FIELD });
        let mut at = r.left_center() + vec2(8.0, 0.0);
        if !letter.is_empty() {
            let end = text(&p, at, Align2::LEFT_CENTER, letter, TEXT, SIZE, MUTED);
            at.x = end.right() + 6.0;
        }
        // Angles and seconds keep their digits, so that they do not jump while they change.
        let shown = match unit {
            _ if !instead.is_empty() && *value == first => instead.into(),
            "" => figure(*value, decimals),
            _ => fixed(*value, decimals),
        };
        let color = if shown == instead { MUTED } else { BRIGHT };
        text(&p, at, Align2::LEFT_CENTER, &shown, TEXT, SIZE, color);
    }
    let at = r.right_center() - vec2(8.0, 0.0);
    text(&p, at, Align2::RIGHT_CENTER, unit, TEXT, SIZE, MUTED);
    focus(&p, &response, r, 6.0);
    response
}

/// A number with all its digits.
pub fn fixed(value: f64, decimals: usize) -> String {
    let grain = 10f64.powi(decimals as i32);
    // Adding 0 makes 0 of -0.
    let value = (value * grain).round() / grain + 0.0;
    format!("{value:.decimals$}").replace('-', "−")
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
    let edge = Stroke::new(1.0, ACCENT);
    label(p, at, anchor, s, ACCENT_LIGHT, ACCENT_SOFT, edge);
}

fn label(
    p: &Painter,
    at: Pos2,
    anchor: Align2,
    s: &str,
    color: Color32,
    ground: Color32,
    edge: Stroke,
) {
    let text = p.layout_no_wrap(s.into(), font(BOLD, SIZE), color);
    let size = vec2(text.size().x + 14.0, 22.0);
    let r = anchor.anchor_size(at, size);
    p.rect(r, 5.0, ground, edge, StrokeKind::Outside);
    let at = r.center() - text.size() / 2.0;
    p.galley(at, text, color);
}

/// A small mark on something that another program has changed. Its name stands in the lists, not over the character.
pub fn news(p: &Painter, at: Pos2) {
    ring(p, at, 3.5, NEWS, INK);
}

/// Below what floats.
const SHADOW: Shadow = Shadow {
    offset: [0, 10],
    blur: 40,
    spread: 0,
    color: Color32::from_black_alpha(128),
};

/// Something that floats over the stage or asks a question.
pub fn float(p: &Painter, r: Rect) {
    float_round(p, r, 10.0);
}

/// The same with other corners.
pub fn float_round(p: &Painter, r: Rect, round: f32) {
    // Many faint ones on each other. The soft shadow of egui shows lines at the corners of what is small, which is seen
    // on a light ground.
    let below = r.translate(vec2(0.0, 6.0));
    for n in 0..12 {
        let wider = 1.8 * n as f32 - 4.0;
        p.rect_filled(
            below.expand(wider),
            round + wider,
            Color32::from_black_alpha(6),
        );
    }
    p.rect_filled(r, round, RAISED);
    p.rect_stroke(r, round, Stroke::new(1.0, EDGE), StrokeKind::Outside);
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

/// The logo, a K whose upright is a bone, without the square that it has in the icon of the program.
pub fn logo(p: &Painter, r: Rect) {
    icons::logo(p, r.center(), r.width(), Color32::WHITE);
}

/// All of a picture, in a mirror if what is on it was drawn facing left.
pub fn facing(left: bool) -> Rect {
    match left {
        true => Rect::from_min_max(pos2(1.0, 0.0), pos2(0.0, 1.0)),
        false => whole(),
    }
}

/// All of a picture.
pub fn whole() -> Rect {
    Rect::from_min_size(Pos2::ZERO, Vec2::splat(1.0))
}

/// How a key is written on this system. "Control" is that key on a Mac too.
pub fn keys(name: &str) -> String {
    let name = match cfg!(target_os = "macos") {
        true => name.replace("Ctrl", "Cmd"),
        false => name.into(),
    };
    name.replace("Control", "Ctrl")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As WCAG counts it.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let light = |c: Color32| {
            let c = eframe::egui::Rgba::from(c);
            0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b() + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn everything_in_the_accent_can_be_read() {
        for fill in [ACCENT, ACCENT_HOVER, ACCENT_PRESSED] {
            let found = contrast(ON_ACCENT, fill);
            assert!(found >= 4.5, "words on {fill:?}: {found}");
        }
        for ground in [WELL, PANEL, DOCK, RAISED, HOVER, CHOSEN, ACCENT_SOFT] {
            let found = contrast(ACCENT_LIGHT, ground);
            assert!(found >= 4.5, "words on {ground:?}: {found}");
        }
        // Outlines and switches, which are no words.
        for ground in [WELL, PANEL, RAISED] {
            let found = contrast(ACCENT, ground);
            assert!(found >= 3.0, "an outline on {ground:?}: {found}");
        }
    }

    #[test]
    fn takes_keys_apart() {
        assert_eq!(caps("Ctrl+Shift+Z"), [vec!["Ctrl", "Shift", "Z"]]);
        assert_eq!(caps("Left, Right"), [["Left"], ["Right"]]);
        assert_eq!(caps("Ctrl+,"), [["Ctrl", ","]]);
        assert_eq!(caps("+, −"), [["+"], ["−"]]);
    }
}
