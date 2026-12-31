//! The card that shares a piece: how it will look, who made it, what others may do with it, and everything that is sent.
//! Afterwards the same card says what became of it, and takes it back.

use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use bonekit_core::gate::{self, Credit, Refused};
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Key, Modifiers, Rect, Role, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, WidgetInfo, pos2, vec2,
};
use serde_json::{Value, json};

use super::figure::{self, Figure, Looked};
use super::{Mine, Said, Stands, What};
use crate::app::above_all;
use crate::document::Document;
use crate::icons::icon;
use crate::look::{self, BOLD, BRIGHT, HIT, MEDIUM, MUTED, SIZE, SMALL, SOFT, TEXT, Weight};
use crate::paint::Painter;
use crate::settings;
use crate::thing;

pub const NAME: &str = "Share with everybody";
/// Px of the card, of the piece at its left, and of the rim at its right.
const CARD: egui::Vec2 = vec2(862.0, 540.0);
const STAGE: f32 = 341.0;
const RIM: f32 = 26.0;
const LABEL: f32 = 84.0;
const FIELD: f32 = 32.0;
const STEP: f32 = 42.0;
/// Seconds until it says that the other side is slow.
const SLOW: f64 = 8.0;
/// What a field takes, in characters. The server counts the same way.
const MOST: [usize; 4] = [60, 60, 200, 140];
const NAMES: [&str; 4] = ["Name", "By", "Link", "About it"];
const FIELDS: [&str; 4] = ["name", "by", "link", "about"];

/// What the person has written, for the next time that the card of this piece is opened.
#[derive(Clone, Default)]
pub struct Words {
    fields: [String; 4],
    zero: bool,
    may: bool,
    /// Why it was not sent, if nobody was there to read it.
    pub trouble: Option<Value>,
    /// It has arrived, so there is nothing to keep.
    pub sent: bool,
}

pub enum Asked {
    Close,
    Browse(String),
    Send(Value),
    Again(String),
    Back(String),
    Link(String),
}

enum Page {
    Write,
    /// It is on its way, since this second of the window once it was painted.
    Sending(Option<f64>),
    State {
        mine: Mine,
        /// It was sent from this card just now.
        new: bool,
        /// Whether it is being asked if the person means it.
        sure: bool,
        /// Something is being done with it.
        busy: bool,
    },
}

pub struct Share {
    pub place: PathBuf,
    words: Words,
    /// The piece that this one was made from, as its drawing says.
    from: Option<Credit>,
    unsaved: bool,
    looks: Option<Receiver<Result<Looked, Refused>>>,
    looked: Option<Result<Ready, Refused>>,
    page: Page,
    /// What stands in the way, and the field that it is about.
    trouble: Option<(String, Option<usize>)>,
    /// What the last button did.
    note: &'static str,
    /// Goes to the clipboard with the next picture.
    copy: Option<String>,
    /// The first empty field has had the keyboard.
    begun: bool,
    /// Only what became of it is here, and not the piece.
    alone: bool,
}

/// A piece that can go out.
struct Ready {
    figure: Figure,
    ground: Color32,
    drawing: String,
    data: Option<String>,
    /// Its movements by their names, also those that nothing in the gallery starts.
    moves: Vec<String>,
}

/// "blue-whale_2" as a name for people.
fn named(folder: &str) -> String {
    let words = folder.replace(['-', '_'], " ");
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut letters = words.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).take(MOST[0]).collect()
}

fn size(bytes: usize) -> String {
    format!("{} KB", bytes.div_ceil(1000))
}

/// In how long it is worth another try.
fn later(said: &Value) -> String {
    match said["retry_after"].as_u64() {
        None => "later".into(),
        Some(0..=5400) => {
            let minutes = said["retry_after"]
                .as_u64()
                .unwrap_or(0)
                .div_ceil(60)
                .max(1);
            match minutes {
                1 => "in a minute".into(),
                n => format!("in {n} minutes"),
            }
        }
        Some(seconds) => format!("in {} hours", seconds.div_ceil(3600)),
    }
}

