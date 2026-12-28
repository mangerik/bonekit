//! The welcome of the first start: five steps, and the example characters around them. They come on when the light does,
//! step aside for what has to be chosen, walk behind the card and stand in its windows when one of them is wanted, and
//! leap out of it at the end.

use std::path::{Path, PathBuf};

use eframe::egui::{
    self, Align2, Color32, CornerRadius, Key, Mesh, Modifiers, Pos2, Rect, Role, ScrollArea, Sense,
    Shape, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use crate::acp;
use crate::agents::{MAKERS, SERVICE};
use crate::brands;
use crate::cast::{Act, Cast, EXAMPLES, GUPALA, JALAK, KIRANA, NAGA, OREN, Player};
use crate::chat::service::{Act as Does, Card};
use crate::chat::{Chat, Models, Phase};
use crate::chat_panel::{self, spinner, terminal};
use crate::draw::art;
use crate::icons::icon;
use crate::look::{
    self, BRIGHT, EDGE, GOOD, HIT, LINE, MEDIUM, MUTED, PAD, SIZE, SMALL, SOFT, TEXT, WELL, Weight,
};
use crate::paint::Painter;
use crate::preferences::{KEYS, Now, Wish, sizes};
use crate::settings::{self, Motion};
use crate::stage;
use crate::tabs;
use crate::thing;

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
    /// An empty canvas to draw on.
    Canvas,
    New,
    Mascot,
    Component,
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
const LIST: f32 = 540.0;
/// The least that the card of a sign-in is wide.
const SIGN_IN: f32 = 480.0;
const BOTH: f32 = 760.0;
const FIRST: f32 = 900.0;
const BETWEEN: f32 = 12.0;
/// A row of the agents that are here, of the others and of the models, the line that folds the others, and the head
/// above all of them.
const HERE: f32 = 74.0;
const ROW: f32 = 49.0;
const FOLD: f32 = 46.0;
const HEAD: f32 = 74.0;
/// How wide a narrow window uses at most, and how high it is where the buttons lie in one line.
const NARROW: f32 = 1120.0;
const BAR: f32 = 14.0 + look::LARGE;
/// What stays free between a character and the card.
const BESIDE: f32 = 14.0;

/// Who stands where when all of them are there, from left to right in heights of Kirana, and who is painted first.
const LINE_UP: [(usize, f32); 5] = [
    (JALAK, -1.84),
    (KIRANA, -0.95),
    (GUPALA, 0.0),
    (OREN, 1.02),
    (NAGA, 1.92),
];
/// How many figures walk on the sheet of the fourth step.
const FIGURES: usize = 3;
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
    /// For the pictures of the fourth step: the figure that every character begins as, some of them in a row, and the
    /// mascot on a page and in an app. Then where the line lies between bones and drawing, and which one is pointed at.
    figures: Vec<Player>,
    mascots: Vec<Player>,
    line: f32,
    over: [bool; 4],
    /// Seconds until somebody does something without being asked, who that is, and who is looked at for how long.
    pause: f64,
    next: usize,
    star: Option<(usize, f64)>,
    choice: Option<Choice>,
    /// This step was reached with the keyboard.
    keyed: bool,
    /// Whether the agents that are not here are listed too, and how high the list is while it grows.
    others: bool,
    high: f32,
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
    /// In a narrow window: where the buttons lie, and the column beside the card if there is one.
    bar: Option<Rect>,
    column: Option<Rect>,
}

impl Plan {
    fn x(&self, at: f32) -> f32 {
        at - self.whole.center().x
    }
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
            figures: vec![],
            mascots: vec![],
            line: 0.5,
            over: [false; 4],
            pause: 0.0,
            next: 0,
            star: None,
            choice: None,
            keyed: false,
            others: false,
            high: 0.0,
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

