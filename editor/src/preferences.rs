//! The settings, over the whole window: the agent, how the editor looks and moves, the folders that it knows, the keys,
//! and what this program is. This file only shows them and says what was asked for. The app does it.

mod service;

use std::path::{Path, PathBuf};

use eframe::egui::layers::ShapeIdx;
use eframe::egui::{
    self, Align2, Color32, Rect, Role, ScrollArea, Sense, Shape, Ui, UiBuilder, Vec2, WidgetInfo,
    pos2, vec2,
};

use crate::acp;
use crate::agents::{Agent, MAKERS, Maker};
use crate::brands;
use crate::chat::service::{Act, Page as Account};
use crate::chat::{Chat, Phase};
use crate::chat_panel::{spinner, terminal};
use crate::icons::icon;
use crate::look::{
    self, BOLD, BRIGHT, GOOD, HIT, LINE, MEDIUM, MUTED, PAD, PANEL, Pressed, SIZE, SMALL, SOFT,
    TEXT, TITLE, WELL, Weight,
};
use crate::settings::{self, Motion};
use crate::stage;
use crate::start::{SIDE, short};
use crate::{news, report};

/// How wide everything on a page is, at most. In a window with more room it stands in the middle.
const WIDE: f32 = 1600.0;
/// The least width of a column with groups, and what is free between two of them.
const COLUMN: f32 = 440.0;
const BETWEEN: f32 = 24.0;
/// Longer lines are hard to read.
const WORDS: f32 = 560.0;
/// The tile with the sign of an agent.
const SIGN: f32 = 30.0;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Agents,
    Service,
    Editor,
    Files,
    Shortcuts,
    About,
}

const PAGES: [(Page, &str, &str); 6] = [
    (Page::Agents, "Agents", "bot"),
    (Page::Service, "Bonekit AI", "@bonekit"),
    (Page::Editor, "Editor", "sliders-horizontal"),
    (Page::Files, "Files", "folder"),
    (Page::Shortcuts, "Shortcuts", "keyboard"),
    (Page::About, "About", "info"),
];

/// How large everything can be.
const SIZES: [(f32, &str); 4] = [(0.9, "90%"), (1.0, "100%"), (1.1, "110%"), (1.25, "125%")];

pub struct Preferences {
    page: Page,
    /// Where the button of the open list of models stands.
    models: Option<Rect>,
    /// Characters that every save builds into a game.
    games: Vec<(String, String)>,
}

/// How things are now, as far as this file does not know it from somewhere else.
pub struct Now<'a> {
    pub chat: &'a Chat,
    pub folders: Vec<PathBuf>,
    /// The name of the open character.
    pub back: Option<&'a str>,
    pub size: f32,
    pub motion: Motion,
    pub sky: bool,
    pub pointers: bool,
    pub moves: bool,
    pub dock: bool,
    /// Whether this copy can look for a newer version, whether it does so just now, and what came of it.
    pub update: (bool, bool, Option<&'a str>),
    /// The gallery is there for people.
    pub gallery: bool,
}

/// What was asked for.
pub enum Wish {
    Back,
    Report,
    /// Shows what is new, in this version and in those before it.
    News,
    /// The welcome of the first start, once more.
    Welcome,
    Connect(String),
    Check,
    Disconnect,
    Model(String),
    Service(Act),
    NameProgram,
    ForgetProgram,
    Commands(bool),
    ForgetTalks,
    Size(f32),
    Motion(Motion),
    Sky(bool),
    Pointers(bool),
    Moves(bool),
    Dock(bool),
    Updates(bool),
    LookForUpdate,
    Gallery(bool),
    OpenFolder,
    ForgetFolder(PathBuf),
    StopBuilding(PathBuf),
}

impl Preferences {
    pub fn new() -> Preferences {
        Preferences {
            page: Page::Agents,
            models: None,
            games: settings::games(),
        }
    }

    /// Begins with Bonekit AI.
    pub fn of_service() -> Preferences {
        Preferences {
            page: Page::Service,
            ..Preferences::new()
        }
    }

    /// Whether a list is open over the page, which the Escape key closes first.
    pub fn lists(&self) -> bool {
        self.models.is_some()
    }

    /// After a character has got another folder in a game, or none.
    pub fn look_again(&mut self) {
        self.games = settings::games();
    }

