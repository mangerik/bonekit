//! The welcome of the first start: five steps, and the example characters around them. They come on when the light does,
//! step aside for what has to be chosen, walk behind the card and stand in its windows when one of them is wanted, and
//! leap out of it at the end. docs/editor-design.md, part 4, says who does what and why.

use std::path::{Path, PathBuf};

use eframe::egui::{
    self, Align2, Color32, CornerRadius, Key, Mesh, Modifiers, Pos2, Rect, Role, ScrollArea, Sense,
    Shape, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use crate::agents::MAKERS;
use crate::cast::{Act, Cast, EXAMPLES, GUPALA, JALAK, KIRANA, NAGA, OREN, Player};
use crate::chat::{Chat, Phase};
use crate::chat_panel::{spinner, terminal};
use crate::icons::icon;
use crate::look::{
    self, BRIGHT, CHOSEN, EDGE, GOOD, HIT, LINE, MEDIUM, MUTED, PAD, SIZE, SMALL, SOFT, TEXT, WELL,
    Weight,
};
use crate::paint::Painter;
use crate::preferences::{KEYS, Now, SIZES, Wish};
use crate::settings::{self, Motion};
use crate::stage;

#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Step {
    Hello,
    Yours,
    Agent,
    First,
    Ready,
}

const STEPS: [Step; 5] = [
    Step::Hello,
    Step::Yours,
    Step::Agent,
    Step::First,
    Step::Ready,
];

/// What a person begins with.
#[derive(Clone, Copy, PartialEq)]
pub enum Choice {
    /// In [`EXAMPLES`].
    Example(usize),
    New,
    Mascot,
}

/// What was asked for.
pub enum Asked {
    Wish(Wish),
    /// Another folder for new characters, with a dialog.
    Home,
    /// It is over, and this is opened if something was chosen.
    Leave(Option<Choice>),
}

enum Go {
    On,
    Back,
    Skip,
}

/// Seconds in which a step comes into view.
const COMES: f32 = 0.35;
/// The title of a step, and of the first and the last one.
const TITLE: f32 = 26.0;
const LARGE: f32 = 32.0;
/// Its sentence.
const WORDS: f32 = 15.0;
/// How wide the cards are at most.
const CARD: f32 = 600.0;
const LIST: f32 = 460.0;
const BOTH: f32 = 780.0;
const FIRST: f32 = 900.0;
const BETWEEN: f32 = 12.0;
/// A row of the agents, and the head above them.
const ROW: f32 = 54.0;
const HEAD: f32 = 74.0;

/// Who stands where when all of them are there, from left to right in heights of Kirana, and who is painted first.
const LINE_UP: [(usize, f32); 5] = [
    (JALAK, -1.84),
    (KIRANA, -0.95),
    (GUPALA, 0.0),
    (OREN, 1.02),
    (NAGA, 1.92),
];
const DEPTH: [usize; 5] = [GUPALA, JALAK, KIRANA, NAGA, OREN];

pub struct Welcome {
    step: Step,
    /// Seconds since this step began, and since all of the characters are there.
    since: f32,
    alive: f64,
    cast: Cast,
    /// Who stands in a window of the card, and where these windows were painted last.
    inside: [bool; 5],
    windows: [Rect; 5],
    /// The ground of the stage in the window, and the size of everybody on it.
    ground: f32,
    part: f64,
    /// For the pictures of the second step: one for each choice of motion, and one for each stage.
    models: Vec<Player>,
    /// Seconds until somebody does something without being asked, who that is, and who is looked at for how long.
    pause: f64,
    next: usize,
    star: Option<(usize, f64)>,
    choice: Option<Choice>,
    /// This step was reached with the keyboard.
    keyed: bool,
    /// Where new characters go.
    pub home: PathBuf,
    /// Why the choice could not be opened.
    pub trouble: Option<String>,
    phase: Phase,
}

/// Where the parts of a step are.
struct Plan {
    whole: Rect,
    /// Where its words begin.
    top: f32,
    card: Rect,
    ground: f32,
    tall: f32,
}

impl Welcome {
    pub fn new(ctx: &egui::Context, home: PathBuf) -> Welcome {
        Welcome {
            step: Step::Hello,
            since: 0.0,
            alive: 0.0,
            cast: Cast::new(ctx),
            inside: [false; 5],
            windows: [Rect::ZERO; 5],
            ground: 0.0,
            part: 1.0,
            models: vec![],
            pause: 0.0,
            next: 0,
            star: None,
            choice: None,
            keyed: false,
            home,
            trouble: None,
            phase: Phase::Off,
        }
    }

    /// Whether the characters are there.
    pub fn ready(&self) -> bool {
        self.cast.ready()
    }

    /// Which step is in view, from 1 to 5.
    pub fn step(&self) -> usize {
        STEPS.iter().position(|s| *s == self.step).unwrap_or(0) + 1
    }

    /// Everybody: the name, the place against the middle of the ground, and what it does.
    pub fn cast(&self) -> Vec<(&'static str, Vec2, String)> {
        let players = self.cast.players.iter();
        players
            .map(|p| (EXAMPLES[p.who].id, p.at(), p.state().to_string()))
            .collect()
    }

