//! A newer version of the editor: a small button at the end of the tabs, and a card below it with a dog that grows as long
//! as the download is. `bonekit-ai update` does the work, see crates/ai/src/update.rs: this file opens no network and
//! replaces nothing. It says what is going on and gives back what was pressed.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bonekit_play::Character;
use eframe::egui::{
    self, Align2, Color32, CursorIcon, Id, Key, LayerId, Modifiers, Order, Rect, Role, Sense,
    Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};
use serde_json::{Value, json};

use crate::acp::{Got, Helper};
use crate::look::{self, BOLD, BRIGHT, HIT, MEDIUM, SIZE, SOFT, TEXT, Weight};
use crate::paint::Painter;
use crate::settings;
use crate::thing::Thing;

/// The tests build `bonekit-ai` with the address of their own server, and this one too. Then it can press its own buttons.
const TRIED: bool = option_env!("BONEKIT_UPDATE_FROM").is_some();
const OWN: &str = env!("CARGO_PKG_VERSION");
/// The start comes first.
const AFTER_THE_START: Duration = Duration::from_secs(4);
const DAY: u64 = 24 * 60 * 60;
/// How long the dog takes to run away, as `clip.leaves` in editor/update/dog/character.toml.
const LEAVES: f64 = 0.46;
/// How long he is seen asleep before the card closes.
const ASLEEP: f64 = 1.9;
/// How long the word stands that this is the new version.
const NEWLY: f64 = 12.0;
/// When nobody has moved the pointer for so long, he and the arrow stand still, and nothing has to be painted.
const ALONE: f64 = 20.0;
const WIDE: f32 = 320.0;
const RIM: f32 = 15.0;
/// The box of the dog, 320 by 64 in his file.
const DOG: egui::Vec2 = vec2(290.0, 58.0);

#[derive(Clone, PartialEq)]
struct News {
    version: String,
    /// None for a copy that did not come from a file of ours. It is only told.
    bytes: Option<u64>,
    /// Why it cannot be replaced where it lies.
    trouble: Option<String>,
}

#[derive(Clone, PartialEq)]
enum State {
    /// There is news, or there is none.
    Rests,
    Fetches,
    /// The download has stopped, and why.
    Stopped(String),
    /// It is here and can be installed.
    Ready,
    /// "Later" was pressed: he sleeps for a moment.
    Later,
    /// The helper gets everything ready while the window is still open.
    Prepares,
    /// It was not installed, and why. The old version runs on.
    Failed(String),
    /// The helper waits for the end of this program.
    Leaves,
}

/// What an update that was installed, or was to be, has left for this start.
struct Told {
    version: String,
    /// Why it did not work.
    trouble: Option<String>,
}

/// What the app has to do.
#[derive(Debug, PartialEq)]
pub enum Asked {
    Browse(String),
    /// "Install now" was pressed.
    Install,
    /// Everything is ready: the work is to be kept now.
    Keep,
    /// The window is to close.
    Close,
}

pub struct Update {
    /// `bonekit-ai` beside the editor. Without it nothing here ever happens.
    program: Option<PathBuf>,
    editor: PathBuf,
    /// Says to other editors of this copy that this one runs.
    here: Option<settings::Place>,
    /// When it is time to look.
    due: Option<Instant>,
    looks: Option<Helper>,
    /// What came of it, for the settings.
    said: Option<String>,
    news: Option<News>,
    state: State,
    /// Seconds of the window: now, when the state began, and when the pointer moved last.
    time: f64,
    since: f64,
    work: Option<Helper>,
    has: u64,
    open: bool,
    /// The dog and the arrow, once there is something to show.
    things: Option<[Thing; 2]>,
    making: Option<Receiver<[Character; 2]>>,
    told: Option<Told>,
    /// What stands in the way of the install.
    waits: Option<String>,
    moved: f64,
}

/// alpha.16 of 0.1.0-alpha.16.
fn short(version: &str) -> &str {
    version.split_once('-').map_or(version, |v| v.1)
}