/// Why it was not sent, or not taken back, in a plain sentence, and the field that it is about.
fn why(said: &Value) -> (String, Option<usize>) {
    let field = FIELDS.iter().position(|f| said["field"] == *f);
    let text = match said["error"].as_str().unwrap_or_default() {
        "unreachable" => {
            "There is no internet, or bonekit.com is not there. Nothing was sent.".into()
        }
        "no_answer" => {
            "bonekit.com has not answered. Try it once more, it will not be there twice.".into()
        }
        "queue_full" => format!(
            "Too many pieces are waiting just now. Try it again {}.",
            later(said)
        ),
        "too_many_requests" => {
            format!(
                "That is enough from here for today. Try it again {}.",
                later(said)
            )
        }
        "closed" => "Nobody can share just now. Try it another day.".into(),
        "busy" => format!(
            "Something went wrong at bonekit.com. Try it again {}.",
            later(said)
        ),
        "refused" => {
            let why = super::plain(&said["why"], 160);
            refusal(
                why.as_deref().unwrap_or("it cannot be shown"),
                &said["file"],
                &said["line"],
            )
        }
        "too_old" => "This needs a newer Bonekit. Update it first.".into(),
        "too_large" => "It is too large to be shared.".into(),
        "already_there" => "Exactly this one is there already.".into(),
        "already_sending" => "Another piece is on its way. Try it again in a moment.".into(),
        "cannot_keep" => "Nothing was sent, because its key cannot be written down here.".into(),
        "unknown" => "bonekit.com does not know this piece any more.".into(),
        "bad_request" if field.is_some() => match field {
            Some(1) => "bonekit.com does not take this name for you.".into(),
            _ => "bonekit.com does not take this.".into(),
        },
        "" | "not_started" => "It could not be done. Try it once more.".into(),
        _ => {
            let said = super::plain(&said["error_description"], 200);
            said.unwrap_or_else(|| "bonekit.com says no, and not why.".into())
        }
    };
    (text, field)
}

fn refusal(why: &str, file: &Value, line: &Value) -> String {
    let place = match (file.as_str(), line.as_u64()) {
        (Some(file @ ("drawing.svg" | "character.toml")), Some(line)) => {
            format!(" ({file}, line {line})")
        }
        (Some(file @ ("drawing.svg" | "character.toml")), None) => format!(" ({file})"),
        _ => String::new(),
    };
    format!(
        "It cannot be shared yet: {}{place}",
        why.trim_end_matches('.')
    )
}

/// What a state means for the person: a title and what comes next.
fn told(mine: &Mine, new: bool) -> (&'static str, String) {
    match mine.state.as_deref() {
        None => (
            "Not sure if it arrived",
            "bonekit.com did not answer. Send it once more: it will not be there twice.".into(),
        ),
        Some("shown") => (
            "It is in the gallery",
            "Everybody can look at it now, and take a copy of their own.".into(),
        ),
        Some("hidden") => (
            "Nobody sees it just now",
            "Somebody has reported it, so a person looks at it once more.".into(),
        ),
        Some("refused") => {
            let why = match &mine.reason[..] {
                "others_character" => "It looks like a character that belongs to somebody else.",
                "not_for_everybody" => "It is not for everybody's eyes.",
                "broken" => "It did not show as it should.",
                "advert" => "It looks like an advertisement.",
                "reported" => "Somebody reported it, and we agree with them.",
                _ => "It does not fit into the gallery.",
            };
            (
                "It is not shown",
                format!("{why} Your own files are as they were."),
            )
        }
        Some("expired") => (
            "Nobody came to look",
            "It has waited for 30 days, so it was deleted there. That was our fault. Please send it again.".into(),
        ),
        Some("taken_back") => (
            "You took it back",
            "It is gone from bonekit.com. Copies that people have already stay theirs.".into(),
        ),
        Some(_) => (
            if new { "Sent. Thank you." } else { "It is waiting" },
            "A person looks at it first, usually within a few days. Press Share again to see whether it is in the gallery.".into(),
        ),
    }
}

impl Share {
    pub fn new(
        document: &Document,
        words: Option<Words>,
        mine: Option<Mine>,
        busy: bool,
        ctx: &egui::Context,
    ) -> Share {
        let known = words.is_some();
        let mut words = words.unwrap_or_default();
        if !known {
            let [by, link] = settings::maker();
            words.fields = [named(&document.name), by, link, String::new()];
        }
        let from = Credit::read(&document.drawing).map(|c| Credit {
            // Only the last step goes along.
            made_from: None,
            ..c
        });
        let must = from.as_ref().is_some_and(|f| f.licence != gate::ZERO);
        words.zero &= !must;
        let trouble = words.trouble.take().map(|t| why(&t));
        let data = (!document.is_drawing()).then(|| document.text.clone());
        Share {
            place: document.path.clone(),
            words,
            from,
            unsaved: document.unsaved() || document.is_draft(),
            looks: Some(figure::look_at(document.drawing.clone(), data, ctx)),
            looked: None,
            page: match mine {
                _ if busy => Page::Sending(None),
                Some(mine) if trouble.is_none() || mine.stands() == Stands::Unsure => Page::State {
                    mine,
                    new: false,
                    sure: false,
                    busy: false,
                },
                _ => Page::Write,
            },
            trouble,
            note: "",
            copy: None,
            begun: false,
            alone: false,
        }
    }

    /// Only what became of this one, wherever it lies.
    pub fn of(mine: Mine) -> Share {
        Share {
            place: mine.place.clone(),
            words: Words::default(),
            from: None,
            unsaved: false,
            looks: None,
            looked: None,
            page: Page::State {
                mine,
                new: false,
                sure: false,
                busy: false,
            },
            trouble: None,
            note: "",
            copy: None,
            begun: false,
            alone: true,
        }
    }

    pub fn kept(&self) -> Words {
        self.words.clone()
    }

