//! The start screen: a field in which a new character is asked for, the characters of a folder, each on a small stage of
//! its own, and at the left the folders that were used before, the agent and the way to the settings.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime};

use bonekit_core::Finished;
use bonekit_play::Character;
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Rect, ScrollArea, Sense, Stroke, StrokeKind, TextureId,
    Ui, UiBuilder, pos2, vec2,
};

use crate::acp;
use crate::agents::SERVICE;
use crate::attach::CHIP;
use crate::chat::Chat;
use crate::chat::service::Stand;
use crate::chat_panel::service;
use crate::clips;
use crate::film::STRIP;
use crate::icons::icon;
use crate::look::{
    self, BOLD, BRIGHT, EDGE, FAINT, HIT, MEDIUM, MUTED, PANEL, RAISED, SIZE, SMALL, SOFT, TEXT,
    TITLE, WELL, Weight,
};
use crate::paint::{Atlas, Canvas, Painter, View};
use crate::playback::Playback;
use crate::report;
use crate::settings;
use crate::shelf::{Shelf, Taken};
use crate::thing::{self, Thing};

/// As wide as the left column beside a character.
pub const SIDE: [f32; 2] = [240.0, 200.0];
const LOOK_AGAIN: Duration = Duration::from_millis(1000);
/// Px of a stage, at most, and between two of them, across and down.
const CARD: f32 = 250.0;
const BETWEEN: [f32; 2] = [20.0, 28.0];
/// Below the stage.
const WORDS: f32 = 66.0;
/// The most that a card about Bonekit AI takes.
const CARD_WIDE: f32 = 420.0;
/// Who the new character is stands in larger letters than everything around it.
const SAID: f32 = 16.0;
const PAD: f32 = 16.0;

/// When the files of a character were last written, and how long they are together.
type Stamp = Option<(SystemTime, u64)>;

/// What the worker finds out about a character.
struct Found {
    path: PathBuf,
    stamp: Stamp,
    character: Result<Character, usize>,
    about: String,
    wall: Color32,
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
    /// To let it move while the pointer is on it.
    character: Option<(Character, Atlas)>,
    /// In the place of both for what is drawn for a page.
    thing: Option<Thing>,
    wall: Color32,
}

/// The character under the pointer, which moves.
struct Live {
    path: PathBuf,
    stamp: Stamp,
    play: Playback,
    view: View,
    canvas: Canvas,
}

/// What a new one is for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum For {
    Game,
    Mascot,
    /// A drawn control, icon or loader, `kind = "ui"`.
    Component,
}

pub struct Start {
    pub folder: Option<PathBuf>,
    /// The words for a new character, and its name.
    words: String,
    name: String,
    kind: For,
    /// The keyboard goes into the field for the words.
    wants_words: bool,
    /// Why it could not be made.
    pub trouble: Option<String>,
    /// Characters that were opened before, the last one first.
    recent: Vec<PathBuf>,
    /// Folders that were opened as such, the last one first.
    opened: Vec<PathBuf>,
    /// The folder has just changed, and its row has to come into view.
    comes: bool,
    cards: Vec<Card>,
    live: Option<Live>,
    /// The finished components, from when this screen is first seen.
    pub shelf: Option<Shelf>,
    looked: Option<Instant>,
    jobs: Sender<(PathBuf, Stamp)>,
    found: Receiver<Found>,
}

/// Said when nothing was written, until something is.
const NOBODY: &str = "Describe it first, in a few words";

/// What was pressed.
pub enum Pressed {
    Character(PathBuf),
    /// A finished component, to make one's own.
    Take(&'static Finished),
    /// Asks for a folder with a dialog.
    Ask,
    /// A new character: its name, the words for the agent, and what it is for.
    Make(String, String, For),
    Settings,
    Report,
    /// The page of Bonekit AI in the settings.
    Account,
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

/// A path for reading: `~` is the home folder, and of one with more than `most` letters the middle is left out.
pub fn brief(path: &Path, most: usize) -> String {
    let path = &acp::plain(path);
    let home = std::env::home_dir().filter(|h| !h.as_os_str().is_empty());
    let (start, rest) = match home.as_deref().and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) => ("~", rest),
        None => ("", path.as_path()),
    };
    let slash = std::path::MAIN_SEPARATOR;
    let whole = match start {
        "" => path.display().to_string(),
        _ => format!("{start}{slash}{}", rest.display()),
    };
    if whole.chars().count() <= most {
        return whole;
    }
    let names: Vec<_> = rest.iter().map(|n| n.to_string_lossy()).collect();
    let end = names[names.len().saturating_sub(2)..].join(&slash.to_string());
    format!("{start}{slash}…{slash}{end}")
}

/// How long ago, in words.
pub fn ago(since: SystemTime) -> String {
    let hours = since.elapsed().map_or(0, |d| d.as_secs() / 3600);
    match hours {
        0 => "just now".into(),
        1..=23 => format!("{hours} h ago"),
        24..=47 => "1 day ago".into(),
        _ => format!("{} days ago", hours / 24),
    }
}

