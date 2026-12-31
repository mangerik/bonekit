//! The gallery on the start screen: a row of pieces, all of them, and one of them by itself with the way to a copy of one's
//! own. Five of ours come with the program, so that it is whole before anybody has asked the network for more.
//!
//! What the list says and what a piece holds was written by strangers. An entry that does not keep the rules of the
//! gallery is left out, and a piece is built here from its two texts, behind the same gate as on the server.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use bonekit_core::gate::{self, Credit};
use eframe::egui::{
    self, Align2, Color32, ColorImage, Key, Modifiers, Rect, Response, ScrollArea, Sense, Stroke,
    StrokeKind, TextureHandle, TextureOptions, Ui, UiBuilder, Vec2, pos2, vec2,
};
use serde_json::Value;

use super::figure::{self, Figure, Looked, Looks};
use super::{Mine, plain};
use crate::acp;
use crate::cast;
use crate::colours;
use crate::icons::{self, icon};
use crate::look::{
    self, BOLD, BRIGHT, EDGE, HIT, MEDIUM, MUTED, RAISED, SIZE, SMALL, SOFT, TEXT, TITLE, Weight,
};
use crate::paint::Painter;
use crate::thing;

/// Px between two cards, across and down, below a card for its words, and how wide one is at least.
const BETWEEN: [f32; 2] = [11.0, 20.0];
const WORDS: f32 = 44.0;
const LEAST: f32 = 165.0;
/// Cards in a row, at most.
const ROW: usize = 8;
/// What the title takes above them.
const HEAD: f32 = 36.0;
/// How often the list is asked for, at most.
const AGAIN: Duration = Duration::from_secs(60);
/// Pictures that are fetched in one go.
const AT_ONCE: usize = 24;
/// Pieces that stay built.
const BUILT: usize = 24;
/// What is fetched of a piece: its two texts, or what is built from them if they stay with us, and its picture.
const TEXTS: &str = "source.json";
const BUILT_FILE: &str = "piece.bonekit";
const STILL: &str = "still.png";
const PAGE: &str = "https://bonekit.com/gallery/";

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Game,
    Mascot,
    Ui,
    Drawing,
}

const KINDS: [(&str, Option<Kind>); 5] = [
    ("All", None),
    ("Characters", Some(Kind::Game)),
    ("Mascots", Some(Kind::Mascot)),
    ("UI components", Some(Kind::Ui)),
    ("Drawings", Some(Kind::Drawing)),
];

/// What a press can do.
#[derive(Clone, PartialEq)]
enum Move {
    Play(String),
    /// On and off.
    State(String),
}

/// A piece as the list tells of it.
#[derive(Clone)]
struct Entry {
    id: String,
    credit: Credit,
    about: String,
    ours: bool,
    /// It is to be looked at and not to be taken, as the mascot of Bonekit.
    only_shown: bool,
    kind: Kind,
    ground: Color32,
    moves: Vec<Move>,
    bytes: Option<u64>,
}

/// One that comes with the program.
struct Own {
    id: &'static str,
    name: &'static str,
    about: &'static str,
    licence: &'static str,
    kind: Kind,
    ground: Color32,
    /// Clips, or a state.
    does: &'static [&'static str],
    files: [&'static str; 2],
}

macro_rules! own {
    ($id:literal, $name:literal, $about:literal, $ground:literal, $does:expr) => {
        Own {
            id: $id,
            name: $name,
            about: $about,
            licence: gate::OURS,
            kind: Kind::Ui,
            ground: Color32::from_rgb($ground, $ground, $ground + 4),
            does: $does,
            files: [
                include_str!(concat!("../../gallery/", $id, "/drawing.svg")),
                include_str!(concat!("../../gallery/", $id, "/character.toml")),
            ],
        }
    };
    (cast $n:expr, $id:literal, $name:literal, $about:literal, $ground:expr, $does:expr) => {
        Own {
            id: $id,
            name: $name,
            about: $about,
            licence: gate::BY,
            kind: Kind::Game,
            ground: $ground,
            does: $does,
            files: [cast::EXAMPLES[$n].drawing, cast::EXAMPLES[$n].data],
        }
    };
}

const OWN: [Own; 5] = [
    own!(cast cast::KIRANA, "kirana", "Kirana", "A young explorer. Walks, jumps, fights.", Color32::from_rgb(0x26, 0x34, 0x3c), &["wave", "attack"]),
    own!(
        "sleepy-cat-switch",
        "Sleepy cat switch",
        "Falls asleep when it is off.",
        0x1d,
        &["on"]
    ),
    own!(cast cast::OREN, "oren", "Oren", "An orange cat with a scarf. Runs, jumps, bites.", Color32::from_rgb(0x3b, 0x2a, 0x1e), &["attack", "run"]),
    own!(cast cast::NAGA, "naga", "Naga", "A small serpent with a crown.", Color32::from_rgb(0x1b, 0x3a, 0x35), &["hiss", "attack"]),
    own!(
        "raccoon-button",
        "Raccoon button",
        "Somebody wants what is on sale.",
        0x1d,
        &["grab"]
    ),
];

impl Own {
    fn entry(&self) -> Entry {
        let moves = self.does.iter().map(|does| match *does {
            "on" => Move::State(does.to_string()),
            _ => Move::Play(does.to_string()),
        });
        Entry {
            id: self.id.into(),
            credit: Credit {
                name: self.name.into(),
                by: "mangerik".into(),
                link: Some("https://bonekit.com/".into()),
                licence: self.licence.into(),
                id: Some(self.id.into()),
                made_from: None,
            },
            about: self.about.into(),
            ours: true,
            only_shown: false,
            kind: self.kind,
            ground: self.ground,
            moves: moves.collect(),
            bytes: None,
        }
    }
}

