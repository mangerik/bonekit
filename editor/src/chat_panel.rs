//! How the chat looks: what was said and done above, and below it the field to write in.

pub mod service;

use std::sync::Arc;

use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontSelection, Key, KeyboardShortcut, Label,
    Layout, Margin, Modifiers, Rect, Role, ScrollArea, Sense, Shape, Stroke, StrokeKind,
    TextFormat, TextureId, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use crate::agents::{MAKERS, SERVICE};
use crate::attach::{self, Attached, CHIP, Picture, Press, READS};
use crate::changed::{self, Told};
use crate::chat::asked::{Asks, Being, Came, few};
use crate::chat::others::is_for_the_editor;
use crate::chat::service::{Act, Stand, number};
use crate::chat::{Changed, Chat, Item, Message, Phase, Question, Sheet, State, Step};
use crate::document::Document;
use crate::film::{self, STRIP};
use crate::icons::{icon, icon_with};
use crate::look::{
    self, ACCENT_LIGHT, BOLD, BRIGHT, EDGE, FAINT, GOOD, HIT, LINE, MEDIUM, MUTED, NEWS, ON_LIGHT,
    Pressed, RAISED, SIZE, SMALL, SOFT, TEXT, Weight,
};

const HEAD: f32 = 44.0;
/// Below this the title and the cost do not go beside each other.
const NARROW: f32 = 320.0;
/// Beside the chat, and between two things that were said.
const RIM: f32 = 14.0;
const GAP: f32 = 14.0;
/// Beside the field. It is wider than what was said, so that a line in it is as long as one above.
const NEAR: f32 = 8.0;
/// How far a step stands in, behind its sign.
const IN: f32 = 22.0;
/// A line of what the agent says, of what stands in a bubble or a card, and of everything else.
const SAID: f32 = 18.75;
const HELD: f32 = 18.125;
const USUAL: f32 = 17.5;
/// The most lines that the field shows at once.
const MOST_ROWS: f32 = 6.0;
/// One of the moments that were looked at.
const FILM: Vec2 = vec2(46.0, 36.0);
/// The ground of a card about changes, and its edge.
const BLUE: Color32 = Color32::from_rgb(0x1c, 0x20, 0x29);
const BLUE_EDGE: Color32 = Color32::from_rgb(0x34, 0x46, 0x65);

/// Behind what goes along, and behind the name of a file.
const SIGN: Color32 = Color32::from_rgba_premultiplied(14, 14, 14, 14);
const CODE: Color32 = Color32::from_rgba_premultiplied(15, 15, 15, 15);

