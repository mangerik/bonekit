//! The start screen: the characters of a folder with their pictures, and the folders that were used before.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime};

use bonekit_play::Character;
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, pos2, vec2,
};

use crate::attach::CHIP;
use crate::chat::Chat;
use crate::clips;
use crate::film::STRIP;
use crate::icons::icon;
use crate::look::{
    self, BOLD, BRIGHT, EDGE, HIT, HOVER, LINE, MEDIUM, MUTED, PANEL, RAISED, SHEET, SIZE, SMALL,
    SOFT, TEXT, WELL, Weight,
};
use crate::paint::{Canvas, Painter};
use crate::settings;

/// As wide as the left column beside a character.
const SIDE: [f32; 2] = [240.0, 200.0];
const LOOK_AGAIN: Duration = Duration::from_millis(1000);
/// Px of a picture on a card, at most, and between two cards.
const CARD: f32 = 250.0;
const BETWEEN: f32 = 14.0;
/// The two titles of this screen, and nothing else in the editor is written so large.
const TITLE: f32 = 17.0;
/// How high the box for a new character is.
const BOX: f32 = 208.0;
/// Below the picture.
const WORDS: f32 = 92.0;

/// When the files of a character were last written, and how long they are together.
type Stamp = Option<(SystemTime, u64)>;

/// What the worker finds out about a character.
struct Found {
    path: PathBuf,
    stamp: Stamp,
    character: Result<Character, usize>,
    about: String,
}

/// What a card shows. Its picture is painted once, large enough for every size of the window.
struct Card {
    path: PathBuf,
    name: String,
    stamp: Stamp,
    /// Asked for, and not there yet.
    waiting: bool,
    about: String,
    /// Bones and moves, or how many mistakes keep it from being built.
    counts: Option<Result<[usize; 2], usize>>,
    picture: Option<Canvas>,
}

pub struct Start {
    pub folder: Option<PathBuf>,
    /// The words for a new character, and its name.
    words: String,
    name: String,
    /// A mascot, and not a character for a game.
    mascot: bool,
    /// Why it could not be made.
    pub trouble: Option<String>,
    /// Characters that were opened before, the last one first.
    recent: Vec<PathBuf>,
    cards: Vec<Card>,
    looked: Option<Instant>,
    jobs: Sender<(PathBuf, Stamp)>,
    found: Receiver<Found>,
}

/// What was pressed.
pub enum Pressed {
    Character(PathBuf),
    /// Asks for a folder with a dialog.
    Ask,
    /// A new character: its name, the words for the agent, and whether it is a mascot.
    Make(String, String, bool),
}

/// Whether a folder is one for characters and none itself. It may still be empty.
pub fn is_home(folder: &Path) -> bool {
    folder.is_dir() && !is_character(folder) && !folder.join("drawing.svg").is_file()
}

fn is_character(folder: &Path) -> bool {
    folder.join("character.toml").is_file()
}

/// The character folders in a folder, or its finished files if it has none. By name.
fn characters(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let all: Vec<PathBuf> = entries.map(|e| e.path()).collect();
    let pick = |wanted: &dyn Fn(&Path) -> bool| {
        let mut some: Vec<PathBuf> = all.iter().filter(|p| wanted(p)).cloned().collect();
        some.sort();
        some
    };
    let folders = pick(&is_character);
    match folders.is_empty() {
        false => folders,
        true => pick(&|p| p.is_file() && p.extension().is_some_and(|e| e == "bonekit")),
    }
}

fn stamp(path: &Path) -> Stamp {
    let files = match path.is_dir() {
        true => ["character.toml", "drawing.svg"]
            .map(|f| path.join(f))
            .to_vec(),
        false => vec![path.to_path_buf()],
    };
    let about = files.iter().filter_map(|f| std::fs::metadata(f).ok());
    let about = about.filter_map(|a| Some((a.modified().ok()?, a.len())));
    about.reduce(|a, b| (a.0.max(b.0), a.1 + b.1))
}

/// The first sentence of character.toml, if it is about this character: "# Kirana, a young explorer. ..."
fn about(text: &str, name: &str) -> String {
    let lines = text.lines().map_while(|l| l.strip_prefix('#'));
    let text = lines.map(str::trim).collect::<Vec<_>>().join(" ");
    let first = text.split(". ").next().unwrap_or_default();
    let first = first.trim_end_matches('.');
    let begins = first.to_lowercase().starts_with(&name.to_lowercase());
    match first.split_once(", ") {
        Some((_, rest)) if begins => {
            let mut rest = rest.to_string();
            if let Some(letter) = rest.get_mut(..1) {
                letter.make_ascii_uppercase();
            }
            rest
        }
        _ => String::new(),
    }
}