/// The wall behind a character, in a quiet colour that lies opposite to its own ones, so that it stands out from it.
pub fn wall(c: &Character) -> Color32 {
    const LIGHT: f32 = 66.0;
    const COLOR: f32 = 20.0;
    let frame = c.frame(&c.pose(c.clip("idle").unwrap_or(0), 0.0), None);
    let [wide, high] = [c.file.head.atlas.width, c.file.head.atlas.height].map(|n| n as usize);
    let (mut sum, mut all) = ([0.0; 3], 0.0);
    for corners in frame.indices.as_chunks::<3>().0 {
        let [a, b, c_] = corners.map(|i| frame.vertices[i as usize]);
        let side = |v: bonekit_play::Vertex| [v.at[0] - a.at[0], v.at[1] - a.at[1]];
        let ([bx, by], [cx, cy]) = (side(b), side(c_));
        let size = (bx * cy - by * cx).abs();
        let place = |axis: usize, all: usize| {
            let middle = (a.uv[axis] + b.uv[axis] + c_.uv[axis]) / 3.0;
            ((middle * all as f32) as usize).min(all - 1)
        };
        let at = 4 * (place(1, high) * wide + place(0, wide));
        let color = [0, 1, 2, 3].map(|i| f32::from(c.colors[at + i]));
        let part = size * color[3];
        (0..3).for_each(|i| sum[i] += part * color[i]);
        all += part;
    }
    let mean = sum.map(|n| n / f32::max(all, 1.0));
    let grey = mean.iter().sum::<f32>() / 3.0;
    let away = mean.map(|n| n - grey);
    let most = away.iter().fold(0.0, |a: f32, n| a.max(n.abs()));
    // What has hardly a colour itself gets hardly any.
    let much = COLOR / most.max(COLOR);
    let [r, g, b] = away.map(|n| (LIGHT - n * much) as u8);
    Color32::from_rgb(r, g, b)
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
        wall: character.as_ref().map_or(RAISED, wall),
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
            kind: For::Game,
            wants_words: false,
            trouble: None,
            recent,
            opened: settings::folders(),
            comes: false,
            cards: vec![],
            live: None,
            shelf: None,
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

    /// The folders that were opened, those of the characters that were, and the one in view.
    pub fn folders(&self) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = vec![];
        let own = self.recent.iter().filter_map(|p| p.parent());
        let all = self.folder.as_deref().into_iter().chain(own);
        let all = all.chain(self.opened.iter().map(PathBuf::as_path));
        for folder in all.filter(|f| f.is_dir()) {
            if !out.iter().any(|f| f == folder) {
                out.push(folder.into());
            }
        }
        // The one in view keeps its place in the list when another one is pressed.
        out.sort_by_key(|f| {
            let at = self.recent.iter().position(|p| p.parent() == Some(f));
            let opened = || self.opened.iter().position(|p| p == f);
            let last = || opened().map_or(usize::MAX, |i| self.recent.len() + i);
            at.unwrap_or_else(last)
        });
        out
    }

    /// Shows the characters of this folder.
    pub fn show(&mut self, folder: &Path) {
        let whole = folder.canonicalize().unwrap_or_else(|_| folder.into());
        self.folder = Some(whole);
        self.comes = true;
        self.cards.clear();
        self.live = None;
        self.looked = None;
    }

    /// Shows a folder that somebody has opened, which stays in the list from now on.
    pub fn keep(&mut self, folder: &Path) {
        self.show(folder);
        if let Some(folder) = self.folder.clone() {
            self.opened.retain(|p| *p != folder);
            self.opened.insert(0, folder);
            self.opened.truncate(40);
            settings::set_folders(&self.opened);
        }
    }

    /// Takes a folder out of the list. What is in it stays as it is.
    pub fn forget(&mut self, folder: &Path) {
        self.recent.retain(|p| p.parent() != Some(folder));
        settings::set_recent(&self.recent);
        self.opened.retain(|p| p != folder);
        settings::set_folders(&self.opened);
        if self.folder.as_deref() == Some(folder) {
            self.folder = None;
            self.cards.clear();
            self.live = None;
            if let Some(next) = self.folders().first().cloned() {
                self.show(&next);
            }
        }
    }

    /// Takes a character that was opened to the front of the list.
    pub fn remember(&mut self, character: &Path) {
        self.recent.retain(|p| p != character);
        self.recent.insert(0, character.into());
        self.recent.truncate(40);
        settings::set_recent(&self.recent);
        match character.parent() {
            // Its cards are still right, and only their order is another one.
            Some(folder) if self.folder.as_deref() == Some(folder) => self.looked = None,
            Some(folder) => self.show(folder),
            None => {}
        }
    }

    /// Somebody wants to say who a new character is.
    pub fn ask_who(&mut self, kind: For) {
        self.kind = kind;
        self.wants_words = true;
    }

    /// The character that was asked for is made.
    pub fn made(&mut self) {
        self.words.clear();
        self.name.clear();
        self.trouble = None;
    }

    /// Where a new folder belongs: the one in view, unless that holds finished files, which it would take the place of.
    pub fn place(&self) -> Option<&Path> {
        let files = self.cards.iter().any(|c| c.path.is_file());
        self.folder.as_deref().filter(|_| !files)
    }

    /// Whether every card and every component has its picture.
    pub fn settled(&self) -> bool {
        let shelf = self.shelf.as_ref().is_some_and(Shelf::ready);
        shelf && self.looked.is_some() && self.cards.iter().all(|c| !c.waiting)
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
                        character: None,
                        thing: None,
                        wall: RAISED,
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
            match found.character {
                Ok(c) if thing::is_ui(&c) => {
                    card.counts = Some(Ok([c.parents.len(), c.clips.len()]));
                    card.wall = RAISED;
                    (card.picture, card.character) = (None, None);
                    card.thing = Some(Thing::new(painter, c));
                }
                Ok(c) => {
                    card.thing = None;
                    let side = (CARD * zoom).round() as u32;
                    let atlas = painter.atlas(&c);
                    let clip = c.clip("idle").unwrap_or(0);
                    card.picture = Some(clips::portrait(painter, &atlas, &c, clip, [side; 2]));
                    card.counts = Some(Ok([c.parents.len(), c.clips.len()]));
                    card.wall = found.wall;
                    card.character = Some((c, atlas));
                }
                // The last good picture stays.
                Err(n) => card.counts = Some(Err(n)),
            }
        }
    }

    /// `calm` if nothing should move, not even under the pointer.
    pub fn ui(
        &mut self,
        ui: &mut Ui,
        whole: Rect,
        painter: &Painter,
        chat: &mut Chat,
        home: &Path,
        calm: bool,
    ) -> Option<Pressed> {
        self.refresh(painter, ui.pixels_per_point());
        ui.ctx().request_repaint_after(LOOK_AGAIN);
        let wide = SIDE[usize::from(whole.width() < 1240.0)];
        let side = whole.with_max_x(whole.left() + wide);
        let main = whole.with_min_x(side.right());
        ui.painter().rect_filled(side, 0.0, PANEL);
        ui.painter().rect_filled(main, 0.0, WELL);
        let asked = self.side(ui, side, chat);
        self.page(ui, main, painter, chat, home, calm).or(asked)
    }

    /// The folders that were used before, and at the lower end the agent and the settings.
    fn side(&mut self, ui: &mut Ui, r: Rect, chat: &Chat) -> Option<Pressed> {
        let mut pressed = None;
        let p = ui.painter().with_clip_rect(r);
        let logo = Rect::from_min_size(r.min + vec2(14.0, 14.0), vec2(24.0, 24.0));
        look::logo(&p, logo);
        let at = pos2(logo.right() + 10.0, logo.center().y);
        look::text(&p, at, Align2::LEFT_CENTER, "Bonekit", BOLD, 14.0, BRIGHT);
        let size = vec2(r.width() - 16.0, look::ROW + 2.0);
        let row = |y: f32| Rect::from_min_size(pos2(r.left() + 8.0, y), size);
        let y = r.top() + 72.0;
        let at = pos2(r.left() + 18.0, y);
        look::text(&p, at, Align2::LEFT_CENTER, "Folders", MEDIUM, SMALL, MUTED);
        let plus = Rect::from_center_size(pos2(r.right() - 22.0, y), vec2(28.0, 28.0));
        let keys = look::keys("Ctrl+O");
        if look::tool(ui, plus, "plus", "Open a folder", &keys, None).clicked() {
            pressed = Some(Pressed::Ask);
        }
        let low = r.bottom() - 12.0 - 3.0 * (look::ROW + 4.0);
        let mut wanted = None;
        let folders = self.folders();
        let list = Rect::from_x_y_ranges(r.x_range(), y + 18.0..=low - 4.0);
        let mut inside = ui.new_child(UiBuilder::new().max_rect(list).id_salt("folders"));
        inside.shrink_clip_rect(list);
        let area = ScrollArea::vertical().auto_shrink(false);
        let shown = area.show(&mut inside, |ui| {
            let high = folders.len() as f32 * (look::ROW + 4.0);
            let (all, _) = ui.allocate_exact_size(vec2(list.width(), high), Sense::hover());
            for (i, folder) in folders.into_iter().enumerate() {
                let place = row(all.top() + i as f32 * (look::ROW + 4.0));
                let on = self.folder.as_ref() == Some(&folder);
                if on && std::mem::take(&mut self.comes) {
                    look::into_view(ui, place);
                }
                let picture = if on { "folder-open" } else { "folder" };
                // Two folders may be shown with the same name.
                let entry = |ui: &mut Ui| look::entry(ui, place, picture, &short(&folder), "", on);
                let response = ui.push_id(&folder, entry).inner;
                let whole = acp::shown(&folder);
                if response.on_hover_text(whole).clicked() {
                    wanted = Some(folder);
                }
            }
        });
        look::fade(inside.painter(), &shown, PANEL);
        if let Some(folder) = wanted {
            self.show(&folder);
        }
        let place = row(low);
        let (name, state) = match (chat.agent(), chat.was_told()) {
            (Some(agent), _) if chat.uses_service() => {
                let out = chat.signed_out_of_service();
                (
                    agent.name.clone(),
                    if out { "Not signed in" } else { "In use" },
                )
            }
            (Some(agent), true) => (agent.name.clone(), "In use"),
            (Some(agent), false) => (agent.name.clone(), "Connect"),
            (None, _) if chat.found.agents.is_empty() => ("No agent yet".into(), "Connect"),
            (None, _) => ("No agent yet".into(), "Choose"),
        };
        let sign = chat.agent().map(|a| format!("@{}", a.sign()));
        let sign = sign.as_deref().unwrap_or("bot");
        if look::entry(ui, place, sign, &name, state, false).clicked() {
            pressed = Some(match chat.uses_service() {
                true => Pressed::Account,
                false => Pressed::Settings,
            });
        }
        let keys = look::keys("Ctrl+,");
        let place = row(low + look::ROW + 4.0);
        if look::entry(ui, place, "settings", "Settings", &keys, false).clicked() {
            pressed = Some(Pressed::Settings);
        }
        let place = row(low + 2.0 * (look::ROW + 4.0));
        if look::entry(ui, place, "flag", report::NAME, "", false).clicked() {
            pressed = Some(Pressed::Report);
        }
        pressed
    }

    /// The field for a new character, and below it the characters that are there.
    fn page(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        painter: &Painter,
        chat: &mut Chat,
        home: &Path,
        calm: bool,
    ) -> Option<Pressed> {
        let mut pressed = None;
        let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt("characters"));
        inside.shrink_clip_rect(r);
        let rim = if r.width() > 900.0 { 40.0 } else { 24.0 };
        let wide = r.width() - 2.0 * rim;
        // As many columns as there is room for, never larger than a card may be.
        let columns = ((wide + BETWEEN[0]) / (CARD + BETWEEN[0])).ceil().max(1.0);
        let size = ((wide + BETWEEN[0]) / columns - BETWEEN[0]).min(CARD);
        let columns = columns as usize;
        let area = ScrollArea::vertical().auto_shrink(false);
        area.show(&mut inside, |ui| {
            let high = self.high(ui, wide, chat);
            let rows = self.cards.len().div_ceil(columns).max(1) as f32;
            let stand = chat.stand(None, ui.ctx());
            let card = match &stand {
                Some(Stand::Card(card)) => Some((card, wide.min(CARD_WIDE))),
                _ => None,
            };
            let card = card.map(|(card, wide)| (card, vec2(wide, service::high(ui, card, wide))));
            let extra = card.as_ref().map_or(0.0, |(_, size)| size.y + 12.0);
            let top = rim + high + 40.0 + extra;
            let shelf = top;
            let top = shelf + Shelf::high(wide) + 36.0;
            let all = top + 44.0 + (size + WORDS + BETWEEN[1]) * rows;
            let (whole, _) = ui.allocate_exact_size(vec2(r.width(), all), Sense::hover());
            let field = Rect::from_min_size(whole.min + vec2(rim, rim), vec2(wide, high));
            pressed = self.make(ui, field, chat, stand.as_ref());
            if let Some((card, size)) = card {
                let place = Rect::from_min_size(field.left_bottom() + vec2(0.0, 12.0), size);
                if let Some(act) = service::show(ui, place, card) {
                    chat.act(act, ui.ctx());
                }
            }
            let place = whole.min + vec2(rim, shelf);
            let place = Rect::from_min_size(place, vec2(wide, Shelf::high(wide)));
            let home = self.place().unwrap_or(home).to_path_buf();
            let shelf = self.shelf.get_or_insert_with(|| Shelf::new(ui.ctx()));
            let taken = shelf.ui(ui, place, painter, &home, calm);
            match taken {
                Some(Taken::One(one)) => pressed = Some(Pressed::Take(one)),
                Some(Taken::Own) => {
                    self.ask_who(For::Component);
                    ui.scroll_to_rect(field, None);
                    // Nobody is there yet who could make it.
                    if chat.agent().is_none() {
                        pressed = Some(Pressed::Settings);
                    }
                }
                None => {}
            }
            let below = Rect::from_min_max(whole.min + vec2(rim, top), whole.max - vec2(rim, 0.0));
            pressed = pressed
                .take()
                .or(self.grid(ui, below, size, columns, painter, calm));
        });
        if chat.menu {
            // Over the characters, which are painted after the field.
            chat.list(&mut inside, r, None);
        }
        pressed
    }

    /// How high the field for a new character is: it grows with what is written, and with what goes along.
    fn high(&self, ui: &Ui, wide: f32, chat: &Chat) -> f32 {
        if chat.agent().is_none() {
            return 104.0;
        }
        let font = look::font(TEXT, SAID);
        let line = ui.fonts_mut(|f| f.row_height(&font));
        let text = ui
            .painter()
            .layout(self.words.clone(), font, BRIGHT, wide - 2.0 * PAD);
        let words = text.size().y.clamp(2.0 * line, 6.0 * line);
        PAD + words + chips(chat) + 14.0 + look::BUTTON + 12.0
    }

    /// Saying who it is makes a character.
    fn make(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        chat: &mut Chat,
        stand: Option<&Stand>,
    ) -> Option<Pressed> {
        let p = ui.painter().clone();
        p.rect_filled(r, 12.0, RAISED);
        if chat.agent().is_none() {
            p.rect_stroke(r, 12.0, Stroke::new(1.0, EDGE), StrokeKind::Inside);
            return no_agent(ui, r, chat);
        }
        let inner = Rect::from_min_max(r.min + vec2(PAD, PAD), r.max - vec2(12.0, 12.0));
        let bar = inner
            .with_min_y(inner.bottom() - look::BUTTON)
            .with_min_x(r.left() + 12.0);
        let extra = chips(chat);
        let field = inner
            .with_max_y(bar.top() - 14.0 - extra)
            .with_max_x(r.right() - PAD);
        let typed = self.words_for_it(ui, field);
        let edge = if typed { FAINT } else { EDGE };
        p.rect_stroke(r, 12.0, Stroke::new(1.0, edge), StrokeKind::Inside);
        if extra > 0.0 {
            let row = field
                .with_min_y(bar.top() - extra)
                .with_max_y(bar.top() - 12.0);
            // Pictures stand at the left, and a film beside them.
            let film = chat.film.is_some();
            let right = if film {
                row.right() - 360.0
            } else {
                row.right()
            };
            let names = !film || chat.attached.len() < 3;
            chat.chips(ui, row.with_max_x(right - 12.0), names);
            chat.strip(ui, row.with_min_x(right.max(row.left())));
        }
        self.make_it(ui, bar, chat, stand)
    }

    /// Whether somebody types in it.
    fn words_for_it(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let name = "What should it be?";
        let font = look::font(TEXT, SAID);
        let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt("words"));
        inside.shrink_clip_rect(r);
        let edit = ScrollArea::vertical()
            .auto_shrink(false)
            .show(&mut inside, |ui| {
                let edit = egui::TextEdit::multiline(&mut self.words)
                    .font(font.clone())
                    .text_color(BRIGHT)
                    .frame(egui::Frame::NONE)
                    .desired_width(r.width())
                    .desired_rows(2);
                ui.add(edit)
            });
        if std::mem::take(&mut self.wants_words) {
            edit.inner.request_focus();
        }
        let role = egui::Role::TextInput;
        edit.inner
            .widget_info(|| egui::WidgetInfo::labeled(role, true, name));
        if self.words.is_empty() {
            let hint = match self.kind {
                For::Mascot => {
                    "Describe a mascot: a cheerful teapot for our tea shop that waves, pours a cup and takes a bow"
                }
                For::Component => {
                    "Describe a UI component: a switch with a cat that falls asleep when it is off"
                }
                For::Game => {
                    "Describe a character: a small owl courier with a satchel and a scarf that trails behind"
                }
            };
            let text = ui.painter().layout(hint.into(), font, MUTED, r.width());
            ui.painter().with_clip_rect(r).galley(r.min, text, MUTED);
        }
        edit.inner.has_focus()
    }

    /// What kind it is, what goes along, its name, which is also that of the folder, the agent, and the button.
    fn make_it(
        &mut self,
        ui: &mut Ui,
        bar: Rect,
        chat: &mut Chat,
        stand: Option<&Stand>,
    ) -> Option<Pressed> {
        let p = ui.painter().clone();
        let kinds = match bar.width() < 760.0 {
            true => ["Game", "Mascot", "UI"],
            false => ["For a game", "A mascot", "UI component"],
        };
        let size = vec2(look::choices_width(&p, &kinds, false), look::BUTTON);
        let place = Rect::from_min_size(bar.min, size);
        let all = [For::Game, For::Mascot, For::Component];
        let on = all.iter().position(|k| *k == self.kind).unwrap_or(0);
        if let Some(kind) = look::choices(ui, place, &kinds, &[], &[], on) {
            self.kind = all[kind];
        }
        let square = |x: f32| Rect::from_min_size(pos2(x, bar.top()), vec2(28.0, 28.0));
        let add = square(place.right() + 8.0);
        if look::tool(ui, add, "image", "Add a picture", "", None).clicked() {
            chat.ask_for_pictures(ui.ctx());
        }
        let add = square(add.right() + 2.0);
        if look::tool(ui, add, "film", "Add a film", "", None).clicked() {
            chat.ask_for_a_film(ui.ctx());
        }
        let wide = look::button_width(&p, "Make it", true);
        let button =
            Rect::from_min_size(bar.right_top() - vec2(wide, 0.0), vec2(wide, look::BUTTON));
        // The right end of the agent stands beside the button, and it is as wide as it was painted last.
        let right = button.left() - 8.0;
        let agent = Some(chat.button.width()).filter(|w| *w > 0.0);
        let agent = pos2(right - agent.unwrap_or(150.0), bar.center().y);
        let at = add.right_center() + vec2(12.0, 0.0);
        let end = look::text(&p, at, Align2::LEFT_CENTER, "Name", TEXT, SIZE, MUTED);
        // It gives way to the name of the agent.
        let room = agent.x - 12.0 - end.right() - 8.0;
        let size = vec2(room.clamp(70.0, 150.0), look::BUTTON);
        let r = Rect::from_min_size(pos2(end.right() + 8.0, bar.top()), size);
        p.rect_filled(r, 6.0, look::HOVER);
        let free = self.free_name();
        let edit = egui::TextEdit::singleline(&mut self.name)
            .font(look::font(TEXT, SIZE))
            .text_color(BRIGHT)
            .frame(egui::Frame::NONE)
            .align(Align2::LEFT_CENTER);
        let response = ui.put(r.shrink2(vec2(8.0, 3.0)), edit);
        let says = "Its name";
        let role = egui::Role::TextInput;
        response.widget_info(|| egui::WidgetInfo::labeled(role, true, says));
        if self.name.is_empty() {
            let at = r.left_center() + vec2(8.0, 0.0);
            look::text(&p, at, Align2::LEFT_CENTER, &free, TEXT, SIZE, MUTED);
        }
        chat.who(ui, agent, right, Color32::TRANSPARENT);
        let name = if self.name.is_empty() {
            free
        } else {
            self.name.clone()
        };
        let fits = name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        let taken = self.folder.as_ref().is_some_and(|f| f.join(&name).exists());
        self.trouble
            .take_if(|t| t == NOBODY && !self.words.trim().is_empty());
        let trouble = match (fits, taken) {
            (false, _) => Some("The name takes letters, digits, _ and - only".into()),
            (_, true) => Some(format!("There is a {name} in this folder already")),
            _ => self.trouble.clone().or(chat.trouble.clone()),
        };
        // A card in this place says what comes first.
        let card = matches!(stand, Some(Stand::Card(_)));
        if let Some(trouble) = trouble.as_ref().filter(|_| !card) {
            // Below the field, where there is always room for it.
            let at = pos2(bar.left() + 4.0, bar.bottom() + 28.0);
            let r = look::text(&p, at, Align2::LEFT_CENTER, trouble, TEXT, SIZE, HIT);
            let response = ui.interact(r, ui.scope_id().with("trouble"), Sense::hover());
            let role = egui::Role::Label;
            response.widget_info(|| egui::WidgetInfo::labeled(role, true, trouble));
        } else if let Some(stand) = stand {
            let at = pos2(bar.left() + 4.0, bar.bottom() + 28.0);
            service::line(ui, at, bar.width() - 4.0, stand, true);
        }
        let read = chat.pictures().is_some();
        let ready = !self.words.trim().is_empty() && fits && !taken && read;
        let ready = ready && (!chat.uses_service() || matches!(stand, Some(Stand::Ready(_))));
        let weight = if ready { Weight::Solid } else { Weight::Ghost };
        let response = look::button(ui, button, Some("arrow-right"), "Make it", weight);
        if response.clicked() && self.words.trim().is_empty() {
            self.trouble = Some(NOBODY.into());
            self.wants_words = true;
        }
        (response.clicked() && ready)
            .then(|| Pressed::Make(name, self.words.trim().into(), self.kind))
    }

    /// A name that no character here has.
    fn free_name(&self) -> String {
        let taken = |name: &String| self.folder.as_ref().is_some_and(|f| f.join(name).exists());
        let first = match self.kind {
            For::Game => "hero",
            For::Mascot => "mascot",
            For::Component => "control",
        };
        let more = (2..).map(|n| format!("{first}{n}"));
        let mut names = std::iter::once(first.to_string()).chain(more);
        names
            .find(|n| !taken(n))
            .expect("there is always another number")
    }

    /// The characters.
    fn grid(
        &mut self,
        ui: &mut Ui,
        whole: Rect,
        size: f32,
        columns: usize,
        painter: &Painter,
        calm: bool,
    ) -> Option<Pressed> {
        let p = ui.painter().clone();
        let Some(folder) = &self.folder else {
            return welcome(ui, whole);
        };
        let mut pressed = None;
        let at = whole.min + vec2(0.0, 12.0);
        let title = short(folder);
        let end = look::text(&p, at, Align2::LEFT_CENTER, &title, BOLD, TITLE, BRIGHT);
        if !self.cards.is_empty() {
            let at = pos2(end.right() + 10.0, at.y + 1.0);
            let count = self.cards.len().to_string();
            look::text(&p, at, Align2::LEFT_CENTER, &count, TEXT, SIZE, MUTED);
        } else if self.looked.is_some() {
            let at = whole.min + vec2(0.0, 40.0);
            let says = "Nothing is in this folder yet. What you make appears here by itself.";
            look::text(&p, at, Align2::LEFT_TOP, says, TEXT, SIZE, SOFT);
        }
        let Start { cards, live, .. } = self;
        let mut under = false;
        for (n, card) in cards.iter_mut().enumerate() {
            let step = vec2(size + BETWEEN[0], size + WORDS + BETWEEN[1]);
            let step = vec2((n % columns) as f32, (n / columns) as f32) * step;
            let place =
                Rect::from_min_size(whole.min + vec2(0.0, 44.0) + step, vec2(size, size + WORDS));
            let response = look::press(ui, place, &format!("Open {}", card.name), None);
            if !ui.is_rect_visible(place) {
                continue;
            }
            let moves = response.hovered() && !calm;
            under |= moves;
            let now = card.character.as_ref().filter(|_| moves);
            let now = now.map(|(c, atlas)| card.moving(ui, live, painter, c, atlas));
            card.ui(ui, place, &response, now);
            card.alive(ui, place, &response, painter, calm);
            if response.clicked() {
                pressed = Some(Pressed::Character(card.path.clone()));
            }
        }
        if !under {
            *live = None;
        }
        pressed
    }
}

