//! The window: what is open, what is chosen, and where everything stands.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bonekit_core::Scene;
use bonekit_core::gate::Credit;
use bonekit_play::Character;
use eframe::egui::text::{LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, Key, KeyboardShortcut, Modifiers, Pos2, Rect, ScrollArea,
    Sense, Ui, UiBuilder, Vec2, pos2, vec2,
};

use crate::acp;
use crate::agent;
use crate::agents::OWN;
use crate::alive::{self, Alive, Comparing, Ground, SOON};
use crate::attach::{self, Attached, Picture};
use crate::bench::Bench;
use crate::cast::{EXAMPLES, KIRANA};
use crate::chat::asked::Being;
use crate::chat::{Chat, Message, State};
use crate::chat_panel::{self, Go, View};
use crate::clicks;
use crate::clips::{self, Moves};
use crate::document::{Document, Finished};
use crate::draw::{BLANK, Draw};
use crate::earth::{self, Soil};
use crate::film;
use crate::first::{self, First};
use crate::gallery::{self, Gallery};
use crate::hand::{Hand, Moment, Pick};
use crate::icons::icon;
use crate::joints::Kind;
use crate::look::{
    self, BOLD, BRIGHT, HIT, MEDIUM, MUTED, PANEL, Pressed as Listed, SIZE, SOFT, TEXT, Weight,
};
use crate::movie::What;
use crate::movie::card::{self as movie, Films};
use crate::news::{self, News};
use crate::paint::{Atlas, Canvas, Painter};
use crate::palette::Palette;
use crate::playback::{Now, Playback};
use crate::pointer;
use crate::preferences::{self, Preferences, Wish};
use crate::ready::{self, Ready};
use crate::report::{self, Report};
use crate::show::{Places, Row, Show};
use crate::stage::{Backdrop, Place, RULE, Stage, Tool};
use crate::start::{self, For, Pressed, Start};
use crate::tabs::{self, Strip, Work};
use crate::thing::{self, Thing};
use crate::tree::{Tree, Wishes};
use crate::update::{self, Update};
use crate::welcome::{Asked, Choice, Welcome};
use crate::{motion, settings, shelf, web};

/// The smallest window.
pub const LEAST: Vec2 = vec2(960.0, 600.0 + tabs::HIGH);
const TOP: f32 = 44.0;
/// The line below the tabs, after a crash or where the window is slow.
const NOTICE: f32 = 36.0;
/// The same with why something is not saved, which may need two rows.
const FAILED: f32 = 52.0;
/// So many pictures one after the other that take longer than this are no hiccup.
const SLOW: (u32, Duration) = (8, Duration::from_millis(250));
/// The title of a panel, and the two pages of the right column.
const TITLE: f32 = 36.0;
/// How high the button is that opens the ready-made movements.
const ADD: f32 = 32.0;
const PAGE: f32 = 44.0;
/// How wide the columns are, in a wide window and in a narrow one: the layers or the moves and bones at the left, and
/// what is in hand and the chat at the right, which share one.
const LEFT: [f32; 2] = [240.0, 200.0];
const DOCK: [f32; 2] = [348.0, 300.0];
const NARROW: f32 = 1240.0;
/// From here on there is room for the words of every button beside what is said about the character.
const WIDE: f32 = 1560.0;
/// The two pages of the right column.
const PAGES: [&str; 2] = ["Design", "Chat"];
/// A drawing without a name lies in a folder that is called so, or so with a number.
const UNTITLED: &str = "untitled";
/// An agent says a moment after it that it has written a file.
const SAYS_IT: Duration = Duration::from_millis(1000);
/// The second is only for what is drawn for a page.
const MODES: [(Mode, &str); 5] = [
    (Mode::Draw, "Draw"),
    (Mode::Try, "Try"),
    (Mode::Watch, "Watch"),
    (Mode::Joints, "Joints"),
    (Mode::Pose, "Pose"),
];

/// The character on the stage, with its colours on the graphics card.
#[derive(Clone)]
pub struct Shown {
    pub finished: Arc<Finished>,
    pub atlas: Atlas,
    pub version: u64,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// The drawing itself is worked on. For just a drawing there is nothing else.
    Draw,
    /// It answers the mouse as in a page.
    Try,
    Watch,
    Joints,
    Pose,
}

/// Makes the folder that is opened at the end of the welcome: a copy of an example, or the place for new characters.
fn begin_with(choice: Choice, home: &Path) -> Result<PathBuf, String> {
    if let Choice::Example(i) = choice {
        return EXAMPLES[i].put(home);
    }
    let trouble = |e| format!("{} cannot be made: {e}", acp::shown(home));
    std::fs::create_dir_all(home).map_err(trouble)?;
    Ok(home.into())
}

/// What would lose changes, and waits for an answer.
#[derive(Clone, Copy, PartialEq)]
enum Leaving {
    Window,
    /// The tab with this number.
    Tab(u64),
}

/// What happens when a drawing has got its name.
enum Then {
    Stay,
    Close,
    /// These words go to the agent.
    Send(Message),
}

/// One character with everything that belongs to it, or the start screen, which has no character. Nothing in here is
/// shared with another tab: a tab that goes out of view is put aside as a whole and comes back as it was.
struct Tab {
    /// Its lists and fields keep their place under this number.
    id: u64,
    document: Option<Document>,
    shown: Option<Shown>,
    moves: Moves,
    tree: Tree,
    play: Playback,
    /// For [`Mode::Try`], with the version of the character that it is.
    thing: Option<(u64, Thing)>,
    palette: Palette,
    stage: Stage,
    show: Show,
    /// The mode and the clip of the picture before.
    seen: Option<(Mode, String)>,
    /// Since when a change waits for the agent to say that it is its own.
    unsaid: Option<Instant>,
    mode: Mode,
    draw: Draw,
    bench: Bench,
    hand: Hand,
    soil: Soil,
    /// The page of the right column in view: what is in hand, or the chat.
    design: bool,
    /// The name of a new clip while it is typed.
    naming: Option<String>,
    /// The name that a drawing gets when it is saved for the first time, while it is typed, and what happens then.
    calling: Option<(String, Then)>,
    /// A clip to choose as soon as it is there, and whether it is seen or worked on.
    wanted: Option<(String, Mode)>,
    /// Where the drawing lies while one of its points is dragged: its corner and its scale.
    still: Option<(Pos2, Vec2)>,
    /// The list of hints is open.
    hints: bool,
    /// The line that was just copied for an agent.
    copied: Option<String>,
    chat: Chat,
    /// A character that is made as soon as the person has read where the words go: its folder, and the words.
    making: Option<(PathBuf, Message, For)>,
    /// It is new, and was made here by an agent.
    first: Option<First>,
    /// What stands on the stage is not all that is in the files.
    veiled: bool,
    /// It is only the drawing, because character.toml does not fit to it yet.
    sketched: bool,
    ready: bool,
    /// The small picture beside its name, and the version of the character on it.
    face: Option<(u64, Canvas)>,
    /// The agent was at work when this was looked at last.
    worked: bool,
    /// It has ended since, and nobody has seen it yet.
    ended: bool,
    /// The small pictures on the card of a drawing that has begun to move.
    alive: Option<Alive>,
    ground: Ground,
    /// The card whose thing is compared with the drawing it was, and both while the graphics card has them.
    compares: Option<(usize, Option<Comparing>)>,
    /// The drawing before is in view, and this mode and clip come back after it.
    aside: Option<(Mode, String)>,
    /// The list of what it can be is open below this place.
    kinds: Option<Rect>,
    /// Where the bar over the thing that is tried begins, so that the name does not lie on it.
    tried_from: f32,
    /// Who has made it, if it came from the gallery, until the note about that is closed.
    credit: Option<Credit>,
    /// The ready-made movements.
    add: Ready,
}

impl Tab {
    fn new(id: u64, document: Option<Document>, chat: Chat) -> Tab {
        let first = document.as_ref().and_then(|d| First::of(&d.path));
        let credit = document.as_ref().and_then(|d| Credit::read(&d.drawing));
        Tab {
            id,
            document,
            shown: None,
            moves: Moves::default(),
            tree: Tree::default(),
            play: Playback::default(),
            thing: None,
            palette: Palette::default(),
            stage: Stage::on(settings::backdrop()),
            show: Show::default(),
            seen: None,
            unsaid: None,
            mode: Mode::Watch,
            draw: Draw::default(),
            design: false,
            calling: None,
            bench: Bench::default(),
            hand: Hand::default(),
            soil: Soil::default(),
            naming: None,
            wanted: None,
            still: None,
            hints: false,
            copied: None,
            chat,
            making: None,
            first,
            veiled: false,
            sketched: false,
            ready: false,
            face: None,
            worked: false,
            ended: false,
            alive: None,
            ground: Ground::default(),
            compares: None,
            aside: None,
            kinds: None,
            tried_from: 0.0,
            credit,
            add: Ready::default(),
        }
    }

    fn name(&self) -> &str {
        self.document.as_ref().map_or("", |d| &d.name)
    }

    /// An agent makes it, and not everything in the files is what the person has asked for.
    fn is_new(&self) -> bool {
        self.first.as_ref().is_some_and(First::hides)
    }

    fn unsaved(&self) -> bool {
        self.document.as_ref().is_some_and(Document::unsaved)
    }

    /// Words, pictures or a film that are meant for the agent and did not go out.
    fn unsent(&self) -> bool {
        self.document.as_ref().is_some_and(|d| self.chat.unsent(d))
    }

    /// Whether something would end or be lost by closing it.
    fn would_lose(&self) -> bool {
        self.chat.busy() || self.unsaved() || self.unsent()
    }

    /// Goes out of view. What only the eye needs is made again when it comes back.
    fn rest(&mut self) {
        self.stage.rest();
        self.draw.rest();
        self.add.close();
        self.show.stop();
        self.still = None;
        self.chat.menu = false;
        if let Some(document) = &mut self.document {
            document.end_gesture();
        }
    }

    /// Out of view its agent goes on, and its files are still looked at.
    fn refresh_behind(&mut self, ctx: &egui::Context) {
        self.chat.refresh(ctx);
        self.chat.looked_at.clear();
        if let Some(document) = &mut self.document {
            document.refresh(ctx);
            self.chat.settle(document);
        }
    }

    /// Notes whether its agent has ended, and paints the small picture when the character is another one.
    fn keep_sign(&mut self, ctx: &egui::Context, painter: &Painter, in_view: bool, zoom: f32) {
        if self.ground.waits() {
            self.ground.look();
            self.draw.pale = self.ground.light;
            self.moves.pale = self.ground.light;
            ctx.request_repaint_after(SOON);
        }
        let works = self.chat.busy();
        self.ended = !in_view && !works && (self.ended || self.worked);
        self.worked = works;
        let Some(document) = self.document.as_mut().filter(|d| !d.in_gesture()) else {
            return;
        };
        if document.is_drawing() {
            // Those of the character that it may have been before count otherwise.
            let version = u64::MAX - document.revision;
            if self.face.as_ref().is_none_or(|f| f.0 != version) {
                self.draw.refresh(document, painter);
                let size = [tabs::FACE.x, tabs::FACE.y].map(|n| (n * zoom * 2.0).round() as u32);
                self.face = self.draw.face(painter, size).map(|c| (version, c));
                self.see_ground(painter);
            }
            return;
        }
        let mut version = document.version;
        let Some(good) = document.character.clone() else {
            return;
        };
        let first = self.first.as_mut().filter(|f| f.hides());
        let hides = first.is_some();
        let finished = match first {
            Some(first) => {
                let finished;
                (version, finished) = first.now(document, &good, ctx);
                if !first.has_parts() {
                    self.face = None;
                    return;
                }
                finished
            }
            None => good,
        };
        // Those that are not whole count otherwise.
        let sign = if hides {
            (u64::MAX / 2).wrapping_sub(version)
        } else {
            version
        };
        if self.face.as_ref().is_some_and(|f| f.0 == sign) {
            return;
        }
        let c = &finished.character;
        let shown = self.shown.as_ref().filter(|s| s.version == version);
        let atlas = shown.map_or_else(|| painter.atlas(c), |s| s.atlas.clone());
        // Twice as large as it is seen, because edges are made for larger sizes.
        let size = [tabs::FACE.x, tabs::FACE.y].map(|n| (n * zoom * 2.0).round() as u32);
        let clip = c.clip("idle").unwrap_or(0);
        self.face = Some((sign, clips::portrait(painter, &atlas, c, clip, size)));
        self.see_ground(painter);
    }

    /// A drawing of dark lines gets a light ground by itself.
    fn see_ground(&mut self, painter: &Painter) {
        if let Some((_, face)) = &self.face {
            self.ground.ask(painter, face);
            let finished = self.document.as_ref().and_then(|d| d.character.as_ref());
            self.moves.left =
                finished.is_some_and(|f| alive::faces_left(&f.character, &f.texts[1]));
        }
    }

    fn sign(&self) -> tabs::Sign<'_> {
        let agent = self.chat.agent_name();
        let agent = agent.unwrap_or_else(|| "The agent".into());
        let work = if self.chat.asks() {
            Work::Asks(agent)
        } else if self.chat.busy() {
            Work::Works(agent)
        } else if self.ended {
            Work::Ended(agent, self.chat.failed_last())
        } else {
            Work::None
        };
        tabs::Sign {
            name: self.name(),
            path: self.document.as_ref().map(|d| &d.path),
            face: self.face.as_ref().map(|f| f.1.id),
            empty: self.is_new(),
            pale: self.draw.pale,
            left: self.moves.left,
            unsaved: self.unsaved(),
            work,
        }
    }
}

