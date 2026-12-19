//! The window: what is open, what is chosen, and where everything stands.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use bonekit_play::Character;
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, Key, KeyboardShortcut, Modifiers, Pos2, Rect, ScrollArea,
    Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};

use crate::agent;
use crate::attach::{self, Attached};
use crate::bench::Bench;
use crate::chat::{Chat, Message};
use crate::chat_panel::{self, Go, View};
use crate::clips::{self, Films};
use crate::document::{Document, Finished};
use crate::earth::{self, Soil};
use crate::film;
use crate::hand::{Hand, Moment, Pick};
use crate::icons::icon;
use crate::joints::Kind;
use crate::look::{
    self, BOLD, BRIGHT, EDGE, FAINT, GAP, GOLD, HEAD, HIT, MEDIUM, PANEL, RAISED, SOFT, TEXT,
};
use crate::paint::{Atlas, Painter};
use crate::playback::{Now, Playback};
use crate::stage::{Backdrop, Place, RULE, Stage};
use crate::start::{self, Pressed, Start};
use crate::tree::{Tree, Wishes};
use crate::{motion, settings};

const TOP: f32 = 44.0;
const STATUS: f32 = 24.0;
/// The title of a panel.
const TITLE: f32 = 30.0;
/// How wide the columns are, in a wide window and in a narrow one.
const LEFT: [f32; 2] = [252.0, 196.0];
const RIGHT: [f32; 2] = [316.0, 264.0];
const NARROW: f32 = 1240.0;
/// What the numbers of the right column need at most, and how much of it they may take. The agent has the rest.
const NUMBERS: [f32; 2] = [352.0, 0.45];