    /// Whoever was painted on the stage last, with the box around all of it.
    pub fn seen(&self) -> Vec<(&'static str, Rect)> {
        let all = self.cast.players.iter().enumerate();
        let all = all.filter(|(i, p)| !self.inside[*i] && p.waits <= 0.0);
        all.map(|(i, p)| (EXAMPLES[i].name, p.seen)).collect()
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
        let high = match now.chat.sign_in_card() {
            Some(card) => sign_in_high(ui, &card),
            None => agents_high(now.chat, self.others),
        };
        self.high = match calm || self.high == 0.0 {
            true => high,
            false => self.high + (high - self.high) * (14.0 * dt).min(1.0),
        };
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
        if plan.column.is_some() {
            // Whoever walks through behind the card would be seen between the buttons.
            let r = whole.with_min_x(plan.card.left());
            let color = WELL.gamma_multiply(shown);
            ui.painter().rect_filled(r, 0.0, color);
            let edge = r.with_max_x(r.left()).with_min_x(r.left() - BESIDE);
            tabs::fade(ui.painter(), edge, [Color32::TRANSPARENT, color]);
        }
        let mut page = ui.new_child(UiBuilder::new().max_rect(whole).id_salt(self.step()));
        page.set_opacity(shown);
        let plan = Plan {
            top: plan.top + 14.0 * (1.0 - shown),
            card: plan.card.translate(vec2(0.0, 14.0 * (1.0 - shown))),
            bar: plan
                .bar
                .map(|r| r.translate(vec2(0.0, 14.0 * (1.0 - shown)))),
            ..plan
        };
        let mut asked = None;
        let mut go = self.keys(ui, asks);
        self.keyed |= matches!(go, Some(Go::On));
        match self.step {
            Step::Hello => {
                let words = "Characters, mascots and UI that move, for the web and Godot 4.";
                let y = title(&page, &plan, "Welcome to Bonekit", words, LARGE);
                go = go.or(leads(&page, &plan, y + 26.0, false, "Get started"));
            }
            Step::Yours => {
                let words = "Set what suits you. All of it is in the settings too.";
                title(&page, &plan, "Make it yours", words, TITLE);
                asked = self.yours(&page, painter, plan.card, now).map(Asked::Wish);
                if asked.is_some() && !calm {
                    self.cheer(false);
                }
                let y = plan.card.bottom() + 24.0;
                go = go.or(leads(&page, &plan, y, true, "Continue"));
            }
            Step::Agent => {
                let none = now.chat.found.agents.is_empty();
                let words = match none {
                    true if now.chat.service_shown() => {
                        "With your own agent, making from words is free and needs no account. Bonekit AI needs an account and credits."
                    }
                    true => {
                        "None is on this computer yet. Everything but making from words works without."
                    }
                    false => {
                        "It draws and animates what you describe. Everything else works without one."
                    }
                };
                title(&page, &plan, "Choose your agent", words, TITLE);
                let two = plan.column.is_some();
                asked = agents(&mut page, plan.card, two, now.chat, &mut self.others);
                let y = plan.card.bottom() + 24.0;
                go = go.or(leads(&page, &plan, y, true, "Continue"));
            }
            Step::First => {
                let words = "Open an example, or make your own.";
                title(&page, &plan, "Make something that moves", words, TITLE);
                if let Some(choice) = self.first(&page, painter, plan.card, now.chat, calm) {
                    self.choice = Some(choice);
                    go = Some(Go::On);
                }
                let y = match plan.bar {
                    Some(bar) => bar.center().y - look::BUTTON / 2.0,
                    None => plan.card.bottom() + 8.0,
                };
                if self.folder(&page, &plan, y) {
                    asked = Some(Asked::Home);
                }
                go = go.or(leads(&page, &plan, y + 40.0, true, ""));
            }
            Step::Ready => {
                let words = "A few keys worth knowing. All of them are in the settings.";
                title(&page, &plan, "You are all set", words, LARGE);
                shortcuts(&page, plan.card, plan.bar.is_some());
                let name = match self.choice {
                    Some(Choice::Example(i)) => format!("Open {}", EXAMPLES[i].name),
                    Some(Choice::Canvas) => "Start drawing".into(),
                    // The finished ones need nobody who draws.
                    Some(Choice::Component) if now.chat.agent().is_none() => {
                        "Choose a component".into()
                    }
                    Some(Choice::Component) => "Describe your component".into(),
                    // Nobody else could draw it.
                    _ if now.chat.agent().is_none() => "Connect an agent".into(),
                    Some(Choice::Mascot) => "Describe your mascot".into(),
                    _ => "Describe your character".into(),
                };
                let y = plan.card.bottom() + 24.0;
                go = go.or(leads(&page, &plan, y, true, &name));
                if let Some(trouble) = &self.trouble {
                    // In a narrow window there is no room below, but between the buttons.
                    let below = pos2(whole.center().x, y + 92.0);
                    let at = plan.bar.map_or(below, |bar| bar.center());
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
            // Beside a column nobody has to pass behind the buttons.
            let column = narrow(whole) && self.beside().is_some();
            let side = self.side(i).map(|side| if column { -1.0 } else { side });
            let player = &mut self.cast.players[i];
            player.plan.clear();
            player.waits = 0.0;
            let far = edge + 0.6 * player.tall();
            if let Some(side) = side.filter(|_| !self.inside[i] && player.at().x.abs() > edge) {
                player.put(vec2(far * side, 0.0));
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
                bar: None,
                column: None,
            };
        }
        if narrow(whole) {
            return self.narrow(whole, rim, chat);
        }
        let free = h - 2.0 * rim - words - ends;
        let (wide, high, tall) = match self.step {
            Step::Hello | Step::Yours => (
                CARD,
                236.0 + 2.0 * ((free - 236.0) / 2.0).clamp(52.0, 112.0),
                0.0,
            ),
            Step::Agent => match models_of(chat) {
                Some(models) => {
                    let high = self.high.max(models_high(models)).min(520.0);
                    // Beside both cards there is still room for somebody.
                    let high = high + service_high(chat);
                    (BOTH.min(w - 500.0), high.min(free), 0.0)
                }
                None => {
                    let high = self.high.min(620.0) + service_high(chat);
                    (LIST, high.min(free), 0.0)
                }
            },
            Step::First => (
                FIRST,
                136.0 + (free - 40.0 - 136.0).clamp(200.0, 390.0),
                0.0,
            ),
            Step::Ready => {
                let tall = (h - 2.0 * rim - words - ends - 204.0).min(0.42 * h) / 1.5;
                (CARD, 158.0, tall.min(0.2 * w).min(280.0))
            }
        };
        let more = if self.step == Step::First { 40.0 } else { 0.0 };
        let above = if tall > 0.0 { 1.5 * tall + 46.0 } else { 0.0 };
        let all = above + words + high + more + ends;
        let top = whole.top() + ((h - all) / 2.0).max(rim);
        let card = middle(wide, top + above + words, high);
        let (ground, tall) = match tall > 0.0 {
            true => (top + 1.5 * tall, tall),
            // Beside the card, as large as there is room for with all that they do.
            false => {
                let tall = (0.97 * (w - wide) / 2.0 / self.span()).min(0.36 * h);
                (
                    (card.bottom() + 24.0).min(whole.bottom() - 60.0),
                    tall.min(320.0),
                )
            }
        };
        Plan {
            whole,
            top: top + above,
            card,
            ground,
            tall,
            bar: None,
            column: None,
        }
    }

    /// The same for a window with little room. What has to be chosen lies on the right, as high as the window, and the
    /// words and the characters have the left for themselves. The buttons lie in one line below the card.
    fn narrow(&self, whole: Rect, rim: f32, chat: &Chat) -> Plan {
        let [w, h] = [whole.width(), whole.height()];
        let wide = w.min(NARROW) - 56.0;
        let most = h - 2.0 * rim - BAR;
        let low = |card: Rect| {
            let left = pos2(card.left(), card.bottom() + 14.0);
            Some(Rect::from_min_size(left, vec2(card.width(), look::LARGE)))
        };
        let x = whole.center().x;
        if self.beside().is_none() {
            let words = if self.step == Step::First { 70.0 } else { 82.0 };
            let tall = ((most - words - 54.0 - 42.0) / 1.5).min(0.2 * w).min(280.0);
            let (above, high) = match self.step {
                Step::First => (0.0, (most - words).min(136.0 + 360.0)),
                _ => (1.5 * tall + 42.0, 54.0),
            };
            let all = above + words + high + BAR;
            let top = whole.top() + ((h - all) / 2.0).max(rim).round();
            let first = pos2(x - wide / 2.0, top + above + words);
            let card = Rect::from_min_size(first.round(), vec2(wide.round(), high.round()));
            return Plan {
                whole,
                top: top + above,
                card,
                ground: top + 1.5 * tall,
                tall,
                bar: low(card),
                column: None,
            };
        }
        let right = x + wide / 2.0;
        // The cat with its tail needs more of the width.
        let (card, two) = match self.step {
            Step::Yours => ((0.55 * wide).clamp(480.0, 560.0), 1.95),
            _ => (480.0, 2.5),
        };
        let high = match self.step {
            Step::Yours => 460.0,
            _ => {
                let models = models_of(chat).map(models_high);
                self.high + models.map_or(0.0, |m| m + BETWEEN) + service_high(chat)
            }
        };
        let high = high.min(most).round();
        let top = whole.top() + ((h - high - BAR) / 2.0).round();
        let card = Rect::from_min_size(pos2((right - card).round(), top), vec2(card, high));
        // The column does not follow the card, which may be lower.
        let all = (h - 2.0 * rim).min(620.0);
        let column = Rect::from_min_max(
            pos2(x - wide / 2.0, whole.center().y - all / 2.0),
            pos2(card.left() - 28.0, whole.center().y + all / 2.0),
        );
        let ground = column.bottom() - 26.0;
        let room = ground - column.top() - 104.0;
        Plan {
            whole,
            top: column.top(),
            card,
            ground,
            tall: ((card.left() - BESIDE - whole.left().max(x - NARROW / 2.0)) / two)
                .min(room / 1.6),
            bar: low(card),
            column: Some(column),
        }
    }

    /// Who stands beside the card of this step, on the left and on the right. The guardian needs the whole stage.
    fn beside(&self) -> Option<[usize; 2]> {
        match self.step {
            Step::Yours => Some([KIRANA, NAGA]),
            Step::Agent => Some([JALAK, OREN]),
            _ => None,
        }
    }

    /// From where somebody comes on, -1 or 1, and None if it is not there in this step.
    fn side(&self, who: usize) -> Option<f32> {
        match self.beside() {
            Some([left, _]) if who == left => Some(-1.0),
            Some([_, right]) if who == right => Some(1.0),
            None if self.step != Step::First => {
                let x = LINE_UP.iter().find(|l| l.0 == who).map_or(0.0, |l| l.1);
                Some(if x < 0.0 { -1.0 } else { 1.0 })
            }
            _ => None,
        }
    }

    /// How far it goes behind it and before it with all that it does, in heights of Kirana.
    fn reaches(&self, who: usize) -> [f32; 2] {
        let Some(player) = self.cast.players.get(who) else {
            return [0.8; 2];
        };
        let part = (player.natural() / self.kirana()) as f32;
        player.reaches().map(|far| far * part)
    }

    /// The room that the wider one of those beside the card needs, in heights of Kirana.
    fn span(&self) -> f32 {
        let two = self.beside().unwrap_or([KIRANA; 2]);
        let all = two.map(|who| self.reaches(who).iter().sum());
        f32::max(all[0], all[1])
    }

    /// Where somebody stands on the stage in this step, from its middle, and which way it faces. None if not there.
    fn wanted(&self, who: usize, plan: &Plan) -> Option<(f32, f64)> {
        let side = self.side(who)?;
        let inwards = |x: f32| if x < 0.0 { 1.0 } else { -1.0 };
        if self.beside().is_some() {
            let edge = plan.whole.width() / 2.0;
            let [back, front] = self.reaches(who).map(|far| far * plan.tall);
            let x = match plan.column {
                // At both ends of the column.
                Some(_) if side < 0.0 => back - edge.min(NARROW / 2.0),
                Some(_) => plan.x(plan.card.left()) - BESIDE - back,
                // All that it does is in the middle of what is free beside the card.
                None => {
                    let wing = edge - plan.card.width() / 2.0;
                    side * (edge - back - (wing - back - front) / 2.0)
                }
            };
            return Some((x, f64::from(-side)));
        }
        let place = LINE_UP.iter().position(|l| l.0 == who).unwrap_or(0);
        if self.step == Step::Hello {
            let x = LINE_UP[place].1 * plan.tall;
            return Some((x, if who == GUPALA { 1.0 } else { inwards(x) }));
        }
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
        let x = LINE_UP[place].1 * plan.tall;
        Some((x, if place == 2 { 1.0 } else { inwards(x) }))
    }

    /// How much is free on both sides of somebody who stands at `x`, and above it.
    fn room(&self, who: usize, x: f32, plan: &Plan) -> [f32; 3] {
        let edge = plan.whole.width() / 2.0;
        let up = plan.ground - plan.whole.top();
        let [low, high] = match (self.beside(), plan.column) {
            (Some(_), Some(_)) => {
                // She is not to stand in the fire.
                let she = self.wanted(KIRANA, plan).filter(|_| who == NAGA);
                let low = she.map_or(-edge, |she| she.0 + 0.3 * plan.tall);
                [low, plan.x(plan.card.left())]
            }
            (Some(_), None) if x < 0.0 => [-edge, plan.x(plan.card.left())],
            (Some(_), None) => [plan.x(plan.card.right()), edge],
            _ => [-edge, edge],
        };
        // Its mark is on whole px only by chance.
        [x - low + 1.0, high - x + 1.0, up]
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
        let [figure, mascot] = [0, 1].map(|i| &self.cast.own[i]);
        self.figures = (0..FIGURES).map(|_| figure.twin()).collect();
        self.mascots = (0..2).map(|_| mascot.twin()).collect();
        for (i, player) in self.figures.iter_mut().enumerate() {
            // One step after the other, as on a sheet with drawings.
            player.waits = 0.13 * i as f64;
        }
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
            let wanted = self.wanted(i, plan);
            let room = wanted.map(|(x, _)| self.room(i, x, plan));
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
            // A window may cut a tail, but not half of a fire.
            let framed = [
                0.5 * window.width(),
                0.5 * window.width(),
                0.88 * window.height(),
            ];
            player.room = match (self.inside[i], room) {
                (true, _) => framed.map(|room| 1.3 * room),
                (_, room) => room.unwrap_or([f32::INFINITY; 3]),
            };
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
        if self.step == Step::First {
            for player in &mut self.figures {
                player.mark = if calm { 0.0 } else { f64::INFINITY };
                match calm {
                    true => player.stand(),
                    false => player.pass(dt, None),
                }
            }
            for (i, player) in self.mascots.iter_mut().enumerate() {
                if calm {
                    player.stand();
                    continue;
                }
                if player.plan.is_empty() {
                    player.plan = vec![(2.6 + 1.7 * i as f64, Act::Play("wave"))];
                }
                player.pass(dt, None);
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
            let there = self.inside[i] || self.side(i).is_some();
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
            let there = self.side(i).is_some();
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
        let (sizes, on) = sizes(now.size);
        let names: Vec<&str> = sizes.iter().map(|s| &s.1[..]).collect();
        let size = vec2(look::choices_width(p, &names, false), look::BUTTON);
        let place = Rect::from_min_size(pos2(inner.right() - size.x, low + 10.0), size);
        if let Some(i) = look::choices(ui, place, &names, &[], &[], on) {
            wish = Some(Wish::Size(sizes[i].0));
        }
        wish
    }

    /// The examples in their windows, and the two ways to a character of one's own.
    fn first(
        &mut self,
        ui: &Ui,
        painter: &Painter,
        r: Rect,
        chat: &Chat,
        calm: bool,
    ) -> Option<Choice> {
        ui.painter().add(look::card(r));
        let mut choice = None;
        let inner = r.shrink(PAD);
        let count = EXAMPLES.len() as f32;
        let wide = (inner.width() - BETWEEN * (count - 1.0)) / count;
        // Below a name there is some room already.
        let pictures = inner.height() + 8.0 - 2.0 * look::UNDER - 8.0;
        let high = (0.6 * pictures).min(196.0).round() + look::UNDER;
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
        let wide = (inner.width() - 3.0 * BETWEEN) / 4.0;
        let about = |words| match chat.found.agents.is_empty() {
            true => "Needs an agent",
            false => words,
        };
        let own = [
            (Choice::Canvas, "Blank canvas", "Draw it yourself"),
            (
                Choice::Component,
                "UI component",
                match chat.found.agents.is_empty() {
                    true => "Take a finished one",
                    false => "From words, for a page",
                },
            ),
            (
                Choice::New,
                "Your own character",
                about("From words, for a game"),
            ),
            (Choice::Mascot, "A mascot", about("From words, for an app")),
        ];
        for (n, (one, name, about)) in own.into_iter().enumerate() {
            let x = inner.left() + n as f32 * (wide + BETWEEN);
            let size = vec2(wide, inner.height() - high);
            let place = Rect::from_min_size(pos2(x, inner.bottom() - size.y + 8.0), size);
            let chosen = self.choice == Some(one);
            let paint = |p: &egui::Painter, r: Rect| match one {
                Choice::Component => self.controls(ui, painter, p, r, calm),
                Choice::Mascot => self.page(painter, p, r),
                Choice::Canvas => art::paint(p, r.shrink2(vec2(8.0, 10.0))),
                _ => self.sheet(ui, painter, p, r, calm),
            };
            let response = look::tile(ui, place, name, about, chosen, paint);
            // Whoever is pointed at answers.
            let over = response.hovered() || response.has_focus();
            if over && !self.over[n] && one == Choice::Mascot {
                for (i, player) in self.mascots.iter_mut().enumerate() {
                    player.plan = vec![(0.12 * i as f64, Act::Play("cheer"))];
                }
            }
            self.over[n] = over;
            if response.clicked() {
                choice = Some(one);
            }
        }
        choice
    }

    /// What is drawn for a page: a switch and a heart that go on and off, and a slider that follows the pointer. All of
    /// them answer when they are pointed at.
    fn controls(&mut self, ui: &Ui, painter: &Painter, p: &egui::Painter, r: Rect, calm: bool) {
        p.rect_filled(r, look::TILE, look::SHEET);
        let pointer = ui
            .input(|i| i.pointer.hover_pos())
            .filter(|at| r.contains(*at));
        let dt = f64::from(ui.input(|i| i.stable_dt).min(0.05));
        let part = |x: f32, y: f32, wide: f32, high: f32| {
            let size = r.size() * vec2(wide, high);
            Rect::from_center_size(r.min + r.size() * vec2(x, y), size)
        };
        let places = [
            part(0.35, 0.36, 0.4, 0.4),
            part(0.72, 0.36, 0.3, 0.42),
            part(0.5, 0.76, 0.74, 0.26),
        ];
        for (i, (thing, place)) in self.cast.controls.iter_mut().zip(places).enumerate() {
            let place = thing.fit(place);
            if let Some((value, _)) = thing::slides(&thing.c) {
                let way = match pointer {
                    Some(at) => (at.x - r.left()) / r.width(),
                    None if calm => 0.6,
                    None => 0.5 - 0.4 * (0.9 * self.since).cos(),
                };
                thing.give(value, way.into());
                // Its face is there while somebody is at it.
                if let Some(hover) = thing.c.state("hover") {
                    thing.pinned[hover] = true;
                }
            } else {
                // One after the other, and longer on than off.
                let t = (self.since / 3.6 + 0.85 - 0.3 * i as f32) % 1.0;
                let on = calm || (t < 0.65) != pointer.is_some();
                if on != thing.turned {
                    thing.click();
                }
            }
            thing.feel();
            thing.pass(dt, None, place, calm);
            thing.paint(painter, p, place);
        }
    }

    /// How a character comes to be: on the left of the line its bones on the sheet, on the right the figure that they
    /// move. The line follows the pointer, and goes by itself while there is none.
    fn sheet(&mut self, ui: &Ui, painter: &Painter, p: &egui::Painter, r: Rect, calm: bool) {
        let Some(color) = self.cast.own.first().map(|f| f.wall) else {
            return;
        };
        let pointer = ui
            .input(|i| i.pointer.hover_pos())
            .filter(|at| r.contains(*at));
        let wanted = match pointer {
            Some(at) => (at.x - r.left()) / r.width(),
            None if calm => 0.5,
            None => {
                let t = (self.since / 9.0 + 0.25) % 1.0;
                0.12 + 0.76 * ease((2.0 * t - 1.0).abs())
            }
        };
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        self.line += (wanted - self.line) * if calm { 1.0 } else { (9.0 * dt).min(1.0) };
        wall(p, r, color);
        let line = (r.left() + self.line * r.width()).round();
        let ground = foot(r);
        let apart = (r.width() - 36.0) / FIGURES as f32;
        let place = |i: usize| pos2(r.left() + 18.0 + (i as f32 + 0.5) * apart, ground.y);
        let mut all = vec![];
        for (i, player) in self.figures.iter_mut().enumerate() {
            player.fit(vec2(apart, r.height()));
            // It walks and stays where it is.
            let at = place(i) - vec2(player.at().x, 0.0);
            player.paint(painter, p, at);
            if place(i).x - 0.5 * apart < line && player.waits <= 0.0 {
                all.extend(player.bones(at));
            }
        }
        let sheet = r.with_max_x(line);
        let q = p.with_clip_rect(p.clip_rect().intersect(sheet));
        q.rect_filled(r, look::TILE, look::FIELD.gamma_multiply(0.88));
        for n in 1..(r.width() / 14.0) as i32 {
            let x = r.left() + 14.0 * n as f32;
            q.vline(x, r.y_range(), egui::Stroke::new(1.0, look::white(0.03)));
        }
        for n in 1..(r.height() / 14.0) as i32 {
            look::hair_across(
                &q,
                r.x_range(),
                r.top() + 14.0 * n as f32,
                look::white(0.03),
            );
        }
        look::hair_across(&q, r.x_range(), ground.y, look::white(0.2));
        for ends in &all {
            look::bone(&q, *ends, 1.5, Color32::WHITE);
        }
        for at in all.iter().flatten() {
            look::pin(&q, *at, 2.2, Color32::WHITE);
        }
        p.vline(
            line,
            r.y_range(),
            egui::Stroke::new(1.5, look::ACCENT_LIGHT),
        );
        let grip = Rect::from_center_size(pos2(line, r.center().y), vec2(5.0, 22.0));
        p.rect_filled(grip, 2.5, look::ACCENT_LIGHT);
    }

    /// Where a mascot lives: on a page, and in an app.
    fn page(&mut self, painter: &Painter, p: &egui::Painter, r: Rect) {
        let Some(color) = self.cast.own.get(1).map(|m| m.wall) else {
            return;
        };
        p.rect_filled(r, look::TILE, color);
        let ink = |part: f32| look::GROUND.gamma_multiply(part);
        let words = |at: Pos2, wide: f32, high: f32, part: f32| {
            let line = Rect::from_min_size(at, vec2(wide, high));
            p.rect_filled(line, high / 2.0, ink(part));
        };
        // Both frames go on below the picture.
        let deep = r.bottom() + 20.0;
        let page = Rect::from_min_max(
            pos2(r.left() + 0.07 * r.width(), r.top() + 14.0),
            pos2(r.left() + 0.7 * r.width(), deep),
        );
        let app = Rect::from_min_max(
            pos2(r.left() + 0.755 * r.width(), r.top() + 22.0),
            pos2(r.left() + 0.93 * r.width(), deep),
        );
        for (frame, round) in [(page, 8.0), (app, 12.0)] {
            p.rect_filled(
                frame.expand(1.0),
                round + 1.0,
                Color32::from_black_alpha(70),
            );
            p.rect_filled(frame, round, look::SHEET);
        }
        for i in 0..3 {
            let at = page.min + vec2(11.0 + 8.0 * i as f32, 9.0);
            p.circle_filled(at, 2.4, ink(0.45));
        }
        look::hair_across(p, page.x_range(), page.top() + 18.0, ink(0.25));
        words(pos2(app.center().x - 9.0, app.top() + 7.0), 18.0, 3.5, 0.4);
        let left = page.left() + 18.0;
        let y = page.top() + 0.24 * r.height() + 6.0;
        words(pos2(left, y), 0.42 * page.width(), 8.0, 0.75);
        words(pos2(left, y + 17.0), 0.36 * page.width(), 4.0, 0.35);
        words(pos2(left, y + 26.0), 0.29 * page.width(), 4.0, 0.35);
        let button = Rect::from_min_size(pos2(left, y + 38.0), vec2(46.0, 13.0));
        p.rect_filled(button, 6.5, ink(0.55));
        let places = [
            (
                pos2(page.right() - 0.23 * page.width(), r.bottom() - 8.0),
                1.0,
            ),
            (pos2(app.center().x, r.bottom() - 12.0), 0.68),
        ];
        for (player, (at, part)) in self.mascots.iter_mut().zip(places) {
            p.add(Shape::ellipse_filled(
                at,
                vec2(0.24 * part * r.height(), 4.0),
                ink(0.3),
            ));
            player.fit(vec2(r.width(), part * r.height() * 1.05));
            player.paint(painter, p, at);
        }
    }

    /// Where it goes. True to choose another folder.
    fn folder(&self, ui: &Ui, plan: &Plan, y: f32) -> bool {
        let p = ui.painter();
        let rights = match plan.bar {
            // Between the buttons there is less room.
            Some(_) => "Examples: free to use, with credit (CC BY 4.0).",
            None => "The examples are yours to use and change, with credit (CC BY 4.0).",
        };
        let says = format!("It goes into {}. {rights}", plain(&self.home));
        let words = p.layout_no_wrap(says.clone(), look::font(TEXT, SMALL), MUTED);
        let name = "Change folder";
        let wide = look::button_width(p, name, false);
        let all = words.size().x + wide;
        let left = plan.whole.center().x - all / 2.0;
        let r = Rect::from_min_size(pos2(left, y + 14.0 - words.size().y / 2.0), words.size());
        heard(ui, r, &says);
        p.galley(r.min, words, MUTED);
        let r = Rect::from_min_size(pos2(r.right(), y), vec2(wide, look::BUTTON));
        look::button(ui, r, None, name, Weight::Quiet).clicked()
    }
}

/// Whether there is too little room for everything in the middle.
fn narrow(whole: Rect) -> bool {
    whole.width() < 1240.0 || whole.height() < 700.0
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
    if let Some(column) = plan.column {
        let at = pos2(column.left(), plan.top + size / 2.0 + 6.0);
        let r = look::text(p, at, Align2::LEFT_CENTER, name, MEDIUM, size, BRIGHT);
        heard(ui, r, name);
        let font = look::font(TEXT, WORDS);
        let wide = column.width().min(308.0);
        let text = p.layout(words.into(), font, SOFT, wide);
        let r = Rect::from_min_size(pos2(at.x, plan.top + size + 18.0), text.size());
        heard(ui, r, words);
        p.galley(r.min, text, SOFT);
        return r.bottom();
    }
    let x = plan.whole.center().x;
    let at = pos2(x, plan.top + size / 2.0);
    let r = look::text(p, at, Align2::CENTER_CENTER, name, MEDIUM, size, BRIGHT);
    heard(ui, r, name);
    let at = pos2(x, plan.top + size + 22.0);
    let r = look::text(p, at, Align2::CENTER_CENTER, words, TEXT, WORDS, SOFT);
    heard(ui, r, words);
    r.bottom()
}

/// The way back, the button that leads on if it has a name, and the way out: one below the other at `y`, or in the line
/// that a narrow window has for them.
fn leads(ui: &Ui, plan: &Plan, y: f32, back: bool, name: &str) -> Option<Go> {
    let p = ui.painter();
    let (x, mut go) = (plan.whole.center().x, None);
    let out = "Skip for now";
    let leave = vec2(look::button_width(p, out, false), look::BUTTON);
    let square = Vec2::splat(look::LARGE);
    let on = match name {
        "" => Vec2::ZERO,
        _ => look::large(p, name, true),
    };
    let gap = if on.x > 0.0 { 14.0 } else { 0.0 };
    // Under the middle of the page lies the button that leads on, and the way back beside it.
    let left = match back {
        _ if plan.bar.is_some() => 0.0,
        true => x - (square.x + gap + on.x) / 2.0,
        false => x - on.x / 2.0 - square.x - gap,
    };
    if back {
        let at = plan.bar.map_or(pos2(left, y), |bar| bar.min);
        let r = Rect::from_min_size(at, square);
        if look::back(ui, r).clicked() {
            go = Some(Go::Back);
        }
    }
    if on.x > 0.0 {
        let at = pos2(left + square.x + gap, y);
        let at = plan.bar.map_or(at, |bar| bar.right_top() - vec2(on.x, 0.0));
        let r = Rect::from_min_size(at, on);
        if look::button(ui, r, Some("arrow-right"), name, Weight::Solid).clicked() {
            go = Some(Go::On);
        }
    }
    let at = match plan.bar {
        Some(bar) => {
            let right = bar.right() - if on.x > 0.0 { on.x + 8.0 } else { 0.0 };
            pos2(right - leave.x, bar.center().y - leave.y / 2.0)
        }
        None => pos2(x - leave.x / 2.0, y + look::LARGE + 8.0),
    };
    if look::button(ui, Rect::from_min_size(at, leave), None, out, Weight::Quiet).clicked() {
        go = Some(Go::Skip);
    }
    go
}

// --- the agents ----------------------------------------------------------------

/// One line of the list.
struct Line {
    /// Whose sign it gets.
    sign: String,
    id: String,
    name: String,
    about: String,
    color: Color32,
    /// On this computer.
    here: bool,
    kind: Kind,
}

#[derive(PartialEq)]
enum Kind {
    /// It can be connected.
    Here,
    /// It is in use.
    Used,
    /// This line installs it.
    Install(&'static str),
    Missing,
    /// Bonekit AI, and what its button does. Without one it is in use, or there is nothing to do.
    Ours(Option<(String, Does)>),
}

/// Those that are here first, and then those that could be.
fn lines(chat: &Chat) -> Vec<Line> {
    let mut out: Vec<Line> = vec![];
    for agent in &chat.found.agents {
        let used = chat.uses(&agent.id);
        let sign_in = &format!("Not signed in yet. In a terminal: {}", agent.sign_in)[..];
        let fault = chat.fault_now().filter(|_| chat.phase() == Phase::Off);
        let (about, color) = match (used, chat.phase(), fault) {
            (_, Phase::Off, None) if agent.signed_out => (sign_in, SOFT),
            (false, ..) => ("Ready, with the sign-in that it has", MUTED),
            (_, Phase::Starts, _) => ("Is starting", SOFT),
            (_, Phase::Ready | Phase::Works, _) => ("Connected, and it answers", GOOD),
            (_, _, Some((text, _))) => (text, HIT),
            _ => ("Starts with your first message", MUTED),
        };
        out.push(Line {
            sign: agent.sign().into(),
            id: agent.id.clone(),
            name: agent.name.clone(),
            about: about.into(),
            color,
            here: true,
            kind: if used { Kind::Used } else { Kind::Here },
        });
    }
    for maker in &MAKERS {
        if chat.found.agents.iter().any(|a| a.id == maker.id) {
            continue;
        }
        let (about, kind) = match maker.install {
            line if let Some(help) = chat.found.only_app(maker.id) => {
                (help.replace(':', "."), Kind::Install(line))
            }
            "" => (format!("Get it from {}", maker.from), Kind::Missing),
            // There is one line of room.
            line if line.len() > 60 => {
                ("Copy the line that installs it".into(), Kind::Install(line))
            }
            line => (line.to_string(), Kind::Install(line)),
        };
        out.push(Line {
            sign: maker.id.into(),
            here: false,
            id: maker.id.into(),
            name: maker.name.into(),
            about,
            color: MUTED,
            kind,
        });
    }
    out
}

/// The line for a terminal that helps the agent in use.
fn help(chat: &Chat) -> Option<&str> {
    let fault = chat.fault_now().filter(|_| chat.phase() == Phase::Off);
    fault.and_then(|f| f.1)
}

/// Those that are here, the others, and whether these are listed too: there is nothing else to see when none is here.
fn split(chat: &Chat, others: bool) -> (Vec<Line>, Vec<Line>, bool) {
    let (here, away): (Vec<Line>, Vec<Line>) = lines(chat).into_iter().partition(|l| l.here);
    let open = others || here.is_empty();
    (here, away, open)
}

/// How high the list is, without the head and the edge below it.
fn rows_high(chat: &Chat, others: bool) -> f32 {
    let (here, away, open) = split(chat, others);
    let fold = !here.is_empty() && !away.is_empty();
    let count = if open { away.len() } else { 0 };
    let more = if help(chat).is_some() { 40.0 } else { 0.0 };
    here.len() as f32 * HERE + more + if fold { FOLD } else { 0.0 } + count as f32 * ROW
}

fn agents_high(chat: &Chat, others: bool) -> f32 {
    HEAD + rows_high(chat, others) + 10.0
}

fn models_high(models: &Models) -> f32 {
    HEAD + models.all.len() as f32 * ROW + 10.0
}

/// The models beside the agents. While somebody signs in to Bonekit AI there is only that.
fn models_of(chat: &Chat) -> Option<&Models> {
    chat.models().filter(|_| chat.sign_in_card().is_none())
}

/// How much higher all of it is with Bonekit AI below the agents.
fn service_high(chat: &Chat) -> f32 {
    match chat.service_shown() && chat.sign_in_card().is_none() {
        true => BETWEEN + HERE,
        false => 0.0,
    }
}

fn sign_in_high(ui: &Ui, card: &Card) -> f32 {
    chat_panel::service::high(ui, card, SIGN_IN)
}

/// Bonekit AI in a card of its own, which stays in view however long the list above it is.
fn service(ui: &mut Ui, r: Rect, chat: &Chat) -> Option<Wish> {
    chat.look_at_service(ui.ctx());
    ui.painter().add(look::card(r));
    let (about, wrong, button) = chat.service_in_a_line();
    let line = Line {
        sign: SERVICE.into(),
        id: SERVICE.into(),
        name: "Bonekit AI".into(),
        about,
        color: if wrong { HIT } else { MUTED },
        here: true,
        kind: Kind::Ours(button),
    };
    let wish = agent(ui, r, &line, chat.phase());
    if chat.uses_service() && line.kind == Kind::Ours(None) {
        let at = r.right_center() - vec2(PAD + 8.0, 0.0);
        icon(ui.painter(), at, "check", 15.0, BRIGHT);
        heard(
            ui,
            Rect::from_center_size(at, Vec2::splat(15.0)),
            "Bonekit AI is chosen",
        );
    }
    wish
}

/// The agents, and with them the models of the one in use once it has said which it has: beside them, or in `two` rows.
fn agents(ui: &mut Ui, r: Rect, two: bool, chat: &Chat, others: &mut bool) -> Option<Asked> {
    if let Some(card) = chat.sign_in_card() {
        let act = chat_panel::service::show(ui, r, &card);
        return act.map(|act| Asked::Wish(Wish::Service(act)));
    }
    let mut wish = None;
    let r = match service_high(chat) {
        0.0 => r,
        _ => {
            // Whoever walks through behind them would show in the gaps as a strip of colour.
            ui.painter().rect_filled(r, look::CARD, WELL);
            let below = r.with_min_y(r.bottom() - HERE);
            wish = service(ui, below, chat);
            r.with_max_y(below.top() - BETWEEN)
        }
    };
    let models = chat.models();
    let (list, place) = match models {
        Some(models) if two => {
            // The models can do with less, because they scroll.
            let least = models_high(models).min(HEAD + 2.5 * ROW);
            let high = agents_high(chat, *others).min(r.height() - BETWEEN - least);
            let y = r.top() + high;
            (r.with_max_y(y), r.with_min_y(y + BETWEEN))
        }
        Some(_) => {
            let x = r.left() + 0.58 * r.width();
            (r.with_max_x(x), r.with_min_x(x + BETWEEN))
        }
        None => (r, Rect::ZERO),
    };
    let (about, color) = match chat.found.bonekit {
        Some(_) => (
            "Your own agent needs no key and no account with Bonekit.",
            MUTED,
        ),
        None => (
            "The program bonekit is missing. It belongs beside this editor.",
            HIT,
        ),
    };
    let (here, away, open) = split(chat, *others);
    let name = if here.is_empty() {
        "Agents that Bonekit knows"
    } else {
        "On this computer"
    };
    let line = help(chat);
    let high = rows_high(chat, *others);
    column(ui, list, name, about, color, high, |ui, mut y, r| {
        for one in &here {
            let row = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), HERE));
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
        if !here.is_empty() && !away.is_empty() {
            let row = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), FOLD));
            y = row.bottom();
            if more(ui, row, &away, open) {
                *others = !open;
            }
        }
        for one in away.iter().filter(|_| open) {
            let row = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), ROW));
            y = row.bottom();
            wish = wish.take().or(agent(ui, row, one, chat.phase()));
        }
    });
    if let Some(models) = models {
        // Few of them get as much room each as an agent.
        let count = models.all.len() as f32;
        let each = ((place.height() - HEAD - 10.0) / count).clamp(ROW, HERE);
        let high = count * each;
        let about = "Of the agent in use, for every new conversation.";
        column(ui, place, "Model", about, MUTED, high, |ui, mut y, r| {
            for [value, name] in &models.all {
                let row = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), each));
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
                    let at = row.right_center() - vec2(PAD + 8.0, 0.0);
                    icon(p, at, "check", 15.0, BRIGHT);
                }
                look::focus(p, &response, response.rect, 8.0);
                if response.clicked() && !on {
                    wish = Some(Wish::Model(value.clone()));
                }
            }
        });
    }
    wish.map(Asked::Wish)
}