    pub fn words(self) -> Words {
        let sent =
            matches!(self.page, Page::State { ref mine, .. } if mine.stands() != Stands::Unsure);
        Words { sent, ..self.words }
    }

    /// News of the piece while its state is on the card.
    pub fn hears(&mut self, news: Mine) {
        match &mut self.page {
            Page::State { mine, .. } if mine.own == news.own => *mine = news,
            // It went out, and nothing has come back.
            Page::Write if self.trouble.is_some() && news.stands() == Stands::Unsure => {
                // The page says by itself that nothing came back.
                let lost = [json!({ "error": "no_answer" }), Value::Null].map(|l| why(&l));
                self.trouble = self.trouble.take().filter(|t| !lost.contains(t));
                self.page = Page::State {
                    mine: news,
                    new: false,
                    sure: false,
                    busy: false,
                };
            }
            _ => {}
        }
    }

    /// What came of something that this card has asked for.
    pub fn done(&mut self, what: What, said: Said) {
        let mine = said.as_ref().ok().and_then(Mine::read);
        match (what, said) {
            (What::Send, Ok(_)) if let Some(mine) = mine => {
                self.trouble = None;
                self.page = Page::State {
                    mine,
                    new: true,
                    sure: false,
                    busy: false,
                };
            }
            (What::Back, Ok(_)) if let Some(mine) = mine => {
                self.trouble = None;
                self.page = Page::State {
                    mine,
                    new: false,
                    sure: false,
                    busy: false,
                };
            }
            (What::Link, Ok(said)) if said["link"].is_string() => {
                self.trouble = None;
                self.note = "Copied. Whoever has this link can take the piece back.";
                self.copy = said["link"].as_str().map(String::from);
                self.rest();
            }
            (_, said) => {
                self.trouble = Some(why(&said.err().unwrap_or_default()));
                match self.page {
                    Page::Sending(_) => self.page = Page::Write,
                    _ => self.rest(),
                }
            }
        }
    }

    fn rest(&mut self) {
        if let Page::State { busy, sure, .. } = &mut self.page {
            (*busy, *sure) = (false, false);
        }
    }

    /// What stands in the way of sending it.
    fn missing(&self) -> Option<(String, Option<usize>)> {
        let [name, by, link, about] = self.words.fields.each_ref().map(|f| f.trim());
        let some = |text: &str, field| Some((text.to_string(), field));
        match &self.looked {
            None => return some("One moment, it is still being looked at.", None),
            Some(Err(no)) => {
                return Some((refusal(&no.why, &json!(no.file), &json!(no.line)), None));
            }
            Some(Ok(_)) => {}
        }
        if name.is_empty() {
            return some("Give it a name.", Some(0));
        }
        if by.is_empty() {
            return some("Say who made it. Any name will do.", Some(1));
        }
        if gate::is_our_name(by) {
            return some("Only we can be called Bonekit.", Some(1));
        }
        if !link.is_empty() && !gate::is_link(link) {
            return some(
                "This link does not work. It looks like https://example.com",
                Some(2),
            );
        }
        let odd = [(name, 0), (by, 1), (about, 3)];
        if let Some((_, i)) = odd.iter().find(|(w, i)| !gate::is_plain(w, MOST[*i])) {
            return some("There is a letter in it that nobody can see.", Some(*i));
        }
        match self.words.may {
            true => None,
            false => some("Say first that you may share it.", None),
        }
    }

    /// Everything that goes out, and `where`, which stays on this computer.
    fn body(&self) -> Option<Value> {
        let ready = self.looked.as_ref()?.as_ref().ok()?;
        let [name, by, link, about] = self.words.fields.each_ref().map(|f| f.trim());
        let from = self.from.as_ref().map(|f| {
            json!({ "id": f.id, "name": f.name, "by": f.by, "link": f.link, "licence": f.licence })
        });
        Some(json!({
            "name": name,
            "by": by,
            "link": Some(link).filter(|l| !l.is_empty()),
            "about": about,
            "licence": if self.words.zero { gate::ZERO } else { gate::BY },
            "may_share": true,
            "made_from": from,
            "drawing": ready.drawing,
            "data": ready.data,
            "where": self.place.to_string_lossy(),
        }))
    }

    pub fn ui(&mut self, ui: &mut Ui, whole: Rect, painter: &Painter, calm: bool) -> Option<Asked> {
        if let Some(Ok(found)) = self.looks.as_ref().map(Receiver::try_recv) {
            self.looks = None;
            self.looked = Some(found.map(|l| Ready {
                moves: moves(&l),
                figure: Figure::new(painter, l.c),
                ground: l.ground,
                drawing: l.piece.drawing,
                data: l.piece.data,
            }));
        }
        if let Some(link) = self.copy.take() {
            ui.ctx().copy_text(link);
        }
        let mut inside = above_all(ui, whole, NAME);
        let ui = &mut inside;
        let r = Rect::from_center_size(whole.center(), CARD.min(whole.size() - vec2(24.0, 24.0)));
        look::float_round(ui.painter(), r, 14.0);
        let stage = r.with_max_x(r.left() + STAGE.min(0.4 * r.width()));
        self.stage(ui, stage, painter, calm);
        let inner = Rect::from_min_max(
            pos2(stage.right() + RIM, r.top()),
            pos2(r.right() - RIM, r.bottom()),
        );
        let asked = match self.page {
            Page::State { .. } => self.state(ui, inner),
            _ => self.write(ui, inner),
        };
        let escape = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        asked.or(escape.then_some(Asked::Close))
    }