pub struct App {
    painter: Painter,
    start: Start,
    /// The tab in view, its place in the row, and the others in their order. The start screen is always the first.
    tab: Tab,
    at: usize,
    others: Vec<Tab>,
    /// How many tabs there have been.
    count: u64,
    strip: Strip,
    update: Update,
    /// It was started with the name of a character or a folder.
    asked: bool,
    /// The open characters are written down for the next start, unless another editor does that.
    remembers: Option<settings::Holds>,
    leaving: Option<Leaving>,
    /// The answer was to close without saving.
    gone: bool,
    /// How much of the height below the bar is the timeline.
    earth: f32,
    /// The chat is in view.
    dock: bool,
    /// The list at the name of the character is open, and where that name stands.
    menu: bool,
    crumb: Rect,
    /// The settings are open, over everything else.
    preferences: Option<Preferences>,
    /// The welcome of the first start, over everything else.
    welcome: Option<Welcome>,
    /// The agent that is connected as soon as the person has read where the words go.
    connecting: Option<String>,
    /// A question with a field was answered while the field was empty.
    refused: bool,
    /// What the editor wrote down when it crashed the last time, until somebody has answered.
    crash: Option<String>,
    /// When this picture was begun, and how many before it took too long.
    begun: Instant,
    slow: Cell<u32>,
    /// Whether it says why, below the tabs. None until it was slow for the first time.
    says_slow: Option<bool>,
    /// The card with what is new, and what it will tell as soon as nothing else asks for an answer.
    news: Option<News>,
    untold: Option<News>,
    /// What people share, and the card for one's own piece.
    gallery: Gallery,
    /// The card for a report, and what was written on it before it was closed.
    report: Option<Report>,
    /// The card for what was put into a page, and those who show such pages to the browser.
    page: Option<web::Page>,
    servers: Vec<web::Server>,
    unreported: String,
    graphics: String,
    /// Opens an address in the browser or the mail program. The tests look at it themselves.
    pub browse: Box<dyn Fn(&str)>,
    /// The card for a film, and the film that is being made.
    films: Films,
    /// Asks where a film goes. The tests answer it themselves.
    pub film: movie::Dialog,
    /// Somebody wants to close the window while a film is made.
    stops: bool,
    /// Asks for a folder. The tests answer it themselves.
    pub dialog: Box<dyn Fn() -> Option<PathBuf>>,
    /// The same for a drawing or a picture.
    pub pick: Box<dyn Fn() -> Option<PathBuf>>,
    motion: settings::Motion,
    /// How large everything in the window is, as the window and the settings were last told. The window starts at 1,
    /// so a size that was remembered also sets its smallest size in the first frame.
    size: f32,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, path: Option<PathBuf>) -> Result<App, String> {
        let state = cc.wgpu_render_state.as_ref();
        let state = state.ok_or("no graphics driver was found")?;
        look::set_style(&cc.egui_ctx);
        let mut app = App {
            painter: Painter::new(state),
            start: Start::new(&cc.egui_ctx),
            tab: Tab::new(0, None, Chat::default()),
            at: 0,
            others: vec![],
            count: 0,
            strip: Strip::default(),
            update: Update::new(&cc.egui_ctx),
            asked: path.is_some(),
            remembers: None,
            leaving: None,
            gone: false,
            earth: 0.339,
            dock: settings::dock(),
            menu: false,
            crumb: Rect::NOTHING,
            preferences: None,
            welcome: None,
            connecting: None,
            refused: false,
            crash: report::new_crash(),
            begun: Instant::now(),
            slow: Cell::new(0),
            says_slow: None,
            news: None,
            untold: None,
            gallery: Gallery::new(&cc.egui_ctx),
            report: None,
            page: None,
            servers: vec![],
            unreported: String::new(),
            graphics: report::graphics(&state.adapter.get_info()),
            browse: Box::new(report::browse),
            films: Films::new(state),
            film: movie::dialog(),
            stops: false,
            dialog: Box::new(|| rfd::FileDialog::new().pick_folder()),
            pick: Box::new(|| {
                let ends = [&["svg"], &attach::READS[..]].concat();
                let dialog = rfd::FileDialog::new().add_filter("Drawings", &ends);
                dialog.pick_file()
            }),
            motion: settings::motion(),
            size: 1.0,
        };
        let size = settings::size();
        if size != 1.0 {
            cc.egui_ctx.set_zoom_factor(size);
        }
        // Before anything is opened or written down: somebody with nothing in the settings is here for the first time.
        match settings::told_version() {
            None if !settings::welcomed() => settings::set_told_version(news::OWN),
            told => app.untold = News::since(told.as_deref(), news::OWN),
        }
        app.follow_motion();
        app.tab.stage.shows.moves = settings::moves();
        if let Some(path) = path {
            app.open(&path, &cc.egui_ctx);
        } else if !settings::welcomed() {
            // Also for whoever closes the window in the middle of it: the next start is not the first one.
            settings::set_welcomed();
            app.welcome(&cc.egui_ctx);
        }
        Ok(app)
    }

    /// Opens the characters again that were open when the editor ended, and writes down from now on which ones are.
    /// What was asked for by name stays in view. While another editor is open the list is that one's, so this one opens
    /// nothing from it and writes nothing into it, also when the other one ends first.
    pub fn remember_tabs(&mut self, ctx: &egui::Context) {
        self.remembers = settings::hold_tabs();
        if self.remembers.is_none() {
            return;
        }
        let (open, mut view) = settings::tabs();
        if self.asked {
            view = self.document().map(|d| d.path.clone());
        }
        // A drawing without a name is in no folder where somebody would look for it.
        let drafts = settings::drafts();
        let left = drafts.iter().filter(|p| !open.contains(p));
        for path in open.iter().chain(left) {
            // A drawing without a name that another editor has open belongs to that one. It was not left behind.
            let other = settings::is_draft(path) && settings::is_open(path, None);
            if self.place_of(path).is_none() && !other {
                self.add(Document::open(path, ctx));
            }
        }
        if let Some(at) = view.and_then(|path| self.place_of(&path)) {
            self.go_to(at, ctx);
        }
        self.write_tabs();
    }

    /// Shows the welcome, over what is open.
    fn welcome(&mut self, ctx: &egui::Context) {
        let home = self.start.folder.clone();
        self.welcome = Some(Welcome::new(
            ctx,
            home.unwrap_or_else(|| self.start.home.clone()),
        ));
    }

    fn write_tabs(&self) {
        if self.remembers.is_some() {
            let path = |t: &'_ Tab| t.document.as_ref().map(|d| d.path.clone());
            let open: Vec<PathBuf> = self.tabs().filter_map(path).collect();
            let open: Vec<&Path> = open.iter().map(PathBuf::as_path).collect();
            settings::set_tabs(&open, path(&self.tab).as_deref());
        }
    }

    /// All tabs in the order of the row.
    fn tabs(&self) -> impl Iterator<Item = &Tab> {
        let (left, right) = self.others.split_at(self.at);
        left.iter().chain([&self.tab]).chain(right)
    }

    /// The tab of a character that is open.
    fn place_of(&self, path: &Path) -> Option<usize> {
        let same = |t: &Tab| t.document.as_ref().is_some_and(|d| d.path == path);
        self.tabs().position(same)
    }

    /// The names of the characters that are open, for tests.
    pub fn open_characters(&self) -> Vec<String> {
        self.tabs().skip(1).map(|t| t.name().to_string()).collect()
    }

    /// Puts a character behind the others.
    fn add(&mut self, document: Document) {
        self.count += 1;
        let mut tab = Tab::new(self.count, Some(document), self.tab.chat.beside());
        tab.stage.shows_like(&self.tab.stage);
        tab.show.calm = self.tab.show.calm;
        self.others.push(tab);
    }

    /// Shows this tab.
    fn go_to(&mut self, at: usize, ctx: &egui::Context) {
        self.close_pages();
        if at == self.at || at > self.others.len() {
            return;
        }
        let new = self.others.remove(at - usize::from(at > self.at));
        let mut old = std::mem::replace(&mut self.tab, new);
        old.rest();
        self.arrive(&old, ctx);
        self.others.insert(self.at - usize::from(self.at > at), old);
        self.at = at;
        self.write_tabs();
    }

    /// The tab that is in view now takes over from the one before what holds for the whole window.
    fn arrive(&mut self, before: &Tab, ctx: &egui::Context) {
        self.menu = false;
        self.tab.stage.shows_like(&before.stage);
        self.tab.show.calm = before.show.calm;
        self.tab.chat.follow();
        // What had the keyboard is not there any more.
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
        self.strip.follow();
        let title = match &self.tab.document {
            Some(document) => format!("{} - Bonekit", document.name),
            None => "Bonekit".into(),
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        ctx.request_repaint();
    }

    /// An empty canvas in a tab of its own. It lies beside the settings until it is saved and gets a name.
    /// Whether that went well.
    fn start_drawing(&mut self, ctx: &egui::Context) -> bool {
        match settings::new_draft(UNTITLED, BLANK) {
            Ok(folder) => self.open(&folder, ctx),
            Err(trouble) => {
                self.start.refused = Some(trouble);
                return false;
            }
        }
        true
    }

    /// The chat with words to begin with, for the character in view, or for a copy of Kirana when there is none.
    fn try_colour(&mut self, ctx: &egui::Context) {
        let own = self.tab.document.as_ref().filter(|d| d.is_folder());
        let own = own.and_then(|d| d.character.as_ref());
        if !own.is_some_and(|c| !crate::thing::is_ui(&c.character)) {
            match EXAMPLES[KIRANA].put(self.start.place()) {
                Ok(folder) => self.open(&folder, ctx),
                Err(trouble) => {
                    self.go_to(0, ctx);
                    self.start.refused = Some(trouble);
                    return;
                }
            }
        }
        (self.tab.mode, self.tab.design) = (Mode::Watch, false);
        if self.tab.chat.draft.is_empty() {
            self.tab.chat.draft = "Let it turn red in this clip".into();
        }
    }

    /// Opens a drawing of another program. It is copied, so that its own file stays as it is.
    fn open_drawing(&mut self, file: &Path, ctx: &egui::Context) {
        let folder = drawing_from(file).and_then(|drawing| {
            let name = file.file_stem().unwrap_or_default().to_string_lossy();
            settings::new_draft(&plain_name(&name), &drawing)
        });
        match folder {
            Ok(folder) => {
                self.open(&folder, ctx);
                let file = file.file_name().unwrap_or_default().to_string_lossy();
                let says = format!("This is a copy of {file}. That file stays as it is.");
                self.tab.draw.say(&says, ctx.input(|i| i.time));
            }
            Err(trouble) => {
                self.go_to(0, ctx);
                self.start.refused = Some(trouble);
            }
        }
    }

    /// What is proposed when a drawing gets its name: the one of the file that it was copied from.
    fn call(&mut self, then: Then) {
        let name = self.tab.document.as_ref().map(|d| d.name.clone());
        let name = name.filter(|n| !n.starts_with(UNTITLED));
        self.tab.calling = Some((name.unwrap_or_default(), then));
    }

    /// Saves, and asks for a name before that if there is none yet.
    fn save(&mut self) {
        let Some(document) = &mut self.tab.document else {
            return;
        };
        match document.is_draft() {
            true => self.call(Then::Stay),
            false => document.save(),
        }
    }

    /// Closes a tab, but not over changes that are not saved, an agent at work or words that were not sent.
    fn ask_to_close(&mut self, at: usize, ctx: &egui::Context) {
        let loses = |t: &Tab| t.document.is_some() && t.would_lose();
        if self.tabs().nth(at).is_some_and(loses) {
            // The person sees what the question is about.
            self.go_to(at, ctx);
            self.leaving = Some(Leaving::Tab(self.tab.id));
        } else {
            self.close(at, ctx);
        }
    }

    fn close(&mut self, at: usize, ctx: &egui::Context) {
        if at == 0 || at > self.others.len() {
            return;
        }
        let mut old = if at == self.at {
            // The next one comes into view, or the one before the last one.
            let next = at.min(self.others.len() - 1);
            let new = self.others.remove(next);
            let old = std::mem::replace(&mut self.tab, new);
            self.at = next;
            self.arrive(&old, ctx);
            old
        } else {
            let old = self.others.remove(at - usize::from(at > self.at));
            self.at -= usize::from(at < self.at);
            old
        };
        // The agent keeps the conversation, and the editor remembers which one it was.
        old.chat.stop_agent();
        if let Some(document) = &mut old.document {
            old.chat.settle(document);
        }
        if let Some(document) = old
            .document
            .as_mut()
            .filter(|d| d.is_draft() && !d.unsaved())
        {
            document.forget_draft();
        }
        self.write_tabs();
    }

    /// Whether anything moves by itself follows the settings.
    fn follow_motion(&mut self) {
        self.tab.show.calm = settings::calm();
        self.tab.stage.shows.agent = settings::agent().unwrap_or(!self.tab.show.calm);
    }

    /// Shows the characters of a folder, or a character in a tab of its own. One that is open already is not opened
    /// twice.
    fn open(&mut self, path: &Path, ctx: &egui::Context) {
        let ends = |end: &str| {
            path.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(end))
        };
        if path.is_file() && ends("svg") && !path.ends_with("drawing.svg") {
            return self.open_drawing(path, ctx);
        }
        if start::is_home(path) {
            self.start.keep(path);
            return self.go_to(0, ctx);
        }
        let place = Document::place(path);
        if self.place_of(&place).is_none() {
            let document = Document::open(&place, ctx);
            if (document.character.is_some() || document.revision > 0) && !document.is_draft() {
                self.start.remember(&document.path);
            }
            self.add(document);
        }
        if let Some(at) = self.place_of(&place) {
            self.go_to(at, ctx);
        }
    }

    /// Whether everything that was asked for is in the picture.
    pub fn settled(&self) -> bool {
        if let Some(welcome) = &self.welcome {
            return welcome.ready();
        }
        match &self.tab.document {
            // Below the settings nothing of it is painted.
            Some(document) if self.preferences.is_some() => !document.busy(),
            None if self.preferences.is_some() => true,
            Some(document) => {
                let tab = &self.tab;
                let alive = tab.alive.as_ref().is_some_and(|a| a.ground.waits());
                let asks = tab.ground.waits() || tab.compares.is_some() || alive;
                tab.ready && !document.busy() && !tab.show.busy() && !asks
            }
            None => self.start.settled() && (!self.gallery.is_open() || self.gallery.wall.ready()),
        }
    }

    pub fn document(&self) -> Option<&Document> {
        self.tab.document.as_ref()
    }

    /// The middle of a shape of the drawing in the window, for tests.
    pub fn shape(&self, name: &str, window: Rect) -> Option<Pos2> {
        self.tab.draw.spot(name, self.sky(self.below_strip(window)))
    }

    /// A place of the drawing in the window, for tests.
    pub fn place_of_drawing(&self, at: [f64; 2], window: Rect) -> Pos2 {
        self.tab
            .draw
            .place_of(at, self.sky(self.below_strip(window)))
    }

    /// A point of the shape in hand in the window, for tests.
    pub fn point_of_shape(&self, n: usize, window: Rect) -> Option<Pos2> {
        self.tab
            .draw
            .point_spot(n, self.sky(self.below_strip(window)))
    }

    /// What is chosen in the drawing, for tests.
    pub fn chosen_shapes(&self) -> Vec<String> {
        self.tab.draw.chosen_names().collect()
    }

    /// Where the gradient of what is chosen begins and ends in the drawing, for tests.
    pub fn gradient_ends(&self) -> Option<[kurbo::Point; 2]> {
        self.tab.draw.shaded().map(|(_, _, g)| g.ends)
    }

    /// How much of the drawing looks different at rest since it has begun to move, from 0 to 1, for tests.
    pub fn changed_at_rest(&self) -> Option<f64> {
        let made = self.tab.chat.made_last()?.2;
        Some(made.differs?.part)
    }

    /// The name of the chosen clip and the second in it.
    pub fn playing(&self) -> Option<(&str, f64)> {
        let c = &self.tab.shown.as_ref()?.finished.character;
        Some((&c.clips[self.tab.play.clip].name, self.tab.play.at(c)))
    }

    /// Whether the chosen clip is one that the person has asked for.
    fn has_moves(&self) -> bool {
        let first = self.tab.first.as_ref().filter(|f| f.hides());
        let first = first.zip(self.playing());
        first.is_none_or(|(first, (clip, _))| first.has_clip(clip))
    }

    /// Stops at this second of the clip.
    pub fn seek(&mut self, second: f64) {
        if let Some(shown) = &self.tab.shown {
            self.tab.play.seek(&shown.finished.character, second);
        }
    }

    /// Where a point of character.toml is in the window.
    pub fn spot(&self, joint: &str, window: Rect) -> Option<Pos2> {
        let place = self.place(self.sky(self.below_strip(window)))?;
        Some(place.at(self.tab.bench.joint(joint)?.at))
    }

    /// The middle of a limb in the window, or a foot.
    pub fn limb(&self, name: &str, window: Rect) -> Option<Pos2> {
        let finished = &self.tab.shown.as_ref()?.finished;
        let at = moment(&self.tab.play, finished);
        let sky = self.sky(self.below_strip(window));
        self.tab.hand.grip(name, at, self.place(sky)?)
    }

    /// Looks for agents in these folders only and remembers nothing about them, for tests.
    pub fn look_for_agents_in(&mut self, places: Vec<PathBuf>) {
        self.tab.chat.look_only_in(places.clone());
        for tab in &mut self.others {
            tab.chat.look_only_in(places.clone());
        }
    }

    /// The same as after a new start of the editor, with what it remembers.
    pub fn look_for_agents_in_and_remember(&mut self, places: &[PathBuf]) {
        for tab in [&mut self.tab].into_iter().chain(&mut self.others) {
            tab.chat.look_only_in_and_remember(places.to_vec());
        }
    }

    /// The step of the welcome that is in view, from 1 to 5.
    pub fn welcome_step(&self) -> Option<usize> {
        self.welcome.as_ref().map(Welcome::step)
    }

    /// The characters of the welcome: their names, where they stand and what they do.
    pub fn cast(&self) -> Vec<(&'static str, Vec2, String)> {
        self.welcome.as_ref().map_or(vec![], Welcome::cast)
    }

    /// Those that stand on the stage of the welcome, with the box around all of each.
    pub fn seen(&self) -> Vec<(&'static str, Rect)> {
        self.welcome.as_ref().map_or(vec![], Welcome::seen)
    }

    /// Where the welcome puts characters, for tests.
    pub fn set_home(&mut self, folder: PathBuf) {
        if let Some(welcome) = &mut self.welcome {
            welcome.home.clone_from(&folder);
        }
        self.start.home = folder;
    }

    /// Why something could not be attached.
    pub fn chat_trouble(&self) -> Option<String> {
        self.tab.chat.trouble.clone()
    }

    /// The seconds between which a film goes along.
    pub fn film_part(&self) -> Option<[f64; 2]> {
        self.tab.chat.film.as_ref().map(|f| f.part)
    }

    /// Whether an agent is at work.
    pub fn agent_works(&self) -> bool {
        self.tab.chat.busy()
    }

    /// The person has read where the words go, as on every day but the first.
    pub fn told_about_agent(&mut self) {
        self.tab.chat.told();
    }

    /// How long the person waits for shapes that become one, so that no test depends on how fast its computer is.
    pub fn wait_to_join(&mut self, patience: std::time::Duration) {
        self.tab.draw.patience = patience;
    }

    /// For a film of a run that was recorded, see [`Chat::seconds`].
    pub fn set_agent_seconds(&mut self, seconds: u64) {
        self.tab.chat.seconds = Some(seconds);
    }

    /// Whether a change of the agent is on its way into the picture.
    pub fn agent_shows(&self) -> bool {
        self.tab.show.busy()
    }

    /// Whether something the agent has written is on its way into the picture.
    pub fn agent_draws(&self) -> bool {
        self.tab.show.busy()
    }

    /// The pointers of an agent at work, as the switch in the list does it but without remembering it.
    pub fn show_agent(&mut self, shown: bool) {
        self.tab.stage.shows.agent = shown;
    }

    /// The pointers of the agent in the window, with their tags where these are seen, and what they say.
    pub fn agent_pointers(&self) -> &[(Pos2, Option<Rect>, String)] {
        match self.tab.show.awake() {
            true => &self.tab.show.seen,
            false => &[],
        }
    }

    /// The moves with a small picture in the list, and which picture it is. One that is painted again is another one.
    pub fn pictured(&self) -> BTreeMap<String, egui::TextureId> {
        self.tab.moves.pictures()
    }

    /// Builds into this folder of a game from now on. The window asks for it with a dialog.
    pub fn set_game(&mut self, folder: Option<PathBuf>) {
        if let Some(document) = &mut self.tab.document {
            document.set_game(folder);
        }
    }

    /// A picture is done, painted by the processor or by a graphics card.
    pub fn painted(&self, by_processor: bool, took: Duration) {
        let slow = by_processor && took > SLOW.1;
        self.slow.set(if slow { self.slow.get() + 1 } else { 0 });
    }

    /// The window without the row of tabs, and without a line below it.
    fn below_strip(&self, window: Rect) -> Rect {
        let line = match self.crash.is_some() || self.says_slow == Some(true) {
            _ if self.not_saved().is_some() => FAILED,
            true => NOTICE,
            false => 0.0,
        };
        window.with_min_y(window.top() + tabs::high(self.size) + line)
    }

    /// Why the character in view is not saved. The line below its name has no room for it in a small window.
    fn not_saved(&self) -> Option<&str> {
        let document = self.tab.document.as_ref()?;
        let waits = document.unsaved() || document.is_draft();
        document.failed.as_deref().filter(|_| waits)
    }

    /// Where everything stands. The line between two regions belongs to one of them.
    fn areas(&self, whole: Rect) -> Areas {
        let narrow = usize::from(whole.width() < NARROW);
        // Without a character there are no clips, and a finished file has nothing that could be changed.
        let left = self.tab.document.as_ref().map_or(0.0, |_| LEFT[narrow]);
        let folder = self.tab.document.as_ref().is_some_and(Document::is_folder);
        // The wall takes all of the room.
        let wall = self.tab.add.open;
        let dock = if folder && self.dock && !wall {
            DOCK[narrow]
        } else {
            0.0
        };
        let (top, below) = whole.split_top_bottom_at_y(whole.top() + TOP);
        let (rest, dock) = below.split_left_right_at_x(below.right() - dock);
        // The timeline goes below the three others, so that its names end where the left column ends.
        let low = match self.tab.document {
            Some(_) if !wall && !matches!(self.tab.mode, Mode::Try | Mode::Draw) => {
                (rest.height() * self.earth).round()
            }
            _ => 0.0,
        };
        let (rest, earth) = rest.split_top_bottom_at_y(rest.bottom() - low);
        let (left, sky) = rest.split_left_right_at_x(rest.left() + left);
        Areas {
            top,
            left,
            dock,
            sky,
            earth,
        }
    }

    fn sky(&self, whole: Rect) -> Rect {
        let sky = self.areas(whole).sky;
        // The rulers belong to the plain sheet.
        let plain = self.tab.document.is_some() && self.tab.stage.backdrop == Backdrop::Plain;
        let plain = plain && self.tab.mode != Mode::Draw;
        let rule = match plain && self.tab.stage.shows.rulers {
            true => RULE,
            false => 0.0,
        };
        Rect::from_min_max(sky.min + vec2(rule, rule), sky.max)
    }

    fn place(&self, sky: Rect) -> Option<Place> {
        let finished = &self.tab.shown.as_ref()?.finished;
        let left = self.tab.play.left;
        let place = |c: &Character| self.tab.stage.place(sky, c, left);
        let mut place = self.tab.show.place(place(&finished.character), place);
        place.origin = finished.origin;
        if let Some((corner, scale)) = self.tab.still {
            let [x, y] = finished.origin.map(|n| n as f32);
            place.scale = scale;
            place.foot = corner + vec2(x, y) * scale;
        }
        Some(place)
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        self.tab.chat.refresh(ctx);
        if let Some(words) = self.tab.chat.unnamed.take() {
            self.call(Then::Send(words));
        }
        let Some(document) = &mut self.tab.document else {
            return;
        };
        document.refresh(ctx);
        // What is under the hand stays there until it lets go.
        if !self.tab.draw.pulls() {
            self.tab.chat.settle(document);
        }
        let open = self.others.iter().filter_map(|t| t.document.as_ref());
        let open: Vec<&Path> = open.map(|d| d.path.as_path()).collect();
        self.tab.chat.tell_of_others(document, &open);
        self.tab.bench.refresh(document);
        if document.is_drawing() {
            let before = self.tab.shown.take();
            if let Some(shown) = before.filter(|_| document.looks_back()) {
                let clip = &shown.finished.character.clips[self.tab.play.clip];
                self.tab.aside = Some((self.tab.mode, clip.name.clone()));
            }
            self.tab.thing = None;
            if self.tab.mode != Mode::Draw {
                self.tab.mode = Mode::Draw;
                // The card in the chat says what was taken back, or shows what was there before.
                self.tab.design |= self.tab.chat.items.is_empty();
            }
        }
        if document.character.is_none()
            && !document.problems.is_empty()
            && let Some(first) = self.tab.first.as_mut().filter(|f| f.hides())
        {
            document.character = first.stand_in(&document.name);
        }
        let Some(finished) = document.character.clone() else {
            return;
        };
        if let Some(first) = &mut self.tab.first {
            first.follow(document, &self.tab.chat);
        }
        let first = self.tab.first.as_mut().filter(|f| f.hides());
        let hides = first.is_some();
        let (version, finished) = match first {
            Some(first) => first.now(document, &finished, ctx),
            None => (document.version, finished),
        };
        let sketch = version != document.version;
        if hides {
            // There is nothing yet that a hand could take.
            self.tab.mode = Mode::Watch;
            self.tab.design = false;
        }
        let whole = self.tab.veiled && !hides;
        let new = self.tab.shown.as_ref().is_none_or(|s| s.version != version);
        let new = new || self.tab.veiled != hides;
        // A change of the files may be the agent's, which has not said so yet.
        let open = self.tab.chat.writes() && !self.tab.chat.wrote(&finished.texts);
        let open = open && !sketch && document.has_news() && self.tab.stage.shows.agent;
        let unsaid = new
            && open
            && self.tab.shown.is_some()
            && self.tab.unsaid.get_or_insert_with(Instant::now).elapsed() < SAYS_IT;
        if new && self.tab.show.busy() {
            // One after the other, or the first one would never be seen.
            self.tab.show.hurry();
        } else if new && unsaid {
            ctx.request_repaint_after(Duration::from_millis(20));
        } else if new {
            self.tab.unsaid = None;
            self.tab.veiled = hides;
            let hidden = self.tab.first.as_ref().filter(|_| hides).map(First::hidden);
            [self.tab.moves.hidden, self.tab.tree.hidden] = hidden.unwrap_or_default();
            let c = &finished.character;
            let before = self.tab.shown.take();
            let clips = before.as_ref().map(|s| &s.finished.character.clips);
            let old = clips.map(|c| c[self.tab.play.clip].name.clone());
            // A clip may have come or gone.
            match old.and_then(|name| c.clip(&name)) {
                Some(clip) => {
                    self.tab.play.clip = clip;
                    self.tab.play.forget();
                }
                None => self.tab.play.choose(c.clip("idle").unwrap_or(0)),
            }
            // The first move of a new one is played as soon as it is there.
            if let Some(first) = self.tab.first.as_ref().filter(|_| hides)
                && !first.has_clip(&c.clips[self.tab.play.clip].name)
                && let Some(clip) = c.clips.iter().position(|c| first.has_clip(&c.name))
            {
                self.tab.play.choose(clip);
                self.tab.play.playing = true;
            }
            let shown = Shown {
                atlas: self.painter.atlas(c),
                version,
                finished,
            };
            // Only what the agent itself has written is shown as its work.
            let own = sketch || self.tab.chat.wrote(&shown.finished.texts);
            let own = own && document.has_news();
            let c = &shown.finished.character;
            let is_ui = thing::is_ui(c);
            if let Some(before) = &before {
                // The person wanted it to be something else.
                match self.tab.mode {
                    _ if whole => {
                        self.tab.mode = if is_ui { Mode::Try } else { Mode::Watch };
                        self.tab.play.left = alive::faces_left(c, &shown.finished.texts[1]);
                    }
                    Mode::Try if !is_ui => self.tab.mode = Mode::Watch,
                    Mode::Watch if is_ui && !thing::is_ui(&before.finished.character) => {
                        self.tab.mode = Mode::Try;
                    }
                    _ => {}
                }
            } else {
                if is_ui && !hides {
                    self.tab.mode = Mode::Try;
                }
                self.tab.play.left = alive::faces_left(c, &shown.finished.texts[1]);
                let became = self.tab.chat.became.take();
                let back = self.tab.aside.take().filter(|_| became.is_none());
                if let Some(clip) = &became {
                    if !is_ui {
                        self.tab.mode = Mode::Watch;
                    }
                    self.tab.play.playing = true;
                    self.tab
                        .play
                        .choose(c.clip(clip).unwrap_or(self.tab.play.clip));
                    // The card stands in the chat.
                    self.tab.design = false;
                    self.dock = true;
                }
                if let Some((mode, clip)) = back {
                    self.tab.mode = mode;
                    self.tab
                        .play
                        .choose(c.clip(&clip).unwrap_or(self.tab.play.clip));
                }
            }
            if let Some(before) = before.filter(|_| own && self.tab.stage.shows.agent) {
                // What was seen of the drawing alone is not drawn once more.
                let drawn = std::mem::replace(&mut self.tab.sketched, sketch);
                self.tab.show.arrive(before, &shown, drawn);
            }
            self.tab.shown = Some(shown);
        }
        // Once, as soon as it stands on the stage: is it still the drawing of the person?
        if let (Some((item, card, made)), Some(shown)) =
            (self.tab.chat.made_last(), &self.tab.shown)
            && made.differs.is_none()
            && card.after == shown.finished.texts
        {
            if self.tab.compares.as_ref().is_none_or(|c| c.0 != item) {
                let before = Scene::read(&card.before[1], None).ok();
                let both = before.and_then(|b| alive::compare(&self.painter, &b, shown));
                self.tab.compares = Some((item, both));
            }
            let both = self.tab.compares.as_mut().and_then(|c| c.1.as_mut());
            if let Some(differs) = both.map_or(
                Some(crate::chat::asked::Differs::default()),
                Comparing::answer,
            ) {
                self.tab.compares = None;
                self.tab.chat.compared(item, differs);
            } else {
                ctx.request_repaint_after(SOON);
            }
        } else {
            self.tab.compares = None;
        }
        if let Some(shown) = &self.tab.shown {
            let c = &shown.finished.character;
            let wanted = self.tab.wanted.as_ref();
            if let Some((clip, mode)) = wanted.and_then(|w| Some((c.clip(&w.0)?, w.1))) {
                self.tab.wanted = None;
                self.tab.play.choose(clip);
                self.tab.mode = mode;
                if mode == Mode::Pose {
                    self.tab
                        .play
                        .seek(c, (c.clips[clip].length * 50.0).round() / 100.0);
                    self.tab.design = true;
                } else {
                    self.tab.play.playing = true;
                }
            }
            // What was asked for is seen, unless the hand is at work on something else.
            let brought = self.tab.chat.brought.as_ref().filter(|_| !hides);
            if let Some(clip) = brought.and_then(|name| c.clip(name)) {
                self.tab.chat.brought = None;
                if matches!(self.tab.mode, Mode::Watch | Mode::Try) {
                    self.tab.play.choose(clip);
                    self.tab.play.playing = true;
                }
            }
            let current = document.current();
            self.tab.hand.refresh(&shown.finished, version, current);
        }
    }

    /// Tells the show what the agent does, and ends it when the person does something.
    fn watch_agent(&mut self, ctx: &egui::Context, whole: Rect) {
        let areas = self.areas(whole);
        let looked = std::mem::take(&mut self.tab.chat.looked_at);
        // With nothing on the stage its own line says the same, and the pointer comes with the first part.
        let first = self.tab.first.as_ref().filter(|f| f.hides());
        let empty = first.is_some_and(|f| !f.has_parts());
        let Some(document) = self
            .tab
            .document
            .as_ref()
            // What is tried is always the last good version.
            .filter(|_| self.tab.stage.shows.agent && self.tab.mode != Mode::Try && !empty)
        else {
            return self.tab.show.stop();
        };
        let clip = self.tab.shown.as_ref().map(|s| {
            let clips = &s.finished.character.clips;
            (self.tab.mode, clips[self.tab.play.clip].name.clone())
        });
        // Another clip or mode is another picture.
        let turned = self.tab.seen.is_some() && clip.is_some() && self.tab.seen != clip;
        self.tab.seen = clip;
        let hands = [areas.sky, areas.earth, areas.left];
        let takes = ctx.input(|i| {
            let pressed = i.pointer.any_pressed();
            let at = i.pointer.press_origin().filter(|_| pressed);
            at.is_some_and(|at| hands.iter().any(|r| r.contains(at)))
        });
        let key = |e: &egui::Event| matches!(e, egui::Event::Key { pressed: true, .. });
        let types = ctx.text_edit_focused() || !ctx.input(|i| i.events.iter().any(key));
        let draws = self.tab.mode == Mode::Draw;
        let given_up = !draws && self.tab.show.busy() && !document.has_news();
        if turned || takes || !types || document.looks_back() || given_up {
            self.tab.show.stop();
        }
        // What it wrote last may still be on its way here.
        let written = self.tab.chat.last_written();
        let here = self.tab.shown.as_ref().map(|s| &s.finished.texts);
        let comes = written.is_some() && written != here && document.problems.is_empty();
        let doing = self.tab.chat.doing();
        let doing = doing.or_else(|| {
            let comes = !draws && comes && document.has_news();
            Some((
                self.tab.chat.agent_name().filter(|_| comes)?,
                "is done".into(),
            ))
        });
        self.tab.show.follow(doing);
        for clip in looked {
            self.tab.show.looked(&clip);
        }
    }

    /// The pointers of the agent, over everything that stands in the window.
    fn point(&mut self, ui: &Ui, at: egui::layers::ShapeIdx) {
        if self.tab.mode == Mode::Draw {
            let p = ui.painter();
            let show = &mut self.tab.show;
            show.plan_sketch();
            let mut all = show.pointers();
            show.hang_tags(&mut all, &|name, words| pointer::wide(p, name, words));
            let Places { sky, window, .. } = show.places;
            let (shape, seen) = pointer::shapes(p, &all, sky, window);
            show.seen = seen;
            let under = pointer::ripples(&show.ripples());
            p.set(at, egui::Shape::Vec(vec![under, shape]));
            return ui.ctx().request_repaint();
        }
        let Some(shown) = &self.tab.shown else { return };
        let c = &shown.finished.character;
        let places = &mut self.tab.show.places;
        places.rows.clear();
        let clips = self.tab.moves.places.iter();
        let clips = clips.map(|(i, at)| (Row::Clip(c.clips[*i].name.clone()), *at));
        places.rows.extend(clips);
        let bones = self.tab.tree.places.iter();
        let bones = bones.map(|(i, at)| (Row::Bone(c.file.head.bones[*i].name.clone()), *at));
        places.rows.extend(bones);
        match self.tab.mode {
            Mode::Joints => {
                let dots = self.tab.bench.places.iter();
                let dots = dots.map(|(name, at)| (Row::Point(name.clone()), *at));
                places.rows.extend(dots);
                places.layers.clear();
            }
            _ => places.layers.clone_from(&self.tab.soil.places),
        }
        places.count = self.tab.bench.joints().count();
        places.ruler = self.tab.soil.ruler;
        let p = ui.painter();
        let clip = (self.tab.mode != Mode::Joints).then_some(self.tab.play.clip);
        let wide = |name: Option<&str>, words: &str| pointer::wide(p, name, words);
        self.tab.show.plan(shown, clip, &wide);
        let Places { sky, window, .. } = self.tab.show.places;
        let (shape, seen) = pointer::shapes(p, &self.tab.show.pointers(), sky, window);
        self.tab.show.seen = seen;
        let under = pointer::ripples(&self.tab.show.ripples());
        p.set(at, egui::Shape::Vec(vec![under, shape]));
        ui.ctx().request_repaint();
    }

    fn choose_folder(&mut self, ctx: &egui::Context) {
        if let Some(folder) = (self.dialog)() {
            self.open(&folder, ctx);
        }
    }

    /// What is dropped on the window or pasted. Pictures and films go along with the next message, everything else is
    /// opened. Not behind a question, which is about what is in view.
    fn take_in(&mut self, ctx: &egui::Context) {
        if self.asks() {
            return;
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            let files = i.raw.dropped_files.iter();
            files.map(|f| f.path().to_path_buf()).collect()
        });
        // A finished file has no chat.
        let chat = self.tab.document.as_ref().is_none_or(Document::is_folder);
        let (pictures, others): (Vec<_>, Vec<_>) = dropped
            .into_iter()
            .partition(|p| chat && attach::is_picture(p));
        for path in &pictures {
            self.tab.chat.attach(Attached::file(path, ctx));
        }
        let (films, others): (Vec<_>, Vec<_>) =
            others.into_iter().partition(|p| chat && film::is_film(p));
        for path in &films {
            self.tab.chat.attach_film(path, ctx);
        }
        let taken = !pictures.is_empty() || !films.is_empty();
        for path in others.iter().filter(|_| !taken) {
            self.open(path, ctx);
        }
        if chat && self.tab.chat.agent().is_some() {
            let pasted = ctx.input(|i| {
                let pictures = i.events.iter().filter_map(|e| match e {
                    egui::Event::PasteImage(picture) => Some(picture.clone()),
                    _ => None,
                });
                pictures.collect::<Vec<_>>()
            });
            for picture in pasted {
                self.tab.chat.attach(Attached::pasted(&picture, ctx));
            }
        }
    }

    /// A picture of the chat, over everything else.
    fn large(&mut self, ui: &mut Ui, whole: Rect) {
        let Some(picture) = &self.tab.chat.large else {
            return;
        };
        if attach::large(ui, whole, picture) {
            self.tab.chat.large = None;
        }
    }

    /// The keys that work everywhere, also over the settings and the welcome.
    fn keys_everywhere(&mut self, ui: &Ui) {
        if self.asks() {
            return;
        }
        let pressed = |key| {
            let shortcut = KeyboardShortcut::new(Modifiers::COMMAND, key);
            ui.input_mut(|i| i.consume_shortcut(&shortcut))
        };
        if pressed(Key::O) {
            self.choose_folder(ui.ctx());
        }
        if pressed(Key::Comma) {
            // The key that opens the settings also ends them.
            let open = self.preferences.is_some();
            self.close_pages();
            if !open {
                self.open_preferences();
            }
        }
    }

    /// The keys that work in every mode.
    fn shortcuts(&mut self, ui: &Ui) {
        if self.asks() {
            return;
        }
        let pressed = |modifiers, key| {
            let shortcut = KeyboardShortcut::new(modifiers, key);
            ui.input_mut(|i| i.consume_shortcut(&shortcut))
        };
        let Some(document) = self.tab.document.as_mut().filter(|d| d.is_folder()) else {
            return;
        };
        // What is typed has an undo of its own.
        if !ui.ctx().text_edit_focused() {
            // The longer one first, or it would count as the shorter one.
            if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                || pressed(Modifiers::COMMAND, Key::Y)
            {
                document.redo();
            }
            if pressed(Modifiers::COMMAND, Key::Z) && !self.tab.draw.take_back() {
                document.undo();
            }
        }
        if pressed(Modifiers::COMMAND, Key::S) {
            return self.save();
        }
        if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::C) {
            self.copy_for_agent(ui.ctx());
        }
        if ui.ctx().text_edit_focused() {
            return;
        }
        for (key, (mode, _)) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5]
            .into_iter()
            .zip(self.modes())
        {
            if pressed(Modifiers::NONE, key) {
                self.turn_to(mode);
            }
        }
    }

    /// The modes that this character has.
    fn modes(&self) -> Vec<(Mode, &'static str)> {
        let shown = self.tab.shown.as_ref();
        let ui = shown.is_some_and(|s| thing::is_ui(&s.finished.character));
        let mut all = MODES.to_vec();
        all.retain(|m| ui || m.0 != Mode::Try);
        all
    }

    fn turn_to(&mut self, mode: Mode) {
        self.tab.add.close();
        if self.tab.is_new() || self.tab.document.as_ref().is_some_and(Document::is_drawing) {
            return;
        }
        match mode {
            Mode::Pose => self.start_posing(),
            _ => self.tab.mode = mode,
        }
        self.tab.design = !matches!(mode, Mode::Watch | Mode::Try);
    }

    /// What is in view and in hand, as one line that an agent can act on without seeing the window.
    pub fn for_agent(&self) -> Option<String> {
        let document = self.tab.document.as_ref().filter(|d| d.is_folder())?;
        let text = &document.text;
        let mut words = vec![document.name.clone()];
        if self.tab.mode == Mode::Draw {
            if document.is_drawing() {
                words.push("just a drawing without a character.toml".into());
            }
            let draw = &self.tab.draw;
            let chosen = draw.chosen_names().zip(draw.chosen_lines());
            let chosen: Vec<String> = chosen
                .take(8)
                .map(|(name, line)| format!("\"{name}\" (drawing.svg line {line})"))
                .collect();
            words.push(match chosen.is_empty() {
                true => "the drawing is in view, nothing is chosen".into(),
                false => format!("chosen in the drawing: {}", chosen.join(", ")),
            });
        } else if self.tab.mode == Mode::Joints {
            words.push(match self.tab.bench.chosen() {
                Some(j) => {
                    let at = match j.kind {
                        Kind::Bend => format!("y = {}", j.at[1]),
                        _ => format!("[{}, {}]", j.at[0], j.at[1]),
                    };
                    let line = agent::line_of(text, j.written());
                    format!(
                        "{} at {at} in drawing.svg, {}, character.toml line {line}",
                        j.name, j.about
                    )
                }
                None => "as drawn".into(),
            });
        } else if let (Mode::Try, Some((_, thing))) = (self.tab.mode, &self.tab.thing) {
            words.push("tried with the mouse, as in a page".into());
            let states = thing.c.states.iter().enumerate();
            let on = states.filter(|(i, _)| thing.is_on(*i));
            let on: Vec<&str> = on.map(|(_, s)| &s.clip.name[..]).collect();
            if !on.is_empty() {
                words.push(format!("with [state.{}] on", on.join("] and [state.")));
            }
        } else {
            let finished = &self.tab.shown.as_ref()?.finished;
            let at = moment(&self.tab.play, finished);
            let section = document.section_of(at.name());
            let second = self.tab.play.at(&finished.character);
            words.push(format!("[{section}] at {second:.2} s"));
            if self.tab.mode == Mode::Watch && self.tab.play.left {
                words.push("facing left".into());
            }
            let chosen = self
                .tab
                .hand
                .words(at)
                .filter(|_| self.tab.mode == Mode::Pose);
            let channels = chosen.map_or(vec![], |(what, channels)| {
                words.push(what);
                channels
            });
            words.push(agent::place_of(text, &section, &channels));
        }
        if document.unsaved() {
            words.push("changed here and not saved yet".into());
        }
        Some(words.join(", "))
    }

    fn copy_for_agent(&mut self, ctx: &egui::Context) {
        if let Some(line) = self.for_agent() {
            let document = self.tab.document.as_ref();
            let credit = document.and_then(|d| Credit::read(&d.drawing));
            let notice = credit.map_or("", |_| crate::gallery::NOTICE);
            ctx.copy_text(format!("{line}{notice}"));
            self.tab.copied = Some(line);
        }
    }

    fn start_posing(&mut self) {
        if self.tab.is_new() {
            return;
        }
        if self.tab.mode != Mode::Pose
            && let Some(shown) = &self.tab.shown
        {
            let c = &shown.finished.character;
            self.tab.play.seek(c, self.tab.play.second(c));
            // The numbers of what was just taken in hand.
            self.tab.design = true;
        }
        self.tab.mode = Mode::Pose;
    }

    fn keys(&mut self, ui: &Ui, sky: Rect) {
        if self.asks() || ui.ctx().text_edit_focused() {
            return;
        }
        if self.tab.mode == Mode::Draw {
            if let Some(document) = &mut self.tab.document {
                // An answer may have given the shapes other numbers just now.
                self.tab.draw.refresh(document, &self.painter);
                self.tab.draw.keys(ui, sky, document, &self.painter);
            }
            return;
        }
        let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        if pressed(Key::Num0) {
            self.tab.stage.fit();
        }
        for (key, by) in [(Key::Plus, 1.25), (Key::Equals, 1.25), (Key::Minus, 0.8)] {
            if pressed(key) {
                self.tab.stage.zoom(sky, by, sky.center());
            }
        }
        if self.tab.mode == Mode::Try {
            return;
        }
        // Space and arrows belong to what has the keyboard, if something has.
        let free = ui.memory(|m| m.focused().is_none());
        if self.tab.mode == Mode::Joints {
            if let Some(document) = self.tab.document.as_mut().filter(|_| free) {
                self.tab.bench.keys(ui, self.tab.play.left, document);
            }
            return;
        }
        let Some(shown) = &self.tab.shown else { return };
        let c = &shown.finished.character;
        if self.tab.mode == Mode::Pose {
            let at = moment(&self.tab.play, &shown.finished);
            if let Some(second) = self.tab.hand.keys(ui, at) {
                self.tab.play.seek(c, second);
            }
            if let Some(document) = self
                .tab
                .document
                .as_mut()
                .filter(|_| free && !self.tab.play.playing)
            {
                let gone = pressed(Key::Delete) || pressed(Key::Backspace);
                if gone {
                    self.tab.hand.delete(at, document);
                }
                let (copy, paste) = ui.input(|i| {
                    let mut events = i.events.iter();
                    let paste = events.any(|e| matches!(e, egui::Event::Paste(_)));
                    (i.events.contains(&egui::Event::Copy), paste)
                });
                if copy && let Some(text) = self.tab.hand.copy(at, document) {
                    ui.ctx().copy_text(text);
                }
                if paste {
                    self.tab.hand.paste(at, document);
                }
            }
        }
        if free && pressed(Key::Space) {
            self.tab.play.playing = !self.tab.play.playing;
        }
        if free && pressed(Key::ArrowLeft) {
            self.tab.play.nudge(c, -1.0);
        }
        if free && pressed(Key::ArrowRight) {
            self.tab.play.nudge(c, 1.0);
        }
        let order = clips::groups(c).into_iter().flat_map(|g| g.1);
        let hidden = &self.tab.moves.hidden;
        let order = order.filter(|i| !hidden.contains(&c.clips[*i].name));
        let order: Vec<usize> = order.collect();
        let place = order
            .iter()
            .position(|i| *i == self.tab.play.clip)
            .unwrap_or(0);
        if free && pressed(Key::ArrowUp) && place > 0 {
            self.tab.play.choose(order[place - 1]);
        }
        if free && pressed(Key::ArrowDown) && place + 1 < order.len() {
            self.tab.play.choose(order[place + 1]);
        }
        if self.tab.mode == Mode::Pose {
            if pressed(Key::B) {
                self.tab.stage.bones[1] = !self.tab.stage.bones[1];
            }
            return;
        }
        for (key, what) in [
            (Key::B, &mut self.tab.stage.bones[0]),
            (Key::L, &mut self.tab.play.left),
            (Key::M, &mut self.tab.play.moving),
        ] {
            if pressed(key) && (key != Key::M || !c.is_mascot()) {
                *what = !*what;
            }
        }
        if pressed(Key::S) {
            self.tab.play.slower();
        }
    }

    /// The bar at the top: which character, the three modes, how it stands, and what happens to its file.
    fn top(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(r, 0.0, PANEL);
        look::hair_across(&p, r.x_range(), r.bottom() - 1.0, look::LINE);
        // Without the line at the bottom.
        let y = r.top() + 21.5;
        let square = |x: f32| Rect::from_min_size(pos2(x, y - 14.0), vec2(28.0, 28.0));
        let home = Rect::from_center_size(pos2(r.left() + 23.0, y), vec2(22.0, 22.0));
        let back = look::press(ui, home.expand(3.0), "Start screen", None);
        look::logo(&p, home);
        look::focus(&p, &back, home.expand(3.0), 8.0);
        let about = format!("Start screen\nbonekit {}", env!("CARGO_PKG_VERSION"));
        if back.on_hover_text(about).clicked() {
            self.go_to(0, ui.ctx());
        }
        let folder = self.tab.document.as_ref().is_some_and(Document::is_folder);
        let all = self.modes();
        let names: Vec<&str> = all.iter().map(|m| m.1).collect();
        let wide = look::choices_width(&p, &names, false);
        // In a narrow window what is said at the right needs the room more than the path at the left.
        let aside = if r.width() < NARROW { 54.0 } else { 0.0 };
        let modes = Rect::from_center_size(r.center() - vec2(aside, 0.0), vec2(wide, 28.0));
        let mut x = self.crumb(ui, &p, pos2(r.left() + 42.0, y), modes.left() - 100.0);
        if folder {
            look::hair_down(&p, x + 12.0, (y - 8.0)..=(y + 8.0), look::EDGE);
            x += 25.0;
            self.steps(ui, [square(x), square(x + 36.0)]);
            let on = all.iter().position(|m| m.0 == self.tab.mode).unwrap_or(0);
            let keys = &["1", "2", "3", "4", "5"][..all.len()];
            if self.tab.document.as_ref().is_some_and(Document::is_drawing) {
                let why = "This is just a drawing. Press \"Add a movement\", or ask your agent for more, and it gets its joints and moves";
                look::only_one(ui, modes, &names, on, why);
            } else if self.tab.is_new() {
                let why = match self.tab.chat.busy() {
                    true => "It is being made. All of these open when your agent is done",
                    false => "It is not finished. All of these open when it is",
                };
                look::only_one(ui, modes, &names, on, why);
            } else if let Some(i) = look::choices(ui, modes, &names, &[], keys, on) {
                self.turn_to(all[i].0);
            }
        }
        let mut right = r.right() - 10.0;
        if !folder && self.can_film() {
            // Of a finished file there is nothing to save or build, but it moves.
            let wide = look::button_width(&p, movie::NAME, true);
            let place = Rect::from_min_size(pos2(right - wide, y - 14.0), vec2(wide, 28.0));
            let name = movie::NAME;
            if look::button(ui, place, Some("film"), name, Weight::Ghost).clicked() {
                self.open_film(ui.input(|i| i.time));
            }
            right -= wide + 12.0;
        }
        if folder {
            let name = if self.dock {
                "Hide the right column"
            } else {
                "Show the right column"
            };
            let place = square(right - 28.0);
            if look::tool(ui, place, "panel-right", name, "", Some(self.dock)).clicked() {
                self.dock = !self.dock;
                settings::set_dock(self.dock);
            }
            look::hair_down(&p, right - 41.0, (y - 8.0)..=(y + 8.0), look::EDGE);
            right -= 53.0;
            // Half of something new is nothing to build or to film.
            let mut off = ui.new_child(UiBuilder::new().max_rect(r).id_salt("ways out"));
            if self.tab.is_new() {
                off.disable();
            }
            right = self.ways_out(&off, &p, right, y, r.width());
        }
        self.state(ui, &p, right, modes.right() + 16.0, y);
    }

    /// The name of the character and its folder, with the list of what else can be opened. Gives where it ends.
    fn crumb(&mut self, ui: &Ui, p: &egui::Painter, at: Pos2, most: f32) -> f32 {
        let Some(document) = &self.tab.document else {
            return at.x;
        };
        let path = &document.path;
        let home = path.parent().and_then(Path::file_name).unwrap_or_default();
        let file = path.file_name().unwrap_or_default();
        let place = match document.is_draft() {
            true => "in no folder yet".into(),
            false => format!("{}/{}", home.to_string_lossy(), file.to_string_lossy()),
        };
        let name = p.layout_no_wrap(document.name.clone(), look::font(MEDIUM, SIZE), BRIGHT);
        let start = at.x + 8.0 + name.size().x + 6.0;
        // Long names must not reach the three modes.
        let mut job = LayoutJob::simple_singleline(place, look::font(TEXT, SIZE), MUTED);
        job.wrap = TextWrapping::truncate_at_width((most - start - 27.0).clamp(0.0, 260.0));
        let place = p.layout_job(job);
        let end = start + place.size().x + 6.0 + 13.0 + 8.0;
        let r = Rect::from_min_max(at - vec2(0.0, 14.0), pos2(end, at.y + 14.0));
        let response = look::press(ui, r, "Open", Some(self.menu));
        if self.menu || response.hovered() {
            p.rect_filled(r, 6.0, look::HOVER);
        }
        let high = |g: &egui::Galley| at.y - g.size().y / 2.0;
        p.galley(pos2(at.x + 8.0, high(&name)), name, BRIGHT);
        p.galley(pos2(start, high(&place)), place, MUTED);
        icon(p, pos2(end - 14.5, at.y), "chevron-down", 13.0, MUTED);
        look::focus(p, &response, r, 6.0);
        if response.on_hover_text(acp::shown(path)).clicked() {
            self.menu = !self.menu;
        }
        self.crumb = r;
        end
    }

    /// The list at the name of the character.
    fn open_list(&mut self, ui: &mut Ui, whole: Rect) {
        if !self.menu {
            return;
        }
        let keys = ["Ctrl+O", "Ctrl+,"].map(look::keys);
        let rows = [
            ("Start screen", "bone", ""),
            ("Open a folder", "folder-open", &keys[0][..]),
            (movie::NAME, "film", ""),
            ("Settings", "settings", &keys[1][..]),
            (report::NAME, "flag", ""),
            (gallery::SHARE, "share", ""),
        ];
        let rows = &rows[..rows.len() - usize::from(!self.can_share())];
        let Some(pressed) = look::list(ui, whole, self.crumb, rows, 2) else {
            return;
        };
        self.menu = false;
        match pressed {
            Listed::Row(0) => self.go_to(0, ui.ctx()),
            Listed::Row(1) => self.choose_folder(ui.ctx()),
            Listed::Row(2) => self.open_film(ui.input(|i| i.time)),
            Listed::Row(3) => self.open_preferences(),
            Listed::Row(4) => self.report_problem(),
            Listed::Row(_) => self.open_share(ui.ctx()),
            Listed::Beside => {}
        }
    }

    /// What `bonekit check` says and what the last save says, between `least` and `right`.
    fn state(&mut self, ui: &Ui, p: &egui::Painter, right: f32, least: f32, y: f32) {
        let Some(document) = &self.tab.document else {
            return;
        };
        // What could be better in the figure on which something new is built is no matter of the person.
        let is_new = self.tab.is_new();
        let hints = document.hints.as_ref().filter(|_| !is_new);
        let hints = hints.map_or(0, Vec::len);
        let some = |n: usize, one: &str| match n {
            1 => format!("1 {one}"),
            n => format!("{n} {one}s"),
        };
        let notice = document.notice.as_ref().filter(|n| *n != "Saved");
        let stands = match (document.is_folder(), document.unsaved()) {
            (false, _) => "",
            (_, true) => ", not saved",
            (_, false) => ", saved",
        };
        let room = (right - least - 28.0).max(0.0);
        let alone = document.is_drawing();
        let writes = !document.problems.is_empty() && self.tab.chat.busy();
        // The same as at its tab: not yet in the folder.
        let safe = match document.unsaved() || document.is_draft() {
            true => look::BRIGHT,
            false => look::GOOD,
        };
        let (dot, name, says, color) = match (document.problems.len(), notice, hints) {
            (0, Some(notice), 0) => (MUTED, notice.clone(), notice.clone(), SOFT),
            (0, Some(notice), n) => {
                // First, because the end of a long line is cut.
                let says = format!("{}. {notice}", some(n, "hint"));
                (safe, says.clone(), says, SOFT)
            }
            (0, None, 0) if alone || is_new => {
                let says = match (document.unsaved(), document.is_draft()) {
                    (false, false) => "Saved",
                    _ => "Not saved",
                };
                (safe, says.into(), says.into(), MUTED)
            }
            (0, None, 0) => {
                // Beside the button to save there is no room for more than what counts then.
                let says = match document.unsaved() {
                    true => "Not saved".to_string(),
                    false => format!("No problems{stands}"),
                };
                (safe, says.clone(), says, MUTED)
            }
            (0, None, n) => {
                let name = some(n, "hint");
                (safe, name.clone(), format!("{name}{stands}"), MUTED)
            }
            // Between its two files nothing fits together yet, and that is no mistake of anybody.
            (_, _, _) if writes => {
                let name = "The agent is still writing. The last good result is shown".to_string();
                let whole = "Still writing, last result shown";
                let galley = p.layout_no_wrap(whole.into(), look::font(TEXT, SIZE), SOFT);
                let says = match galley.size().x <= room {
                    true => whole,
                    false => "Still writing",
                };
                (MUTED, name, says.into(), SOFT)
            }
            (n, _, _) => {
                let name = some(n, "mistake");
                (HIT, name.clone(), name, BRIGHT)
            }
        };
        let mut job = LayoutJob::simple_singleline(says, look::font(TEXT, SIZE), color);
        job.wrap = TextWrapping::truncate_at_width(room);
        let text = p.layout_job(job);
        if text.size().x < 24.0 {
            return;
        }
        let size = vec2(text.size().x + 28.0, 28.0);
        let r = Rect::from_min_size(pos2(right - size.x, y - 14.0), size);
        // Over something that is not finished the list stays shut until it is asked for.
        let opens = match document.problems.is_empty() {
            true => hints > 0,
            false => is_new && !writes,
        };
        let response = if opens {
            let response = look::press(ui, r, &name, Some(self.tab.hints));
            if response.hovered() {
                p.rect_filled(r, 6.0, look::HOVER);
            }
            look::focus(p, &response, r, 6.0);
            response
        } else {
            let response = ui.interact(r, ui.scope_id().with("state"), Sense::hover());
            let kind = egui::Role::Label;
            response.widget_info(|| egui::WidgetInfo::labeled(kind, true, &name));
            response
        };
        p.circle_filled(pos2(r.left() + 11.0, y), 3.0, dot);
        let at = pos2(r.left() + 20.0, y - text.size().y / 2.0);
        // The short line of an agent at work says the rest here.
        let cut = text.elided || writes;
        p.galley(at, text, color);
        if opens && response.clicked() {
            self.tab.hints = !self.tab.hints;
        }
        if cut {
            response.on_hover_text(name);
        }
    }

    /// Back and on again.
    fn steps(&mut self, ui: &Ui, places: [Rect; 2]) {
        let Some(document) = &mut self.tab.document else {
            return;
        };
        let [undo, redo] = [look::keys("Ctrl+Z"), look::keys("Ctrl+Shift+Z")];
        if !document.can_undo() {
            look::idle_tool(ui, places[0], "undo-2", "Undo", "Nothing was changed yet");
        } else if look::tool(ui, places[0], "undo-2", "Undo", &undo, None).clicked()
            && !self.tab.draw.take_back()
        {
            document.undo();
        }
        if !document.can_redo() {
            look::idle_tool(ui, places[1], "redo-2", "Redo", "Nothing was taken back");
        } else if look::tool(ui, places[1], "redo-2", "Redo", &redo, None).clicked() {
            document.redo();
        }
    }

    /// Save, the line for an agent, and the folder of the game. Gives where they begin.
    fn ways_out(&mut self, ui: &Ui, p: &egui::Painter, mut right: f32, y: f32, across: f32) -> f32 {
        let narrow = across < NARROW;
        let mut place = |wide: f32| {
            right -= wide;
            let r = Rect::from_min_size(pos2(right, y - 14.0), vec2(wide, 28.0));
            right -= 8.0;
            r
        };
        let game = self.tab.document.as_ref().and_then(|d| d.game.clone());
        let mascot = self.tab.shown.as_ref();
        let mascot = mascot.is_some_and(|s| s.finished.character.is_mascot());
        // Nothing can be built from just a drawing, so there the button that stands out saves it.
        let alone = self.tab.document.as_ref().is_some_and(Document::is_drawing);
        let web = mascot.then(|| {
            let name = "Put it in a web page";
            let r = place(look::button_width(p, name, false));
            let response = look::button(ui, r, None, name, Weight::Solid);
            response.on_hover_text(
                "Writes a folder with a page that works, and opens it in your browser",
            )
        });
        let name = match mascot {
            true => "Build for the page",
            false => "Build for the game",
        };
        // With a folder it builds at every save, which a sign says.
        let picture = game.is_some().then_some("check");
        // The other button of a drawing for a page needs the room and the accent.
        let into = if alone {
            None
        } else if mascot {
            let picture = picture.unwrap_or("folder");
            Some(look::tool(ui, place(28.0), picture, name, "", None))
        } else {
            let r = place(look::button_width(p, name, picture.is_some()));
            Some(look::button(ui, r, picture, name, Weight::Solid))
        };
        let about = match &game {
            Some(g) => format!(
                "Builds into {} now. Every save does it too, until you stop it in Settings, Files.",
                acp::shown(g)
            ),
            None if mascot => {
                "Choose a folder of your page or game. Every save builds into it.".into()
            }
            None => "Choose a folder of your game. Every save builds into it.".into(),
        };
        let into = into.is_some_and(|i| i.on_hover_text(about).clicked());
        let mut saves = false;
        if alone {
            let r = place(look::button_width(p, "Save", false));
            let save = look::button(ui, r, None, "Save", Weight::Solid);
            saves = save.on_hover_text(look::keys("Ctrl+S")).clicked();
        }
        let film = self.can_film().then(|| {
            let about = "Writes an MP4 film that can be posted";
            if narrow {
                look::tool(ui, place(28.0), "film", movie::NAME, "", None)
            } else {
                let r = place(look::button_width(p, "Film", true));
                look::button(ui, r, Some("film"), "Film", Weight::Quiet)
                    .on_hover_text(format!("{}\n{about}", movie::NAME))
            }
        });
        let share = self.can_share().then(|| {
            let sign = self.tab.document.as_ref();
            let sign = sign.and_then(|d| self.gallery.sign(&d.path));
            let (response, at) = if narrow {
                let r = place(28.0);
                let share = look::tool(ui, r, "share", gallery::SHARE, "", None);
                (share, r.right_top() + vec2(-5.0, 6.0))
            } else {
                let r = place(look::button_width(p, "Share", true));
                let share = look::button(ui, r, Some("share"), "Share", Weight::Quiet);
                (
                    share.on_hover_text(gallery::SHARE),
                    r.left_top() + vec2(27.0, 7.0),
                )
            };
            match sign {
                Some((says, color)) => {
                    look::ring(p, at, 3.0, color, PANEL);
                    response.on_hover_text(says)
                }
                None => response,
            }
        });
        let name = "Copy for agent";
        let keys = look::keys("Ctrl+Shift+C");
        let copy = if across < WIDE {
            look::tool(ui, place(28.0), "copy", name, &keys, None)
        } else {
            let r = place(look::button_width(p, name, true));
            let response = look::button(ui, r, Some("copy"), name, Weight::Quiet);
            response.on_hover_text(keys)
        };
        if !alone && self.tab.document.as_ref().is_some_and(Document::unsaved) {
            let r = place(look::button_width(p, "Save", false));
            let save = look::button(ui, r, None, "Save", Weight::Ghost);
            saves = save.on_hover_text(look::keys("Ctrl+S")).clicked();
        }
        if saves {
            self.save();
        }
        let at = place(9.0).center().x;
        look::hair_down(p, at - 0.5, (y - 8.0)..=(y + 8.0), look::EDGE);
        if copy.clicked() {
            self.copy_for_agent(ui.ctx());
        }
        if film.is_some_and(|f| f.clicked()) {
            self.open_film(ui.input(|i| i.time));
        }
        if share.is_some_and(|s| s.clicked()) {
            self.open_share(ui.ctx());
        }
        if web.is_some_and(|w| w.clicked()) {
            self.put_in_a_page();
        }
        if into {
            match game {
                Some(_) => {
                    if let Some(document) = &mut self.tab.document {
                        document.save();
                    }
                }
                None => {
                    if let Some(folder) = (self.dialog)() {
                        self.set_game(Some(folder));
                    }
                }
            }
        }
        right
    }

    /// Whether there is something to film: what moves, or a drawing that does not yet.
    fn can_film(&self) -> bool {
        let drawing = self.tab.document.as_ref().is_some_and(Document::is_drawing);
        (self.tab.shown.is_some() || drawing) && !self.tab.is_new()
    }

    /// Who has made the piece that this is a copy of, until somebody closes it. The drawing goes on saying it.
    fn credit(&mut self, ui: &Ui, sky: Rect, [left, right]: [f32; 2]) {
        let Some(credit) = &self.tab.credit else {
            return;
        };
        let part = |weight, color| TextFormat::simple(look::font(weight, SIZE), color);
        let [licence, _] = gallery::licence(&credit.licence);
        let mut job = LayoutJob::default();
        job.append("From the gallery: ", 0.0, part(TEXT, SOFT));
        job.append(&credit.name, 0.0, part(MEDIUM, BRIGHT));
        let by = format!(" by {} · {licence}", credit.by);
        job.append(&by, 0.0, part(TEXT, SOFT));
        job.wrap = TextWrapping::truncate_at_width((sky.width() - 120.0).max(60.0));
        let whole = job.text.clone();
        let words = ui.painter().layout_job(job);
        let size = vec2(words.size().x + 14.0 + 38.0, 34.0);
        // Behind the name, or below it beside the tools.
        let at = match left + size.x <= right {
            true => pos2(left, sky.top() + look::RIM),
            false => sky.min + vec2(look::RIM + 46.0, look::RIM + 42.0),
        };
        let r = Rect::from_min_size(at, size);
        // What lies under it is not taken through it.
        let read = ui.interact(r, ui.scope_id().with("credit"), Sense::click());
        let role = egui::Role::Label;
        read.widget_info(|| egui::WidgetInfo::labeled(role, true, &whole));
        look::float(ui.painter(), r);
        let at = pos2(r.left() + 14.0, r.center().y - words.size().y / 2.0);
        ui.painter().galley(at, words, SOFT);
        let close = Rect::from_center_size(pos2(r.right() - 18.0, r.center().y), vec2(26.0, 26.0));
        if look::tool(ui, close, "x", "Close this note", "", None).clicked() {
            self.tab.credit = None;
        }
    }

    /// Whether there is something that can be shared: what lies here as a drawing, and is finished.
    fn can_share(&self) -> bool {
        let folder = self.tab.document.as_ref().is_some_and(Document::is_folder);
        self.gallery.is_open() && folder && !self.tab.is_new()
    }

    /// Opens the card for sharing what is in view. Nothing goes anywhere by this.
    fn open_share(&mut self, ctx: &egui::Context) {
        if let Some(document) = self.tab.document.as_ref().filter(|_| self.can_share()) {
            self.gallery.open(document, ctx);
        }
    }

    /// As the editor begins where this `bonekit-ai` lies beside it, or none, for tests.
    pub fn begin_beside(&mut self, helper: Option<PathBuf>, ctx: &egui::Context) {
        self.gallery = Gallery::beside(helper, ctx);
    }

    /// Shows the gallery and asks this program for it, for tests.
    /// `editor` is what builds the pieces of strangers.
    pub fn show_gallery(&mut self, program: PathBuf, editor: PathBuf, ctx: &egui::Context) {
        self.gallery = Gallery::of(Some(program), ctx);
        self.gallery.wall.editor = editor;
    }

    /// Opens the card for a film of what is in view, with what is chosen on the stage.
    fn open_film(&mut self, now: f64) {
        if self.tab.is_new() {
            return;
        }
        let Some(document) = &self.tab.document else {
            return;
        };
        let (what, clip) = match &self.tab.shown {
            Some(shown) if !document.is_drawing() => {
                let c = Character::read(&shown.finished.bytes).expect("it was read before");
                let words =
                    thing::peeks(&c).then(|| web::words(&document.path, &document.name, &c));
                let clip = (self.tab.mode != Mode::Try).then_some(self.tab.play.clip);
                let atlas = shown.atlas.clone();
                let (c, words) = (Arc::new(c), words.flatten());
                (What::Moves { c, atlas, words }, clip)
            }
            _ => {
                let Some((frame, atlas)) = self.tab.draw.still() else {
                    self.tab.draw.say("there is nothing to film yet", now);
                    return;
                };
                let frame = Arc::new(frame);
                (What::Still { frame, atlas }, None)
            }
        };
        let tries = self.tab.mode == Mode::Try;
        let ground = match (tries, self.tab.stage.dark) {
            (true, true) => look::PAGE,
            (true, false) => Color32::WHITE,
            _ => look::SHEET,
        };
        self.films.open(movie::Wish {
            name: document.name.clone(),
            what,
            clip,
            left: self.tab.play.left,
            moving: self.tab.play.moving,
            ground,
        });
    }

    /// Writes the folder for a page, opens it in the browser and shows the lines for a page of the person's own.
    fn put_in_a_page(&mut self) {
        let (Some(document), Some(shown)) = (&mut self.tab.document, &self.tab.shown) else {
            return;
        };
        let finished = &shown.finished;
        let (path, name) = (&document.path, &document.name);
        let made = web::write(path, name, &finished.character, &finished.bytes);
        let made = made.and_then(|mut page| {
            (self.browse)(page.serve(&mut self.servers)?);
            Ok(page)
        });
        match made {
            Ok(page) => self.page = Some(page),
            Err(trouble) => document.notice = Some(trouble),
        }
    }

    fn show_page(&mut self, ui: &mut Ui, window: Rect) {
        let Some(page) = &mut self.page else { return };
        match page.card(ui, window) {
            Some(web::Asked::Open(place)) => (self.browse)(&place),
            Some(web::Asked::Close) => self.page = None,
            None => {}
        }
    }

    /// The drawing as a page shows it: it answers the mouse, and a bar names what it has.
    fn try_it(&mut self, ui: &mut Ui, sky: Rect) {
        let Some(shown) = &self.tab.shown else { return };
        if self.tab.thing.as_ref().is_none_or(|t| t.0 != shown.version) {
            let c = Character::read(&shown.finished.bytes).expect("it was read before");
            let mut thing = Thing::new(&self.painter, c);
            if let Some((_, before)) = &self.tab.thing {
                thing.follow(before);
            }
            if let Some(document) = self
                .tab
                .document
                .as_ref()
                .filter(|_| thing::peeks(&thing.c))
            {
                thing.words = web::words(&document.path, &document.name, &thing.c);
            }
            self.tab.thing = Some((shown.version, thing));
        }
        let Some((_, thing)) = &mut self.tab.thing else {
            return;
        };
        let stage = &mut self.tab.stage;
        stage.covered = self.tab.palette.covers();
        // A page has no sky.
        let backdrop = std::mem::replace(&mut stage.backdrop, Backdrop::Plain);
        stage.interact(ui, sky, false);
        let ground = if stage.dark {
            look::PAGE
        } else {
            Color32::WHITE
        };
        let name = self.tab.document.as_ref().map_or("", |d| &d.name);
        stage.back(ui, sky, name, "try it with the mouse", ground);
        let fit = |stage: &Stage, thing: &Thing| {
            let sheet = stage.sheet(sky);
            thing.fit(Rect::from_center_size(
                sheet.center(),
                sheet.size() * vec2(0.62, 0.46),
            ))
        };
        let place = fit(stage, thing);
        thing.stand(ui, &self.painter, sky, place, self.tab.show.calm);
        let bar = thing.bar(ui, sky, &mut stage.dark);
        if let Some(document) = &mut self.tab.document {
            let palette = &mut self.tab.palette;
            let drawing = place.frame(thing.room());
            palette.ui(ui, sky, bar.bottom() + 10.0, drawing, document);
            if stage.covered == 0.0 && palette.covers() > 0.0 {
                // Whoever chooses a colour sees all that gets it, however near the view was.
                stage.covered = palette.covers();
                let drawing = fit(stage, thing).frame(thing.room());
                if !stage.free(sky).contains_rect(drawing) {
                    stage.fit();
                }
                ui.ctx().request_repaint();
            }
        }
        if let Some(document) = self.tab.document.as_ref().filter(|d| d.is_folder())
            && let Some(words) = thing.field(ui, sky)
            && let Err(e) = web::say(&document.path, &document.name, &thing.c, &words)
        {
            self.tab.chat.trouble = Some(format!("The words cannot be saved: {e}"));
        }
        stage.zooms(ui, sky, place);
        stage.covered = 0.0;
        stage.backdrop = backdrop;
        self.tab.ready = if stage.shows.moves {
            let zoom = ui.pixels_per_point();
            self.tab.moves.paint(&self.painter, shown, zoom)
        } else {
            self.tab.moves.hide();
            true
        };
        if !self.tab.ready || thing.awake() {
            ui.ctx().request_repaint();
        }
        self.tab.tried_from = bar.left();
    }

    /// The drawing under the hand.
    fn draw_it(&mut self, ui: &mut Ui, sky: Rect) {
        let (view, may) = (self.for_agent(), !self.asks());
        let Some(document) = &mut self.tab.document else {
            return;
        };
        let draw = &mut self.tab.draw;
        draw.refresh(document, &self.painter);
        draw.interact(ui, sky, document, &self.painter);
        // What the hand has just changed is seen in this frame already.
        draw.refresh(document, &self.painter);
        draw.follow_answer(document, &self.tab.chat);
        let show = &mut self.tab.show;
        let shows = self.tab.stage.shows.agent;
        draw.follow_agent(document, &self.tab.chat, show, &self.painter, shows);
        draw.points_at(show.points());
        draw.paint(ui, sky, document, &self.painter, show);
        draw.over(ui, sky, document);
        draw.words_question(ui, sky, document, &self.painter);
        let chat = &mut self.tab.chat;
        if draw.asking(ui, sky, document, &self.painter, chat, view, may) {
            self.tab.design = false;
        }
        self.tab.ready = true;
    }

    /// The clips.
    fn side(&mut self, ui: &mut Ui, r: Rect) {
        ui.painter().rect_filled(r, 0.0, PANEL);
        look::hair_down(ui.painter(), r.right() - 1.0, r.y_range(), look::LINE);
        if let (Mode::Draw, Some(document)) = (self.tab.mode, &mut self.tab.document) {
            let mut r = r;
            if document.is_drawing() && !document.looks_back() {
                let place =
                    Rect::from_min_size(r.min + vec2(12.0, 10.0), vec2(r.width() - 25.0, ADD));
                if ready::button(ui, place, self.tab.add.open).clicked() {
                    self.tab.add.open = !self.tab.add.open;
                }
                r.min.y = place.bottom() + 4.0;
            }
            return self
                .tab
                .draw
                .side(ui, r, document, &self.painter, &self.tab.show);
        }
        let (Some(shown), Some(document)) = (&self.tab.shown, &self.tab.document) else {
            return;
        };
        let c = &shown.finished.character;
        let title = r.with_max_y(r.top() + TITLE);
        let is_new = self.tab.is_new();
        let count = c.clips.len() - self.tab.moves.hidden.len();
        look::title(ui.painter(), title, None, "Moves", &count.to_string());
        if document.is_folder() {
            let place = Rect::from_center_size(
                pos2(title.right() - 23.0, title.center().y),
                vec2(28.0, 28.0),
            );
            if look::tool(ui, place, "plus", "New clip", "", None).clicked() && !is_new {
                self.tab.naming = Some(String::new());
            }
        }
        let mut top = title.bottom();
        if document.is_folder() && !is_new {
            let place =
                Rect::from_min_size(pos2(r.left() + 12.0, top), vec2(r.width() - 25.0, ADD));
            if ready::button(ui, place, self.tab.add.open).clicked() {
                self.tab.add.open = !self.tab.add.open;
            }
            top = place.bottom() + 6.0;
        }
        let chosen = !matches!(self.tab.mode, Mode::Joints | Mode::Try);
        let chosen = chosen.then_some(self.tab.play.clip);
        // The clips above, as many as there is room for, and the bones below them in what is left.
        let most = (r.height() * 0.6).round();
        let high = match is_new {
            // The lists keep their places while they fill.
            true => 0.4 * r.height() - TITLE,
            false => self.tab.moves.high(c) + 2.0,
        };
        let y = r.top() + (top - r.top() + high).min(most).round();
        if count == 0 {
            let mut y = top;
            look::note(
                ui.painter(),
                r,
                &mut y,
                "They come here when they are written.",
            );
        }
        let list = r
            .with_min_y(top)
            .with_max_y(y - 1.0)
            .with_max_x(r.right() - 1.0);
        let here = document.version == shown.version && document.current();
        let here = here || !document.problems.is_empty();
        let marks = self
            .tab
            .show
            .awake()
            .then(|| self.tab.show.marks(&document.news, here));
        let news = marks.as_ref().unwrap_or(&document.news);
        if let Some(clip) = self.tab.moves.show(ui, list, c, chosen, news) {
            self.tab.add.close();
            self.tab.play.choose(clip);
            if self.tab.mode == Mode::Pose {
                // Stands where the clip is easiest to see.
                let second = clips::telling(c, &c.clips[clip]);
                self.tab.play.seek(c, (second * 100.0).round() / 100.0);
            } else {
                self.tab.play.playing = true;
                self.tab.mode = Mode::Watch;
            }
        }
        self.bones(ui, r.with_min_y(y));
    }

    /// The tree of bones. Pressing one takes it in hand: in Joints its joint, otherwise the bone itself in Pose.
    fn bones(&mut self, ui: &mut Ui, r: Rect) {
        let (Some(shown), Some(document)) = (&self.tab.shown, &self.tab.document) else {
            return;
        };
        let c = &shown.finished.character;
        let title = r.with_max_y(r.top() + TITLE);
        look::hair_across(ui.painter(), r.x_range(), r.top() - 1.0, look::LINE);
        let count = c.parents.len() - self.tab.tree.hidden.len();
        look::title(ui.painter(), title, None, "Bones", &count.to_string());
        if count == 0 {
            let mut y = title.bottom() + 4.0;
            let says = match self.tab.first.as_ref().is_some_and(First::has_parts) {
                true => "The bones come next.",
                false => "No parts yet.",
            };
            look::note(ui.painter(), r, &mut y, says);
        }
        let chosen = match (self.tab.mode, &self.tab.hand.chosen) {
            (Mode::Joints, _) => self.tab.bench.chosen().map(|j| j.bone.clone()),
            (Mode::Pose, Some(Pick::Bone(name))) => Some(name.clone()),
            (Mode::Pose, Some(Pick::Foot(leg))) => {
                let leg = c.legs.iter().find(|l| l.name == *leg);
                leg.map(|l| c.file.head.bones[l.bones[2]].name.clone())
            }
            _ => None,
        };
        let here = document.version == shown.version && document.current();
        let here = here || !document.problems.is_empty();
        let marks = self
            .tab
            .show
            .awake()
            .then(|| self.tab.show.marks(&document.news, here));
        let wishes = Wishes {
            chosen: chosen.as_deref(),
            news: marks.as_ref().unwrap_or(&document.news),
            clip: &c.clips[self.tab.play.clip].name,
            takes: document.is_folder(),
        };
        let list = r.with_min_y(title.bottom()).with_max_x(r.right() - 1.0);
        let Some(bone) = self.tab.tree.ui(ui, list, c, &wishes) else {
            return;
        };
        self.tab.add.close();
        if self.tab.mode == Mode::Joints {
            return self.tab.bench.choose(bone, ui.input(|i| i.time));
        }
        let i = c.bone(&bone);
        let leg = c
            .legs
            .iter()
            .find(|l| l.bones.iter().any(|b| Some(*b) == i));
        self.tab.hand.chosen = Some(match leg {
            Some(leg) => Pick::Foot(leg.name.clone()),
            None => Pick::Bone(bone),
        });
        self.start_posing();
    }

    /// The column at the right: what is in hand, or the chat. The field for the agent stands below both.
    fn right(&mut self, ui: &mut Ui, r: Rect) {
        if r.width() < 1.0 {
            return;
        }
        ui.painter().rect_filled(r, 0.0, look::DOCK);
        look::hair_down(ui.painter(), r.left(), r.y_range(), look::LINE);
        let r = r.with_min_x(r.left() + 1.0);
        let head = r.with_max_y(r.top() + PAGE);
        let size = vec2(look::choices_width(ui.painter(), &PAGES, false), 28.0);
        let place = Rect::from_min_size(pos2(r.left() + look::RIM, r.top() + 7.5), size);
        let on = usize::from(!self.tab.design);
        if let Some(i) = look::choices(ui, place, &PAGES, &[], &[], on) {
            self.tab.design = i == 0;
        }
        if self.tab.design && self.tab.chat.at_canvas().is_some() {
            let at = place.right_center() - vec2(8.0, 0.0);
            ui.painter().circle_filled(at, 2.5, look::NEWS);
        }
        look::hair_across(
            ui.painter(),
            head.x_range(),
            head.bottom() - 1.0,
            look::LINE,
        );
        let r = r.with_min_y(head.bottom());
        let line = self.for_agent();
        let copied = line.is_some() && self.tab.copied == line;
        let signs = self.signs();
        let is_new = self.tab.is_new();
        let (now_is, may_become) = (self.being(), !self.tab.chat.busy());
        let alive = self.paint_alive(ui);
        let Some(document) = &mut self.tab.document else {
            return;
        };
        let still = matches!(self.tab.mode, Mode::Joints | Mode::Try | Mode::Draw);
        let still = still || is_new;
        let now = self.tab.shown.as_ref().filter(|_| !still);
        let now = now.map(|s| {
            let c = &s.finished.character;
            (&c.clips[self.tab.play.clip].name[..], self.tab.play.at(c))
        });
        let view = View {
            signs,
            line,
            asks: (self.tab.mode == Mode::Draw).then(|| self.tab.draw.asks()),
            now,
            copied,
            alive,
            now_is,
            may_become,
        };
        if !self.tab.design {
            if let Some(go) = self.tab.chat.ui(ui, r, &view, document) {
                self.go(go);
            }
            return;
        }
        let said = self.tab.chat.items.len();
        let (low, wanted) = self.tab.chat.foot(ui, r, &view, document);
        if wanted {
            self.tab.design = false;
        }
        // What comes back stands in the chat, and what is about a part stands at that part.
        let at_part = |c: &Chat| c.asking().is_some_and(|a| !a.0.parts.is_empty());
        if self.tab.chat.items.len() > said && !at_part(&self.tab.chat) {
            self.tab.design = false;
        }
        self.in_hand(ui, r.with_max_y(low - 8.0));
    }

    /// Says on the stage that something new is being made, or why it is not.
    fn make_first(&mut self, ui: &Ui, sky: Rect) {
        let Some(first) = self.tab.first.as_mut().filter(|f| f.hides()) else {
            return;
        };
        let (Some(document), true) = (&mut self.tab.document, self.tab.shown.is_some()) else {
            return;
        };
        let stage = &self.tab.stage;
        let sheets = [stage.middle(sky), stage.sheet(sky)];
        let (chat, calm) = (&self.tab.chat, self.tab.show.calm);
        match first.ui(ui, sheets, chat, &document.name, calm) {
            Some(first::Pressed::Again) => {
                let (message, lost) = first.message(ui.ctx());
                if lost {
                    let says = "Some of the pictures that went along the first time cannot be read any more, so they are not sent again. Add them in the next message.";
                    self.tab.chat.note(says);
                }
                self.tab.chat.send(message, document, ui.ctx());
            }
            Some(first::Pressed::Keep) => {
                first.keep(document);
                if !first.hides() {
                    self.tab.first = None;
                }
            }
            None => {}
        }
    }

    /// What the thing on the stage is. None for just a drawing.
    fn being(&self) -> Option<Being> {
        let document = self.tab.document.as_ref().filter(|d| d.is_folder())?;
        if let Some(first) = self.tab.first.as_ref().filter(|f| f.hides()) {
            return Some(first.kind);
        }
        let shown = self.tab.shown.as_ref().filter(|_| !document.is_drawing())?;
        Some(Being::of(&shown.finished.character))
    }

    /// The name and what it is, at the top left of the stage. Pressed, it shows what else it can be.
    /// Gives the end of it and how far there is room behind it.
    fn name_it(&mut self, ui: &Ui, sky: Rect) -> [f32; 2] {
        let (Some(being), Some(document)) = (self.being(), &self.tab.document) else {
            self.tab.kinds = None;
            return [sky.left() + look::RIM, sky.left()];
        };
        let p = ui.painter().with_clip_rect(sky);
        let name = p.layout_no_wrap(document.name.clone(), look::font(MEDIUM, SIZE), BRIGHT);
        let kind = being.name();
        let what = p.layout_no_wrap(kind.into(), look::font(TEXT, SIZE), look::SOFT);
        let wide = 14.0 + name.size().x + 23.0 + 21.0 + what.size().x + 26.0;
        let r = Rect::from_min_size(sky.min + vec2(look::RIM, look::RIM), vec2(wide, 34.0));
        // What is at the right and in the middle needs its place first.
        let room = match self.tab.mode {
            Mode::Try => self.tab.tried_from - 8.0,
            _ => sky.right() - 170.0,
        };
        if r.right() > room {
            self.tab.kinds = None;
            return [r.left(), room];
        }
        look::float(&p, r);
        let says = format!("{}, {kind}", document.name);
        let open = self.tab.kinds.is_some();
        let response = look::press(ui, r, &says, Some(open));
        if open || response.hovered() {
            p.rect_filled(r.shrink(3.0), 6.0, look::HOVER);
        }
        let y = r.center().y;
        let mut x = r.left() + 14.0;
        let end = x + name.size().x;
        p.galley(pos2(x, y - name.size().y / 2.0), name, BRIGHT);
        look::hair_down(&p, end + 11.0, (y - 8.0)..=(y + 8.0), look::EDGE);
        x = end + 23.0;
        icon(&p, pos2(x + 6.0, y), "bone", 14.0, MUTED);
        x += 21.0;
        p.galley(pos2(x, y - what.size().y / 2.0), what, look::SOFT);
        icon(&p, pos2(r.right() - 14.5, y), "chevron-down", 13.0, MUTED);
        look::focus(&p, &response, r, 8.0);
        if response
            .on_hover_text("Make something else of it")
            .clicked()
            && !self.tab.is_new()
        {
            self.tab.kinds = (!open).then_some(r);
        }
        [r.right() + 8.0, room]
    }

    /// What it can be. Choosing another one asks the agent for it, because its joints and moves are others too.
    fn choose_kind(&mut self, ui: &mut Ui, whole: Rect) {
        let (Some(from), Some(now)) = (self.tab.kinds, self.being()) else {
            return;
        };
        let rows = Being::ALL.map(|b| (b.name(), "", if b == now { look::ON } else { "" }));
        match look::list(ui, whole, from, &rows, 0) {
            Some(look::Pressed::Row(i)) => {
                self.tab.kinds = None;
                if Being::ALL[i] != now
                    && let Some(document) = &mut self.tab.document
                {
                    self.tab.design = false;
                    self.dock = true;
                    match self.tab.chat.busy() {
                        true => document.notice = Some("The agent is still at work".into()),
                        false => self
                            .tab
                            .chat
                            .become_another(Being::ALL[i], document, ui.ctx()),
                    }
                }
            }
            Some(look::Pressed::Beside) => self.tab.kinds = None,
            None => {}
        }
    }

    /// The small pictures for the card of a drawing that has begun to move, as long as that is open and in view.
    fn paint_alive(&mut self, ui: &Ui) -> Option<chat_panel::Pictures> {
        let open = self
            .tab
            .chat
            .made_last()
            .filter(|(_, c, _)| c.state == State::Open);
        let (Some((item, card, made)), false) = (open, self.tab.design) else {
            self.tab.alive = None;
            return None;
        };
        if let Some(shown) = &self.tab.shown {
            // Twice as large as they are seen, because edges are made for larger sizes.
            let size = chat_panel::ALIVE - vec2(0.0, 20.0);
            let size = (size * ui.pixels_per_point() * 2.0).round();
            let before = card.asked.as_ref().and_then(|a| a.scenes.as_ref());
            let before = before.map(|s| s[0].clone())?;
            let dt = f64::from(ui.input(|i| i.stable_dt).min(0.1));
            let left = self.tab.play.left;
            self.tab.alive = Some(Alive::paint(
                self.tab.alive.take(),
                &self.painter,
                item,
                [size.x as u32, size.y as u32],
                &before,
                shown,
                &made.clip,
                left,
                dt,
            ));
            ui.ctx().request_repaint();
        }
        let alive = self.tab.alive.as_ref()?;
        let differs = self.tab.chat.made_last().and_then(|m| m.2.differs);
        Some(chat_panel::Pictures {
            both: [alive.before.as_ref().map(|c| c.id), Some(alive.now.id)],
            pale: self.tab.draw.pale || alive.ground.light,
            mark: differs.and_then(|d| alive.mark(d)),
        })
    }

    /// The numbers and colours of what is in hand.
    fn in_hand(&mut self, ui: &mut Ui, r: Rect) {
        let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt("design"));
        inside.shrink_clip_rect(r);
        let ui = &mut inside;
        let Some(document) = &mut self.tab.document else {
            return;
        };
        if self.tab.mode == Mode::Draw {
            return self.tab.draw.panel(ui, r, document, &self.painter);
        }
        let Some(shown) = &self.tab.shown else { return };
        let c = &shown.finished.character;
        let (picture, name, about, says) = match self.tab.mode {
            Mode::Joints => return self.tab.bench.panel(ui, r, document),
            // While it plays there is nothing that a hand could hold.
            Mode::Pose if !self.tab.play.playing => {
                let at = moment(&self.tab.play, &shown.finished);
                let second = self.tab.hand.panel(ui, r, at, document, &self.tab.bench);
                if let Some(second) = second {
                    self.tab.play.seek(c, second);
                }
                return;
            }
            Mode::Try => (
                "pointer",
                document.name.clone(),
                "as in a page".to_string(),
                "Its colours are at the left of the stage. Its shapes are changed in Draw.",
            ),
            _ => {
                let clip = &c.clips[self.tab.play.clip];
                let says = match self.tab.mode {
                    Mode::Pose => "It plays. Press Space to stop it, and take a limb.",
                    _ => "Watch only plays it. A pose is changed in Pose, a shape in Draw.",
                };
                let long = format!("{:.2} s", clip.length);
                ("clip", clip.name.clone(), long, says)
            }
        };
        let head = r.with_max_y(r.top() + 44.0);
        look::head(ui.painter(), head, picture, &name, &about);
        let mut y = head.bottom() + 6.0;
        let folder = document.is_folder() && self.tab.mode == Mode::Watch;
        if folder && self.tab.add.choices(ui, r, &mut y, document, shown, &name) {
            return;
        }
        look::note(ui.painter(), r, &mut y, says);
    }

    /// What is in view and in hand, as small signs.
    fn signs(&self) -> Vec<(&'static str, String)> {
        let mut out = vec![];
        if self.tab.mode == Mode::Draw {
            let names = self.tab.draw.chosen_names();
            let more = names.len().saturating_sub(2);
            out.extend(self.tab.draw.chosen_signs().zip(names).take(2));
            if more > 0 {
                out.push(("pen-tool", format!("{more} more")));
            }
            if out.is_empty() {
                out.push(("pen-tool", "the drawing".into()));
            }
        } else if self.tab.mode == Mode::Joints {
            let joint = self.tab.bench.chosen().map(|j| j.name.clone());
            out.push(("bone", joint.unwrap_or("as drawn".into())));
        } else if self.tab.mode == Mode::Try {
            out.push(("pointer", "tried".into()));
        } else if self.tab.is_new() {
            out.push(("bone", self.tab.name().to_string()));
        } else if let Some((clip, second)) = self.playing() {
            out.push(("clip", clip.to_string()));
            match self
                .tab
                .hand
                .chosen
                .as_ref()
                .filter(|_| self.tab.mode == Mode::Pose)
            {
                Some(Pick::Bone(name)) => out.push(("bone", name.clone())),
                Some(Pick::Foot(leg)) => out.push(("footprints", format!("foot {leg}"))),
                Some(Pick::Face) => out.push(("smile", "face".into())),
                Some(Pick::Part(name)) => out.push(("eye", name.clone())),
                None => {}
            }
            out.push(("clock", format!("{second:.2} s")));
        }
        out
    }

    /// To a clip that stands in the chat, and to a second of it.
    fn go(&mut self, (clip, second): Go) {
        let Some(shown) = &self.tab.shown else { return };
        let c = &shown.finished.character;
        let Some(clip) = c.clip(&clip) else { return };
        if matches!(self.tab.mode, Mode::Joints | Mode::Try | Mode::Draw) {
            self.tab.mode = Mode::Watch;
        }
        self.tab.play.choose(clip);
        match second {
            Some(second) => self.tab.play.seek(c, second),
            None => self.tab.play.playing = self.tab.mode == Mode::Watch,
        }
    }

    /// What is wrong with the files, over the last good picture, or the hints when they are asked for.
    fn problems(&mut self, ui: &mut Ui, sky: Rect) {
        let Some(document) = &self.tab.document else {
            return;
        };
        let hints = document
            .hints
            .as_ref()
            .filter(|h| self.tab.hints && !h.is_empty());
        let is_new = self.tab.is_new();
        let (list, title, about, color) = match (document.problems.len(), hints) {
            (0, None) => return,
            // What does not fit together while the agent writes one file after the other is shown when it has finished.
            (1.., _) if self.tab.chat.busy() => return,
            // The stage says that it is not finished, and what can be done.
            (1.., _) if is_new && !self.tab.hints => return,
            (0, Some(hints)) => {
                let about = "none of them stops a build";
                (hints, "Hints".to_string(), about, SOFT)
            }
            (n, _) => {
                let title = if n == 1 {
                    "One mistake".into()
                } else {
                    format!("{n} mistakes")
                };
                let about = match self.tab.shown {
                    Some(_) if !is_new => "the last good result is shown",
                    Some(_) => "what can be shown is shown",
                    None => "",
                };
                (&document.problems, title, about, HIT)
            }
        };
        let wide = (sky.width() - 28.0).min(420.0);
        let lines = list.iter().map(|text| {
            let format = TextFormat {
                font_id: look::font(TEXT, SIZE),
                color: BRIGHT,
                line_height: Some(18.0),
                ..Default::default()
            };
            let mut job = LayoutJob::single_section(text.clone(), format);
            job.wrap.max_width = wide - 46.0;
            ui.painter().layout_job(job)
        });
        let lines: Vec<_> = lines.collect();
        let high: f32 = lines.iter().map(|l| l.size().y + 8.0).sum();
        let room = (sky.height() - 120.0).max(50.0);
        let size = vec2(wide, high.min(room) + 46.0);
        // Below the bar of what is shown.
        let at = pos2(sky.right() - 14.0 - wide, sky.top() + 54.0);
        let r = Rect::from_min_size(at, size);
        ui.interact(
            r,
            ui.scope_id().with("problem card"),
            Sense::click_and_drag(),
        );
        look::float(ui.painter(), r);
        let p = ui.painter().clone();
        icon(&p, r.min + vec2(19.0, 21.0), "triangle-alert", 14.0, color);
        let at = r.min + vec2(33.0, 21.0);
        let end = look::text(&p, at, Align2::LEFT_CENTER, &title, BOLD, SIZE, BRIGHT);
        let at = pos2(end.right() + 8.0, at.y);
        look::text(&p, at, Align2::LEFT_CENTER, about, TEXT, SIZE, MUTED);
        let inner = Rect::from_min_max(r.min + vec2(33.0, 38.0), r.max - vec2(8.0, 4.0));
        let mut inside = ui.new_child(UiBuilder::new().max_rect(inner).id_salt("problems"));
        ScrollArea::vertical()
            .auto_shrink(false)
            .show(&mut inside, |ui| {
                for (line, text) in lines.into_iter().zip(list) {
                    let size = line.size() + vec2(0.0, 8.0);
                    let (r, response) = ui.allocate_exact_size(size, Sense::hover());
                    let kind = egui::Role::Label;
                    response.widget_info(|| egui::WidgetInfo::labeled(kind, true, text));
                    ui.painter().galley(r.min, line, BRIGHT);
                }
            });
        let close =
            Rect::from_center_size(pos2(r.right() - 19.0, r.top() + 21.0), vec2(22.0, 22.0));
        let shuts = document.problems.is_empty() || is_new;
        if shuts && look::tool(ui, close, "x", "Close", "", None).clicked() {
            self.tab.hints = false;
        }
    }

    /// The marks stay while the person goes from clip to clip and from mode to mode, until something is taken in hand.
    fn see_news(&mut self, ctx: &egui::Context, areas: &Areas) {
        let press = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.press_origin()));
        let Some(Some(at)) = press else { return };
        self.tab.copied = None;
        let column = match self.tab.design {
            true => areas.dock,
            false => Rect::NOTHING,
        };
        let taken = [areas.sky, areas.earth, column]
            .iter()
            .any(|r| r.contains(at));
        if let Some(document) = self.tab.document.as_mut().filter(|_| taken) {
            document.forget_news();
            document.look_back(None);
        }
    }

    /// The ready-made movements, in the place of the stage and of all that belongs to it.
    fn wall(&mut self, ui: &mut Ui, whole: Rect, window: Rect) {
        let areas = self.areas(whole);
        self.shortcuts(ui);
        let calm = self.tab.show.calm;
        self.tab.show.stop();
        let pressed = match &mut self.tab.document {
            Some(document) => self
                .tab
                .add
                .ui(ui, areas.sky, document, &self.painter, calm),
            None => None,
        };
        let now = ui.input(|i| i.time);
        match (pressed, &mut self.tab.document) {
            (Some(ready::Pressed::Added(texts, clip)), Some(document)) => {
                document.turn_into(texts);
                self.tab.add.came = Some((clip.clone(), now));
                self.tab.wanted = Some((clip, Mode::Watch));
                // Which arm, how large and how fast stands there.
                (self.dock, self.tab.design) = (true, true);
                self.tab.mode = Mode::Watch;
                self.tab.add.close();
            }
            (Some(ready::Pressed::Plays(clip)), _) => {
                self.tab.wanted = Some((clip, Mode::Watch));
                self.tab.add.close();
            }
            (Some(ready::Pressed::Armed(texts)), Some(document)) => {
                document.turn_into(texts);
                self.tab.mode = Mode::Watch;
            }
            (Some(ready::Pressed::Leaves), _) => self.tab.add.close(),
            _ => {}
        }
        self.tab.ready = self.tab.add.is_ready();
        self.side(ui, areas.left);
        self.top(ui, areas.top);
        self.open_list(ui, whole);
        self.questions(ui, window);
        self.large(ui, window);
    }

    /// Asks for the name of a new clip.
    fn name_clip(&mut self, ui: &mut Ui, whole: Rect) {
        let (Some(document), Some(name)) = (&mut self.tab.document, &mut self.tab.naming) else {
            return;
        };
        let shown = self.tab.shown.as_ref().map(|s| &s.finished.character);
        let first = name.chars().next();
        let word = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        let taken =
            shown.is_some_and(|c| c.clip(name).is_some()) || bonekit_core::is_reserved(name);
        let mascot = shown.is_some_and(bonekit_play::Character::is_mascot);
        self.refused &= first.is_none();
        let text = match first {
            None if self.refused => "Type a name first, such as nod, cheer or sit.",
            None if mascot => "Such as bow, laugh or point. A page plays it with play(\"bow\").",
            None => "Such as nod, cheer or sit. A game plays it with play(&\"nod\").",
            Some(c) if c.is_ascii_digit() || !word => {
                "Letters, digits and _ only, and no digit in front."
            }
            _ if taken && mascot => "This name is taken, or belongs to a movement of a game.",
            _ if taken => "There is a clip of this name already.",
            _ if mascot => "A page or a game plays it with this name.",
            _ => "A game plays it with this name.",
        };
        let fine = first.is_some_and(|c| !c.is_ascii_digit()) && word && !taken;
        let field = |ui: &mut Ui, r: Rect| line_to_type(ui, r, name, "Name of the clip");
        let answers = ["Make it", "Go back"];
        let answer = ask_with(ui, whole, "A new clip", text, &answers, Some(field));
        let enter = ui.input(|i| i.key_pressed(Key::Enter));
        let name = name.clone();
        if (answer == Some(0) || enter) && fine {
            if let Some(text) = motion::new_clip(&document.text, &name) {
                document.edit(text);
                self.tab.wanted = Some((name, Mode::Pose));
            }
            self.tab.naming = None;
        } else if answer == Some(1) {
            self.tab.naming = None;
            self.refused = false;
        } else if answer == Some(0) || enter {
            self.refused = true;
        }
    }

    /// Asks for the name of a drawing that has none yet, which is also that of its folder, and saves it there.
    fn name_drawing(&mut self, ui: &mut Ui, whole: Rect) {
        let Some((name, _)) = &mut self.tab.calling else {
            return;
        };
        let home = self.start.place().to_path_buf();
        self.refused &= name.is_empty();
        let mut letters = name.chars();
        let fits = letters.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        let taken = !name.is_empty() && home.join(&*name).exists();
        let text = match (fits, taken) {
            _ if self.refused => "Type a name first, such as robot, key or house.".into(),
            (false, _) => "The name takes letters, digits, _ and - only.".into(),
            (_, true) => format!("There is a {name} in {} already.", acp::shown(&home)),
            _ => format!(
                "It becomes a folder in {} with drawing.svg in it.",
                acp::shown(&home)
            ),
        };
        let field = |ui: &mut Ui, r: Rect| line_to_type(ui, r, name, "Name of the drawing");
        let answers = ["Save", "Another folder", "Go back"];
        let answer = ask_with(ui, whole, "Name the drawing", &text, &answers, Some(field));
        let enter = ui.input(|i| i.key_pressed(Key::Enter));
        match answer.or(enter.then_some(0)) {
            Some(0) if name.is_empty() => self.refused = true,
            Some(0) if fits && !taken => {
                let folder = home.join(&*name);
                self.refused = false;
                let then = self.tab.calling.take().map(|c| c.1);
                self.settle_drawing(&folder, then, ui.ctx());
            }
            Some(1) => {
                if let Some(folder) = (self.dialog)() {
                    self.start.keep(&folder);
                }
            }
            Some(2) => {
                self.refused = false;
                let call = self.tab.calling.take();
                if let Some((_, Then::Send(words))) = call.filter(|_| !self.tab.draw.prompts()) {
                    self.tab.chat.give_back(words);
                }
            }
            _ => {}
        }
    }

    fn settle_drawing(&mut self, folder: &Path, then: Option<Then>, ctx: &egui::Context) {
        let Some(document) = &mut self.tab.document else {
            return;
        };
        if let Err(trouble) = document.settle(folder) {
            document.failed = Some(trouble.clone());
            document.notice = Some(trouble);
            // They are still where they were written, if that was at the canvas.
            if let Some(Then::Send(words)) = then.filter(|_| !self.tab.draw.prompts()) {
                self.tab.chat.give_back(words);
            }
            return;
        }
        let title = format!("{} - Bonekit", document.name);
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        self.start.remember(&document.path);
        self.write_tabs();
        match (then, &mut self.tab.document) {
            (Some(Then::Close), _) => self.close(self.at, ctx),
            (Some(Then::Send(words)), Some(document)) => {
                self.tab.design &= words.asks.is_some();
                self.tab.chat.send(words, document, ctx);
            }
            _ => {}
        }
    }

    fn open_preferences(&mut self) {
        self.tab.chat.menu = false;
        self.menu = false;
        self.preferences = Some(Preferences::new());
    }

    /// Shows what would go along with a report. Nothing goes anywhere by this.
    fn report_problem(&mut self) {
        // What it said last and could not do. The chat is left out: what is said there is nobody else's.
        let notice = self.tab.document.as_ref().and_then(|d| d.notice.as_ref());
        let said = [notice, self.start.trouble.as_ref()].into_iter().flatten();
        let said = said.into_iter().find(|s| s.contains(" cannot "));
        let error = self.crash.take();
        let error = error.or_else(|| said.map(|s| report::private(s)));
        let what = std::mem::take(&mut self.unreported);
        self.menu = false;
        self.report = Some(Report::new(
            what,
            &self.graphics,
            &error.unwrap_or_default(),
        ));
    }

    /// Tells what is new, once and only when nothing else is over the window.
    fn show_news(&mut self, ui: &mut Ui, window: Rect) {
        let page = self.welcome.is_some() || self.preferences.is_some() || self.update.leaves();
        if self.untold.is_some() && !page && !self.asks() {
            self.news = self.untold.take();
            settings::set_told_version(news::OWN);
            // The key that has just closed something else is not meant for this one.
            ui.ctx().request_repaint();
            return;
        }
        let Some(news) = &mut self.news else {
            return;
        };
        match news.ui(ui, window, &self.painter, self.tab.show.calm) {
            Some(news::Asked::Open(address)) => (self.browse)(&address),
            Some(news::Asked::Close) => self.news = None,
            Some(news::Asked::Try) => {
                self.news = None;
                self.close_pages();
                self.try_colour(ui.ctx());
            }
            None => {}
        }
    }

    /// As if nobody had said anything in the chat for so many seconds, for tests.
    pub fn rest_chat(&mut self, seconds: u64) {
        self.tab.chat.rest(seconds);
    }

    /// Tells as if this were version `own`, for tests.
    pub fn tell_news(&mut self, seen: Option<&str>, own: &str) {
        self.untold = News::since(seen, own);
    }

    fn show_report(&mut self, ui: &mut Ui, window: Rect) {
        let Some(report) = &mut self.report else {
            return;
        };
        match report.ui(ui, window) {
            Some(report::Asked::Open(address)) => (self.browse)(&address),
            Some(report::Asked::Close) => {
                self.unreported = self.report.take().map_or(String::new(), Report::words);
            }
            None => {}
        }
    }

    /// Ends the settings and the welcome, which lie over the tab in view.
    fn close_pages(&mut self) {
        let settings = self.preferences.take().is_some();
        let welcome = self.welcome.take().is_some();
        if (settings || welcome) && self.tab.document.is_none() {
            // It was only asked whether it answers.
            self.tab.chat.start_anew();
        }
    }

    /// The settings, in the place of everything else.
    fn preferences(&mut self, ui: &mut Ui, whole: Rect) {
        self.tab.chat.look();
        let Some(mut preferences) = self.preferences.take() else {
            return;
        };
        // What lies over the page has an answer of its own for the Escape key.
        let listed = preferences.lists();
        let wish = preferences.ui(ui, whole, &self.now(ui));
        self.preferences = Some(preferences);
        let asks = listed || self.asks();
        let escape = !asks && ui.input(|i| i.key_pressed(Key::Escape));
        if let Some(wish) = wish.or(escape.then_some(Wish::Back)) {
            self.grant(wish, ui.ctx());
        }
    }

    /// How everything is that the settings show.
    fn now(&self, ui: &Ui) -> preferences::Now<'_> {
        preferences::Now {
            chat: &self.tab.chat,
            folders: self.start.folders(),
            back: self.tab.document.as_ref().map(|d| &d.name[..]),
            size: ui.ctx().zoom_factor(),
            motion: self.motion,
            sky: self.tab.stage.backdrop == Backdrop::Sky,
            pointers: self.tab.stage.shows.agent,
            moves: self.tab.stage.shows.moves,
            dock: self.dock,
            update: self.update.about(),
            gallery: self.gallery.is_open(),
        }
    }

    /// The welcome, in the place of everything else.
    fn greet(&mut self, ui: &mut Ui, whole: Rect) {
        self.tab.chat.look();
        let Some(mut welcome) = self.welcome.take() else {
            return;
        };
        let asks =
            self.connecting.is_some() || self.tab.chat.naming.is_some() || self.leaving.is_some();
        let calm = self.tab.show.calm;
        // One press is one step: a key that stays down would run through all of them and write a character.
        ui.input_mut(|i| {
            i.events.retain(|e| {
                !matches!(
                    e,
                    egui::Event::Key {
                        key: Key::Enter | Key::Space,
                        repeat: true,
                        ..
                    }
                )
            });
        });
        let asked = welcome.ui(ui, whole, &self.painter, &self.now(ui), calm, asks);
        match asked {
            Some(Asked::Wish(wish)) => self.grant(wish, ui.ctx()),
            Some(Asked::Home) => {
                if let Some(folder) = (self.dialog)() {
                    welcome.home = folder;
                }
            }
            Some(Asked::Leave(choice)) => {
                match choice.map_or(Ok(None), |c| begin_with(c, &welcome.home).map(Some)) {
                    Ok(folder) => {
                        self.welcome = Some(welcome);
                        self.close_pages();
                        if let Some(folder) = folder {
                            self.open(&folder, ui.ctx());
                        }
                        if choice == Some(Choice::Canvas) {
                            self.start_drawing(ui.ctx());
                        }
                        if let Some(Choice::New | Choice::Mascot | Choice::Component) = choice {
                            // Its field waits below the settings until there is somebody who draws.
                            self.start.ask_who(match choice {
                                Some(Choice::Mascot) => For::Mascot,
                                Some(Choice::Component) => For::Component,
                                _ => For::Game,
                            });
                            // The finished components are there without anybody.
                            let alone = self.tab.chat.agent().is_none();
                            if alone && choice != Some(Choice::Component) {
                                self.open_preferences();
                            }
                        }
                        return;
                    }
                    Err(trouble) => welcome.trouble = Some(trouble),
                }
            }
            None => {}
        }
        self.welcome = Some(welcome);
    }

    /// Does what was asked for in the settings, and remembers it.
    fn grant(&mut self, wish: Wish, ctx: &egui::Context) {
        match wish {
            Wish::Back => self.close_pages(),
            Wish::Report => self.report_problem(),
            Wish::News => self.news = Some(News::every()),
            Wish::Welcome => {
                self.close_pages();
                self.welcome(ctx);
            }
            Wish::Connect(id) => match self.tab.chat.settings.told.contains(&id) {
                true => self.connect(&id, ctx),
                false => self.connecting = Some(id),
            },
            Wish::Check => self.tab.chat.check(self.tab.document.as_ref(), ctx),
            Wish::Disconnect => {
                self.cut_off();
                self.tab.chat.disconnect();
            }
            Wish::Service(act) => self.tab.chat.act(act, ctx),
            Wish::Model(value) => self.tab.chat.choose_model(&value),
            Wish::NameProgram => self.tab.chat.naming = Some(self.tab.chat.settings.own.clone()),
            Wish::ForgetProgram => {
                if self.tab.chat.agent().is_some_and(|a| a.id == OWN) {
                    self.cut_off();
                }
                self.tab.chat.forget_program();
            }
            Wish::Commands(ask) => self.tab.chat.allow_commands(ask),
            Wish::ForgetTalks => self.tab.chat.forget_talks(ctx),
            Wish::Size(size) => ctx.set_zoom_factor(size),
            Wish::Motion(motion) => {
                self.motion = motion;
                settings::set_motion(motion);
                self.follow_motion();
            }
            Wish::Sky(sky) => {
                self.tab.stage.backdrop = if sky { Backdrop::Sky } else { Backdrop::Plain };
                settings::set_backdrop(self.tab.stage.backdrop);
            }
            Wish::Pointers(shown) => {
                self.tab.stage.shows.agent = shown;
                settings::set_agent(shown);
            }
            Wish::Moves(shown) => {
                self.tab.stage.shows.moves = shown;
                settings::set_moves(shown);
            }
            Wish::Dock(shown) => {
                self.dock = shown;
                settings::set_dock(shown);
            }
            Wish::Updates(on) => settings::set_updates(on),
            Wish::LookForUpdate => self.update.look_now(ctx),
            Wish::Gallery(on) => self.gallery.switched(on),
            Wish::OpenFolder => self.choose_folder(ctx),
            Wish::ForgetFolder(folder) => self.start.forget(&folder),
            Wish::StopBuilding(character) => {
                let mut tabs = [&mut self.tab].into_iter().chain(&mut self.others);
                let open = tabs.find_map(|t| {
                    let document = t.document.as_mut();
                    document.filter(|d| d.path == character)
                });
                match open {
                    Some(document) => document.set_game(None),
                    // When it cannot be written it stays in the list, which says so.
                    None => drop(settings::set_game_of(&character, None)),
                }
                if let Some(preferences) = &mut self.preferences {
                    preferences.look_again();
                }
            }
        }
    }

    /// The agent that is about to be disconnected hears nothing about the other characters any more either.
    fn cut_off(&mut self) {
        let id = self.tab.chat.agent().map(|a| a.id.clone());
        for tab in &mut self.others {
            if id.as_ref().is_some_and(|id| tab.chat.runs(id)) {
                tab.chat.stop_agent();
            }
        }
    }

    /// From now on the words go to this agent. It is started at once, to see whether it answers.
    fn connect(&mut self, id: &str, ctx: &egui::Context) {
        self.tab.chat.choose(id);
        self.tab.chat.told();
        self.tab.chat.check(self.tab.document.as_ref(), ctx);
    }

    /// Where the words go, before the first message to an agent, and the line of a program of the person's own.
    fn about_agents(&mut self, ui: &mut Ui, whole: Rect) {
        if std::mem::take(&mut self.tab.chat.wants_settings) {
            self.open_preferences();
        }
        if let Some(id) = &self.connecting {
            let agents = &self.tab.chat.found.agents;
            let Some(agent) = agents.iter().find(|a| a.id == *id) else {
                self.connecting = None;
                return;
            };
            let [title, text] = chat_panel::notice(&agent.name);
            let answer = ask(ui, whole, &title, &text, &["Connect", "Not now"]);
            if answer == Some(0) {
                let id = id.clone();
                self.connect(&id, ui.ctx());
            }
            if answer.is_some() {
                self.connecting = None;
            }
            return;
        }
        let notice = self.tab.chat.notice();
        if let Some([title, text]) =
            notice.filter(|_| self.tab.chat.unread.is_some() || self.tab.making.is_some())
        {
            match ask(ui, whole, &title, &text, &["Go on", "Not now"]) {
                Some(0) => {
                    self.tab.chat.told();
                    if let Some((folder, words, kind)) = self.tab.making.take() {
                        self.make(&folder, words, kind, ui.ctx());
                    } else if let Some((message, document)) =
                        self.tab.chat.unread.take().zip(self.tab.document.as_mut())
                    {
                        // What is about a part comes back at that part.
                        self.tab.design &= message.asks.is_some();
                        self.tab.chat.send(message, document, ui.ctx());
                    }
                }
                Some(_) => {
                    self.tab.chat.unread = None;
                    self.tab.making = None;
                }
                None => {}
            }
            return;
        }
        let Some(line) = &mut self.tab.chat.naming else {
            return;
        };
        self.refused &= line.trim().is_empty();
        let refused = self.refused;
        let field = |ui: &mut Ui, r: Rect| line_to_type(ui, r, line, "Program and its arguments");
        let text = match refused {
            true => {
                "Type the line first, such as my-agent --acp. It has to speak the Agent Client Protocol, version 1."
            }
            false => {
                "The line that starts it, as in a terminal. It has to speak the Agent Client Protocol, version 1. Put a path with spaces in \"quotes\"."
            }
        };
        let title = "Another agent";
        let answer = ask_with(ui, whole, title, text, &["Use it", "Go back"], Some(field));
        let enter = ui.input(|i| i.key_pressed(Key::Enter));
        if answer == Some(0) || enter {
            let line = line.clone();
            self.refused = line.trim().is_empty();
            if !self.refused {
                self.tab.chat.naming = None;
                self.tab.chat.name_program(&line);
            }
        } else if answer == Some(1) {
            self.tab.chat.naming = None;
            self.refused = false;
        }
    }

    /// Makes a character from words: a folder as `bonekit new` makes it, and the agent draws over what is in it.
    fn ask_to_make(&mut self, name: &str, text: String, kind: For, ctx: &egui::Context) {
        let Some(pictures) = self.tab.chat.pictures() else {
            return;
        };
        let words = Message {
            text,
            view: None,
            pictures,
            film: self.tab.chat.about_film(),
            asks: None,
        };
        let home = self.start.folder.clone();
        let Some(home) = home.or_else(|| (self.dialog)()) else {
            return;
        };
        let folder = home.join(name);
        match self.tab.chat.was_told() {
            true => self.make(&folder, words, kind, ctx),
            false => self.tab.making = Some((folder, words, kind)),
        }
    }

    fn make(&mut self, folder: &Path, message: Message, kind: For, ctx: &egui::Context) {
        // The sheet of a film is the last of the pictures, and no picture of the character.
        let shown = message.pictures.len() - usize::from(message.film.is_some());
        let after = message.pictures[..shown].first();
        let (begins, traced) = match begin(folder, kind, &message.text, after.map(|p| &**p)) {
            Ok(begins) => begins,
            Err(trouble) => {
                self.start.trouble = Some(trouble);
                return;
            }
        };
        self.start.made();
        // What goes along lies in the folder of this chat, so the chat goes to the new character with it.
        let next = self.tab.chat.beside();
        let mut chat = std::mem::replace(&mut self.tab.chat, next);
        chat.make_new();
        self.open(folder, ctx);
        self.tab.chat = chat;
        if let Some(document) = &mut self.tab.document {
            let name = &document.name;
            let view = format!("{name} is new{begins}");
            let view = Some(view);
            let message = Message { view, ..message };
            let kind = match kind {
                For::Game => Being::Game,
                For::Mascot => Being::Mascot,
                For::Component => Being::Component,
            };
            self.tab.first = Some(First::begin(document, kind, message.clone(), traced));
            self.tab.chat.send(message, document, ctx);
        }
    }

    /// Questions that have to be answered before work is lost.
    fn questions(&mut self, ui: &mut Ui, whole: Rect) {
        self.show_page(ui, whole);
        let calm = self.tab.show.calm;
        self.films.card(ui, whole, &self.painter, &self.film, calm);
        if let Some(gallery::Asked::Browse(address)) =
            self.gallery.ui(ui, whole, &self.painter, calm)
        {
            (self.browse)(&address);
        }
        self.show_news(ui, whole);
        self.show_report(ui, whole);
        self.name_clip(ui, whole);
        self.name_drawing(ui, whole);
        self.about_agents(ui, whole);
        let document = self.tab.document.as_mut();
        if let Some(document) = document.filter(|d| d.clash.is_some()) {
            // Neither answer goes back, so the key gives none.
            ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            let clash = document.clash.as_ref();
            let title = match clash.map(|c| c.files.each_ref().map(Option::is_some)) {
                Some([true, true]) => "Two versions of this character",
                Some([false, true]) => "Two versions of drawing.svg",
                _ => "Two versions of character.toml",
            };
            let about = clash.and_then(|c| c.about());
            let take = match about {
                Some(_) => "Take the agent's",
                None => "Take the file",
            };
            let why = match about {
                Some(about) if clash.is_some_and(|c| c.is_asked_elsewhere()) => {
                    format!(
                        "An agent has changed what you saved in another window: {about}. One answer is enough, here or there."
                    )
                }
                Some(about) => {
                    format!("An agent has changed what you saved while it worked: {about}.")
                }
                None => "Another program saved the file while you changed it here.".into(),
            };
            let text = format!(
                "{why} Which one should go on? Undo brings yours back if you choose the other one."
            );
            match ask(ui, whole, title, &text, &["Keep mine", take]) {
                Some(0) => document.settle_clash(true),
                Some(_) => document.settle_clash(false),
                None => {}
            }
            return;
        }
        let document = self.tab.document.as_mut();
        if let Some(document) = document.filter(|d| d.replaced.is_some()) {
            ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            let title = "An agent has changed what you saved";
            let text = format!(
                "You saved {} here, and the agent in another window has written something else there. Its other work stays. That window asks too, and one answer is enough.",
                document.replaced_in_words()
            );
            let answers = ["Bring mine back", "Keep the agent's"];
            if let Some(answer) = ask(ui, whole, title, &text, &answers) {
                document.settle_replaced(answer == 0);
            }
            return;
        }
        if self.stops {
            let title = "A film is still being saved";
            let text = "If you close the window now, it stops and there is no film.";
            let answers = ["Stop it and close", "Go on saving"];
            let answer = ask(ui, whole, title, text, &answers);
            // It may have become done while the question stood there.
            if answer == Some(0) || !self.films.saves() {
                self.films.leave();
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            self.stops &= answer.is_none() && self.films.saves();
            return;
        }
        self.ask_to_leave(ui, whole);
    }

    /// Asks once before changes are lost or an agent is stopped, for the character in view or for all of them.
    fn ask_to_leave(&mut self, ui: &mut Ui, window: Rect) {
        let Some(leaving) = self.leaving else { return };
        let meant = |t: &Tab| match leaving {
            Leaving::Tab(id) => t.id == id,
            Leaving::Window => t.document.is_some(),
        };
        let which: Vec<&Tab> = self.tabs().filter(|t| meant(t)).collect();
        let unsaved = which.iter().filter(|t| t.unsaved()).map(|t| t.name());
        let unsaved: Vec<&str> = unsaved.collect();
        let works = which.iter().filter_map(|t| {
            let agent = t.chat.at_work()?.0;
            Some((agent, t.name()))
        });
        let works: Vec<(&str, &str)> = works.collect();
        let unsent = which.iter().filter(|t| t.unsent()).map(|t| t.name());
        let unsent: Vec<&str> = unsent.collect();
        let mut save = false;
        // It may have become done and saved while the question stood there. Then nothing is lost any more, and what the
        // person asked for is done without an answer.
        if !(unsaved.is_empty() && works.is_empty() && unsent.is_empty()) {
            let (title, text, answers) = before_leaving(&unsaved, &works, &unsent);
            let Some(answer) = ask(ui, window, &title, &text, answers) else {
                return;
            };
            if answer + 1 == answers.len() {
                self.leaving = None;
                return;
            }
            save = !unsaved.is_empty() && answer == 0;
        }
        self.leaving = None;
        let ctx = ui.ctx().clone();
        let tabs = [&mut self.tab].into_iter().chain(&mut self.others);
        for tab in tabs.filter(|t| meant(t)) {
            tab.chat.stop_agent();
            let Some(document) = &mut tab.document else {
                continue;
            };
            tab.chat.settle(document);
            match (save, leaving) {
                // Where it goes is asked below.
                (true, _) if document.is_draft() => {}
                (true, _) if document.unsaved() => {
                    document.look_now();
                    document.save();
                }
                (false, Leaving::Tab(_)) if document.unsaved() && document.clash.is_none() => {
                    document.throw_away()
                }
                _ => {}
            }
        }
        // A save that failed must not end in a loss, nor the last thing that an agent has written.
        let asks = |t: &Tab| t.document.as_ref().is_some_and(|d| d.clash.is_some());
        let failed = self.tabs();
        let failed = failed
            .enumerate()
            .find(|(_, t)| meant(t) && (save && t.unsaved() || asks(t)))
            .map(|(at, _)| at);
        match (leaving, failed) {
            (_, Some(at)) => {
                self.go_to(at, &ctx);
                if self.tab.document.as_ref().is_some_and(Document::is_draft) {
                    self.call(Then::Close);
                }
            }
            (Leaving::Tab(_), None) => {
                let at = self.tabs().position(meant);
                if let Some(at) = at {
                    self.close(at, &ctx);
                }
            }
            (Leaving::Window, None) => {
                self.gone = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// Whether a question stands over the window, which everything else waits for.
    fn asks(&self) -> bool {
        let tab = &self.tab;
        let document = tab.document.as_ref();
        let clash = document.is_some_and(|d| d.clash.is_some() || d.replaced.is_some());
        let chat = tab.chat.unread.is_some() || tab.chat.naming.is_some();
        let new = tab.calling.is_some();
        let new = new || tab.naming.is_some() || tab.making.is_some() || self.connecting.is_some();
        clash
            || chat
            || new
            || self.leaving.is_some()
            || self.report.is_some()
            || self.news.is_some()
            || self.page.is_some()
            || self.films.asks()
            || self.gallery.asks()
            || self.stops
    }

    /// The keys that go from tab to tab.
    fn tab_keys(&mut self, ui: &Ui) {
        if self.asks() || ui.input(|i| i.pointer.any_down()) {
            return;
        }
        let pressed = |modifiers, key| {
            let shortcut = KeyboardShortcut::new(modifiers, key);
            ui.input_mut(|i| i.consume_shortcut(&shortcut))
        };
        const NUMBERS: [Key; 9] = [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
            Key::Num8,
            Key::Num9,
        ];
        let shifted = Modifiers::COMMAND | Modifiers::SHIFT;
        // With Shift the keyboard may say either sign.
        let brackets = |keys: [Key; 2]| keys.into_iter().any(|key| pressed(shifted, key));
        let all = self.others.len() + 1;
        // The longer one first, or it would count as the shorter one.
        if pressed(Modifiers::CTRL | Modifiers::SHIFT, Key::Tab)
            || brackets([Key::OpenBracket, Key::OpenCurlyBracket])
        {
            self.go_to((self.at + all - 1) % all, ui.ctx());
        } else if pressed(Modifiers::CTRL, Key::Tab)
            || brackets([Key::CloseBracket, Key::CloseCurlyBracket])
        {
            self.go_to((self.at + 1) % all, ui.ctx());
        } else if let Some(at) =
            (0..NUMBERS.len()).find(|i| pressed(Modifiers::COMMAND, NUMBERS[*i]))
        {
            self.go_to(at, ui.ctx());
        } else if pressed(Modifiers::COMMAND, Key::W) {
            // What lies over the character goes first.
            match self.preferences.is_some() || self.welcome.is_some() {
                true => self.close_pages(),
                false => self.ask_to_close(self.at, ui.ctx()),
            }
        }
    }

    /// The button of a newer version, and what is pressed there.
    fn look_for_update(&mut self, ui: &Ui, strip: Rect) {
        let (calm, asks) = (self.tab.show.calm, self.asks());
        let ctx = ui.ctx();
        match self.update.ui(ui, strip, &self.painter, calm, asks) {
            Some(update::Asked::Browse(address)) => (self.browse)(&address),
            Some(update::Asked::Install) => match self.in_the_way() {
                Some(why) => self.update.wait(why),
                None => self.update.install(ctx),
            },
            Some(update::Asked::Keep) => {
                // An agent may have begun since.
                let mut why = self.in_the_way();
                for tab in [&mut self.tab].into_iter().chain(&mut self.others) {
                    if let Some(document) = tab.document.as_mut().filter(|_| why.is_none())
                        && !document.is_kept()
                    {
                        why = Some(format!(
                            "{} cannot be kept on the disk. Save it first.",
                            document.name
                        ));
                    }
                }
                match why {
                    Some(why) => self.update.wait(why),
                    None => {
                        self.write_tabs();
                        self.update.go();
                    }
                }
            }
            Some(update::Asked::Close) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            None => {}
        }
    }

    /// Why this window cannot close just now without losing something.
    fn in_the_way(&self) -> Option<String> {
        for tab in self.tabs() {
            let name = tab.name();
            if tab.chat.at_work().is_some() || tab.chat.busy() {
                return Some(match name {
                    "" => "An agent is at work. Install when it is done.".into(),
                    _ => format!("An agent is at work on {name}. Install when it is done."),
                });
            }
            if tab.unsent() {
                return Some(format!(
                    "The chat of {name} has words that you did not send. Send or delete them first."
                ));
            }
        }
        if self.films.saves() {
            return Some("A film is being saved. Install when it is done.".into());
        }
        let twice = self.update.is_open_twice();
        twice.then(|| "Another window of Bonekit is open. Close it first.".into())
    }

    /// Looks for a newer version with this program instead of the one beside the editor, for tests.
    pub fn look_for_updates_with(&mut self, program: PathBuf, ctx: &egui::Context) {
        self.update = Update::with(program, ctx);
    }

    /// The row of tabs at the top of the window.
    fn strip(&mut self, ui: &mut Ui, r: Rect) {
        let mut strip = std::mem::take(&mut self.strip);
        let signs: Vec<tabs::Sign> = self.tabs().skip(1).map(Tab::sign).collect();
        let pressed = strip.ui(
            ui,
            r,
            &signs,
            self.at,
            self.update.wide(ui.painter()),
            self.tab.show.calm,
        );
        self.strip = strip;
        match pressed {
            Some(tabs::Pressed::Tab(at)) => self.go_to(at, ui.ctx()),
            Some(tabs::Pressed::Close(at)) => self.ask_to_close(at, ui.ctx()),
            None => {}
        }
    }

    /// The line between them can be dragged to give more room to the stage or to the timeline.
    fn surface(&mut self, ui: &Ui, whole: Rect, sky: Rect) {
        let y = sky.bottom();
        let wide = self.areas(whole).earth.x_range();
        let r = Rect::from_x_y_ranges(wide, (y - 4.0)..=(y + 5.0));
        let response = ui.interact(r, ui.scope_id().with("surface"), Sense::drag());
        let response = response.on_hover_cursor(CursorIcon::ResizeVertical);
        if response.dragged() {
            let drag = response.drag_delta().y / (whole.height() - TOP);
            self.earth = (self.earth - drag).clamp(0.12, 0.7);
        }
    }
}

/// The parts of the window.
struct Areas {
    top: Rect,
    left: Rect,
    /// What is in hand, and the chat.
    dock: Rect,
    sky: Rect,
    earth: Rect,
}

/// The question before changes of these characters are lost, these agents, each with its character, are stopped, and what
/// was written about these is gone. The last answer goes back, and the first one saves if there is something to save.
fn before_leaving(
    unsaved: &[&str],
    works: &[(&str, &str)],
    unsent: &[&str],
) -> (String, String, &'static [&'static str]) {
    let list = |names: &[&str]| match names {
        [] => String::new(),
        [one] => one.to_string(),
        [some @ .., last] => format!("{} and {last}", some.join(", ")),
    };
    let where_ = list(&works.iter().map(|w| w.1).collect::<Vec<_>>());
    let work = match works {
        [] => String::new(),
        [(agent, name)] => format!(
            "{agent} is at work on {name} and stops when you leave. What it has changed so far stays in the files."
        ),
        _ => format!(
            "The agents at work on {where_} stop when you leave. What they have changed so far stays in the files."
        ),
    };
    let words = match unsent {
        [] => String::new(),
        _ => format!(
            "What you have written to the agent about {} was not sent and goes away.",
            list(unsent)
        ),
    };
    let (title, first, answers): (_, _, &[_]) = match (unsaved, works) {
        ([], []) => (
            "Close without sending?".into(),
            String::new(),
            &["Close", "Go back"],
        ),
        ([], [(agent, _)]) => (
            format!("{agent} is still at work"),
            String::new(),
            &["Stop it", "Go back"],
        ),
        ([], _) => (
            format!("{} agents are still at work", works.len()),
            String::new(),
            &["Stop them", "Go back"],
        ),
        ([name], _) => (
            format!("Save {name} first?"),
            "Your changes are not in its files yet.".into(),
            &["Save", "Throw away", "Go back"],
        ),
        _ => (
            format!("Save {} characters first?", unsaved.len()),
            format!(
                "Your changes of {} are not in their files yet.",
                list(unsaved)
            ),
            &["Save all", "Throw away", "Go back"],
        ),
    };
    let mut text = vec![first, work, words];
    text.retain(|t| !t.is_empty());
    (title, text.join(" "), answers)
}

/// The clip and the second in view. Keys stand on whole hundredths.
fn moment<'a>(play: &Playback, finished: &'a Finished) -> Moment<'a> {
    Moment {
        finished,
        clip: play.clip,
        second: play.second(&finished.character),
    }
}

