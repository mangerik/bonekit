//! The window: what is open, what is chosen, and where everything stands.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bonekit_play::Character;
use eframe::egui::text::{LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, Key, KeyboardShortcut, Modifiers, Pos2, Rect, ScrollArea,
    Sense, Ui, UiBuilder, Vec2, pos2, vec2,
};

use crate::agent;
use crate::attach::{self, Attached};
use crate::bench::Bench;
use crate::chat::{Chat, Message};
use crate::chat_panel::{self, Go, View};
use crate::clips::{self, Moves};
use crate::document::{Document, Finished};
use crate::earth::{self, Soil};
use crate::film;
use crate::hand::{Hand, Moment, Pick};
use crate::icons::icon;
use crate::joints::Kind;
use crate::look::{
    self, BOLD, BRIGHT, HIT, MEDIUM, MUTED, PANEL, Pressed as Listed, SIZE, SOFT, TEXT, Weight,
};
use crate::paint::{Atlas, Painter};
use crate::playback::{Now, Playback};
use crate::pointer;
use crate::preferences::{self, Preferences, Wish};
use crate::show::{Row, Show};
use crate::stage::{Backdrop, Place, RULE, Stage, Tool};
use crate::start::{self, Pressed, Start};
use crate::tree::{Tree, Wishes};
use crate::{motion, settings};

/// The smallest window.
pub const LEAST: Vec2 = vec2(960.0, 600.0);
const TOP: f32 = 44.0;
/// The title of a panel.
const TITLE: f32 = 36.0;
/// How wide the columns are, in a wide window and in a narrow one: the moves and bones, the numbers, and the chat.
const LEFT: [f32; 2] = [240.0, 200.0];
const RIGHT: [f32; 2] = [272.0, 240.0];
const DOCK: [f32; 2] = [348.0, 300.0];
/// In a narrow window the chat stands in the place of the numbers.
const NARROW: f32 = 1240.0;
/// An agent says a moment after it that it has written a file.
const SAYS_IT: Duration = Duration::from_millis(1000);
const MODES: [&str; 3] = ["Watch", "Joints", "Pose"];

/// The character on the stage, with its colours on the graphics card.
#[derive(Clone)]
pub struct Shown {
    pub finished: Arc<Finished>,
    pub atlas: Atlas,
    pub version: u64,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Watch,
    Joints,
    Pose,
}

/// Something that would lose changes, and waits for an answer.
#[derive(Clone)]
enum Leaving {
    Close,
    Open(PathBuf),
    /// To the characters of the folder.
    Back,
}

