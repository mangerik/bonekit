//! What is new, once after an update and whenever somebody asks for it in the settings. The words are in editor/news.toml
//! and the picture in editor/news, both in this program: nothing here opens a network.

use std::sync::mpsc::{Receiver, channel};

use bonekit_play::Character;
use eframe::egui::emath::GuiRounding as _;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Key, Modifiers, Pos2, Rect, Role, ScrollArea, Sense,
    Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};

use crate::app::above_all;
use crate::icons::icon;
use crate::look::{
    self, ACCENT_LIGHT, BOLD, BRIGHT, GOOD, MUTED, SIZE, SMALL, SOFT, TEXT, TITLE, Weight,
};
use crate::paint::Painter;
use crate::thing::Thing;
use crate::update::{again, read, step};

pub const NAME: &str = "What's new";
pub const OWN: &str = env!("CARGO_PKG_VERSION");
const CHANGES: &str = "https://bonekit.com/changelog/";
/// The left side, with the picture.
const LEFT: f32 = 300.0;
const FOOT: f32 = 65.0;
/// Where the lines begin, behind their icons.
const IN: f32 = 24.0;

/// A line, and a quiet one below it.
type Said = [String; 2];

#[derive(Clone)]
struct Version {
    name: String,
    /// What has to be done after the update, what is new, and what is mended.
    says: [Vec<Said>; 3],
}

/// What the card wants from the window.
#[derive(PartialEq)]
pub enum Asked {
    Close,
    /// This address, in the browser.
    Open(String),
    /// Somebody wants to draw at once.
    Try,
}

pub struct News {
    /// From this version back to the oldest one that is told.
    all: Vec<Version>,
    /// The version that was here before, if that is known.
    had: Option<String>,
    /// Somebody has asked for it, and has not missed anything.
    asked: bool,
    picture: Said,
    thing: Option<Thing>,
    making: Option<Receiver<Character>>,
}

/// The versions of this program, newest first, and the words below the picture.
fn all() -> (Vec<Version>, Said) {
    let table: toml::Table = toml::from_str(include_str!("../news.toml")).expect("a test reads it");
    let word = |v: &toml::Value| v.as_str().unwrap_or_default().to_string();
    let said = |v: &toml::Value| [0, 1].map(|i| v.get(i).map_or(String::new(), word));
    let versions = table["version"].as_array().into_iter().flatten();
    let versions = versions.map(|v| Version {
        name: word(&v["name"]),
        says: ["do", "new", "mended"].map(|what| {
            let lines = v.get(what).and_then(|w| w.as_array());
            lines.into_iter().flatten().map(said).collect()
        }),
    });
    let picture = &table["picture"];
    let picture = ["title", "about"].map(|name| word(&picture[name]));
    (versions.collect(), picture)
}

impl News {
    /// What `own` has brought since `seen`, the last version that was here. That is None where an older version ran, which
    /// did not write it down. Nothing if `own` is not newer.
    pub fn since(seen: Option<&str>, own: &str) -> Option<News> {
        let (versions, picture) = all();
        let from = versions.iter().position(|v| v.name == own)?;
        let to = match seen {
            Some(seen) => versions.iter().position(|v| v.name == seen)?,
            None => from + 1,
        };
        (from < to).then(|| News {
            all: versions[from..to].to_vec(),
            had: seen.map(String::from),
            asked: false,
            picture,
            thing: None,
            making: None,
        })
    }