/// The only field of a question, ready to type in.
fn line_to_type(ui: &mut Ui, r: Rect, line: &mut String, name: &str) {
    // Darker than the card that it stands on.
    ui.painter().rect_filled(r, 6.0, look::DOCK);
    let edit = egui::TextEdit::singleline(line)
        .font(look::font(TEXT, SIZE))
        .text_color(BRIGHT)
        .frame(egui::Frame::NONE)
        .align(egui::Align2::LEFT_CENTER);
    let response = ui.put(r.shrink2(vec2(10.0, 3.0)), edit);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, name));
    response.request_focus();
}

/// The place of a card over the whole window, which everything else waits for. `words` are for who does not see it.
pub fn above_all(ui: &mut Ui, whole: Rect, words: &str) -> Ui {
    // What lies behind it gets neither the pointer nor the keyboard, also when it has the keyboard already.
    let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("question"));
    ui.memory_mut(|m| {
        if m.top_modal_layer() != Some(layer)
            && let Some(id) = m.focused()
        {
            m.surrender_focus(id);
        }
        m.set_modal_layer(layer);
    });
    // Its buttons may have the name of one behind it.
    let place = UiBuilder::new().max_rect(whole).layer_id(layer);
    let inside = ui.new_child(place.id_salt("question"));
    let ui = &inside;
    // It takes the pointer, but the keyboard goes from answer to answer.
    let takes = Sense::CLICK | Sense::DRAG;
    let all = ui.interact(whole, ui.scope_id().with("all"), takes);
    all.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
    ui.painter()
        .rect_filled(whole, 0.0, Color32::BLACK.gamma_multiply(0.55));
    inside
}