impl Entry {
    /// None for one that does not keep the rules, or is of a kind that only a newer editor knows.
    fn read(said: &Value) -> Option<Entry> {
        let word = |name: &str| said[name].as_str().map(String::from);
        let ours = said["by_bonekit"] == true;
        // Nobody else can keep a piece for themselves.
        let only_shown = ours && said["licence"].is_null();
        let from = &said["made_from"];
        let credit = |said: &Value| {
            let word = |name: &str| said[name].as_str().map(String::from);
            Some(Credit {
                name: word("name")?,
                by: word("by")?,
                link: word("link"),
                licence: word("licence").or(only_shown.then(|| gate::OURS.into()))?,
                id: word("id"),
                made_from: None,
            })
        };
        let credit = Credit {
            made_from: credit(from).map(Box::new),
            ..credit(said)?
        };
        let about = word("about").unwrap_or_default();
        if credit.wrong().is_some() || !gate::is_about(&about) {
            return None;
        }
        let kind = match said["kind"].as_str()? {
            "game" => Kind::Game,
            "mascot" => Kind::Mascot,
            "ui" => Kind::Ui,
            "drawing" => Kind::Drawing,
            _ => return None,
        };
        let moves = said["moves"].as_array().into_iter().flatten();
        let moves = moves.filter_map(|m| {
            let name = || plain(&m["name"], 60);
            match m["do"].as_str()? {
                "play" => name().map(Move::Play),
                "state" => name().map(Move::State),
                what @ ("attack" | "jump") => Some(Move::Play(what.into())),
                _ => None,
            }
        });
        Some(Entry {
            id: credit.id.clone()?,
            about,
            ours,
            only_shown,
            kind,
            ground: word("ground")
                .and_then(|g| colours::read(&g))
                .map_or(RAISED, |[r, g, b]| Color32::from_rgb(r, g, b)),
            moves: moves.take(12).collect(),
            bytes: said["files"]["piece.bonekit"]["bytes"].as_u64(),
            credit,
        })
    }

    fn by(&self) -> String {
        match self.ours {
            true => "By Bonekit".into(),
            false => format!("by {}", self.credit.by),
        }
    }
}

/// The name of a licence, and what it asks for.
pub fn licence(id: &str) -> [&'static str; 2] {
    match id {
        gate::ZERO => ["CC0", "use it as you like"],
        gate::OURS => ["MIT / Apache 2.0", "use it, also in what you sell"],
        _ => ["CC BY 4.0", "use it, name the maker"],
    }
}

/// The picture of the piece with this id.
type Still = (String, Option<ColorImage>);

/// How far a piece has come.
enum Slot {
    /// Its two texts are on their way.
    Asked,
    Looks(Looks),
    Fine(Box<Figure>, bonekit_core::gate::Piece),
    /// Why there is nothing.
    Not(String),
}

#[derive(Clone, PartialEq)]
enum View {
    /// Only the row on the start screen.
    Row,
    All,
    /// One piece, and whether it was opened from all of them.
    One(String, bool),
}

pub enum Pressed {
    /// A copy of one's own was made here.
    Open(PathBuf),
    Browse(String),
    /// One that was sent from this computer.
    Mine(String),
}

pub struct Wall {
    /// This program, which builds the pieces of strangers in a second process.
    pub editor: PathBuf,
    own: Vec<Entry>,
    /// What was in the gallery when somebody looked last. Empty if nobody has yet.
    list: Vec<Entry>,
    /// How many of them were not there the time before.
    fresh: usize,
    view: View,
    kind: Option<Kind>,
    /// Whether bonekit.com may be asked. Somebody has opened the gallery, or wants to hear of new pieces by itself.
    pub may: bool,
    /// It was asked for the list, and when it has come last.
    pub looks: bool,
    came: Option<Instant>,
    /// The network was not there.
    offline: bool,
    /// Why there is no newer list, for any other reason.
    trouble: Option<&'static str>,
    stills: HashMap<String, Option<TextureHandle>>,
    decoded: (Sender<Still>, Receiver<Still>),
    /// So many of them are being read just now.
    decodes: usize,
    slots: HashMap<String, Slot>,
    /// Their order, the last one that was looked at last.
    used: Vec<String>,
    wants: Vec<(&'static str, String)>,
    /// The files that `bonekit-ai` is asked for just now.
    fetches: Option<&'static str>,
    /// This one is opened as soon as it is there.
    taking: Option<String>,
    /// Why no copy could be made.
    refused: Option<String>,
}

impl Wall {
    pub fn new() -> Wall {
        Wall {
            editor: std::env::current_exe().unwrap_or_default(),
            own: OWN.iter().map(Own::entry).collect(),
            list: vec![],
            fresh: 0,
            view: View::Row,
            kind: None,
            may: false,
            looks: false,
            came: None,
            offline: false,
            trouble: None,
            stills: HashMap::new(),
            decoded: channel(),
            decodes: 0,
            slots: HashMap::new(),
            used: vec![],
            wants: vec![],
            fetches: None,
            taking: None,
            refused: None,
        }
    }

    /// Whether it has the place of the start screen.
    pub fn is_page(&self) -> bool {
        self.view != View::Row
    }

    /// From now on also what is not on this computer yet may come.
    pub fn opens(&mut self) {
        if !std::mem::replace(&mut self.may, true) {
            self.stills.retain(|_, still| still.is_some());
            // What was not here before may come now, as soon as the pointer is on it.
            self.slots.retain(|_, slot| !matches!(slot, Slot::Not(_)));
        }
    }

    pub fn show_all(&mut self) {
        self.opens();
        (self.view, self.kind) = (View::All, None);
    }

    pub fn leave(&mut self) {
        self.view = View::Row;
        self.taking = None;
    }

    fn shown(&self) -> &[Entry] {
        match self.list.is_empty() {
            true => &self.own,
            false => &self.list,
        }
    }

    // --- what bonekit-ai says ---

    /// The list, as it is known here or as it has just come.
    pub fn hears(&mut self, said: &Value, new: bool) {
        let pieces = said["pieces"].as_array().into_iter().flatten();
        let list: Vec<Entry> = pieces.filter_map(Entry::read).collect();
        if new {
            let old: HashSet<&String> = self.list.iter().map(|e| &e.id).collect();
            let fresh = list.iter().filter(|e| !old.contains(&e.id)).count();
            self.fresh = if old.is_empty() { 0 } else { fresh };
            self.came = Some(Instant::now());
            (self.offline, self.trouble) = (false, None);
        }
        self.list = list;
    }

    pub fn no_list(&mut self, why: &str) {
        self.offline = matches!(why, "unreachable" | "no_answer");
        self.trouble = match why {
            _ if self.offline => None,
            "too_old" => Some("This needs a newer Bonekit"),
            _ => Some("bonekit.com does not answer as it should"),
        };
    }