/// How much room the pictures and the film take that go along.
fn chips(chat: &Chat) -> f32 {
    match (chat.attached.is_empty(), chat.film.is_none()) {
        (true, true) => 0.0,
        (_, true) => CHIP + 12.0,
        _ => STRIP + 8.0,
    }
}

/// What stands in the place of the field while there is nobody who could draw.
fn no_agent(ui: &Ui, r: Rect, chat: &mut Chat) -> Option<Pressed> {
    let p = ui.painter();
    let (title, says, name) = match chat.found.agents.len() {
        0 => (
            "Make it from words",
            "Connect an AI agent of your own, and it draws what you describe. Everything else here works without one.",
            "Connect an agent",
        ),
        _ => (
            "Which agent should draw?",
            "There is more than one on this computer. Your words go to the maker of the one you choose.",
            "Choose an agent",
        ),
    };
    let size = look::large(p, name, true);
    // The person's own agent comes first, and stands out.
    let ours = "Use Bonekit AI";
    let other = look::large(p, ours, false);
    let more = chat.service_shown() && chat.found.agents.is_empty();
    let more = if more { other.x + 8.0 } else { 0.0 };
    let at = r.right_center() - vec2(size.x + 24.0 + more, size.y / 2.0);
    let button = Rect::from_min_size(at, size);
    let font = look::font(TEXT, SIZE);
    let words = p.layout(says.into(), font, SOFT, button.left() - r.left() - 48.0);
    let y = r.center().y - (28.0 + words.size().y) / 2.0;
    let at = pos2(r.left() + 24.0, y + 9.0);
    look::text(p, at, Align2::LEFT_CENTER, title, MEDIUM, SAID, BRIGHT);
    p.galley(pos2(at.x, y + 28.0), words, SOFT);
    let response = look::button(ui, button, Some("arrow-right"), name, Weight::Solid);
    if more > 0.0 {
        let place = Rect::from_min_size(button.right_top() + vec2(8.0, 0.0), other);
        if look::button(ui, place, None, ours, Weight::Ghost).clicked() {
            chat.choose(SERVICE);
        }
    }
    response.clicked().then_some(Pressed::Settings)
}