fn page_of(version: &str) -> String {
    format!("https://github.com/mangerik/bonekit/releases/tag/v{version}")
}

/// 7.5, but 18 where it is whole.
fn megabytes(bytes: u64) -> String {
    let said = format!("{:.1}", bytes as f64 / 1e6);
    said.strip_suffix(".0").map_or(said.clone(), String::from)
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |s| s.as_secs())
}

/// Where the copy of `bonekit-ai` lies that installs, because its own place is replaced too, and what it tells.
fn aside() -> Option<PathBuf> {
    Some(settings::folder()?.join("update"))
}

fn told() -> Option<Told> {
    let folder = aside().filter(|f| f.exists())?;
    let text = std::fs::read_to_string(folder.join("told.txt")).unwrap_or_default();
    // Windows keeps the program for a moment longer. The next start takes it away.
    let _ = std::fs::remove_dir_all(&folder);
    let mut lines = text.lines();
    let (how, version) = (lines.next()?, lines.next()?.to_string());
    let trouble = match how {
        "done" if version == OWN => None,
        "failed" => Some(lines.collect::<Vec<_>>().join(" ")),
        _ => return None,
    };
    Some(Told { version, trouble })
}

impl Update {
    pub fn new(ctx: &egui::Context) -> Update {
        let editor = std::env::current_exe().and_then(std::fs::canonicalize);
        let editor = editor.unwrap_or_default();
        let name = if cfg!(windows) {
            "bonekit-ai.exe"
        } else {
            "bonekit-ai"
        };
        let program = editor.with_file_name(name);
        let program = program.is_file().then_some(program);
        let known = program.is_some() && settings::folder().is_some();
        let wait = if TRIED {
            Duration::ZERO
        } else {
            AFTER_THE_START
        };
        let due = (known && settings::updates()).then(|| Instant::now() + wait);
        if due.is_some() {
            ctx.request_repaint_after(wait);
        }
        Update {
            here: known.then(|| settings::hold_folder(&editor)),
            program,
            editor,
            due,
            looks: None,
            said: None,
            news: None,
            state: State::Rests,
            time: 0.0,
            since: 0.0,
            work: None,
            has: 0,
            open: false,
            things: None,
            making: None,
            told: if known { told() } else { None },
            waits: None,
            moved: 0.0,
        }
    }

    /// Works with this program and looks at once, for tests.
    pub fn with(program: PathBuf, ctx: &egui::Context) -> Update {
        let mut update = Update::new(ctx);
        update.editor = program.with_file_name("bonekit-editor");
        update.here = Some(settings::hold_folder(&update.editor));
        update.program = Some(program);
        update.told = told();
        update.time = ctx.input(|i| i.time);
        update.since = update.time;
        update.due = settings::updates().then(Instant::now);
        update
    }

    /// The window closes for the install, and no question is asked any more.
    pub fn leaves(&self) -> bool {
        self.state == State::Leaves
    }

    /// Whether another editor of this copy runs. Its files could not be replaced.
    pub fn is_open_twice(&self) -> bool {
        let here = self.here.as_ref().map(|h| h.number);
        settings::is_open(&self.editor, here)
    }

    /// For the settings: whether this copy can look at all, whether it does just now, and what came of it.
    pub fn about(&self) -> (bool, bool, Option<&str>) {
        let can = self.program.is_some();
        (can, self.looks.is_some(), self.said.as_deref())
    }

    /// Nobody seems to look, and nothing comes in that has to be seen.
    fn alone(&self) -> bool {
        self.time - self.moved >= ALONE && self.state != State::Fetches
    }

    /// Seconds since it became so.
    fn lasts(&self) -> f64 {
        self.time - self.since
    }

    fn turn(&mut self, state: State) {
        self.state = state;
        (self.since, self.moved) = (self.time, self.time);
        self.waits = None;
    }