    /// A file of a piece lies here now.
    pub fn file(&mut self, said: &Value, ctx: &egui::Context) {
        let (Some(id), Some(path)) = (said["id"].as_str(), said["path"].as_str()) else {
            return;
        };
        let (id, path) = (id.to_string(), PathBuf::from(path));
        if said["name"] == STILL {
            self.decodes += 1;
            let (outbox, ctx) = (self.decoded.0.clone(), ctx.clone());
            std::thread::spawn(move || {
                let _ = outbox.send((id, decoded(&path)));
                ctx.request_repaint();
            });
            return;
        }
        let only_shown = self.shown().iter().any(|e| e.id == id && e.only_shown);
        if said["name"] == BUILT_FILE {
            if only_shown {
                let looks = figure::look_at_built(path, ctx);
                self.slots.insert(id, Slot::Looks(looks));
            }
            return;
        }
        let texts = std::fs::read(path).ok();
        let texts: Option<Value> = texts.and_then(|t| serde_json::from_slice(&t).ok());
        let drawing = texts.as_ref().and_then(|t| t["drawing"].as_str());
        let slot = match drawing {
            Some(drawing) => {
                let data = texts.as_ref().and_then(|t| t["data"].as_str());
                let (drawing, data) = (drawing.into(), data.map(Into::into));
                let editor = self.editor.clone();
                Slot::Looks(figure::look_at_a_strangers(drawing, data, editor, ctx))
            }
            None => Slot::Not("What came is no piece".into()),
        };
        self.slots.insert(id, slot);
    }

    pub fn no_file(&mut self, id: &str, name: &str, why: &str) {
        if name == STILL {
            return;
        }
        if why == "not_here" && self.may {
            // It was opened meanwhile, so it is asked for once more.
            self.slots.remove(id);
            return;
        }
        let why = match why {
            "gone" => "This piece is no longer in the gallery",
            "unreachable" | "no_answer" => "No internet now. This one was not here before",
            _ => "This piece did not arrive as it should",
        };
        if matches!(self.slots.get(id), Some(Slot::Asked)) {
            self.slots.insert(id.into(), Slot::Not(why.into()));
        }
    }

    /// No list comes any more, whether one has come or not.
    pub fn over(&mut self) {
        if std::mem::take(&mut self.looks)
            && self.came.is_none()
            && !self.offline
            && self.trouble.is_none()
        {
            self.no_list("");
        }
    }

    /// Everything that was asked for in one go is over, and what is not there will not come: `why`.
    pub fn fetched(&mut self, why: &str) {
        if self.fetches.take().is_none_or(|name| name == STILL) {
            return;
        }
        let waits = |id: &String| self.wants.iter().any(|w| w.1 == *id && w.0 != STILL);
        let lost = self.slots.iter();
        let lost = lost.filter(|(id, slot)| matches!(slot, Slot::Asked) && !waits(id));
        let lost: Vec<String> = lost.map(|s| s.0.clone()).collect();
        for id in lost {
            self.no_file(&id, TEXTS, why);
        }
    }

    /// The files that are to be asked for next, if any are.
    pub fn wish(&mut self) -> Option<(&'static str, Vec<String>)> {
        if self.fetches.is_some() || self.looks {
            return None;
        }
        // What somebody waits for comes before the pictures.
        self.wants.sort_by_key(|w| w.0 == STILL);
        let name = self.wants.first()?.0;
        let mut ids = vec![];
        self.wants.retain(|w| {
            let now = w.0 == name && ids.len() < AT_ONCE;
            if now {
                ids.push(w.1.clone());
            }
            !now
        });
        self.fetches = Some(name);
        Some((name, ids))
    }

    // --- the pieces ---

    /// Asks once more for what did not come the last time.
    fn choose(&mut self, id: &str, from_all: bool) {
        if matches!(self.slots.get(id), Some(Slot::Not(_))) {
            self.slots.remove(id);
        }
        self.opens();
        self.refused = None;
        self.view = View::One(id.into(), from_all);
    }

    /// Builds it, or asks for its texts first.
    fn need(&mut self, entry: &Entry, ctx: &egui::Context) {
        if let Some(at) = self.used.iter().position(|id| *id == entry.id) {
            self.used.remove(at);
        }
        self.used.push(entry.id.clone());
        if !self.slots.contains_key(&entry.id) {
            let own = OWN.iter().find(|o| entry.ours && o.id == entry.id);
            let slot = match own {
                Some(own) => {
                    let [drawing, data] = own.files.map(String::from);
                    Slot::Looks(figure::look_at(drawing, Some(data), ctx))
                }
                None => {
                    let file = if entry.only_shown { BUILT_FILE } else { TEXTS };
                    self.wants.push((file, entry.id.clone()));
                    Slot::Asked
                }
            };
            self.slots.insert(entry.id.clone(), slot);
        }
        if self.used.len() > BUILT {
            let old = self.used.remove(0);
            self.slots.remove(&old);
        }
    }

    /// Takes in what other threads have made.
    fn refresh(&mut self, painter: &Painter, ctx: &egui::Context) {
        while let Ok((id, picture)) = self.decoded.1.try_recv() {
            self.decodes -= 1;
            let texture = |p| ctx.load_texture("a piece", p, TextureOptions::LINEAR);
            self.stills.insert(id, picture.map(texture));
        }
        let all = self.list.iter().chain(&self.own);
        for (id, slot) in &mut self.slots {
            if let Slot::Looks(looks) = slot
                && let Ok(found) = looks.try_recv()
            {
                *slot = match found {
                    Ok(Looked { piece, c, .. }) => {
                        let mut figure = Figure::new(painter, c);
                        let name = all.clone().find(|e| e.id == *id);
                        figure.call(match &id[..] {
                            "raccoon-button" => "Buy now",
                            _ => name.map_or("", |e| &e.credit.name),
                        });
                        Slot::Fine(Box::new(figure), piece)
                    }
                    Err(no) if no.why == figure::TOO_MUCH => Slot::Not(no.why),
                    Err(_) => Slot::Not("This piece needs a newer Bonekit".into()),
                };
            }
        }
    }

    /// Whether everything that it can show by itself is there.
    pub fn ready(&self) -> bool {
        let looks = self.slots.values().any(|s| matches!(s, Slot::Looks(_)));
        !looks && self.decodes == 0 && self.wants.is_empty() && self.fetches.is_none()
    }