impl Card {
    /// The character walks, or does what else it can, for as long as the pointer is on it.
    fn moving(
        &self,
        ui: &Ui,
        live: &mut Option<Live>,
        painter: &Painter,
        c: &Character,
        atlas: &Atlas,
    ) -> TextureId {
        if live
            .as_ref()
            .is_none_or(|l| l.path != self.path || l.stamp != self.stamp)
        {
            let idle = c.clip("idle").unwrap_or(0);
            let size = [(CARD * ui.pixels_per_point()).round() as u32; 2];
            let mut play = Playback::default();
            play.choose(c.clip("walk").or(c.clip("wave")).unwrap_or(idle));
            *live = Some(Live {
                path: self.path.clone(),
                stamp: self.stamp,
                play,
                // As large as in the picture that it takes the place of.
                view: clips::scene(c, idle, size).1,
                canvas: painter.canvas(size),
            });
        }
        let live = live.as_mut().expect("it was just made");
        live.play
            .pass(f64::from(ui.input(|i| i.stable_dt).min(0.1)));
        let now = live.play.now(c);
        let frame = c.frame(&now.pose, now.playing);
        let clear = Some(eframe::wgpu::Color::TRANSPARENT);
        painter.draw(&frame, atlas, &mut live.canvas, live.view, clear);
        ui.ctx().request_repaint();
        live.canvas.id
    }