    pub fn ui(&mut self, ui: &mut Ui, whole: Rect, now: &Now) -> Option<Wish> {
        if self.page == Page::Service && !now.chat.service_shown() {
            self.page = Page::Agents;
        }
        let wide = SIDE[usize::from(whole.width() < 1240.0)];
        let side = whole.with_max_x(whole.left() + wide);
        let main = whole.with_min_x(side.right());
        ui.painter().rect_filled(side, 0.0, PANEL);
        ui.painter().rect_filled(main, 0.0, WELL);
        let mut wish = self.side(ui, side, now);
        let mut inside = ui.new_child(UiBuilder::new().max_rect(main).id_salt("settings"));
        inside.shrink_clip_rect(main);
        // Each page begins at its top.
        let name = PAGES.iter().find(|p| p.0 == self.page).map(|p| p.1);
        let name = name.unwrap_or_default();
        let area = ScrollArea::vertical().auto_shrink(false).id_salt(name);
        area.show(&mut inside, |ui| {
            let rim = if main.width() > 900.0 { 40.0 } else { 24.0 };
            let top = ui.cursor().top();
            let wide = (main.width() - 2.0 * rim).min(WIDE);
            let left = (main.center().x - wide / 2.0).round();
            let mut column = Column {
                left,
                wide,
                y: top + rim,
                ends: vec![],
                on: 0,
                group: None,
                ui,
            };
            column.title(name);
            let new = match self.page {
                Page::Agents => self.agents(&mut column, now),
                Page::Service => service::page(&mut column, now),
                Page::Editor => editor(&mut column, now),
                Page::Files => self.files(&mut column, now),
                Page::Shortcuts => shortcuts(&mut column),
                Page::About => about(&mut column, now),
            };
            wish = wish.take().or(new);
            let high = column.bottom() - top + rim;
            ui.allocate_space(vec2(main.width(), high));
        });
        if let Some(from) = self.models {
            wish = self.list_models(&mut inside, main, from, now.chat).or(wish);
        }
        wish
    }

    fn side(&mut self, ui: &Ui, r: Rect, now: &Now) -> Option<Wish> {
        let row = |y: f32| {
            let size = vec2(r.width() - 16.0, look::ROW + 2.0);
            Rect::from_min_size(pos2(r.left() + 8.0, y), size)
        };
        let name = match now.back {
            Some(name) => format!("Back to {name}"),
            None => "Start screen".into(),
        };
        let place = row(r.top() + 11.0);
        let back = look::entry(ui, place, "arrow-left", &name, "Esc", false).clicked();
        let p = ui.painter();
        let at = pos2(r.left() + 18.0, r.top() + 72.0);
        look::text(p, at, Align2::LEFT_CENTER, "Settings", MEDIUM, SMALL, MUTED);
        let shown = |p: &(Page, _, _)| p.0 != Page::Service || now.chat.service_shown();
        for (i, (page, name, picture)) in PAGES.into_iter().filter(shown).enumerate() {
            let place = row(r.top() + 90.0 + i as f32 * (look::ROW + 4.0));
            let on = page == self.page;
            if look::entry(ui, place, picture, name, "", on).clicked() {
                self.page = page;
                self.models = None;
            }
        }
        back.then_some(Wish::Back)
    }

    fn agents(&mut self, c: &mut Column, now: &Now) -> Option<Wish> {
        let chat = now.chat;
        let mut wish = None;
        c.lead(
            "An agent is a program with an AI on your computer, on your own account. Bonekit uses the one that is installed here, with the sign-in that it has. There is no key to paste.",
        );
        c.split(2);
        if chat.found.bonekit.is_none() {
            c.group("Something is missing");
            c.row(
                "The program bonekit",
                "It belongs beside this editor and gives an agent its tools. Without it no agent can be connected.",
                HIT,
                0.0,
            );
            c.ends();
        }
        let agents = &chat.found.agents;
        if agents.is_empty() {
            missing(c, chat);
        }
        let used = agents.iter().find(|a| chat.uses(&a.id));
        if let Some(agent) = used {
            c.group("In use");
            wish = self.in_use(c, agent, chat);
            c.ends();
        }
        let others: Vec<&Agent> = agents
            .iter()
            .filter(|a| used.is_none_or(|u| u.id != a.id))
            .collect();
        if !others.is_empty() {
            c.group(match used {
                Some(_) => "Also on this computer",
                None => "On this computer",
            });
            for (i, agent) in others.into_iter().enumerate() {
                // The one button that matters most, while nothing is connected.
                let first = used.is_none() && i == 0;
                let weight = if first { Weight::Solid } else { Weight::Ghost };
                let about = match agent.signed_out {
                    true => "Not signed in. This line in a terminal does it:".into(),
                    false => format!("Ready, at {}", acp::shown(&agent.program)),
                };
                let r = c.agent(agent.sign(), &agent.name, &about, MUTED, 90.0);
                let says = format!("Connect {}", agent.name);
                if c.button(r, "Connect", &says, weight) {
                    wish = Some(Wish::Connect(agent.id.clone()));
                }
                if agent.signed_out {
                    c.command(&agent.sign_in);
                }
            }
            c.ends();
        }
        c.group("What an agent may do");
        let names = ["Refuse", "Ask me"];
        let r = c.row(
            "Commands",
            "When it wants to run a command in a terminal. It can draw and animate without any.",
            MUTED,
            look::choices_width(c.ui.painter(), &names, false),
        );
        let on = usize::from(chat.settings.commands);
        if let Some(i) = look::choices(c.ui, r, &names, &[], &[], on).filter(|i| *i != on) {
            wish = Some(Wish::Commands(i == 1));
        }
        let about = match chat.talks_to_go_on_with() {
            0 => "None is remembered yet".into(),
            1 => {
                "One is remembered, to go on with it. What was said is kept by the agent, not here."
                    .into()
            }
            n => format!(
                "{n} are remembered, to go on with them. What was said is kept by the agent, not here."
            ),
        };
        // Also for those of somebody else: nothing but this removes them.
        let none = chat.settings.talks.is_empty();
        let wide = if none { 0.0 } else { c.wide_of("Forget") };
        let r = c.row("Earlier conversations", &about, MUTED, wide);
        if !none && c.button(r, "Forget", "Forget earlier conversations", Weight::Ghost) {
            wish = Some(Wish::ForgetTalks);
        }
        c.ends();
        c.side(1);
        if !agents.is_empty() {
            missing(c, chat);
        }
        c.group("A program of your own");
        let own = &chat.settings.own;
        let about = match own.is_empty() {
            true => "Any program that speaks the Agent Client Protocol, version 1",
            false => own,
        };
        let title = "Another agent";
        if own.is_empty() {
            let name = "Choose a program";
            let r = c.row(title, about, MUTED, c.wide_of(name));
            if c.button(r, name, name, Weight::Ghost) {
                wish = Some(Wish::NameProgram);
            }
        } else {
            let [change, remove] = ["Change", "Remove"].map(|n| c.wide_of(n));
            let r = c.row(title, about, MUTED, change + 6.0 + remove);
            let left = r.with_max_x(r.left() + change);
            if c.button(left, "Change", "Change the program", Weight::Ghost) {
                wish = Some(Wish::NameProgram);
            }
            let right = r.with_min_x(left.right() + 6.0);
            if c.button(right, "Remove", "Remove the program", Weight::Quiet) {
                wish = Some(Wish::ForgetProgram);
            }
        }
        c.ends();
        wish
    }