    /// Makes the folder of a copy of one's own in `home`, with its maker and its licence in the drawing.
    fn take(&mut self, id: &str, home: &Path) -> Option<PathBuf> {
        let entry = self.shown().iter().chain(&self.own);
        let entry = entry.into_iter().find(|e| e.id == id)?;
        let credit = entry.credit.clone();
        let slot = self.slots.get(id).filter(|_| !entry.only_shown);
        let Some(Slot::Fine(_, piece)) = slot else {
            return None;
        };
        self.taking = None;
        match copy(&credit, piece, home) {
            Ok(folder) => {
                self.view = View::Row;
                Some(folder)
            }
            Err(why) => {
                self.refused = Some(why);
                None
            }
        }
    }

    // --- the row on the start screen ---

    fn columns(wide: f32) -> usize {
        (((wide + BETWEEN[0]) / (LEAST + BETWEEN[0])) as usize).clamp(3, ROW)
    }

    fn card(wide: f32) -> Vec2 {
        let columns = Wall::columns(wide) as f32;
        let each = (wide + BETWEEN[0]) / columns - BETWEEN[0];
        vec2(each, (0.72 * each).round())
    }

    pub fn high(&self, wide: f32) -> f32 {
        HEAD + Wall::card(wide).y + WORDS
    }

    /// The words behind the title.
    fn said(&self) -> String {
        match (self.offline, self.fresh) {
            _ if self.looks => "Asking bonekit.com".into(),
            _ if self.trouble.is_some() => self.trouble.unwrap_or_default().into(),
            (true, _) if self.list.is_empty() => "No internet now. These came with Bonekit".into(),
            (true, _) => "No internet now. These are from last time".into(),
            (_, 0) => "Take one, make it your own".into(),
            (_, n) => format!("New since last time: {n}"),
        }
    }

    pub fn row(&mut self, ui: &mut Ui, r: Rect, painter: &Painter, calm: bool) -> bool {
        self.refresh(painter, ui.ctx());
        let p = ui.painter().clone();
        let at = r.min + vec2(0.0, 12.0);
        let end = look::text(&p, at, Align2::LEFT_CENTER, "Gallery", BOLD, TITLE, BRIGHT);
        let mut right = r.right();
        let mut opens = false;
        if !self.list.is_empty() {
            let words = p.layout_no_wrap("See all".into(), look::font(TEXT, SIZE), SOFT);
            let size = vec2(words.size().x + 22.0, 28.0);
            let place = Rect::from_min_size(pos2(right - size.x, r.top() - 2.0), size);
            let response = look::press(ui, place, "See all of the gallery", None);
            let color = if response.hovered() { BRIGHT } else { SOFT };
            let at = pos2(place.left() + 4.0, place.center().y - words.size().y / 2.0);
            p.galley_with_override_text_color(at, words, color);
            let at = pos2(place.right() - 8.0, place.center().y);
            icon(&p, at, "chevron-right", 13.0, color);
            look::focus(&p, &response, place, 6.0);
            opens = response.clicked();
            right = place.left();
        }
        let words = Rect::from_x_y_ranges(
            end.right() + 14.0..=right - 12.0,
            r.top() + 3.0..=r.top() + 23.0,
        );
        one_line(ui, words, &self.said(), MUTED);
        let size = Wall::card(r.width());
        let columns = Wall::columns(r.width());
        let first = self.list.is_empty();
        let most = if first { columns - 1 } else { columns };
        let entries: Vec<Entry> = self.shown().iter().take(most).cloned().collect();
        let spot = |i: usize| {
            let corner = r.min + vec2(i as f32 * (size.x + BETWEEN[0]), HEAD);
            Rect::from_min_size(corner, size + vec2(0.0, WORDS))
        };
        for (i, entry) in entries.iter().enumerate() {
            if self
                .one(ui, spot(i), size.y, entry, painter, calm)
                .clicked()
            {
                self.choose(&entry.id, false);
            }
        }
        if first {
            let place = spot(entries.len()).with_max_y(r.top() + HEAD + size.y);
            opens |= more(ui, place);
        }
        if opens {
            self.show_all();
        }
        opens
    }

    /// Whether it is time to ask for the list, now that somebody looks at all of it.
    pub fn is_old(&self) -> bool {
        !self.looks && self.came.is_none_or(|t| t.elapsed() >= AGAIN)
    }

    /// The card of one piece, with its name and its maker below it.
    fn one(
        &mut self,
        ui: &mut Ui,
        place: Rect,
        high: f32,
        entry: &Entry,
        painter: &Painter,
        calm: bool,
    ) -> Response {
        let name = format!("{}, {}", entry.credit.name, entry.by());
        let response = look::press_in(ui, place, "gallery", &name, None);
        // Whoever goes on with Tab takes the screen along, and with it the next row.
        if response.gained_focus() {
            ui.scroll_to_rect(place.expand(BETWEEN[1]), None);
        }
        if !ui.is_rect_visible(place) {
            return response;
        }
        let tile = place.with_max_y(place.top() + high);
        let p = &ui.painter().clone();
        p.rect_filled(tile, look::TILE, entry.ground);
        let hovered = response.hovered() || response.has_focus();
        let own = OWN.iter().any(|o| entry.ours && o.id == entry.id);
        if own || hovered || matches!(self.slots.get(&entry.id), Some(Slot::Fine(..))) {
            self.need(entry, ui.ctx());
        }
        let inside = tile.shrink2(vec2(0.12 * tile.width(), 0.1 * tile.height()));
        match self.slots.get_mut(&entry.id) {
            Some(Slot::Fine(figure, _)) => {
                let mut clipped = ui.new_child(UiBuilder::new().max_rect(tile).id_salt(&entry.id));
                clipped.set_clip_rect(ui.clip_rect().intersect(tile.shrink(1.0)));
                let touched = hovered.then_some(&response).filter(|r| !r.clicked());
                figure.show(
                    &clipped,
                    roomy(figure, inside),
                    painter,
                    touched,
                    hovered && !calm,
                    calm,
                );
            }
            _ => match self.stills.get(&entry.id) {
                Some(Some(still)) => {
                    let size = still.resolution_vec2();
                    let scale = (inside.width() / size.x).min(inside.height() / size.y);
                    let r = Rect::from_center_size(tile.center(), size * scale);
                    p.image(still.id(), r, look::whole(), Color32::WHITE);
                }
                Some(None) => {}
                None if !own => {
                    self.stills.insert(entry.id.clone(), None);
                    self.wants.push((STILL, entry.id.clone()));
                }
                None => {}
            },
        }
        let edge = if hovered {
            look::white(0.3)
        } else {
            look::white(0.08)
        };
        p.rect_stroke(tile, look::TILE, Stroke::new(1.0, edge), StrokeKind::Inside);
        look::focus(p, &response, tile.expand(3.0), look::TILE);
        let row = |y: f32| {
            Rect::from_x_y_ranges(place.left() + 2.0..=place.right() - 2.0, y - 9.0..=y + 9.0)
        };
        cut(
            ui,
            row(tile.bottom() + 15.0),
            &entry.credit.name,
            MEDIUM,
            SIZE,
            BRIGHT,
        );
        let mut line = row(tile.bottom() + 32.0);
        if entry.ours {
            icons::logo(p, pos2(line.left() + 5.0, line.center().y), 11.0, SOFT);
            line.min.x += 16.0;
        }
        cut(ui, line, &entry.by(), TEXT, SMALL, MUTED);
        response
    }