pub struct App {
    painter: Painter,
    start: Start,
    document: Option<Document>,
    shown: Option<Shown>,
    moves: Moves,
    tree: Tree,
    play: Playback,
    stage: Stage,
    show: Show,
    /// The mode and the clip of the picture before.
    seen: Option<(Mode, String)>,
    /// Since when a change waits for the agent to say that it is its own.
    unsaid: Option<Instant>,
    mode: Mode,
    bench: Bench,
    hand: Hand,
    soil: Soil,
    /// The name of a new clip while it is typed.
    naming: Option<String>,
    /// A clip to choose as soon as it is there.
    wanted: Option<String>,
    leaving: Option<Leaving>,
    /// The answer was to close without saving.
    gone: bool,
    /// Where the drawing lies while one of its points is dragged: its corner and its scale.
    still: Option<(Pos2, Vec2)>,
    /// How much of the height below the bar is the timeline.
    earth: f32,
    /// The list of hints is open.
    hints: bool,
    /// The line that was just copied for an agent.
    copied: Option<String>,
    chat: Chat,
    /// The chat is in view.
    dock: bool,
    /// The list at the name of the character is open, and where that name stands.
    menu: bool,
    crumb: Rect,
    /// A character that is made as soon as the person has read where the words go: its folder, and the words.
    making: Option<(PathBuf, Message, bool)>,
    /// The settings are open, over everything else.
    preferences: Option<Preferences>,
    /// The agent that is connected as soon as the person has read where the words go.
    connecting: Option<String>,
    motion: settings::Motion,
    /// How large everything in the window is, as the window and the settings were last told. The window starts at 1,
    /// so a size that was remembered also sets its smallest size in the first frame.
    size: f32,
    ready: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, path: Option<PathBuf>) -> Result<App, String> {
        let state = cc.wgpu_render_state.as_ref();
        let state = state.ok_or("no graphics driver was found")?;
        look::set_style(&cc.egui_ctx);
        let mut app = App {
            painter: Painter::new(state),
            start: Start::new(&cc.egui_ctx),
            document: None,
            shown: None,
            moves: Moves::default(),
            tree: Tree::default(),
            play: Playback::default(),
            stage: Stage::on(settings::backdrop()),
            show: Show::default(),
            seen: None,
            unsaid: None,
            mode: Mode::Watch,
            bench: Bench::default(),
            hand: Hand::default(),
            soil: Soil::default(),
            naming: None,
            wanted: None,
            leaving: None,
            gone: false,
            still: None,
            earth: 0.339,
            hints: false,
            copied: None,
            chat: Chat::default(),
            dock: settings::dock(),
            menu: false,
            crumb: Rect::NOTHING,
            making: None,
            preferences: None,
            connecting: None,
            motion: settings::motion(),
            size: 1.0,
            ready: false,
        };
        let size = settings::size();
        if size != 1.0 {
            cc.egui_ctx.set_zoom_factor(size);
        }
        app.follow_motion();
        app.stage.shows.moves = settings::moves();
        if let Some(path) = path {
            app.open(&path, &cc.egui_ctx);
        }
        Ok(app)
    }

    /// Whether anything moves by itself follows the settings.
    fn follow_motion(&mut self) {
        self.show.calm = settings::calm();
        self.stage.shows.agent = settings::agent().unwrap_or(!self.show.calm);
    }

    fn open(&mut self, path: &Path, ctx: &egui::Context) {
        self.preferences = None;
        if start::is_home(path) {
            self.start.show(path);
            self.close(ctx);
            return;
        }
        let document = Document::open(path, ctx);
        if document.character.is_some() || document.revision > 0 {
            self.start.remember(&document.path);
        }
        let title = format!("{} - Bonekit", document.name);
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        if !document.is_folder() {
            self.mode = Mode::Watch;
        }
        self.document = Some(document);
        self.shown = None;
        self.moves = Moves::default();
        self.tree = Tree::default();
        self.soil = Soil::default();
        self.play = Playback::default();
        self.bench = Bench::default();
        self.hand = Hand::default();
        self.hints = false;
        self.show.leave();
        self.seen = None;
        self.chat.leave();
        self.stage.fit();
    }

    /// Back to the characters of the folder.
    fn close(&mut self, ctx: &egui::Context) {
        let title = "Bonekit".to_string();
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        self.document = None;
        self.shown = None;
        self.mode = Mode::Watch;
        self.show.leave();
        self.chat.leave();
    }

    /// Whether something would end or be lost by leaving the character.
    fn would_lose(&self) -> bool {
        self.chat.busy() || self.document.as_ref().is_some_and(Document::unsaved)
    }

    fn ask_to_close(&mut self, ctx: &egui::Context) {
        match self.would_lose() {
            true => self.leaving = Some(Leaving::Back),
            false => self.close(ctx),
        }
    }

    /// Opens another character, but not over changes that are not saved.
    fn ask_to_open(&mut self, path: &Path, ctx: &egui::Context) {
        match self.would_lose() {
            true => self.leaving = Some(Leaving::Open(path.to_path_buf())),
            false => self.open(path, ctx),
        }
    }

    /// Whether everything that was asked for is in the picture.
    pub fn settled(&self) -> bool {
        match &self.document {
            Some(document) => self.ready && !document.busy() && !self.show.busy(),
            None => self.start.settled(),
        }
    }

    pub fn document(&self) -> Option<&Document> {
        self.document.as_ref()
    }

    /// The name of the chosen clip and the second in it.
    pub fn playing(&self) -> Option<(&str, f64)> {
        let c = &self.shown.as_ref()?.finished.character;
        Some((&c.clips[self.play.clip].name, self.play.at(c)))
    }

    /// Stops at this second of the clip.
    pub fn seek(&mut self, second: f64) {
        if let Some(shown) = &self.shown {
            self.play.seek(&shown.finished.character, second);
        }
    }

    /// Where a point of character.toml is in the window.
    pub fn spot(&self, joint: &str, window: Rect) -> Option<Pos2> {
        let place = self.place(self.sky(window))?;
        Some(place.at(self.bench.joint(joint)?.at))
    }

    /// The middle of a limb in the window, or a foot.
    pub fn limb(&self, name: &str, window: Rect) -> Option<Pos2> {
        let finished = &self.shown.as_ref()?.finished;
        let at = moment(&self.play, finished);
        self.hand.grip(name, at, self.place(self.sky(window))?)
    }

    /// Looks for agents in these folders only and remembers nothing about them, for tests.
    pub fn look_for_agents_in(&mut self, places: Vec<PathBuf>) {
        self.chat.look_only_in(places);
    }

    /// Why something could not be attached.
    pub fn chat_trouble(&self) -> Option<String> {
        self.chat.trouble.clone()
    }

    /// The seconds between which a film goes along.
    pub fn film_part(&self) -> Option<[f64; 2]> {
        self.chat.film.as_ref().map(|f| f.part)
    }

    /// Whether an agent is at work.
    pub fn agent_works(&self) -> bool {
        self.chat.busy()
    }

    /// The person has read where the words go, as on every day but the first.
    pub fn told_about_agent(&mut self) {
        self.chat.told();
    }

    /// For a film of a run that was recorded, see [`Chat::seconds`].
    pub fn set_agent_seconds(&mut self, seconds: u64) {
        self.chat.seconds = Some(seconds);
    }

    /// Whether a change of the agent is on its way into the picture.
    pub fn agent_shows(&self) -> bool {
        self.show.busy()
    }

    /// The pointers of an agent at work, as the switch in the list does it but without remembering it.
    pub fn show_agent(&mut self, shown: bool) {
        self.stage.shows.agent = shown;
    }

    /// The pointers of the agent in the window, with their tags where these are seen, and what they say.
    pub fn agent_pointers(&self) -> &[(Pos2, Option<Rect>, String)] {
        match self.show.awake() {
            true => &self.show.seen,
            false => &[],
        }
    }

    /// The moves with a small picture in the list, and which picture it is. One that is painted again is another one.
    pub fn pictured(&self) -> BTreeMap<String, egui::TextureId> {
        self.moves.pictures()
    }

    /// Builds into this folder of a game from now on. The window asks for it with a dialog.
    pub fn set_game(&mut self, folder: Option<PathBuf>) {
        if let Some(document) = &mut self.document {
            document.set_game(folder);
        }
    }

    /// Where everything stands. The line between two regions belongs to one of them.
    fn areas(&self, whole: Rect) -> Areas {
        let narrow = usize::from(whole.width() < NARROW);
        // Without a character there are no clips, and a finished file has nothing that could be changed.
        let left = self.document.as_ref().map_or(0.0, |_| LEFT[narrow]);
        let folder = self.document.as_ref().is_some_and(Document::is_folder);
        let dock = if folder && self.dock {
            DOCK[narrow]
        } else {
            0.0
        };
        // While watching there are no numbers.
        let numbers = folder && self.mode != Mode::Watch;
        let right = if numbers && (dock == 0.0 || narrow == 0) {
            RIGHT[narrow]
        } else {
            0.0
        };
        let (top, below) = whole.split_top_bottom_at_y(whole.top() + TOP);
        let (rest, dock) = below.split_left_right_at_x(below.right() - dock);
        // The timeline goes below the three others, so that its names end where the left column ends.
        let low = match self.document {
            Some(_) => (rest.height() * self.earth).round(),
            None => 0.0,
        };
        let (rest, earth) = rest.split_top_bottom_at_y(rest.bottom() - low);
        let (rest, right) = rest.split_left_right_at_x(rest.right() - right);
        let (left, sky) = rest.split_left_right_at_x(rest.left() + left);
        Areas {
            top,
            left,
            right,
            dock,
            sky,
            earth,
        }
    }

    fn sky(&self, whole: Rect) -> Rect {
        let sky = self.areas(whole).sky;
        // The rulers belong to the plain sheet.
        let plain = self.document.is_some() && self.stage.backdrop == Backdrop::Plain;
        let rule = match plain && self.stage.shows.rulers {
            true => RULE,
            false => 0.0,
        };
        Rect::from_min_max(sky.min + vec2(rule, rule), sky.max)
    }

    fn place(&self, sky: Rect) -> Option<Place> {
        let finished = &self.shown.as_ref()?.finished;
        let left = self.play.left && self.mode == Mode::Watch;
        let place = |c: &Character| self.stage.place(sky, c, left);
        let mut place = self.show.place(place(&finished.character), place);
        place.origin = finished.origin;
        if let Some((corner, scale)) = self.still {
            let [x, y] = finished.origin.map(|n| n as f32);
            place.scale = scale;
            place.foot = corner + vec2(x, y) * scale;
        }
        Some(place)
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        self.chat.refresh(ctx);
        let Some(document) = &mut self.document else {
            return;
        };
        document.refresh(ctx);
        self.bench.refresh(document);
        let Some(finished) = document.character.clone() else {
            return;
        };
        let version = document.version;
        let new = self.shown.as_ref().is_none_or(|s| s.version != version);
        // A change of the files may be the agent's, which has not said so yet.
        let open = self.chat.writes() && !self.chat.wrote(&finished.texts);
        let open = open && document.has_news() && self.stage.shows.agent;
        let unsaid = new
            && open
            && self.shown.is_some()
            && self.unsaid.get_or_insert_with(Instant::now).elapsed() < SAYS_IT;
        if new && self.show.busy() {
            // One after the other, or the first one would never be seen.
            self.show.hurry();
        } else if new && unsaid {
            ctx.request_repaint_after(Duration::from_millis(20));
        } else if new {
            self.unsaid = None;
            let c = &finished.character;
            let before = self.shown.take();
            let clips = before.as_ref().map(|s| &s.finished.character.clips);
            let old = clips.map(|c| c[self.play.clip].name.clone());
            // A clip may have come or gone.
            match old.and_then(|name| c.clip(&name)) {
                Some(clip) => {
                    self.play.clip = clip;
                    self.play.forget();
                }
                None => self.play.choose(c.clip("idle").unwrap_or(0)),
            }
            let shown = Shown {
                atlas: self.painter.atlas(c),
                version,
                finished,
            };
            // Only what the agent itself has written is shown as its work.
            let own = self.chat.wrote(&shown.finished.texts) && document.has_news();
            if let Some(before) = before.filter(|_| own && self.stage.shows.agent) {
                self.show.arrive(before, &shown);
            }
            self.shown = Some(shown);
        }
        if let Some(shown) = &self.shown {
            let c = &shown.finished.character;
            if let Some(clip) = self.wanted.as_ref().and_then(|name| c.clip(name)) {
                self.wanted = None;
                self.play.choose(clip);
                self.play
                    .seek(c, (c.clips[clip].length * 50.0).round() / 100.0);
                self.mode = Mode::Pose;
            }
            let current = document.current();
            self.hand.refresh(&shown.finished, version, current);
        }
    }

    /// Tells the show what the agent does, and ends it when the person does something.
    fn watch_agent(&mut self, ctx: &egui::Context, whole: Rect) {
        let areas = self.areas(whole);
        let looked = std::mem::take(&mut self.chat.looked_at);
        let Some(document) = self.document.as_ref().filter(|_| self.stage.shows.agent) else {
            return self.show.stop();
        };
        let clip = self.shown.as_ref().map(|s| {
            let clips = &s.finished.character.clips;
            (self.mode, clips[self.play.clip].name.clone())
        });
        // Another clip or mode is another picture.
        let turned = self.seen.is_some() && clip.is_some() && self.seen != clip;
        self.seen = clip;
        let hands = [areas.sky, areas.earth, areas.left, areas.right];
        let takes = ctx.input(|i| {
            let pressed = i.pointer.any_pressed();
            let at = i.pointer.press_origin().filter(|_| pressed);
            at.is_some_and(|at| hands.iter().any(|r| r.contains(at)))
        });
        let key = |e: &egui::Event| matches!(e, egui::Event::Key { pressed: true, .. });
        let types = ctx.text_edit_focused() || !ctx.input(|i| i.events.iter().any(key));
        let given_up = self.show.busy() && !document.has_news();
        if turned || takes || !types || document.looks_back() || given_up {
            self.show.stop();
        }
        // What it wrote last may still be on its way here.
        let written = self.chat.last_written();
        let here = self.shown.as_ref().map(|s| &s.finished.texts);
        let comes = written.is_some() && written != here && document.problems.is_empty();
        let doing = self.chat.doing();
        let doing = doing.or_else(|| {
            let comes = comes && document.has_news();
            Some((self.chat.agent_name().filter(|_| comes)?, "is done".into()))
        });
        self.show.follow(doing);
        for clip in looked {
            self.show.looked(&clip);
        }
    }

    /// The pointers of the agent, over everything that stands in the window.
    fn point(&mut self, ui: &Ui, whole: Rect, at: egui::layers::ShapeIdx) {
        let Some(shown) = &self.shown else { return };
        let c = &shown.finished.character;
        let places = &mut self.show.places;
        places.rows.clear();
        let clips = self.moves.places.iter();
        let clips = clips.map(|(i, at)| (Row::Clip(c.clips[*i].name.clone()), *at));
        places.rows.extend(clips);
        let bones = self.tree.places.iter();
        let bones = bones.map(|(i, at)| (Row::Bone(c.file.head.bones[*i].name.clone()), *at));
        places.rows.extend(bones);
        match self.mode {
            Mode::Joints => {
                let dots = self.bench.places.iter();
                let dots = dots.map(|(name, at)| (Row::Point(name.clone()), *at));
                places.rows.extend(dots);
                places.layers.clear();
            }
            Mode::Watch | Mode::Pose => places.layers.clone_from(&self.soil.places),
        }
        places.count = self.bench.joints().count();
        places.ruler = self.soil.ruler;
        let p = ui.painter();
        let clip = (self.mode != Mode::Joints).then_some(self.play.clip);
        let wide = |name: Option<&str>, words: &str| pointer::wide(p, name, words);
        self.show.plan(shown, clip, &wide);
        let (shape, seen) = pointer::shapes(p, &self.show.pointers(), whole);
        self.show.seen = seen;
        let under = pointer::ripples(&self.show.ripples());
        p.set(at, egui::Shape::Vec(vec![under, shape]));
        ui.ctx().request_repaint();
    }

    fn choose_folder(&mut self, ctx: &egui::Context) {
        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
            self.ask_to_open(&folder, ctx);
        }
    }

    /// What is dropped on the window or pasted. Pictures and films go along with the next message, everything else is
    /// opened.
    fn take_in(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            let files = i.raw.dropped_files.iter();
            files.map(|f| f.path().to_path_buf()).collect()
        });
        // A finished file has no chat.
        let chat = self.document.as_ref().is_none_or(Document::is_folder);
        let (pictures, others): (Vec<_>, Vec<_>) = dropped
            .into_iter()
            .partition(|p| chat && attach::is_picture(p));
        for path in &pictures {
            self.chat.attach(Attached::file(path, ctx));
        }
        let (films, others): (Vec<_>, Vec<_>) =
            others.into_iter().partition(|p| chat && film::is_film(p));
        for path in &films {
            self.chat.attach_film(path, ctx);
        }
        let taken = !pictures.is_empty() || !films.is_empty();
        if let Some(path) = others.first().filter(|_| !taken) {
            self.ask_to_open(path, ctx);
        }
        if chat && self.chat.agent().is_some() {
            let pasted = ctx.input(|i| {
                let pictures = i.events.iter().filter_map(|e| match e {
                    egui::Event::PasteImage(picture) => Some(picture.clone()),
                    _ => None,
                });
                pictures.collect::<Vec<_>>()
            });
            for picture in pasted {
                self.chat.attach(Attached::pasted(&picture, ctx));
            }
        }
    }

    /// A picture of the chat, over everything else.
    fn large(&mut self, ui: &mut Ui, whole: Rect) {
        let Some(picture) = &self.chat.large else {
            return;
        };
        if attach::large(ui, whole, picture) {
            self.chat.large = None;
        }
    }

    /// The keys that work in every mode.
    fn shortcuts(&mut self, ui: &Ui) {
        let pressed = |modifiers, key| {
            let shortcut = KeyboardShortcut::new(modifiers, key);
            ui.input_mut(|i| i.consume_shortcut(&shortcut))
        };
        if pressed(Modifiers::COMMAND, Key::O) {
            self.choose_folder(ui.ctx());
        }
        if pressed(Modifiers::COMMAND, Key::Comma) {
            self.open_preferences();
        }
        let Some(document) = self.document.as_mut().filter(|d| d.is_folder()) else {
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
            if pressed(Modifiers::COMMAND, Key::Z) {
                document.undo();
            }
        }
        if pressed(Modifiers::COMMAND, Key::S) {
            document.save();
        }
        if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::C) {
            self.copy_for_agent(ui.ctx());
        }
        if ui.ctx().text_edit_focused() {
            return;
        }
        if pressed(Modifiers::NONE, Key::Num1) {
            self.mode = Mode::Watch;
        }
        if pressed(Modifiers::NONE, Key::Num2) {
            self.mode = Mode::Joints;
        }
        if pressed(Modifiers::NONE, Key::Num3) {
            self.start_posing();
        }
    }

    /// What is in view and in hand, as one line that an agent can act on without seeing the window.
    pub fn for_agent(&self) -> Option<String> {
        let document = self.document.as_ref().filter(|d| d.is_folder())?;
        let text = &document.text;
        let mut words = vec![document.name.clone()];
        if self.mode == Mode::Joints {
            words.push(match self.bench.chosen() {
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
        } else {
            let finished = &self.shown.as_ref()?.finished;
            let at = moment(&self.play, finished);
            let section = document.section_of(at.name());
            let second = self.play.at(&finished.character);
            words.push(format!("[{section}] at {second:.2} s"));
            if self.mode == Mode::Watch && self.play.left {
                words.push("facing left".into());
            }
            let chosen = self.hand.words(at).filter(|_| self.mode == Mode::Pose);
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
            ctx.copy_text(line.clone());
            self.copied = Some(line);
        }
    }

    fn start_posing(&mut self) {
        if self.mode != Mode::Pose
            && let Some(shown) = &self.shown
        {
            let c = &shown.finished.character;
            self.play.seek(c, self.play.second(c));
        }
        self.mode = Mode::Pose;
    }

    fn keys(&mut self, ui: &Ui, sky: Rect) {
        if ui.ctx().text_edit_focused() {
            return;
        }
        let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        if pressed(Key::Num0) {
            self.stage.fit();
        }
        for (key, by) in [(Key::Plus, 1.25), (Key::Equals, 1.25), (Key::Minus, 0.8)] {
            if pressed(key) {
                self.stage.zoom(sky, by, sky.center());
            }
        }
        // Space and arrows belong to what has the keyboard, if something has.
        let free = ui.memory(|m| m.focused().is_none());
        if self.mode == Mode::Joints {
            if let Some(document) = self.document.as_mut().filter(|_| free) {
                self.bench.keys(ui, document);
            }
            return;
        }
        let Some(shown) = &self.shown else { return };
        let c = &shown.finished.character;
        if self.mode == Mode::Pose {
            let at = moment(&self.play, &shown.finished);
            if let Some(second) = self.hand.keys(ui, at) {
                self.play.seek(c, second);
            }
            if let Some(document) = self
                .document
                .as_mut()
                .filter(|_| free && !self.play.playing)
            {
                let gone = pressed(Key::Delete) || pressed(Key::Backspace);
                if gone {
                    self.hand.delete(at, document);
                }
                let (copy, paste) = ui.input(|i| {
                    let mut events = i.events.iter();
                    let paste = events.any(|e| matches!(e, egui::Event::Paste(_)));
                    (i.events.contains(&egui::Event::Copy), paste)
                });
                if copy && let Some(text) = self.hand.copy(at, document) {
                    ui.ctx().copy_text(text);
                }
                if paste {
                    self.hand.paste(at, document);
                }
            }
        }
        if free && pressed(Key::Space) {
            self.play.playing = !self.play.playing;
        }
        if free && pressed(Key::ArrowLeft) {
            self.play.nudge(c, -1.0);
        }
        if free && pressed(Key::ArrowRight) {
            self.play.nudge(c, 1.0);
        }
        let order: Vec<usize> = clips::groups(c).into_iter().flat_map(|g| g.1).collect();
        let place = order.iter().position(|i| *i == self.play.clip).unwrap_or(0);
        if free && pressed(Key::ArrowUp) && place > 0 {
            self.play.choose(order[place - 1]);
        }
        if free && pressed(Key::ArrowDown) && place + 1 < order.len() {
            self.play.choose(order[place + 1]);
        }
        if self.mode == Mode::Pose {
            if pressed(Key::B) {
                self.stage.bones[1] = !self.stage.bones[1];
            }
            return;
        }
        for (key, what) in [
            (Key::B, &mut self.stage.bones[0]),
            (Key::L, &mut self.play.left),
            (Key::M, &mut self.play.moving),
        ] {
            if pressed(key) && (key != Key::M || !c.is_mascot()) {
                *what = !*what;
            }
        }
        if pressed(Key::S) {
            self.play.slower();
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
        let back = look::press(ui, home.expand(3.0), "All characters", None);
        look::sign(&p, home);
        look::focus(&p, &back, home.expand(3.0), 8.0);
        let about = format!("All characters\nbonekit {}", env!("CARGO_PKG_VERSION"));
        if back.on_hover_text(about).clicked() {
            self.ask_to_close(ui.ctx());
        }
        let folder = self.document.as_ref().is_some_and(Document::is_folder);
        let wide = look::choices_width(&p, &MODES, false);
        let modes = Rect::from_center_size(r.center(), vec2(wide, 28.0));
        let mut x = self.crumb(ui, &p, pos2(r.left() + 42.0, y), modes.left() - 100.0);
        if folder {
            look::hair_down(&p, x + 12.0, (y - 8.0)..=(y + 8.0), look::EDGE);
            x += 25.0;
            self.steps(ui, &p, [square(x), square(x + 36.0)]);
            let on = match self.mode {
                Mode::Watch => 0,
                Mode::Joints => 1,
                Mode::Pose => 2,
            };
            match look::choices(ui, modes, &MODES, &[], &["1", "2", "3"], on) {
                Some(0) => self.mode = Mode::Watch,
                Some(1) => self.mode = Mode::Joints,
                Some(_) => self.start_posing(),
                None => {}
            }
        }
        let mut right = r.right() - 10.0;
        if folder {
            let name = if self.dock {
                "Hide the agent"
            } else {
                "Show the agent"
            };
            let place = square(right - 28.0);
            if look::tool(ui, place, "panel-right", name, "", Some(self.dock)).clicked() {
                self.dock = !self.dock;
                settings::set_dock(self.dock);
            }
            look::hair_down(&p, right - 41.0, (y - 8.0)..=(y + 8.0), look::EDGE);
            right -= 53.0;
            right = self.ways_out(ui, &p, right, y, r.width() < NARROW);
        }
        self.state(ui, &p, right, modes.right() + 16.0, y);
    }

    /// The name of the character and its folder, with the list of what else can be opened. Gives where it ends.
    fn crumb(&mut self, ui: &Ui, p: &egui::Painter, at: Pos2, most: f32) -> f32 {
        let Some(document) = &self.document else {
            return at.x;
        };
        let path = &document.path;
        let home = path.parent().and_then(Path::file_name).unwrap_or_default();
        let file = path.file_name().unwrap_or_default();
        let place = format!("{}/{}", home.to_string_lossy(), file.to_string_lossy());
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
        if response.on_hover_text(path.display().to_string()).clicked() {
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
            ("All characters", "bone", ""),
            ("Open a folder", "folder-open", &keys[0][..]),
            ("Settings", "settings", &keys[1][..]),
        ];
        let Some(pressed) = look::list(ui, whole, self.crumb, &rows, 2) else {
            return;
        };
        self.menu = false;
        match pressed {
            Listed::Row(0) => self.ask_to_close(ui.ctx()),
            Listed::Row(1) => self.choose_folder(ui.ctx()),
            Listed::Row(_) => self.open_preferences(),
            Listed::Beside => {}
        }
    }

    /// What `bonekit check` says and what the last save says, between `least` and `right`.
    fn state(&mut self, ui: &Ui, p: &egui::Painter, right: f32, least: f32, y: f32) {
        let Some(document) = &self.document else {
            return;
        };
        let hints = document.hints.as_ref().map_or(0, Vec::len);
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
        let (dot, name, says, color) = match (document.problems.len(), notice, hints) {
            (0, Some(notice), _) => (MUTED, notice.clone(), notice.clone(), SOFT),
            (0, None, 0) => {
                let says = format!("No problems{stands}");
                (look::GOOD, says.clone(), says, MUTED)
            }
            (0, None, n) => {
                let name = some(n, "hint");
                (look::GOOD, name.clone(), format!("{name}{stands}"), MUTED)
            }
            (n, _, _) => {
                let name = some(n, "mistake");
                (HIT, name.clone(), name, BRIGHT)
            }
        };
        let mut job = LayoutJob::simple_singleline(says, look::font(TEXT, SIZE), color);
        job.wrap = TextWrapping::truncate_at_width((right - least - 28.0).max(0.0));
        let text = p.layout_job(job);
        if text.size().x < 24.0 {
            return;
        }
        let size = vec2(text.size().x + 28.0, 28.0);
        let r = Rect::from_min_size(pos2(right - size.x, y - 14.0), size);
        let opens = document.problems.is_empty() && notice.is_none() && hints > 0;
        let response = if opens {
            let response = look::press(ui, r, &name, Some(self.hints));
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
        let cut = text.elided;
        p.galley(at, text, color);
        if opens && response.clicked() {
            self.hints = !self.hints;
        }
        if cut {
            response.on_hover_text(name);
        }
    }

    /// Back and on again.
    fn steps(&mut self, ui: &Ui, p: &egui::Painter, places: [Rect; 2]) {
        let Some(document) = &mut self.document else {
            return;
        };
        let [undo, redo] = [look::keys("Ctrl+Z"), look::keys("Ctrl+Shift+Z")];
        if !document.can_undo() {
            look::idle_tool(p, places[0], "undo-2");
        } else if look::tool(ui, places[0], "undo-2", "Undo", &undo, None).clicked() {
            document.undo();
        }
        if !document.can_redo() {
            look::idle_tool(p, places[1], "redo-2");
        } else if look::tool(ui, places[1], "redo-2", "Redo", &redo, None).clicked() {
            document.redo();
        }
    }

    /// Save, the line for an agent, and the folder of the game. Gives where they begin.
    fn ways_out(
        &mut self,
        ui: &Ui,
        p: &egui::Painter,
        mut right: f32,
        y: f32,
        narrow: bool,
    ) -> f32 {
        let mut place = |wide: f32| {
            right -= wide;
            let r = Rect::from_min_size(pos2(right, y - 14.0), vec2(wide, 28.0));
            right -= 8.0;
            r
        };
        let game = self.document.as_ref().and_then(|d| d.game.clone());
        let mascot = self.shown.as_ref();
        let mascot = mascot.is_some_and(|s| s.finished.character.is_mascot());
        let name = match mascot {
            true => "Build for the page",
            false => "Build for the game",
        };
        // With a folder it builds at every save, which a sign says.
        let picture = game.is_some().then_some("check");
        let r = place(look::button_width(p, name, picture.is_some()));
        let into = look::button(ui, r, picture, name, Weight::Solid);
        let into = into.on_hover_text(match &game {
            Some(g) => format!("Every save builds into {}. Press to stop.", g.display()),
            None if mascot => {
                "Choose a folder of your page or game. Every save builds into it.".into()
            }
            None => "Choose a folder of your game. Every save builds into it.".into(),
        });
        let name = "Copy for agent";
        let keys = look::keys("Ctrl+Shift+C");
        let copy = if narrow {
            look::tool(ui, place(28.0), "copy", name, &keys, None)
        } else {
            let r = place(look::button_width(p, name, true));
            let response = look::button(ui, r, Some("copy"), name, Weight::Quiet);
            response.on_hover_text(keys)
        };
        if self.document.as_ref().is_some_and(Document::unsaved) {
            let r = place(look::button_width(p, "Save", false));
            let save = look::button(ui, r, None, "Save", Weight::Ghost);
            if save.on_hover_text(look::keys("Ctrl+S")).clicked()
                && let Some(document) = &mut self.document
            {
                document.save();
            }
        }
        let at = place(9.0).center().x;
        look::hair_down(p, at - 0.5, (y - 8.0)..=(y + 8.0), look::EDGE);
        if copy.clicked() {
            self.copy_for_agent(ui.ctx());
        }
        if into.clicked() {
            match game {
                Some(_) => self.set_game(None),
                None => {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        self.set_game(Some(folder));
                    }
                }
            }
        }
        right
    }

    /// The clips.
    fn side(&mut self, ui: &mut Ui, r: Rect) {
        ui.painter().rect_filled(r, 0.0, PANEL);
        look::hair_down(ui.painter(), r.right() - 1.0, r.y_range(), look::LINE);
        let (Some(shown), Some(document)) = (&self.shown, &self.document) else {
            return;
        };
        let c = &shown.finished.character;
        let title = r.with_max_y(r.top() + TITLE);
        let count = c.clips.len().to_string();
        look::title(ui.painter(), title, None, "Moves", &count);
        if document.is_folder() {
            let place = Rect::from_center_size(
                pos2(title.right() - 23.0, title.center().y),
                vec2(28.0, 28.0),
            );
            if look::tool(ui, place, "plus", "New clip", "", None).clicked() {
                self.naming = Some(String::new());
            }
        }
        let chosen = (self.mode != Mode::Joints).then_some(self.play.clip);
        // The clips above, as many as there is room for, and the bones below them in what is left.
        let most = (r.height() * 0.6).round();
        let y = r.top() + (TITLE + self.moves.high(c) + 2.0).min(most);
        let list = r
            .with_min_y(title.bottom())
            .with_max_y(y - 1.0)
            .with_max_x(r.right() - 1.0);
        let here = document.version == shown.version && document.current();
        let here = here || !document.problems.is_empty();
        let marks = self
            .show
            .awake()
            .then(|| self.show.marks(&document.news, here));
        let news = marks.as_ref().unwrap_or(&document.news);
        if let Some(clip) = self.moves.show(ui, list, c, chosen, news) {
            self.play.choose(clip);
            if self.mode == Mode::Pose {
                // Stands where the clip is easiest to see.
                let second = clips::telling(c, &c.clips[clip]);
                self.play.seek(c, (second * 100.0).round() / 100.0);
            } else {
                self.play.playing = true;
                self.mode = Mode::Watch;
            }
        }
        self.bones(ui, r.with_min_y(y));
    }

    /// The tree of bones. Pressing one takes it in hand: in Joints its joint, otherwise the bone itself in Pose.
    fn bones(&mut self, ui: &mut Ui, r: Rect) {
        let (Some(shown), Some(document)) = (&self.shown, &self.document) else {
            return;
        };
        let c = &shown.finished.character;
        let title = r.with_max_y(r.top() + TITLE);
        look::hair_across(ui.painter(), r.x_range(), r.top() - 1.0, look::LINE);
        let count = c.parents.len().to_string();
        look::title(ui.painter(), title, None, "Bones", &count);
        let chosen = match (self.mode, &self.hand.chosen) {
            (Mode::Joints, _) => self.bench.chosen().map(|j| j.bone.clone()),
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
            .show
            .awake()
            .then(|| self.show.marks(&document.news, here));
        let wishes = Wishes {
            chosen: chosen.as_deref(),
            news: marks.as_ref().unwrap_or(&document.news),
            clip: &c.clips[self.play.clip].name,
            takes: document.is_folder(),
        };
        let list = r.with_min_y(title.bottom()).with_max_x(r.right() - 1.0);
        let Some(bone) = self.tree.ui(ui, list, c, &wishes) else {
            return;
        };
        if self.mode == Mode::Joints {
            return self.bench.choose(bone, ui.input(|i| i.time));
        }
        let i = c.bone(&bone);
        let leg = c
            .legs
            .iter()
            .find(|l| l.bones.iter().any(|b| Some(*b) == i));
        self.hand.chosen = Some(match leg {
            Some(leg) => Pick::Foot(leg.name.clone()),
            None => Pick::Bone(bone),
        });
        self.start_posing();
    }

    /// The numbers of what is in hand. While watching there are none.
    fn right(&mut self, ui: &mut Ui, r: Rect) {
        if r.width() < 1.0 {
            return;
        }
        ui.painter().rect_filled(r, 0.0, PANEL);
        look::hair_down(ui.painter(), r.left(), r.y_range(), look::LINE);
        let r = r.with_min_x(r.left() + 1.0);
        if let (Some(shown), Some(document)) = (&self.shown, &mut self.document) {
            match self.mode {
                Mode::Joints => self.bench.panel(ui, r, document),
                // While it plays there is nothing that a hand could hold.
                Mode::Pose if !self.play.playing => {
                    let at = moment(&self.play, &shown.finished);
                    let second = self.hand.panel(ui, r, at, document, &self.bench);
                    if let Some(second) = second {
                        self.play.seek(&shown.finished.character, second);
                    }
                }
                _ => {}
            }
        }
    }

    /// The chat with the agent.
    fn agent(&mut self, ui: &mut Ui, r: Rect) {
        if r.width() < 1.0 {
            return;
        }
        ui.painter().rect_filled(r, 0.0, look::DOCK);
        look::hair_down(ui.painter(), r.left(), r.y_range(), look::LINE);
        let r = r.with_min_x(r.left() + 1.0);
        let line = self.for_agent();
        let copied = line.is_some() && self.copied == line;
        let signs = self.signs();
        let Some(document) = &mut self.document else {
            return;
        };
        let now = self.shown.as_ref().filter(|_| self.mode != Mode::Joints);
        let now = now.map(|s| {
            let c = &s.finished.character;
            (&c.clips[self.play.clip].name[..], self.play.at(c))
        });
        let view = View {
            signs,
            line,
            now,
            copied,
        };
        if let Some(go) = self.chat.ui(ui, r, &view, document) {
            self.go(go);
        }
    }

    /// What is in view and in hand, as small signs.
    fn signs(&self) -> Vec<(&'static str, String)> {
        let mut out = vec![];
        if self.mode == Mode::Joints {
            let joint = self.bench.chosen().map(|j| j.name.clone());
            out.push(("bone", joint.unwrap_or("as drawn".into())));
        } else if let Some((clip, second)) = self.playing() {
            out.push(("clip", clip.to_string()));
            match self
                .hand
                .chosen
                .as_ref()
                .filter(|_| self.mode == Mode::Pose)
            {
                Some(Pick::Bone(name)) => out.push(("bone", name.clone())),
                Some(Pick::Foot(leg)) => out.push(("footprints", format!("foot {leg}"))),
                Some(Pick::Face) => out.push(("smile", "face".into())),
                None => {}
            }
            out.push(("clock", format!("{second:.2} s")));
        }
        out
    }

    /// To a clip that stands in the chat, and to a second of it.
    fn go(&mut self, (clip, second): Go) {
        let Some(shown) = &self.shown else { return };
        let c = &shown.finished.character;
        let Some(clip) = c.clip(&clip) else { return };
        if self.mode == Mode::Joints {
            self.mode = Mode::Watch;
        }
        self.play.choose(clip);
        match second {
            Some(second) => self.play.seek(c, second),
            None => self.play.playing = self.mode == Mode::Watch,
        }
    }

    /// What is wrong with the files, over the last good picture, or the hints when they are asked for.
    fn problems(&mut self, ui: &mut Ui, sky: Rect) {
        let Some(document) = &self.document else {
            return;
        };
        let hints = document
            .hints
            .as_ref()
            .filter(|h| self.hints && !h.is_empty());
        let (list, title, about, color) = match (document.problems.len(), hints) {
            (0, None) => return,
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
                let about = match self.shown {
                    Some(_) => "the last good result is shown",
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
        if document.problems.is_empty() && look::tool(ui, close, "x", "Close", "", None).clicked() {
            self.hints = false;
        }
    }

    /// The marks stay while the person goes from clip to clip and from mode to mode, until something is taken in hand.
    fn see_news(&mut self, ctx: &egui::Context, areas: &Areas) {
        let press = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.press_origin()));
        let Some(Some(at)) = press else { return };
        self.copied = None;
        let taken = [areas.sky, areas.earth, areas.right]
            .iter()
            .any(|r| r.contains(at));
        if let Some(document) = self.document.as_mut().filter(|_| taken) {
            document.forget_news();
            document.look_back(None);
        }
    }

    /// Asks for the name of a new clip.
    fn name_clip(&mut self, ui: &mut Ui, whole: Rect) {
        let (Some(document), Some(name)) = (&mut self.document, &mut self.naming) else {
            return;
        };
        let shown = self.shown.as_ref().map(|s| &s.finished.character);
        let first = name.chars().next();
        let word = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        let taken =
            shown.is_some_and(|c| c.clip(name).is_some()) || bonekit_core::is_reserved(name);
        let mascot = shown.is_some_and(bonekit_play::Character::is_mascot);
        let text = match first {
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
                self.wanted = Some(name);
            }
            self.naming = None;
        } else if answer == Some(1) || ui.input(|i| i.key_pressed(Key::Escape)) {
            self.naming = None;
        }
    }

    fn open_preferences(&mut self) {
        self.chat.menu = false;
        self.menu = false;
        self.preferences = Some(Preferences::new());
    }

    /// The settings, in the place of everything else.
    fn preferences(&mut self, ui: &mut Ui, whole: Rect) {
        self.chat.look();
        let Some(preferences) = &mut self.preferences else {
            return;
        };
        let now = preferences::Now {
            chat: &self.chat,
            folders: self.start.folders(),
            back: self.document.as_ref().map(|d| &d.name[..]),
            size: ui.ctx().zoom_factor(),
            motion: self.motion,
            sky: self.stage.backdrop == Backdrop::Sky,
            pointers: self.stage.shows.agent,
            moves: self.stage.shows.moves,
            dock: self.dock,
        };
        // What lies over the page has an answer of its own for the Escape key.
        let listed = preferences.lists();
        let wish = preferences.ui(ui, whole, &now);
        let asks = listed || self.connecting.is_some() || self.chat.naming.is_some();
        let escape = !asks && ui.input(|i| i.key_pressed(Key::Escape));
        if let Some(wish) = wish.or(escape.then_some(Wish::Back)) {
            self.grant(wish, ui.ctx());
        }
    }

    /// Does what was asked for in the settings, and remembers it.
    fn grant(&mut self, wish: Wish, ctx: &egui::Context) {
        match wish {
            Wish::Back => {
                self.preferences = None;
                if self.document.is_none() {
                    // It was only asked whether it answers.
                    self.chat.start_anew();
                }
            }
            Wish::Connect(id) => match self.chat.settings.told.contains(&id) {
                true => self.connect(&id, ctx),
                false => self.connecting = Some(id),
            },
            Wish::Check => self.chat.check(self.document.as_ref(), ctx),
            Wish::Disconnect => self.chat.disconnect(),
            Wish::Model(value) => self.chat.choose_model(&value),
            Wish::NameProgram => self.chat.naming = Some(self.chat.settings.own.clone()),
            Wish::ForgetProgram => self.chat.forget_program(),
            Wish::Commands(ask) => self.chat.allow_commands(ask),
            Wish::ForgetTalks => self.chat.remember(|s| s.talks.clear()),
            Wish::Size(size) => ctx.set_zoom_factor(size),
            Wish::Motion(motion) => {
                self.motion = motion;
                settings::set_motion(motion);
                self.follow_motion();
            }
            Wish::Sky(sky) => {
                self.stage.backdrop = if sky { Backdrop::Sky } else { Backdrop::Plain };
                settings::set_backdrop(self.stage.backdrop);
            }
            Wish::Pointers(shown) => {
                self.stage.shows.agent = shown;
                settings::set_agent(shown);
            }
            Wish::Moves(shown) => {
                self.stage.shows.moves = shown;
                settings::set_moves(shown);
            }
            Wish::Dock(shown) => {
                self.dock = shown;
                settings::set_dock(shown);
            }
            Wish::OpenFolder => self.choose_folder(ctx),
            Wish::ForgetFolder(folder) => self.start.forget(&folder),
            Wish::StopBuilding(character) => {
                match &self.document {
                    Some(document) if document.path == character => self.set_game(None),
                    // When it cannot be written it stays in the list, which says so.
                    _ => drop(settings::set_game_of(&character, None)),
                }
                if let Some(preferences) = &mut self.preferences {
                    preferences.look_again();
                }
            }
        }
    }

    /// From now on the words go to this agent. It is started at once, to see whether it answers.
    fn connect(&mut self, id: &str, ctx: &egui::Context) {
        self.chat.choose(id);
        self.chat.told();
        self.chat.check(self.document.as_ref(), ctx);
    }

    /// Where the words go, before the first message to an agent, and the line of a program of the person's own.
    fn about_agents(&mut self, ui: &mut Ui, whole: Rect) {
        if let Some(id) = &self.connecting {
            let agents = &self.chat.found.agents;
            let Some(agent) = agents.iter().find(|a| a.id == *id) else {
                self.connecting = None;
                return;
            };
            let [title, text] = chat_panel::notice(&agent.name);
            let answer = ask(ui, whole, &title, &text, &["Connect", "Not now"]);
            let escape = ui.input(|i| i.key_pressed(Key::Escape));
            if answer == Some(0) {
                let id = id.clone();
                self.connect(&id, ui.ctx());
            }
            if answer.is_some() || escape {
                self.connecting = None;
            }
            return;
        }
        let name = self.chat.agent().map(|a| a.name.clone());
        if let Some(name) = name.filter(|_| self.chat.unread.is_some() || self.making.is_some()) {
            let [title, text] = chat_panel::notice(&name);
            match ask(ui, whole, &title, &text, &["Go on", "Not now"]) {
                Some(0) => {
                    self.chat.told();
                    if let Some((folder, words, mascot)) = self.making.take() {
                        self.make(&folder, words, mascot, ui.ctx());
                    } else if let Some((message, document)) =
                        self.chat.unread.take().zip(self.document.as_mut())
                    {
                        self.chat.send(message, document, ui.ctx());
                    }
                }
                Some(_) => {
                    self.chat.unread = None;
                    self.making = None;
                }
                None => {}
            }
            return;
        }
        let Some(line) = &mut self.chat.naming else {
            return;
        };
        let field = |ui: &mut Ui, r: Rect| line_to_type(ui, r, line, "Program and its arguments");
        let text = "The line that starts it, as in a terminal. It has to speak the Agent Client Protocol, version 1. Put a path with spaces in \"quotes\".";
        let title = "Another agent";
        let answer = ask_with(ui, whole, title, text, &["Use it", "Go back"], Some(field));
        let enter = ui.input(|i| i.key_pressed(Key::Enter));
        if answer == Some(0) || enter {
            let line = self.chat.naming.take().unwrap_or_default();
            self.chat.name_program(&line);
        } else if answer == Some(1) || ui.input(|i| i.key_pressed(Key::Escape)) {
            self.chat.naming = None;
        }
    }

    /// Makes a character from words: a folder as `bonekit new` makes it, and the agent draws over what is in it.
    fn ask_to_make(&mut self, name: &str, text: String, mascot: bool, ctx: &egui::Context) {
        let Some(pictures) = self.chat.pictures() else {
            return;
        };
        let words = Message {
            text,
            view: None,
            pictures,
            film: self.chat.about_film(),
        };
        let home = self.start.folder.clone();
        let Some(home) = home.or_else(|| rfd::FileDialog::new().pick_folder()) else {
            return;
        };
        let folder = home.join(name);
        match self.chat.was_told() {
            true => self.make(&folder, words, mascot, ctx),
            false => self.making = Some((folder, words, mascot)),
        }
    }

    fn make(&mut self, folder: &Path, message: Message, mascot: bool, ctx: &egui::Context) {
        if let Err(trouble) = bonekit_core::make_folder(folder, mascot) {
            self.start.trouble = Some(trouble);
            return;
        }
        self.start.made();
        self.open(folder, ctx);
        if let Some(document) = &mut self.document {
            let name = &document.name;
            let view = match mascot {
                true => format!(
                    "{name} is new, and a mascot: it stands and plays clips, and has no movement of a game. Its two files are still the small figure of bonekit new --mascot, with the clips wave, cheer, nod and talk. Follow the guide and its topic mascot, and draw what was asked for in its place"
                ),
                false => format!(
                    "{name} is new. Its two files are still the small figure of bonekit new, which has every movement. Follow the guide, and draw what was asked for in its place"
                ),
            };
            let view = Some(view);
            self.chat.send(Message { view, ..message }, document, ctx);
        }
    }

    /// Questions that have to be answered before work is lost.
    fn questions(&mut self, ui: &mut Ui, whole: Rect) {
        self.name_clip(ui, whole);
        self.about_agents(ui, whole);
        let Some(document) = &mut self.document else {
            return;
        };
        if document.clash.is_some() {
            let title = "Two versions of character.toml";
            let text = "Another program saved the file while you changed it here. Which one should go on? Undo brings the other one back if you take the file.";
            match ask(ui, whole, title, text, &["Keep mine", "Take the file"]) {
                Some(0) => document.settle_clash(true),
                Some(_) => document.settle_clash(false),
                None => {}
            }
            return;
        }
        let Some(leaving) = self.leaving.clone() else {
            return;
        };
        if let Some((name, _)) = self.chat.at_work() {
            let title = format!("{name} is still at work");
            let text = "It stops when you leave. What it has changed so far stays in the files.";
            match ask(ui, whole, &title, text, &["Stop it", "Go back"]) {
                Some(0) => self.chat.stop_agent(),
                Some(_) => self.leaving = None,
                None => {}
            }
            return;
        }
        let free = if document.unsaved() {
            let title = format!("Save {} first?", document.name);
            let text = "Your changes are not in character.toml yet.";
            let answer = ask(ui, whole, &title, text, &["Save", "Throw away", "Go back"]);
            if answer == Some(0) {
                document.save();
            }
            if answer.is_some() {
                self.leaving = None;
            }
            // A save that failed must not end in a loss.
            match answer {
                Some(0) => !document.unsaved(),
                Some(1) => true,
                _ => false,
            }
        } else {
            self.leaving = None;
            true
        };
        match leaving {
            Leaving::Close if free => {
                self.gone = true;
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Leaving::Open(path) if free => self.open(&path, ui.ctx()),
            Leaving::Back if free => self.close(ui.ctx()),
            _ => {}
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
    /// The numbers.
    right: Rect,
    /// The chat.
    dock: Rect,
    sky: Rect,
    earth: Rect,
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

/// A card in the middle that everything else waits for. Gives the number of the answer.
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
    // Its buttons may have the name of one behind it.
    let mut inside = ui.new_child(UiBuilder::new().max_rect(whole).id_salt("question"));
    let ui = &mut inside;
    ui.interact(whole, ui.scope_id().with("all"), Sense::click_and_drag());
    ui.painter()
        .rect_filled(whole, 0.0, Color32::BLACK.gamma_multiply(0.55));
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
    answer.or((escape && answers.len() > 2).then(|| answers.len() - 1))
}

impl eframe::App for App {
    fn on_exit(&mut self) {
        if let Some(document) = self.document.as_ref().filter(|_| !self.gone) {
            document.keep_changes();
        }
        self.chat.end();
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        look::fit_letters(&ctx);
        self.take_in(&ctx);
        if ctx.input(|i| i.viewport().close_requested()) && self.would_lose() && !self.gone {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.leaving = Some(Leaving::Close);
        }
        // The keyboard changes it too.
        let size = ctx.zoom_factor();
        if size != self.size {
            self.size = size;
            settings::set_size(size);
            // Px of the window hold less when everything in it is larger.
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(LEAST));
        }
        let whole = ui.max_rect();
        self.watch_agent(&ctx, whole);
        self.refresh(&ctx);
        ui.painter().rect_filled(whole, 0.0, PANEL);
        if self.preferences.is_some() {
            self.preferences(ui, whole);
            self.questions(ui, whole);
            return;
        }
        if self.document.is_none() {
            self.shortcuts(ui);
            self.chat.look();
            let (painter, calm) = (&self.painter, self.show.calm);
            match self.start.ui(ui, whole, painter, &mut self.chat, calm) {
                Some(Pressed::Settings) => self.open_preferences(),
                Some(Pressed::Character(path)) => self.open(&path, &ctx),
                Some(Pressed::Ask) => self.choose_folder(&ctx),
                Some(Pressed::Make(name, words, mascot)) => {
                    self.ask_to_make(&name, words, mascot, &ctx);
                }
                None => {}
            }
            self.about_agents(ui, whole);
            self.large(ui, whole);
            return;
        }
        let areas = self.areas(whole);
        let sky = self.sky(whole);
        let earth = areas.earth.with_min_y(areas.earth.top() + 1.0);
        let names = areas.left.right();
        self.see_news(&ctx, &areas);
        self.shortcuts(ui);
        self.keys(ui, sky);
        if let Some(shown) = &self.shown {
            let c = &shown.finished.character;
            let (name, about) = match self.mode {
                Mode::Joints => ("as drawn", String::new()),
                _ => {
                    let clip = &c.clips[self.play.clip];
                    let (now, all) = (self.play.at(c), clip.length);
                    (&clip.name[..], format!("{now:.2} of {all:.2} s"))
                }
            };
            let before = self.document.as_ref().is_some_and(Document::looks_back);
            let about = if before {
                format!("{about}  before the change")
            } else {
                about
            };
            self.stage.back(ui, sky, name, &about);
        } else {
            ui.painter().rect_filled(sky, 0.0, look::WELL);
            ui.painter().rect_filled(earth, 0.0, PANEL);
        }
        let place = self.place(sky);
        // Neither can the character as it was before.
        let back = self.document.as_ref().is_some_and(Document::looks_back);
        let bench = self.mode == Mode::Joints && !back;
        // A character that plays cannot be taken by the hand.
        let posing = self.mode == Mode::Pose && !self.play.playing && !back;
        let held = match (place, &self.shown) {
            (Some(place), _) if bench => self.bench.holds(ui, place),
            (Some(place), Some(shown)) if posing => {
                let at = moment(&self.play, &shown.finished);
                self.hand.holds(ui, at, place)
            }
            _ => false,
        };
        let stage = self.stage.interact(ui, sky, held);
        if let (true, Some(place), Some(document)) = (bench, place, &mut self.document) {
            self.bench.interact(ui, &stage, place, document);
            let [x, y] = place.origin.map(|n| n as f32);
            let corner = place.foot - vec2(x, y) * place.scale;
            self.still = document.in_gesture().then_some((corner, place.scale));
        } else {
            self.still = None;
        }
        if let (true, Some(place), Some(shown), Some(document)) =
            (posing, place, &self.shown, &mut self.document)
        {
            let at = moment(&self.play, &shown.finished);
            self.hand.interact(ui, &stage, place, at, document);
        }
        self.surface(ui, whole, sky);
        let dt = f64::from(ctx.input(|i| i.stable_dt).min(0.1));
        self.play.pass(dt);
        let awake = self.show.awake();
        if awake {
            self.show.pass(dt);
            self.show.places.sky = sky;
            self.show.places.window = whole;
        }
        self.soil.watched = awake;
        let clip = self.playing().map(|p| p.0.to_string()).unwrap_or_default();
        self.soil.coming = self.show.coming(&clip);
        self.soil.fading = self.show.fading(&clip);
        self.bench.follow(self.show.moving());

        let time = ctx.input(|i| i.time);
        // Again, because the hand may have moved the view.
        if let (Some(place), Some(shown), Some(document)) =
            (self.place(sky), &self.shown, &mut self.document)
        {
            let c: &Character = &shown.finished.character;
            let at = moment(&self.play, &shown.finished);
            let (mut now, way) = match self.mode {
                Mode::Pose if posing => {
                    let before = self.hand.before(at).filter(|_| self.stage.shows.before);
                    let shadow = before.map(|t| c.pose(at.clip, t));
                    let pose = self.hand.pose(at);
                    let playing = Some((at.clip, at.second));
                    let now = Now {
                        pose,
                        playing,
                        shadow,
                    };
                    (now, self.play.way(c))
                }
                Mode::Watch | Mode::Pose => (self.play.now(c), self.play.way(c)),
                Mode::Joints => {
                    let pose = self.bench.pose(c, time);
                    let now = Now {
                        pose,
                        playing: None,
                        shadow: None,
                    };
                    (now, 0.0)
                }
            };
            self.stage.ground(ui, sky, way as f32 * place.scale.x);
            self.stage.grid(ui, sky, place);
            let mut pens = vec![];
            let mut drawn = None;
            if awake {
                now.pose = self.show.bend(now.pose);
                if let Some(found) = self.show.paint(shown, &now.pose, now.playing, place) {
                    (drawn, pens) = (Some(found.0), found.1);
                }
            }
            let drawn = self.show.before().zip(drawn);
            self.stage
                .character(ui, sky, &self.painter, shown, &now, place, drawn);
            self.stage.pens(ui, sky, pens);
            // Bones do not lie over parts that are drawn just now.
            let draws = awake && self.show.draws();
            let bare = ctx.animate_bool_with_time(egui::Id::unique("bones"), !draws, 0.3);
            let mut over = ui.new_child(UiBuilder::new().max_rect(sky).id_salt("over"));
            over.set_opacity(bare);
            let over = &over;
            let clip = (self.mode != Mode::Joints).then(|| (self.play.clip, self.play.at(c)));
            self.stage.boxes(ui, sky, c, place, clip);
            match self.mode {
                Mode::Watch => {
                    if self.stage.bones[0] {
                        self.stage.skeleton(over, sky, c, &now.pose, place);
                    }
                    let (play, soil) = (&mut self.play, &mut self.soil);
                    earth::show(ui, earth, names, c, document, play, soil, None, false);
                }
                Mode::Pose => {
                    let chosen = self.hand.channel(c);
                    if posing {
                        let bones = self.stage.bones[1];
                        self.hand.draw(over, sky, place, at, &now.pose, bones);
                    }
                    let (play, soil) = (&mut self.play, &mut self.soil);
                    let chosen = chosen.as_deref();
                    let touch =
                        earth::show(ui, earth, names, c, document, play, soil, chosen, true);
                    let second = touch.and_then(|t| self.hand.touch(t, at, document));
                    if let Some(second) = second {
                        self.play.seek(c, second);
                    }
                }
                Mode::Joints => {
                    self.bench.draw(over, sky, place);
                    self.bench.list(ui, earth, names);
                }
            }
            // Over bones and pins, or their lines would hide the names.
            // While the pointers of the agent are there, they show it.
            let there = ctx.animate_bool_with_time(egui::Id::unique("marks"), !awake, 0.4);
            if !document.news.is_empty() && there > 0.0 && !awake {
                match self.mode {
                    Mode::Joints => self.bench.news(ui, sky, place, &document.news, there),
                    _ => self
                        .stage
                        .news(ui, sky, c, &now.pose, place, &document.news, there),
                }
            }
            if self.stage.backdrop == Backdrop::Plain && self.stage.shows.rulers {
                self.stage.rulers(ui, sky, place);
            }
            let hits = clip.is_some_and(|(i, _)| {
                let action = c.clips[i].action.as_ref();
                action.is_some_and(|a| a.hit.is_some())
            });
            let mode = match self.mode {
                Mode::Watch => Some(0),
                Mode::Pose => Some(1),
                Mode::Joints => None,
            };
            self.stage.switches(ui, sky, hits, mode, c.is_mascot());
            self.stage.zooms(ui, sky, place);
            let keys: &[(&str, &str)] = match self.mode {
                Mode::Watch => &[("Space", "play"), ("S", "slower"), ("L", "turn round")],
                Mode::Pose if posing && self.hand.chosen.is_some() => &[
                    ("Shift ←", "key before"),
                    ("Shift →", "key after"),
                    ("Esc", "let go"),
                ],
                Mode::Pose => &[("Space", "play"), ("←", "frame back"), ("→", "frame on")],
                Mode::Joints => &[("← →", "move by 1"), ("Shift", "by 10"), ("Esc", "let go")],
            };
            self.stage.hints(ui, sky, place, keys);
            let tool = |picture, name, key, on, there| {
                Some(Tool {
                    picture,
                    name,
                    key,
                    on,
                    there,
                })
            };
            match self.mode {
                Mode::Watch => {
                    let clip = &c.clips[self.play.clip];
                    let once = clip.action.as_ref().is_some_and(|a| !a.air);
                    let (left, moving) = (self.play.left, self.play.moving);
                    let tools = [
                        tool("flip-horizontal-2", "Facing left", "L", Some(left), true),
                        tool("footprints", "On the move", "M", Some(moving), once),
                    ];
                    let count = if c.is_mascot() { 1 } else { 2 };
                    match self.stage.rail(ui, sky, &tools[..count]) {
                        Some(0) => self.play.left = !left,
                        Some(_) => self.play.moving = !moving,
                        None => {}
                    }
                }
                Mode::Pose if posing => {
                    let face = self.hand.chosen == Some(Pick::Face);
                    let key = self.hand.has_key(at, document);
                    let name = match key {
                        Some(true) => "Remove key",
                        _ => "Key here",
                    };
                    let has_face = c.file.head.face.is_some();
                    let tools = [
                        tool("pointer", "Limbs", "", Some(!face), true),
                        tool("smile", "Face", "", Some(face), has_face),
                        None,
                        tool("diamond", name, "", key.filter(|k| *k), key.is_some()),
                    ];
                    match self.stage.rail(ui, sky, &tools) {
                        Some(0) if face => self.hand.chosen = None,
                        Some(1) => self.hand.chosen = (!face).then_some(Pick::Face),
                        Some(3) => self.hand.turn_key(at, document),
                        _ => {}
                    }
                }
                _ => {}
            }
            // What an agent draws just now is seen on the stage first, and a hand that drags needs all of the time.
            self.ready = if !self.stage.shows.moves {
                self.moves.hide();
                true
            } else if self.show.busy() || document.in_gesture() {
                true
            } else {
                let zoom = ctx.pixels_per_point();
                self.moves.paint(&self.painter, shown, zoom)
            };
            if !self.ready {
                ctx.request_repaint();
            }
            let moves = match self.mode {
                Mode::Watch | Mode::Pose => self.play.playing,
                Mode::Joints => self.bench.swings(time),
            };
            if moves {
                ctx.request_repaint();
            }
        } else {
            self.ready = true;
        }
        // With no hand on anything a change is complete, and the next one is another step to undo.
        let idle = ctx.memory(|m| m.focused().is_none()) && !ctx.input(|i| i.pointer.any_down());
        if let Some(document) = self.document.as_mut().filter(|_| idle) {
            document.end_gesture();
        }
        self.problems(ui, sky);
        if self.document.is_some() {
            self.side(ui, areas.left);
        }
        look::hair_across(
            ui.painter(),
            areas.earth.x_range(),
            areas.earth.top(),
            look::LINE,
        );
        self.right(ui, areas.right);
        self.agent(ui, areas.dock);
        self.top(ui, areas.top);
        if awake {
            // Their letters are made last, but a list or a question lies over them.
            let at = ui.painter().add(egui::Shape::Noop);
            self.point(ui, whole, at);
        }
        self.open_list(ui, whole);
        self.questions(ui, whole);
        self.large(ui, whole);
    }
}