    /// `calm` if nothing should move by itself, and `asks` while a question lies over it.
    pub fn ui(
        &mut self,
        ui: &mut Ui,
        whole: Rect,
        painter: &Painter,
        now: &Now,
        calm: bool,
        asks: bool,
    ) -> Option<Asked> {
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        self.since += dt;
        ui.painter().rect_filled(whole, 0.0, WELL);
        let plan = self.plan(whole, now.chat);
        let begins = self.cast.refresh(painter);
        if begins {
            self.begin(&plan);
        }
        if self.ready() {
            self.direct(ui, &plan, f64::from(dt), calm, now.chat);
            self.stage(ui, painter, &plan);
        }
        let shown = match calm {
            true => 1.0,
            false => ease(self.since / COMES),
        };
        let mut page = ui.new_child(UiBuilder::new().max_rect(whole).id_salt(self.step()));
        page.set_opacity(shown);
        let plan = Plan {
            top: plan.top + 14.0 * (1.0 - shown),
            card: plan.card.translate(vec2(0.0, 14.0 * (1.0 - shown))),
            ..plan
        };
        let mut asked = None;
        let mut go = self.keys(ui, asks);
        self.keyed |= matches!(go, Some(Go::On));
        match self.step {
            Step::Hello => {
                let words = "Vector characters that move, for Godot 4 and the web.";
                let y = title(&page, &plan, "Welcome to Bonekit", words, LARGE);
                go = go.or(leads(&page, plan.whole, y + 26.0, false, "Get started"));
            }
            Step::Yours => {
                let words = "Set what suits you. All of it is in the settings too.";
                title(&page, &plan, "Make it yours", words, TITLE);
                asked = self.yours(&page, painter, plan.card, now).map(Asked::Wish);
                if asked.is_some() && !calm {
                    self.cheer(false);
                }
                let y = plan.card.bottom() + 24.0;
                go = go.or(leads(&page, plan.whole, y, true, "Continue"));
            }
            Step::Agent => {
                let none = now.chat.found.agents.is_empty();
                let words = match none {
                    true => {
                        "None is on this computer yet. Everything but making from words works without."
                    }
                    false => {
                        "It draws and animates what you describe. Everything else works without one."
                    }
                };
                title(&page, &plan, "Choose your agent", words, TITLE);
                asked = agents(&mut page, plan.card, now.chat).map(Asked::Wish);
                let y = plan.card.bottom() + 24.0;
                go = go.or(leads(&page, plan.whole, y, true, "Continue"));
            }
            Step::First => {
                let words = "Open an example, or make your own.";
                title(&page, &plan, "Start your first character", words, TITLE);
                if let Some(choice) = self.first(&page, painter, plan.card, now.chat) {
                    self.choice = Some(choice);
                    go = Some(Go::On);
                }
                let y = plan.card.bottom() + 8.0;
                if self.folder(&page, plan.whole, y) {
                    asked = Some(Asked::Home);
                }
                go = go.or(leads(&page, plan.whole, y + 40.0, true, ""));
            }
            Step::Ready => {
                let words = "A few keys worth knowing. All of them are in the settings.";
                title(&page, &plan, "You are all set", words, LARGE);
                shortcuts(&page, plan.card);
                let name = match self.choice {
                    Some(Choice::Example(i)) => format!("Open {}", EXAMPLES[i].name),
                    Some(Choice::Mascot) => "Describe your mascot".into(),
                    _ => "Describe your character".into(),
                };
                let y = plan.card.bottom() + 24.0;
                go = go.or(leads(&page, plan.whole, y, true, &name));
                if let Some(trouble) = &self.trouble {
                    let at = pos2(whole.center().x, y + 92.0);
                    let p = page.painter();
                    look::text(p, at, Align2::CENTER_CENTER, trouble, TEXT, SIZE, HIT);
                }
            }
        }
        // A step that has just begun has places that are only known once it was painted.
        if !calm || self.since < 0.2 {
            ui.ctx().request_repaint();
        }
        let left = go.and_then(|go| self.go(go, whole));
        asked.or(left)
    }

    /// The keys that work while nothing has the keyboard. What has it takes them itself.
    fn keys(&self, ui: &Ui, asks: bool) -> Option<Go> {
        if asks {
            return None;
        }
        let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        if pressed(Key::Escape) {
            return Some(Go::Skip);
        }
        if ui.memory(|m| m.focused().is_some()) {
            return None;
        }
        // The fourth step goes on with what is chosen in it.
        let on = self.step != Step::First || self.choice.is_some();
        if on && pressed(Key::Enter) || on && self.step != Step::Ready && pressed(Key::ArrowRight) {
            return Some(Go::On);
        }
        (self.step != Step::Hello && pressed(Key::ArrowLeft)).then_some(Go::Back)
    }

    fn go(&mut self, go: Go, whole: Rect) -> Option<Asked> {
        let at = self.step() - 1;
        let to = match go {
            Go::Skip => return Some(Asked::Leave(None)),
            Go::On if self.step == Step::Ready => return Some(Asked::Leave(self.choice)),
            Go::On => STEPS[at + 1],
            Go::Back => STEPS[at.saturating_sub(1)],
        };
        self.step = to;
        self.since = 0.0;
        self.trouble = None;
        self.pause = 2.5;
        self.star = None;
        // Whoever is out of sight comes on from the side on which it is wanted.
        let edge = whole.width() / 2.0;
        for i in 0..self.cast.players.len() {
            let wanted = self.wanted(i, whole.width(), 0.0, 100.0);
            let player = &mut self.cast.players[i];
            player.plan.clear();
            player.waits = 0.0;
            let far = edge + 0.6 * player.tall();
            if let Some((x, _)) = wanted.filter(|_| !self.inside[i] && player.at().x.abs() > edge) {
                player.put(vec2(far * if x < 0.0 { -1.0 } else { 1.0 }, 0.0));
            }
        }
        if to == Step::Ready
            && let Some(Choice::Example(i)) = self.choice
            && let Some(player) = self.cast.players.get_mut(i)
        {
            player.plan = vec![(0.25, Act::Jump), (0.9, first_act(i))];
        }
        None
    }

    // --- the stage -----------------------------------------------------------