    // --- all of them, and one ---

    /// In the place of the start screen.
    pub(super) fn page(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        painter: &Painter,
        mine: &[Mine],
        home: &Path,
        calm: bool,
    ) -> Option<Pressed> {
        self.refresh(painter, ui.ctx());
        if let Some(id) = self.taking.clone()
            && let Some(folder) = self.take(&id, home)
        {
            return Some(Pressed::Open(folder));
        }
        let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt("gallery"));
        inside.shrink_clip_rect(r);
        let ui = &mut inside;
        let free = ui.is_enabled() && !ui.ctx().text_edit_focused();
        let escape = free && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        match self.view.clone() {
            View::One(id, from_all) => {
                let entry = self.shown().iter().chain(&self.own).find(|e| e.id == id);
                let entry = entry.cloned();
                let (back, pressed) = match &entry {
                    Some(entry) => self.alone(ui, r, entry, painter, home, calm),
                    None => (true, None),
                };
                if back || escape {
                    self.view = if from_all { View::All } else { View::Row };
                    self.taking = None;
                }
                pressed
            }
            _ => {
                let (back, pressed) = self.all(ui, r, painter, mine, calm);
                if back || escape {
                    self.leave();
                }
                pressed
            }
        }
    }

    fn all(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        painter: &Painter,
        mine: &[Mine],
        calm: bool,
    ) -> (bool, Option<Pressed>) {
        let rim = if r.width() > 900.0 { 40.0 } else { 24.0 };
        let wide = r.width() - 2.0 * rim;
        let (mut back, mut pressed) = (false, None);
        let kind = self.kind;
        let of_kind = move |e: &&Entry| kind.is_none_or(|k| k == e.kind);
        let all = self.shown().iter().filter(of_kind).count();
        let (size, columns) = (Wall::card(wide), Wall::columns(wide));
        let area = ScrollArea::vertical()
            .auto_shrink(false)
            .id_salt("all of the gallery");
        area.show(ui, |ui| {
            let mine: Vec<&Mine> = mine
                .iter()
                .filter(|m| m.state.as_deref() != Some("taken_back"))
                .collect();
            let yours = match mine.len() {
                0 => 0.0,
                n => 30.0 + n as f32 * 40.0 + 24.0,
            };
            let rows = all.div_ceil(columns).max(1) as f32;
            let top = rim + 92.0;
            let high = top + yours + rows * (size.y + WORDS + BETWEEN[1]) + rim;
            let (whole, _) = ui.allocate_exact_size(vec2(r.width(), high), Sense::hover());
            let corner = whole.min + vec2(rim, rim);
            let button = Rect::from_min_size(corner, vec2(look::BUTTON, look::BUTTON));
            back = look::tool(
                ui,
                button,
                "arrow-left",
                "Back to the start screen",
                "Esc",
                None,
            )
            .clicked();
            let p = ui.painter().clone();
            let at = pos2(button.right() + 12.0, button.center().y);
            let end = look::text(&p, at, Align2::LEFT_CENTER, "Gallery", BOLD, TITLE, BRIGHT);
            let words =
                Rect::from_x_y_ranges(end.right() + 14.0..=whole.right() - rim, button.y_range());
            one_line(ui, words, &self.said(), MUTED);
            let names = KINDS.map(|k| k.0);
            let size_of_it = vec2(look::choices_width(&p, &names, false), look::BUTTON);
            let place = Rect::from_min_size(corner + vec2(0.0, 44.0), size_of_it);
            let on = KINDS.iter().position(|k| k.1 == self.kind).unwrap_or(0);
            if let Some(i) = look::choices(ui, place, &names, &[], &[], on) {
                self.kind = KINDS[i].1;
            }
            let mut y = whole.top() + top;
            if !mine.is_empty() {
                let at = pos2(corner.x, y + 10.0);
                label(
                    ui,
                    at,
                    Align2::LEFT_CENTER,
                    "Shared by you",
                    MEDIUM,
                    SIZE,
                    SOFT,
                );
                y += 30.0;
                for one in mine {
                    let place = Rect::from_min_size(pos2(corner.x, y), vec2(wide, 34.0));
                    let name = format!("{}, {}", one.name, one.stands().said().0);
                    let response = look::press_as(ui, place, ("mine", &one.own), &name, None);
                    let ground = if response.hovered() {
                        look::HOVER
                    } else {
                        RAISED
                    };
                    p.rect_filled(place, 8.0, ground);
                    look::focus(&p, &response, place, 8.0);
                    let (says, color) = one.stands().said();
                    let right = place.right_center() - vec2(12.0, 0.0);
                    let end = look::text(&p, right, Align2::RIGHT_CENTER, says, TEXT, SIZE, color);
                    let row = place
                        .with_min_x(place.left() + 12.0)
                        .with_max_x(end.left() - 12.0);
                    cut(ui, row, &one.name, TEXT, SIZE, BRIGHT);
                    if response.clicked() {
                        pressed = Some(Pressed::Mine(one.own.clone()));
                    }
                    y += 40.0;
                }
                y += 24.0;
            }
            if all == 0 {
                let at = pos2(corner.x, y + 10.0);
                label(
                    ui,
                    at,
                    Align2::LEFT_CENTER,
                    "There is none of these yet.",
                    TEXT,
                    SIZE,
                    SOFT,
                );
            }
            let step = size + vec2(BETWEEN[0], WORDS + BETWEEN[1]);
            // Only what is on the screen, and a row on each side for whoever goes on with Tab.
            let seen = ui.clip_rect().y_range();
            let row = |at: f32| ((at - y) / step.y).floor().max(0.0) as usize;
            let from = columns * row(seen.min - step.y);
            let to = columns * (row(seen.max + step.y) + 1);
            let near = self.shown().iter().filter(of_kind).enumerate();
            let near = near.skip(from).take(to.saturating_sub(from));
            let near: Vec<(usize, Entry)> = near.map(|(i, e)| (i, e.clone())).collect();
            for (i, entry) in &near {
                let step = vec2((i % columns) as f32, (i / columns) as f32) * step;
                let place = Rect::from_min_size(pos2(corner.x, y) + step, size + vec2(0.0, WORDS));
                if self.one(ui, place, size.y, entry, painter, calm).clicked() {
                    self.choose(&entry.id, true);
                }
            }
        });
        (back, pressed)
    }

