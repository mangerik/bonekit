//! The window: what is open, what is chosen, and where everything stands.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use bonekit_play::Character;
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, Key, KeyboardShortcut, Modifiers, Pos2, Rect, ScrollArea,
    Sense, Ui, UiBuilder, Vec2, pos2, vec2,
};

use crate::agent;
use crate::bench::Bench;
use crate::clips::{self, Films, Pressed};
use crate::document::{Document, Finished};
use crate::earth::{self, Editing, Soil};
use crate::hand::{Hand, Moment, Pick};
use crate::joints::Kind;
use crate::look::{self, BLACK, BOLD, DEEP, HIT, INK, MIST, SOIL, TEXT};
use crate::motion;
use crate::paint::{Atlas, Painter};
use crate::playback::{Now, Playback};
use crate::stage::{Place, Stage};

const SIDE: f32 = 196.0;
/// The height of the words at the top of the sky.
const WORDS: f32 = 90.0;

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
}

pub struct App {
    painter: Painter,
    document: Option<Document>,
    shown: Option<Shown>,
    films: Films,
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
    /// How much of the window is earth.
    earth: f32,
    /// The line that was just copied for an agent.
    copied: Option<String>,
    ready: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, path: Option<PathBuf>) -> Result<App, String> {
        let state = cc.wgpu_render_state.as_ref();
        let state = state.ok_or("no graphics driver was found")?;
        look::set_fonts(&cc.egui_ctx);
        let mut app = App {
            painter: Painter::new(state),
            document: None,
            shown: None,
            films: Films::default(),
            play: Playback::default(),
            stage: Stage::default(),
            mode: Mode::Watch,
            bench: Bench::default(),
            hand: Hand::default(),
            soil: Soil::default(),
            naming: None,
            wanted: None,
            leaving: None,
            gone: false,
            still: None,
            earth: 0.34,
            copied: None,
            ready: false,
        };
        if let Some(path) = path {
            app.open(&path, &cc.egui_ctx);
        }
        Ok(app)
    }

    fn open(&mut self, path: &Path, ctx: &egui::Context) {
        let document = Document::open(path, ctx);
        let title = format!("{} - Bonekit", document.name);
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        if !document.is_folder() {
            self.mode = Mode::Watch;
        }
        self.document = Some(document);
        self.shown = None;
        self.films = Films::default();
        self.play = Playback::default();
        self.bench = Bench::default();
        self.hand = Hand::default();
        self.stage.fit();
    }

    /// Opens another character, but not over changes that are not saved.
    fn ask_to_open(&mut self, path: &Path, ctx: &egui::Context) {
        match self.document.as_ref().is_some_and(Document::unsaved) {
            true => self.leaving = Some(Leaving::Open(path.to_path_buf())),
            false => self.open(path, ctx),
        }
    }

    /// Whether everything that was asked for is in the picture.
    pub fn settled(&self) -> bool {
        self.ready && self.document.as_ref().is_none_or(|d| !d.busy())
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

    /// Builds into this folder of a game from now on. The window asks for it with a dialog.
    pub fn set_game(&mut self, folder: Option<PathBuf>) {
        if let Some(document) = &mut self.document {
            document.set_game(folder);
        }
    }

    fn sky(&self, whole: Rect) -> Rect {
        let y = (whole.bottom() - whole.height() * self.earth).round();
        // Without a character there are no clips to show beside the stage.
        let side = if self.document.is_some() { SIDE } else { 0.0 };
        Rect::from_min_max(
            pos2(whole.left() + side, whole.top()),
            pos2(whole.right(), y),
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
        // The longer one first, or it would count as the shorter one.
        if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
            || pressed(Modifiers::COMMAND, Key::Y)
        {
            document.redo();
        }
        if pressed(Modifiers::COMMAND, Key::Z) {
            document.undo();
        }
        if pressed(Modifiers::COMMAND, Key::S) {
            document.save();
        }
        if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::C) {
            self.copy_for_agent(ui.ctx());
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
            self.slower();
        }
    }

    fn slower(&mut self) {
        self.play.speed = match self.play.speed {
            s if s > 0.9 => 0.5,
            s if s > 0.4 => 0.25,
            _ => 1.0,
        };
    }

    /// The words on the sky: what one does here, how the clip plays, and what happens to the file.
    fn words(&mut self, ui: &Ui, sky: Rect) {
        let Some(document) = &mut self.document else {
            return;
        };
        let folder = document.is_folder();
        let mut at = sky.min + vec2(18.0, 14.0);
        if folder {
            let modes = [
                ("Watch", Mode::Watch),
                ("Joints", Mode::Joints),
                ("Pose", Mode::Pose),
            ];
            let mut wanted = None;
            for (name, mode) in modes {
                let on = Some(self.mode == mode);
                let (response, r) = look::word(ui, at, name, 20.0, on);
                if response.clicked() {
                    wanted = Some(mode);
                }
                at.x = r.right() + 6.0;
            }
            let mut right = sky.right() - 18.0;
            let mut word = |name: &str, on| {
                let font = look::font(BLACK, 16.0);
                let wide = ui.painter().layout_no_wrap(name.into(), font, INK).size().x;
                right -= wide + 24.0;
                let at = pos2(right, sky.top() + 16.0);
                look::word(ui, at, name, 16.0, on).0.clicked()
            };
            let unsaved = document.unsaved();
            let save = word(if unsaved { "Save" } else { "Saved" }, Some(unsaved));
            let redo = document.can_redo() && word("Redo", None);
            let undo = document.can_undo() && word("Undo", None);
            let copy = word("Copy for the agent", None);
            if save {
                document.save();
            }
            if redo {
                document.redo();
            }
            if undo {
                document.undo();
            }
            if copy {
                self.copy_for_agent(ui.ctx());
            }
            at = sky.min + vec2(18.0, 58.0);
            match wanted {
                Some(Mode::Pose) => self.start_posing(),
                Some(mode) => self.mode = mode,
                None => {}
            }
        }
        let shown = self.shown.as_ref();
        if self.mode == Mode::Pose
            && shown.is_some_and(|s| s.finished.character.file.head.face.is_some())
        {
            let on = self.hand.chosen == Some(Pick::Face);
            if look::word(ui, at, "Face", 15.0, Some(on)).0.clicked() {
                self.hand.chosen = (!on).then_some(Pick::Face);
            }
        }
        if self.mode == Mode::Watch {
            self.switches(ui, at);
        }
    }

    fn switches(&mut self, ui: &Ui, mut at: Pos2) {
        let once = self.shown.as_ref().is_some_and(|s| {
            let action = &s.finished.character.clips[self.play.clip].action;
            action.as_ref().is_some_and(|a| !a.air)
        });
        let speed = match self.play.speed {
            s if s > 0.9 => "Full speed",
            s if s > 0.4 => "Half speed",
            _ => "Quarter speed",
        };
        let mut word = |name: &str, on: bool| {
            let (response, r) = look::word(ui, at, name, 15.0, Some(on));
            at.x = r.right() + 2.0;
            response.clicked()
        };
        if word("Bones", self.stage.bones) {
            self.stage.bones = !self.stage.bones;
        }
        if word("Facing left", self.play.left) {
            self.play.left = !self.play.left;
        }
        if once && word("On the move", self.play.moving) {
            self.play.moving = !self.play.moving;
        }
        if word(speed, self.play.speed < 0.9) {
            self.slower();
        }
    }

    fn side(&mut self, ui: &mut Ui, r: Rect) {
        let Some(document) = &self.document else {
            return;
        };
        let p = ui.painter();
        look::gradient(p, r, &[(0.0, DEEP), (1.0, INK)]);
        p.rect_filled(r.with_min_x(r.right() - 3.0), 0.0, INK);
        let p = p.with_clip_rect(r.shrink2(vec2(14.0, 0.0)));
        let mut name = document.name.clone();
        if let Some(first) = name.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        let at = r.min + vec2(18.0, 18.0);
        let end = look::text(&p, at, Align2::LEFT_TOP, &name, BLACK, 27.0, Color32::WHITE);
        if document.unsaved() {
            p.circle_filled(end.right_center() + vec2(13.0, 1.0), 5.0, look::PIN);
        }
        let home = document.path.parent().and_then(Path::file_name);
        let home = home.unwrap_or_default().to_string_lossy();
        let file = document.path.file_name().unwrap_or_default();
        let place = format!("{home}/{}", file.to_string_lossy());
        let at = r.min + vec2(18.0, 53.0);
        look::text(&p, at, Align2::LEFT_TOP, &place, TEXT, 13.5, MIST);
        let game = document.game.clone();
        let folder = document.is_folder();
        let at = r.min + vec2(16.0, 80.0);
        let (open, end) = look::quiet_word(ui, at, "Open", None);
        if open.clicked() {
            self.choose_folder(ui.ctx());
        }
        if folder {
            let at = pos2(end.right() + 6.0, at.y);
            let (into, _) = look::quiet_word(ui, at, "To the game", Some(game.is_some()));
            let into = into.on_hover_ui(|ui| {
                ui.label(match &game {
                    Some(g) => format!("Every save builds into {}. Press to stop.", g.display()),
                    None => "Choose a folder of your game. Every save builds into it.".into(),
                });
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
        }
        if let (Some(shown), Some(document)) = (&self.shown, &self.document) {
            let r = r.with_min_y(r.top() + 112.0).with_max_x(r.right() - 3.0);
            let c = &shown.finished.character;
            let chosen = (self.mode != Mode::Joints).then_some(self.play.clip);
            let more = folder.then_some("New clip");
            let pressed = self.films.show(ui, r, c, chosen, &document.news, more);
            if let Some(Pressed::More) = pressed {
                self.naming = Some(String::new());
            }
            if let Some(Pressed::Clip(clip)) = pressed {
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
        }
    }

    /// What is wrong with the files, over the last good picture.
    fn problems(&self, ui: &mut Ui, sky: Rect) {
        let Some(document) = self.document.as_ref().filter(|d| !d.problems.is_empty()) else {
            return;
        };
        let wide = (sky.width() - 56.0).min(430.0);
        let lines = document.problems.iter().map(|text| {
            let font = look::font(TEXT, 15.0);
            ui.painter().layout(text.clone(), font, INK, wide - 44.0)
        });
        let lines: Vec<_> = lines.collect();
        let high: f32 = lines.iter().map(|l| l.size().y + 10.0).sum();
        let room = (sky.height() - 150.0).max(60.0);
        let size = vec2(wide, high.min(room) + 78.0);
        let r = Rect::from_min_size(pos2(sky.right() - 28.0 - wide, sky.top() + 72.0), size);
        look::card(ui.painter(), r);
        let title = match document.problems.len() {
            1 => "One mistake".to_string(),
            n => format!("{n} mistakes"),
        };
        let at = r.min + vec2(22.0, 16.0);
        let end = look::text(ui.painter(), at, Align2::LEFT_TOP, &title, BLACK, 22.0, HIT);
        if self.shown.is_some() {
            let at = end.right_bottom() + vec2(10.0, -4.0);
            let what = "the last good result is shown";
            look::text(
                ui.painter(),
                at,
                Align2::LEFT_BOTTOM,
                what,
                TEXT,
                13.5,
                SOIL,
            );
        }
        let list = Rect::from_min_max(r.min + vec2(22.0, 56.0), r.max - vec2(10.0, 16.0));
        let mut inside = ui.new_child(UiBuilder::new().max_rect(list).id_salt("problems"));
        ScrollArea::vertical()
            .auto_shrink(false)
            .show(&mut inside, |ui| {
                for (line, text) in lines.into_iter().zip(&document.problems) {
                    let size = line.size() + vec2(0.0, 10.0);
                    let (r, response) = ui.allocate_exact_size(size, Sense::hover());
                    let kind = egui::Role::Label;
                    response.widget_info(|| egui::WidgetInfo::labeled(kind, true, text));
                    ui.painter().galley(r.min, line, INK);
                }
            });
    }

    fn welcome(&mut self, ui: &Ui, sky: Rect) {
        let p = ui.painter();
        let middle = sky.center() - vec2(0.0, 40.0);
        let title = "Drop a character here";
        look::text(p, middle, Align2::CENTER_CENTER, title, BLACK, 40.0, INK);
        let what = "a folder with drawing.svg and character.toml, or a .bonekit file";
        let at = middle + vec2(0.0, 40.0);
        look::text(p, at, Align2::CENTER_CENTER, what, TEXT, 17.0, INK);
        let r = Rect::from_center_size(middle + vec2(0.0, 98.0), vec2(196.0, 50.0));
        let response = look::press(ui, r, "Open a folder", None);
        let light = if response.hovered() { 0.25 } else { 0.0 };
        let color = look::PIN.lerp_to_gamma(Color32::WHITE, light);
        let edge = egui::Stroke::new(3.5, INK);
        p.rect(r, 16.0, color, edge, egui::StrokeKind::Inside);
        look::text(
            p,
            r.center(),
            Align2::CENTER_CENTER,
            "Open a folder",
            BOLD,
            19.0,
            INK,
        );
        look::focus(p, &response, r, 16.0);
        if response.clicked() {
            self.choose_folder(ui.ctx());
        }
    }

    /// What the last save says, under the word for it, or what was copied.
    fn notice(&self, ui: &Ui, sky: Rect) {
        let notice = self.document.as_ref().and_then(|d| d.notice.clone());
        let copied = self.copied.as_ref().map(|c| format!("Copied: {c}"));
        if let Some(text) = copied.or(notice.filter(|n| n != "Saved")) {
            let p = ui.painter();
            let mut job = LayoutJob::simple_singleline(text, look::font(TEXT, 14.0), INK);
            job.wrap = TextWrapping::truncate_at_width(sky.width() * 0.62);
            let text = p.layout_job(job);
            let at = pos2(sky.right() - 30.0 - text.size().x, sky.top() + 49.0);
            p.galley(at, text, INK);
        }
    }

    /// Says what somebody else has changed. The marks are for the eye, this is for everybody.
    fn news(&self, ui: &Ui, sky: Rect) {
        let news = self.document.as_ref().map(Document::news_in_words);
        let Some(text) = news.filter(|n| !n.is_empty()) else {
            return;
        };
        let text = format!("Changed by another program: {text}");
        let p = ui.painter();
        let mut job = LayoutJob::simple_singleline(text.clone(), look::font(BOLD, 14.5), INK);
        job.wrap = TextWrapping::truncate_at_width(sky.width() - 80.0);
        let line = p.layout_job(job);
        let at = sky.left_bottom() + vec2(30.0, -44.0);
        let r = Rect::from_min_size(at, line.size() + vec2(34.0, 10.0));
        p.rect_filled(r, 10.0, look::SHEET);
        p.circle_filled(r.left_center() + vec2(14.0, 0.0), 5.5, look::NEWS);
        p.galley(r.min + vec2(26.0, 5.0), line, INK);
        let response = ui.interact(r, ui.scope_id().with("news"), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
    }

    /// The marks stay while the person goes from clip to clip and from mode to mode, until something is taken in hand.
    fn see_news(&mut self, ctx: &egui::Context, sky: Rect) {
        let press = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.press_origin()));
        let Some(Some(at)) = press else { return };
        self.copied = None;
        let words = at.y < sky.top() + WORDS;
        if let Some(document) = self
            .document
            .as_mut()
            .filter(|_| at.x > sky.left() && !words)
        {
            document.forget_news();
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
        let field = |ui: &mut Ui, r: Rect| {
            ui.painter().rect_filled(r, 10.0, look::PALE);
            let edit = egui::TextEdit::singleline(name)
                .font(look::font(BOLD, 18.0))
                .text_color(INK)
                .frame(egui::Frame::NONE)
                .align(egui::Align2::LEFT_CENTER);
            let response = ui.put(r.shrink2(vec2(12.0, 4.0)), edit);
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Name of the clip")
            });
            response.request_focus();
        };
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

    /// Questions that have to be answered before work is lost.
    fn questions(&mut self, ui: &mut Ui, whole: Rect) {
        self.name_clip(ui, whole);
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
        let title = format!("Save {} first?", document.name);
        let text = "Your changes are not in character.toml yet.";
        let answer = ask(ui, whole, &title, text, &["Save", "Throw away", "Go back"]);
        if answer == Some(0) {
            document.save();
        }
        // A save that failed must not end in a loss.
        let free = match answer {
            Some(0) => !document.unsaved(),
            Some(1) => true,
            _ => false,
        };
        if answer.is_some() {
            self.leaving = None;
        }
        match leaving {
            Leaving::Close if free => {
                self.gone = true;
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Leaving::Open(path) if free => self.open(&path, ui.ctx()),
            _ => {}
        }
    }

    /// The surface can be dragged to give more room to the sky or to the earth.
    fn surface(&mut self, ui: &Ui, whole: Rect, sky: Rect) {
        let y = sky.bottom();
        let r = sky.with_min_y(y - 10.0).with_max_y(y + 8.0);
        let response = ui.interact(r, ui.scope_id().with("surface"), Sense::drag());
        let response = response.on_hover_cursor(CursorIcon::ResizeVertical);
        if response.dragged() {
            let drag = response.drag_delta().y / whole.height();
            self.earth = (self.earth - drag).clamp(0.12, 0.7);
        }
    }
}

/// The clip and the second in view. Keys stand on whole hundredths.
fn moment<'a>(play: &Playback, finished: &'a Finished) -> Moment<'a> {
    Moment {
        finished,
        clip: play.clip,
        second: play.second(&finished.character),
    }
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
    ui.interact(
        whole,
        ui.scope_id().with("question"),
        Sense::click_and_drag(),
    );
    ui.painter()
        .rect_filled(whole, 0.0, INK.gamma_multiply(0.55));
    let font = look::font(TEXT, 16.0);
    let text = ui.painter().layout(text.into(), font, INK, 400.0);
    let more = if field.is_some() { 54.0 } else { 0.0 };
    let size = vec2(448.0, 136.0 + text.size().y + more);
    let r = Rect::from_center_size(whole.center(), size);
    look::card(ui.painter(), r);
    let at = r.min + vec2(24.0, 18.0);
    look::text(ui.painter(), at, Align2::LEFT_TOP, title, BLACK, 23.0, INK);
    ui.painter().galley(r.min + vec2(24.0, 56.0), text, INK);
    let wide = (r.width() - 48.0 - 10.0 * (answers.len() - 1) as f32) / answers.len() as f32;
    let mut button =
        Rect::from_min_size(pos2(r.left() + 24.0, r.bottom() - 60.0), vec2(wide, 40.0));
    if let Some(field) = field {
        let place = pos2(r.left() + 24.0, r.bottom() - 114.0);
        field(ui, Rect::from_min_size(place, vec2(r.width() - 48.0, 42.0)));
    }
    let mut answer = None;
    for (i, name) in answers.iter().enumerate() {
        if look::button(ui, button, name, i == 0) {
            answer = Some(i);
        }
        button = button.translate(vec2(wide + 10.0, 0.0));
    }
    let escape = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    answer.or((escape && answers.len() > 2).then(|| answers.len() - 1))
}

impl eframe::App for App {
    fn on_exit(&mut self) {
        if let Some(document) = self.document.as_ref().filter(|_| !self.gone) {
            document.keep_changes();
        }
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let dropped = ctx.input(|i| {
            let first = i.raw.dropped_files.first();
            first.map(|f| f.path().to_path_buf())
        });
        if let Some(path) = dropped {
            self.ask_to_open(&path, &ctx);
        }
        let unsaved = self.document.as_ref().is_some_and(Document::unsaved);
        if ctx.input(|i| i.viewport().close_requested()) && unsaved && !self.gone {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.leaving = Some(Leaving::Close);
        }
        self.refresh(&ctx);
        let whole = ui.max_rect();
        let sky = self.sky(whole);
        self.see_news(&ctx, sky);
        self.shortcuts(ui);
        // The cards of the other modes hang on the right, and must not hide what they are about.
        self.stage.margin = if self.mode == Mode::Watch { 0.0 } else { 292.0 };
        self.keys(ui, sky);
        self.stage.sky(ui, sky);
        let place = self.place(sky);
        let bench = self.mode == Mode::Joints;
        // A character that plays cannot be taken by the hand.
        let posing = self.mode == Mode::Pose && !self.play.playing;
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

        let earth = Rect::from_min_max(pos2(sky.left(), sky.bottom()), whole.max);
        earth::ground(ui, earth);
        let time = ctx.input(|i| i.time);
        // Again, because the hand may have moved the view.
        if let (Some(place), Some(shown), Some(document)) =
            (self.place(sky), &self.shown, &mut self.document)
        {
            let c: &Character = &shown.finished.character;
            let at = moment(&self.play, &shown.finished);
            let (now, way) = match self.mode {
                Mode::Pose if posing => {
                    let shadow = self.hand.before(at).map(|t| c.pose(at.clip, t));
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
            match self.mode {
                Mode::Watch => {
                    if self.stage.bones {
                        self.stage.skeleton(ui, sky, c, &now.pose, place);
                    }
                    earth::show(ui, earth, c, document, &mut self.play, None);
                }
                Mode::Pose => {
                    let chosen = self.hand.channel(c);
                    if posing {
                        self.hand.draw(ui, sky, place, at, &now.pose);
                    }
                    let editing = Editing {
                        soil: &mut self.soil,
                        chosen: chosen.as_deref(),
                    };
                    let play = &mut self.play;
                    let touch = earth::show(ui, earth, c, document, play, Some(editing));
                    let second = touch.and_then(|t| self.hand.touch(t, at, document));
                    if let Some(second) = second {
                        self.play.seek(c, second);
                    }
                    // Over the earth, for a long card in a low window.
                    if posing {
                        match self.hand.chosen {
                            Some(_) => self.hand.card(ui, sky, at, document),
                            None => self.hand.clip_card(ui, sky, at, document),
                        }
                    }
                }
                Mode::Joints => {
                    self.bench.draw(ui, sky, place);
                    self.bench.card(ui, sky, document);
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
            self.stage.ground(ui, sky, 0.0);
            if self.document.is_none() {
                self.welcome(ui, sky);
            }
            self.ready = true;
        }
        // With no hand on anything a change is complete, and the next one is another step to undo.
        let idle = ctx.memory(|m| m.focused().is_none()) && !ctx.input(|i| i.pointer.any_down());
        if let Some(document) = self.document.as_mut().filter(|_| idle) {
            document.end_gesture();
        }
        self.words(ui, sky);
        self.notice(ui, sky);
        self.news(ui, sky);
        self.problems(ui, sky);
        self.side(ui, whole.with_max_x(sky.left()));
        self.questions(ui, whole);
    }
}