    /// Where everything is in this step, in the middle of the window.
    fn plan(&self, whole: Rect, chat: &Chat) -> Plan {
        let [w, h] = [whole.width(), whole.height()];
        let middle = |wide: f32, top: f32, high: f32| {
            let left = (whole.center().x - wide / 2.0).round();
            Rect::from_min_size(pos2(left, top.round()), vec2(wide, high.round()))
        };
        let rim = if h < 700.0 { 18.0 } else { 28.0 };
        // The words, and the two buttons below.
        let words = 82.0;
        let ends = 24.0 + look::LARGE + 8.0 + look::BUTTON;
        if self.step == Step::Hello {
            let tall = (0.32 * h).min(0.2 * w).min(330.0);
            // The guardian is higher than she is.
            let all = 1.5 * tall + 58.0 + 78.0 + ends;
            let ground = whole.top() + ((h - all) / 2.0).max(rim) + 1.5 * tall;
            return Plan {
                whole,
                top: ground + 58.0,
                card: Rect::ZERO,
                ground,
                tall,
            };
        }
        let free = h - 2.0 * rim - words - ends;
        let (wide, high, tall) = match self.step {
            Step::Hello | Step::Yours => (
                CARD,
                236.0 + 2.0 * ((free - 236.0) / 2.0).clamp(52.0, 112.0),
                0.0,
            ),
            Step::Agent => {
                // Beside both cards there is still room for somebody.
                let wide = match chat.models() {
                    Some(_) => BOTH.min(w - 260.0),
                    None => LIST,
                };
                (wide, rows_high(chat).min(free).min(520.0), 0.0)
            }
            Step::First => (FIRST, 200.0 + (free - 40.0 - 200.0).clamp(90.0, 230.0), 0.0),
            Step::Ready => {
                let tall = (h - 2.0 * rim - words - ends - 204.0).min(0.42 * h) / 1.5;
                (CARD, 158.0, tall.min(0.2 * w).min(280.0))
            }
        };
        let wide = wide.min(w - 48.0);
        let more = if self.step == Step::First { 40.0 } else { 0.0 };
        let above = if tall > 0.0 { 1.5 * tall + 46.0 } else { 0.0 };
        let all = above + words + high + more + ends;
        let top = whole.top() + ((h - all) / 2.0).max(rim);
        let card = middle(wide, top + above + words, high);
        let (ground, tall) = match tall > 0.0 {
            true => (top + 1.5 * tall, tall),
            // Beside the card, as large as there is room for.
            false => {
                let wing = (w - wide) / 2.0;
                let tall = (0.72 * wing).min(0.36 * h).min(320.0);
                ((card.bottom() + 24.0).min(whole.bottom() - 60.0), tall)
            }
        };
        Plan {
            whole,
            top: top + above,
            card,
            ground,
            tall,
        }
    }

    /// Where somebody stands on the stage in this step, from its middle, and which way it faces. None if not there.
    fn wanted(&self, who: usize, wide: f32, card: f32, tall: f32) -> Option<(f32, f64)> {
        // The middle of what is free beside the card.
        let wing = (wide + card) / 4.0;
        let place = LINE_UP.iter().position(|l| l.0 == who).unwrap_or(0);
        let inwards = |x: f32| if x < 0.0 { 1.0 } else { -1.0 };
        match self.step {
            Step::Hello => {
                let x = LINE_UP[place].1 * tall;
                Some((x, if who == GUPALA { 1.0 } else { inwards(x) }))
            }
            Step::Yours if who == KIRANA => Some((-wing, 1.0)),
            Step::Yours if who == GUPALA => Some((wing, -1.0)),
            Step::Agent if who == JALAK => Some((-wing, 1.0)),
            Step::Agent if who == NAGA => Some((wing, -1.0)),
            Step::Ready => {
                // Whoever was chosen takes the middle, and the guardian its place.
                let star = match self.choice {
                    Some(Choice::Example(i)) => i,
                    _ => GUPALA,
                };
                let from = LINE_UP.iter().position(|l| l.0 == star).unwrap_or(2);
                let place = match place {
                    2 => from,
                    p if p == from => 2,
                    p => p,
                };
                let x = LINE_UP[place].1 * tall;
                Some((x, if place == 2 { 1.0 } else { inwards(x) }))
            }
            _ => None,
        }
    }

    /// The opening. The guardian stands in the dark as the statue that he is; the others come one after the other.
    fn begin(&mut self, plan: &Plan) {
        self.alive = 0.0;
        self.ground = plan.ground;
        let edge = plan.whole.width() / 2.0;
        for player in &mut self.cast.players {
            let far = edge + 0.5 * plan.tall;
            let (at, waits, does): (Vec2, f64, Vec<(f64, Act)>) = match player.who {
                GUPALA => (vec2(0.0, 0.0), 0.0, vec![(2.3, Act::Play("raung"))]),
                OREN => (vec2(-far, 0.0), 0.35, vec![(0.1, Act::Jump)]),
                KIRANA => (vec2(-far, 0.0), 0.75, vec![(0.15, Act::Play("wave"))]),
                NAGA => (vec2(far, 0.0), 0.9, vec![(1.3, Act::Strike)]),
                // The bird comes from above.
                _ => (
                    vec2(-1.84 * plan.tall, -plan.ground - plan.tall),
                    1.3,
                    vec![(0.6, Act::Play("sing"))],
                ),
            };
            player.put(at);
            player.waits = waits;
            player.plan = does;
        }
        self.pause = 5.5;
        let twins = [OREN, OREN, OREN, JALAK, JALAK].map(|i| self.cast.players[i].twin());
        self.models = twins.into();
    }