    /// What is drawn for a page stands in the middle, without a ground, and answers the pointer.
    fn alive(
        &mut self,
        ui: &Ui,
        r: Rect,
        response: &egui::Response,
        painter: &Painter,
        calm: bool,
    ) {
        let Some(thing) = &mut self.thing else {
            return;
        };
        let stage = r.with_max_y(r.top() + r.width());
        let place = thing.fit(stage.shrink(0.24 * r.width()));
        thing.touch(response);
        if response.hovered() && !calm {
            let dt = f64::from(ui.input(|i| i.stable_dt).min(0.1));
            thing.pass(dt, ui.input(|i| i.pointer.hover_pos()), place, calm);
            ui.ctx().request_repaint();
        }
        let p = ui.painter();
        let inside = p.with_clip_rect(p.clip_rect().intersect(stage.shrink(1.0)));
        thing.paint(painter, &inside, place);
    }

    /// `now` is its picture while it moves.
    fn ui(&self, ui: &Ui, r: Rect, response: &egui::Response, now: Option<TextureId>) {
        const ROUND: u8 = 12;
        let p = ui.painter();
        let stage = r.with_max_y(r.top() + r.width());
        p.rect_filled(stage, f32::from(ROUND), self.wall);
        let picture = now.or(self.picture.as_ref().map(|c| c.id));
        if let Some(picture) = picture {
            // The ground lies equally high on every stage, so that those of a row are one.
            let ground = stage.with_min_y(stage.top() + (stage.height() * 0.8).round());
            let round = CornerRadius {
                nw: 0,
                ne: 0,
                sw: ROUND,
                se: ROUND,
            };
            p.rect_filled(ground, round, Color32::from_black_alpha(52));
            p.image(picture, stage, look::whole(), Color32::WHITE);
        }
        if response.hovered() {
            let edge = Stroke::new(1.0, look::white(0.3));
            p.rect_stroke(stage, f32::from(ROUND), edge, StrokeKind::Inside);
        }
        let y = stage.bottom() + 18.0;
        let mut right = r.right();
        if let Some((changed, _)) = self.stamp {
            let (at, says) = (pos2(right, y), ago(changed));
            right = look::text(p, at, Align2::RIGHT_CENTER, &says, TEXT, SMALL, MUTED).left();
        }
        let line = |text: &str, weight, size, color, wide: f32| {
            let mut job =
                LayoutJob::simple_singleline(text.into(), look::font(weight, size), color);
            job.wrap = TextWrapping::truncate_at_width(wide);
            p.layout_job(job)
        };
        let put = |text: std::sync::Arc<egui::Galley>, y: f32| {
            p.galley(pos2(r.left(), y - text.size().y / 2.0), text, BRIGHT);
        };
        put(
            line(&self.name, BOLD, SIZE, BRIGHT, right - r.left() - 8.0),
            y,
        );
        let (says, color) = match &self.counts {
            None => ("Is being read".into(), MUTED),
            Some(Err(n)) => {
                let words = if *n == 1 { "mistake" } else { "mistakes" };
                (format!("{n} {words}, open it to see"), HIT)
            }
            Some(Ok([bones, moves])) => (format!("{bones} bones, {moves} moves"), MUTED),
        };
        let mut y = y + 19.0;
        if !self.about.is_empty() {
            put(line(&self.about, TEXT, SIZE, SOFT, r.width()), y);
            y += 18.0;
        }
        put(line(&says, TEXT, SMALL, color, r.width()), y);
        if picture.is_none() && matches!(self.counts, Some(Err(_))) {
            icon(p, stage.center(), "triangle-alert", 24.0, HIT);
        }
        look::focus(p, response, r.expand(4.0), f32::from(ROUND) + 4.0);
    }
}