/// A card in the middle that everything else waits for. Gives the number of the answer. The last one goes back, and is
/// also that of the Escape key.
fn ask(ui: &mut Ui, whole: Rect, title: &str, text: &str, answers: &[&str]) -> Option<usize> {
    ask_with(ui, whole, title, text, answers, None::<fn(&mut Ui, Rect)>)
}

/// The same with a field between the words and the answers.
fn ask_with(
    ui: &mut Ui,
    whole: Rect,
    title: &str,
    text: &str,
    answers: &[&str],
    field: Option<impl FnOnce(&mut Ui, Rect)>,
) -> Option<usize> {
    let mut inside = above_all(ui, whole, &format!("{title} {text}"));
    let ui = &mut inside;
    let format = TextFormat {
        font_id: look::font(TEXT, SIZE),
        color: SOFT,
        line_height: Some(18.0),
        ..Default::default()
    };
    let mut job = LayoutJob::single_section(text.into(), format);
    job.wrap.max_width = 360.0;
    let text = ui.painter().layout_job(job);
    let more = if field.is_some() { 40.0 } else { 0.0 };
    let size = vec2(
        400.0,
        44.0 + text.size().y + 16.0 + more + look::BUTTON + 20.0,
    );
    let r = Rect::from_center_size(whole.center(), size);
    look::float(ui.painter(), r);
    let at = r.min + vec2(20.0, 27.0);
    look::text(
        ui.painter(),
        at,
        Align2::LEFT_CENTER,
        title,
        BOLD,
        SIZE,
        BRIGHT,
    );
    ui.painter().galley(r.min + vec2(20.0, 42.0), text, SOFT);
    let y = r.bottom() - 20.0 - look::BUTTON;
    if let Some(field) = field {
        let size = vec2(r.width() - 40.0, 28.0);
        let place = pos2(r.left() + 20.0, y - 16.0 - size.y);
        field(ui, Rect::from_min_size(place, size));
    }
    let mut x = r.left() + 20.0;
    let mut answer = None;
    for (i, name) in answers.iter().enumerate() {
        let weight = if i == 0 { Weight::Solid } else { Weight::Ghost };
        let size = vec2(look::button_width(ui.painter(), name, false), look::BUTTON);
        let button = Rect::from_min_size(pos2(x, y), size);
        if look::button(ui, button, None, name, weight).clicked() {
            answer = Some(i);
        }
        x = button.right() + 6.0;
    }
    let escape = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    answer.or(escape.then(|| answers.len() - 1))
}