    /// Tells everybody where to go and what to do, and lets time pass.
    fn direct(&mut self, ui: &Ui, plan: &Plan, dt: f64, calm: bool, chat: &Chat) {
        // For who wants less motion the light is on from the beginning.
        self.alive = if calm { f64::INFINITY } else { self.alive + dt };
        let (wide, natural) = (plan.whole.width(), self.kirana());
        let part = f64::from(plan.tall) / natural;
        let follow = if calm { 1.0 } else { (6.0 * dt).min(1.0) };
        // The camera glides from one step to the next.
        self.ground += (plan.ground - self.ground) * follow as f32;
        self.part = match self.alive <= dt {
            true => part,
            false => self.part + (part - self.part) * follow,
        };
        let ground = pos2(plan.whole.center().x, self.ground);
        let pointer = self.cast.watch(ui, dt);
        let was = std::mem::replace(&mut self.phase, chat.phase());
        if was == Phase::Starts && self.phase == Phase::Ready && !calm {
            self.cheer(true);
        }
        if !calm {
            self.play_on(dt);
        }
        let star = self.star.map(|s| s.0).filter(|_| self.step != Step::First);
        let star = star.map(|i| {
            (
                i,
                ground + self.cast.players[i].at() - vec2(0.0, 0.6 * self.cast.players[i].tall()),
            )
        });
        for i in 0..self.cast.players.len() {
            let wanted = self.wanted(i, wide, plan.card.width(), plan.tall);
            let window = self.windows[i];
            let player = &mut self.cast.players[i];
            if self.step == Step::First {
                let behind = plan.card.width() / 2.0 - 0.5 * player.tall();
                let x = player.at().x.abs();
                if !self.inside[i] && (calm || x < behind || x > wide / 2.0) {
                    // Behind the card, and on into its window.
                    self.inside[i] = true;
                    player.put(vec2(-window.width().max(120.0), 0.0));
                    player.waits = 0.08 * i as f64;
                    player.plan = vec![(0.3 + 0.45 * i as f64, first_act(i))];
                }
                (player.mark, player.faces) = (0.0, 1.0);
            } else {
                if self.inside[i] {
                    self.inside[i] = false;
                    let from = foot(window) - ground;
                    match wanted {
                        // Out of the window and onto the stage.
                        Some(_) => {
                            player.put(vec2(from.x, from.y.max(1.0)));
                            player.leap();
                        }
                        None => player.put(vec2(wide * from.x.signum(), 0.0)),
                    }
                }
                let off = f64::from(wide / 2.0 + 1.2 * player.tall());
                let side = if player.at().x < 0.0 { -off } else { off };
                (player.mark, player.faces) =
                    wanted.map_or((side, player.faces), |(x, f)| (f64::from(x), f));
            }
            let at = match self.inside[i] {
                true => {
                    player.fit(window.size());
                    foot(window)
                }
                false => {
                    player.grow(self.part);
                    ground
                }
            };
            if calm {
                player.stand();
                continue;
            }
            // Without a pointer they look at whoever does something.
            let to = pointer.or(star.filter(|s| s.0 != i).map(|s| s.1));
            player.pass(dt, to.map(|to| to - at));
        }
        if self.step == Step::Yours {
            let rests = [settings::less_motion(), false, true, false, false];
            for (i, player) in self.models.iter_mut().enumerate() {
                if calm || rests[i] {
                    player.mark = 0.0;
                    player.stand();
                } else {
                    // It runs and never arrives.
                    player.mark = if i < 3 { f64::INFINITY } else { 0.0 };
                    player.pass(dt, None);
                }
            }
        }
    }

    /// How high Kirana is in a game, which everybody is measured by.
    fn kirana(&self) -> f64 {
        self.cast.players[KIRANA].natural()
    }

    /// Now and then somebody does something without being asked.
    fn play_on(&mut self, dt: f64) {
        if let Some((_, left)) = &mut self.star {
            *left -= dt;
        }
        self.star = self.star.filter(|s| s.1 > 0.0);
        self.pause -= dt;
        if self.pause > 0.0 {
            return;
        }
        // Where something is read, less often.
        self.pause = match self.step {
            Step::Hello | Step::Ready => 2.8,
            _ => 5.0,
        };
        let order = [KIRANA, NAGA, OREN, JALAK, GUPALA];
        for _ in 0..order.len() {
            let i = order[self.next % order.len()];
            self.next += 1;
            let there = self.inside[i] || self.wanted(i, 1000.0, 0.0, 100.0).is_some();
            if there && self.cast.players[i].arrived() {
                self.cast.players[i].act();
                self.star = Some((i, 1.3));
                return;
            }
        }
    }

    /// Those on the stage are glad: all of them, or only the next one.
    fn cheer(&mut self, all: bool) {
        let mut wait = 0.0;
        for i in [KIRANA, JALAK, GUPALA, NAGA, OREN] {
            let there = self.wanted(i, 1000.0, 0.0, 100.0).is_some();
            let Some(player) = self
                .cast
                .players
                .get_mut(i)
                .filter(|p| there && p.arrived())
            else {
                continue;
            };
            player.plan = vec![(wait, Act::Jump)];
            wait += 0.12;
            if all {
                player.plan.push((0.7, first_act(i)));
            } else {
                break;
            }
        }
    }