    fn start(&self, words: &[&str], ctx: &egui::Context) -> Result<Helper, String> {
        let program = self.program.as_ref().ok_or("bonekit-ai is missing")?;
        let editor = self.editor.to_string_lossy();
        let words = [&["update"], words, &[&*editor]].concat();
        Helper::start(program, &words, false, ctx)
    }

    /// Asks whether there is a newer version, also where the switch is off: somebody has pressed "Look now".
    pub fn look_now(&mut self, ctx: &egui::Context) {
        self.look(true, ctx);
    }

    fn look(&mut self, network: bool, ctx: &egui::Context) {
        self.due = None;
        let busy = matches!(self.state, State::Fetches | State::Prepares | State::Leaves);
        if self.looks.is_some() || busy {
            return;
        }
        if network {
            // Before it is asked: also one that ends badly was the one of this day.
            settings::set_looked_for_updates(now());
        }
        self.said = None;
        match self.start(&[if network { "look" } else { "known" }], ctx) {
            Ok(helper) => self.looks = Some(helper),
            Err(why) => self.said = Some(why),
        }
    }

    fn fetch(&mut self, ctx: &egui::Context) {
        self.turn(State::Fetches);
        match self.start(&["fetch"], ctx) {
            Ok(helper) => self.work = Some(helper),
            Err(why) => self.turn(State::Stopped(why)),
        }
    }

    /// Nothing stands in the way: gets everything ready.
    pub fn install(&mut self, ctx: &egui::Context) {
        self.turn(State::Prepares);
        self.work = match self.installer(ctx) {
            Ok(helper) => Some(helper),
            Err(why) => return self.turn(State::Failed(why)),
        };
    }