impl eframe::App for App {
    /// Nothing is saved this way. The window library asks for it as soon as a picture is painted, and that is what counts.
    fn auto_save_interval(&self) -> Duration {
        self.painter.catch_up();
        clicks::painted();
        self.painted(self.painter.slow, self.begun.elapsed());
        Duration::MAX
    }

    fn output_hook(&mut self, ctx: &egui::Context, output: &mut egui::FullOutput) {
        if let Some(quick) = &self.painter.quick {
            quick.take(ctx, output);
        }
    }

    fn on_exit(&mut self) {
        self.films.leave();
        let gone = self.gone;
        for tab in [&mut self.tab].into_iter().chain(&mut self.others) {
            match &mut tab.document {
                Some(document) if gone => document.throw_away(),
                // Its files are the agent's until that has ended.
                Some(document) if document.is_lent() && document.unsaved() => {
                    document.keep_beside()
                }
                Some(document) if document.is_watched() => document.keep_beside(),
                Some(document) if !document.unsaved() => {
                    document.forget_draft();
                    document.keep_changes();
                }
                Some(document) => document.keep_changes(),
                None => {}
            }
        }
        // Whoever starts the editor again while an agent still ends finds the list free.
        self.remembers = None;
        // All of them hear it at once, or one that is slow to end would keep the next one waiting.
        for tab in [&mut self.tab].into_iter().chain(&mut self.others) {
            tab.chat.stop_agent();
        }
        acp::wait_for_ends();
        for tab in [&mut self.tab].into_iter().chain(&mut self.others) {
            let both = |d: &&mut Document| d.is_lent() || d.is_watched();
            if let Some(document) = tab.document.as_mut().filter(both) {
                tab.chat.settle(document);
                document.keep_changes();
            }
        }
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.begun = Instant::now();
        let ctx = ui.ctx().clone();
        look::fit_letters(&ctx);
        self.take_in(&ctx);
        let closes = ctx.input(|i| i.viewport().close_requested());
        let closes = closes && !self.gone && !self.update.leaves();
        if closes && clicks::stays(&ctx) {
            // It is asked again when the letters are written.
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            ctx.request_repaint();
        } else if closes && self.films.saves() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.stops = true;
        } else if closes && self.tabs().any(Tab::would_lose) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.leaving = Some(Leaving::Window);
        }
        // The keyboard changes it too.
        let size = ctx.zoom_factor();
        if size != self.size {
            self.size = size;
            settings::set_size(size);
            // Px of the window hold less when everything in it is larger.
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(LEAST));
        }
        let window = ui.max_rect();
        self.tab_keys(ui);
        for tab in &mut self.others {
            tab.refresh_behind(&ctx);
        }
        let zoom = ctx.pixels_per_point();
        self.tab.keep_sign(&ctx, &self.painter, true, zoom);
        for tab in &mut self.others {
            tab.keep_sign(&ctx, &self.painter, false, zoom);
        }
        // It has the place of the line after a crash, and waits for that.
        if self.says_slow.is_none() && self.crash.is_none() && self.slow.get() >= SLOW.0 {
            self.says_slow = Some(settings::slow_is_news());
        }
        let whole = self.below_strip(window);
        let strip = window.with_max_y(window.top() + tabs::high(self.size));
        self.strip(ui, strip);
        self.look_for_update(ui, strip);
        if let Some(movie::Asked::Browse(path)) = self.films.note(ui, window) {
            (self.browse)(&path);
        }
        if let Some(why) = self.not_saved().map(str::to_string) {
            let line = Rect::from_min_max(strip.left_bottom(), whole.right_top());
            let answer = report::not_saved(ui, line, &why);
            if let Some(document) = self.tab.document.as_mut().filter(|_| answer.is_some()) {
                document.failed = None;
            }
            if answer == Some(true) {
                self.save();
            }
        } else if self.crash.is_some() {
            let line = Rect::from_min_max(strip.left_bottom(), whole.right_top());
            match report::after_a_crash(ui, line) {
                Some(true) => self.report_problem(),
                Some(false) => self.crash = None,
                None => {}
            }
        } else if self.says_slow == Some(true) {
            let line = Rect::from_min_max(strip.left_bottom(), whole.right_top());
            self.says_slow = Some(!report::painted_slowly(ui, line));
        }
        // Lists and fields of one tab never take the place of those of another.
        let place = UiBuilder::new().max_rect(whole);
        let mut inside = ui.new_child(place.id_salt(("tab", self.tab.id)));
        let ui = &mut inside;
        self.watch_agent(&ctx, whole);
        self.refresh(&ctx);
        if self.tab.mode != Mode::Draw {
            self.tab.draw.leave(&mut self.tab.show);
        }
        ui.painter().rect_filled(whole, 0.0, PANEL);
        self.keys_everywhere(ui);
        if self.welcome.is_some() {
            self.greet(ui, whole);
            self.questions(ui, window);
            return;
        }
        if self.preferences.is_some() {
            self.preferences(ui, whole);
            self.questions(ui, window);
            return;
        }
        if self.tab.document.is_none() {
            self.shortcuts(ui);
            self.tab.chat.look();
            let (painter, calm) = (&self.painter, self.tab.show.calm);
            let chat = &mut self.tab.chat;
            let gallery = &mut self.gallery;
            let pressed = self.start.ui(ui, whole, painter, chat, gallery, calm);
            match pressed {
                Some(Pressed::Settings) => self.open_preferences(),
                Some(Pressed::Report) => self.report_problem(),
                Some(Pressed::Account) => {
                    self.open_preferences();
                    self.preferences = Some(Preferences::of_service());
                }
                Some(Pressed::Character(path)) => self.open(&path, &ctx),
                Some(Pressed::Gallery(pressed)) => match pressed {
                    gallery::Pressed::Open(folder) => self.open(&folder, &ctx),
                    gallery::Pressed::Browse(address) => (self.browse)(&address),
                    gallery::Pressed::Mine(own) => self.gallery.open_mine(&own),
                },
                Some(Pressed::Take(one)) => {
                    let home = self.start.place();
                    match shelf::take(one, home) {
                        Ok(folder) => self.open(&folder, &ctx),
                        Err(trouble) => {
                            if let Some(shelf) = &mut self.start.shelf {
                                shelf.trouble = Some(trouble);
                            }
                        }
                    }
                }
                Some(Pressed::Ask) => self.choose_folder(&ctx),
                Some(Pressed::Draw) => _ = self.start_drawing(&ctx),
                Some(Pressed::File) => {
                    if let Some(file) = (self.pick)() {
                        match attach::is_picture(&file) {
                            true => self.open_drawing(&file, &ctx),
                            false => self.open(&file, &ctx),
                        }
                    }
                }
                Some(Pressed::Make(name, words, kind)) => {
                    self.ask_to_make(&name, words, kind, &ctx);
                }
                None => {}
            }
            self.questions(ui, window);
            self.large(ui, window);
            return;
        }
        let areas = self.areas(whole);
        let sky = self.sky(whole);
        let earth = areas.earth.with_min_y(areas.earth.top() + 1.0);
        let names = areas.left.right();
        if self.tab.add.open {
            return self.wall(ui, whole, window);
        }
        let draws = self.tab.mode == Mode::Draw;
        let tries = self.tab.mode == Mode::Try && self.tab.shown.is_some();
        self.see_news(&ctx, &areas);
        self.shortcuts(ui);
        self.keys(ui, sky);
        if tries {
            self.try_it(ui, sky);
        } else if draws {
            self.draw_it(ui, sky);
        } else if let Some(shown) = &self.tab.shown {
            let c = &shown.finished.character;
            let (name, about) = match self.tab.mode {
                _ if !self.has_moves() => ("Nothing to play yet", String::new()),
                Mode::Joints => ("as drawn", String::new()),
                _ => {
                    let clip = &c.clips[self.tab.play.clip];
                    let (now, all) = (self.tab.play.at(c), clip.length);
                    (&clip.name[..], format!("{now:.2} of {all:.2} s"))
                }
            };
            let before = self.tab.document.as_ref().is_some_and(Document::looks_back);
            let about = if before {
                format!("{about}  before the change")
            } else {
                about
            };
            self.tab.stage.back(ui, sky, name, &about, look::SHEET);
        } else {
            ui.painter().rect_filled(sky, 0.0, look::WELL);
            ui.painter().rect_filled(earth, 0.0, PANEL);
        }
        // Both have painted themselves.
        let tries = tries || draws;
        let place = self.place(sky);
        // Neither can the character as it was before.
        let back = self.tab.document.as_ref().is_some_and(Document::looks_back);
        let bench = self.tab.mode == Mode::Joints && !back;
        // A character that plays cannot be taken by the hand.
        let posing = self.tab.mode == Mode::Pose && !self.tab.play.playing && !back;
        let held = match (place, &self.tab.shown) {
            (Some(place), _) if bench => self.tab.bench.holds(ui, place),
            (Some(place), Some(shown)) if posing => {
                let at = moment(&self.tab.play, &shown.finished);
                self.tab.hand.holds(ui, at, place)
            }
            _ => false,
        };
        let stage = (!tries).then(|| self.tab.stage.interact(ui, sky, held));
        if let (true, Some(stage), Some(place), Some(document)) =
            (bench, &stage, place, &mut self.tab.document)
        {
            self.tab.bench.interact(ui, stage, place, document);
            let [x, y] = place.origin.map(|n| n as f32);
            let corner = place.foot - vec2(x, y) * place.scale;
            self.tab.still = document.in_gesture().then_some((corner, place.scale));
        } else {
            self.tab.still = None;
        }
        if let (true, Some(stage), Some(place), Some(shown), Some(document)) = (
            posing,
            &stage,
            place,
            &self.tab.shown,
            &mut self.tab.document,
        ) {
            let at = moment(&self.tab.play, &shown.finished);
            self.tab.hand.interact(ui, stage, place, at, document);
        }
        if !tries {
            self.surface(ui, whole, sky);
        }
        let dt = f64::from(ctx.input(|i| i.stable_dt).min(0.1));
        self.tab.play.pass(dt);
        let awake = self.tab.show.awake();
        if awake {
            // On the canvas a change is there after its seconds, also where few pictures are painted in one.
            let mut left = match draws {
                true => f64::from(ctx.input(|i| i.stable_dt).min(0.5)),
                false => dt,
            };
            while left > 0.05 && draws {
                self.tab.show.pass(0.05);
                left -= 0.05;
            }
            self.tab.show.pass(left);
            self.tab.show.places.sky = sky;
            self.tab.show.places.window = whole.with_max_x(self.areas(whole).dock.left());
        }
        self.tab.soil.watched = awake;
        let clip = self.playing().map(|p| p.0.to_string()).unwrap_or_default();
        self.tab.soil.coming = self.tab.show.coming(&clip);
        self.tab.soil.fading = self.tab.show.fading(&clip);
        self.tab.bench.follow(self.tab.show.moving());

        let time = ctx.input(|i| i.time);
        // Again, because the hand may have moved the view.
        if tries {
            // It has painted itself above.
        } else if let (Some(place), Some(shown), Some(document)) =
            (self.place(sky), &self.tab.shown, &mut self.tab.document)
        {
            let c: &Character = &shown.finished.character;
            let at = moment(&self.tab.play, &shown.finished);
            let (mut now, way) = match self.tab.mode {
                Mode::Pose if posing => {
                    let before = self
                        .tab
                        .hand
                        .before(at)
                        .filter(|_| self.tab.stage.shows.before);
                    let shadow = before.map(|t| c.pose(at.clip, t));
                    let pose = self.tab.hand.pose(at);
                    let playing = Some((at.clip, at.second));
                    let now = Now {
                        pose,
                        playing,
                        shadow,
                    };
                    (now, self.tab.play.way(c))
                }
                Mode::Try | Mode::Draw | Mode::Watch | Mode::Pose => {
                    (self.tab.play.now(c), self.tab.play.way(c))
                }
                Mode::Joints => {
                    let pose = self.tab.bench.pose(c, time);
                    let now = Now {
                        pose,
                        playing: None,
                        shadow: None,
                    };
                    (now, 0.0)
                }
            };
            self.tab.stage.ground(ui, sky, way as f32 * place.scale.x);
            self.tab.stage.grid(ui, sky, place);
            let has_moves = match &self.tab.first {
                Some(first) if first.hides() => first.has_clip(&c.clips[self.tab.play.clip].name),
                _ => true,
            };
            if !has_moves {
                (now.pose, now.playing) = (c.rest(), None);
            }
            let mut pens = vec![];
            let mut drawn = None;
            if awake {
                now.pose = self.tab.show.bend(now.pose);
                if let Some(found) = self.tab.show.paint(shown, &now.pose, now.playing, place) {
                    (drawn, pens) = (Some(found.0), found.1);
                }
            }
            let drawn = self.tab.show.before().zip(drawn);
            self.tab
                .stage
                .character(ui, sky, &self.painter, shown, &now, place, drawn);
            crate::stage::pens(ui, sky, pens);
            // Bones do not lie over parts that are drawn just now.
            let draws = awake && self.tab.show.draws();
            let bare =
                ctx.animate_bool_with_time(egui::Id::unique(("bones", self.tab.id)), !draws, 0.3);
            let mut over = ui.new_child(UiBuilder::new().max_rect(sky).id_salt("over"));
            over.set_opacity(bare);
            let over = &over;
            let clip =
                (self.tab.mode != Mode::Joints).then(|| (self.tab.play.clip, self.tab.play.at(c)));
            self.tab.stage.boxes(ui, sky, c, place, clip);
            match self.tab.mode {
                Mode::Try | Mode::Draw => {}
                Mode::Watch => {
                    if self.tab.stage.bones[0] {
                        self.tab.stage.skeleton(over, sky, c, &now.pose, place);
                    }
                    let (play, soil) = (&mut self.tab.play, &mut self.tab.soil);
                    match has_moves {
                        true => {
                            earth::show(ui, earth, names, c, document, play, soil, None, false);
                        }
                        false => earth::empty(ui, earth, names),
                    }
                }
                Mode::Pose => {
                    let chosen = self.tab.hand.channel(c);
                    if posing {
                        let bones = self.tab.stage.bones[1];
                        self.tab.hand.draw(over, sky, place, at, &now.pose, bones);
                    }
                    let (play, soil) = (&mut self.tab.play, &mut self.tab.soil);
                    let chosen = chosen.as_deref();
                    let touch =
                        earth::show(ui, earth, names, c, document, play, soil, chosen, true);
                    let second = touch.and_then(|t| self.tab.hand.touch(t, at, document));
                    if let Some(second) = second {
                        self.tab.play.seek(c, second);
                    }
                }
                Mode::Joints => {
                    self.tab.bench.draw(over, sky, place);
                    self.tab.bench.list(ui, earth, names);
                }
            }
            // Over bones and pins, or their lines would hide the names.
            // While the pointers of the agent are there, they show it.
            let there =
                ctx.animate_bool_with_time(egui::Id::unique(("marks", self.tab.id)), !awake, 0.4);
            // Of something that is being made, all is new.
            let marked = !self.tab.veiled && !document.news.is_empty();
            if marked && there > 0.0 && !awake {
                match self.tab.mode {
                    Mode::Joints => self.tab.bench.news(ui, sky, place, &document.news, there),
                    _ => self
                        .tab
                        .stage
                        .news(ui, sky, c, &now.pose, place, &document.news, there),
                }
            }
            if self.tab.stage.backdrop == Backdrop::Plain && self.tab.stage.shows.rulers {
                self.tab.stage.rulers(ui, sky, place);
            }
            let hits = clip.is_some_and(|(i, _)| {
                let action = c.clips[i].action.as_ref();
                action.is_some_and(|a| a.hit.is_some())
            });
            let mode = match self.tab.mode {
                Mode::Try | Mode::Draw | Mode::Watch => Some(0),
                Mode::Pose => Some(1),
                Mode::Joints => None,
            };
            self.tab.stage.switches(ui, sky, hits, mode, c.is_mascot());
            self.tab.stage.zooms(ui, sky, place);
            let keys: &[(&str, &str)] = match self.tab.mode {
                Mode::Try | Mode::Draw => &[],
                Mode::Watch => &[("Space", "play"), ("S", "slower"), ("L", "turn round")],
                Mode::Pose if posing && self.tab.hand.chosen.is_some() => &[
                    ("Shift ←", "key before"),
                    ("Shift →", "key after"),
                    ("Esc", "let go"),
                ],
                Mode::Pose => &[("Space", "play"), ("←", "frame back"), ("→", "frame on")],
                Mode::Joints => &[("← →", "move by 1"), ("Shift", "by 10"), ("Esc", "let go")],
            };
            self.tab.stage.hints(ui, sky, place, keys);
            let tool = |picture, name, key, on, off| {
                Some(Tool {
                    picture,
                    name,
                    key,
                    on,
                    off,
                })
            };
            match self.tab.mode {
                Mode::Watch => {
                    let clip = &c.clips[self.tab.play.clip];
                    let once = clip.action.as_ref().is_some_and(|a| !a.air);
                    let once = (!once).then_some("Only for a move that plays once, on the ground");
                    let (left, moving) = (self.tab.play.left, self.tab.play.moving);
                    let tools = [
                        tool("flip-horizontal-2", "Facing left", "L", Some(left), None),
                        tool("footprints", "On the move", "M", Some(moving), once),
                    ];
                    let count = if c.is_mascot() { 1 } else { 2 };
                    match self.tab.stage.rail(ui, sky, &tools[..count]) {
                        Some(0) => self.tab.play.left = !left,
                        Some(_) => self.tab.play.moving = !moving,
                        None => {}
                    }
                }
                Mode::Pose if posing => {
                    let face = self.tab.hand.chosen == Some(Pick::Face);
                    let key = self.tab.hand.has_key(at, document);
                    let name = match key {
                        Some(true) => "Remove key",
                        _ => "Key here",
                    };
                    let has_face = c.file.head.face.is_some();
                    let faceless = (!has_face).then_some("This character has no face to move");
                    let keyless = key
                        .is_none()
                        .then_some("Take a limb first, or a row in the timeline");
                    let tools = [
                        tool("pointer", "Limbs", "", Some(!face), None),
                        tool("smile", "Face", "", Some(face), faceless),
                        None,
                        tool("diamond", name, "", key.filter(|k| *k), keyless),
                    ];
                    match self.tab.stage.rail(ui, sky, &tools) {
                        Some(0) if face => self.tab.hand.chosen = None,
                        Some(1) => self.tab.hand.chosen = (!face).then_some(Pick::Face),
                        Some(3) => self.tab.hand.turn_key(at, document),
                        _ => {}
                    }
                }
                _ => {}
            }
            // What an agent draws just now is seen on the stage first, and a hand that drags needs all of the time.
            self.tab.ready = if !self.tab.stage.shows.moves {
                self.tab.moves.hide();
                true
            } else if self.tab.show.busy() || document.in_gesture() {
                true
            } else {
                let zoom = ctx.pixels_per_point();
                self.tab.moves.paint(&self.painter, shown, zoom)
            };
            if !self.tab.ready {
                ctx.request_repaint();
            }
            let moves = match self.tab.mode {
                Mode::Try | Mode::Draw => false,
                Mode::Watch | Mode::Pose => self.tab.play.playing,
                Mode::Joints => self.tab.bench.swings(time),
            };
            if moves {
                ctx.request_repaint();
            }
        } else {
            self.tab.ready = true;
        }
        if let (Mode::Watch, Some(document), Some(shown)) =
            (self.tab.mode, &self.tab.document, &self.tab.shown)
        {
            let clip = &shown.finished.character.clips[self.tab.play.clip].name;
            self.tab.add.says(ui, sky, document, clip);
        }
        self.make_first(ui, sky);
        // With no hand on anything a change is complete, and the next one is another step to undo.
        let idle = ctx.memory(|m| m.focused().is_none()) && !ctx.input(|i| i.pointer.any_down());
        if let Some(document) = self.tab.document.as_mut().filter(|_| idle) {
            document.end_gesture();
        }
        let room = self.name_it(ui, sky);
        self.credit(ui, sky, room);
        self.problems(ui, sky);
        if self.tab.document.is_some() {
            self.side(ui, areas.left);
        }
        look::hair_across(
            ui.painter(),
            areas.earth.x_range(),
            areas.earth.top(),
            look::LINE,
        );
        self.right(ui, areas.dock);
        self.top(ui, areas.top);
        if awake {
            // Their letters are made last, but a list or a question lies over them.
            let at = ui.painter().add(egui::Shape::Noop);
            self.point(ui, at);
        }
        self.open_list(ui, whole);
        self.choose_kind(ui, whole);
        self.questions(ui, window);
        self.large(ui, window);
    }
}