    /// This version and all before it, for somebody who asks.
    pub fn every() -> News {
        let (mut all, picture) = all();
        let from = all.iter().position(|v| v.name == OWN).unwrap_or(0);
        News {
            all: all.split_off(from),
            had: None,
            asked: true,
            picture,
            thing: None,
            making: None,
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, whole: Rect, painter: &Painter, calm: bool) -> Option<Asked> {
        let mut inside = above_all(ui, whole, NAME);
        let ui = &mut inside;
        let size = vec2(760.0, 630.0).min(whole.size() - vec2(24.0, 24.0));
        let r = Rect::from_center_size(whole.center(), size).round_ui();
        look::float_round(ui.painter(), r, look::CARD);
        let left = r.with_max_x(r.left() + LEFT);
        let mut asked = self.beside(ui, left, painter, calm);
        let right = Rect::from_min_max(pos2(left.right() + 20.0, r.top()), r.max);
        words(ui, right.min + vec2(0.0, 38.0), NAME, (BOLD, TITLE, BRIGHT));
        let own = &self.all[0].name;
        let now = match &self.had {
            Some(had) => format!("Now {own}. You had {had}."),
            None => format!("Now {own}."),
        };
        words(ui, right.min + vec2(0.0, 63.0), &now, (TEXT, SIZE, MUTED));
        self.list(
            ui,
            right
                .with_min_y(r.top() + 88.0)
                .with_max_y(r.bottom() - FOOT),
        );

        let foot = r.bottom() - FOOT;
        look::hair_across(ui.painter(), left.right()..=r.right(), foot, look::LINE);
        let y = foot + FOOT / 2.0;
        if changelog(ui, pos2(right.left(), y)) {
            asked = Some(Asked::Open(CHANGES.into()));
        }
        let place = Rect::from_center_size(pos2(r.right() - 62.0, y), vec2(76.0, 30.0));
        let got = look::button(ui, place, None, "Got it", Weight::Solid).clicked();
        let close = Rect::from_center_size(r.right_top() + vec2(-28.0, 28.0), vec2(26.0, 26.0));
        let close = look::tool(ui, close, "x", "Close", "", None).clicked();
        // Return is for the button that has the keyboard, if one has it.
        let free = ui.memory(|m| m.focused().is_none());
        let key = ui.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::Escape)
                || free && i.consume_key(Modifiers::NONE, Key::Enter)
        });
        asked.or((got || close || key).then_some(Asked::Close))
    }

    /// The picture with its words, and the way to try it.
    fn beside(&mut self, ui: &mut Ui, r: Rect, painter: &Painter, calm: bool) -> Option<Asked> {
        let ctx = ui.ctx().clone();
        let round = CornerRadius {
            nw: look::CARD as u8,
            sw: look::CARD as u8,
            ne: 0,
            se: 0,
        };
        let p = ui.painter();
        p.rect_filled(r, round, look::PANEL);
        let dots = |from: f32, to: f32| {
            let count = ((to - from) / 20.0) as usize;
            (1..count).map(move |i| from + 20.0 * i as f32)
        };
        for y in dots(r.top(), r.bottom()) {
            for x in dots(r.left(), r.right()) {
                p.circle_filled(pos2(x, y), 0.8, look::white(0.09));
            }
        }
        p.vline(r.right(), r.y_range(), Stroke::new(1.0, look::LINE));

        let (words_at, inner) = (r.bottom() - 129.0, r.width() - 56.0);
        if self.thing.is_none() && self.making.is_none() {
            let (outbox, inbox) = channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = outbox.send(drawing());
                ctx.request_repaint();
            });
            self.making = Some(inbox);
        }
        if let Some(made) = self.making.as_ref().and_then(|m| m.try_recv().ok()) {
            self.thing = Some(Thing::new(painter, made));
            self.making = None;
        }
        let place = r.with_max_y(words_at - 24.0).shrink(30.0);
        let id = ui.scope_id().with("picture");
        let picture = ui.interact(place, id, Sense::hover());
        picture.widget_info(|| WidgetInfo::labeled(Role::Image, true, &self.picture[0]));
        if let Some(thing) = &mut self.thing {
            let at = thing.fit(place);
            thing.pass(step(ui), None, at, calm);
            thing.paint(painter, &ui.painter().with_clip_rect(r), at);
            if thing.awake() && !calm {
                again(&ctx, painter);
            }
        }
        let [title, about] = &self.picture;
        let at = pos2(r.left() + 28.0, words_at);
        words(ui, at, title, (BOLD, 14.0, BRIGHT));
        lines(ui, at + vec2(0.0, 17.0), inner, about, (TEXT, SIZE, SOFT));
        let place = Rect::from_min_size(pos2(at.x, r.bottom() - 62.0), vec2(82.0, 30.0));
        let tried = look::button(ui, place, None, "Try it", Weight::Ghost).clicked();
        tried.then_some(Asked::Try)
    }

    /// Everything that is told, one below the other.
    fn list(&self, ui: &mut Ui, r: Rect) {
        let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt("news"));
        inside.shrink_clip_rect(r);
        // The keys of a page that is read, and none of them leaves a button.
        let by = ui.input_mut(|i| {
            let page = r.height() - 40.0;
            let keys = [
                (Key::ArrowDown, 48.0),
                (Key::ArrowUp, -48.0),
                (Key::PageDown, page),
                (Key::PageUp, -page),
                (Key::End, 1e5),
                (Key::Home, -1e5),
            ];
            let pressed =
                keys.map(|(key, by)| i.count_and_consume_key(Modifiers::NONE, key) as f32 * by);
            pressed.iter().sum::<f32>()
        });
        let area = ScrollArea::vertical().auto_shrink(false);
        let shown = area.show(&mut inside, |ui| {
            if by != 0.0 {
                ui.scroll_with_delta(vec2(0.0, -by));
            }
            let from = ui.max_rect().min;
            let wide = r.width() - 28.0;
            let mut y = from.y + 2.0;
            let tasks: Vec<&Said> = self.all.iter().flat_map(|v| &v.says[0]).collect();
            if !tasks.is_empty() && !self.asked {
                y = after(
                    ui,
                    Rect::from_min_size(pos2(from.x, y), vec2(wide, 0.0)),
                    &tasks,
                ) + 14.0;
            }
            for (i, version) in self.all.iter().enumerate() {
                if i > 0 {
                    look::hair_across(ui.painter(), from.x..=from.x + wide, y + 9.0, look::LINE);
                    y += 31.0;
                    let name = words(ui, pos2(from.x, y), &version.name, (BOLD, SIZE, BRIGHT));
                    if !self.asked {
                        let at = pos2(name.right() + 13.0, y);
                        words(ui, at, "you missed this one", (TEXT, SMALL, MUTED));
                    }
                    y += 12.0;
                }
                // Who reads it later finds what had to be done with the version it belongs to.
                let first = if self.asked { 0 } else { 1 };
                for which in first..3 {
                    let says = &version.says[which];
                    let (name, sign, color) = [
                        ("After the update", "triangle-alert", ACCENT_LIGHT),
                        ("New", "sparkle", ACCENT_LIGHT),
                        ("Mended", "check", GOOD),
                    ][which];
                    if says.is_empty() {
                        continue;
                    }
                    y += 16.0;
                    let title = words(ui, pos2(from.x, y), name, (BOLD, SIZE, color));
                    let count = says.len().to_string();
                    let at = pos2(title.right() + 7.0, y);
                    words(ui, at, &count, (TEXT, SIZE, MUTED));
                    y += 18.0;
                    for [line, quiet] in says {
                        let at = pos2(from.x + 7.0, y + 8.0);
                        let color = if which == 2 { SOFT } else { color };
                        icon(ui.painter(), at, sign, 13.0, color);
                        let at = pos2(from.x + IN, y);
                        y = lines(ui, at, wide - IN, line, (TEXT, SIZE, BRIGHT)) + 4.0;
                        let at = pos2(from.x + IN, y);
                        y = lines(ui, at, wide - IN, quiet, (TEXT, SMALL, MUTED)) + 13.0;
                    }
                }
            }
            ui.allocate_space(vec2(wide, y + 8.0 - from.y));
        });
        look::fade(ui.painter(), &shown, look::RAISED);
    }
}