    /// The agent that gets the words, how it is, and its model.
    fn in_use(&mut self, c: &mut Column, agent: &Agent, chat: &Chat) -> Option<Wish> {
        let mut wish = None;
        let phase = chat.phase();
        let fault = chat.fault_now().filter(|_| phase == Phase::Off);
        let (says, color) = match (phase, &fault) {
            (Phase::Starts, _) => ("Is starting", SOFT),
            (Phase::Ready, _) => ("Connected, and it answers", GOOD),
            (Phase::Works, _) => ("Connected, and at work", GOOD),
            (Phase::Off, Some((text, _))) => (*text, HIT),
            (Phase::Off, None) if agent.signed_out => {
                ("Not signed in. This line in a terminal does it:", SOFT)
            }
            (Phase::Off, None) => ("Ready, and starts with your first message", MUTED),
        };
        let [check, off] = ["Check", "Disconnect"].map(|n| c.wide_of(n));
        let r = c.agent(agent.sign(), &agent.name, says, color, check + 6.0 + off);
        let left = r.with_max_x(r.left() + check);
        if phase == Phase::Starts {
            spinner(c.ui, left.center());
        } else if phase != Phase::Works && c.button(left, "Check", "Check", Weight::Ghost) {
            wish = Some(Wish::Check);
        }
        let right = r.with_min_x(left.right() + 6.0);
        if c.button(right, "Disconnect", "Disconnect", Weight::Quiet) {
            wish = Some(Wish::Disconnect);
        }
        let out = agent.signed_out && phase == Phase::Off;
        let own = (out && fault.is_none()).then_some(&agent.sign_in[..]);
        let line = fault.and_then(|f| f.1).or(own);
        if let Some(line) = line {
            c.command(line);
        }
        if let Some(models) = chat.models() {
            let name = models.name().to_string();
            let wide = (c.wide_of(&name) + 18.0).min(260.0);
            let r = c.row("Model", "For every new conversation", MUTED, wide);
            let p = c.ui.painter().clone();
            let response = look::press(c.ui, r, &format!("Model: {name}"), None);
            let light = self.models.is_some() || response.hovered();
            p.rect_filled(r, 8.0, if light { look::CHOSEN } else { WELL });
            let words = p.with_clip_rect(r.with_max_x(r.right() - 24.0));
            let at = r.left_center() + vec2(12.0, 0.0);
            look::text(&words, at, Align2::LEFT_CENTER, &name, TEXT, SIZE, BRIGHT);
            let at = r.right_center() - vec2(14.0, 0.0);
            icon(&p, at, "chevron-down", 12.0, MUTED);
            look::focus(&p, &response, r, 6.0);
            if response.clicked() {
                self.models = Some(r);
            }
        }
        let about = acp::shown(&agent.program);
        c.row("Program", &about, MUTED, 0.0);
        if !agent.sign_in.is_empty() && fault.is_none() && line.is_none() {
            let about = format!("In a terminal, with {}", agent.sign_in);
            let r = c.row("Signing in", &about, MUTED, 28.0);
            c.copies(r, &agent.sign_in);
        }
        wish
    }