/// For the very first start, when no folder is known.
fn welcome(ui: &Ui, whole: Rect) -> Option<Pressed> {
    let p = ui.painter();
    let r = whole.with_max_y(whole.top() + 220.0);
    let line = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    p.extend(egui::Shape::dashed_line(
        &line,
        Stroke::new(1.0, FAINT),
        5.0,
        5.0,
    ));
    let middle = r.center();
    let at = middle - vec2(0.0, 46.0);
    let title = "Drop a character or a UI component here";
    look::text(p, at, Align2::CENTER_CENTER, title, BOLD, TITLE, BRIGHT);
    let what = "A folder with drawing.svg and character.toml, a folder of such folders, or a .bonekit file";
    let text = p.layout(what.into(), look::font(TEXT, SIZE), SOFT, r.width() - 48.0);
    let at = middle - vec2(text.size().x / 2.0, 24.0);
    p.galley(at, text, SOFT);
    let name = "Choose a folder";
    let size = vec2(look::button_width(p, name, true), look::BUTTON);
    let place = Rect::from_center_size(middle + vec2(0.0, 40.0), size);
    let response = look::button(ui, place, Some("folder-open"), name, Weight::Ghost);
    response.clicked().then_some(Pressed::Ask)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_path_loses_its_middle() {
        let home = std::env::home_dir().unwrap();
        let slash = |s: &str| s.replace('/', std::path::MAIN_SEPARATOR_STR);
        assert_eq!(brief(&home.join("Bonekit"), 32), slash("~/Bonekit"));
        let long = home.join(slash("Documents/work of this year/site/switch/web"));
        assert_eq!(brief(&long, 32), slash("~/…/switch/web"));
        assert_eq!(
            brief(&long, 200),
            slash("~/Documents/work of this year/site/switch/web")
        );
        let away = Path::new("/volumes/a long name of a disk/site/switch/web");
        assert_eq!(brief(away, 32), slash("/…/switch/web"));
    }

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
