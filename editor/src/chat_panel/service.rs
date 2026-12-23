//! How Bonekit AI looks in the chat and on the start screen: what a run may cost, and a card for whatever stands before
//! it. The person's own agents come first everywhere, and nothing here is larger or louder than what is said about them.

use eframe::egui::{
    self, Align2, Label, Rect, Role, Sense, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo, pos2,
    vec2,
};

use super::{HELD, USUAL, terminal, wrapped};
use crate::chat::Chat;
use crate::chat::service::{Act, Card, Stand};
use crate::look::{self, BOLD, BRIGHT, EDGE, MUTED, RAISED, SIZE, SMALL, SOFT, TEXT, Weight};

const PAD: f32 = 12.0;
const BETWEEN: f32 = 6.0;
/// The code of a sign-in is compared with another one, letter by letter.
const CODE: f32 = 22.0;

/// The buttons in rows, from the upper left corner on.
fn places(ui: &Ui, card: &Card, wide: f32) -> Vec<Rect> {
    let (mut x, mut y, mut out) = (0.0, 0.0, vec![]);
    for (name, _) in &card.buttons {
        let one = look::button_width(ui.painter(), name, false).min(wide);
        if x > 0.0 && x + one > wide {
            (x, y) = (0.0, y + look::BUTTON + BETWEEN);
        }
        out.push(Rect::from_min_size(pos2(x, y), vec2(one, look::BUTTON)));
        x += one + BETWEEN;
    }
    out
}

/// How high a card of this width is.
pub fn high(ui: &Ui, card: &Card, wide: f32) -> f32 {
    let inner = wide - 2.0 * PAD;
    let lines = |text: &str, high: f32, wide: f32| {
        let job = wrapped(text, SOFT, high, wide);
        ui.painter().layout_job(job).size().y
    };
    let mut all = 2.0 * PAD + lines(&card.title, HELD, inner);
    if !card.says.is_empty() {
        all += 4.0 + lines(&card.says, HELD, inner);
    }
    if let Some([_, page]) = &card.code {
        all += 12.0 + CODE + 12.0 + lines(page, USUAL, inner - 48.0) + 14.0;
    }
    all + places(ui, card, inner)
        .last()
        .map_or(0.0, |r| 12.0 + r.bottom())
}

/// Paints a card, and gives what was pressed.
pub fn show(ui: &mut Ui, r: Rect, card: &Card) -> Option<Act> {
    let p = ui.painter().clone();
    p.rect(r, 12.0, RAISED, Stroke::new(1.0, EDGE), StrokeKind::Inside);
    let inner = r.shrink(PAD);
    let response = ui.interact(r, ui.scope_id().with("service"), Sense::hover());
    let name = format!("{}. {}", card.title, card.says);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, name.trim()));
    let mut y = inner.top();
    let mut put = |ui: &mut Ui, text: &str, color, bold: bool| {
        let mut job = wrapped(text, color, HELD, inner.width());
        if bold {
            job.sections[0].format.font_id = look::font(BOLD, SIZE);
        }
        let place = inner.with_min_y(y);
        let mut inside = ui.new_child(UiBuilder::new().max_rect(place).id_salt(("words", bold)));
        y += inside.add(Label::new(job).wrap()).rect.height() + 4.0;
    };
    put(ui, &card.title, BRIGHT, true);
    if !card.says.is_empty() {
        put(ui, &card.says, SOFT, false);
    }
    y -= 4.0;
    if let Some([code, page]) = &card.code {
        y += 12.0;
        let at = pos2(inner.left(), y + CODE / 2.0);
        let end = look::text(&p, at, Align2::LEFT_CENTER, code, BOLD, CODE, BRIGHT);
        let response = ui.interact(end, ui.scope_id().with("code"), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, code));
        y += CODE + 12.0;
        let words = wrapped(page, SOFT, USUAL, inner.width() - 48.0);
        let words = p.layout_job(words);
        let size = vec2(inner.width(), words.size().y + 14.0);
        let well = Rect::from_min_size(pos2(inner.left(), y), size);
        terminal(ui, well, page, words);
        y = well.bottom();
    }
    let mut pressed = None;
    let places = places(ui, card, inner.width());
    for ((name, act), place) in card.buttons.iter().zip(places) {
        let place = place.translate(vec2(inner.left(), y + 12.0));
        // The accent is for what goes on with Bonekit AI, because it was chosen. It does not push another choice.
        let weight = match act {
            Act::SignIn | Act::Again | Act::Choose | Act::Read => Weight::Solid,
            _ => Weight::Ghost,
        };
        if look::button(ui, place, None, name, weight).clicked() {
            pressed = Some(act.clone());
        }
    }
    pressed
}

/// One quiet line about what a run may cost, and where the words go when the pointer is on it.
pub fn line(ui: &Ui, at: egui::Pos2, wide: f32, stand: &Stand, whole: bool) {
    let (says, about) = match stand {
        Stand::Ready([model, cost, to]) if whole => (format!("{model} · {cost} · {to}"), ""),
        Stand::Ready([_, cost, to]) => (cost.clone(), &to[..]),
        Stand::Asks => ("What it may cost is being asked".into(), ""),
        Stand::Card(_) => return,
    };
    let place = Rect::from_center_size(at + vec2(wide / 2.0, 0.0), vec2(wide, 18.0));
    let p = ui.painter().with_clip_rect(place);
    let r = look::text(&p, at, Align2::LEFT_CENTER, &says, TEXT, SMALL, MUTED);
    let response = ui.interact(r, ui.scope_id().with("cost of a run"), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &says));
    if !about.is_empty() {
        response.on_hover_text(about);
    }
}

/// Two ways to have the work done, where there is no agent yet: one's own first.
pub fn two_ways(ui: &mut Ui, chat: &Chat) -> Option<Act> {
    let own = Card {
        title: "Your own agent".into(),
        says:
            "Claude Code, Codex, opencode and others, on this computer and with your own account."
                .into(),
        code: None,
        buttons: vec![("Show me how".into(), Act::Own)],
    };
    let says = "Nothing to install. You see what a run may cost, in credits, before it begins.";
    let ours = Card {
        title: "Bonekit AI".into(),
        says: says.into(),
        code: None,
        buttons: vec![match chat.signed_out_of_service() {
            true => ("Sign in".into(), Act::SignIn),
            false => ("Use Bonekit AI".into(), Act::Choose),
        }],
    };
    let mut pressed = None;
    for (i, card) in [own, ours].iter().enumerate() {
        ui.add_space(if i == 0 { 18.0 } else { 8.0 });
        let size = vec2(ui.available_width(), high(ui, card, ui.available_width()));
        let (r, _) = ui.allocate_exact_size(size, Sense::hover());
        // Neither of them stands out.
        let act = ui.push_id(i, |ui| show_even(ui, r, card)).inner;
        pressed = pressed.or(act);
    }
    pressed
}

fn show_even(ui: &mut Ui, r: Rect, card: &Card) -> Option<Act> {
    let even = Card {
        title: card.title.clone(),
        says: card.says.clone(),
        code: None,
        buttons: vec![(card.buttons[0].0.clone(), Act::Own)],
    };
    show(ui, r, &even).map(|_| card.buttons[0].1.clone())
}