/// The text of a drawing in a file: an SVG as it is, and a picture traced into shapes.
fn drawing_from(file: &Path) -> Result<String, String> {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    if !attach::is_picture(file) {
        let text = std::fs::read_to_string(file);
        let text = text.map_err(|e| format!("{name} cannot be read: {e}"))?;
        return match bonekit_core::Scene::read(&text, None) {
            Ok(_) => Ok(text),
            Err(why) => Err(format!("{name} cannot be opened: {why}")),
        };
    }
    let bytes = std::fs::read(file).map_err(|e| format!("{name} cannot be read: {e}"))?;
    let picture = image::load_from_memory(&bytes);
    let picture = picture.map_err(|e| format!("{name} cannot be read: {e}"))?;
    // More than this shows nowhere in the shapes, and takes long.
    let most = bonekit_core::MOST_PIXELS as f64;
    let much = f64::from(picture.width()) * f64::from(picture.height());
    let picture = match much > most {
        true => {
            let by = (most / much).sqrt();
            let [w, h] = [picture.width(), picture.height()].map(|n| (f64::from(n) * by) as u32);
            picture.thumbnail(w.max(1), h.max(1))
        }
        false => picture,
    };
    let picture = picture.into_rgba8();
    let pixels = bonekit_core::Pixels {
        size: [picture.width() as usize, picture.height() as usize],
        rgba: picture.as_raw(),
    };
    let traced = bonekit_core::trace(&pixels);
    let traced = traced.map_err(|e| format!("{name} cannot be made into shapes: {e}"))?;
    Ok(traced.plain)
}