    fn installer(&self, ctx: &egui::Context) -> Result<Helper, String> {
        let trouble = |e: std::io::Error| format!("The update cannot be got ready: {e}");
        let program = self.program.as_ref().ok_or("bonekit-ai is missing")?;
        let folder = aside().ok_or("The settings have no folder")?;
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).map_err(trouble)?;
        let copy = folder.join(program.file_name().unwrap_or_default());
        std::fs::copy(program, &copy).map_err(trouble)?;
        let (editor, tell) = (self.editor.to_string_lossy(), folder.join("told.txt"));
        let words = ["update", "install", &editor, &tell.to_string_lossy()];
        Helper::start(&copy, &words, true, ctx)
    }

    /// Something stands in the way, and this says what.
    pub fn wait(&mut self, why: String) {
        self.work = None;
        self.turn(State::Ready);
        self.waits = Some(why);
    }

    /// All work is kept: the helper takes over as soon as this program has ended.
    pub fn go(&mut self) {
        if let Some(helper) = self.work.take() {
            helper.send(&json!({ "go": true }));
            // Its input ends with this program and not before. Then nothing holds the files any more.
            std::mem::forget(helper);
        }
        self.turn(State::Leaves);
        if let Some([dog, _]) = &mut self.things {
            dog.play("leaves");
        }
    }

    /// Takes in what the helpers have said.
    fn hear(&mut self, ctx: &egui::Context) -> Option<Asked> {
        if let Some(due) = self.due {
            let left = due.saturating_duration_since(Instant::now());
            if left.is_zero() {
                let last = settings::looked_for_updates();
                self.look(TRIED || now().abs_diff(last) >= DAY, ctx);
            } else {
                ctx.request_repaint_after(left);
            }
        }
        while let Some(got) = self.looks.as_ref().and_then(Helper::next) {
            match got {
                Got::Message(said) => self.found(&said, ctx),
                Got::Over => self.looks = None,
            }
        }
        let mut asked = None;
        while let Some(got) = self.work.as_ref().and_then(Helper::next) {
            let fetches = self.state == State::Fetches;
            let trouble = match &got {
                Got::Over => "It ended without a word. Try it again.",
                Got::Message(said) => match said["event"].as_str() {
                    Some("fetching") => {
                        self.has = said["bytes"].as_u64().unwrap_or(self.has);
                        continue;
                    }
                    Some("fetched") => {
                        self.work = None;
                        self.turn(State::Ready);
                        // Now it asks, once.
                        self.open = true;
                        continue;
                    }
                    Some("ready") => {
                        asked = Some(Asked::Keep);
                        continue;
                    }
                    Some("error") => said["error_description"].as_str().unwrap_or_default(),
                    _ => continue,
                },
            };
            let trouble = trouble.to_string();
            self.work = None;
            self.turn(match fetches {
                true => State::Stopped(trouble),
                false => State::Failed(trouble),
            });
        }
        asked
    }

    fn found(&mut self, said: &Value, ctx: &egui::Context) {
        match said["event"].as_str() {
            Some("news") => {
                let word = |name: &str| said[name].as_str().map(String::from);
                let news = News {
                    version: word("version").unwrap_or_default(),
                    bytes: said["bytes"].as_u64(),
                    trouble: word("trouble"),
                };
                self.said = Some(format!(
                    "{} is here: press the button at the top right",
                    short(&news.version)
                ));
                let ready = said["here"] == true && news.trouble.is_none();
                self.turn(if ready { State::Ready } else { State::Rests });
                self.has = 0;
                self.news = Some(news);
                self.draw(ctx);
            }
            Some("no_news") => {
                self.said = Some("This is the newest version".into());
                self.news = None;
                self.turn(State::Rests);
                self.open = false;
            }
            Some("error") => self.said = said["error_description"].as_str().map(String::from),
            _ => {}
        }
    }

    /// Makes the two drawings, beside the window.
    fn draw(&mut self, ctx: &egui::Context) {
        if self.things.is_some() || self.making.is_some() {
            return;
        }
        let (outbox, inbox) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = outbox.send(drawings());
            ctx.request_repaint();
        });
        self.making = Some(inbox);
    }

    /// The words on the button.
    fn name(&self) -> String {
        match &self.state {
            State::Rests => "Update".into(),
            State::Fetches | State::Stopped(_) => format!("{:.0}%", self.part().floor()),
            _ => "Install update".into(),
        }
    }

    /// In hundredths. A whole hundred only when all of it is here.
    fn part(&self) -> f64 {
        let all = self.news.as_ref().and_then(|n| n.bytes).unwrap_or(0);
        100.0 * self.has as f64 / all.max(1) as f64
    }

    /// How long the dog is, from 0 to 1.
    fn long(&self) -> f64 {
        match self.state {
            State::Rests | State::Fetches | State::Stopped(_) => (self.part() / 100.0).min(1.0),
            _ => 1.0,
        }
    }

    /// How much of the row of tabs the button needs at its right end.
    pub fn wide(&self, p: &egui::Painter) -> f32 {
        if self.news.is_none() {
            return 0.0;
        }
        let words = p.layout_no_wrap(self.name(), look::font(MEDIUM, SIZE), BRIGHT);
        12.0 + words.size().x.ceil() + 41.0
    }

    /// The button in the row `strip`, and the card below it. `asks` while a question stands over everything.
    pub fn ui(
        &mut self,
        ui: &Ui,
        strip: Rect,
        painter: &Painter,
        calm: bool,
        asks: bool,
    ) -> Option<Asked> {
        let ctx = ui.ctx().clone();
        self.time = ctx.input(|i| i.time);
        let mut asked = self.hear(&ctx);
        if let Some(made) = self.making.as_ref().and_then(|m| m.try_recv().ok()) {
            let mut things = made.map(|c| Thing::new(painter, c));
            if let Some(position) = position(&things[0]) {
                things[0].begin_at(position, self.long());
            }
            self.things = Some(things);
            self.making = None;
        }
        if ctx.input(|i| i.pointer.is_moving() || i.pointer.any_down()) {
            self.moved = self.time;
        }
        if TRIED && std::env::var_os("BONEKIT_EDITOR_UPDATE").is_some() {
            self.press_by_itself(&ctx, &mut asked);
        }
        if self.news.is_some() {
            self.button(ui, strip, painter, calm);
        }
        if self.state == State::Later && self.lasts() >= ASLEEP {
            self.turn(State::Ready);
            self.open = false;
        }
        if self.leaves() && (calm || self.lasts() >= LEAVES) {
            asked = Some(Asked::Close);
        }
        // News that came while the card tells how the last update went is one more reason to look at it, but no other card.
        let shown = !asks && (self.told.is_some() || self.open && self.news.is_some());
        let r = strip.with_min_y(strip.bottom() + 3.0);
        let r = Rect::from_min_size(pos2(r.right() - 12.0 - WIDE, r.top()), vec2(WIDE, 0.0));
        if shown {
            asked = self.card(&ctx, r, strip, painter, calm).or(asked);
        }
        asked
    }

    /// As a person would, one after the other.
    fn press_by_itself(&mut self, ctx: &egui::Context, asked: &mut Option<Asked>) {
        match &self.state {
            State::Rests if self.news.is_some() => self.fetch(ctx),
            State::Ready if self.waits.is_none() => *asked = Some(Asked::Install),
            State::Stopped(why) | State::Failed(why) => {
                eprintln!("the update: {why}");
                std::process::exit(3);
            }
            _ => {}
        }
        ctx.request_repaint_after(Duration::from_millis(50));
    }

    fn button(&mut self, ui: &Ui, strip: Rect, painter: &Painter, calm: bool) {
        let wide = self.wide(ui.painter()) - 12.0;
        let right = strip.right_bottom() - vec2(12.0, 30.0);
        let r = Rect::from_min_max(right - vec2(wide, 0.0), right + vec2(0.0, 26.0));
        let Some(news) = self.news.clone() else {
            return;
        };
        let version = short(&news.version);
        let name = self.name();
        let label = match self.state {
            State::Rests => format!("Update to Bonekit {version}"),
            State::Fetches | State::Stopped(_) => format!("Update, {name}"),
            _ => name.clone(),
        };
        let response = look::press(ui, r, &label, Some(self.open));
        let p = ui.painter();
        let light = response.hovered() || self.open;
        let edge = look::ACCENT_LIGHT.gamma_multiply(if light { 0.7 } else { 0.38 });
        p.rect_filled(r, 8.0, look::ACCENT_SOFT);
        p.rect_stroke(r, 8.0, Stroke::new(1.0, edge), StrokeKind::Inside);
        let icon =
            Rect::from_center_size(pos2(r.left() + 15.5, r.center().y), egui::Vec2::splat(19.0));
        let alone = self.alone();
        if let Some([_, arrow]) = &mut self.things {
            let place = arrow.fit(icon);
            if !calm {
                arrow.touch(&response);
            }
            if !alone {
                arrow.pass(step(ui), None, place, calm);
            }
            arrow.paint(painter, &p.with_clip_rect(r), place);
            if arrow.awake() && !alone {
                again(ui.ctx(), painter);
            }
        }
        let at = pos2(icon.right() + 5.0, r.center().y);
        let color = look::ACCENT_LIGHT;
        look::text(p, at, Align2::LEFT_CENTER, &name, MEDIUM, SIZE, color);
        look::focus(p, &response, r, 8.0);
        let ours = news.bytes.filter(|_| news.trouble.is_none());
        let clicked = response.clicked();
        if !self.open && self.state == State::Rests {
            let does = match ours {
                Some(bytes) => format!("Click to download it, {:.0} MB", bytes as f64 / 1e6),
                None => "Click to see what is new".into(),
            };
            response.on_hover_text(format!("Bonekit {version} is here\n{does}"));
        }
        if !clicked {
            return;
        }
        self.told = None;
        self.open = !self.open;
        if self.state == State::Later {
            self.turn(State::Ready);
        }
        if self.state == State::Rests && ours.is_some() {
            self.open = true;
            self.fetch(ui.ctx());
        }
    }

    /// `r` has the place and the width of the card, and no height yet.
    fn card(
        &mut self,
        ctx: &egui::Context,
        r: Rect,
        strip: Rect,
        painter: &Painter,
        calm: bool,
    ) -> Option<Asked> {
        let says = self.says();
        let over = LayerId::new(Order::Foreground, Id::unique("update"));
        let p = ctx.layer_painter(over);
        let inner = WIDE - 2.0 * RIM;
        let text = |s: &str, color| p.layout(s.into(), look::font(TEXT, SIZE), color, inner);
        let words = says.words.as_ref().map(|(s, color)| text(s, *color));
        // From top to bottom.
        let mut high = 44.0;
        let dog = says.dog.then(|| {
            let at = r.min + vec2(RIM, high - 3.0);
            high += DOG.y + 3.0;
            Rect::from_min_size(at, DOG)
        });
        let line = high;
        high += if says.line { 26.0 } else { 0.0 };
        let below = high;
        high += words.as_ref().map_or(0.0, |w| w.size().y + 8.0);
        let link = high;
        high += if says.link.is_some() { 24.0 } else { 0.0 };
        let buttons = high + 6.0;
        high += if says.buttons.is_empty() {
            6.0
        } else {
            6.0 + look::BUTTON + RIM
        };
        let r = Rect::from_min_size(r.min, vec2(WIDE, high));

        let area = egui::Area::new(Id::unique("update"))
            .order(Order::Foreground)
            .fixed_pos(r.min)
            .constrain(false)
            .fade_in(!calm);
        let shown = area.show(ctx, |ui| {
            // What is pressed here is not pressed below.
            ui.allocate_rect(r, Sense::click_and_drag());
            let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt("card"));
            let ui = &mut inside;
            let p = ui.painter().clone();
            look::float(&p, r);
            let at = r.min + vec2(RIM, 24.0);
            look::text(&p, at, Align2::LEFT_CENTER, &says.title, BOLD, 14.0, BRIGHT);
            let heard = match &says.words {
                Some((words, _)) => format!("{}. {words}", says.title),
                None => says.title.clone(),
            };
            let id = ui.scope_id().with("says");
            let title = ui.interact(r.with_max_y(r.top() + 40.0), id, Sense::hover());
            title.widget_info(|| WidgetInfo::labeled(Role::Label, true, &heard));
            if let Some(place) = dog {
                self.dog(ui, r, place, painter, calm);
            }
            if says.line {
                let y = r.top() + line + 8.0;
                let all = self.news.as_ref().and_then(|n| n.bytes).unwrap_or(0);
                let [left, right] = [r.left() + RIM, r.right() - RIM];
                let part = format!("{:.0}%", self.part().floor());
                let of = format!("{:.1} of {} MB", self.has as f64 / 1e6, megabytes(all));
                look::text(
                    &p,
                    pos2(left, y),
                    Align2::LEFT_CENTER,
                    &part,
                    TEXT,
                    SIZE,
                    SOFT,
                );
                look::text(
                    &p,
                    pos2(right, y),
                    Align2::RIGHT_CENTER,
                    &of,
                    TEXT,
                    SIZE,
                    SOFT,
                );
            }
            if let Some(words) = words {
                p.galley(r.min + vec2(RIM, below), words, SOFT);
            }
            let mut asked = None;
            if let Some(address) = &says.link
                && link_at(ui, r.min + vec2(RIM, link), says.leads)
            {
                asked = Some(Asked::Browse(address.clone()));
            }
            let mut x = r.left() + RIM;
            let mut pressed = None;
            for (name, weight) in &says.buttons {
                let wide = look::button_width(&p, name, false);
                let place =
                    Rect::from_min_size(pos2(x, r.top() + buttons), vec2(wide, look::BUTTON));
                if look::button(ui, place, None, name, *weight).clicked() {
                    pressed = Some(*name);
                }
                x += wide + 8.0;
            }
            (asked, pressed)
        });
        let (mut asked, pressed) = shown.inner;
        match pressed {
            Some("Install now") => asked = Some(Asked::Install),
            Some("Later") => self.turn(State::Later),
            Some("Try again") => match self.state {
                State::Stopped(_) => self.fetch(ctx),
                _ => asked = Some(Asked::Install),
            },
            _ => {}
        }
        // The button has its own answer.
        let button = strip.with_min_x(strip.right() - self.wide(&p));
        let beside = ctx.input(|i| {
            let at = i.pointer.press_origin().filter(|_| i.pointer.any_pressed());
            at.is_some_and(|at| !r.contains(at) && !button.contains(at))
        });
        let stays = matches!(self.state, State::Prepares | State::Leaves);
        let escape = !stays && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let old = self.told.as_ref().is_some_and(|t| t.trouble.is_none()) && self.lasts() >= NEWLY;
        if !stays && (beside || escape || old) {
            if self.told.take().is_none() {
                self.open = false;
            }
            ctx.request_repaint();
        } else if self.told.is_some() {
            ctx.request_repaint_after(Duration::from_secs_f64((NEWLY - self.lasts()).max(0.0)));
        }
        asked
    }

    fn says(&self) -> Says {
        let mut says = Says {
            leads: "What is new",
            ..Says::default()
        };
        const BY_HAND: &str = "Fetch it by hand from its page";
        let link = |version: &str| Some(page_of(version));
        if let Some(told) = &self.told {
            says.link = link(&told.version);
            match &told.trouble {
                None => says.title = format!("Bonekit is now {}", short(&told.version)),
                Some(why) => {
                    says.title = "The update did not work".into();
                    says.leads = BY_HAND;
                    says.words = Some((why.clone(), SOFT));
                }
            }
            return says;
        }
        let Some(news) = &self.news else {
            return says;
        };
        let version = short(&news.version);
        let ready = format!("Bonekit {version} is ready");
        const INSTALL: &str = "Your work is saved first. Bonekit closes, updates and opens again.";
        let later = ("Later", Weight::Quiet);
        match &self.state {
            State::Rests => {
                says.title = format!("Bonekit {version} is here");
                says.link = link(&news.version);
                let none = "This copy does not come from a file of Bonekit, so it does not replace itself. Update it the way you got it.";
                says.words = Some((news.trouble.clone().unwrap_or(none.into()), SOFT));
            }
            State::Fetches => {
                says.title = format!("Downloading Bonekit {version}");
                (says.dog, says.line) = (true, true);
            }
            State::Stopped(why) => {
                says.title = "The download has stopped".into();
                (says.dog, says.line) = (true, true);
                says.words = Some((why.clone(), SOFT));
                says.buttons = vec![("Try again", Weight::Solid)];
            }
            State::Ready | State::Later => {
                (says.title, says.dog) = (ready, true);
                says.link = link(&news.version);
                says.words = Some(match &self.waits {
                    Some(why) => (why.clone(), HIT),
                    None => (INSTALL.into(), SOFT),
                });
                says.buttons = vec![("Install now", Weight::Solid), later];
            }
            State::Prepares | State::Leaves => {
                (says.title, says.dog) = (ready, true);
                // The package of a Debian is installed by the system.
                let words = match cfg!(target_os = "linux") {
                    true => "Getting it ready. The system may ask for your password.",
                    false => "Getting it ready. This takes a moment.",
                };
                says.words = Some((words.into(), SOFT));
            }
            State::Failed(why) => {
                (says.title, says.dog) = ("The update did not work".into(), true);
                (says.link, says.leads) = (link(&news.version), BY_HAND);
                says.words = Some((why.clone(), SOFT));
                says.buttons = vec![("Try again", Weight::Solid), later];
            }
        }
        says
    }

    fn dog(&mut self, ui: &Ui, card: Rect, r: Rect, painter: &Painter, calm: bool) {
        let part = self.long();
        let id = ui.scope_id().with("dog");
        let response = ui.interact(r, id, Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Image, true, "A dog"));
        let (runs, alone) = (self.leaves(), self.alone());
        let Some([dog, _]) = &mut self.things else {
            return;
        };
        let place = dog.fit(r);
        if let Some(position) = position(dog) {
            dog.give(position, part);
        }
        for (name, on) in [
            (
                "waits",
                matches!(self.state, State::Stopped(_) | State::Failed(_)),
            ),
            ("sleeps", self.state == State::Later),
        ] {
            if let Some(i) = dog.c.state(name) {
                dog.pinned[i] = on;
            }
        }
        if !calm {
            dog.touch(&response);
        }
        // A click switches nothing: what he does is said here.
        dog.turned = false;
        dog.feel();
        if !alone {
            let pointer = ui.input(|i| i.pointer.hover_pos());
            dog.pass(step(ui), pointer, place, calm);
        }
        // Away he runs past the card.
        let reach = if runs { ui.ctx().content_rect() } else { card };
        dog.paint(painter, &ui.painter().with_clip_rect(reach), place);
        if runs || dog.awake() && !alone {
            again(ui.ctx(), painter);
        }
    }
}