/// What the app knows and the chat shows.
pub struct View<'a> {
    /// What is in view and in hand, as small signs and as the line that goes along.
    pub signs: Vec<(&'static str, String)>,
    pub line: Option<String>,
    /// What is chosen in the drawing, if that is in view.
    pub asks: Option<Asks>,
    /// The clip and the second in view.
    pub now: Option<(&'a str, f64)>,
    pub copied: bool,
    pub alive: Option<Pictures>,
    /// What it is by now, and whether that can be changed.
    pub now_is: Option<Being>,
    pub may_become: bool,
}

/// For the card of a drawing that has begun to move.
#[derive(Default)]
pub struct Pictures {
    /// The drawing before, and the thing that moves.
    pub both: [Option<TextureId>; 2],
    /// Both need a light ground.
    pub pale: bool,
    /// Where on the first one the drawing itself has changed, from 0 to 1 in both directions.
    pub mark: Option<Rect>,
}

/// The two small pictures on such a card, each as wide and as high as this, and the room for its name.
pub const ALIVE: Vec2 = vec2(132.0, 118.0);
const CALLED: f32 = 20.0;

/// Under a card whose files build nothing, whatever has cut the agent off.
const UNFINISHED: &str =
    "The character cannot be built like this. Take it back, or let the agent finish.";
const WORKED: &str = "The character cannot be built like this. Before its last changes, the work of the agent could be.";
/// The answer is there.
const READY: &str = "Ready";

/// A clip to show, at a second of it if one was pressed.
pub type Go = (String, Option<f64>);

enum Wish {
    Answer(usize, bool),
    TakeBack(usize, bool),
    BringBack(usize),
    Keep(usize),
    Before(usize),
    /// Takes it back and asks once more.
    Again(usize),
    /// The agent goes on where it was cut off.
    Finish(usize),
    /// Only what was meant stays, and the other clips are as before.
    Only(usize),
    /// The last files of this message that build.
    Worked(usize),
    /// It is to be something else.
    Become(Being),
    Show(Arc<Picture>),
    GoOn,
    /// Starts the agent that has not begun once more.
    TryAgain,
    Go(Go),
    /// Shows the lines of a change, or hides them.
    Lines(usize),
    /// A sentence to begin with, for the field.
    Begin(String),
    Act(Act),
}

/// Ways to begin that fit this character: a name, and the sentence that it puts into the field.
fn beginnings(document: &Document) -> Vec<(&'static str, String)> {
    if document.is_drawing() {
        return [
            (
                "Go on with it",
                "Go on with this drawing in its own style, and add what is still missing.",
            ),
            (
                "Other colours",
                "Give it other colours that go together, and change nothing else.",
            ),
            (
                "Make it move",
                "Make it move: let it stand calmly, and give it the moves that suit it.",
            ),
        ]
        .map(|(name, says)| (name, says.into()))
        .into();
    }
    let c = document.character.as_ref().map(|f| &f.character);
    let has = |name: &str| c.is_some_and(|c| c.clips.iter().any(|clip| clip.name == name));
    // The first of these that is not there yet.
    let moves = [
        ("bow", "a slow bend forward, a short hold, and up again"),
        ("nod", "two short nods of the head"),
        ("cheer", "both arms go up, and a small hop"),
    ];
    let new = moves.iter().find(|(name, _)| !has(name));
    let says = match new {
        Some((name, how)) => format!("Add a new clip called {name}: {how}."),
        None => "Add a new clip that this character does not have yet, and say which one.".into(),
    };
    if c.is_some_and(crate::thing::is_ui) {
        return [
            (
                "Livelier",
                "Make it livelier when it is touched, and leave it as calm as it is at rest.",
            ),
            (
                "Somebody inside",
                "Let somebody look out of it for a moment when the pointer comes, with two eyes that follow it.",
            ),
            (
                "Other colours",
                "Give it other colours that go together. Change only those in <style> at the top of drawing.svg.",
            ),
        ]
        .map(|(name, says)| (name, says.into()))
        .into();
    }
    let mut out = vec![
        ("A new move", says),
        (
            "Change the drawing",
            "Add a red scarf to the drawing, with two loose ends that swing when it moves.".into(),
        ),
    ];
    let mascot = c.is_some_and(bonekit_play::Character::is_mascot);
    if mascot && has("wave") {
        let says = "Make the wave bigger: the arm goes higher, and the whole body leans into it.";
        out.push(("Bigger wave", says.into()));
    }
    if !mascot && has("attack") {
        // The strikes of a chain are attack, attack2, attack3 and so on.
        let next = (2..).find(|n| !has(&format!("attack{n}"))).unwrap_or(2);
        let says = format!(
            "Add attack{next}, a strike that goes on from the one before it: quick, from the other side, and with its own hit area."
        );
        out.push(("Next attack", says));
    }
    if !mascot && has("walk") {
        let says = "Make the walk livelier: longer steps, and a little more bounce.";
        out.push(("Better walk", says.into()));
    }
    // Two rows, and none with only one in it.
    if out.len() == 2 {
        let says =
            "Make the colours of the drawing a little warmer, and leave the shapes as they are.";
        out.push(("Warmer colours", says.into()));
    }
    let says = "Look at every clip and tell me what looks wrong. Do not change anything yet.";
    out.push(("Review", says.into()));
    out
}

/// Said when nothing was written, until something is.
pub const EMPTY: &str = "Write a message first";

/// Where the words go. Shown before the first message to each agent.
pub fn notice(agent: &str) -> [String; 2] {
    [
        format!("This goes to the maker of {agent}"),
        "Your words, your pictures, the moments cut from your films, and the files in this folder. What they do with it is in your agreement with them. \
         Bonekit sends nothing itself and gets nothing of it. A picture of somebody else's character is somebody \
         else's.\n\nThe agent works in the folder of this character, and the editor \
         refuses what leads out of it. But it runs with your rights, as in a terminal, and not every agent asks before \
         it does something."
            .into(),
    ]
}

impl Chat {
    /// The same for the agent that gets the next message.
    pub fn notice(&self) -> Option<[String; 2]> {
        let agent = self.agent()?;
        Some(match self.uses_service() {
            true => self.service_notice(),
            false => notice(&agent.name),
        })
    }

    /// Whether the person has written or attached something that did not go out. A sentence of ours is none of theirs.
    pub fn unsent(&self, document: &Document) -> bool {
        let own = self.draft.trim();
        let ours = || beginnings(document).iter().any(|(_, s)| s == own);
        !self.attached.is_empty() || self.film.is_some() || !own.is_empty() && !ours()
    }

    pub fn ui(&mut self, ui: &mut Ui, r: Rect, view: &View, document: &mut Document) -> Option<Go> {
        self.look();
        let head = r.with_max_y(r.top() + HEAD);
        let y = head.top() + 21.5;
        let square = |n: f32| {
            Rect::from_center_size(pos2(head.right() - 22.0 - 30.0 * n, y), vec2(28.0, 28.0))
        };
        let place = square(0.0);
        if self.items.is_empty() {
            let why = "Nothing was said in this one yet";
            look::idle_tool(ui, place, "square-pen", "New chat", why);
        } else if look::tool(ui, place, "square-pen", "New chat", "", None).clicked() {
            self.start_anew();
        }
        let place = square(1.0);
        let earlier = self.earlier_ones(document);
        let name = "Earlier conversations";
        if earlier.is_empty() || self.busy() {
            let why = match self.busy() {
                true => "Not while the agent works",
                false => "There is none here",
            };
            look::idle_tool(ui, place, "history", name, why);
            self.past = None;
        } else {
            let open = self.past.is_some();
            if look::tool(ui, place, "history", name, "", Some(open)).clicked() {
                self.past = (!open).then_some(place);
            }
        }
        let words = head
            .with_min_x(head.left() + RIM)
            .with_max_x(place.left() - 4.0);
        // In a narrow panel the title needs all of the line, so the cost goes below it.
        if r.width() < NARROW && self.cost.is_some() {
            let high = vec2(0.0, 8.0);
            self.costs(ui, words.left_center() + high, Align2::LEFT_CENTER);
            self.title(ui, words.translate(-high));
        } else {
            let cost = self.costs(ui, words.right_center(), Align2::RIGHT_CENTER);
            self.title(ui, words.with_max_x(cost.left() - 10.0));
        }
        let low = self.below(ui, r, view, document);
        let thread = r.with_min_y(head.bottom()).with_max_y(low - NEAR);
        let go = self.thread(ui, thread, view, document);
        if self.menu {
            self.list(ui, r, Some(document));
        }
        if let Some(from) = self.past {
            let names = earlier.iter().map(|(_, name)| format!("With {name}"));
            let names: Vec<String> = names.collect();
            let signs = earlier.iter().map(|(id, _)| format!("@{id}"));
            let signs: Vec<String> = signs.collect();
            let rows = names.iter().zip(&signs);
            let rows: Vec<_> = rows.map(|(n, s)| (&n[..], &s[..], "")).collect();
            match look::list(ui, r, from, &rows, 0) {
                Some(Pressed::Row(i)) => {
                    self.past = None;
                    self.go_back_to(&earlier[i].0, document, ui.ctx());
                }
                Some(Pressed::Beside) => self.past = None,
                None => {}
            }
        }
        go
    }

    /// Only the field for the agent at the lower end of `r`, below something else, and above it what is asked for at the
    /// canvas. Gives where it begins, and whether the person wants to see all of the chat.
    pub fn foot(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        view: &View,
        document: &mut Document,
    ) -> (f32, bool) {
        self.look();
        let mut low = self.below(ui, r, view, document);
        let mut wanted = false;
        if let Some((part, words, ends)) = self.at_canvas() {
            let size = vec2(r.width() - 2.0 * NEAR, 40.0);
            low -= size.y + NEAR;
            let card = Rect::from_min_size(pos2(r.left() + NEAR, low), size);
            let says = format!("{part} {words}, {ends}");
            let response = look::press_as(ui, card, "at the canvas", says.trim(), None);
            let p = ui.painter();
            let edge = if response.hovered() { NEWS } else { BLUE_EDGE };
            p.rect(card, 10.0, BLUE, Stroke::new(1.0, edge), StrokeKind::Inside);
            let sign = card.left_center() + vec2(19.0, 0.0);
            match (self.asking(), &ends[..]) {
                (Some(_), _) => spinner(ui, sign),
                (_, READY) => icon(p, sign, "check", 14.0, NEWS),
                _ => icon(p, sign, "triangle-alert", 13.0, MUTED),
            }
            let right = card.right_center() - vec2(12.0, 0.0);
            let color = if ends == READY { NEWS } else { MUTED };
            let end = look::text(p, right, Align2::RIGHT_CENTER, &ends, TEXT, SIZE, color);
            let mut x = card.left() + 34.0;
            for (s, weight, color) in [(&part, BOLD, BRIGHT), (&words, TEXT, SOFT)] {
                let text = one_line(ui, s, weight, color, end.left() - 10.0 - x);
                let size = text.size();
                p.galley(pos2(x, card.center().y - size.y / 2.0), text, color);
                x += if size.x > 0.0 { size.x + 7.0 } else { 0.0 };
            }
            look::focus(p, &response, card, 10.0);
            wanted = response.on_hover_text("Show the chat").clicked();
        }
        if self.menu {
            self.list(ui, r, Some(document));
        }
        (low, wanted)
    }

    /// What is asked for or answered at the canvas just now: the part, the words, and how far it is.
    pub fn at_canvas(&self) -> Option<(String, String, String)> {
        if let Some((asks, words, seconds)) = self.asking() {
            return Some((few(&asks.names), words.into(), format!("{seconds} s")));
        }
        let (_, c, asked) = self.answered_last()?;
        let ends = match (c.state, &asked.came) {
            (State::Kept | State::Back, _) => return None,
            (_, Came::Fine) => READY,
            (_, Came::Same) => "Nothing changed",
            (_, Came::Refused(..)) => "Not used",
        };
        Some((few(&asked.asks.names), asked.words.clone(), ends.into()))
    }

    /// The field, and above it what the service of Bonekit has to say.
    fn below(&mut self, ui: &mut Ui, r: Rect, view: &View, document: &mut Document) -> f32 {
        let stand = self.stand(Some(document), ui.ctx());
        let mut low = self.field(ui, r, view, document, stand.as_ref());
        if let Some(Stand::Card(card)) = &stand {
            let high = service::high(ui, card, r.width() - 2.0 * NEAR);
            let size = vec2(r.width() - 2.0 * NEAR, high);
            low -= high + NEAR;
            let place = Rect::from_min_size(pos2(r.left() + NEAR, low), size);
            if let Some(act) = service::show(ui, place, card) {
                self.act(act, ui.ctx());
            }
        }
        low
    }

    /// What the conversation is about: the first words of the person.
    fn title(&self, ui: &Ui, r: Rect) {
        let first = self.items.iter().find_map(|i| match i {
            Item::Person(message) => Some(&message.text[..]),
            _ => None,
        });
        let says = first.map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "));
        let says = says.unwrap_or_else(|| "New chat".into());
        let text = one_line(ui, &says, BOLD, BRIGHT, r.width());
        let (size, cut) = (text.size(), text.elided);
        let at = pos2(r.left(), r.top() + 21.5 - size.y / 2.0);
        ui.painter().galley(at, text, BRIGHT);
        if cut {
            let place = Rect::from_min_size(at, size);
            ui.interact(place, ui.scope_id().with("title"), Sense::hover())
                .on_hover_text(says);
        }
    }

    /// The name of the agent and of its model on this ground, from `at` on and not further than `most`. Pressing it
    /// opens the list.
    pub fn who(&mut self, ui: &Ui, at: egui::Pos2, most: f32, ground: Color32) {
        let name = self.agent().map(|a| a.name.clone());
        let sign = self.agent().map(|a| format!("@{}", a.sign()));
        let signed_out = self.agent().is_some_and(|a| a.signed_out);
        let connected = !matches!(self.phase(), Phase::Off | Phase::Starts);
        let says = name.unwrap_or_else(|| match self.found.agents.len() {
            0 => "No agent".into(),
            _ => "Choose an agent".into(),
        });
        let p = ui.painter();
        let left = if sign.is_some() { 29.0 } else { 20.0 };
        let text = one_line(ui, &says, TEXT, SOFT, most - at.x - left - 26.0);
        let start = at.x + left + text.size().x + 6.0;
        let ours = self.uses_service();
        let offer = self.chosen_offer().filter(|_| ours).map(|o| o.name);
        let model = self.models().map(|m| m.name()).or(offer.as_deref());
        let model = model.map(|m| one_line(ui, m, TEXT, MUTED, most - start - 26.0));
        // The beginning of a name says nothing.
        let model = model.filter(|m| m.size().x > 0.0 && !m.elided);
        let end = start + model.as_ref().map_or(0.0, |m| m.size().x + 6.0);
        let r = Rect::from_min_max(at - vec2(0.0, 14.0), pos2(end + 20.0, at.y + 14.0));
        let response = look::press(ui, r, &format!("Agent: {says}"), Some(self.menu));
        let light = self.menu || response.hovered();
        let ground = match (light, ground == Color32::TRANSPARENT) {
            (false, _) => ground,
            (true, true) => look::HOVER,
            (true, false) => look::LIT,
        };
        p.rect_filled(r, 7.0, ground);
        let dot = if connected { GOOD } else { FAINT };
        match &sign {
            Some(sign) => {
                let middle = pos2(r.left() + 15.0, at.y);
                icon(p, middle, sign, 14.0, SOFT);
                if connected {
                    look::ring(p, middle + vec2(6.5, 5.5), 3.0, GOOD, look::RAISED);
                }
            }
            None => _ = p.circle_filled(pos2(r.left() + 11.0, at.y), 3.0, dot),
        }
        let high = |g: &egui::Galley| at.y - g.size().y / 2.0;
        p.galley(pos2(r.left() + left, high(&text)), text, SOFT);
        if let Some(model) = model {
            p.galley(pos2(start, high(&model)), model, MUTED);
        }
        icon(p, pos2(end + 6.0, at.y), "chevron-down", 12.0, MUTED);
        look::focus(p, &response, r, 7.0);
        let about = if connected {
            "It runs, in this folder"
        } else if signed_out || ours && self.signed_out_of_service() {
            "Nobody is signed in to it yet"
        } else if ours {
            "It starts with each message"
        } else {
            "It starts with your first message"
        };
        if response.on_hover_text(about).clicked() {
            self.menu = !self.menu;
        }
        self.button = r;
    }

    /// The agents, and what else can be chosen, inside `r`.
    pub fn list(&mut self, ui: &mut Ui, r: Rect, document: Option<&Document>) {
        enum Row {
            Title,
            Agent(String),
            Offer(String),
            Model,
            Commands,
            Where,
            Own,
        }
        if self.choosing_model {
            return self.list_models(ui, r);
        }
        let mut rows = vec![];
        let chosen = self.agent().map(|a| a.id.clone());
        let on = |on: bool| if on { look::ON } else { "" }.to_string();
        let more = self.service_shown();
        if more && !self.found.agents.is_empty() {
            let name = "On this computer".into();
            rows.push((Row::Title, name, look::HEAD.into(), String::new()));
        }
        for agent in &self.found.agents {
            let on = on(Some(&agent.id) == chosen.as_ref());
            let name = match agent.signed_out {
                true => format!("{}, not signed in", agent.name),
                false => agent.name.clone(),
            };
            let sign = format!("@{}", agent.sign());
            rows.push((Row::Agent(agent.id.clone()), name, sign, on));
        }
        if more {
            self.look_at_service(ui.ctx());
            let left = self.credits_left().unwrap_or_default();
            rows.push((Row::Title, "From Bonekit".into(), look::HEAD.into(), left));
            let sign = format!("@{SERVICE}");
            let ours = self.uses_service();
            let now = self.chosen_offer().map(|o| o.id).filter(|_| ours);
            let offers = self.offers(self.makes_new(document));
            if offers.is_empty() {
                let name = match self.signed_out_of_service() {
                    true => "Bonekit AI, not signed in",
                    false => "Bonekit AI",
                };
                let agent = Row::Agent(SERVICE.into());
                rows.push((agent, name.into(), sign.clone(), on(ours)));
            }
            for offer in offers {
                let about = offer.about.map(|n| format!("about {}", number(n)));
                let end = on(now.as_ref() == Some(&offer.id)) + &about.unwrap_or_default();
                rows.push((Row::Offer(offer.id), offer.name, sign.clone(), end));
            }
        }
        let agents = rows.len();
        let ours = self.uses_service();
        // Which models there are is known once the agent runs.
        if self.was_told() && document.is_some() && !ours {
            let name = self.models().map(|m| format!("Model: {}", m.name()));
            let name = name.unwrap_or("Choose a model".into());
            rows.push((Row::Model, name, String::new(), String::new()));
        }
        let commands = if self.settings.commands {
            "Commands: asked about each time"
        } else {
            "Commands: refused"
        };
        // The agent of Bonekit AI has no shell at all.
        if !ours {
            rows.push((Row::Commands, commands.into(), String::new(), String::new()));
        }
        if chosen.is_some() {
            let name = "Where my words go".into();
            rows.push((Row::Where, name, String::new(), String::new()));
        }
        let name = "Choose a program".into();
        rows.push((Row::Own, name, String::new(), String::new()));
        let names = rows
            .iter()
            .map(|(_, name, sign, end)| (&name[..], &sign[..], &end[..]));
        let pressed = match look::list(ui, r, self.button, &names.collect::<Vec<_>>(), agents) {
            Some(Pressed::Row(i)) => Some(rows.swap_remove(i).0),
            Some(Pressed::Beside) => None,
            None => return,
        };
        self.menu = false;
        match pressed {
            Some(Row::Agent(id)) => self.choose(&id),
            Some(Row::Offer(id)) => self.choose_offer(&id),
            Some(Row::Model) => {
                (self.menu, self.choosing_model) = (true, true);
                if let Some(document) = document {
                    self.ask_for_models(document, ui.ctx());
                }
            }
            Some(Row::Commands) => {
                self.turn_commands();
            }
            Some(Row::Where) => {
                self.note(self.notice().unwrap_or_default().join(". "));
            }
            Some(Row::Own) => self.naming = Some(self.settings.own.clone()),
            Some(Row::Title) | None => {}
        }
    }

    /// Lets the agent ask about commands, or refuses them again.
    fn turn_commands(&mut self) {
        let ask = !self.settings.commands;
        self.allow_commands(ask);
        // Before the first message the sign in the field says enough.
        if !self.items.is_empty() {
            self.note(match ask {
                true => "From now on you are asked about every command that the agent asks for. The agent starts anew.",
                false => "From now on every command that the agent asks for is refused. The agent starts anew.",
            });
        }
    }

    /// Whether the agent may ask for commands. Pressing it changes that.
    fn commands(&mut self, ui: &Ui, r: Rect) {
        let (picture, name, color) = match self.settings.commands {
            false => ("shield", "Commands are refused", SOFT),
            true => ("shield-question", "Commands are asked about", ACCENT_LIGHT),
        };
        let response = look::press(ui, r, name, Some(self.settings.commands));
        let busy = self.busy();
        let light = response.hovered() && !busy;
        let p = ui.painter();
        p.rect_filled(r, 7.0, if light { look::LIT } else { look::CHOSEN });
        icon(p, r.center(), picture, 15.0, color);
        look::focus(p, &response, r, 7.0);
        let more = match (busy, self.settings.commands) {
            (true, _) => "It can be changed when the agent is done.",
            (_, false) => "Press to be asked about each one instead.",
            (_, true) => "Press to refuse them all.",
        };
        let pressed = response.on_hover_text(format!("{name}\n{more}")).clicked();
        // The agent has to start again for it, which would stop its work.
        if pressed && !busy {
            self.turn_commands();
        }
    }

    /// The models that the agent offers, with the one in use.
    fn list_models(&mut self, ui: &mut Ui, r: Rect) {
        let mut rows = vec![("Back to the agents", "chevron-left", "")];
        match self.models() {
            Some(models) => rows.extend(models.all.iter().map(|[value, name]| {
                let picture = if *value == models.now { "check" } else { "" };
                (&name[..], picture, "")
            })),
            None if self.phase() == Phase::Starts => rows.push(("The agent starts", "", "")),
            None => rows.push(("This agent offers no choice", "", "")),
        }
        let pressed = look::list(ui, r, self.button, &rows, 1);
        let value = match (&pressed, self.models()) {
            (Some(Pressed::Row(i @ 1..)), Some(models)) => Some(models.all[i - 1][0].clone()),
            _ => None,
        };
        if let Some(value) = value {
            self.choose_model(&value);
            self.menu = false;
        } else if let Some(pressed) = pressed {
            self.choosing_model = false;
            self.menu = matches!(pressed, Pressed::Row(0));
        }
    }

    /// The field to write in, with what goes along. Gives where it begins.
    fn field(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        view: &View,
        document: &mut Document,
        stand: Option<&Stand>,
    ) -> f32 {
        const PAD: f32 = 12.0;
        /// Around the row of buttons, whose corners follow those of the field.
        const BAR: f32 = 7.0;
        let wide = r.width() - 2.0 * NEAR;
        let inner = wide - 2.0 * PAD;
        let held = |text: String| {
            let form = TextFormat {
                line_height: Some(USUAL),
                ..form(TEXT, BRIGHT)
            };
            let mut job = LayoutJob::single_section(text, form);
            job.wrap.max_width = inner;
            job
        };
        let text = ui.painter().layout_job(held(format!("{} ", self.draft)));
        let high = text.size().y.clamp(38.0, MOST_ROWS * USUAL);
        let signs = if view.signs.is_empty() { 0.0 } else { 31.0 };
        let chips = if self.attached.is_empty() {
            0.0
        } else {
            CHIP + 8.0
        };
        let strip = if self.film.is_none() {
            0.0
        } else {
            STRIP + 6.0
        };
        self.trouble
            .take_if(|t| t == EMPTY && !self.draft.trim().is_empty());
        let trouble = self.trouble.clone().map(|text| {
            ui.painter()
                .layout(text, look::font(TEXT, SMALL), HIT, inner)
        });
        let told = trouble.as_ref().map_or(0.0, |t| t.size().y + 6.0);
        let unsaved = document.unsaved();
        let saves = if unsaved { 20.0 } else { 0.0 };
        let cost = match stand {
            Some(Stand::Ready(_) | Stand::Asks) => 20.0,
            _ => 0.0,
        };
        let above = PAD + signs + chips + strip + told + high + saves + cost;
        let size = vec2(wide, above + 10.0 + 28.0 + BAR);
        let card = Rect::from_min_size(pos2(r.left() + NEAR, r.bottom() - NEAR - size.y), size);
        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(card, 12.0, RAISED);
        let mut y = card.top() + PAD;
        if signs > 0.0 {
            let row = Rect::from_min_size(pos2(card.left() + PAD, y), vec2(inner, 22.0));
            self.signs(ui, row, view);
            y += signs;
        }
        if chips > 0.0 {
            let row = Rect::from_min_size(pos2(card.left() + PAD, y), vec2(inner, CHIP));
            self.chips(ui, row, false);
            y += chips;
        }
        if strip > 0.0 {
            let row = Rect::from_min_size(pos2(card.left() + PAD, y), vec2(inner, STRIP));
            self.strip(ui, row);
            y += strip;
        }
        if let Some(trouble) = trouble {
            p.galley(pos2(card.left() + PAD, y), trouble, HIT);
            y += told;
        }
        let place = Rect::from_min_size(pos2(card.left() + PAD, y), vec2(inner, high));
        let name = "Say what should change";
        let hint = "Say what should change, or add a picture or a film";
        // As in `look::field`, so that the card about a mistake does not take the keyboard away.
        let mut inside = ui.new_child(
            UiBuilder::new()
                .max_rect(place)
                .scope_id(ui.scope_id().with("field")),
        );
        inside.shrink_clip_rect(place);
        let area = ScrollArea::vertical().auto_shrink(false).max_height(high);
        let edit = area.show(&mut inside, |ui| {
            let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, _: f32| {
                ui.painter().layout_job(held(text.as_str().into()))
            };
            let edit = egui::TextEdit::multiline(&mut self.draft)
                .font(FontSelection::FontId(look::font(TEXT, SIZE)))
                .text_color(BRIGHT)
                .frame(egui::Frame::NONE)
                .desired_width(inner)
                .desired_rows(2)
                .layouter(&mut layouter)
                .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter));
            ui.add(edit)
        });
        let edit = edit.inner;
        edit.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, name));
        if std::mem::take(&mut self.begun) {
            let id = edit.id;
            let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            let end = CCursor::new(self.draft.chars().count());
            state.cursor.set_char_range(Some(CCursorRange::one(end)));
            state.store(ui.ctx(), id);
            edit.request_focus();
        }
        if unsaved {
            let at = pos2(card.left() + PAD, y + high + 11.0);
            let says = "Your changes are saved first";
            look::text(&p, at, Align2::LEFT_CENTER, says, TEXT, SMALL, MUTED);
        }
        if let Some(stand) = stand.filter(|_| cost > 0.0) {
            let at = pos2(card.left() + PAD, y + high + saves + 11.0);
            service::line(ui, at, inner, stand, false);
        }
        if self.draft.is_empty() {
            let mut hint = held(hint.into());
            hint.sections[0].format.color = MUTED;
            let hint = p.layout_job(hint);
            p.galley(place.min - vec2(0.0, 0.5), hint, MUTED);
        }
        let edge = if edit.has_focus() { FAINT } else { EDGE };
        p.rect_stroke(card, 12.0, Stroke::new(1.0, edge), StrokeKind::Inside);
        let bar = Rect::from_min_max(
            pos2(card.left() + BAR, card.bottom() - BAR - 28.0),
            card.max - Vec2::splat(BAR),
        );
        let square = |n: f32| {
            Rect::from_min_size(
                pos2(bar.right() - 28.0 - 30.0 * n, bar.top()),
                vec2(28.0, 28.0),
            )
        };
        // Without an agent there is nothing to allow.
        let agent = self.agent().is_some() && !self.uses_service();
        let most = square(2.0).left() - 6.0 - if agent { 31.0 } else { 0.0 };
        self.who(ui, bar.left_center(), most, look::CHOSEN);
        if agent {
            let place = pos2(self.button.right() + 3.0, bar.top());
            self.commands(ui, Rect::from_min_size(place, vec2(28.0, 28.0)));
        }
        if look::tool(ui, square(2.0), "image", "Add a picture", "", None).clicked() {
            self.ask_for_pictures(ui.ctx());
        }
        if look::tool(ui, square(1.0), "film", "Add a film", "", None).clicked() {
            self.ask_for_a_film(ui.ctx());
        }
        let last = square(0.0);
        let enter =
            edit.has_focus() && ui.input(|i| i.key_pressed(Key::Enter) && i.modifiers.is_none());
        if self.busy() {
            let stop = look::press(ui, last, "Stop", None);
            let light = if stop.hovered() {
                Color32::WHITE
            } else {
                BRIGHT
            };
            p.rect_filled(last, 8.0, light);
            let square = Rect::from_center_size(last.center(), vec2(9.0, 9.0));
            p.rect_filled(square, 2.0, ON_LIGHT);
            look::focus(&p, &stop, last, 8.0);
            if stop.on_hover_text("Stop").clicked() {
                self.stop();
            }
            return card.top();
        }
        let pictures = self.pictures();
        let may = !self.uses_service() || matches!(stand, Some(Stand::Ready(_)));
        let ready = !self.draft.trim().is_empty() && pictures.is_some() && may;
        let name = match unsaved && ready {
            true => "Save and send",
            false => "Send",
        };
        let send = look::press(ui, last, name, None);
        let (fill, color) = match (ready, send.hovered()) {
            (true, false) => (look::ACCENT, look::ON_ACCENT),
            (true, true) => (look::ACCENT_HOVER, look::ON_ACCENT),
            _ => (look::CHOSEN, MUTED),
        };
        look::solid(&p, last, 8.0, fill);
        icon_with(&p, last.center(), "arrow-up", 15.0, 2.0, color);
        look::focus(&p, &send, last, 8.0);
        let sent = send.on_hover_text(format!("{name}   Enter")).clicked();
        if (sent || enter) && self.draft.trim().is_empty() {
            self.trouble = Some(EMPTY.into());
            edit.request_focus();
        }
        if ready && (sent || enter) {
            let line = view.line.clone().filter(|_| self.with_view);
            let message = Message {
                text: self.draft.trim().into(),
                view: line,
                pictures: pictures.unwrap_or_default(),
                film: self.about_film(),
                asks: view.asks.clone().map(|asks| match self.with_view {
                    true => asks,
                    false => Asks::default(),
                }),
            };
            self.send(message, document, ui.ctx());
            self.to_end = true;
        }
        card.top()
    }

    /// What the conversation has cost. Gives where that stands.
    fn costs(&self, ui: &Ui, at: egui::Pos2, anchor: Align2) -> Rect {
        let Some(cost) = &self.cost else {
            return Rect::from_min_size(at, vec2(0.0, 0.0));
        };
        let p = ui.painter();
        let says = cost.short();
        let end = look::text(p, at, anchor, &says, TEXT, SMALL, MUTED);
        let response = ui.interact(end, ui.scope_id().with("cost"), Sense::hover());
        let says = format!("{}. {}", cost.words(), cost.about());
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &says));
        response.on_hover_text(says);
        end
    }

    /// What is attached. Pressing it shows it as the agent gets it.
    pub fn chips(&mut self, ui: &mut Ui, row: Rect, names: bool) {
        match attach::chips(ui, row, &self.attached, names) {
            Some(Press::Show(i)) => self.large = self.attached[i].picture().cloned(),
            Some(Press::Remove(i)) => drop(self.attached.remove(i)),
            None => {}
        }
    }

    /// The film, with the part of it that goes along.
    pub fn strip(&mut self, ui: &mut Ui, row: Rect) {
        match self.film.as_mut().and_then(|f| f.ui(ui, row)) {
            Some(film::Press::Show) => {
                self.large = self.film.as_ref().and_then(|f| f.sheet().cloned());
            }
            Some(film::Press::Remove) => self.film = None,
            None => {}
        }
    }

    pub fn ask_for_a_film(&mut self, ctx: &egui::Context) {
        let dialog = rfd::FileDialog::new().add_filter("Films", &["mp4", "mov", "m4v"]);
        if let Some(file) = dialog.pick_file() {
            self.attach_film(&file, ctx);
        }
    }

    pub fn ask_for_pictures(&mut self, ctx: &egui::Context) {
        let dialog = rfd::FileDialog::new().add_filter("Pictures", &READS);
        for file in dialog.pick_files().unwrap_or_default() {
            self.attach(Attached::file(&file, ctx));
        }
    }

    /// What is in view and goes along. Pressing it leaves it out.
    fn signs(&mut self, ui: &Ui, row: Rect, view: &View) {
        let p = ui.painter().with_clip_rect(row.expand(1.0));
        let on = self.with_view;
        let (color, sign) = match (view.copied, on) {
            (true, _) => (GOOD, GOOD),
            (_, true) => (SOFT, MUTED),
            _ => (FAINT, FAINT),
        };
        let mut x = row.left();
        for (picture, text) in &view.signs {
            // A little smaller than the rest, as in the bubbles of a list.
            let text = p.layout_no_wrap(text.clone(), look::font(TEXT, 12.0), color);
            let r = Rect::from_min_size(pos2(x, row.top()), vec2(text.size().x + 31.0, 22.0));
            if r.right() > row.right() {
                break;
            }
            match on {
                true => p.rect_filled(r, 5.0, SIGN),
                false => p.rect_stroke(r, 5.0, Stroke::new(1.0, LINE), StrokeKind::Inside),
            };
            icon(&p, r.left_center() + vec2(13.0, 0.0), picture, 12.0, sign);
            p.galley(
                pos2(r.left() + 24.0, r.center().y - text.size().y / 2.0 - 0.5),
                text,
                color,
            );
            x = r.right() + 5.0;
        }
        let whole = row.with_max_x((x - 5.0).max(row.left() + 1.0));
        let line = view.line.clone().unwrap_or_default();
        let name = match (view.copied, on) {
            (true, _) => "Copied",
            (_, true) => "Goes along",
            _ => "Stays here",
        };
        // The line has the second in it, which changes while the character plays.
        let response = look::press_as(ui, whole, "signs", &format!("{name}: {line}"), Some(on));
        look::focus(&p, &response, whole, 5.0);
        let about = if on {
            "This goes along with your message. Press to leave it out."
        } else {
            "Press to let it go along again."
        };
        if response
            .on_hover_text(format!("{line}\n\n{about}"))
            .clicked()
        {
            self.with_view = !on;
        }
    }

    /// What stands there before anything was said: a sign, a question, and ways to begin.
    fn nothing_said(&mut self, ui: &mut Ui, document: &Document) -> Option<Wish> {
        if self.found.bonekit.is_none() {
            let says = "It belongs beside this editor, and gives an agent its tools. Everything else here works without it.";
            hero(ui, "triangle-alert", "The program bonekit is missing", says);
            return None;
        }
        if self.agent().is_some() {
            let title = format!("What comes next for {}?", document.name);
            let says = "Say it in your own words, or begin with one of these. You can take back every change.";
            hero(ui, "bone", &title, says);
            ui.add_space(18.0);
            if let Some(agent) = self.agent().filter(|a| a.signed_out) {
                let title = format!("{} is not signed in", agent.name);
                let says = "Sign in with this line in a terminal. Bonekit sees it by itself.";
                card(ui, None, &title, says, Some(&agent.sign_in));
                ui.add_space(18.0);
            }
            let mut wish = chips(ui, beginnings(document));
            if self.has_earlier(document) {
                ui.add_space(20.0);
                let name = "Go on with the earlier conversation";
                if middle_button(ui, Some("history"), name, Weight::Quiet) {
                    wish = Some(Wish::GoOn);
                }
            }
            return wish;
        }
        if self.found.agents.is_empty() && self.service_shown() {
            let says = "Everything else here works without either.";
            hero(ui, "bot", "Who should do the work?", says);
            return service::two_ways(ui, self).map(Wish::Act);
        }
        if !self.found.agents.is_empty() {
            let says = "There is more than one on this computer. Your words go to the maker of the one that you choose.";
            hero(ui, "bot", "Who should do the work?", says);
            ui.add_space(18.0);
            if middle_button(ui, None, "Choose one", Weight::Solid) {
                self.menu = true;
            }
            return None;
        }
        let says = "An agent is a program with an AI that works for you, on your own account. None was found on this computer; everything else here works without one.";
        hero(ui, "bot", "No agent yet", says);
        ui.add_space(20.0);
        middle(
            ui,
            "As soon as one of these is installed, it is ready here:",
            MUTED,
        );
        ui.add_space(10.0);
        makers(ui);
        ui.add_space(20.0);
        let says = "Another one works too, if it speaks the Agent Client Protocol.";
        middle(ui, says, MUTED);
        ui.add_space(10.0);
        if middle_button(ui, None, "Choose a program of your own", Weight::Ghost) {
            self.naming = Some(self.settings.own.clone());
        }
        None
    }

    fn thread(&mut self, ui: &mut Ui, r: Rect, view: &View, document: &mut Document) -> Option<Go> {
        let mut wish = None;
        let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt("thread"));
        inside.shrink_clip_rect(r);
        let wide = r.width() - 2.0 * RIM;
        let mut area = ScrollArea::vertical()
            .auto_shrink(false)
            .stick_to_bottom(true);
        if self.to_end {
            area = area.vertical_scroll_offset(self.depth);
        }
        // Without a word yet, all of it stands in the middle, which needs to know how high it is.
        let empty = self.items.is_empty() && !self.busy();
        let id = ui.scope_id().with("high");
        let known = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0);
        let top = match empty {
            true => ((r.height() - known) * 0.46).max(16.0),
            false => 8.0,
        };
        // Only one button here stands out, and none beside a message that is ready to go.
        let writes = !self.busy() && !self.draft.trim().is_empty();
        let leads = self.items.iter().rposition(|i| match i {
            Item::Question(q) => q.answer.is_none(),
            Item::Changed(c) => c.state == State::Open && !writes,
            _ => false,
        });
        let list = area.show(&mut inside, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let mut page = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(
                ui.cursor().min + vec2(RIM, top),
                vec2(wide, f32::INFINITY),
            )));
            let ui_ = &mut page;
            ui_.spacing_mut().item_spacing = vec2(0.0, 0.0);
            if empty {
                wish = self.nothing_said(ui_, document);
            }
            // The middle of the sign of the step before this one. A line joins them past what was looked at.
            let mut before_step: Option<f32> = None;
            for (i, item) in self.items.iter().enumerate() {
                let is_step = matches!(item, Item::Step(_));
                if matches!(item, Item::Agent { text, .. } if is_for_the_editor(text)) {
                    continue;
                }
                if let Item::Step(Step { words: None, .. }) = item {
                    continue;
                }
                if i > 0 {
                    let near = is_step && before_step.is_some();
                    ui_.add_space(if near { 2.0 } else { GAP });
                }
                let sign = ui_.cursor().top() + 12.0;
                if let Some(before) = before_step.filter(|b| is_step && sign - b > 30.0) {
                    let x = ui_.cursor().left() + 6.5;
                    look::hair_down(ui_.painter(), x, before + 10.0..=sign - 10.0, EDGE);
                }
                before_step = is_step.then_some(sign);
                // The buttons of two cards have the same names.
                ui_.push_id(i, |ui| {
                    let shown = show(ui, i, item, view, document, leads == Some(i));
                    wish = wish.take().or(shown)
                });
            }
            if self.can_try_again() {
                ui_.add_space(8.0);
                let size = vec2(
                    look::button_width(ui_.painter(), "Try again", false),
                    look::BUTTON,
                );
                let (r, _) = ui_.allocate_exact_size(size, Sense::hover());
                let weight = if writes { Weight::Ghost } else { Weight::Solid };
                if look::button(ui_, r, None, "Try again", weight).clicked() {
                    wish = Some(Wish::TryAgain);
                }
            }
            // A step that is not done yet says it already.
            let open = |i: &Item| matches!(i, Item::Step(s) if s.live() && s.words.is_some());
            if let Some((name, seconds)) = self.at_work().filter(|_| !self.items.iter().any(open)) {
                let says = match self.stopping() {
                    true => format!("{name} is asked to stop"),
                    false => format!("{name} is at work"),
                };
                let says = self.run_in_words().unwrap_or(says);
                ui_.add_space(match before_step {
                    Some(_) => 2.0,
                    None => GAP,
                });
                at_work(ui_, &says, seconds);
            }
            if let Some(seconds) = self.adds_up() {
                ui_.add_space(GAP);
                at_work(ui_, &self.run_in_words().unwrap_or_default(), seconds);
            }
            let news = document.news_in_words();
            if !news.is_empty() && !self.tells(document) {
                ui_.add_space(GAP);
                told(ui_, &news);
            }
            let high = page.min_rect().height();
            if empty && (high - known).abs() > 0.5 {
                ui.data_mut(|d| d.insert_temp(id, high));
                ui.ctx().request_discard("the middle of the chat has moved");
            }
            ui.allocate_space(vec2(r.width(), top + high + 16.0));
        });
        look::fade(ui.painter(), &list, look::DOCK);
        let seen = list.inner_rect;
        let end = (list.content_size.y - seen.height()).max(0.0);
        // The list stays at its end by itself once a frame showed exactly that, and what is said meanwhile makes it
        // longer.
        if self.to_end {
            self.to_end = end != self.depth;
            ui.ctx().request_repaint();
        } else if end - list.state.clamped_offset().y > 60.0 {
            let place = seen.center_bottom() - vec2(0.0, 22.0);
            let place = Rect::from_center_size(place, vec2(30.0, 30.0));
            let down = look::press(ui, place, "To the latest", None);
            let fill = if down.hovered() {
                look::LIT
            } else {
                look::CHOSEN
            };
            look::solid(ui.painter(), place, 15.0, fill);
            icon(ui.painter(), place.center(), "arrow-down", 15.0, BRIGHT);
            look::focus(ui.painter(), &down, place, 15.0);
            if down.on_hover_text("To the latest").clicked() {
                self.to_end = true;
                ui.ctx().request_repaint();
            }
        }
        self.depth = end;
        match wish? {
            Wish::Answer(i, allow) => self.answer(i, allow),
            Wish::TakeBack(i, sure) => self.take_back(i, document, sure),
            Wish::BringBack(i) => self.bring_back(i, document),
            Wish::Keep(i) => self.keep(i, document),
            Wish::Before(i) => self.show_before(i, document),
            Wish::Again(i) => self.once_again(i, document),
            Wish::Finish(i) => self.let_it_finish(i, document, ui.ctx()),
            Wish::Only(i) => self.keep_only(i, document, ui.ctx()),
            Wish::Worked(i) => self.use_what_worked(i, document),
            Wish::Become(being) => self.become_another(being, document, ui.ctx()),
            Wish::GoOn => self.go_on(document, ui.ctx()),
            Wish::TryAgain => self.try_again(document, ui.ctx()),
            Wish::Show(picture) => self.large = Some(picture),
            Wish::Lines(i) => {
                if let Some(Item::Question(q)) = self.items.get_mut(i) {
                    q.open = !q.open;
                }
            }
            Wish::Begin(says) => {
                // What the person has written themselves stays.
                let own = self.draft.trim();
                let known = beginnings(document).iter().any(|(_, s)| s == own);
                self.draft = match own.is_empty() || known {
                    true => says,
                    false => format!("{own}\n{says}"),
                };
                self.begun = true;
                ui.ctx().request_repaint();
            }
            Wish::Act(act) => {
                // From the two ways, where nothing is chosen yet.
                if act != Act::Own {
                    self.choose(SERVICE);
                }
                if act != Act::Choose {
                    self.act(act, ui.ctx());
                }
            }
            Wish::Go(go) => return Some(go),
        }
        None
    }
}