    /// One piece: large and alive, who made it, and the way to an own copy.
    fn alone(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        entry: &Entry,
        painter: &Painter,
        home: &Path,
        calm: bool,
    ) -> (bool, Option<Pressed>) {
        self.need(entry, ui.ctx());
        let mut pressed = None;
        let p = ui.painter().clone();
        let rim = if r.width() > 900.0 { 40.0 } else { 24.0 };
        let button = Rect::from_min_size(r.min + vec2(rim, rim), vec2(look::BUTTON, look::BUTTON));
        let back = look::tool(ui, button, "arrow-left", "Back", "Esc", None).clicked();
        let at = pos2(button.right() + 12.0, button.center().y);
        look::text(&p, at, Align2::LEFT_CENTER, "Gallery", MEDIUM, SIZE, SOFT);
        let side = (0.36 * r.width()).clamp(250.0, 372.0);
        let area = Rect::from_min_max(
            pos2(r.left() + rim, button.bottom() + 16.0),
            r.max - vec2(rim, rim),
        );
        let bar = if entry.moves.is_empty() { 0.0 } else { 44.0 };
        let stage = area.with_max_x(area.right() - side - 32.0);
        let high = (stage.height() - bar).min(0.72 * stage.width());
        let stage = stage.with_max_y(stage.top() + high);
        p.rect_filled(stage, look::CARD, entry.ground);
        let inside = stage.shrink2(vec2(0.1 * stage.width(), 0.1 * stage.height()));
        let light =
            u32::from(entry.ground.r()) + u32::from(entry.ground.g()) + u32::from(entry.ground.b());
        let quiet = if light > 380 {
            Color32::from_black_alpha(170)
        } else {
            SOFT
        };
        let id = ui.scope_id().with(("piece", &entry.id));
        let touched = ui.interact(stage, id, Sense::click());
        let name = format!("{}, to try it", entry.credit.name);
        touched.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        let mut moves = vec![];
        let ready = match self.slots.get_mut(&entry.id) {
            Some(Slot::Fine(figure, _)) => {
                figure.show(
                    ui,
                    roomy(figure, inside),
                    painter,
                    Some(&touched),
                    true,
                    calm,
                );
                moves = entry
                    .moves
                    .iter()
                    .filter(|m| figure.can(m.name()))
                    .cloned()
                    .collect();
                true
            }
            Some(Slot::Not(why)) => {
                label(
                    ui,
                    stage.center(),
                    Align2::CENTER_CENTER,
                    why,
                    TEXT,
                    SIZE,
                    quiet,
                );
                false
            }
            _ => {
                if let Some(Some(still)) = self.stills.get(&entry.id) {
                    let size = still.resolution_vec2();
                    let scale = (inside.width() / size.x).min(inside.height() / size.y);
                    let r = Rect::from_center_size(stage.center(), size * scale);
                    p.image(still.id(), r, look::whole(), Color32::WHITE);
                }
                false
            }
        };
        // What it does, in the middle below it.
        let wides: Vec<f32> = moves
            .iter()
            .map(|m| look::button_width(&p, &thing::said(m.name()), false))
            .collect();
        let mut x = stage.left();
        let all = wides.iter().sum::<f32>() + 8.0 * wides.len().saturating_sub(1) as f32;
        x += ((stage.width() - all) / 2.0).max(0.0);
        for (one, wide) in moves.iter().zip(wides) {
            if x + wide > stage.right() + 1.0 {
                break;
            }
            let place =
                Rect::from_min_size(pos2(x, stage.bottom() + 14.0), vec2(wide, look::BUTTON));
            x = place.right() + 8.0;
            let says = thing::said(one.name());
            if look::button(ui, place, None, &says, Weight::Ghost).clicked()
                && let Some(Slot::Fine(figure, _)) = self.slots.get_mut(&entry.id)
            {
                match one {
                    Move::Play(name) => figure.play(name),
                    Move::State(name) => figure.turn(name),
                }
            }
        }
        // Who made it, and what can be done with it.
        let r = area.with_min_x(area.right() - side);
        let mut y = r.top() + 18.0;
        let row =
            |y: f32, high: f32| Rect::from_x_y_ranges(r.x_range(), y - high / 2.0..=y + high / 2.0);
        cut(ui, row(y, 34.0), &entry.credit.name, BOLD, 26.0, BRIGHT);
        y += 32.0;
        let mut line = row(y, 20.0);
        if entry.ours {
            icons::logo(&p, pos2(line.left() + 6.0, y), 12.0, SOFT);
            line.min.x += 18.0;
        }
        cut(ui, line, &entry.by(), TEXT, 13.5, SOFT);
        if let Some(link) = entry.credit.link.as_ref().filter(|_| !entry.ours) {
            y += 22.0;
            let bare = link.split_once("://").map_or(&link[..], |l| l.1);
            let place = row(y, 20.0);
            let response = look::press_as(
                ui,
                place,
                "the page of the maker",
                &format!("Open {link}"),
                None,
            );
            let color = if response.hovered() {
                BRIGHT
            } else {
                look::ACCENT_LIGHT
            };
            cut(ui, place, bare.trim_end_matches('/'), TEXT, SIZE, color);
            look::focus(&p, &response, place.expand(2.0), 4.0);
            if response.on_hover_text(link).clicked() {
                pressed = Some(Pressed::Browse(link.clone()));
            }
        }
        if !entry.about.is_empty() {
            y += 20.0;
            let job = egui::text::LayoutJob::simple(
                entry.about.clone(),
                look::font(TEXT, 13.5),
                SOFT,
                r.width(),
            );
            let words = p.layout_job(job);
            let place = Rect::from_min_size(pos2(r.left(), y), words.size());
            hear(ui, place, &entry.about);
            y += words.size().y;
            p.galley(place.min, words, SOFT);
        }
        y += 22.0;
        let place = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), look::LARGE));
        let gone = matches!(self.slots.get(&entry.id), Some(Slot::Not(_)));
        let name = match (ready, self.taking.is_some()) {
            (false, true) => "One moment",
            _ => "Open in Bonekit",
        };
        if entry.only_shown {
            // In the place of the button and of the words below it.
            let place = place.with_max_y(place.bottom() + 14.0);
            p.rect_filled(place, 8.0, RAISED);
            let says = "Our own mascot. It is here to be seen, and stays with us.";
            one_line(ui, place.shrink2(vec2(14.0, 0.0)), says, SOFT);
        } else if gone {
            look::button(&off(ui, r), place, None, name, Weight::Ghost);
        } else if look::button(ui, place, Some("arrow-right"), name, Weight::Solid).clicked() {
            self.taking = Some(entry.id.clone());
            self.refused = None;
            ui.ctx().request_repaint();
        }
        y += look::LARGE + 18.0;
        let (says, color) = match &self.refused {
            Some(why) => (why.clone(), HIT),
            None if entry.only_shown => (String::new(), MUTED),
            None => (
                format!("Your own copy goes into {}", crate::start::brief(home, 32)),
                MUTED,
            ),
        };
        one_line(ui, row(y, 18.0), &says, color);
        y += 22.0;
        let [short, asks] = licence(&entry.credit.licence);
        let asks = match entry.only_shown {
            true => "All rights reserved".into(),
            false => format!("{short}: {asks}"),
        };
        let mut rows = vec![("Licence", asks)];
        if let Some(from) = &entry.credit.made_from {
            rows.push(("Made from", format!("{} by {}", from.name, from.by)));
        }
        if let Some(bytes) = entry.bytes {
            let size = match bytes.div_ceil(1000) {
                kb @ ..1000 => format!("{kb} KB"),
                kb => format!("{:.1} MB", kb as f64 / 1000.0),
            };
            rows.push(("Size", size));
        }
        for (name, value) in rows {
            look::hair_across(&p, r.x_range(), y, look::LINE);
            let end = label(
                ui,
                pos2(r.left(), y + 18.0),
                Align2::LEFT_CENTER,
                name,
                TEXT,
                SIZE,
                MUTED,
            );
            let place = Rect::from_x_y_ranges(end.right() + 12.0..=r.right(), y + 8.0..=y + 28.0);
            cut_right(ui, place, &value, BRIGHT);
            y += 36.0;
        }
        look::hair_across(&p, r.x_range(), y, look::LINE);
        if !self.list.is_empty() {
            let name = "Report this piece";
            let place = Rect::from_min_size(
                pos2(r.left() - 10.0, y + 10.0),
                vec2(look::button_width(&p, name, false), look::BUTTON),
            );
            let report = look::button(ui, place, None, name, Weight::Quiet);
            if report
                .on_hover_text("Opens its page in your browser")
                .clicked()
            {
                pressed = Some(Pressed::Browse(format!("{PAGE}{}/#report", entry.id)));
            }
        }
        (back, pressed)
    }
}