/// The quiet line that opens the list of those that are not here, with their marks. True when it was pressed.
fn more(ui: &Ui, row: Rect, away: &[Line], open: bool) -> bool {
    let name = match away.len() {
        1 => "1 more that is not installed".into(),
        n => format!("{n} more that are not installed"),
    };
    let response = look::press(ui, row.shrink2(vec2(6.0, 4.0)), &name, Some(open));
    let p = ui.painter();
    look::hair_across(p, row.x_range().shrink(PAD), row.top(), LINE);
    if response.hovered() {
        p.rect_filled(response.rect, 8.0, look::HOVER);
    }
    let light = response.hovered() || open;
    let color = if light { SOFT } else { MUTED };
    let at = row.left_center() + vec2(PAD, 0.0);
    look::text(p, at, Align2::LEFT_CENTER, &name, TEXT, SIZE, color);
    let picture = if open {
        "chevron-down"
    } else {
        "chevron-right"
    };
    let end = row.right_center() - vec2(PAD + 8.0, 0.0);
    icon(p, end, picture, 14.0, color);
    if !open {
        // As many as there is room for beside the words.
        let room = (row.width() - 2.0 * PAD - 236.0) / 26.0;
        for (i, one) in away.iter().take(room as usize).rev().enumerate() {
            let at = end - vec2(28.0 + 26.0 * i as f32, 0.0);
            let r = Rect::from_center_size(at, Vec2::splat(22.0));
            brands::tile(p, r, &one.sign, false);
        }
    }
    look::focus(p, &response, response.rect, 8.0);
    response.clicked()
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
    let body = r.with_min_y(r.top() + HEAD).with_max_y(r.bottom() - 10.0);
    let mut inside = ui.new_child(UiBuilder::new().max_rect(body).id_salt(name));
    inside.shrink_clip_rect(body);
    let area = ScrollArea::vertical().auto_shrink(false);
    let list = area.show(&mut inside, |ui| {
        let top = ui.cursor().top();
        ui.allocate_space(vec2(body.width(), high));
        rows(ui, top, body);
    });
    // The corners of the card are round where the fade ends.
    let within = inside
        .painter()
        .with_clip_rect(body.shrink2(vec2(4.0, 0.0)));
    look::fade(&within, &list, look::RAISED);
}