/// A neutral card with a title, a few words, and a line for a terminal. `color` is that of a sign before the title.
fn card(ui: &mut Ui, color: Option<Color32>, title: &str, says: &str, line: Option<&str>) {
    const PAD: f32 = 12.0;
    let inner = ui.available_width() - 2.0 * PAD;
    let left = if color.is_some() { IN } else { 0.0 };
    let p = ui.painter().clone();
    let bold = |wide: f32| {
        let mut job = wrapped(title, BRIGHT, HELD, wide);
        job.sections[0].format.font_id = look::font(BOLD, SIZE);
        job
    };
    // The rows are laid out here for their height, and again as words that can be copied.
    let head = p.layout_job(bold(inner - left)).size().y;
    let words = match says {
        "" => 0.0,
        _ => p.layout_job(wrapped(says, SOFT, HELD, inner)).size().y + 6.0,
    };
    let command = line.map(|line| p.layout_job(wrapped(line, BRIGHT, USUAL, inner - 48.0)));
    let more = command.as_ref().map_or(0.0, |c| c.size().y + 14.0 + 10.0);
    let size = vec2(ui.available_width(), 2.0 * PAD + head + words + more);
    let (r, response) = ui.allocate_exact_size(size, Sense::hover());
    let name = match says {
        "" => title.to_string(),
        _ => format!("{title}. {says}"),
    };
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &name));
    p.rect(r, 10.0, RAISED, Stroke::new(1.0, EDGE), StrokeKind::Inside);
    let at = r.min + Vec2::splat(PAD);
    if let Some(color) = color {
        let middle = at + vec2(7.0, HELD / 2.0);
        icon(&p, middle, "triangle-alert", 14.0, color);
    }
    let mut put = |x: f32, y: f32, job: LayoutJob, salt: &str| {
        let place = Rect::from_min_max(pos2(at.x + x, y), r.max - Vec2::splat(PAD));
        let mut inside = ui.new_child(UiBuilder::new().max_rect(place).id_salt(salt));
        inside.add(Label::new(job).wrap().selectable(true));
    };
    put(left, at.y, bold(inner - left), "head");
    if !says.is_empty() {
        put(
            0.0,
            at.y + head + 6.0,
            wrapped(says, SOFT, HELD, inner),
            "words",
        );
    }
    if let (Some(line), Some(command)) = (line, command) {
        let size = vec2(inner, command.size().y + 14.0);
        let well = Rect::from_min_size(pos2(at.x, at.y + head + words + 10.0), size);
        terminal(ui, well, line, command);
    }
}