impl Move {
    fn name(&self) -> &str {
        match self {
            Move::Play(name) | Move::State(name) => name,
        }
    }
}

/// A character reaches the edge of its picture, and a thing of a page does not.
fn roomy(figure: &Figure, r: Rect) -> Rect {
    match figure {
        Figure::Plays(_) => r.expand2(vec2(0.0, 0.05 * r.height())),
        Figure::Thing(_) => r.shrink2(vec2(0.06 * r.width(), 0.1 * r.height())),
    }
}

/// A place for what cannot be pressed.
fn off(ui: &mut Ui, r: Rect) -> Ui {
    let mut off = ui.new_child(UiBuilder::new().max_rect(r).id_salt("off"));
    off.disable();
    off
}

/// The last tile before anybody has looked: the first way to the network, and it says so.
fn more(ui: &Ui, r: Rect) -> bool {
    let name = "See what people made";
    let response = look::press(ui, r, name, None);
    let p = ui.painter();
    let hovered = response.hovered() || response.has_focus();
    let edge = if hovered { look::white(0.3) } else { EDGE };
    p.rect_stroke(r, look::TILE, Stroke::new(1.0, edge), StrokeKind::Inside);
    let color = if hovered { BRIGHT } else { SOFT };
    icon(p, r.center() - vec2(0.0, 26.0), "sparkles", 18.0, color);
    let font = look::font(MEDIUM, SIZE);
    let mut job = egui::text::LayoutJob::simple(name.into(), font, BRIGHT, r.width() - 16.0);
    job.halign = egui::Align::Center;
    let words = p.layout_job(job);
    let y = r.center().y - 6.0;
    let below = y + words.size().y + 12.0;
    p.galley(pos2(r.center().x, y), words, BRIGHT);
    look::text(
        p,
        pos2(r.center().x, below),
        Align2::CENTER_CENTER,
        "Asks bonekit.com",
        TEXT,
        SMALL,
        MUTED,
    );
    look::focus(p, &response, r, look::TILE);
    response.clicked()
}

fn hear(ui: &Ui, place: Rect, says: &str) -> Response {
    let heard = ui.interact(place, ui.scope_id().with(("words", says)), Sense::hover());
    heard.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, says));
    heard
}

fn label(
    ui: &Ui,
    at: egui::Pos2,
    anchor: Align2,
    says: &str,
    weight: &'static str,
    size: f32,
    color: Color32,
) -> Rect {
    let place = look::text(ui.painter(), at, anchor, says, weight, size, color);
    hear(ui, place, says);
    place
}