    /// The piece itself, alive, as everybody will see it.
    fn stage(&mut self, ui: &Ui, r: Rect, painter: &Painter, calm: bool) {
        let ground = match &self.looked {
            Some(Ok(ready)) => ready.ground,
            _ => look::PANEL,
        };
        let round = CornerRadius {
            nw: 14,
            sw: 14,
            ..CornerRadius::ZERO
        };
        ui.painter().rect_filled(r, round, ground);
        if let Some(Ok(ready)) = &mut self.looked {
            let place = r.shrink2(vec2(40.0, 0.18 * r.height()));
            let id = ui.scope_id().with("piece");
            let touched = ui.interact(r, id, Sense::click());
            ready.figure.call(&self.words.fields[0]);
            touched
                .widget_info(|| WidgetInfo::labeled(Role::Button, true, "Your piece, to try it"));
            ready
                .figure
                .show(ui, place, painter, Some(&touched), true, calm);
        }
    }

    fn write(&mut self, ui: &mut Ui, r: Rect) -> Option<Asked> {
        let mut asked = None;
        let now = ui.input(|i| i.time);
        let since = match &mut self.page {
            Page::Sending(since) => Some(*since.get_or_insert(now)),
            _ => None,
        };
        let mut form = ui.new_child(UiBuilder::new().max_rect(r).id_salt("form"));
        if since.is_some() {
            form.disable();
        }
        let x = r.left()..=r.right();
        label(
            &form,
            pos2(r.left(), r.top() + 36.0),
            BOLD,
            18.0,
            BRIGHT,
            NAME,
        );
        let hints = [
            "What is it called?",
            "Your name, or the one you go by",
            "Your page, if you like",
            "What it is or does, if you like",
        ];
        let about = self.trouble.as_ref().and_then(|t| t.1);
        for i in 0..4 {
            let y = r.top() + 65.0 + i as f32 * STEP;
            let at = pos2(r.left(), y + FIELD / 2.0);
            label(&form, at, TEXT, SIZE, SOFT, NAMES[i]);
            let place = Rect::from_x_y_ranges(r.left() + LABEL..=r.right(), y..=y + FIELD);
            let text = &mut self.words.fields[i];
            let field = field(&mut form, place, text, NAMES[i], hints[i], MOST[i]);
            if field.changed() {
                self.trouble = None;
            }
            if i == 2 && field.lost_focus() && !text.contains("://") && text.contains('.') {
                *text = format!("https://{}", text.trim());
            }
            if about == Some(i) && self.trouble.is_some() {
                let edge = Stroke::new(1.0, HIT);
                form.painter()
                    .rect_stroke(place, 6.0, edge, StrokeKind::Inside);
            }
            // The first one that is still to be written.
            if !self.begun && i == 1 {
                self.begun = field.has_focus() || !self.words.fields[1].is_empty();
                if !self.begun {
                    field.request_focus();
                }
            }
        }
        let y = r.top() + 65.0 + 4.0 * STEP;
        label(
            &form,
            pos2(r.left(), y + 16.0),
            TEXT,
            SIZE,
            SOFT,
            "Others may",
        );
        let half = (r.width() - LABEL - 8.0) / 2.0;
        let must = self.from.as_ref().filter(|f| f.licence != gate::ZERO);
        let ways = [
            ("Use it and name me", "CC BY 4.0", false),
            ("Use it, no strings", "CC0", true),
        ];
        for (i, (name, about, zero)) in ways.into_iter().enumerate() {
            let left = r.left() + LABEL + i as f32 * (half + 8.0);
            let place = Rect::from_min_size(pos2(left, y), vec2(half, 48.0));
            let off = zero && must.is_some();
            if choice(
                &form,
                place,
                name,
                about,
                self.words.zero == zero,
                off,
                must,
            ) {
                self.words.zero = zero;
            }
        }
        let list = Rect::from_x_y_ranges(x, y + 62.0..=y + 62.0 + 134.0);
        self.list(&form, list);
        let y = list.bottom() + 23.0;
        let tick = pos2(r.left(), y);
        if check(
            &form,
            tick,
            "I made this, or I may share it",
            self.words.may,
        ) {
            self.words.may = !self.words.may;
            self.trouble = None;
        }
        // The buttons work also while it is on its way.
        let y = r.bottom() - 46.0;
        let p = ui.painter().clone();
        let mut right = r.right();
        let mut place = |name: &str| {
            let wide = look::button_width(&p, name, false);
            let r = Rect::from_min_size(pos2(right - wide, y), vec2(wide, look::BUTTON));
            right = r.left() - 10.0;
            r
        };
        let (says, color) = match (since, &self.trouble) {
            (Some(since), _) => {
                ui.ctx().request_repaint_after_secs(0.5);
                let says = match now - since > SLOW {
                    true => "bonekit.com is slow. You can close this, it goes on by itself.",
                    false => "It is on its way.",
                };
                (says.to_string(), SOFT)
            }
            (None, Some((trouble, _))) => (trouble.clone(), HIT),
            (None, None) => match &self.looked {
                // Nobody has to write anything first to hear this.
                Some(Err(_)) => (self.missing().map(|m| m.0).unwrap_or_default(), HIT),
                _ => ("A person looks at it before anybody sees it.".into(), MUTED),
            },
        };
        if since.is_some() {
            if look::button(ui, place("Close"), None, "Close", Weight::Ghost).clicked() {
                asked = Some(Asked::Close);
            }
        } else {
            let missing = self.missing();
            let name = match self.trouble {
                Some((_, None)) if missing.is_none() => "Try again",
                _ => "Send it",
            };
            let weight = if missing.is_none() {
                Weight::Solid
            } else {
                Weight::Ghost
            };
            let send = look::button(ui, place(name), None, name, weight);
            if look::button(ui, place("Not now"), None, "Not now", Weight::Ghost).clicked() {
                asked = Some(Asked::Close);
            }
            if send.clicked() {
                self.trouble = missing;
                if self.trouble.is_none()
                    && let Some(body) = self.body()
                {
                    let [_, by, link, _] = self.words.fields.each_ref().map(|f| f.trim());
                    settings::set_maker([by, link]);
                    self.page = Page::Sending(None);
                    asked = Some(Asked::Send(body));
                }
            }
        }
        let room = Rect::from_x_y_ranges(r.left()..=right - 4.0, y - 4.0..=y + 32.0);
        read(ui, room, "what happens", &says, color);
        asked
    }