fn name_of(path: &Path) -> String {
    let name = path.file_stem().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// The last two names of a path, which is how people tell folders apart.
pub fn short(path: &Path) -> String {
    let names: Vec<_> = path.iter().rev().take(2).collect();
    let names: Vec<String> = names
        .into_iter()
        .rev()
        .map(|n| n.to_string_lossy().into_owned())
        .collect();
    names.join("/").replace("//", "/")
}

/// How long ago, in words.
fn ago(since: SystemTime) -> String {
    let hours = since.elapsed().map_or(0, |d| d.as_secs() / 3600);
    match hours {
        0 => "just now".into(),
        1..=23 => format!("{hours} h ago"),
        24..=47 => "1 day ago".into(),
        _ => format!("{} days ago", hours / 24),
    }
}

fn find(path: PathBuf, stamp: Stamp) -> Found {
    let name = name_of(&path);
    let bytes = match path.is_dir() {
        true => bonekit_core::compile_folder(&path)
            .map(|c| c.bytes)
            .map_err(|problems| problems.len()),
        false => std::fs::read(&path).map_err(|_| 1),
    };
    let character = bytes.and_then(|b| Character::read(&b).map_err(|_| 1));
    let text = std::fs::read_to_string(path.join("character.toml")).unwrap_or_default();
    Found {
        about: about(&text, &name),
        path,
        stamp,
        character,
    }
}

impl Start {
    pub fn new(ctx: &egui::Context) -> Start {
        let (jobs, inbox) = channel::<(PathBuf, Stamp)>();
        let (outbox, found) = channel();
        let ctx = ctx.clone();
        // Beside the window, one after the other, so that it can be used while a large folder is read.
        std::thread::spawn(move || {
            while let Ok((path, stamp)) = inbox.recv() {
                if outbox.send(find(path, stamp)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
        let recent = settings::recent();
        let mut start = Start {
            folder: None,
            words: String::new(),
            name: String::new(),
            mascot: false,
            trouble: None,
            recent,
            cards: vec![],
            looked: None,
            jobs,
            found,
        };
        let last = start.folders().into_iter().next();
        if let Some(folder) = last {
            start.show(&folder);
        }
        start
    }

    /// The folders of the characters that were opened before, and the one in view.
    fn folders(&self) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = vec![];
        let own = self.recent.iter().filter_map(|p| p.parent());
        let all = self.folder.as_deref().into_iter().chain(own);
        for folder in all.filter(|f| f.is_dir()) {
            if !out.iter().any(|f| f == folder) {
                out.push(folder.into());
            }
        }
        out.truncate(8);
        // The one in view keeps its place in the list when another one is pressed.
        out.sort_by_key(|f| {
            let at = self.recent.iter().position(|p| p.parent() == Some(f));
            at.unwrap_or(usize::MAX)
        });
        out
    }

    /// Shows the characters of this folder.
    pub fn show(&mut self, folder: &Path) {
        let whole = folder.canonicalize().unwrap_or_else(|_| folder.into());
        self.folder = Some(whole);
        self.cards.clear();
        self.looked = None;
    }

    /// Takes a character that was opened to the front of the list.
    pub fn remember(&mut self, character: &Path) {
        self.recent.retain(|p| p != character);
        self.recent.insert(0, character.into());
        self.recent.truncate(40);
        settings::set_recent(&self.recent);
        if let Some(folder) = character.parent() {
            self.show(folder);
        }
    }

    /// The character that was asked for is made.
    pub fn made(&mut self) {
        self.words.clear();
        self.name.clear();
        self.trouble = None;
    }

    /// Whether every card has its picture.
    pub fn settled(&self) -> bool {
        self.looked.is_some() && self.cards.iter().all(|c| !c.waiting)
    }

    /// Looks now and then what is in the folder, and takes what the worker has found.
    fn refresh(&mut self, painter: &Painter, zoom: f32) {
        if let Some(folder) = &self.folder
            && self.looked.is_none_or(|t| t.elapsed() >= LOOK_AGAIN)
        {
            let mut old = std::mem::take(&mut self.cards);
            for path in characters(folder) {
                let now = stamp(&path);
                let at = old.iter().position(|c| c.path == path);
                let mut card = match at {
                    Some(i) => old.swap_remove(i),
                    None => Card {
                        name: name_of(&path),
                        path,
                        stamp: None,
                        waiting: false,
                        about: String::new(),
                        counts: None,
                        picture: None,
                    },
                };
                if card.stamp != now || card.counts.is_none() && !card.waiting {
                    card.stamp = now;
                    card.waiting = true;
                    // The worker lives as long as this does.
                    let _ = self.jobs.send((card.path.clone(), now));
                }
                self.cards.push(card);
            }
            // Those that were opened last come first, the others by name.
            let recent = &self.recent;
            self.cards.sort_by_key(|c| {
                let at = recent.iter().position(|p| *p == c.path);
                at.unwrap_or(usize::MAX)
            });
        }
        if self.looked.is_none_or(|t| t.elapsed() >= LOOK_AGAIN) {
            self.looked = Some(Instant::now());
        }
        while let Ok(found) = self.found.try_recv() {
            let same = |c: &&mut Card| c.path == found.path && c.stamp == found.stamp;
            let Some(card) = self.cards.iter_mut().find(same) else {
                continue;
            };
            card.waiting = false;
            card.about = found.about;
            match &found.character {
                Ok(c) => {
                    let side = (CARD * zoom).round() as u32;
                    let atlas = painter.atlas(c);
                    let clip = c.clip("idle").unwrap_or(0);
                    card.picture = Some(clips::portrait(painter, &atlas, c, clip, [side; 2]));
                    card.counts = Some(Ok([c.parents.len(), c.clips.len()]));
                }
                // The last good picture stays.
                Err(n) => card.counts = Some(Err(*n)),
            }
        }
    }

    pub fn ui(
        &mut self,
        ui: &mut Ui,
        whole: Rect,
        painter: &Painter,
        chat: &mut Chat,
    ) -> Option<Pressed> {
        self.refresh(painter, ui.pixels_per_point());
        ui.ctx().request_repaint_after(LOOK_AGAIN);
        let wide = SIDE[usize::from(whole.width() < 1240.0)];
        let side = whole.with_max_x(whole.left() + wide);
        let main = whole.with_min_x(side.right() + 1.0);
        ui.painter().rect_filled(side, 0.0, PANEL);
        ui.painter().rect_filled(main, 0.0, WELL);
        look::hair_down(ui.painter(), side.right(), whole.y_range(), LINE);
        let asked = self.side(ui, side, chat);
        self.page(ui, main, chat).or(asked)
    }

    /// The folders that were used before.
    fn side(&mut self, ui: &mut Ui, r: Rect, chat: &Chat) -> Option<Pressed> {
        let p = ui.painter().with_clip_rect(r);
        let sign = Rect::from_min_size(r.min + vec2(12.0, 10.5), vec2(22.0, 22.0));
        look::sign(&p, sign);
        let at = pos2(sign.right() + 9.0, sign.center().y);
        look::text(&p, at, Align2::LEFT_CENTER, "Bonekit", BOLD, SIZE, BRIGHT);
        look::hair_across(&p, r.x_range(), r.top() + 43.0, LINE);
        let version = format!("bonekit {}", env!("CARGO_PKG_VERSION"));
        let at = r.left_bottom() + vec2(14.0, -14.0);
        look::text(&p, at, Align2::LEFT_BOTTOM, &version, TEXT, SMALL, MUTED);
        if let Some(agent) = chat.agent() {
            let font = look::font(TEXT, SMALL);
            let text = "It starts when you write to it, in the folder of the character.";
            let text = p.layout(text.into(), font, MUTED, r.width() - 36.0);
            let high = text.size().y + 36.0;
            let low = r.left_bottom() + vec2(8.0, -38.0);
            let card = Rect::from_min_size(low - vec2(0.0, high), vec2(r.width() - 16.0, high));
            p.rect_filled(card, 10.0, RAISED);
            p.circle_filled(card.min + vec2(13.0, 17.0), 3.0, look::GOOD);
            let says = format!("{} is here", agent.name);
            let at = card.min + vec2(24.0, 17.0);
            look::text(&p, at, Align2::LEFT_CENTER, &says, MEDIUM, SIZE, BRIGHT);
            p.galley(card.min + vec2(10.0, 27.0), text, MUTED);
        }
        let folders = self.folders();
        if folders.is_empty() {
            return None;
        }
        let mut y = r.top() + 62.0;
        let at = pos2(r.left() + look::RIM, y);
        look::text(&p, at, Align2::LEFT_CENTER, "Folders", BOLD, SIZE, BRIGHT);
        y += 18.0;
        let size = vec2(r.width() - 12.0, look::ROW);
        let row = |y: f32| Rect::from_min_size(pos2(r.left() + 6.0, y), size);
        let mut wanted = None;
        for folder in folders {
            let place = row(y);
            let on = self.folder.as_ref() == Some(&folder);
            let name = short(&folder);
            let response = look::press(ui, place, &name, Some(on));
            if on || response.hovered() {
                p.rect_filled(place, 6.0, HOVER);
            }
            let picture = if on { "folder-open" } else { "folder" };
            icon(
                &p,
                place.left_center() + vec2(17.0, 0.0),
                picture,
                14.0,
                MUTED,
            );
            let (weight, color) = if on { (MEDIUM, BRIGHT) } else { (TEXT, SOFT) };
            let font = look::font(weight, SIZE);
            let mut job = LayoutJob::simple_singleline(name, font, color);
            job.wrap = TextWrapping::truncate_at_width(place.width() - 41.0);
            let text = p.layout_job(job);
            let at = pos2(place.left() + 33.0, place.center().y - text.size().y / 2.0);
            p.galley(at, text, color);
            look::focus(&p, &response, place, 6.0);
            let whole = folder.display().to_string();
            if response.on_hover_text(whole).clicked() {
                wanted = Some(folder);
            }
            y += look::ROW;
        }
        if let Some(folder) = wanted {
            self.show(&folder);
        }
        let place = row(y);
        let response = look::press(ui, place, "Open a folder", None);
        if response.hovered() {
            p.rect_filled(place, 6.0, HOVER);
        }
        icon(
            &p,
            place.left_center() + vec2(17.0, 0.0),
            "plus",
            14.0,
            MUTED,
        );
        let at = place.left_center() + vec2(33.0, 0.0);
        look::text(
            &p,
            at,
            Align2::LEFT_CENTER,
            "Open a folder",
            TEXT,
            SIZE,
            SOFT,
        );
        look::focus(&p, &response, place, 6.0);
        let keys = look::keys("Ctrl+O");
        response
            .on_hover_text(keys)
            .clicked()
            .then_some(Pressed::Ask)
    }

    /// The box for a new character, and below it the characters that are there.
    fn page(&mut self, ui: &mut Ui, r: Rect, chat: &mut Chat) -> Option<Pressed> {
        let mut pressed = None;
        let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt("characters"));
        inside.shrink_clip_rect(r);
        let rim = if r.width() > 900.0 { 48.0 } else { 24.0 };
        let wide = r.width() - 2.0 * rim;
        // As many columns as there is room for, never larger than a card may be.
        let columns = ((wide + BETWEEN) / (CARD + BETWEEN)).ceil().max(1.0);
        let size = ((wide + BETWEEN) / columns - BETWEEN).min(CARD);
        let columns = columns as usize;
        let area = ScrollArea::vertical().auto_shrink(false);
        area.show(&mut inside, |ui| {
            let rows = self.cards.len().div_ceil(columns);
            let top = 86.0 + BOX;
            let high = top + 92.0 + (size + WORDS + BETWEEN) * rows as f32 + 24.0;
            let (whole, _) = ui.allocate_exact_size(vec2(r.width(), high), Sense::hover());
            let left = whole.left() + rim;
            let across = columns as f32 * (size + BETWEEN) - BETWEEN;
            let place = Rect::from_min_size(
                pos2(left, whole.top() + 28.0),
                vec2(across.max(wide.min(900.0)), 58.0 + BOX),
            );
            pressed = self.make(ui, place, chat);
            let below = whole.with_min_y(whole.top() + top);
            pressed = pressed.take().or(self.grid(ui, below, left, size, columns));
        });
        pressed
    }

    /// Saying who it is makes a character.
    fn make(&mut self, ui: &mut Ui, r: Rect, chat: &mut Chat) -> Option<Pressed> {
        let p = ui.painter().clone();
        let at = r.min + vec2(0.0, 18.0);
        let title = "Make a character";
        let end = look::text(&p, at, Align2::LEFT_CENTER, title, BOLD, TITLE, BRIGHT);
        let kinds = ["For a game", "A mascot"];
        let size = vec2(look::choices_width(&p, &kinds, false), look::BUTTON);
        let place = Rect::from_min_size(pos2(end.right() + 16.0, at.y - size.y / 2.0), size);
        let on = usize::from(self.mascot);
        if let Some(kind) = look::choices(ui, place, &kinds, &[], &[], on) {
            self.mascot = kind == 1;
        }
        let at = r.min + vec2(0.0, 42.0);
        let lead = "Say who it is. Add a sketch for the look, or a film for a move. Your agent draws it and makes it move.";
        look::text(&p, at, Align2::LEFT_CENTER, lead, TEXT, SIZE, SOFT);
        let card = r
            .with_min_y(r.top() + 62.0)
            .with_max_y(r.top() + 62.0 + BOX);
        p.rect_filled(card, 12.0, RAISED);
        let how = if r.width() > 760.0 { 300.0 } else { 0.0 };
        let inner = card.with_max_x(card.right() - how);
        if how > 0.0 {
            what_happens_next(&p, card.with_min_x(inner.right()), self.mascot);
        }
        p.rect_stroke(card, 12.0, Stroke::new(1.0, EDGE), StrokeKind::Inside);
        let inner = inner.shrink2(vec2(14.0, 12.0));
        let bar = inner.with_min_y(inner.bottom() - look::BUTTON);
        // Pictures stand at the left, and a film beside them.
        let chips = match (chat.attached.is_empty(), chat.film.is_none()) {
            (true, true) => 0.0,
            (_, true) => CHIP + 12.0,
            _ => STRIP + 8.0,
        };
        let field = inner.with_max_y(bar.top() - 10.0 - chips);
        let mut pressed = None;
        if chat.agent().is_some() {
            self.words_for_it(ui, field);
            if chips > 0.0 {
                let row = bar
                    .with_min_y(bar.top() - chips)
                    .with_max_y(bar.top() - 12.0);
                let film = chat.film.is_some();
                let right = if film {
                    row.right() - 360.0
                } else {
                    row.right()
                };
                chat.chips(
                    ui,
                    row.with_max_x(right - 12.0),
                    !film || chat.attached.len() < 3,
                );
                chat.strip(ui, row.with_min_x(right.max(row.left())));
            }
            pressed = self.make_it(ui, bar, chat);
        } else {
            // The name of the agent at the right is all that stands in the bar.
            let field = inner;
            let mut page = ui.new_child(UiBuilder::new().max_rect(field).id_salt("no agent"));
            page.shrink_clip_rect(field);
            page.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ScrollArea::vertical()
                .auto_shrink(false)
                .show(&mut page, |ui| chat.nothing_said(ui));
        }
        let free = if chat.agent().is_some() { 104.0 } else { 0.0 };
        // Its right end stands beside the button, as wide as it was painted last.
        let right = bar.right() - free;
        let wide = Some(chat.button.width())
            .filter(|w| *w > 0.0)
            .unwrap_or(150.0);
        let at = pos2(right - wide, bar.center().y);
        chat.who(ui, at, right);
        if chat.menu {
            // Upwards there is more room than below.
            chat.list(ui, r.with_max_x(right), None);
        }
        pressed
    }

    fn words_for_it(&mut self, ui: &mut Ui, r: Rect) {
        let name = "Who is it?";
        let font = look::font(TEXT, SIZE);
        let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt("words"));
        inside.shrink_clip_rect(r);
        let edit = ScrollArea::vertical()
            .auto_shrink(false)
            .show(&mut inside, |ui| {
                let edit = egui::TextEdit::multiline(&mut self.words)
                    .font(font)
                    .text_color(BRIGHT)
                    .frame(egui::Frame::NONE)
                    .desired_width(r.width())
                    .desired_rows(4);
                ui.add(edit)
            });
        let role = egui::Role::TextInput;
        edit.inner
            .widget_info(|| egui::WidgetInfo::labeled(role, true, name));
        if self.words.is_empty() {
            let hint = match self.mascot {
                true => {
                    "A cheerful teapot for our tea shop. It waves, pours a cup and takes a bow."
                }
                false => {
                    "A small owl courier with a satchel and a scarf that trails behind. It walks, runs, jumps and pecks."
                }
            };
            let text = ui
                .painter()
                .layout(hint.into(), look::font(TEXT, SIZE), MUTED, r.width());
            ui.painter().with_clip_rect(r).galley(r.min, text, MUTED);
        }
    }

    /// The name, which is also that of the folder, and the button.
    fn make_it(&mut self, ui: &mut Ui, bar: Rect, chat: &mut Chat) -> Option<Pressed> {
        let p = ui.painter().clone();
        let add = Rect::from_min_size(
            bar.min,
            vec2(look::button_width(&p, "Picture", true), look::BUTTON),
        );
        if look::button(ui, add, Some("image"), "Picture", Weight::Ghost).clicked() {
            chat.ask_for_pictures(ui.ctx());
        }
        let size = vec2(look::button_width(&p, "Film", true), look::BUTTON);
        let add = Rect::from_min_size(add.right_top() + vec2(6.0, 0.0), size);
        if look::button(ui, add, Some("film"), "Film", Weight::Ghost).clicked() {
            chat.ask_for_a_film(ui.ctx());
        }
        let at = add.right_center() + vec2(18.0, 0.0);
        let end = look::text(&p, at, Align2::LEFT_CENTER, "Name", TEXT, SIZE, SOFT);
        // It gives way to the name of the agent.
        let room = bar.right() - 104.0 - chat.button.width() - 12.0 - end.right() - 10.0;
        let size = vec2(room.clamp(70.0, 130.0), look::BUTTON);
        let r = Rect::from_min_size(pos2(end.right() + 10.0, bar.top()), size);
        p.rect_filled(r, 6.0, look::CHOSEN.gamma_multiply(0.7));
        let free = self.free_name();
        let edit = egui::TextEdit::singleline(&mut self.name)
            .font(look::font(TEXT, SIZE))
            .text_color(BRIGHT)
            .frame(egui::Frame::NONE)
            .align(Align2::LEFT_CENTER);
        let response = ui.put(r.shrink2(vec2(8.0, 3.0)), edit);
        let says = "Name of the character";
        let role = egui::Role::TextInput;
        response.widget_info(|| egui::WidgetInfo::labeled(role, true, says));
        if self.name.is_empty() {
            let at = r.left_center() + vec2(8.0, 0.0);
            look::text(&p, at, Align2::LEFT_CENTER, &free, TEXT, SIZE, MUTED);
        }
        let name = if self.name.is_empty() {
            free
        } else {
            self.name.clone()
        };
        let fits = name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        let taken = self.folder.as_ref().is_some_and(|f| f.join(&name).exists());
        let trouble = match (fits, taken) {
            (false, _) => Some("Letters, digits, _ and - only".into()),
            (_, true) => Some("This name is taken".into()),
            _ => self.trouble.clone().or(chat.trouble.clone()),
        };
        if let Some(trouble) = &trouble {
            let at = pos2(r.right() + 10.0, bar.center().y);
            look::text(&p, at, Align2::LEFT_CENTER, trouble, TEXT, SMALL, HIT);
        }
        let wide = look::button_width(&p, "Make it", true);
        let r = Rect::from_min_size(bar.right_top() - vec2(wide, 0.0), vec2(wide, look::BUTTON));
        let read = chat.pictures().is_some();
        let ready = !self.words.trim().is_empty() && fits && !taken && read;
        let weight = if ready { Weight::Solid } else { Weight::Ghost };
        let response = look::button(ui, r, Some("arrow-right"), "Make it", weight);
        (response.clicked() && ready)
            .then(|| Pressed::Make(name, self.words.trim().into(), self.mascot))
    }

    /// A name that no character here has.
    fn free_name(&self) -> String {
        let taken = |name: &String| self.folder.as_ref().is_some_and(|f| f.join(name).exists());
        let first = if self.mascot { "mascot" } else { "hero" };
        let more = (2..).map(|n| format!("{first}{n}"));
        let mut names = std::iter::once(first.to_string()).chain(more);
        names
            .find(|n| !taken(n))
            .expect("there is always another number")
    }

    /// The characters.
    fn grid(
        &self,
        ui: &mut Ui,
        whole: Rect,
        left: f32,
        size: f32,
        columns: usize,
    ) -> Option<Pressed> {
        let p = ui.painter().clone();
        let Some(folder) = &self.folder else {
            return welcome(ui, whole.min + vec2(left - whole.left(), 40.0));
        };
        let mut pressed = None;
        let at = pos2(left, whole.top() + 50.0);
        let end = look::text(
            &p,
            at,
            Align2::LEFT_CENTER,
            "Characters",
            BOLD,
            TITLE,
            BRIGHT,
        );
        let at = pos2(end.right() + 10.0, at.y + 1.0);
        let says = short(folder);
        let end = look::text(&p, at, Align2::LEFT_CENTER, &says, TEXT, SIZE, MUTED);
        let right = left + columns as f32 * (size + BETWEEN) - BETWEEN;
        if self.cards.len() > 1 && right - end.right() > 160.0 {
            let at = pos2(right, at.y);
            let says = "The last opened first";
            look::text(&p, at, Align2::RIGHT_CENTER, says, TEXT, SIZE, MUTED);
        }
        if self.cards.is_empty() && self.looked.is_some() {
            let at = pos2(left, whole.top() + 78.0);
            let says = "There is no character in this folder yet.";
            look::text(&p, at, Align2::LEFT_TOP, says, TEXT, SIZE, SOFT);
        }
        for (n, card) in self.cards.iter().enumerate() {
            let (column, row) = ((n % columns) as f32, (n / columns) as f32);
            let at = pos2(
                left + column * (size + BETWEEN),
                whole.top() + 78.0 + row * (size + WORDS + BETWEEN),
            );
            let place = Rect::from_min_size(at, vec2(size, size + WORDS));
            let last = self.recent.first() == Some(&card.path);
            if card.ui(ui, place, last) {
                pressed = Some(Pressed::Character(card.path.clone()));
            }
        }
        pressed
    }
}

fn what_happens_next(p: &egui::Painter, r: Rect, mascot: bool) {
    look::hair_down(p, r.left(), (r.top() + 1.0)..=(r.bottom() - 1.0), LINE);
    let at = r.min + vec2(16.0, 21.0);
    let title = "What happens next";
    look::text(p, at, Align2::LEFT_CENTER, title, BOLD, SIZE, BRIGHT);
    let mut y = r.top() + 38.0;
    for (picture, what, about) in [
        (
            "pen-tool",
            "Your agent draws it",
            "Parts as vector shapes, one file you can open anywhere.",
        ),
        (
            "bone",
            "It adds bones and moves",
            match mascot {
                true => "It idles, waves, cheers, and does what you name.",
                false => "Idle, walk, run, jump, attack, and the ones you name.",
            },
        ),
        (
            "eye",
            "You watch and correct",
            "Every change is marked, and you can take it back.",
        ),
    ] {
        icon(p, pos2(r.left() + 23.5, y + 9.0), picture, 15.0, MUTED);
        let at = pos2(r.left() + 40.0, y + 9.0);
        look::text(p, at, Align2::LEFT_CENTER, what, MEDIUM, SIZE, BRIGHT);
        let text = p.layout(
            about.into(),
            look::font(TEXT, 12.0),
            MUTED,
            r.width() - 54.0,
        );
        let high = text.size().y;
        p.galley(pos2(r.left() + 40.0, y + 18.0), text, MUTED);
        y += 18.0 + high + 6.0;
    }
}

impl Card {
    /// `last` is the one that was opened last.
    fn ui(&self, ui: &Ui, r: Rect, last: bool) -> bool {
        let response = look::press(ui, r, &format!("Open {}", self.name), None);
        if !ui.is_rect_visible(r) {
            return false;
        }
        let p = ui.painter();
        let light = if response.hovered() { RAISED } else { PANEL };
        p.rect_filled(r, 10.0, light);
        let film = r.with_max_y(r.top() + r.width());
        let round = CornerRadius {
            nw: 10,
            ne: 10,
            sw: 0,
            se: 0,
        };
        p.rect_filled(film, round, SHEET);
        if let Some(picture) = &self.picture {
            p.image(picture.id, film, look::whole(), Color32::WHITE);
        }
        // The one that was opened last stands first, and a brighter edge says so.
        let edge = match last || response.hovered() {
            true => Stroke::new(1.0, MUTED),
            false => Stroke::new(1.0, EDGE),
        };
        p.rect_stroke(r, 10.0, edge, StrokeKind::Inside);
        let left = r.left() + 12.0;
        let y = film.bottom() + 18.0;
        let mut right = r.right() - 12.0;
        if let Some((changed, _)) = self.stamp {
            let at = pos2(right, y);
            let says = ago(changed);
            right = look::text(p, at, Align2::RIGHT_CENTER, &says, TEXT, SMALL, MUTED).left();
        }
        let inside = p.with_clip_rect(p.clip_rect().intersect(r.with_max_x(right - 6.0)));
        let at = pos2(left, y);
        look::text(
            &inside,
            at,
            Align2::LEFT_CENTER,
            &self.name,
            BOLD,
            SIZE,
            BRIGHT,
        );
        let font = look::font(TEXT, SIZE);
        let mut job = LayoutJob::simple(self.about.clone(), font, SOFT, r.width() - 24.0);
        job.wrap.max_rows = 2;
        p.galley(pos2(left, y + 12.0), p.layout_job(job), SOFT);
        let y = y + 60.0;
        match &self.counts {
            None => {
                let at = pos2(left, y);
                look::text(
                    p,
                    at,
                    Align2::LEFT_CENTER,
                    "Is being read",
                    TEXT,
                    SMALL,
                    MUTED,
                );
            }
            Some(Err(n)) => {
                icon(p, pos2(left + 6.0, y), "triangle-alert", 12.0, HIT);
                let words = if *n == 1 { "mistake" } else { "mistakes" };
                let at = pos2(left + 17.0, y);
                let says = format!("{n} {words}, open it to see");
                look::text(p, at, Align2::LEFT_CENTER, &says, TEXT, SMALL, SOFT);
            }
            Some(Ok([bones, moves])) => {
                icon(p, pos2(left + 6.0, y), "bone", 12.0, MUTED);
                let at = pos2(left + 17.0, y);
                let says = format!("{bones} bones");
                let end = look::text(p, at, Align2::LEFT_CENTER, &says, TEXT, SMALL, MUTED);
                let x = end.right() + 14.0;
                icon(p, pos2(x + 6.0, y), "play", 12.0, MUTED);
                let says = format!("{moves} moves");
                let at = pos2(x + 17.0, y);
                look::text(p, at, Align2::LEFT_CENTER, &says, TEXT, SMALL, MUTED);
            }
        }
        look::focus(p, &response, r, 10.0);
        response.clicked()
    }
}

/// For the very first start, when no folder is known.
fn welcome(ui: &Ui, at: egui::Pos2) -> Option<Pressed> {
    let p = ui.painter();
    let title = "Or drop a character here";
    look::text(p, at, Align2::LEFT_CENTER, title, BOLD, TITLE, BRIGHT);
    let what = "A folder with drawing.svg and character.toml, a folder of such folders, or a .bonekit file";
    let below = at + vec2(0.0, 26.0);
    look::text(p, below, Align2::LEFT_CENTER, what, TEXT, SIZE, SOFT);
    let wide = look::button_width(p, "Open a folder", true);
    let r = Rect::from_min_size(at + vec2(0.0, 46.0), vec2(wide, look::BUTTON));
    let response = look::button(ui, r, Some("folder-open"), "Open a folder", Weight::Solid);
    response.clicked().then_some(Pressed::Ask)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_who_it_is_in_the_words_of_the_file() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../characters");
        let of = |id: &str| {
            let text = std::fs::read_to_string(root.join(id).join("character.toml"));
            about(&text.unwrap(), id)
        };
        assert_eq!(of("kirana"), "A young explorer");
        assert_eq!(of("oren"), "The orange cat");
        assert!(of("jalak").starts_with("A Bali starling on a skeleton of its own"));
        // What is said there is not about the character.
        assert_eq!(of("_template"), "");
        assert_eq!(about("# Hero\n[character]", "hero"), "");
    }

    #[test]
    fn finds_characters_and_nothing_else() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let names = |folder: &str| -> Vec<String> {
            characters(&root.join(folder))
                .iter()
                .map(|p| name_of(p))
                .collect()
        };
        assert!(names("characters").contains(&"kirana".to_string()));
        assert!(names("godot/characters").contains(&"naga".to_string()));
        assert!(is_home(&root.join("characters")) && is_home(&root.join("docs")));
        assert!(!is_home(&root.join("characters/kirana")) && !is_home(&root.join("nowhere")));
        assert_eq!(short(Path::new("/a/b/c")), "b/c");
    }
}