/// A line for a terminal, with a button that copies it.
pub fn terminal(ui: &Ui, r: Rect, line: &str, words: Arc<egui::Galley>) {
    let p = ui.painter();
    p.rect_filled(r, 6.0, look::DOCK);
    p.galley(r.min + vec2(10.0, 7.0), words, BRIGHT);
    let copy = Rect::from_center_size(pos2(r.right() - 17.0, r.center().y), vec2(26.0, 26.0));
    let name = format!("Copy {line}");
    if look::tool(ui, copy, "copy", &name, "", None).clicked() {
        ui.ctx().copy_text(line.into());
    }
}

/// Places of this width in rows, each row in the middle.
fn in_rows(ui: &mut Ui, wide: &[f32], high: f32, gap: f32) -> Vec<Rect> {
    let most = ui.available_width();
    let mut rows: Vec<Vec<f32>> = vec![];
    for one in wide.iter().map(|w| w.min(most)) {
        match rows.last_mut() {
            Some(row) if row.iter().map(|w| w + gap).sum::<f32>() + one <= most => row.push(one),
            _ => rows.push(vec![one]),
        }
    }
    let all = rows.len() as f32 * (high + gap) - gap;
    let (whole, _) = ui.allocate_exact_size(vec2(most, all.max(0.0)), Sense::hover());
    let mut out = vec![];
    let mut y = whole.top();
    for row in rows {
        let long = row.iter().map(|w| w + gap).sum::<f32>() - gap;
        let mut x = (whole.center().x - long / 2.0).round();
        for one in row {
            out.push(Rect::from_min_size(pos2(x, y), vec2(one, high)));
            x += one + gap;
        }
        y += high + gap;
    }
    out
}