    /// Everything that is sent, and nothing else is.
    fn list(&self, ui: &Ui, r: Rect) {
        let p = ui.painter();
        p.rect_filled(r, 8.0, look::DOCK);
        let r = r.shrink2(vec2(14.0, 0.0));
        let mut y = r.top() + 20.0;
        label(ui, pos2(r.left(), y), MEDIUM, SIZE, BRIGHT, "This is sent");
        let ready = self.looked.as_ref().and_then(|l| l.as_ref().ok());
        let wrote = match &self.from {
            Some(from) => format!(
                "What you wrote above, and that it was made from {} by {}",
                from.name, from.by
            ),
            None => "What you wrote above".into(),
        };
        let drawing = match self.unsaved {
            true => "The drawing, as it is now and not as it was saved",
            false => "The drawing",
        };
        let rows = [
            Some((drawing.to_string(), ready.map(|l| l.drawing.len()))),
            ready
                .and_then(|l| Some((l, l.data.as_ref()?.len())))
                .map(|(l, n)| (moves_in(&l.moves, |_| true), Some(n))),
            Some((wrote, None)),
        ];
        for (says, bytes) in rows.into_iter().flatten() {
            y += 21.0;
            let bytes = bytes.map(size).unwrap_or_default();
            let right = pos2(r.right(), y);
            let end = look::text(p, right, Align2::RIGHT_CENTER, &bytes, TEXT, SIZE, SOFT);
            let room = Rect::from_x_y_ranges(r.left()..=end.left() - 12.0, y - 10.0..=y + 10.0);
            let whole = format!("{says} {bytes}");
            let fits = |s: &str| {
                let line = p.layout_no_wrap(s.into(), look::font(TEXT, SIZE), SOFT);
                line.size().x <= room.width()
            };
            let says = match ready.filter(|_| says.starts_with(MOVES)) {
                Some(ready) => moves_in(&ready.moves, fits),
                None => says,
            };
            one_line(ui, room, &says, &whole, SOFT);
        }
        let says = "Not your chat, not where your files are, no other file.";
        label(
            ui,
            pos2(r.left(), r.bottom() - 18.0),
            TEXT,
            SMALL,
            MUTED,
            says,
        );
    }