/// Words in one line, cut at the end of `r`.
fn cut(ui: &Ui, r: Rect, says: &str, weight: &'static str, size: f32, color: Color32) -> bool {
    let font = look::font(weight, size);
    let mut job = egui::text::LayoutJob::simple_singleline(says.into(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(r.width().max(0.0));
    let line = ui.painter().layout_job(job);
    let elided = line.elided;
    let at = pos2(r.left(), r.center().y - line.size().y / 2.0);
    ui.painter().galley(at, line, color);
    elided
}

fn cut_right(ui: &Ui, r: Rect, says: &str, color: Color32) {
    let font = look::font(TEXT, SIZE);
    let mut job = egui::text::LayoutJob::simple_singleline(says.into(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(r.width().max(0.0));
    let line = ui.painter().layout_job(job);
    let heard = hear(ui, r, says);
    if line.elided {
        heard.on_hover_text(says);
    }
    let at = pos2(
        r.right() - line.size().x,
        r.center().y - line.size().y / 2.0,
    );
    ui.painter().galley(at, line, color);
}

/// The same for everybody who listens, and all of it beside the pointer when it was cut.
fn one_line(ui: &Ui, r: Rect, says: &str, color: Color32) {
    if says.is_empty() || r.width() < 24.0 {
        return;
    }
    let elided = cut(ui, r, says, TEXT, SIZE, color);
    let heard = hear(ui, r, says);
    if elided {
        heard.on_hover_text(says);
    }
}

/// A still of the gallery. It is ours, made by the server, and still nothing larger than it may be is read.
fn decoded(path: &Path) -> Option<ColorImage> {
    let mut reader = image::ImageReader::open(path).ok()?;
    reader.set_format(image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    (limits.max_image_width, limits.max_image_height) = (Some(2048), Some(2048));
    limits.max_alloc = Some(64 << 20);
    reader.limits(limits);
    let picture = reader.decode().ok()?.into_rgba8();
    let size = [picture.width() as usize, picture.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, picture.as_raw()))
}

/// The folder of a copy of one's own. What is there already stays, and one that is still as it came is that one.
fn copy(credit: &Credit, piece: &gate::Piece, home: &Path) -> Result<PathBuf, String> {
    let home = &acp::plain(home);
    let drawing = credit.write(&piece.drawing);
    let slug = credit.slug();
    let more = (2..).map(|n| format!("{slug}{n}"));
    for name in std::iter::once(slug.clone()).chain(more) {
        let folder = home.join(name);
        let read = |file: &str| std::fs::read(folder.join(file)).ok();
        let data = piece.data.as_ref().map(|d| d.as_bytes().to_vec());
        if read("drawing.svg").is_some_and(|d| d == drawing.as_bytes())
            && read("character.toml") == data
        {
            return Ok(folder);
        }
        if !folder.exists() {
            bonekit_core::make_shared(&folder, &drawing, piece.data.as_deref())?;
            return Ok(folder);
        }
    }
    unreachable!("there is always another number")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn said() -> Value {
        json!({ "id": "k3m9q2x7ab", "name": "Jelly", "by": "Example maker", "link": "https://example.com/", "about": "Floats.",
            "licence": "CC-BY-4.0", "by_bonekit": false, "made_from": null, "kind": "ui", "ground": "#241a33", "frame": [240, 288],
            "moves": [{ "do": "play", "name": "swim" }, { "do": "of tomorrow" }, { "do": "attack" }],
            "files": { "piece.bonekit": { "bytes": 83012, "sha256": "" } } })
    }

    #[test]
    fn an_entry_that_does_not_keep_the_rules_is_left_out() {
        let entry = Entry::read(&said()).unwrap();
        assert_eq!(entry.ground, Color32::from_rgb(0x24, 0x1a, 0x33));
        assert!(entry.moves == [Move::Play("swim".into()), Move::Play("attack".into())]);
        assert_eq!(
            (entry.by(), entry.bytes),
            ("by Example maker".into(), Some(83012))
        );
        for (field, bad) in [
            ("id", json!("../../secret")),
            ("id", json!(null)),
            ("name", json!("Jel\u{202e}ly")),
            ("name", json!("two\nlines")),
            ("name", json!("")),
            ("by", json!("a".repeat(61))),
            ("link", json!("javascript:alert(1)")),
            ("link", json!("file:///etc/passwd")),
            ("licence", json!("GPL")),
            ("licence", json!(null)),
            ("about", json!("a".repeat(141))),
            ("kind", json!("of tomorrow")),
            (
                "made_from",
                json!({ "name": "x", "by": "y", "licence": "CC-BY-4.0", "link": "javascript:1" }),
            ),
        ] {
            let mut entry = said();
            entry[field] = bad;
            assert!(Entry::read(&entry).is_none(), "{field}: {}", entry[field]);
        }
        // Only of ours there is one that nobody can take.
        let mut cat = said();
        (cat["licence"], cat["by_bonekit"]) = (Value::Null, json!(true));
        assert!(Entry::read(&cat).unwrap().only_shown);
    }

    #[test]
    fn our_five_pass_the_gate_and_keep_their_maker() {
        let home = std::env::temp_dir().join(format!("bonekit-gallery-{}", std::process::id()));
        for own in &OWN {
            let [drawing, data] = own.files;
            let piece = gate::clean(drawing, Some(data)).unwrap();
            let built = piece.build(own.id).unwrap();
            let c = bonekit_play::Character::read(&built.bytes).unwrap();
            for does in own.does {
                assert!(
                    c.clip(does).is_some() || c.state(does).is_some(),
                    "{}: {does}",
                    own.id
                );
            }
            let entry = own.entry();
            assert_eq!(entry.credit.wrong(), None);
            let folder = copy(&entry.credit, &piece, &home).unwrap();
            assert_eq!(folder, home.join(own.id));
            let drawing = std::fs::read_to_string(folder.join("drawing.svg")).unwrap();
            assert_eq!(Credit::read(&drawing), Some(entry.credit.clone()));
            // It is not made twice, and nothing of the person is written over.
            assert_eq!(copy(&entry.credit, &piece, &home).unwrap(), folder);
            std::fs::write(folder.join("drawing.svg"), "mine").unwrap();
            let next = copy(&entry.credit, &piece, &home).unwrap();
            assert_eq!(next, home.join(format!("{}2", own.id)));
        }
        crate::own::remove(home).unwrap();
    }
}