fn agent(ui: &mut Ui, row: Rect, one: &Line, phase: Phase) -> Option<Wish> {
    let p = ui.painter().clone();
    if !matches!(one.kind, Kind::Ours(_)) {
        look::hair_across(&p, row.x_range().shrink(PAD), row.top(), LINE);
    }
    // Those that are here are larger.
    let here = one.here;
    let side = if here { 46.0 } else { 28.0 };
    let middle = row.left_center() + vec2(PAD + 23.0, 0.0);
    let sign = Rect::from_center_size(middle, Vec2::splat(side));
    brands::tile(&p, sign, &one.sign, here);
    if one.kind == Kind::Used && matches!(phase, Phase::Ready | Phase::Works) {
        look::ring(
            &p,
            sign.right_bottom() - vec2(3.0, 3.0),
            5.0,
            GOOD,
            look::RAISED,
        );
    }
    let name = match &one.kind {
        Kind::Used => "Check",
        Kind::Ours(Some((name, _))) => name,
        _ => "Connect",
    };
    let wide = match one.kind {
        Kind::Here | Kind::Used | Kind::Ours(Some(_)) => look::button_width(&p, name, false),
        Kind::Install(_) => look::BUTTON,
        Kind::Missing | Kind::Ours(None) => 0.0,
    };
    let size = vec2(wide, look::BUTTON);
    let place = Rect::from_min_size(row.right_center() - vec2(PAD + wide, size.y / 2.0), size);
    let words = Rect::from_min_max(
        pos2(middle.x + 23.0 + 14.0, row.top()),
        pos2(place.left() - 10.0, row.bottom()),
    );
    let q = p.with_clip_rect(p.clip_rect().intersect(words));
    let at = words.left_center() - vec2(0.0, if here { 10.0 } else { 8.5 });
    look::text(
        &q,
        at,
        Align2::LEFT_CENTER,
        &one.name,
        MEDIUM,
        if here { WORDS } else { SIZE },
        if here { BRIGHT } else { SOFT },
    );
    let at = words.left_center() + vec2(0.0, if here { 11.0 } else { 9.0 });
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
    match &one.kind {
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
                ui.ctx().copy_text((*line).into());
            }
        }
        Kind::Ours(Some((_, act))) => {
            if look::button(ui, place, None, name, Weight::Ghost).clicked() {
                return Some(Wish::Service(act.clone()));
            }
        }
        Kind::Missing | Kind::Ours(None) => {}
    }
    None
}