    /// What became of it.
    fn state(&mut self, ui: &mut Ui, r: Rect) -> Option<Asked> {
        let Page::State {
            mine,
            new,
            sure,
            busy,
        } = &mut self.page
        else {
            return None;
        };
        let stands = mine.stands();
        let mut asked = None;
        let p = ui.painter().clone();
        let mut y = r.center().y - 128.0;
        let (word, color) = stands.said();
        let sign = pos2(r.left() + 22.0, y + 22.0);
        p.circle_filled(sign, 22.0, color.gamma_multiply(0.16));
        let picture = match stands {
            Stands::Shown => "check",
            Stands::Waits if *new => "check",
            Stands::Waits | Stands::Unsure => "clock",
            Stands::Not => "x",
            Stands::Back => "undo-2",
        };
        let sent = *new && stands == Stands::Waits;
        let color_of_sign = if sent { look::GOOD } else { color };
        if sent {
            p.circle_filled(sign, 22.0, look::RAISED);
            p.circle_filled(sign, 22.0, look::GOOD.gamma_multiply(0.16));
        }
        icon(&p, sign, picture, 20.0, color_of_sign);
        let (title, says) = told(mine, *new);
        y += 76.0;
        label(ui, pos2(r.left(), y), BOLD, 21.0, BRIGHT, title);
        y += 20.0;
        let place = Rect::from_x_y_ranges(r.x_range(), y..=y + 44.0);
        read_from_top(ui, place, "what it means", &says, SOFT, 13.0);
        y += 62.0;
        let card = Rect::from_x_y_ranges(r.x_range(), y..=y + 66.0);
        p.rect_filled(card, 8.0, look::DOCK);
        let right = pos2(card.right() - 14.0, card.top() + 22.0);
        let end = label_at(ui, right, Align2::RIGHT_CENTER, MEDIUM, SIZE, color, word);
        let row = Rect::from_x_y_ranges(
            card.left() + 14.0..=end.left() - 12.0,
            right.y - 10.0..=right.y + 10.0,
        );
        one_line(ui, row, &mine.name, &mine.name, BRIGHT);
        let says = match stands {
            _ if *sure => {
                "It goes away for everybody. Copies that people have already stay theirs."
            }
            _ if *busy => "One moment.",
            _ if !self.note.is_empty() => self.note,
            Stands::Unsure => "Nothing was lost. It is written down here with its key.",
            Stands::Not | Stands::Back => "You can change it and share it again.",
            _ => "You can take it back at any time, here or with your private link.",
        };
        let (says, color) = match &self.trouble {
            Some((trouble, _)) if !*sure => (&trouble[..], HIT),
            _ => (says, MUTED),
        };
        let row = Rect::from_x_y_ranges(
            card.left() + 14.0..=card.right() - 14.0,
            card.top() + 34.0..=card.top() + 60.0,
        );
        read(ui, row, "what can be done", says, color);
        y += 66.0 + 18.0;
        let own = mine.own.clone();
        let mut x = r.left();
        let mut button = |ui: &Ui, name: &str, weight| {
            let wide = look::button_width(&p, name, false);
            let place = Rect::from_min_size(pos2(x, y), vec2(wide, look::BUTTON));
            x = place.right() + 8.0;
            look::button(ui, place, None, name, weight).clicked()
        };
        let done = "Done";
        let wide = look::button_width(ui.painter(), done, false);
        let last = Rect::from_min_size(pos2(r.right() - wide, y), vec2(wide, look::BUTTON));
        let mut off = ui.new_child(UiBuilder::new().max_rect(r).id_salt("what to do"));
        if *busy {
            off.disable();
        }
        let ui_off = &off;
        let mut again = false;
        if *sure {
            if button(ui_off, "Yes, take it back", Weight::Solid) {
                (*busy, *sure) = (true, false);
                asked = Some(Asked::Back(own.clone()));
            }
            if button(ui_off, "Keep it there", Weight::Ghost) {
                *sure = false;
            }
        } else {
            match stands {
                Stands::Unsure => {
                    if button(ui_off, "Send it once more", Weight::Solid) {
                        *busy = true;
                        self.trouble = None;
                        asked = Some(Asked::Again(own.clone()));
                    }
                }
                Stands::Shown => {
                    if let Some(address) = &mine.address
                        && button(ui_off, "See its page", Weight::Ghost)
                    {
                        asked = Some(Asked::Browse(address.clone()));
                    }
                }
                _ => {}
            }
            // Of one that is not there any more there is nothing to take back.
            let there = !matches!(
                mine.state.as_deref(),
                Some("taken_back" | "refused" | "expired")
            );
            if there && stands != Stands::Unsure {
                let name = "Copy my private link";
                if button(ui_off, name, Weight::Ghost) {
                    *busy = true;
                    asked = Some(Asked::Link(own.clone()));
                }
            }
            if there && button(ui_off, "Take it back", Weight::Ghost) {
                *sure = true;
                self.trouble = None;
                self.note = "";
            }
            if !self.alone && (!there || stands == Stands::Shown) {
                // What can be done with the one that is there needs all of the row.
                let name = "Share it again";
                let wide = look::button_width(&p, name, false);
                let below = if there { look::BUTTON + 10.0 } else { 0.0 };
                let place = pos2(r.left(), y + below);
                let place = Rect::from_min_size(place, vec2(wide, look::BUTTON));
                again = look::button(ui_off, place, None, name, Weight::Ghost).clicked();
            }
        }
        let weight = if *sure || stands == Stands::Unsure {
            Weight::Ghost
        } else {
            Weight::Solid
        };
        if !*sure && look::button(ui, last, None, done, weight).clicked() {
            asked = Some(Asked::Close);
        }
        if again {
            self.trouble = None;
            self.note = "";
            self.page = Page::Write;
        }
        asked
    }
}