/// The character on the stage, with its colours on the graphics card.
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
    films: Films,
    tree: Tree,
    play: Playback,
    stage: Stage,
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
    /// How much of the middle is the timeline.
    earth: f32,
    /// The list of hints is open.
    hints: bool,
    /// The line that was just copied for an agent.
    copied: Option<String>,
    chat: Chat,
    /// A character that is made as soon as the person has read where the words go: its folder, and the words.
    making: Option<(PathBuf, Message)>,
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
            films: Films::default(),
            tree: Tree::default(),
            play: Playback::default(),
            stage: Stage::on(settings::backdrop()),
            mode: Mode::Watch,
            bench: Bench::default(),
            hand: Hand::default(),
            soil: Soil::default(),
            naming: None,
            wanted: None,
            leaving: None,
            gone: false,
            still: None,
            earth: 0.35,
            hints: false,
            copied: None,
            chat: Chat::default(),
            making: None,
            ready: false,
        };
        if let Some(path) = path {
            app.open(&path, &cc.egui_ctx);
        }
        Ok(app)
    }

    fn open(&mut self, path: &Path, ctx: &egui::Context) {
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
        self.films = Films::default();
        self.tree = Tree::default();
        self.soil = Soil::default();
        self.play = Playback::default();
        self.bench = Bench::default();
        self.hand = Hand::default();
        self.hints = false;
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
            Some(document) => self.ready && !document.busy(),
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

    /// Builds into this folder of a game from now on. The window asks for it with a dialog.
    pub fn set_game(&mut self, folder: Option<PathBuf>) {
        if let Some(document) = &mut self.document {
            document.set_game(folder);
        }
    }

    /// Where everything stands. One dark pixel lies between two areas.
    fn areas(&self, whole: Rect) -> Areas {
        let narrow = usize::from(whole.width() < NARROW);
        // Without a character there are no clips, and a finished file has nothing that could be changed.
        let left = self.document.as_ref().map_or(0.0, |_| LEFT[narrow]);
        let folder = self.document.as_ref().is_some_and(Document::is_folder);
        let right = if folder { RIGHT[narrow] } else { 0.0 };
        let top = whole.with_max_y(whole.top() + TOP);
        let status = whole.with_min_y(whole.bottom() - STATUS);
        let middle = Rect::from_min_max(
            pos2(whole.left() + left, top.bottom() + 1.0),
            pos2(whole.right() - right, status.top() - 1.0),
        );
        let low = match self.document {
            Some(_) => (middle.height() * self.earth).round(),
            None => 0.0,
        };
        let y = middle.bottom() - low;
        let column = middle.y_range();
        Areas {
            top,
            status,
            left: Rect::from_x_y_ranges(whole.left()..=middle.left(), column),
            right: Rect::from_x_y_ranges(middle.right()..=whole.right(), column),
            sky: middle.with_max_y(y),
            earth: middle.with_min_y((y + 1.0).min(middle.bottom())),
        }
    }

    fn sky(&self, whole: Rect) -> Rect {
        let areas = self.areas(whole);
        let rim = |r: Rect| if r.width() > 0.0 { 1.0 } else { 0.0 };
        let sky = areas.sky;
        // The rulers belong to the plain sheet.
        let plain = self.document.is_some() && self.stage.backdrop == Backdrop::Plain;
        let rule = if plain { RULE } else { 0.0 };
        Rect::from_min_max(
            sky.min + vec2(rim(areas.left) + rule, rule),
            sky.max - vec2(rim(areas.right), 0.0),
        )
    }

    fn place(&self, sky: Rect) -> Option<Place> {
        let finished = &self.shown.as_ref()?.finished;
        let left = self.play.left && self.mode == Mode::Watch;
        let mut place = self.stage.place(sky, &finished.character, left);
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
        if self.shown.as_ref().is_none_or(|s| s.version != version) {
            let c = &finished.character;
            let before = self.shown.take().map(|s| s.finished);
            let old = before.map(|b| b.character.clips[self.play.clip].name.clone());
            // A clip may have come or gone.
            match old.and_then(|name| c.clip(&name)) {
                Some(clip) => {
                    self.play.clip = clip;
                    self.play.forget();
                }
                None => self.play.choose(c.clip("idle").unwrap_or(0)),
            }
            self.shown = Some(Shown {
                atlas: self.painter.atlas(c),
                version,
                finished,
            });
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
            return;
        }
        for (key, what) in [
            (Key::B, &mut self.stage.bones),
            (Key::L, &mut self.play.left),
            (Key::M, &mut self.play.moving),
        ] {
            if pressed(key) {
                *what = !*what;
            }
        }
        if pressed(Key::S) {
            self.play.slower();
        }
    }

    /// The bar at the top: which character, the three modes, and what happens to its file.
    fn top(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(r, 0.0, HEAD);
        let y = r.center().y;
        let square = |x: f32| Rect::from_center_size(pos2(x + 14.0, y), vec2(28.0, 28.0));
        let line = |x: f32| p.vline(x, (y - 10.0)..=(y + 10.0), Stroke::new(1.0, EDGE));
        let home = Rect::from_center_size(pos2(r.left() + 21.0, y), vec2(28.0, 28.0));
        let back = look::press(ui, home, "All characters", None);
        look::sign(&p, home.shrink(if back.hovered() { 2.0 } else { 3.0 }));
        look::focus(&p, &back, home, 6.0);
        if back.on_hover_text("All characters").clicked() {
            self.ask_to_close(ui.ctx());
        }
        let mut x = r.left() + 44.0;
        let (name, path, folder) = match &self.document {
            Some(d) => (d.name.clone(), Some(d.path.clone()), d.is_folder()),
            None => ("Bonekit".into(), None, false),
        };
        let end = look::text(
            &p,
            pos2(x, y),
            Align2::LEFT_CENTER,
            &name,
            MEDIUM,
            13.0,
            BRIGHT,
        );
        x = end.right() + 8.0;
        let middle = r.center().x;
        if let Some(path) = &path {
            let home = path.parent().and_then(Path::file_name).unwrap_or_default();
            let file = path.file_name().unwrap_or_default();
            let place = format!("{}/{}", home.to_string_lossy(), file.to_string_lossy());
            // Long names must not reach the three modes.
            let room = (middle - 130.0 - x - 110.0).max(0.0);
            let mut job = LayoutJob::simple_singleline(place, look::font(TEXT, 12.0), FAINT);
            job.wrap = TextWrapping::truncate_at_width(room.min(240.0));
            let text = p.layout_job(job);
            let wide = text.size().x;
            p.galley(pos2(x, y - text.size().y / 2.0), text, FAINT);
            x += wide + 10.0;
        }
        line(x);
        x += 6.0;
        let keys = look::keys("Ctrl+O");
        if look::tool(ui, square(x), "folder-open", "Open", &keys, None).clicked() {
            self.choose_folder(ui.ctx());
        }
        x += 30.0;
        if folder {
            self.steps(ui, &p, [square(x), square(x + 30.0)]);
            self.modes(
                ui,
                Rect::from_center_size(pos2(middle, y), vec2(264.0, 30.0)),
            );
        }
        let mut right = r.right() - 10.0;
        if folder {
            right = self.ways_out(ui, &p, r, right);
            line(right - 6.0);
            right -= 12.0;
        }
        // Only for watching: a character that is posed faces as it was drawn.
        let watch = self.mode == Mode::Watch && self.document.is_some();
        let sky = self.stage.backdrop == Backdrop::Sky;
        let r = square(right - 28.0);
        if look::tool(ui, r, "image", "Sky and grass", "", Some(sky)).clicked() {
            self.stage.backdrop = if sky { Backdrop::Plain } else { Backdrop::Sky };
            settings::set_backdrop(self.stage.backdrop);
        }
        for (i, (picture, name, key, what)) in [
            ("flip-horizontal-2", "Facing left", "L", &mut self.play.left),
            ("bone", "Bones", "B", &mut self.stage.bones),
        ]
        .into_iter()
        .enumerate()
        {
            let r = square(right - 58.0 - 30.0 * i as f32);
            if !watch {
                look::idle_tool(&p, r, picture);
            } else if look::tool(ui, r, picture, name, key, Some(*what)).clicked() {
                *what = !*what;
            }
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

    fn modes(&mut self, ui: &Ui, r: Rect) {
        let p = ui.painter();
        p.rect(
            r,
            8.0,
            look::FIELD,
            Stroke::new(1.0, look::LINE),
            StrokeKind::Inside,
        );
        let modes = [
            ("Watch", Mode::Watch),
            ("Joints", Mode::Joints),
            ("Pose", Mode::Pose),
        ];
        let inner = r.shrink(2.0);
        let wide = inner.width() / 3.0;
        for (i, (name, mode)) in modes.into_iter().enumerate() {
            let at = inner.min + vec2(wide * i as f32, 0.0);
            let cell = Rect::from_min_size(at, vec2(wide, inner.height()));
            let on = self.mode == mode;
            let response = look::press(ui, cell, name, Some(on));
            if on {
                p.rect(
                    cell,
                    6.0,
                    RAISED,
                    Stroke::new(1.0, EDGE),
                    StrokeKind::Inside,
                );
            }
            let color = if on || response.hovered() {
                BRIGHT
            } else {
                SOFT
            };
            let weight = if on { MEDIUM } else { TEXT };
            let at = cell.center() - vec2(6.0, 0.0);
            let end = look::text(p, at, Align2::CENTER_CENTER, name, weight, 12.0, color);
            let at = pos2(end.right() + 7.0, cell.center().y);
            let number = format!("{}", i + 1);
            look::text(p, at, Align2::LEFT_CENTER, &number, TEXT, 11.0, FAINT);
            look::focus(p, &response, cell, 6.0);
            if response.clicked() {
                match mode {
                    Mode::Pose => self.start_posing(),
                    mode => self.mode = mode,
                }
            }
        }
    }

    /// Save, the line for an agent, and the folder of the game. Gives where they begin.
    fn ways_out(&mut self, ui: &Ui, p: &egui::Painter, bar: Rect, right: f32) -> f32 {
        let y = bar.center().y;
        let narrow = bar.width() < NARROW;
        let place = |right: f32, wide: f32| {
            Rect::from_min_size(pos2(right - wide, y - 14.0), vec2(wide, 28.0))
        };
        let game = self.document.as_ref().and_then(|d| d.game.clone());
        let r = place(right, look::button_width(p, "To the game", true));
        let picture = if game.is_some() { "check" } else { "gamepad-2" };
        let into = look::button(ui, r, Some(picture), "To the game", true);
        let into = into.on_hover_text(match &game {
            Some(g) => format!("Every save builds into {}. Press to stop.", g.display()),
            None => "Choose a folder of your game. Every save builds into it.".into(),
        });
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
        let mut right = r.left() - 8.0;
        let name = "Copy for the agent";
        let keys = look::keys("Ctrl+Shift+C");
        let copy = if narrow {
            let r = place(right, 28.0);
            right = r.left() - 8.0;
            look::tool(ui, r, "clipboard-copy", name, &keys, None)
        } else {
            let r = place(right, look::button_width(p, name, true));
            right = r.left() - 8.0;
            let response = look::button(ui, r, Some("clipboard-copy"), name, false);
            response.on_hover_text(keys)
        };
        if copy.clicked() {
            self.copy_for_agent(ui.ctx());
        }
        let Some(document) = &mut self.document else {
            return right;
        };
        if document.unsaved() {
            let r = place(right, look::button_width(p, "Save", true));
            let save = look::button(ui, r, Some("save"), "Save", false);
            if save.on_hover_text(look::keys("Ctrl+S")).clicked() {
                document.save();
            }
            r.left() - 6.0
        } else {
            let at = pos2(right - 2.0, y);
            let end = look::text(p, at, Align2::RIGHT_CENTER, "Saved", TEXT, 12.0, FAINT);
            icon(p, pos2(end.left() - 12.0, y), "check", 14.0, FAINT);
            end.left() - 22.0
        }
    }

    /// The clips.
    fn side(&mut self, ui: &mut Ui, r: Rect) {
        ui.painter().rect_filled(r, 0.0, PANEL);
        let (Some(shown), Some(document)) = (&self.shown, &self.document) else {
            return;
        };
        let c = &shown.finished.character;
        let title = r.with_max_y(r.top() + TITLE);
        let count = c.clips.len().to_string();
        look::title(ui.painter(), title, None, "Moves", &count);
        if document.is_folder() {
            let place = Rect::from_center_size(
                pos2(title.right() - 17.0, title.center().y),
                vec2(24.0, 24.0),
            );
            if look::tool(ui, place, "plus", "New clip", "", None).clicked() {
                self.naming = Some(String::new());
            }
        }
        let chosen = (self.mode != Mode::Joints).then_some(self.play.clip);
        // The clips above, and the bones below them in what is left.
        let y = (r.top() + r.height() * 0.6).round();
        let list = r.with_min_y(title.bottom()).with_max_y(y);
        if let Some(clip) = self.films.show(ui, list, c, chosen, &document.news) {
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
        self.bones(ui, r.with_min_y(y + 1.0));
    }

    /// The tree of bones. Pressing one takes it in hand: in Joints its joint, otherwise the bone itself in Pose.
    fn bones(&mut self, ui: &mut Ui, r: Rect) {
        let (Some(shown), Some(document)) = (&self.shown, &self.document) else {
            return;
        };
        let c = &shown.finished.character;
        let title = r.with_max_y(r.top() + TITLE);
        ui.painter()
            .hline(r.x_range(), r.top() - 0.5, Stroke::new(1.0, GAP));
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
        let wishes = Wishes {
            chosen: chosen.as_deref(),
            news: &document.news,
            clip: &c.clips[self.play.clip].name,
            takes: document.is_folder(),
        };
        let list = r.with_min_y(title.bottom());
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

    /// The right column: numbers above, and the agent below. While watching there are no numbers.
    fn halves(&self, r: Rect) -> (Rect, Rect) {
        let y = match self.mode {
            Mode::Watch => r.top(),
            _ => r.top() + (r.height() * NUMBERS[1]).min(NUMBERS[0]).round(),
        };
        (r.with_max_y((y - 1.0).max(r.top())), r.with_min_y(y))
    }

    /// The numbers of what is in hand, and below them the chat with the agent.
    fn right(&mut self, ui: &mut Ui, r: Rect) {
        if r.width() < 1.0 {
            return;
        }
        ui.painter().rect_filled(r, 0.0, PANEL);
        let (high, low) = self.halves(r);
        if let (true, Some(shown), Some(document)) =
            (self.mode != Mode::Watch, &self.shown, &mut self.document)
        {
            let y = low.top() - 0.5;
            ui.painter().hline(r.x_range(), y, Stroke::new(1.0, GAP));
            match self.mode {
                Mode::Joints => self.bench.panel(ui, high, document),
                // While it plays there is nothing that a hand could hold.
                _ if self.play.playing => {}
                _ => {
                    let at = moment(&self.play, &shown.finished);
                    let second = self.hand.panel(ui, high, at, document, &self.bench);
                    if let Some(second) = second {
                        self.play.seek(&shown.finished.character, second);
                    }
                }
            }
        }
        self.agent(ui, low);
    }

    fn agent(&mut self, ui: &mut Ui, r: Rect) {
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
            out.push(("film", clip.to_string()));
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
            out.push(("", format!("{second:.2} s")));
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

    /// The bar at the bottom: what `bonekit check` says, and what the last save says.
    fn status(&mut self, ui: &Ui, r: Rect, sky: Rect) {
        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(r, 0.0, HEAD);
        let y = r.center().y;
        let version = format!("bonekit {}", env!("CARGO_PKG_VERSION"));
        let at = pos2(r.right() - 10.0, y);
        let mut end = look::text(&p, at, Align2::RIGHT_CENTER, &version, TEXT, 11.0, FAINT);
        // Where the pointer is in the drawing.
        let pointer = ui
            .input(|i| i.pointer.hover_pos())
            .filter(|at| sky.contains(*at));
        if let Some((at, place)) = pointer.zip(self.place(sky)) {
            let [x, y] = place.back(at).map(|n| look::figure(n, 0));
            let at = end.left_center() - vec2(16.0, 0.0);
            let text = format!("x {x}  y {y}");
            end = look::text(&p, at, Align2::RIGHT_CENTER, &text, TEXT, 11.0, SOFT);
        }
        let Some(document) = &self.document else {
            return;
        };
        let (picture, color) = match document.problems.is_empty() {
            true => ("circle-check", look::GOOD),
            false => ("circle-x", HIT),
        };
        icon(&p, pos2(r.left() + 16.0, y), picture, 12.0, color);
        let mut x = r.left() + 27.0;
        let mut say = |text: &str, color: Color32| {
            let end = look::text(&p, pos2(x, y), Align2::LEFT_CENTER, text, TEXT, 11.0, color);
            x = end.right() + 16.0;
            end
        };
        match document.problems.len() {
            0 => say(&format!("{} is fine", document.name), SOFT),
            1 => say("1 mistake", BRIGHT),
            n => say(&format!("{n} mistakes"), BRIGHT),
        };
        if let Some(shown) = &self.shown {
            let c = &shown.finished.character;
            say(&format!("{} bones", c.parents.len()), SOFT);
            say(&format!("{} moves", c.clips.len()), SOFT);
        }
        let hints = document.hints.as_ref().map(Vec::len);
        match hints.filter(|_| document.problems.is_empty()) {
            None => {}
            Some(0) => {
                say("No hints", SOFT);
            }
            Some(n) => {
                let words = if n == 1 {
                    "1 hint".into()
                } else {
                    format!("{n} hints")
                };
                let end = say(&words, GOLD);
                let place = end.expand2(vec2(6.0, 3.0));
                let response = look::press(ui, place, &words, Some(self.hints));
                look::focus(&p, &response, place, 4.0);
                if response.clicked() {
                    self.hints = !self.hints;
                }
            }
        }
        if let Some(notice) = document.notice.as_ref().filter(|n| *n != "Saved") {
            let room = (end.left() - 16.0 - x).max(0.0);
            let mut job =
                LayoutJob::simple_singleline(notice.clone(), look::font(TEXT, 11.0), BRIGHT);
            job.wrap = TextWrapping::truncate_at_width(room);
            let text = p.layout_job(job);
            p.galley(pos2(x, y - text.size().y / 2.0), text, BRIGHT);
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
                (hints, "Hints".to_string(), about, GOLD)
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
        let wide = (sky.width() - 40.0).min(420.0);
        let lines = list.iter().map(|text| {
            let font = look::font(TEXT, 12.0);
            ui.painter().layout(text.clone(), font, BRIGHT, wide - 32.0)
        });
        let lines: Vec<_> = lines.collect();
        let high: f32 = lines.iter().map(|l| l.size().y + 8.0).sum();
        let room = (sky.height() - 80.0).max(50.0);
        let size = vec2(wide, high.min(room) + 46.0);
        let r = Rect::from_min_size(pos2(sky.right() - 14.0 - wide, sky.top() + 14.0), size);
        ui.interact(
            r,
            ui.scope_id().with("problem card"),
            Sense::click_and_drag(),
        );
        look::float(ui.painter(), r);
        let p = ui.painter().clone();
        icon(&p, r.min + vec2(20.0, 19.0), "triangle-alert", 14.0, color);
        let at = r.min + vec2(34.0, 19.0);
        let end = look::text(&p, at, Align2::LEFT_CENTER, &title, BOLD, 12.0, BRIGHT);
        let at = pos2(end.right() + 8.0, at.y);
        look::text(&p, at, Align2::LEFT_CENTER, about, TEXT, 11.0, FAINT);
        let inner = Rect::from_min_max(r.min + vec2(14.0, 36.0), r.max - vec2(8.0, 8.0));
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
            Rect::from_center_size(pos2(r.right() - 18.0, r.top() + 19.0), vec2(22.0, 22.0));
        if document.problems.is_empty()
            && look::tool(ui, close, "circle-x", "Close", "", None).clicked()
        {
            self.hints = false;
        }
    }

    /// The marks stay while the person goes from clip to clip and from mode to mode, until something is taken in hand.
    fn see_news(&mut self, ctx: &egui::Context, areas: &Areas) {
        let press = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.press_origin()));
        let Some(Some(at)) = press else { return };
        self.copied = None;
        let (numbers, _) = self.halves(areas.right);
        let taken = [areas.sky, areas.earth, numbers]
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
        let taken = shown.is_some_and(|c| c.clip(name).is_some())
            || ["air", "hit", "attack_run"].contains(&&name[..]);
        let text = match first {
            None => "Such as nod, cheer or sit. A game plays it with play(&\"nod\").",
            Some(c) if c.is_ascii_digit() || !word => {
                "Letters, digits and _ only, and no digit in front."
            }
            _ if taken => "There is a clip of this name already.",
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

    /// Where the words go, before the first message to an agent, and the line of a program of the person's own.
    fn about_agents(&mut self, ui: &mut Ui, whole: Rect) {
        let name = self.chat.agent().map(|a| a.name.clone());
        if let Some(name) = name.filter(|_| self.chat.unread.is_some() || self.making.is_some()) {
            let [title, text] = chat_panel::notice(&name);
            match ask(ui, whole, &title, &text, &["Go on", "Not now"]) {
                Some(0) => {
                    self.chat.told();
                    if let Some((folder, words)) = self.making.take() {
                        self.make(&folder, words, ui.ctx());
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
    fn ask_to_make(&mut self, name: &str, text: String, ctx: &egui::Context) {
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
            true => self.make(&folder, words, ctx),
            false => self.making = Some((folder, words)),
        }
    }

    fn make(&mut self, folder: &Path, message: Message, ctx: &egui::Context) {
        if let Err(trouble) = bonekit_core::make_folder(folder) {
            self.start.trouble = Some(trouble);
            return;
        }
        self.start.made();
        self.open(folder, ctx);
        if let Some(document) = &mut self.document {
            let name = &document.name;
            let view = format!(
                "{name} is new. Its two files are still the small figure of bonekit new, which has every movement. Follow the guide, and draw what was asked for in its place"
            );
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
        let r = sky.with_min_y(y - 4.0).with_max_y(y + 5.0);
        let response = ui.interact(r, ui.scope_id().with("surface"), Sense::drag());
        let response = response.on_hover_cursor(CursorIcon::ResizeVertical);
        if response.dragged() {
            let drag = response.drag_delta().y / (whole.height() - TOP - STATUS);
            self.earth = (self.earth - drag).clamp(0.12, 0.7);
        }
    }
}

/// The parts of the window.
struct Areas {
    top: Rect,
    status: Rect,
    left: Rect,
    right: Rect,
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
    look::well(ui.painter(), r);
    let edit = egui::TextEdit::singleline(line)
        .font(look::font(MEDIUM, 13.0))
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
    let font = look::font(TEXT, 12.0);
    let text = ui.painter().layout(text.into(), font, SOFT, 360.0);
    let more = if field.is_some() { 42.0 } else { 0.0 };
    let size = vec2(400.0, 106.0 + text.size().y + more);
    let r = Rect::from_center_size(whole.center(), size);
    look::float(ui.painter(), r);
    let at = r.min + vec2(20.0, 18.0);
    look::text(
        ui.painter(),
        at,
        Align2::LEFT_TOP,
        title,
        BOLD,
        14.0,
        BRIGHT,
    );
    ui.painter().galley(r.min + vec2(20.0, 44.0), text, SOFT);
    let wide = (r.width() - 40.0 - 8.0 * (answers.len() - 1) as f32) / answers.len() as f32;
    let mut button =
        Rect::from_min_size(pos2(r.left() + 20.0, r.bottom() - 46.0), vec2(wide, 30.0));
    if let Some(field) = field {
        let place = pos2(r.left() + 20.0, r.bottom() - 88.0);
        field(ui, Rect::from_min_size(place, vec2(r.width() - 40.0, 30.0)));
    }
    let mut answer = None;
    for (i, name) in answers.iter().enumerate() {
        if look::button(ui, button, None, name, i == 0).clicked() {
            answer = Some(i);
        }
        button = button.translate(vec2(wide + 8.0, 0.0));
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
        self.take_in(&ctx);
        if ctx.input(|i| i.viewport().close_requested()) && self.would_lose() && !self.gone {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.leaving = Some(Leaving::Close);
        }
        self.refresh(&ctx);
        let whole = ui.max_rect();
        ui.painter().rect_filled(whole, 0.0, GAP);
        if self.document.is_none() {
            self.shortcuts(ui);
            self.chat.look();
            match self.start.ui(ui, whole, &self.painter, &mut self.chat) {
                Some(Pressed::Character(path)) => self.open(&path, &ctx),
                Some(Pressed::Ask) => self.choose_folder(&ctx),
                Some(Pressed::Make(name, words)) => self.ask_to_make(&name, words, &ctx),
                None => {}
            }
            self.about_agents(ui, whole);
            self.large(ui, whole);
            return;
        }
        let areas = self.areas(whole);
        let sky = self.sky(whole);
        let earth = areas
            .earth
            .with_min_x(areas.left.right() + 1.0)
            .with_max_x(sky.right());
        self.see_news(&ctx, &areas);
        self.shortcuts(ui);
        self.keys(ui, sky);
        if let Some(shown) = &self.shown {
            let c = &shown.finished.character;
            let (name, about) = match self.mode {
                Mode::Joints => ("as drawn", String::new()),
                _ => {
                    let clip = &c.clips[self.play.clip];
                    (&clip.name[..], format!("{:.2} s", self.play.at(c)))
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
        self.play
            .pass(f64::from(ctx.input(|i| i.stable_dt).min(0.1)));

        let time = ctx.input(|i| i.time);
        // Again, because the hand may have moved the view.
        if let (Some(place), Some(shown), Some(document)) =
            (self.place(sky), &self.shown, &mut self.document)
        {
            let c: &Character = &shown.finished.character;
            let at = moment(&self.play, &shown.finished);
            let (now, way) = match self.mode {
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
            self.stage
                .character(ui, sky, &self.painter, shown, &now, place);
            let clip = (self.mode != Mode::Joints).then(|| (self.play.clip, self.play.at(c)));
            self.stage.boxes(ui, sky, c, place, clip);
            match self.mode {
                Mode::Watch => {
                    if self.stage.bones {
                        self.stage.skeleton(ui, sky, c, &now.pose, place);
                    }
                    let (play, soil) = (&mut self.play, &mut self.soil);
                    earth::show(ui, earth, c, document, play, soil, None, false);
                }
                Mode::Pose => {
                    let chosen = self.hand.channel(c);
                    if posing {
                        self.hand.draw(ui, sky, place, at, &now.pose);
                    }
                    let (play, soil) = (&mut self.play, &mut self.soil);
                    let chosen = chosen.as_deref();
                    let touch = earth::show(ui, earth, c, document, play, soil, chosen, true);
                    let second = touch.and_then(|t| self.hand.touch(t, at, document));
                    if let Some(second) = second {
                        self.play.seek(c, second);
                    }
                }
                Mode::Joints => {
                    self.bench.draw(ui, sky, place);
                    self.bench.list(ui, earth);
                }
            }
            // Over bones and pins, or their lines would hide the names.
            if !document.news.is_empty() {
                match self.mode {
                    Mode::Joints => self.bench.news(ui, sky, place, &document.news),
                    _ => self
                        .stage
                        .news(ui, sky, c, &now.pose, place, &document.news),
                }
            }
            if self.stage.backdrop == Backdrop::Plain {
                self.stage.rulers(ui, sky, place);
            }
            let hits = clip.is_some_and(|(i, _)| {
                let action = c.clips[i].action.as_ref();
                action.is_some_and(|a| a.hit.is_some())
            });
            self.stage.switches(ui, sky, hits, self.mode == Mode::Pose);
            self.stage.zooms(ui, sky, place);
            // The small pictures wait until a drag is over.
            let quiet = !document.in_gesture();
            let zoom = ctx.pixels_per_point();
            self.ready = quiet && self.films.refresh(&self.painter, shown, zoom);
            let moves = match self.mode {
                Mode::Watch | Mode::Pose => self.play.playing,
                Mode::Joints => self.bench.swings(time),
            };
            if moves || !self.ready {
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
        self.right(ui, areas.right);
        self.top(ui, areas.top);
        self.status(ui, areas.status, sky);
        self.questions(ui, whole);
        self.large(ui, whole);
    }
}