    fn list_models(&mut self, ui: &mut Ui, r: Rect, from: Rect, chat: &Chat) -> Option<Wish> {
        let Some(models) = chat.models() else {
            self.models = None;
            return None;
        };
        let rows: Vec<_> = models
            .all
            .iter()
            .map(|[value, name]| {
                let picture = if *value == models.now { "check" } else { "" };
                (&name[..], picture, "")
            })
            .collect();
        let pressed = look::list(ui, r, from, &rows, 0)?;
        self.models = None;
        match pressed {
            Pressed::Row(i) => Some(Wish::Model(models.all[i][0].clone())),
            Pressed::Beside => None,
        }
    }

    fn files(&self, c: &mut Column, now: &Now) -> Option<Wish> {
        let mut wish = None;
        c.lead("Bonekit keeps your files where they are. These lists only say where to look.");
        c.split(2);
        c.group("Your folders");
        for folder in &now.folders {
            let wide = c.wide_of("Remove");
            let r = c.row(&short(folder), &acp::shown(folder), MUTED, wide);
            let says = format!("Remove {} from the list", short(folder));
            if c.button(r, "Remove", &says, Weight::Quiet) {
                wish = Some(Wish::ForgetFolder(folder.clone()));
            }
        }
        let name = "Open a folder";
        let title = match now.folders.is_empty() {
            true => "None yet",
            false => "Another one",
        };
        let about = "A folder that holds your characters and UI components";
        let r = c.row(title, about, MUTED, c.wide_of(name));
        if c.button(r, name, name, Weight::Ghost) {
            wish = Some(Wish::OpenFolder);
        }
        c.ends();
        c.side(1);
        c.group("Built with every save");
        for (character, game) in &self.games {
            let path = Path::new(character);
            let name = short(path);
            let r = c.row(&name, &format!("Into {game}"), MUTED, c.wide_of("Stop"));
            if c.button(r, "Stop", &format!("Stop building {name}"), Weight::Ghost) {
                wish = Some(Wish::StopBuilding(path.into()));
            }
        }
        if self.games.is_empty() {
            c.row(
                "None yet",
                "Open a character and press Build for the game. Every save then builds it into your project.",
                MUTED,
                0.0,
            );
        }
        c.ends();
        wish
    }
}

/// The agents that this computer does not have, with how to get them.
fn missing(c: &mut Column, chat: &Chat) {
    let here = |id: &str| chat.found.agents.iter().any(|a| a.id == id);
    let mut missing: Vec<&Maker> = MAKERS.iter().filter(|m| !here(m.id)).collect();
    // First those that the person takes for installed.
    missing.sort_by_key(|m| chat.found.only_app(m.id).is_none());
    if missing.is_empty() {
        return;
    }
    c.group(match chat.found.agents.is_empty() {
        true => "Install one of these",
        false => "Not on this computer",
    });
    for maker in missing {
        if let Some(help) = chat.found.only_app(maker.id) {
            c.absent(maker, help);
            c.command(maker.install);
        } else if maker.install.is_empty() {
            let about = format!("Not installed. Get it from {}", maker.from);
            let r = c.absent(maker, &about);
            c.copies(r, maker.from);
        } else {
            let r = c.absent(maker, maker.install);
            c.copies(r, maker.install);
        }
    }
    c.ends();
    c.note("Bonekit installs none of these. What you install is ready here by itself.");
}

fn editor(c: &mut Column, now: &Now) -> Option<Wish> {
    let mut wish = None;
    c.split(2);
    c.group("Window");
    let (sizes, on) = sizes(now.size);
    let names: Vec<&str> = sizes.iter().map(|s| &s.1[..]).collect();
    let wide = look::choices_width(c.ui.painter(), &names, false);
    let keys = [look::keys("Ctrl+Plus"), look::keys("Ctrl+Minus")].join(" and ");
    let about = format!("Of everything in the window. Also with {keys}");
    let r = c.row("Size", &about, MUTED, wide);
    if let Some(i) = look::choices(c.ui, r, &names, &[], &[], on) {
        wish = Some(Wish::Size(sizes[i].0));
    }
    let all = [Motion::System, Motion::Full, Motion::Less];
    let names = ["As the system", "Full", "Less"];
    let wide = look::choices_width(c.ui.painter(), &names, false);
    let about = "Less keeps characters and pointers from moving by themselves";
    let r = c.row("Motion", about, MUTED, wide);
    let on = all.iter().position(|m| *m == now.motion);
    if let Some(i) = look::choices(c.ui, r, &names, &[], &[], on.unwrap_or(0)) {
        wish = Some(Wish::Motion(all[i]));
    }
    c.ends();
    c.group("Beside an open character or drawing");
    let about = "A small picture beside each move in the list";
    if c.switch("Pictures of moves", about, now.moves) {
        wish = Some(Wish::Moves(!now.moves));
    }
    let about = "Design and Chat, at the right of the window";
    if c.switch("Right column", about, now.dock) {
        wish = Some(Wish::Dock(!now.dock));
    }
    let about = "Pointers show what your agent draws and changes";
    if c.switch("Agent at work", about, now.pointers) {
        wish = Some(Wish::Pointers(!now.pointers));
    }
    c.ends();
    c.side(1);
    c.group("The ground that it stands on");
    let stages = [
        ("Plain", "A light sheet", false),
        ("Sky and grass", "As in a game", true),
    ];
    for (r, (name, about, sky)) in c.tiles("Stage").into_iter().zip(stages) {
        let paint = |p: &egui::Painter, r: Rect| stage::small(p, r, sky);
        if look::tile(c.ui, r, name, about, now.sky == sky, paint).clicked() {
            wish = Some(Wish::Sky(sky));
        }
    }
    c.ends();
    wish
}