/// The names of the agents that can be used, as small signs.
fn makers(ui: &mut Ui) {
    let p = ui.painter().clone();
    let font = look::font(TEXT, 12.0);
    let names = MAKERS
        .iter()
        .map(|m| p.layout_no_wrap(m.name.into(), font.clone(), SOFT));
    let names: Vec<_> = names.collect();
    let wide: Vec<f32> = names.iter().map(|n| n.size().x + 32.0).collect();
    let places = in_rows(ui, &wide, 24.0, 5.0);
    let whole = places.iter().fold(Rect::NOTHING, |all, r| all.union(*r));
    let all: Vec<&str> = MAKERS.iter().map(|m| m.name).collect();
    let response = ui.interact(whole, ui.scope_id().with("makers"), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, all.join(", ")));
    for ((r, name), maker) in places.into_iter().zip(names).zip(&MAKERS) {
        p.rect_filled(r, 5.0, SIGN);
        let sign = format!("@{}", maker.id);
        icon(&p, r.left_center() + vec2(14.0, 0.0), &sign, 13.0, SOFT);
        let at = r.left_center() + vec2(25.0, -name.size().y / 2.0);
        p.galley(at, name, SOFT);
    }
}

/// Ways to begin. Pressing one gives its sentence.
fn chips(ui: &mut Ui, all: Vec<(&'static str, String)>) -> Option<Wish> {
    let p = ui.painter().clone();
    let words = |name: &str, color| p.layout_no_wrap(name.into(), look::font(TEXT, SIZE), color);
    let wide: Vec<f32> = all
        .iter()
        .map(|(name, _)| words(name, SOFT).size().x + 24.0)
        .collect();
    let mut wish = None;
    for (r, (name, says)) in in_rows(ui, &wide, look::BUTTON, 8.0).into_iter().zip(all) {
        let response = look::press(ui, r, name, None);
        let (ground, edge, color) = match response.hovered() {
            true => (look::CHOSEN, look::white(0.2), BRIGHT),
            false => (RAISED, EDGE, SOFT),
        };
        p.rect(r, 7.0, ground, Stroke::new(1.0, edge), StrokeKind::Inside);
        let name = words(name, color);
        p.galley(r.center() - name.size() / 2.0, name, color);
        look::focus(&p, &response, r, 7.0);
        if response.on_hover_text(&says).clicked() {
            wish = Some(Wish::Begin(says));
        }
    }
    wish
}

/// A sign, a headline and a few words, below each other in the middle.
fn hero(ui: &mut Ui, picture: &str, title: &str, says: &str) {
    let size = vec2(ui.available_width(), 44.0);
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.circle(r.center(), 22.0, RAISED, Stroke::new(1.0, LINE));
    icon(p, r.center(), picture, 20.0, BRIGHT);
    ui.add_space(16.0);
    let mut job = job(title, BRIGHT);
    let form = &mut job.sections[0].format;
    (form.font_id, form.line_height) = (look::font(BOLD, 15.0), Some(21.0));
    in_the_middle(ui, job);
    ui.add_space(6.0);
    middle(ui, says, SOFT);
}

/// Words with every line in the middle.
fn middle(ui: &mut Ui, text: &str, color: Color32) {
    in_the_middle(ui, job(text, color));
}

fn in_the_middle(ui: &mut Ui, job: LayoutJob) {
    ui.with_layout(Layout::top_down(Align::Center), |ui| {
        ui.add(Label::new(job).wrap().selectable(true));
    });
}

fn middle_button(ui: &mut Ui, picture: Option<&str>, name: &str, weight: Weight) -> bool {
    let wide = look::button_width(ui.painter(), name, picture.is_some());
    let r = in_rows(ui, &[wide], look::BUTTON, 0.0)[0];
    look::button(ui, r, picture, name, weight).clicked()
}

/// Words in one line that end in dots where there is no more room.
fn one_line(
    ui: &Ui,
    text: &str,
    weight: &'static str,
    color: Color32,
    wide: f32,
) -> Arc<egui::Galley> {
    let mut job = LayoutJob::simple_singleline(text.into(), look::font(weight, SIZE), color);
    job.wrap = TextWrapping::truncate_at_width(wide.max(0.0));
    ui.painter().layout_job(job)
}

fn paragraph(ui: &mut Ui, text: &str, color: Color32) {
    ui.add(Label::new(job(text, color)).selectable(true));
}

/// A part of a circle that turns while something goes on.
pub fn spinner(ui: &Ui, middle: egui::Pos2) {
    // Slowly, because every step paints the whole window.
    const STEP: f64 = 0.1;
    let turned = (ui.input(|i| i.time) / STEP).floor() as f32 * 0.5;
    let at = |i: i32| {
        // It begins at the right and leaves a fifth open.
        let way = Vec2::angled(turned + i as f32 / 24.0 * 5.05);
        middle + way * 5.25
    };
    let line = (0..=24).map(at).collect();
    ui.painter().add(Shape::line(line, Stroke::new(0.95, NEWS)));
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_secs_f64(STEP));
}