/// A name for a folder, from that of any file.
fn plain_name(name: &str) -> String {
    let letter = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let words = name.split(|c| !letter(c)).filter(|w| !w.is_empty());
    let name = words.collect::<Vec<_>>().join("-");
    if name.is_empty() {
        return UNTITLED.into();
    }
    name.chars().take(40).collect()
}

/// Makes the folder of a character that an agent is going to draw, after a picture if there is one. Gives what the agent
/// has to know about it, which goes on after "... is new", and whether it begins as that picture.
fn begin(
    folder: &Path,
    kind: For,
    wish: &str,
    after: Option<&Picture>,
) -> Result<(String, bool), String> {
    let mut why = String::new();
    let after = after.map(Picture::png).transpose()?;
    if let Some((pixels, png)) = after.as_ref().filter(|_| kind == For::Mascot) {
        let size = [pixels.width(), pixels.height()].map(|n| n as usize);
        let pixels = bonekit_core::Pixels {
            size,
            rgba: pixels.as_raw(),
        };
        match bonekit_core::make_from_picture(folder, &pixels, png) {
            Ok(_) => {
                return Ok((", and a mascot: it plays clips, and has no movement of a game. It begins as the picture of the person itself, traced into shapes and still in one part, with no clips yet. The picture lies beside it as picture.png, and the mascot has to look like it. Follow the guide and its topics mascot and picture: cut it into the parts that move, and give it the clips that suit this character. If the words ask for something else than the picture shows, the words count".into(), true));
            }
            Err(e) => why = format!(" ({e})"),
        }
    }
    let near = bonekit_core::Finished::nearest(wish);
    let begin = match kind {
        For::Mascot => bonekit_core::Begin::Mascot,
        For::Component => bonekit_core::Begin::Like(near),
        For::Game => bonekit_core::Begin::Game,
    };
    bonekit_core::make_folder(folder, begin)?;
    let mut about = match kind {
        For::Component => format!(
            ", and a UI component for a web page, kind = \"ui\": a control, an icon or a loader, with no body, no face that is always there and no movement of a game. Its two files are those of the finished \"{}\" ({}), only because that is the nearest one to these words. It need not become that: read bonekit guide ui first, whose table says which states make which control, decide what the words ask for, and give the file the box, the parts, the states and the clips of that, and no others. Draw what was asked for in the place of all that is there, flat and without outlines, with every colour once in <style> at the top of drawing.svg. At rest it is the ordinary thing that everybody knows, and it is somebody for about a second when it is touched. Look at the finished ones with look and \"examples\", then at each state and clip of yours, at rest and in the middle",
            near.name, near.what
        ),
        For::Mascot => ", and a mascot: it stands and plays clips, and has no movement of a game. Its two files are still the small figure of bonekit new --mascot, whose clips wave, cheer, nod and talk are made for its two arms. Follow the guide and its topic mascot, draw what was asked for in its place, and give it the clips that suit it".to_string(),
        For::Game => ". Its two files are still the small figure of bonekit new, which has every movement. Follow the guide, and draw what was asked for in its place".into(),
    };
    if let Some((_, png)) = after {
        let file = folder.join(bonekit_core::PICTURE);
        std::fs::write(&file, png).map_err(|e| format!("{}: {e}", acp::shown(&file)))?;
        about += &format!(
            ". The picture of the person lies in the folder as picture.png and decides how the character looks. It has to be drawn by hand{why}: follow the topic picture of the guide too, and hold the two together with look and picture"
        );
    }
    Ok((about, false))
}