/// The sizes to choose from, with the one that the keyboard has made among them, and which one is in use.
pub fn sizes(now: f32) -> (Vec<(f32, String)>, usize) {
    let mut all: Vec<(f32, String)> = SIZES.map(|(size, name)| (size, name.into())).into();
    let same = |s: &(f32, String)| (s.0 - now).abs() < 0.01;
    if !all.iter().any(same) {
        all.push((now, format!("{:.0}%", now * 100.0)));
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    let on = all.iter().position(same).unwrap_or_default();
    (all, on)
}

const NEXT: [&str; 2] = match cfg!(target_os = "macos") {
    true => ["Control+Tab, Cmd+Shift+]", "Control+Shift+Tab, Cmd+Shift+["],
    false => ["Ctrl+Tab", "Ctrl+Shift+Tab"],
};

/// As the guide has them.
pub const KEYS: [(&str, &[(&str, &str)]); 6] = [
    (
        "Everywhere",
        &[
            ("Open a folder", "Ctrl+O"),
            ("Settings", "Ctrl+,"),
            ("Larger and smaller", "Ctrl+Plus, Ctrl+Minus"),
        ],
    ),
    (
        "Tabs",
        &[
            ("The next one", NEXT[0]),
            ("The one before", NEXT[1]),
            (
                "One of the first nine, and 1 is the start screen",
                "Ctrl+1 to 9",
            ),
            ("Close the character or drawing", "Ctrl+W"),
            ("An empty canvas, on the start screen", "N"),
        ],
    ),
    (
        "The character",
        &[
            ("Save", "Ctrl+S"),
            ("Undo", "Ctrl+Z"),
            ("Redo", "Ctrl+Shift+Z"),
            ("Copy what is in view for an agent", "Ctrl+Shift+C"),
            ("Draw, Watch, Joints, Pose", "1, 2, 3, 4"),
            ("For a web page: Draw, Try, and the others", "1 to 5"),
            ("Zoom", "+, −"),
            ("All of it in view", "0"),
        ],
    ),
    (
        "Drawing",
        &[
            ("Select, Rectangle, Ellipse", "V, R, O"),
            ("Line, Polygon", "L, G"),
            ("Points, Pen, Pencil", "A, P, N"),
            ("The points of the shape in hand", "Enter"),
            ("End the line of the pen", "Enter, Esc"),
            ("One unit, and ten", "Arrows, Shift+Arrows"),
            ("Ask your agent for what is chosen", "Ctrl+K"),
            ("Duplicate", "Ctrl+D"),
            ("Group, and take it apart", "Ctrl+G, Ctrl+Shift+G"),
            ("Copy, cut and paste shapes", "Ctrl+C, Ctrl+X, Ctrl+V"),
            ("One step forward or back", "Ctrl+], Ctrl+["),
            ("To the front, to the back", "], ["),
            ("Everything", "Ctrl+A"),
            ("Another name", "F2"),
            ("Move the view", "Space and drag"),
            ("Back: the tool, the group, the shape", "Esc"),
        ],
    ),
    (
        "In Watch and Pose",
        &[
            ("Play and pause", "Space"),
            ("One frame back or on", "Left, Right"),
            ("The move before or after", "Up, Down"),
            ("Bones", "B"),
            ("Slow motion, only in Watch", "S"),
            ("Face left, only in Watch", "L"),
            ("One-shots on the move, only in Watch", "M"),
        ],
    ),
    (
        "Posing",
        &[
            ("To the key before or after", "Shift+Left, Shift+Right"),
            ("Copy and paste keys", "Ctrl+C, Ctrl+V"),
            ("Remove the keys at this second", "Delete"),
            ("Let go", "Esc"),
        ],
    ),
];

fn shortcuts(c: &mut Column) -> Option<Wish> {
    // The long one stands alone, and what belongs together is near.
    let sides = match c.split(3) {
        3 => [0, 0, 0, 1, 2, 2],
        _ => [0, 0, 0, 1, 1, 1],
    };
    for ((title, keys), side) in KEYS.into_iter().zip(sides) {
        c.side(side);
        c.group(title);
        for (what, key) in keys {
            c.keys(what, &look::keys(key));
        }
        c.ends();
    }
    None
}

fn about(c: &mut Column, now: &Now) -> Option<Wish> {
    let mut wish = None;
    c.lead("Characters, mascots and UI that move, for the web and Godot 4.");
    c.split(2);
    c.group("This program");
    c.line("Version", env!("CARGO_PKG_VERSION"));
    c.line("Licence", "MIT or Apache 2.0");
    c.line("Letters and icons", "Inter (OFL), Lucide (ISC)");
    c.line("Marks of agents", "Lobe Icons (MIT)");
    c.line("Example characters", "By mangerik (CC BY 4.0)");
    // In place, because a computer without a net shows them too.
    let id = c.ui.scope_id().with("licences of the fonts");
    let mut open = c.ui.data(|d| d.get_temp(id).unwrap_or(false));
    let name = if open { "Close" } else { "Licences" };
    let fonts: Vec<_> = bonekit_words::FACES.iter().map(|f| f.name).collect();
    let says = format!("{} (OFL)", fonts.join(", "));
    let r = c.row("Fonts for words", &says, MUTED, c.wide_of(name));
    if c.button(r, name, "Licences of the fonts", Weight::Ghost) {
        open = !open;
        c.ui.data_mut(|d| d.insert_temp(id, open));
    }
    let name = "Read it";
    let says = "What this version brought, and the ones before it";
    let r = c.row(news::NAME, says, MUTED, c.wide_of(name));
    let read = c.button(r, name, "Read what is new", Weight::Ghost);
    let name = "See it again";
    let about = "The five steps of the first start, with the characters";
    let r = c.row("Welcome", about, MUTED, c.wide_of(name));
    let again = c.button(r, name, "See the welcome again", Weight::Ghost);
    let says = "On GitHub or by e-mail. You see everything that goes along";
    let r = c.row("Something is wrong?", says, MUTED, c.wide_of(report::NAME));
    let wrong = c.button(r, report::NAME, report::NAME, Weight::Ghost);
    c.ends();
    c.note("The marks and names of agents are trademarks of their owners, shown only to name the agent you connect to.");
    if open {
        c.note(bonekit_words::LICENCES);
    }
    c.side(1);
    c.group("New versions");
    let (can, looks, said) = now.update;
    if can {
        let on = settings::updates();
        let about = "Once a day. A button at the top right says when there is one";
        if c.switch("Look for new versions", about, on) {
            wish = Some(Wish::Updates(!on));
        }
        let name = "Look now";
        let about = if looks {
            "Looking"
        } else {
            said.unwrap_or("At bonekit.com")
        };
        let r = c.row("Is there a new version?", about, MUTED, c.wide_of(name));
        if c.button(r, name, name, Weight::Ghost) {
            wish = Some(Wish::LookForUpdate);
        }
    } else {
        let about = "This copy cannot look for them. They are at bonekit.com";
        c.row("Look for new versions", about, MUTED, 0.0);
    }
    c.ends();
    c.note("Bonekit asks bonekit.com for one small file and says nothing about you or your drawings. As on every page of the web, the server sees the address of your connection. A new version is downloaded from GitHub, only when you press the button.");
    if now.gallery {
        c.group("Gallery");
        let on = settings::gallery();
        let about =
            "Once a day. Without this it asks only when you open the gallery or share a piece";
        if c.switch("Look for new pieces", about, on) {
            wish = Some(Wish::Gallery(!on));
        }
        c.ends();
    }
    c.group("On this computer");
    let bonekit = now.chat.found.bonekit.as_ref();
    match bonekit {
        Some(path) => {
            let path = acp::shown(path);
            let r = c.row("The program bonekit", &path, MUTED, 28.0);
            c.copies(r, &path);
        }
        None => {
            c.row(
                "The program bonekit",
                "Missing. It belongs beside this editor.",
                HIT,
                0.0,
            );
        }
    }
    if let Some(folder) = settings::folder() {
        let folder = acp::shown(&folder);
        let r = c.row("Settings", &folder, MUTED, 28.0);
        c.copies(r, &folder);
    }
    c.ends();
    c.note("With your own agent, Bonekit itself sends nothing of your work: the agent reaches its maker. Bonekit AI goes through Bonekit's server.");
    wish.or(again.then_some(Wish::Welcome))
        .or(wrong.then_some(Wish::Report))
        .or(read.then_some(Wish::News))
}

/// Groups of rows, one below the other, in one column or in several beside each other.
struct Column<'a> {
    ui: &'a mut Ui,
    left: f32,
    wide: f32,
    y: f32,
    /// Where each column ends by now, once there are several, and the one that is written.
    ends: Vec<f32>,
    on: usize,
    /// The ground of the open group, which is painted as soon as its height is known, where it begins, and whether it
    /// has a row already.
    group: Option<(ShapeIdx, f32, bool)>,
}