fn at_work(ui: &mut Ui, says: &str, seconds: u64) {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    let whole = format!("{says}, {seconds} s");
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &whole));
    spinner(ui, r.left_center() + vec2(7.0, 0.0));
    let p = ui.painter();
    let after = format!("{seconds} s");
    let right = r.right_center();
    let end = look::text(p, right, Align2::RIGHT_CENTER, &after, TEXT, SMALL, MUTED);
    let words = one_line(ui, says, TEXT, BRIGHT, end.left() - r.left() - IN - 8.0);
    let at = r.left_center() + vec2(IN, -words.size().y / 2.0);
    p.galley(at, words, BRIGHT);
}

/// What another program has changed while nobody talks here.
fn told(ui: &mut Ui, news: &str) {
    let head = "Changed by another program";
    let wide = ui.available_width();
    let words = ui
        .painter()
        .layout_job(wrapped(news, BRIGHT, HELD, wide - 24.0));
    let (card, response) =
        ui.allocate_exact_size(vec2(wide, words.size().y + 46.0), Sense::hover());
    blue(ui, card, head);
    ui.painter()
        .galley(card.min + vec2(12.0, 34.0), words, BRIGHT);
    let text = format!("{head}: {news}");
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &text));
}

/// The ground and the title of a card about changes. Gives the place of the title.
fn blue(ui: &Ui, card: Rect, title: &str) -> Rect {
    let p = ui.painter();
    p.rect(
        card,
        10.0,
        BLUE,
        Stroke::new(1.0, BLUE_EDGE),
        StrokeKind::Inside,
    );
    look::diamond(p, card.min + vec2(18.0, 21.0), 12.0, NEWS);
    let at = card.min + vec2(31.0, 21.0);
    look::text(p, at, Align2::LEFT_CENTER, title, BOLD, SIZE, BRIGHT)
}

/// `leads` is the card whose button stands out.
fn show(
    ui: &mut Ui,
    i: usize,
    item: &Item,
    view: &View,
    document: &Document,
    leads: bool,
) -> Option<Wish> {
    match item {
        Item::Person(message) => {
            bubble(ui, &message.text);
            sent(ui, &message.pictures, message.film.is_some())
        }
        Item::Agent { text, .. } => {
            ui.add(Label::new(written(text)).selectable(true));
            None
        }
        Item::Step(step) => self::step(ui, step, view),
        Item::Question(q) => question(ui, i, q, leads),
        Item::Changed(c) => changed(ui, i, c, view, document, leads),
        Item::Note {
            text, line, bad, ..
        } => {
            note(ui, text, line.as_deref(), *bad);
            None
        }
    }
}

fn bubble(ui: &mut Ui, text: &str) {
    const SIDE: f32 = 12.0;
    let whole = ui.available_width();
    // What stands at the right has to be seen at a glance, also in a narrow panel.
    let most = (whole - 28.0).min(290.0);
    let job = wrapped(text, BRIGHT, HELD, most - 2.0 * SIDE);
    let words = ui.painter().layout_job(job);
    // As wide as it may be once there is a second line, so that the bubbles below each other look alike.
    let wide = match words.rows.len() {
        1 => words.size().x + 2.0 * SIDE,
        _ => most,
    };
    let size = vec2(wide, words.size().y + 18.0);
    let (row, _) = ui.allocate_exact_size(vec2(whole, size.y), Sense::hover());
    let r = Rect::from_min_size(pos2(row.right() - size.x, row.top()), size);
    let round = CornerRadius {
        nw: 12,
        ne: 12,
        sw: 12,
        se: 4,
    };
    ui.painter().rect_filled(r, round, RAISED);
    let place = Rect::from_min_size(
        r.min + vec2(SIDE, 9.0),
        vec2(most - 2.0 * SIDE, size.y - 18.0),
    );
    let mut inside = ui.new_child(UiBuilder::new().max_rect(place).id_salt("bubble"));
    inside.add(Label::new(wrapped(text, BRIGHT, HELD, most - 2.0 * SIDE)).selectable(true));
}

/// The pictures that went along with a message, whole and in rows that end at the right. That of a film is the last one.
fn sent(ui: &mut Ui, pictures: &[Arc<Picture>], film: bool) -> Option<Wish> {
    const BETWEEN: f32 = 4.0;
    if pictures.is_empty() {
        return None;
    }
    let wide = ui.available_width();
    // One by itself may be seen. Several stand together.
    let high = if pictures.len() == 1 { 140.0 } else { 72.0 };
    let sizes = pictures.iter().map(|picture| {
        let [w, h] = picture.size.map(|n| n as f32);
        let shape = (w / h).clamp(0.5, 3.0);
        let wide = (high * shape).min(wide - 28.0);
        vec2(wide, wide / shape)
    });
    let mut rows: Vec<Vec<Vec2>> = vec![];
    for size in sizes {
        let long = |row: &Vec<Vec2>| row.iter().map(|s| s.x + BETWEEN).sum::<f32>();
        match rows.last_mut() {
            Some(row) if long(row) + size.x <= wide => row.push(size),
            _ => rows.push(vec![size]),
        }
    }
    let mut wish = None;
    let mut i = 0;
    for row in rows {
        ui.add_space(BETWEEN);
        let high = row.iter().map(|s| s.y).fold(0.0, f32::max);
        let (place, _) = ui.allocate_exact_size(vec2(wide, high), Sense::hover());
        let long = row.iter().map(|s| s.x + BETWEEN).sum::<f32>() - BETWEEN;
        let mut at = place.right_top() - vec2(long, 0.0);
        for size in row {
            let (r, picture) = (Rect::from_min_size(at, size), &pictures[i]);
            i += 1;
            let name = format!("Sent {i}: {}", picture.name);
            if attach::thumb(ui, r, picture, &name) {
                wish = Some(Wish::Show(picture.clone()));
            }
            if film && i == pictures.len() {
                let sign = Rect::from_min_size(r.min + vec2(5.0, 5.0), vec2(22.0, 20.0));
                let p = ui.painter();
                p.rect_filled(sign, 5.0, Color32::from_black_alpha(170));
                icon(p, sign.center(), "film", 13.0, BRIGHT);
            }
            at.x += size.x + BETWEEN;
        }
    }
    wish
}

impl Step {
    /// Neither done nor given up.
    fn live(&self) -> bool {
        !self.refused && !matches!(&self.tool.status[..], "completed" | "failed")
    }
}

fn step(ui: &mut Ui, step: &Step, view: &View) -> Option<Wish> {
    let [what, about] = step.words.as_ref()?;
    // What waits for an answer has not happened.
    let what = match step.asks {
        true if what == "Ran a command" => "Wants to run a command".into(),
        true => what.replacen("Changed", "Wants to change", 1),
        false => what.clone(),
    };
    // Such as when it was stopped in the middle.
    let failed = step.tool.status == "failed" && !step.refused;
    let about = match failed && step.tool.kind != "failure" {
        true => "not done",
        false => about,
    };
    let wide = ui.available_width();
    let live = step.live();
    let color = if live { BRIGHT } else { SOFT };
    let form = |color| TextFormat {
        line_height: Some(HELD),
        ..form(TEXT, color)
    };
    let mut job = LayoutJob::default();
    job.append(&what, 0.0, form(color));
    let words = about.split_whitespace().collect::<Vec<_>>().join(" ");
    if !words.is_empty() {
        job.append(&words, 8.0, form(MUTED));
    }
    // A command may be a whole page. The rest of it stands beside the pointer.
    (job.wrap.max_width, job.wrap.max_rows) = (wide - IN, 3);
    let text = ui.painter().layout_job(job);
    let size = vec2(wide, (text.size().y + 6.0).max(24.0));
    let (r, response) = ui.allocate_exact_size(size, Sense::hover());
    let says = format!("{what} {about}").trim().to_string();
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &says));
    let p = ui.painter();
    let middle = r.left_top() + vec2(7.0, 12.0);
    match live {
        true => spinner(ui, middle),
        false if failed || step.refused => icon(p, middle, "x", 14.0, MUTED),
        false => icon(p, middle, "check", 14.0, MUTED),
    }
    let cut = text.elided;
    p.galley(r.min + vec2(IN, 12.0 - HELD / 2.0), text, color);
    if cut {
        response.on_hover_text(about);
    }
    sheet(ui, step.sheet.as_ref()?, view)
}