    /// Who stands on the stage, with a light on everybody. They can be pressed.
    fn stage(&mut self, ui: &Ui, painter: &Painter, plan: &Plan) {
        let p = ui.painter().with_clip_rect(plan.whole);
        let ground = pos2(plan.whole.center().x, self.ground);
        let edge = plan.whole.width() / 2.0;
        let light = ease(self.alive as f32 / 1.2);
        let all = DEPTH.into_iter().filter(|i| !self.inside[*i]);
        let all: Vec<usize> = all.filter(|i| self.cast.players[*i].waits <= 0.0).collect();
        for i in &all {
            let player = &self.cast.players[*i];
            let (at, tall) = (player.at(), player.tall());
            // It goes out towards the edge, and gets weaker while somebody is in the air.
            let part = light * (1.4 - 1.4 * at.x.abs() / edge).clamp(0.0, 1.0);
            let foot = ground + vec2(at.x, 0.0);
            let wall = player.wall;
            let high = 1.0 - (-at.y / (1.5 * tall)).clamp(0.0, 0.8);
            glow(
                &p,
                foot - vec2(0.0, 0.5 * tall),
                vec2(1.0, 0.95) * tall,
                wall.gamma_multiply(0.62 * part),
            );
            glow(
                &p,
                foot,
                vec2(0.85, 0.12) * tall,
                look::white(0.16).gamma_multiply(part * high),
            );
            if *i == NAGA && player.state() == "attack" {
                let fire = Color32::from_rgb(0xff, 0x8a, 0x3c).gamma_multiply(0.13);
                let way = player.way();
                let at = foot + vec2(0.9 * way, -0.6) * tall;
                glow(&p, at, vec2(1.7, 1.2) * tall, fire);
            }
        }
        for i in all {
            let player = &mut self.cast.players[i];
            player.paint(painter, &p, ground);
            let body = player.body(ground).intersect(plan.whole);
            if !body.is_positive() {
                continue;
            }
            let id = ui.scope_id().with(("on the stage", i));
            // Not for the keyboard, which would have to pass all of them on its way to the button.
            let response = ui.interact(body, id, Sense::CLICK);
            let name = format!("{} on the stage", EXAMPLES[i].name);
            response.widget_info(|| WidgetInfo::labeled(Role::Image, true, &name));
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                player.act();
                self.star = Some((i, 1.3));
                self.pause = 4.0;
            }
        }
    }

    // --- the steps -----------------------------------------------------------

    /// How much moves, which stage, and how large everything is.
    fn yours(&mut self, ui: &Ui, painter: &Painter, r: Rect, now: &Now) -> Option<Wish> {
        let p = ui.painter();
        p.add(look::card(r));
        let mut wish = None;
        let inner = r.shrink2(vec2(PAD, 0.0));
        let high = ((r.height() - 236.0) / 2.0).round();
        let row = |y: f32, count: usize| {
            let wide = (inner.width() - BETWEEN * (count - 1) as f32) / count as f32;
            let first = Rect::from_min_size(pos2(inner.left(), y), vec2(wide, high + look::UNDER));
            (0..count).map(move |i| first.translate(vec2(i as f32 * (wide + BETWEEN), 0.0)))
        };
        let name = |y: f32, name: &str| {
            let at = pos2(inner.left(), y);
            look::text(p, at, Align2::LEFT_CENTER, name, MEDIUM, SIZE, SOFT);
        };
        let y = r.top() + 12.0;
        name(y + 16.0, "Motion");
        let less = settings::less_motion();
        let system = if less {
            "Less, for now"
        } else {
            "Full, for now"
        };
        let motions = [
            (Motion::System, "As the system", system),
            (Motion::Full, "Full", "Characters are alive"),
            (Motion::Less, "Less", "Nothing moves by itself"),
        ];
        for (i, (place, (motion, name, about))) in row(y + 32.0, 3).zip(motions).enumerate() {
            let models = &mut self.models;
            let paint = |p: &egui::Painter, r: Rect| {
                if let Some(player) = models.get_mut(i) {
                    wall(p, r, player.wall);
                    player.fit(r.size());
                    // Where it has run to does not matter.
                    let at = foot(r) - vec2(player.at().x, 0.0);
                    player.paint(painter, p, at);
                }
            };
            let chosen = now.motion == motion;
            if look::tile(ui, place, name, about, chosen, paint).clicked() && !chosen {
                wish = Some(Wish::Motion(motion));
            }
        }
        let y = y + 32.0 + high + look::UNDER + 8.0;
        name(y + 16.0, "Stage");
        let stages = [
            ("Plain", "A light sheet", false),
            ("Sky and grass", "As in a game", true),
        ];
        for (i, (place, (name, about, sky))) in row(y + 32.0, 2).zip(stages).enumerate() {
            let models = &mut self.models;
            let paint = |p: &egui::Painter, r: Rect| {
                stage::small(p, r, sky);
                if let Some(player) = models.get_mut(3 + i) {
                    let sheet = r.shrink2(vec2(26.0, 18.0));
                    player.fit(sheet.size() - vec2(0.0, 14.0));
                    player.paint(painter, p, pos2(sheet.center().x, sheet.bottom() - 14.0));
                }
            };
            let chosen = now.sky == sky;
            if look::tile(ui, place, name, about, chosen, paint).clicked() && !chosen {
                wish = Some(Wish::Sky(sky));
            }
        }
        let low = r.bottom() - 48.0;
        look::hair_across(p, inner.x_range(), low, LINE);
        name(low + 24.0, "Size of everything");
        let names = SIZES.map(|s| s.1);
        let size = vec2(look::choices_width(p, &names, false), look::BUTTON);
        let place = Rect::from_min_size(pos2(inner.right() - size.x, low + 10.0), size);
        let on = SIZES.iter().position(|s| (s.0 - now.size).abs() < 0.01);
        if let Some(i) = look::choices(ui, place, &names, &[], &[], on.unwrap_or(usize::MAX)) {
            wish = Some(Wish::Size(SIZES[i].0));
        }
        wish
    }

    /// The examples in their windows, and the two ways to a character of one's own.
    fn first(&mut self, ui: &Ui, painter: &Painter, r: Rect, chat: &Chat) -> Option<Choice> {
        ui.painter().add(look::card(r));
        let mut choice = None;
        let inner = r.shrink(PAD);
        let count = EXAMPLES.len() as f32;
        let wide = (inner.width() - BETWEEN * (count - 1.0)) / count;
        let high = inner.height() - 64.0 - look::UNDER - 8.0;
        // As they stood in the line, so that nobody has to pass another one.
        for (n, (i, _)) in LINE_UP.into_iter().enumerate() {
            let x = inner.left() + n as f32 * (wide + BETWEEN);
            let place = Rect::from_min_size(pos2(x, inner.top()), vec2(wide, high));
            let window = place.with_max_y(place.bottom() - look::UNDER);
            self.windows[i] = window;
            let inside = self.inside[i];
            let player = self.cast.players.get_mut(i);
            let paint = |p: &egui::Painter, r: Rect| {
                if let Some(player) = player {
                    wall(p, r, player.wall);
                    if inside {
                        player.paint(painter, p, foot(r));
                    }
                }
            };
            let e = &EXAMPLES[i];
            let chosen = self.choice == Some(Choice::Example(i));
            let response = look::tile(ui, place, e.name, e.about, chosen, paint);
            if self.keyed && n == 0 {
                response.request_focus();
            }
            if response.clicked() {
                choice = Some(Choice::Example(i));
            }
        }
        self.keyed = false;
        let wide = (inner.width() - BETWEEN) / 2.0;
        let about = |words| match chat.found.agents.is_empty() {
            true => "Needs an agent",
            false => words,
        };
        let own = [
            (
                Choice::New,
                "Your own character",
                about("From a sentence, for a game"),
                "sparkles",
            ),
            (
                Choice::Mascot,
                "A mascot",
                about("From a sentence, for a page or an app"),
                "smile",
            ),
        ];
        for (n, (one, name, about, picture)) in own.into_iter().enumerate() {
            let x = inner.left() + n as f32 * (wide + BETWEEN);
            let size = vec2(wide, 64.0 + look::UNDER);
            let place = Rect::from_min_size(pos2(x, inner.bottom() - size.y + 8.0), size);
            let paint = |p: &egui::Painter, r: Rect| {
                let ground = Rect::from_center_size(r.center(), Vec2::splat(36.0));
                p.rect_filled(ground, 8.0, CHOSEN);
                icon(p, r.center(), picture, 16.0, SOFT);
            };
            let chosen = self.choice == Some(one);
            if look::tile(ui, place, name, about, chosen, paint).clicked() {
                choice = Some(one);
            }
        }
        choice
    }

    /// Where it goes. True to choose another folder.
    fn folder(&self, ui: &Ui, whole: Rect, y: f32) -> bool {
        let p = ui.painter();
        let says = format!(
            "It goes into {}. The examples are yours to use and change, with credit (CC BY 4.0).",
            plain(&self.home)
        );
        let words = p.layout_no_wrap(says.clone(), look::font(TEXT, SMALL), MUTED);
        let name = "Change folder";
        let wide = look::button_width(p, name, false);
        let all = words.size().x + wide;
        let left = whole.center().x - all / 2.0;
        let r = Rect::from_min_size(pos2(left, y + 14.0 - words.size().y / 2.0), words.size());
        heard(ui, r, &says);
        p.galley(r.min, words, MUTED);
        let r = Rect::from_min_size(pos2(r.right(), y), vec2(wide, look::BUTTON));
        look::button(ui, r, None, name, Weight::Quiet).clicked()
    }
}