impl Column<'_> {
    /// From here on as many columns as there is room for, but not more than `most`. Gives how many.
    fn split(&mut self, most: usize) -> usize {
        let room = ((self.wide + BETWEEN) / (COLUMN + BETWEEN)) as usize;
        let count = room.clamp(1, most);
        self.wide = (self.wide - BETWEEN * (count - 1) as f32) / count as f32;
        self.ends = vec![self.y; count];
        count
    }

    /// Goes on in this column. With fewer of them it is the last one, so everything keeps its order in a single one.
    fn side(&mut self, side: usize) {
        let side = side.min(self.ends.len() - 1);
        self.ends[self.on] = self.y;
        self.left += (side as f32 - self.on as f32) * (self.wide + BETWEEN);
        self.y = self.ends[side];
        self.on = side;
    }

    fn bottom(&self) -> f32 {
        self.ends.iter().copied().fold(self.y, f32::max)
    }

    fn title(&mut self, name: &str) {
        let at = pos2(self.left, self.y + 12.0);
        let p = self.ui.painter();
        look::text(p, at, Align2::LEFT_CENTER, name, BOLD, TITLE, BRIGHT);
        self.y += 34.0;
    }

    /// Words over the whole width.
    fn words(&mut self, says: &str, color: Color32) {
        let font = look::font(TEXT, SIZE);
        let wide = self.wide.min(WORDS);
        let text = self.ui.painter().layout(says.into(), font, color, wide);
        let r = Rect::from_min_size(pos2(self.left, self.y), text.size());
        self.ui.painter().galley(r.min, text, color);
        self.heard(r, says);
        self.y = r.bottom();
    }

    /// What a page is about, below its title.
    fn lead(&mut self, says: &str) {
        self.words(says, SOFT);
        self.y += 4.0;
    }

    /// A few words below a group.
    fn note(&mut self, says: &str) {
        self.y += 10.0;
        self.words(says, MUTED);
    }

    /// For who does not see it.
    fn heard(&self, r: Rect, says: &str) {
        let id = self.ui.scope_id().with(("words", says, r.top() as i32));
        let response = self.ui.interact(r, id, Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, says));
    }

    fn group(&mut self, title: &str) {
        let at = pos2(self.left, self.y + 26.0);
        let p = self.ui.painter();
        look::text(p, at, Align2::LEFT_CENTER, title, MEDIUM, SIZE, SOFT);
        self.y += 42.0;
        self.group = Some((p.add(Shape::Noop), self.y, false));
    }

    fn ends(&mut self) {
        if let Some((at, top, _)) = self.group.take() {
            let size = vec2(self.wide, self.y - top);
            let r = Rect::from_min_size(pos2(self.left, top), size);
            self.ui.painter().set(at, look::card(r));
        }
    }

    /// The next row of the group, with a line above it if it is not the first.
    fn next(&mut self, high: f32) -> Rect {
        let r = Rect::from_min_size(pos2(self.left, self.y), vec2(self.wide, high));
        if let Some((_, _, begun)) = &mut self.group {
            if *begun {
                let x = (r.left() + PAD)..=(r.right() - PAD);
                look::hair_across(self.ui.painter(), x, r.top(), LINE);
            }
            *begun = true;
        }
        self.y = r.bottom();
        r
    }

    /// A name with a few words below it. Gives the place at the right for something `wide` px across.
    fn row(&mut self, name: &str, about: &str, color: Color32, wide: f32) -> Rect {
        self.row_after(0.0, name, about, color, wide).1
    }

    /// The same for an agent, behind its sign.
    fn agent(&mut self, sign: &str, name: &str, about: &str, color: Color32, wide: f32) -> Rect {
        let (r, place) = self.row_after(SIGN + 12.0, name, about, color, wide);
        let at = pos2(r.left() + PAD + SIGN / 2.0, r.center().y);
        let tile = Rect::from_center_size(at, Vec2::splat(SIGN));
        brands::tile(self.ui.painter(), tile, sign, true);
        place
    }

    /// The same for one that is not here.
    fn absent(&mut self, maker: &Maker, about: &str) -> Rect {
        let (r, place) = self.row_after(SIGN + 12.0, maker.name, about, MUTED, 28.0);
        let at = pos2(r.left() + PAD + SIGN / 2.0, r.center().y);
        let tile = Rect::from_center_size(at, Vec2::splat(SIGN));
        brands::tile(self.ui.painter(), tile, maker.id, false);
        place
    }

    /// Gives the whole row too. `before` is free at its left.
    fn row_after(
        &mut self,
        before: f32,
        name: &str,
        about: &str,
        color: Color32,
        wide: f32,
    ) -> (Rect, Rect) {
        let free = if wide > 0.0 { wide + 24.0 } else { 0.0 };
        let room = self.wide - 2.0 * PAD - before - free;
        let font = look::font(TEXT, SMALL);
        let path = !about.contains(' ');
        let room = if path { room } else { room.min(WORDS) };
        let mut job = egui::text::LayoutJob::simple(about.into(), font, color, room);
        // A path has no spaces to break at.
        job.wrap.break_anywhere = path;
        let text = self.ui.painter().layout_job(job);
        let r = self.next(text.size().y + 40.0);
        let p = self.ui.painter();
        let left = r.left() + PAD + before;
        let at = pos2(left, r.top() + 19.0);
        look::text(p, at, Align2::LEFT_CENTER, name, MEDIUM, SIZE, BRIGHT);
        p.galley(pos2(left, r.top() + 29.0), text, color);
        self.heard(
            r.with_max_x(r.right() - PAD - free),
            &format!("{name}. {about}"),
        );
        let at = pos2(r.right() - PAD - wide, r.center().y - look::BUTTON / 2.0);
        (r, Rect::from_min_size(at, vec2(wide, look::BUTTON)))
    }

    /// A row with a name over two tiles. Gives their places.
    fn tiles(&mut self, name: &str) -> [Rect; 2] {
        const BETWEEN: f32 = 12.0;
        let wide = (self.wide - 2.0 * PAD - BETWEEN) / 2.0;
        // As a stage is, but neither flat nor larger than what it shows.
        let high = (0.5 * wide).clamp(124.0, 190.0).round();
        let r = self.next(50.0 + high + look::UNDER);
        let at = pos2(r.left() + PAD, r.top() + 24.0);
        let p = self.ui.painter();
        look::text(p, at, Align2::LEFT_CENTER, name, MEDIUM, SIZE, BRIGHT);
        let size = vec2(wide, high + look::UNDER);
        let first = Rect::from_min_size(pos2(r.left() + PAD, r.top() + 42.0), size);
        [first, first.translate(vec2(wide + BETWEEN, 0.0))]
    }

    /// A row of one line that ends with keys.
    fn keys(&mut self, name: &str, keys: &str) {
        let r = self.next(40.0);
        let p = self.ui.painter();
        let at = r.left_center() + vec2(PAD, 0.0);
        look::text(p, at, Align2::LEFT_CENTER, name, TEXT, SIZE, BRIGHT);
        look::keycaps(p, r.right_center() - vec2(PAD, 0.0), keys);
        self.heard(r, &format!("{name}: {keys}"));
    }

    /// A row of one line.
    fn line(&mut self, name: &str, value: &str) {
        let r = self.next(38.0);
        let p = self.ui.painter();
        let at = r.left_center() + vec2(PAD, 0.0);
        look::text(p, at, Align2::LEFT_CENTER, name, TEXT, SIZE, BRIGHT);
        let at = r.right_center() - vec2(PAD, 0.0);
        look::text(p, at, Align2::RIGHT_CENTER, value, TEXT, SIZE, MUTED);
        self.heard(r, &format!("{name}: {value}"));
    }

    /// A name with a few words below it, and a value at the right.
    fn valued(&mut self, name: &str, about: &str, value: &str) {
        let p = self.ui.painter();
        let wide = p.layout_no_wrap(value.into(), look::font(TEXT, SIZE), MUTED);
        let r = self.row(name, about, MUTED, wide.size().x);
        let at = r.right_center();
        look::text(
            self.ui.painter(),
            at,
            Align2::RIGHT_CENTER,
            value,
            TEXT,
            SIZE,
            SOFT,
        );
        self.heard(r, value);
    }

    fn switch(&mut self, name: &str, about: &str, on: bool) -> bool {
        let r = self.row(name, about, MUTED, look::SWITCH.x);
        let r = Rect::from_center_size(r.center(), look::SWITCH);
        look::switch(self.ui, r, name, on)
    }

    fn wide_of(&self, name: &str) -> f32 {
        look::button_width(self.ui.painter(), name, false)
    }

    /// `says` is its whole name, for who does not see beside what it stands.
    fn button(&mut self, r: Rect, name: &str, says: &str, weight: Weight) -> bool {
        // Those of several rows have the same words on them.
        let inside = self
            .ui
            .new_child(UiBuilder::new().max_rect(r).id_salt(says));
        let wide = self.wide_of(name).min(r.width());
        let r = r.with_min_x(r.right() - wide);
        let response = look::button(&inside, r, None, name, weight);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, says));
        response.clicked()
    }

    /// A line for a terminal, below the row before.
    fn command(&mut self, line: &str) {
        let wide = self.wide - 2.0 * PAD;
        let font = look::font(TEXT, SIZE);
        let words = self
            .ui
            .painter()
            .layout(line.into(), font, BRIGHT, wide - 48.0);
        let size = vec2(wide, words.size().y + 14.0);
        let r = Rect::from_min_size(pos2(self.left + PAD, self.y - 2.0), size);
        terminal(self.ui, r, line, words);
        self.y = r.bottom() + PAD;
    }

    /// A button that copies this, at the right end of a row.
    fn copies(&mut self, r: Rect, line: &str) {
        if look::tool(self.ui, r, "copy", &format!("Copy {line}"), "", None).clicked() {
            self.ui.ctx().copy_text(line.into());
        }
    }
}