/// The moments that the agent has looked at, each as a small picture. Pressing one goes there.
fn sheet(ui: &mut Ui, sheet: &Sheet, view: &View) -> Option<Wish> {
    const LEFT: f32 = IN;
    const BETWEEN: f32 = 3.0;
    let wide = ui.available_width() - LEFT;
    if sheet.moments.is_empty() {
        let [w, h] = sheet.texture.resolution().map(|n| n as f32);
        let k = (wide / w).min(180.0 / h);
        let size = vec2(ui.available_width(), h * k + 8.0);
        let (row, _) = ui.allocate_exact_size(size, Sense::hover());
        let r = Rect::from_min_size(row.min + vec2(LEFT, 3.0), vec2(w * k, h * k));
        egui::Image::new((sheet.texture.id(), r.size()))
            .corner_radius(4)
            .paint_at(ui, r);
        return None;
    }
    let across = ((wide + BETWEEN) / (FILM.x + BETWEEN)).floor().max(1.0) as usize;
    // The rows end where everything else does.
    let film = FILM * ((wide + BETWEEN) / across as f32 - BETWEEN) / FILM.x;
    let rows = sheet.moments.len().div_ceil(across) as f32;
    let high = rows * (film.y + BETWEEN) - BETWEEN + 9.0;
    let (whole, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
    // The moment nearest to the one in view.
    let far = |at: f64| view.now.map_or(f64::MAX, |(_, now)| (now - at).abs());
    let here = sheet
        .moments
        .iter()
        .enumerate()
        .filter(|(_, m)| view.now.is_some_and(|n| n.0 == m.0));
    let here = here
        .min_by(|a, b| far(a.1.1).total_cmp(&far(b.1.1)))
        .map(|m| m.0);
    let mut wish = None;
    for (i, (clip, second)) in sheet.moments.iter().enumerate() {
        let at = vec2((i % across) as f32, (i / across) as f32) * (film + Vec2::splat(BETWEEN));
        let r = Rect::from_min_size(whole.min + vec2(LEFT, 4.0) + at, film);
        let one = vec2(1.0 / sheet.columns as f32, 1.0 / sheet.rows as f32);
        let corner = pos2(
            (i % sheet.columns) as f32 * one.x,
            (i / sheet.columns) as f32 * one.y,
        );
        // The lower part of the square: the character stands there, and above it only the name of the moment.
        let part = vec2(1.0, FILM.y / FILM.x);
        let uv = Rect::from_min_size(corner + vec2(0.0, one.y * (1.0 - part.y)), one * part);
        let name = match clip.is_empty() {
            true => "as drawn".to_string(),
            false => format!("{clip} {second:.2} s"),
        };
        let response = look::press(
            ui,
            r,
            &format!("Moment {}: {name}", i + 1),
            Some(here == Some(i)),
        );
        egui::Image::new((sheet.texture.id(), film))
            .uv(uv)
            .corner_radius(4)
            .paint_at(ui, r);
        let edge = match (here == Some(i), response.hovered()) {
            (true, _) => Stroke::new(1.5, ACCENT_LIGHT),
            (_, true) => Stroke::new(1.5, SOFT),
            _ => Stroke::new(1.0, Color32::from_black_alpha(128)),
        };
        ui.painter().rect_stroke(r, 4.0, edge, StrokeKind::Outside);
        if response.on_hover_text(name).clicked() && !clip.is_empty() {
            wish = Some(Wish::Go((clip.clone(), Some(*second))));
        }
    }
    wish
}

/// The card with which the agent asks whether it may.
fn question(ui: &mut Ui, i: usize, q: &Question, leads: bool) -> Option<Wish> {
    const PAD: f32 = 12.0;
    let wide = ui.available_width();
    let inner = wide - 2.0 * PAD;
    let p = ui.painter().clone();
    let words = (!q.text.is_empty()).then(|| {
        let mut job = coded(&q.text, SOFT, HELD);
        job.wrap.max_width = inner;
        p.layout_job(job)
    });
    let more = if q.open { &q.lines } else { &q.detail };
    let detail = (!more.is_empty()).then(|| {
        let job = wrapped(more, SOFT, HELD, inner - 20.0);
        p.layout_job(job).size().y.min(160.0) + 14.0
    });
    let mut high = 10.0 + 22.0 + 2.0;
    high += words.as_ref().map_or(0.0, |w| w.size().y + 10.0);
    high += detail.map_or(0.0, |d| d + 10.0);
    let last = if q.answer.is_some() { 18.0 } else { 28.0 };
    let (card, _) = ui.allocate_exact_size(vec2(wide, high + last + PAD), Sense::hover());
    p.rect(
        card,
        10.0,
        RAISED,
        Stroke::new(1.0, EDGE),
        StrokeKind::Inside,
    );
    let y = card.top() + 21.0;
    icon(&p, pos2(card.left() + PAD + 7.0, y), "shield", 14.0, SOFT);
    let at = pos2(card.left() + PAD + 21.0, y);
    let head = look::text(&p, at, Align2::LEFT_CENTER, &q.title, BOLD, SIZE, BRIGHT);
    let response = ui.interact(head, ui.scope_id().with("title"), Sense::hover());
    let says = format!("{} {}", q.title, q.text.replace('`', ""));
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, says.trim()));
    let mut y = card.top() + 34.0;
    if let Some(words) = words {
        let next = y + words.size().y + 10.0;
        p.galley(pos2(card.left() + PAD, y), words, SOFT);
        y = next;
    }
    if let Some(detail) = detail {
        // All of it can be read before somebody answers.
        let well = Rect::from_min_size(pos2(card.left() + PAD, y), vec2(inner, detail));
        p.rect_filled(well, 6.0, look::DOCK);
        let place = well.shrink2(vec2(10.0, 7.0));
        let mut inside = ui.new_child(UiBuilder::new().max_rect(place).id_salt("detail"));
        inside.shrink_clip_rect(place);
        ScrollArea::vertical()
            .auto_shrink(false)
            .show(&mut inside, |ui| {
                let job = wrapped(more, SOFT, HELD, place.width());
                ui.add(Label::new(job).selectable(true));
            });
        y += detail + 10.0;
    }
    if let Some(allow) = q.answer {
        let says = if allow { "Allowed once" } else { "Refused" };
        let at = pos2(card.left() + PAD, y + 9.0);
        look::text(&p, at, Align2::LEFT_CENTER, says, TEXT, SIZE, MUTED);
        return None;
    }
    let mut x = card.left() + PAD;
    let mut wish = None;
    let first = if leads { Weight::Solid } else { Weight::Ghost };
    for (name, weight) in [("Allow", first), ("Refuse", Weight::Ghost)] {
        let wide = look::button_width(&p, name, false);
        let r = Rect::from_min_size(pos2(x, y), vec2(wide, look::BUTTON));
        let response = look::button(ui, r, None, name, weight);
        let allow = name == "Allow";
        let about = if allow {
            "This once"
        } else {
            "It hears that it may not"
        };
        if response.on_hover_text(about).clicked() {
            wish = Some(Wish::Answer(i, allow));
        }
        x += wide + 6.0;
    }
    if !q.lines.is_empty() {
        let name = if q.open { "Hide lines" } else { "Show lines" };
        let wide = look::button_width(&p, name, false);
        let at = pos2(card.right() - PAD - wide, y);
        let r = Rect::from_min_size(at, vec2(wide, look::BUTTON));
        if look::button(ui, r, None, name, Weight::Quiet).clicked() {
            wish = Some(Wish::Lines(i));
        }
    }
    wish
}

/// The card about what a message has changed.
fn changed(
    ui: &mut Ui,
    i: usize,
    c: &Changed,
    view: &View,
    document: &Document,
    leads: bool,
) -> Option<Wish> {
    const PAD: f32 = 12.0;
    const BETWEEN: f32 = 3.0;
    let wide = ui.available_width();
    let inner = wide - 2.0 * PAD;
    let p = ui.painter().clone();
    // Work that cannot be built is no result: nothing is told of it, and there is nothing to keep.
    let worked = c.what_worked(document).is_some();
    let unfinished = (c.state != State::Back && c.is_unfinished()).then(|| Told {
        title: "Not finished".into(),
        clip: None,
        rows: vec![changed::said(if worked { WORKED } else { UNFINISHED })],
    });
    // It was about one clip, and others look different too.
    let also = c
        .also
        .as_ref()
        .filter(|_| matches!(c.state, State::Open | State::Asks) && unfinished.is_none());
    let others = also.map(|also| {
        let mut told = c.told.clone();
        told.rows.push(changed::others(&also.names));
        told
    });
    let told = unfinished.as_ref().or(others.as_ref()).unwrap_or(&c.told);
    let unfinished = unfinished.is_some();
    let plain = |text: &str| p.layout_no_wrap(text.into(), look::font(TEXT, SIZE), BRIGHT);
    let long = told.rows.iter().map(|r| plain(&r.name).size().x);
    let column = match long.fold(0.0, f32::max).min(120.0) {
        0.0 => 0.0,
        wide => wide + 12.0,
    };
    // Before and after stand in one line if there is room for both, and below each other if there is not.
    let lines: Vec<_> = told
        .rows
        .iter()
        .map(|row| {
            let room = inner - column;
            let after = p.layout_job(wrapped(&row.after, BRIGHT, USUAL, room));
            let before = row.before.as_ref().map(|text| {
                let mut job = wrapped(text, MUTED, USUAL, room);
                let line = Stroke::new(1.0, Color32::from_white_alpha(77));
                job.sections[0].format.strikethrough = line;
                p.layout_job(job)
            });
            let beside = before
                .as_ref()
                .is_none_or(|b| b.size().x + 23.0 + after.size().x <= room);
            let high = match &before {
                Some(before) if !beside => before.size().y + after.size().y,
                _ => after.size().y,
            };
            (row, before, after, beside, high)
        })
        .collect();
    let high: f32 = lines.iter().map(|l| l.4 + BETWEEN).sum::<f32>() - BETWEEN;
    let asks = match c.mixed {
        true => "You have saved changes meanwhile. Taking this back takes those back too.",
        false => "The files have changed since. Taking this back takes that back too.",
    };
    let asks = (c.state == State::Asks).then(|| p.layout_job(wrapped(asks, BRIGHT, HELD, inner)));
    let more = asks.as_ref().map_or(0.0, |t| t.size().y + 10.0);
    // Of an answer that changed nothing there is nothing to keep, but it can be looked at.
    let came = c.asked.as_ref().map(|a| &a.came);
    let refused = matches!(came, Some(Came::Refused(..)));
    let same = matches!(came, Some(Came::Same));
    let buttons = if c.state == State::Kept && !refused || same {
        0.0
    } else {
        10.0 + look::BUTTON
    };
    let only = also.map(|also| format!("Keep only {}", few(&also.meant)));
    let only = only.or_else(|| worked.then(|| "Use what worked".into()));
    let buttons = buttons + only.as_ref().map_or(0.0, |_| look::BUTTON + 6.0);
    // A drawing that has begun to move shows itself, and what it is.
    let made = c.asked.as_ref().and_then(|a| a.made.as_ref());
    let made = made.filter(|_| c.state == State::Open && leads);
    let life = if made.is_some() {
        ALIVE.y + 10.0 + 32.0 + 10.0
    } else {
        0.0
    };
    let look = match document.looks_back() {
        true => "Now",
        false => "Before",
    };
    let first = ["Keep", "Take back", "Let it finish"];
    let first = if unfinished { &first[1..] } else { &first[..2] };
    let first = first.iter().map(|n| look::button_width(&p, n, false) + 6.0);
    // Where it has no room beside the others it stands below them, and stays there as the shorter *Now*.
    let below = c.state == State::Open
        && !refused
        && !same
        && made.is_none()
        && first.sum::<f32>() + look::button_width(&p, "Before", true) > inner;
    let buttons = buttons + if below { look::BUTTON + 6.0 } else { 0.0 };
    let size = vec2(wide, 10.0 + 22.0 + 6.0 + high + life + more + buttons + PAD);
    let (card, response) = ui.allocate_exact_size(size, Sense::hover());
    let title = match c.state {
        State::Open | State::Asks => told.title.clone(),
        State::Kept if refused || same => told.title.clone(),
        State::Kept => format!("{}, and kept", told.title),
        State::Back => "Taken back".into(),
    };
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &title));
    let mut wish = None;
    let head = blue(ui, card, &title);
    let mut go = |ui: &Ui, r: Rect, name: &str, clip: &str| {
        let response = look::press(ui, r, name, None);
        if response.hovered() {
            look::hair_across(&p, r.x_range(), r.bottom() - 1.0, SOFT);
        }
        look::focus(&p, &response, r.expand(2.0), 4.0);
        if response.on_hover_text(format!("Go to {clip}")).clicked() {
            wish = Some(Wish::Go((clip.into(), None)));
        }
    };
    if let Some(clip) = &told.clip {
        go(ui, head, &format!("Go to {clip}"), clip);
    }
    let mut y = card.top() + 37.5;
    let mut becomes = None;
    if let Some(made) = made {
        let side = ((inner - 28.0) / 2.0).min(ALIVE.x);
        let first = Rect::from_min_size(pos2(card.left() + PAD, y), vec2(side, ALIVE.y));
        let second = first.translate(vec2(inner - side, 0.0));
        let Pictures { both, pale, mark } = view
            .alive
            .as_ref()
            .map_or_else(Pictures::default, |a| Pictures { ..*a });
        let ground = if pale { look::SHEET } else { look::WELL };
        // Each of them shows itself large on the canvas.
        let back = document.looks_back();
        let all = [
            (first, "The drawing", "See the drawing as it was"),
            (second, "Moving", "See it move"),
        ];
        for (n, (r, name, about)) in all.into_iter().enumerate() {
            let on = (n == 0) == back;
            let response = look::press(ui, r, name, Some(on)).on_hover_text(about);
            if response.clicked() && !on {
                becomes = Some(Wish::Before(i));
            }
            p.rect_filled(r, 8.0, ground);
            if let Some(picture) = both[n] {
                let place = r.with_max_y(r.bottom() - CALLED);
                let size = vec2(ALIVE.x, ALIVE.y - CALLED);
                let size = size * (place.width() / size.x);
                let place = Rect::from_center_size(place.center(), size);
                p.image(picture, place, look::whole(), Color32::WHITE);
                if let Some(mark) = mark.filter(|_| n == 0) {
                    let at = |at: egui::Pos2| place.min + at.to_vec2() * place.size();
                    let mark = Rect::from_min_max(at(mark.min), at(mark.max)).expand(2.0);
                    let line = Stroke::new(1.5, look::HIT);
                    p.rect_stroke(
                        mark.intersect(r.shrink(3.0)),
                        3.0,
                        line,
                        StrokeKind::Outside,
                    );
                }
            }
            let edge = if on || response.hovered() { NEWS } else { EDGE };
            p.rect_stroke(r, 8.0, Stroke::new(1.0, edge), StrokeKind::Inside);
            look::focus(&p, &response, r, 8.0);
            let color = if pale { look::INK } else { SOFT };
            let at = pos2(r.center().x, r.bottom() - 11.0);
            look::text(&p, at, Align2::CENTER_CENTER, name, MEDIUM, SMALL, color);
        }
        icon(
            &p,
            pos2(card.center().x, first.center().y),
            "arrow-right",
            12.0,
            MUTED,
        );
        y += ALIVE.y + 10.0;
        let place = Rect::from_min_size(
            pos2(card.left() + PAD, y),
            vec2(look::choices_width(&p, &Being::SHORT, false), 28.0),
        );
        let on = Being::ALL
            .iter()
            .position(|b| *b == made.being)
            .unwrap_or(0);
        match view.now_is.filter(|_| view.may_become) {
            Some(now) => {
                let on = Being::ALL.iter().position(|b| *b == now).unwrap_or(on);
                if let Some(new) = look::choices(ui, place, &Being::SHORT, &[], &[], on) {
                    becomes = Some(Wish::Become(Being::ALL[new]));
                }
            }
            None => look::only_one(ui, place, &Being::SHORT, on, "Not while the agent works"),
        }
        y += 32.0 + 10.0;
    }
    for (n, (row, before, after, beside, high)) in lines.into_iter().enumerate() {
        let place = Rect::from_min_size(pos2(card.left() + PAD, y), vec2(inner, high));
        let left = p.with_clip_rect(
            place
                .with_max_x(place.left() + column)
                .expand2(vec2(0.0, 2.0)),
        );
        let name = wrapped(&row.name, SOFT, USUAL, f32::INFINITY);
        let name = left.layout_job(name);
        let end = Rect::from_min_size(place.min, name.size());
        left.galley(place.min, name, SOFT);
        let says = match &row.before {
            Some(before) => format!("{} {before}, now {}", row.name, row.after),
            None => format!("{} {}", row.name, row.after),
        };
        let says = says.trim();
        match &row.clip {
            Some(clip) => go(ui, end, says, clip),
            None => {
                let response = ui.interact(place, ui.scope_id().with(("row", n)), Sense::hover());
                response.widget_info(|| WidgetInfo::labeled(Role::Label, true, says));
            }
        }
        let mut at = place.min + vec2(column, 0.0);
        if let Some(before) = before {
            let size = before.size();
            p.galley(at, before, MUTED);
            if beside {
                let middle = at + vec2(size.x + 11.5, USUAL / 2.0);
                icon(&p, middle, "arrow-right", 11.0, MUTED);
                at.x += size.x + 23.0;
            } else {
                at.y += size.y;
            }
        }
        p.galley(at, after, BRIGHT);
        y += high + BETWEEN;
    }
    wish = wish.or(becomes);
    y += 10.5 - BETWEEN;
    if let Some(asks) = asks {
        let high = asks.size().y;
        p.galley(pos2(card.left() + PAD, y), asks, BRIGHT);
        y += high + 10.0;
    }
    if let Some(name) = &only {
        let wide = look::button_width(&p, name, false).min(inner);
        let r = Rect::from_min_size(pos2(card.left() + PAD, y), vec2(wide, look::BUTTON));
        let weight = if leads { Weight::Solid } else { Weight::Ghost };
        if look::button(ui, r, None, name, weight).clicked() {
            wish = Some(if worked {
                Wish::Worked(i)
            } else {
                Wish::Only(i)
            });
        }
        y += look::BUTTON + 6.0;
    }
    let mut x = card.left() + PAD;
    let mut press = |ui: &Ui, name: &str, weight: Weight| {
        let size = vec2(look::button_width(&p, name, false), look::BUTTON);
        let r = Rect::from_min_size(pos2(x, y), size);
        x = r.right() + 6.0;
        look::button(ui, r, None, name, weight).clicked()
    };
    match c.state {
        _ if same => {}
        _ if refused => {
            let name = match document.looks_back() {
                true => "Yours again",
                false => "Its answer",
            };
            if press(ui, name, Weight::Ghost) {
                wish = Some(Wish::Before(i));
            }
        }
        State::Open => {
            let first = if leads && only.is_none() {
                Weight::Solid
            } else {
                Weight::Ghost
            };
            let back = if unfinished { first } else { Weight::Ghost };
            if !unfinished && press(ui, "Keep", first) {
                wish = Some(Wish::Keep(i));
            }
            if press(ui, "Take back", back) {
                wish = Some(Wish::TakeBack(i, false));
            }
            if unfinished && press(ui, "Let it finish", Weight::Ghost) {
                wish = Some(Wish::Finish(i));
            }
            if made.is_some() && press(ui, "Ask again", Weight::Quiet) {
                wish = Some(Wish::Again(i));
            }
            let size = vec2(look::button_width(&p, look, true), look::BUTTON);
            let at = match below {
                true => pos2(card.left() + PAD, y + look::BUTTON + 6.0),
                false => pos2(card.right() - PAD - size.x, y),
            };
            let r = Rect::from_min_size(at, size);
            // Of what has begun to move, the two pictures are the buttons.
            if made.is_none() && look::button(ui, r, Some("eye"), look, Weight::Quiet).clicked() {
                wish = Some(Wish::Before(i));
            }
        }
        State::Asks => {
            if press(ui, "Take all of it back", Weight::Ghost) {
                wish = Some(Wish::TakeBack(i, true));
            }
            if !unfinished && press(ui, "Keep", Weight::Ghost) {
                wish = Some(Wish::Keep(i));
            }
            if unfinished && press(ui, "Let it finish", Weight::Ghost) {
                wish = Some(Wish::Finish(i));
            }
        }
        State::Back => {
            if press(ui, "Bring it back", Weight::Ghost) {
                wish = Some(Wish::BringBack(i));
            }
        }
        State::Kept => {}
    }
    wish
}