/// What somebody is known for.
fn first_act(who: usize) -> Act {
    match who {
        KIRANA => Act::Play("wave"),
        GUPALA => Act::Play("raung"),
        JALAK => Act::Play("sing"),
        NAGA => Act::Strike,
        _ => Act::Jump,
    }
}

/// From 0 to 1, soft at both ends.
fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The ground in a small stage, as on the start screen.
fn foot(window: Rect) -> Pos2 {
    pos2(
        window.center().x,
        window.top() + (window.height() * 0.88).round(),
    )
}

/// The wall and the ground of a small stage.
fn wall(p: &egui::Painter, r: Rect, color: Color32) {
    p.rect_filled(r, look::TILE, color);
    let ground = r.with_min_y(r.top() + (r.height() * 0.8).round());
    let low = look::TILE as u8;
    let round = CornerRadius {
        nw: 0,
        ne: 0,
        sw: low,
        se: low,
    };
    p.rect_filled(ground, round, Color32::from_black_alpha(52));
}

/// A soft light, brightest in its middle.
fn glow(p: &egui::Painter, at: Pos2, size: Vec2, color: Color32) {
    const AROUND: u32 = 40;
    const RINGS: u32 = 6;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(at, color);
    for ring in 1..=RINGS {
        let far = ring as f32 / RINGS as f32;
        let part = (1.0 - far * far) * (1.0 - far * far);
        for i in 0..AROUND {
            let way = Vec2::angled(std::f32::consts::TAU * i as f32 / AROUND as f32);
            mesh.colored_vertex(at + way * size * far, color.gamma_multiply(part));
        }
    }
    let point = |ring: u32, i: u32| match ring {
        0 => 0,
        _ => 1 + (ring - 1) * AROUND + i % AROUND,
    };
    for ring in 0..RINGS {
        for i in 0..AROUND {
            let [a, b] = [point(ring, i), point(ring, i + 1)];
            let [c, d] = [point(ring + 1, i), point(ring + 1, i + 1)];
            mesh.add_triangle(a, c, d);
            mesh.add_triangle(a, b, d);
        }
    }
    p.add(Shape::mesh(mesh));
}

/// For who does not see it.
fn heard(ui: &Ui, r: Rect, says: &str) {
    let id = ui.scope_id().with(("words", says));
    let response = ui.interact(r, id, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, says));
}

/// The title of a step and its sentence. Gives where they end.
fn title(ui: &Ui, plan: &Plan, name: &str, words: &str, size: f32) -> f32 {
    let p = ui.painter();
    let x = plan.whole.center().x;
    let at = pos2(x, plan.top + size / 2.0);
    let r = look::text(p, at, Align2::CENTER_CENTER, name, MEDIUM, size, BRIGHT);
    heard(ui, r, name);
    let at = pos2(x, plan.top + size + 22.0);
    let r = look::text(p, at, Align2::CENTER_CENTER, words, TEXT, WORDS, SOFT);
    heard(ui, r, words);
    r.bottom()
}

/// The way back, the button that leads on if it has a name, and the way out, one below the other at `y`.
fn leads(ui: &Ui, whole: Rect, y: f32, back: bool, name: &str) -> Option<Go> {
    let p = ui.painter();
    let (x, mut go) = (whole.center().x, None);
    let square = Vec2::splat(look::LARGE);
    let on = match name {
        "" => Vec2::ZERO,
        _ => look::large(p, name, true),
    };
    let gap = if on.x > 0.0 { 14.0 } else { 0.0 };
    // Under the middle of the page lies the button that leads on, and the way back beside it.
    let left = match back {
        true => x - (square.x + gap + on.x) / 2.0,
        false => x - on.x / 2.0 - square.x - gap,
    };
    if back {
        let r = Rect::from_min_size(pos2(left, y), square);
        if look::back(ui, r).clicked() {
            go = Some(Go::Back);
        }
    }
    if on.x > 0.0 {
        let r = Rect::from_min_size(pos2(left + square.x + gap, y), on);
        if look::button(ui, r, Some("arrow-right"), name, Weight::Solid).clicked() {
            go = Some(Go::On);
        }
    }
    let name = "Skip for now";
    let size = vec2(look::button_width(p, name, false), look::BUTTON);
    let at = pos2(x - size.x / 2.0, y + look::LARGE + 8.0);
    if look::button(ui, Rect::from_min_size(at, size), None, name, Weight::Quiet).clicked() {
        go = Some(Go::Skip);
    }
    go
}