// --- the keys ------------------------------------------------------------------

/// The names that the settings have for the keys of the last step.
const WORTH: [&str; 4] = [
    "Play and pause",
    "Draw, Watch, Joints, Pose",
    "Undo",
    "Save",
];

fn keys_of(name: &str) -> Option<&'static str> {
    let mut all = KEYS.iter().flat_map(|group| group.1);
    all.find(|key| key.0 == name).map(|key| key.1)
}

/// The keys worth knowing, above their names, or in a `slim` strip beside them.
fn shortcuts(ui: &Ui, r: Rect, slim: bool) {
    let p = ui.painter();
    p.add(look::card(r));
    if slim {
        let one = |name: &str| {
            let keys = look::keys(keys_of(name).unwrap_or_default());
            let way =
                |way: &Vec<&str>| way.iter().map(|k| look::cap_width(p, k) + 4.0).sum::<f32>();
            let caps = look::caps(&keys);
            let wide = caps.iter().map(way).sum::<f32>() - 4.0 + 8.0 * (caps.len() - 1) as f32;
            let words = p.layout_no_wrap(name.into(), look::font(MEDIUM, SIZE), SOFT);
            (keys, wide, words)
        };
        let all = WORTH.map(one);
        let used: f32 = all.iter().map(|a| a.1 + 9.0 + a.2.size().x).sum();
        let between = (r.width() - 2.0 * (PAD + 6.0) - used) / (WORTH.len() - 1) as f32;
        let mut x = r.left() + PAD + 6.0;
        for (name, (keys, wide, words)) in WORTH.into_iter().zip(all) {
            let size = words.size();
            let place = Rect::from_x_y_ranges(x..=(x + wide + 9.0 + size.x), r.y_range());
            look::keycaps(p, pos2(x + wide, r.center().y), &keys);
            p.galley(
                pos2(x + wide + 9.0, r.center().y - size.y / 2.0),
                words,
                SOFT,
            );
            heard(ui, place, &format!("{name}: {keys}"));
            x = place.right() + between;
        }
        return;
    }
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
    let folder = &acp::plain(folder);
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