/// The box with what has to be done now. `r` has no height yet. Gives where it ends.
fn after(ui: &Ui, r: Rect, tasks: &[&Said]) -> f32 {
    let ground = ui.painter().add(egui::Shape::Noop);
    let edge = ui.painter().add(egui::Shape::Noop);
    let sign = r.min + vec2(20.0, 22.0);
    icon(ui.painter(), sign, "triangle-alert", 14.0, ACCENT_LIGHT);
    let x = r.left() + 36.0;
    let title = "Do this after the update";
    words(ui, pos2(x, sign.y), title, (BOLD, SIZE, ACCENT_LIGHT));
    let (mut y, wide) = (r.top() + 40.0, r.width() - 50.0);
    for [line, quiet] in tasks {
        y = lines(ui, pos2(x, y), wide, line, (TEXT, SIZE, BRIGHT)) + 5.0;
        y = lines(ui, pos2(x, y), wide, quiet, (TEXT, SMALL, SOFT)) + 10.0;
    }
    let r = r.with_max_y(y);
    let line = Stroke::new(1.0, ACCENT_LIGHT.gamma_multiply(0.45));
    let ground_of = egui::Shape::rect_filled(r, 10.0, look::ACCENT_SOFT);
    ui.painter().set(ground, ground_of);
    let edge_of = egui::Shape::rect_stroke(r, 10.0, line, StrokeKind::Inside);
    ui.painter().set(edge, edge_of);
    y
}