fn position(dog: &Thing) -> Option<usize> {
    dog.c.values.iter().position(|v| v.name == "position")
}

/// What stands on the card.
#[derive(Default)]
struct Says {
    title: String,
    dog: bool,
    /// How much is here.
    line: bool,
    words: Option<(String, Color32)>,
    /// The page of the version, and what the link to it is called.
    link: Option<String>,
    leads: &'static str,
    buttons: Vec<(&'static str, Weight)>,
}

fn step(ui: &Ui) -> f64 {
    f64::from(ui.input(|i| i.stable_dt).min(0.1))
}

/// The next picture, and not as many of them where the processor paints.
fn again(ctx: &egui::Context, painter: &Painter) {
    match painter.slow {
        true => ctx.request_repaint_after(Duration::from_millis(66)),
        false => ctx.request_repaint(),
    }
}

fn link_at(ui: &Ui, at: egui::Pos2, name: &str) -> bool {
    let font = look::font(TEXT, SIZE);
    let words = ui.painter().layout_no_wrap(name.into(), font, SOFT);
    let r = Rect::from_min_size(at, words.size());
    let response = look::press(ui, r, name, None).on_hover_cursor(CursorIcon::PointingHand);
    let color = if response.hovered() { BRIGHT } else { SOFT };
    let p = ui.painter();
    p.galley_with_override_text_color(at, words, color);
    look::hair_across(p, r.x_range(), r.bottom() + 1.0, color);
    look::focus(p, &response, r.expand(2.0), 4.0);
    response.clicked()
}

/// The dog and the arrow, from their files in this program.
fn drawings() -> [Character; 2] {
    let read = |name: &str, data: &str, drawing: &str| {
        let made = bonekit_core::compile_text(name, data, drawing);
        let bytes = made.expect("the tests compile both").bytes;
        Character::read(&bytes).expect("what the compiler writes can be read")
    };
    macro_rules! drawing {
        ($id:literal) => {
            read(
                $id,
                include_str!(concat!("../update/", $id, "/character.toml")),
                include_str!(concat!("../update/", $id, "/drawing.svg")),
            )
        };
    }
    [drawing!("dog"), drawing!("download")]
}

#[test]
fn the_dog_and_the_arrow_can_do_what_is_asked_of_them() {
    let [dog, arrow] = drawings();
    assert!(dog.values.iter().any(|v| v.name == "position"));
    for state in ["hover", "waits", "sleeps"] {
        assert!(dog.state(state).is_some(), "{state}");
    }
    let leaves = &dog.clips[dog.clip("leaves").unwrap()];
    assert!((leaves.length - LEAVES).abs() < 1e-9);
    assert!(leaves.length <= 0.5);
    assert!(arrow.state("hover").is_some());
}

#[test]
fn sizes_and_versions_are_short() {
    assert_eq!(short("0.1.0-alpha.16"), "alpha.16");
    assert_eq!(short("0.1.0"), "0.1.0");
    assert_eq!(megabytes(17_750_000), "17.8");
    assert_eq!(megabytes(18_000_000), "18");
}
