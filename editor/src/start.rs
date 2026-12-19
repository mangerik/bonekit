//! The start screen: the characters of a folder with their pictures, and the folders that were used before.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime};

use bonekit_play::Character;
use eframe::egui::text::LayoutJob;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, pos2, vec2,
};

use crate::clips;
use crate::icons::icon;
use crate::look::{
    self, BOLD, BRIGHT, FAINT, GAP, GOLD, HIT, MEDIUM, PANEL, RAISED, SHEET, SOFT, TEXT, WELL,
};
use crate::paint::{Canvas, Painter};
use crate::settings;

const SIDE: [f32; 2] = [232.0, 196.0];
const LOOK_AGAIN: Duration = Duration::from_millis(1000);
/// Px of a picture on a card, at most, and between two cards.
const CARD: f32 = 250.0;
const BETWEEN: f32 = 16.0;
/// Below the picture.
const WORDS: f32 = 96.0;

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
    folder: Option<PathBuf>,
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
}

/// Whether a folder holds characters and is none itself.
pub fn has_characters(folder: &Path) -> bool {
    folder.is_dir() && !is_character(folder) && !characters(folder).is_empty()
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
                    card.picture = Some(clips::portrait(painter, &atlas, c, clip, side));
                    card.counts = Some(Ok([c.parents.len(), c.clips.len()]));
                }
                // The last good picture stays.
                Err(n) => card.counts = Some(Err(*n)),
            }
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, whole: Rect, painter: &Painter) -> Option<Pressed> {
        self.refresh(painter, ui.pixels_per_point());
        ui.ctx().request_repaint_after(LOOK_AGAIN);
        let wide = SIDE[usize::from(whole.width() < 1240.0)];
        let side = whole.with_max_x(whole.left() + wide);
        let main = whole.with_min_x(side.right() + 1.0);
        ui.painter().rect_filled(side, 0.0, PANEL);
        ui.painter().rect_filled(main, 0.0, WELL);
        let line = Stroke::new(1.0, GAP);
        ui.painter()
            .vline(side.right() + 0.5, whole.y_range(), line);
        let asked = self.side(ui, side);
        let pressed = match self.folder.is_some() {
            true => self.grid(ui, main),
            false => welcome(ui, main),
        };
        pressed.or(asked)
    }

    /// The folders that were used before.
    fn side(&mut self, ui: &mut Ui, r: Rect) -> Option<Pressed> {
        let p = ui.painter().with_clip_rect(r);
        let sign = Rect::from_min_size(r.min + vec2(16.0, 14.0), vec2(22.0, 22.0));
        look::sign(&p, sign);
        let at = pos2(sign.right() + 9.0, sign.center().y);
        look::text(&p, at, Align2::LEFT_CENTER, "Bonekit", BOLD, 14.0, BRIGHT);
        let version = format!("bonekit {}", env!("CARGO_PKG_VERSION"));
        let at = r.left_bottom() + vec2(18.0, -14.0);
        look::text(&p, at, Align2::LEFT_BOTTOM, &version, TEXT, 11.0, FAINT);
        let folders = self.folders();
        if folders.is_empty() {
            return None;
        }
        let mut y = r.top() + 62.0;
        let at = pos2(r.left() + 18.0, y);
        look::text(&p, at, Align2::LEFT_CENTER, "Folders", MEDIUM, 11.0, FAINT);
        y += 14.0;
        let row =
            |y: f32| Rect::from_min_size(pos2(r.left() + 8.0, y), vec2(r.width() - 16.0, 28.0));
        let mut wanted = None;
        for folder in folders {
            let place = row(y);
            let on = self.folder.as_ref() == Some(&folder);
            let name = short(&folder);
            let response = look::press(ui, place, &name, Some(on));
            if on || response.hovered() {
                p.rect_filled(place, 6.0, RAISED);
            }
            let picture = if on { "folder-open" } else { "folder" };
            icon(
                &p,
                place.left_center() + vec2(17.0, 0.0),
                picture,
                14.0,
                FAINT,
            );
            let inside = p.with_clip_rect(place.with_max_x(place.right() - 6.0));
            let at = place.left_center() + vec2(33.0, 0.0);
            let color = if on { BRIGHT } else { SOFT };
            look::text(&inside, at, Align2::LEFT_CENTER, &name, TEXT, 12.0, color);
            look::focus(&p, &response, place, 6.0);
            let whole = folder.display().to_string();
            if response.on_hover_text(whole).clicked() {
                wanted = Some(folder);
            }
            y += 30.0;
        }
        if let Some(folder) = wanted {
            self.show(&folder);
        }
        let place = row(y);
        let response = look::press(ui, place, "Open a folder", None);
        if response.hovered() {
            p.rect_filled(place, 6.0, RAISED);
        }
        icon(
            &p,
            place.left_center() + vec2(17.0, 0.0),
            "plus",
            14.0,
            FAINT,
        );
        let at = place.left_center() + vec2(33.0, 0.0);
        look::text(
            &p,
            at,
            Align2::LEFT_CENTER,
            "Open a folder",
            TEXT,
            12.0,
            SOFT,
        );
        look::focus(&p, &response, place, 6.0);
        let keys = look::keys("Ctrl+O");
        response
            .on_hover_text(keys)
            .clicked()
            .then_some(Pressed::Ask)
    }

    /// The characters. Above them is the place for making one with words, when that comes.
    fn grid(&self, ui: &mut Ui, r: Rect) -> Option<Pressed> {
        let folder = self.folder.as_ref()?;
        let mut pressed = None;
        let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt("characters"));
        inside.shrink_clip_rect(r);
        let rim = if r.width() > 900.0 { 56.0 } else { 28.0 };
        let wide = r.width() - 2.0 * rim;
        // As many columns as there is room for, never larger than a card may be.
        let columns = ((wide + BETWEEN) / (CARD + BETWEEN)).ceil().max(1.0);
        let size = ((wide + BETWEEN) / columns - BETWEEN).min(CARD);
        let columns = columns as usize;
        let area = ScrollArea::vertical().auto_shrink(false);
        area.show(&mut inside, |ui| {
            let rows = self.cards.len().div_ceil(columns);
            let high = 92.0 + (size + WORDS + BETWEEN) * rows as f32 + 24.0;
            let (whole, _) = ui.allocate_exact_size(vec2(r.width(), high), Sense::hover());
            let p = ui.painter().clone();
            let at = whole.min + vec2(rim, 56.0);
            let end = look::text(&p, at, Align2::LEFT_CENTER, "Characters", BOLD, 20.0, BRIGHT);
            let at = pos2(end.right() + 12.0, at.y + 3.0);
            let end = look::text(&p, at, Align2::LEFT_CENTER, &short(folder), TEXT, 12.0, FAINT);
            let right = whole.left() + rim + columns as f32 * (size + BETWEEN) - BETWEEN;
            if self.cards.len() > 1 && right - end.right() > 160.0 {
                let at = pos2(right, at.y);
                let says = "The last opened first";
                look::text(&p, at, Align2::RIGHT_CENTER, says, TEXT, 12.0, FAINT);
            }
            if self.cards.is_empty() && self.looked.is_some() {
                let at = whole.min + vec2(rim, 104.0);
                let says = "There is no character in this folder. Your agent makes one, or  bonekit new hero  in a terminal.";
                let text = p.layout(says.into(), look::font(TEXT, 13.0), SOFT, wide);
                p.galley(at, text, SOFT);
            }
            for (n, card) in self.cards.iter().enumerate() {
                let (column, row) = ((n % columns) as f32, (n / columns) as f32);
                let at = whole.min
                    + vec2(
                        rim + column * (size + BETWEEN),
                        88.0 + row * (size + WORDS + BETWEEN),
                    );
                let place = Rect::from_min_size(at, vec2(size, size + WORDS));
                let last = self.recent.first() == Some(&card.path);
                if card.ui(ui, place, last) {
                    pressed = Some(Pressed::Character(card.path.clone()));
                }
            }
        });
        pressed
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
        let edge = match (last, response.hovered()) {
            (true, _) => Stroke::new(1.5, GOLD),
            (_, true) => Stroke::new(1.0, SOFT),
            _ => Stroke::new(1.0, look::EDGE),
        };
        p.rect_stroke(r, 10.0, edge, StrokeKind::Inside);
        let left = r.left() + 12.0;
        let y = film.bottom() + 18.0;
        let mut right = r.right() - 12.0;
        if let Some((changed, _)) = self.stamp {
            let at = pos2(right, y);
            let says = ago(changed);
            right = look::text(p, at, Align2::RIGHT_CENTER, &says, TEXT, 11.0, FAINT).left();
        }
        let inside = p.with_clip_rect(p.clip_rect().intersect(r.with_max_x(right - 6.0)));
        let at = pos2(left, y);
        look::text(
            &inside,
            at,
            Align2::LEFT_CENTER,
            &self.name,
            MEDIUM,
            13.0,
            BRIGHT,
        );
        let font = look::font(TEXT, 12.0);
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
                    11.0,
                    FAINT,
                );
            }
            Some(Err(n)) => {
                icon(p, pos2(left + 6.0, y), "triangle-alert", 12.0, HIT);
                let words = if *n == 1 { "mistake" } else { "mistakes" };
                let at = pos2(left + 17.0, y);
                let says = format!("{n} {words}, open it to see");
                look::text(p, at, Align2::LEFT_CENTER, &says, TEXT, 11.0, SOFT);
            }
            Some(Ok([bones, moves])) => {
                icon(p, pos2(left + 6.0, y), "bone", 12.0, FAINT);
                let at = pos2(left + 17.0, y);
                let says = format!("{bones} bones");
                let end = look::text(p, at, Align2::LEFT_CENTER, &says, TEXT, 11.0, FAINT);
                let x = end.right() + 14.0;
                icon(p, pos2(x + 6.0, y), "play", 12.0, FAINT);
                let says = format!("{moves} moves");
                let at = pos2(x + 17.0, y);
                look::text(p, at, Align2::LEFT_CENTER, &says, TEXT, 11.0, FAINT);
            }
        }
        look::focus(p, &response, r, 10.0);
        response.clicked()
    }
}

/// For the very first start.
fn welcome(ui: &Ui, r: Rect) -> Option<Pressed> {
    let p = ui.painter();
    let middle = r.center() - vec2(0.0, 40.0);
    let title = "Drop a character here";
    look::text(p, middle, Align2::CENTER_CENTER, title, BOLD, 22.0, BRIGHT);
    let what = "a folder with drawing.svg and character.toml, a folder of such folders, or a .bonekit file";
    let at = middle + vec2(0.0, 28.0);
    look::text(p, at, Align2::CENTER_CENTER, what, TEXT, 13.0, SOFT);
    let wide = look::button_width(p, "Open a folder", true) + 8.0;
    let r = Rect::from_center_size(middle + vec2(0.0, 72.0), vec2(wide, 32.0));
    let response = look::button(ui, r, Some("folder-open"), "Open a folder", true);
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
        assert!(has_characters(&root.join("characters")));
        assert!(!has_characters(&root.join("characters/kirana")));
        assert!(!has_characters(&root.join("docs")) && !has_characters(&root.join("nowhere")));
        assert_eq!(short(Path::new("/a/b/c")), "b/c");
    }
}