fn note(ui: &mut Ui, text: &str, line: Option<&str>, bad: bool) {
    if bad {
        // The first sentence says what is wrong, the others why and what to do.
        let (title, says) = text.split_once(". ").unwrap_or((text, ""));
        return card(ui, Some(HIT), title, says, line);
    }
    paragraph(ui, text, MUTED);
    let Some(line) = line else { return };
    ui.add_space(8.0);
    let wide = ui.available_width();
    let words = wrapped(line, BRIGHT, USUAL, wide - 48.0);
    let words = ui.painter().layout_job(words);
    let size = vec2(wide, words.size().y + 14.0);
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect_stroke(r, 6.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
    terminal(ui, r.shrink(1.0), line, words);
}

fn form(weight: &'static str, color: Color32) -> TextFormat {
    TextFormat {
        font_id: look::font(weight, SIZE),
        color,
        line_height: Some(SAID),
        ..Default::default()
    }
}

fn job(text: &str, color: Color32) -> LayoutJob {
    wrapped(text, color, SAID, f32::INFINITY)
}

/// Lines of this height, not longer than `wide`.
fn wrapped(text: &str, color: Color32, high: f32, wide: f32) -> LayoutJob {
    let format = TextFormat {
        line_height: Some(high),
        ..form(TEXT, color)
    };
    let mut job = LayoutJob::single_section(text.into(), format);
    job.wrap.max_width = wide;
    job
}

/// A name from a file, on a ground of its own.
fn code() -> TextFormat {
    TextFormat {
        background: CODE,
        background_margin: Margin::symmetric(5, 1),
        background_corner_radius: CornerRadius::same(4),
        expand_bg: 0.0,
        ..form(TEXT, BRIGHT)
    }
}

/// Words in which names stand in `signs`.
fn coded(text: &str, color: Color32, high: f32) -> LayoutJob {
    let mut out = LayoutJob::default();
    for (i, part) in text.split('`').enumerate().filter(|(_, p)| !p.is_empty()) {
        let format = if i % 2 == 1 {
            code()
        } else {
            form(TEXT, color)
        };
        let line_height = Some(high);
        out.append(
            part,
            0.0,
            TextFormat {
                line_height,
                ..format
            },
        );
    }
    out
}

/// What the agent says: bold, code, lists and headings, and nothing more. A link shows where it leads.
fn written(text: &str) -> LayoutJob {
    let mut out = LayoutJob::default();
    let mut fenced = false;
    let code = code();
    for (i, line) in text.trim().lines().enumerate() {
        if i > 0 {
            out.append("\n", 0.0, form(TEXT, BRIGHT));
        }
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            out.append(line, 0.0, code.clone());
            continue;
        }
        let bare = line.trim_start_matches('#');
        let heading = bare.len() < line.len() && bare.starts_with(' ');
        let rest = line.trim_start();
        let point = rest.strip_prefix("- ").or(rest.strip_prefix("* "));
        let line = match point {
            Some(point) => {
                out.append(
                    "•  ",
                    (line.len() - rest.len()) as f32 * 3.0,
                    form(TEXT, SOFT),
                );
                point
            }
            None if heading => bare.trim_start(),
            None => line,
        };
        let usual = form(if heading { BOLD } else { TEXT }, BRIGHT);
        for (n, part) in line.split('`').enumerate() {
            if n % 2 == 1 {
                out.append(part, 0.0, code.clone());
                continue;
            }
            for (n, part) in links(part).split("**").enumerate() {
                let form = if n % 2 == 1 {
                    form(BOLD, BRIGHT)
                } else {
                    usual.clone()
                };
                out.append(part, 0.0, form);
            }
        }
    }
    out
}

/// `[words](place)` as `words (place)`.
fn links(text: &str) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some((before, after)) = rest.split_once('[') {
        let link = after
            .split_once("](")
            .and_then(|(words, more)| Some((words, more.split_once(')')?)));
        out.push_str(before);
        match link {
            Some((words, (place, more))) => {
                out.push_str(&format!("{words} ({place})"));
                rest = more;
            }
            None => {
                out.push('[');
                rest = after;
            }
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_what_the_agent_says_without_its_signs() {
        let job = written(
            "## Done\nThe *arm* is **longer**:\n- at `0.16 s`\n```\nan_u = 1\n```\nSee [this](https://a.b/c), [x] too.",
        );
        assert_eq!(
            job.text,
            "Done\nThe *arm* is longer:\n•  at 0.16 s\n\nan_u = 1\n\nSee this (https://a.b/c), [x] too."
        );
        let bold = job
            .sections
            .iter()
            .find(|s| &job.text[s.byte_range.start.0..s.byte_range.end.0] == "longer");
        assert!(bold.is_some());
    }
}