// --- the agents ----------------------------------------------------------------

/// One line of the list.
struct Line {
    id: String,
    name: String,
    about: String,
    color: Color32,
    kind: Kind,
}

#[derive(PartialEq)]
enum Kind {
    /// It can be connected.
    Here,
    /// It is in use.
    Used,
    /// This line installs it, or what it needs.
    Install(&'static str),
    Missing,
}

/// Those that are here first, and then those that could be.
fn lines(chat: &Chat) -> Vec<Line> {
    let mut out: Vec<Line> = vec![];
    for agent in &chat.found.agents {
        let used = chat.uses(&agent.id);
        let fault = chat.fault_now().filter(|_| chat.phase() == Phase::Off);
        let (about, color) = match (used, chat.phase(), fault) {
            (false, ..) => ("On this computer", MUTED),
            (_, Phase::Starts, _) => ("Is starting", SOFT),
            (_, Phase::Ready | Phase::Works, _) => ("Connected, and it answers", GOOD),
            (_, _, Some((text, _))) => (text, HIT),
            _ => ("Starts with your first message", MUTED),
        };
        out.push(Line {
            id: agent.id.clone(),
            name: agent.name.clone(),
            about: about.into(),
            color,
            kind: if used { Kind::Used } else { Kind::Here },
        });
    }
    for maker in &MAKERS {
        let lacks = chat.found.lacking.iter().any(|m| m.id == maker.id);
        if chat.found.agents.iter().any(|a| a.id == maker.id) {
            continue;
        }
        let (about, kind) = match (lacks, maker.install) {
            (true, line) => (
                "Is here, and needs one more program".into(),
                Kind::Install(line),
            ),
            (_, "") => (
                format!("Found by its command, {}", maker.program),
                Kind::Missing,
            ),
            (_, line) => (line.to_string(), Kind::Install(line)),
        };
        let line = Line {
            id: maker.id.into(),
            name: maker.name.into(),
            about,
            color: MUTED,
            kind,
        };
        match lacks {
            true => out.insert(chat.found.agents.len(), line),
            false => out.push(line),
        }
    }
    out
}

/// The line for a terminal that helps the agent in use.
fn help(chat: &Chat) -> Option<&str> {
    let fault = chat.fault_now().filter(|_| chat.phase() == Phase::Off);
    fault.and_then(|f| f.1)
}

fn rows_high(chat: &Chat) -> f32 {
    let more = if help(chat).is_some() { 40.0 } else { 0.0 };
    HEAD + lines(chat).len() as f32 * ROW + more + 14.0
}

/// The agents, and beside them the models of the one in use once it has said which it has.
fn agents(ui: &mut Ui, r: Rect, chat: &Chat) -> Option<Wish> {
    let models = chat.models();
    let list = match models {
        Some(_) => r.with_max_x(r.center().x - BETWEEN / 2.0),
        None => r,
    };
    let mut wish = None;
    let (about, color) = match chat.found.bonekit {
        Some(_) => ("Bonekit brings no model, no key and no account.", MUTED),
        None => (
            "The program bonekit is missing. It belongs beside this editor.",
            HIT,
        ),
    };
    let all = lines(chat);
    let line = help(chat);
    let high = all.len() as f32 * ROW + if line.is_some() { 40.0 } else { 0.0 };
    column(ui, list, "Agent", about, color, high, |ui, mut y, r| {
        for one in &all {
            let row = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), ROW));
            y = row.bottom();
            wish = wish.take().or(agent(ui, row, one, chat.phase()));
            if let Some(line) = line.filter(|_| one.kind == Kind::Used) {
                let place = Rect::from_min_size(
                    row.left_bottom() - vec2(-PAD, 2.0),
                    vec2(r.width() - 2.0 * PAD, 30.0),
                );
                let words =
                    ui.painter()
                        .layout_no_wrap(line.into(), look::font(TEXT, SIZE), BRIGHT);
                terminal(ui, place, line, words);
                y += 40.0;
            }
        }
    });
    if let Some(models) = models {
        let place = r.with_min_x(r.center().x + BETWEEN / 2.0);
        let high = models.all.len() as f32 * ROW;
        let about = "Of the agent in use, for every new conversation.";
        column(ui, place, "Model", about, MUTED, high, |ui, mut y, r| {
            for [value, name] in &models.all {
                let row = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), ROW));
                y = row.bottom();
                let on = *value == models.now;
                let response = look::press(ui, row.shrink2(vec2(6.0, 3.0)), name, Some(on));
                let p = ui.painter();
                look::hair_across(p, row.x_range().shrink(PAD), row.top(), LINE);
                if response.hovered() {
                    p.rect_filled(response.rect, 8.0, look::HOVER);
                }
                let at = row.left_center() + vec2(PAD, 0.0);
                let color = if on || response.hovered() {
                    BRIGHT
                } else {
                    SOFT
                };
                look::text(p, at, Align2::LEFT_CENTER, name, MEDIUM, SIZE, color);
                if on {
                    icon(
                        p,
                        row.right_center() - vec2(PAD + 8.0, 0.0),
                        "check",
                        15.0,
                        BRIGHT,
                    );
                }
                look::focus(p, &response, response.rect, 8.0);
                if response.clicked() && !on {
                    wish = Some(Wish::Model(value.clone()));
                }
            }
        });
    }
    wish
}

/// A card with a head, and rows below it that scroll when there is no room for all of them.
fn column(
    ui: &mut Ui,
    r: Rect,
    name: &str,
    about: &str,
    color: Color32,
    high: f32,
    rows: impl FnOnce(&mut Ui, f32, Rect),
) {
    ui.painter().add(look::card(r));
    let p = ui.painter();
    let at = r.min + vec2(PAD, 25.0);
    look::text(p, at, Align2::LEFT_CENTER, name, MEDIUM, 14.0, BRIGHT);
    let font = look::font(TEXT, SMALL);
    let words = p.layout(about.into(), font, color, r.width() - 2.0 * PAD);
    let place = Rect::from_min_size(r.min + vec2(PAD, 37.0), words.size());
    heard(ui, place, &format!("{name}. {about}"));
    ui.painter().galley(place.min, words, color);
    let body = r.with_min_y(r.top() + HEAD).with_max_y(r.bottom() - 14.0);
    let mut inside = ui.new_child(UiBuilder::new().max_rect(body).id_salt(name));
    inside.shrink_clip_rect(body);
    let area = ScrollArea::vertical().auto_shrink(false);
    let list = area.show(&mut inside, |ui| {
        let top = ui.cursor().top();
        ui.allocate_space(vec2(body.width(), high));
        rows(ui, top, body);
    });
    look::fade(inside.painter(), &list, look::RAISED);
}