/// One line, whose middle is at `at`.
fn words(ui: &Ui, at: Pos2, says: &str, how: (&'static str, f32, Color32)) -> Rect {
    let (weight, size, color) = how;
    let r = look::text(
        ui.painter(),
        at,
        Align2::LEFT_CENTER,
        says,
        weight,
        size,
        color,
    );
    heard(ui, r, says);
    r
}

/// As many lines as it takes, from `at` down. Gives where they end.
fn lines(ui: &Ui, at: Pos2, wide: f32, says: &str, how: (&'static str, f32, Color32)) -> f32 {
    let (weight, size, color) = how;
    let p = ui.painter();
    let all = p.layout(says.into(), look::font(weight, size), color, wide);
    let r = Rect::from_min_size(at, all.size());
    p.galley(at, all, color);
    heard(ui, r, says);
    r.bottom()
}

/// Also for whoever hears the window.
fn heard(ui: &Ui, r: Rect, says: &str) {
    let id = ui.scope_id().with((says, r.top() as i32));
    let words = ui.interact(r, id, Sense::hover());
    words.widget_info(|| WidgetInfo::labeled(Role::Label, true, says));
}

/// The way to everything that was ever changed.
fn changelog(ui: &Ui, at: Pos2) -> bool {
    let name = "Full changelog";
    let font = look::font(TEXT, SIZE);
    let wide = ui
        .painter()
        .layout_no_wrap(name.into(), font, SOFT)
        .size()
        .x;
    let r = Rect::from_min_size(at - vec2(0.0, 13.0), vec2(wide + 24.0, 26.0));
    let response = look::press(ui, r, name, None).on_hover_cursor(egui::CursorIcon::PointingHand);
    let color = if response.hovered() { BRIGHT } else { SOFT };
    look::text(
        ui.painter(),
        at,
        Align2::LEFT_CENTER,
        name,
        TEXT,
        SIZE,
        color,
    );
    let sign = pos2(at.x + wide + 14.0, at.y);
    icon(ui.painter(), sign, "external-link", 12.0, color);
    look::focus(ui.painter(), &response, r.expand2(vec2(4.0, 0.0)), 6.0);
    response.clicked()
}

fn drawing() -> Character {
    read(
        "news",
        include_str!("../news/character.toml"),
        include_str!("../news/drawing.svg"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_version_says_what_is_new() {
        let (versions, picture) = all();
        let own = versions.iter().find(|v| v.name == OWN);
        let own = own.expect("editor/news.toml has nothing about this version");
        assert!(own.says.iter().any(|s| !s.is_empty()), "{OWN} is empty");
        // Short enough for the place that they have.
        assert!(picture[0].len() <= 28 && picture[1].len() <= 90);
        for v in &versions {
            // Nobody reads a longer list.
            assert!(v.says[1].len() <= 4, "{}", v.name);
            for [line, quiet] in v.says.iter().flatten() {
                assert!((8..=62).contains(&line.len()), "{}: {line}", v.name);
                assert!(
                    (8..=62 * quiet.lines().count()).contains(&quiet.len()),
                    "{}: {quiet}",
                    v.name
                );
                assert!(line.ends_with('.') && quiet.ends_with('.'), "{line}");
            }
        }
        let bones = drawing().parents.len();
        assert!(bones > 1);
    }

    #[test]
    fn the_newest_stands_first() {
        let number = |v: &Version| -> Vec<u32> {
            let parts = v.name.split(['.', '-']);
            // A version without a word behind it comes after those with one.
            let word = |p: &str| p.parse().unwrap_or(0);
            let all: Vec<u32> = parts.map(word).collect();
            [all.clone(), vec![u32::from(all.len() == 3)]].concat()
        };
        let (versions, _) = all();
        for two in versions.windows(2) {
            let (newer, older) = (number(&two[0]), number(&two[1]));
            assert!(
                newer[..3] > older[..3] || newer[3..] > older[3..],
                "{}",
                two[0].name
            );
        }
    }

    #[test]
    fn tells_what_was_missed_and_nothing_twice() {
        let names = |seen: Option<&str>, own: &str| -> Vec<String> {
            let news = News::since(seen, own).map_or(vec![], |n| n.all);
            news.into_iter()
                .map(|v| v.name.replace("0.1.0-alpha.", ""))
                .collect()
        };
        let v = |n: u32| format!("0.1.0-alpha.{n}");
        assert_eq!(names(Some(&v(16)), &v(19)), ["19", "18", "17"]);
        assert_eq!(names(Some(&v(18)), &v(19)), ["19"]);
        assert_eq!(names(Some(&v(19)), &v(19)), [""; 0]);
        // One that did not write down which it was.
        assert_eq!(names(None, &v(19)), ["19"]);
        // Somebody has gone back, or has tried one that this one does not know.
        assert_eq!(names(Some(&v(19)), &v(18)), [""; 0]);
        assert_eq!(names(Some("0.2.0"), &v(19)), [""; 0]);
    }
}
