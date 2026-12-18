//! The window: what is open, what is chosen, and where everything stands.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use bonekit_play::Character;
use eframe::egui::{
    self, Align2, Color32, CursorIcon, Key, KeyboardShortcut, Modifiers, Rect, ScrollArea, Sense,
    Ui, UiBuilder, pos2, vec2,
};

use crate::clips::{self, Films};
use crate::document::Document;
use crate::earth;
use crate::look::{self, BLACK, BOLD, DEEP, HIT, INK, MIST, SOIL, TEXT};
use crate::paint::{Atlas, Painter};
use crate::playback::Playback;
use crate::stage::Stage;

const SIDE: f32 = 196.0;

/// The character on the stage, with its colours on the graphics card.
pub struct Shown {
    pub character: Arc<Character>,
    pub atlas: Atlas,
    pub version: u64,
}

pub struct App {
    painter: Painter,
    document: Option<Document>,
    shown: Option<Shown>,
    films: Films,
    play: Playback,
    stage: Stage,
    /// How much of the window is earth.
    earth: f32,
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
            earth: 0.34,
            ready: false,
        };
        if let Some(path) = path {
            app.open(&path, &cc.egui_ctx);
        }
        Ok(app)
    }

    pub fn open(&mut self, path: &Path, ctx: &egui::Context) {
        let document = Document::open(path, ctx);
        let title = format!("{} - Bonekit", document.name);
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        self.document = Some(document);
        self.shown = None;
        self.films = Films::default();
        self.play = Playback::default();
        self.stage.fit();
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
        let c = &self.shown.as_ref()?.character;
        Some((&c.clips[self.play.clip].name, self.play.at(c)))
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        let Some(document) = &mut self.document else {
            return;
        };
        document.refresh(ctx);
        let Some(c) = document.character.clone() else {
            return;
        };
        if self
            .shown
            .as_ref()
            .is_none_or(|s| s.version != document.version)
        {
            let before = self.shown.take().map(|s| s.character);
            let old = before.map(|b| b.clips[self.play.clip].name.clone());
            // A clip may have come or gone.
            match old.and_then(|name| c.clip(&name)) {
                Some(clip) => {
                    self.play.clip = clip;
                    self.play.forget();
                }
                None => self.play.choose(c.clip("idle").unwrap_or(0)),
            }
            self.shown = Some(Shown {
                atlas: self.painter.atlas(&c),
                version: document.version,
                character: c,
            });
        }
    }

    fn choose_folder(&mut self, ctx: &egui::Context) {
        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
            self.open(&folder, ctx);
        }
    }

    fn keys(&mut self, ui: &Ui, r: Rect) {
        let open = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
        if ui.input_mut(|i| i.consume_shortcut(&open)) {
            self.choose_folder(ui.ctx());
        }
        let Some(shown) = &self.shown else { return };
        let c = &shown.character;
        // Space presses what has the keyboard, if something has.
        let free = ui.memory(|m| m.focused().is_none());
        let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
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
        if pressed(Key::Num0) {
            self.stage.fit();
        }
        for (key, by) in [(Key::Plus, 1.25), (Key::Equals, 1.25), (Key::Minus, 0.8)] {
            if pressed(key) {
                self.stage.zoom(r, by, r.center());
            }
        }
    }

    fn slower(&mut self) {
        self.play.speed = match self.play.speed {
            s if s > 0.9 => 0.5,
            s if s > 0.4 => 0.25,
            _ => 1.0,
        };
    }

    /// The words on the sky, from the right edge inwards.
    fn words(&mut self, ui: &Ui, r: Rect) {
        let once = self.shown.as_ref().is_some_and(|s| {
            let action = &s.character.clips[self.play.clip].action;
            action.as_ref().is_some_and(|a| !a.air)
        });
        let speed = match self.play.speed {
            s if s > 0.9 => "Full speed",
            s if s > 0.4 => "Half speed",
            _ => "Quarter speed",
        };
        let mut x = r.left() + 18.0;
        let mut word = |name: &str, on: Option<bool>| {
            let (response, r) = look::word(ui, pos2(x, r.top() + 14.0), name, 17.0, on);
            x = r.right() + 6.0;
            response.clicked()
        };
        if word("Bones", Some(self.stage.bones)) {
            self.stage.bones = !self.stage.bones;
        }
        if word("Facing left", Some(self.play.left)) {
            self.play.left = !self.play.left;
        }
        if once && word("On the move", Some(self.play.moving)) {
            self.play.moving = !self.play.moving;
        }
        if word(speed, Some(self.play.speed < 0.9)) {
            self.slower();
        }
        let wide = ui
            .painter()
            .layout_no_wrap("Open".into(), look::font(BLACK, 17.0), INK);
        let at = pos2(r.right() - 42.0 - wide.size().x, r.top() + 14.0);
        if look::word(ui, at, "Open", 17.0, None).0.clicked() {
            self.choose_folder(ui.ctx());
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
        look::text(&p, at, Align2::LEFT_TOP, &name, BLACK, 27.0, Color32::WHITE);
        let home = document.path.parent().and_then(Path::file_name);
        let home = home.unwrap_or_default().to_string_lossy();
        let file = document.path.file_name().unwrap_or_default();
        let place = format!("{home}/{}", file.to_string_lossy());
        let at = r.min + vec2(18.0, 53.0);
        look::text(&p, at, Align2::LEFT_TOP, &place, TEXT, 13.5, MIST);
        if let Some(shown) = &self.shown {
            let r = r.with_min_y(r.top() + 84.0).with_max_x(r.right() - 3.0);
            let c = &shown.character;
            if let Some(clip) = self.films.show(ui, r, c, self.play.clip) {
                self.play.choose(clip);
                self.play.playing = true;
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
        let r = Rect::from_min_size(pos2(sky.right() - 28.0 - wide, sky.top() + 68.0), size);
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

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let dropped = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
        if let Some(path) = dropped {
            self.open(&path, &ctx);
        }
        self.refresh(&ctx);
        let whole = ui.max_rect();
        let y = (whole.bottom() - whole.height() * self.earth).round();
        // Without a character there are no clips to show beside the stage.
        let side = if self.document.is_some() { SIDE } else { 0.0 };
        let left = whole.left() + side;
        let sky = Rect::from_min_max(pos2(left, whole.top()), pos2(whole.right(), y));
        self.keys(ui, sky);
        self.stage.sky(ui, sky);
        self.stage.interact(ui, sky);
        self.surface(ui, whole, sky);
        let dt = f64::from(ctx.input(|i| i.stable_dt).min(0.1));
        self.play.pass(dt);

        let earth = Rect::from_min_max(pos2(left, y), whole.max);
        match (&self.shown, &self.document) {
            (Some(shown), Some(document)) => {
                let c = &shown.character;
                let place = self.stage.place(sky, c, self.play.left);
                earth::ground(ui, earth);
                let way = self.play.way(c) as f32 * place.scale.x;
                self.stage.ground(ui, sky, way);
                let now = self.play.now(c);
                self.stage
                    .character(ui, sky, &self.painter, shown, &now, place);
                if self.stage.bones {
                    self.stage.skeleton(ui, sky, c, &now.pose, place);
                }
                earth::show(ui, earth, c, document, &mut self.play);
                self.ready = self
                    .films
                    .refresh(&self.painter, shown, ctx.pixels_per_point());
                if self.play.playing || !self.ready {
                    ctx.request_repaint();
                }
                self.words(ui, sky);
            }
            _ => {
                earth::ground(ui, earth);
                self.stage.ground(ui, sky, 0.0);
                if self.document.is_none() {
                    self.welcome(ui, sky);
                } else {
                    self.words(ui, sky);
                }
                self.ready = true;
            }
        }
        self.problems(ui, sky);
        self.side(ui, whole.with_max_x(left));
    }
}