fn agent(ui: &mut Ui, row: Rect, one: &Line, phase: Phase) -> Option<Wish> {
    let p = ui.painter().clone();
    look::hair_across(&p, row.x_range().shrink(PAD), row.top(), LINE);
    let here = matches!(one.kind, Kind::Here | Kind::Used);
    // The first letter: the signs of the makers belong to them.
    let sign = Rect::from_center_size(row.left_center() + vec2(PAD + 15.0, 0.0), Vec2::splat(30.0));
    p.rect_filled(sign, 8.0, if here { CHOSEN } else { WELL });
    let letter = one
        .name
        .chars()
        .next()
        .unwrap_or(' ')
        .to_uppercase()
        .to_string();
    let color = if here { BRIGHT } else { MUTED };
    look::text(
        &p,
        sign.center(),
        Align2::CENTER_CENTER,
        &letter,
        MEDIUM,
        14.0,
        color,
    );
    let name = if one.kind == Kind::Used {
        "Check"
    } else {
        "Connect"
    };
    let wide = match one.kind {
        Kind::Here | Kind::Used => look::button_width(&p, name, false),
        Kind::Install(_) => look::BUTTON,
        Kind::Missing => 0.0,
    };
    let size = vec2(wide, look::BUTTON);
    let place = Rect::from_min_size(row.right_center() - vec2(PAD + wide, size.y / 2.0), size);
    let words = Rect::from_min_max(
        pos2(sign.right() + 12.0, row.top()),
        pos2(place.left() - 10.0, row.bottom()),
    );
    let q = p.with_clip_rect(p.clip_rect().intersect(words));
    let at = words.left_center() - vec2(0.0, 8.5);
    look::text(
        &q,
        at,
        Align2::LEFT_CENTER,
        &one.name,
        MEDIUM,
        SIZE,
        if here { BRIGHT } else { SOFT },
    );
    let at = words.left_center() + vec2(0.0, 9.0);
    look::text(
        &q,
        at,
        Align2::LEFT_CENTER,
        &one.about,
        TEXT,
        SMALL,
        one.color,
    );
    heard(ui, words, &format!("{}. {}", one.name, one.about));
    match one.kind {
        Kind::Used if phase == Phase::Starts => spinner(ui, place.center()),
        Kind::Used if phase == Phase::Works => {}
        Kind::Used => {
            if look::button(ui, place, None, name, Weight::Ghost).clicked() {
                return Some(Wish::Check);
            }
        }
        Kind::Here => {
            // Those of several rows have the same word on them.
            let says = format!("Connect {}", one.name);
            let inside = ui.new_child(UiBuilder::new().max_rect(place).id_salt(&says));
            let response = look::button(&inside, place, None, name, Weight::Ghost);
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &says));
            if response.clicked() {
                return Some(Wish::Connect(one.id.clone()));
            }
        }
        Kind::Install(line) => {
            if look::tool(ui, place, "copy", &format!("Copy {line}"), "", None).clicked() {
                ui.ctx().copy_text(line.into());
            }
        }
        Kind::Missing => {}
    }
    None
}

// --- the keys ------------------------------------------------------------------

/// The names that the settings have for the keys of the last step.
const WORTH: [&str; 4] = ["Play and pause", "Watch, Joints, Pose", "Undo", "Save"];

fn keys_of(name: &str) -> Option<&'static str> {
    let mut all = KEYS.iter().flat_map(|group| group.1);
    all.find(|key| key.0 == name).map(|key| key.1)
}

fn shortcuts(ui: &Ui, r: Rect) {
    let p = ui.painter();
    p.add(look::card(r));
    let inner = r.shrink(PAD);
    let count = WORTH.len() as f32;
    let wide = (inner.width() - BETWEEN * (count - 1.0)) / count;
    for (i, name) in WORTH.into_iter().enumerate() {
        let x = inner.left() + i as f32 * (wide + BETWEEN);
        let place = Rect::from_min_size(pos2(x, inner.top()), vec2(wide, inner.height() - 30.0));
        p.rect_filled(place, look::TILE, WELL);
        let edge = egui::Stroke::new(1.0, EDGE);
        p.rect_stroke(place, look::TILE, edge, egui::StrokeKind::Inside);
        let keys = look::keys(keys_of(name).unwrap_or_default());
        let caps = look::caps(&keys);
        let one = |way: &Vec<&str>| way.iter().map(|k| look::cap_width(p, k) + 4.0).sum::<f32>();
        let all: f32 = caps.iter().map(one).sum::<f32>() - 4.0 + 8.0 * (caps.len() - 1) as f32;
        look::keycaps(p, place.center() + vec2(all / 2.0, 0.0), &keys);
        let at = pos2(place.center().x, place.bottom() + 19.0);
        look::text(p, at, Align2::CENTER_CENTER, name, MEDIUM, SIZE, SOFT);
        heard(ui, place, &format!("{name}: {keys}"));
    }
}

/// A folder as people write it, with ~ for their own one.
fn plain(folder: &Path) -> String {
    let own = std::env::home_dir().filter(|h| h.parent().is_some());
    match own.and_then(|own| Some(folder.strip_prefix(own).ok()?.to_path_buf())) {
        Some(rest) => Path::new("~").join(rest).display().to_string(),
        None => folder.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_are_those_of_the_settings() {
        for name in WORTH {
            assert!(keys_of(name).is_some(), "{name}");
        }
    }
}