/// What the data holds, by the names of its movements.
fn moves(looked: &Looked) -> Vec<String> {
    let all = looked.c.clips.iter().map(|c| &c.name);
    let states = looked.c.states.iter().map(|s| &s.clip.name);
    let mut names: Vec<String> = all.chain(states).map(|n| thing::said(n)).collect();
    names.dedup();
    names
}

const MOVES: &str = "Its parts and moves: ";

/// As many of the names as there is room for, and how many more there are.
fn moves_in(names: &[String], fits: impl Fn(&str) -> bool) -> String {
    let says = |n: usize| {
        let more = match names.len() - n {
            0 => String::new(),
            more => format!(" and {more} more"),
        };
        format!("{MOVES}{}{more}", names[..n].join(", "))
    };
    let most = (1..=names.len()).rev().map(says).find(|s| fits(s));
    most.unwrap_or_else(|| says(names.len().min(1)))
}

fn label(ui: &Ui, at: egui::Pos2, weight: &'static str, size: f32, color: Color32, says: &str) {
    label_at(ui, at, Align2::LEFT_CENTER, weight, size, color, says);
}

fn label_at(
    ui: &Ui,
    at: egui::Pos2,
    anchor: Align2,
    weight: &'static str,
    size: f32,
    color: Color32,
    says: &str,
) -> Rect {
    let place = look::text(ui.painter(), at, anchor, says, weight, size, color);
    let id = ui.scope_id().with(("words", says));
    let words = ui.interact(place, id, Sense::hover());
    words.widget_info(|| WidgetInfo::labeled(Role::Label, true, says));
    place
}

/// One line, cut at the end of `r`. All of it stands beside the pointer.
fn one_line(ui: &Ui, r: Rect, says: &str, whole: &str, color: Color32) {
    let font = look::font(TEXT, SIZE);
    let mut job = LayoutJob::simple_singleline(says.into(), font, color);
    job.wrap = TextWrapping::truncate_at_width(r.width());
    let line = ui.painter().layout_job(job);
    let heard = ui.interact(r, ui.scope_id().with(("line", whole)), Sense::hover());
    heard.widget_info(|| WidgetInfo::labeled(Role::Label, true, whole));
    if line.elided {
        heard.on_hover_text(says);
    }
    let at = pos2(r.left(), r.center().y - line.size().y / 2.0);
    ui.painter().galley(at, line, color);
}

/// Words that may take two lines, in the middle of `r`.
fn read(ui: &Ui, r: Rect, id: &str, says: &str, color: Color32) {
    let font = look::font(TEXT, SMALL);
    let mut job = LayoutJob::simple(says.into(), font, color, r.width());
    job.wrap.max_rows = 2;
    let text = ui.painter().layout_job(job);
    let heard = ui.interact(r, ui.scope_id().with(id), Sense::hover());
    heard.widget_info(|| WidgetInfo::labeled(Role::Label, true, says));
    if text.elided {
        heard.on_hover_text(says);
    }
    let at = pos2(r.left(), r.center().y - text.size().y / 2.0);
    ui.painter().galley(at, text, color);
}

fn read_from_top(ui: &Ui, r: Rect, id: &str, says: &str, color: Color32, size: f32) {
    let mut job = LayoutJob::simple(says.into(), look::font(TEXT, size), color, r.width());
    job.sections[0].format.line_height = Some(20.0);
    let text = ui.painter().layout_job(job);
    let heard = ui.interact(r, ui.scope_id().with(id), Sense::hover());
    heard.widget_info(|| WidgetInfo::labeled(Role::Label, true, says));
    ui.painter().galley(r.min, text, color);
}

fn field(
    ui: &mut Ui,
    r: Rect,
    text: &mut String,
    name: &str,
    hint: &str,
    most: usize,
) -> egui::Response {
    ui.painter().rect_filled(r, 6.0, look::HOVER);
    let edit = egui::TextEdit::singleline(text)
        .font(look::font(TEXT, SIZE))
        .text_color(BRIGHT)
        .hint_text(egui::RichText::new(hint).color(MUTED))
        .char_limit(most)
        .frame(egui::Frame::NONE)
        .align(Align2::LEFT_CENTER);
    let response = ui.put(r.shrink2(vec2(10.0, 3.0)), edit);
    response.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, name));
    look::focus(ui.painter(), &response, r, 6.0);
    response
}

/// One of the two licences. `off` says why it cannot be chosen: somebody else wants to be named.
fn choice(
    ui: &Ui,
    r: Rect,
    name: &str,
    about: &str,
    on: bool,
    off: bool,
    must: Option<&Credit>,
) -> bool {
    let p = ui.painter();
    let response = match off {
        true => {
            let by = must.map(|f| &f.by[..]).unwrap_or_default();
            look::idle(
                ui,
                r,
                name,
                &format!("It was made from a piece by {by}, who wants to be named"),
            );
            None
        }
        false => Some(look::press(ui, r, name, Some(on))),
    };
    let hovered = response.as_ref().is_some_and(|r| r.hovered());
    let (ground, edge) = match on {
        true => (look::ACCENT_SOFT, Stroke::new(1.5, look::ACCENT_LIGHT)),
        false if hovered => (look::CHOSEN, Stroke::NONE),
        false => (look::HOVER, Stroke::NONE),
    };
    p.rect(r, 8.0, ground, edge, StrokeKind::Inside);
    let (color, quiet) = match off {
        true => (look::FAINT, look::FAINT),
        false => (BRIGHT, SOFT),
    };
    let at = pos2(r.left() + 12.0, r.top() + 16.0);
    look::text(p, at, Align2::LEFT_CENTER, name, TEXT, SIZE, color);
    let at = pos2(r.left() + 12.0, r.top() + 33.0);
    look::text(p, at, Align2::LEFT_CENTER, about, TEXT, SMALL, quiet);
    response.is_some_and(|response| {
        look::focus(p, &response, r, 8.0);
        response.clicked()
    })
}

/// A box with a tick, and its words. True when it was pressed.
fn check(ui: &Ui, at: egui::Pos2, name: &str, on: bool) -> bool {
    let p = ui.painter();
    let words = p.layout_no_wrap(name.into(), look::font(TEXT, SIZE), BRIGHT);
    let tick = Rect::from_center_size(at + vec2(8.0, 0.0), vec2(16.0, 16.0));
    let size = vec2(26.0 + words.size().x + 6.0, 26.0);
    let r = Rect::from_min_size(pos2(at.x - 4.0, at.y - 13.0), size);
    let id = ui.scope_id().with(name);
    let response = ui.interact(r, id, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), on, name));
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    match on {
        true => {
            p.rect_filled(tick, 4.0, look::ACCENT);
            icon(p, tick.center(), "check", 12.0, look::ON_ACCENT);
        }
        false => {
            let edge = if response.hovered() { SOFT } else { MUTED };
            p.rect(
                tick,
                4.0,
                look::DOCK,
                Stroke::new(1.0, edge),
                StrokeKind::Inside,
            );
        }
    }
    let y = at.y - words.size().y / 2.0;
    p.galley(pos2(tick.right() + 10.0, y), words, BRIGHT);
    look::focus(p, &response, r, 6.0);
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_becomes_a_name_for_people() {
        assert_eq!(named("blue-whale_2"), "Blue whale 2");
        assert_eq!(named("éclair"), "Éclair");
        assert_eq!(named("--"), "");
        assert_eq!(named(&"a".repeat(99)).chars().count(), 60);
    }

    #[test]
    fn what_has_no_room_is_counted() {
        let names = ["Idle", "Hover", "Focus", "Beat"].map(String::from);
        let all = "Its parts and moves: Idle, Hover, Focus, Beat";
        assert_eq!(moves_in(&names, |_| true), all);
        assert_eq!(
            moves_in(&names, |s| s.len() < all.len()),
            "Its parts and moves: Idle, Hover and 2 more"
        );
        // Never no name at all, however narrow it is.
        assert_eq!(
            moves_in(&names, |_| false),
            "Its parts and moves: Idle and 3 more"
        );
    }

    #[test]
    fn every_error_has_a_sentence_and_no_stranger_writes_a_long_one() {
        for name in [
            "unreachable",
            "no_answer",
            "queue_full",
            "too_many_requests",
            "closed",
            "busy",
            "refused",
            "too_old",
            "too_large",
            "already_there",
            "already_sending",
            "cannot_keep",
            "unknown",
            "bad_request",
            "new_one",
            "",
        ] {
            let (says, _) =
                why(&json!({ "error": name, "error_description": "No\nway. ".repeat(90) }));
            assert!(
                says.ends_with(['.', 'y', 'n', 'N', 'w']) || says.len() > 100,
                "{name}: {says}"
            );
            assert!(
                !says.is_empty() && says.len() <= 200 && !says.contains('\n'),
                "{name}: {says}"
            );
        }
        let said = json!({ "error": "refused", "why": "<script> has no place in a drawing", "file": "drawing.svg", "line": 12 });
        assert_eq!(
            why(&said).0,
            "It cannot be shared yet: <script> has no place in a drawing (drawing.svg, line 12)"
        );
        let said = json!({ "error": "queue_full", "retry_after": 7000 });
        assert_eq!(
            why(&said).0,
            "Too many pieces are waiting just now. Try it again in 2 hours."
        );
        // Nothing is promised about the words, which are only kept while the editor runs.
        let said = json!({ "error": "closed" });
        assert_eq!(
            why(&said).0,
            "Nobody can share just now. Try it another day."
        );
        assert_eq!(
            why(&json!({ "error": "bad_request", "field": "by" })).1,
            Some(1)
        );
    }
}
