//! The chat with the person's own agent: what was said and done, and the way through the protocol. How it looks is in
//! chat_panel.rs.

pub mod asked;
mod ends;
pub mod others;
mod recap;
pub mod service;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use serde_json::{Value, json};

use crate::acp::{self, Got, Tool, Verdict, Wire};
use crate::agent::Changes;
use crate::agents::{Agent, Found, OWN, SERVICE};
use crate::attach::{Attached, MOST_PICTURES, Picture};
use crate::changed::{self, Told};
use crate::document::{Document, is_character};
use crate::film::Film;
use crate::settings;
use asked::{Asking, Asks, Came};
use service::{Reads, Run, Service};

/// Somebody may install an agent while the panel says that there is none.
const LOOK_AGAIN: Duration = Duration::from_secs(2);
/// How long an agent may take to say hello, and to stop.
const HELLO: Duration = Duration::from_secs(60);
const STOP: Duration = Duration::from_secs(10);
/// Px across of a picture that is kept.
const KEPT: u32 = 640;

/// What the person says, with what the editor adds about what is in view.
#[derive(Clone)]
pub struct Message {
    pub text: String,
    pub view: Option<String>,
    pub pictures: Vec<Arc<Picture>>,
    /// What the agent has to know about a film, whose sheet is the last of the pictures.
    pub film: Option<String>,
    /// What it is about in the drawing. None for a message about the moving character.
    pub asks: Option<Asks>,
}

/// Something in the chat.
pub enum Item {
    Person(Message),
    Agent {
        id: Option<String>,
        text: String,
    },
    Step(Step),
    Question(Question),
    Changed(Box<Changed>),
    /// Said by the editor itself, with a line for a terminal if there is something to do.
    Note {
        text: String,
        line: Option<String>,
        bad: bool,
        /// The run whose cost is still to be told here.
        run: Option<String>,
    },
}

/// One thing that the agent has done.
pub struct Step {
    pub tool: Tool,
    /// What it did in plain words, and what came of it. None for what is of no interest.
    pub words: Option<[String; 2]>,
    pub sheet: Option<Sheet>,
    pub refused: bool,
    /// The person is asked whether it may.
    pub asks: bool,
}

/// A picture that the agent has looked at.
pub struct Sheet {
    pub texture: TextureHandle,
    /// The moments on it from the first one on, with their clips, if it is one of `bonekit look`.
    pub moments: Vec<(String, f64)>,
    pub columns: usize,
    pub rows: usize,
}

pub struct Question {
    id: Value,
    options: Value,
    /// The step that it is about.
    step: String,
    pub title: String,
    /// What it is about, with names in `signs`.
    pub text: String,
    /// All of a command or of the places, which the person has to see.
    pub detail: String,
    /// The lines of a change, shown when somebody wants to see them.
    pub lines: String,
    pub open: bool,
    pub answer: Option<bool>,
}

/// What one message has changed in the two files.
pub struct Changed {
    pub before: [String; 2],
    pub after: [String; 2],
    pub told: Told,
    pub state: State,
    /// The person has saved something meanwhile, and the two cannot be told apart.
    pub mixed: bool,
    /// Why no character can be built from what it has left. It is unfinished work then, and no result.
    pub broken: Option<String>,
    /// The last files of this message from which one can be built, if it broke them later.
    pub worked: Option<[String; 2]>,
    /// Somebody has mended the files since.
    pub mended: bool,
    /// The clips that look different too, although the message was about another one.
    pub also: Option<others::Also>,
    /// What was asked for in the drawing, whose answer came in one piece.
    pub asked: Option<asked::Asked>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum State {
    Open,
    /// The files have changed since, and the person is asked whether all of it goes.
    Asks,
    Kept,
    Back,
}

/// How far it is.
#[derive(Clone, Copy, PartialEq)]
pub enum Phase {
    Off,
    Starts,
    Ready,
    Works,
}

/// What an answer belongs to.
enum Asked {
    Hello,
    Session,
    /// An earlier conversation, taken up again.
    Again,
    Mode,
    Model,
    Prompt,
    /// Words into the middle of its work. Whether they arrived changes nothing.
    Steer,
}

/// The models that an agent offers.
pub struct Models {
    /// How the protocol calls this choice.
    id: String,
    pub now: String,
    /// The value and the name of each.
    pub all: Vec<[String; 2]>,
}

impl Models {
    pub fn name(&self) -> &str {
        let now = self.all.iter().find(|m| m[0] == self.now);
        now.map_or(&self.now, |m| &m[1])
    }
}

/// An agent that runs, and where the talk with it stands.
struct Talk {
    wire: Wire,
    agent: Agent,
    folder: PathBuf,
    last: u64,
    open: HashMap<u64, Asked>,
    /// Whether it has a shell and asks about every command.
    commands: bool,
    session: Option<String>,
    /// Something was said in it, so that it can be taken up again.
    begun: bool,
    /// The conversation to take up again, and whether what was said comes back into the window.
    again: Option<(String, bool)>,
    models: Option<Models>,
    phase: Phase,
    since: Instant,
    /// Goes out as soon as the agent is ready.
    waits: Option<Message>,
    /// The words before the first message, for an agent that has no other place for them.
    intro: Option<String>,
    /// What was said in the chat that this one goes on with.
    recap: Option<String>,
    stopping: Option<Instant>,
    /// Whether it takes pictures.
    sees: bool,
    /// Whether it hears something while it works.
    steers: bool,
    /// Both files before this message, and after the last change of it.
    before: [String; 2],
    now: [String; 2],
    /// Both files after each change of this message.
    wrote: Vec<[String; 2]>,
    /// What the agent says it has cost, before this message and by now.
    cost: [f64; 2],
    /// What it says next is about an earlier conversation too, so nobody knows what one message has cost.
    sums_up: bool,
    currency: String,
}

/// What did not reach an agent, because it has not begun.
struct Unsent {
    /// The message, which is the last one of the person in the window too.
    message: Option<Message>,
    /// The earlier conversation, see [`Talk::again`].
    again: Option<(String, bool)>,
}

/// What the agent says that it has cost.
pub struct Cost {
    /// The last message and the whole conversation, if it names them.
    last: Option<f64>,
    all: f64,
    currency: String,
    agent: String,
}

impl Cost {
    fn write(&self, amount: f64) -> String {
        // Some models are so cheap that it would say 0.00.
        match amount < 0.01 {
            true => format!("Less than 0.01 {}", self.currency),
            false => format!("{amount:.2} {}", self.currency),
        }
    }

    pub fn words(&self) -> String {
        format!("{} this chat", self.write(self.all))
    }

    /// Where there is little room.
    pub fn short(&self) -> String {
        self.write(self.all).replace("Less than", "<")
    }

    pub fn about(&self) -> String {
        match self.last {
            Some(last) => format!(
                "{} for the last message, as {} counts it",
                self.write(last),
                self.agent
            ),
            None => format!(
                "For the whole conversation so far, as {} counts it",
                self.agent
            ),
        }
    }
}

pub struct Chat {
    /// As they were when this chat came into view or changed them itself.
    pub settings: settings::Chat,
    /// The same for the chats of all characters that are open, so that none writes over what another has remembered.
    shared: Rc<RefCell<settings::Chat>>,
    /// Only these folders are looked through, and nothing is remembered. For tests.
    only: Option<Vec<PathBuf>>,
    /// All the same everything is remembered.
    keeps: bool,
    pub found: Found,
    looked: Option<Instant>,
    pub draft: String,
    /// A sentence was put into the field, and the person goes on after it.
    pub begun: bool,
    /// The newest is to come into view.
    pub to_end: bool,
    /// How far that is, as of the last frame.
    pub depth: f32,
    /// What goes along with the next message.
    pub attached: Vec<Attached>,
    pub film: Option<Film>,
    /// The folder for films, outside of every character. It goes with this chat.
    films: PathBuf,
    sent_films: usize,
    /// Why something could not be attached.
    pub trouble: Option<String>,
    /// A picture that is looked at closely.
    pub large: Option<Arc<Picture>>,
    /// Whether the line about what is in view goes along.
    pub with_view: bool,
    pub items: Vec<Item>,
    /// How many messages went out since the window was opened.
    pub sent: usize,
    talk: Option<Talk>,
    /// Waits until the person has read where it goes.
    pub unread: Option<Message>,
    /// Waits until the drawing that it is about has a name.
    pub unnamed: Option<Message>,
    /// The list at the name of the agent is open.
    pub menu: bool,
    /// Where the name of the agent stands, for that list.
    pub button: egui::Rect,
    /// The list of earlier conversations is open, and where its button stands.
    pub past: Option<egui::Rect>,
    pub cost: Option<Cost>,
    /// The line of a program while it is typed.
    pub naming: Option<String>,
    /// The list shows the models.
    pub choosing_model: bool,
    /// Clips that the agent has looked at since somebody asked for them last.
    pub looked_at: Vec<String>,
    /// The conversation in view, whose agent was ended in between. The next one takes it up without a word.
    broken_off: Option<String>,
    unsent: Option<Unsent>,
    /// Drawing and data as the agent last left them, also after a new conversation has begun.
    left: Option<[String; 2]>,
    /// For a film of a run that was recorded: the seconds to show in place of those that have passed here.
    pub seconds: Option<u64>,
    /// What is known about Bonekit AI, the same for the chats of all characters, and the run for this one.
    service: Rc<RefCell<Service>>,
    run: Option<Run>,
    /// Runs that are over, but not what they have cost.
    owed: Vec<Run>,
    reads: Option<Reads>,
    /// The next run makes the character that was asked for on the start screen.
    makes: bool,
    /// Nothing has been made of it yet, so what changes next is all of it.
    fresh: bool,
    /// The person wants to see the settings, where agents are.
    pub wants_settings: bool,
    /// What the agent is at in the drawing.
    asking: Option<Asking>,
    /// The revision that the cards know of.
    settled: u64,
    /// The drawing has just become something that moves, and this is the movement to show.
    pub became: Option<String>,
    /// The last answer has brought this move, which was not there before.
    pub brought: Option<String>,
    /// The last message ended before the agent was done.
    broken: bool,
    /// The next message asks once more for what was taken back.
    once_more: bool,
    /// What is looked at before a message counts as done.
    judging: ends::Judging,
    /// The clips that the last message is about, if it is about some.
    meant: Vec<String>,
    /// What was found in the others, until it is on the card.
    found_others: Option<others::Found>,
    /// Somebody looks at them for a card.
    looks_after: Vec<others::Looks>,
    /// How long the chat is for the agent, in tokens, or 0 if it does not say that, and the second in which it was last
    /// used in this window.
    tokens: u64,
    last_word: Option<u64>,
    /// What a chat that was taken up again had begun with, if that was a recap.
    earlier_words: String,
    /// Goes along with the next message.
    recap: Option<String>,
    /// The files when somebody last looked whether unfinished work was mended.
    seen_files: [String; 2],
    /// To wake the window.
    ctx: Option<egui::Context>,
}

impl Default for Chat {
    fn default() -> Self {
        let settings = settings::chat();
        Chat {
            shared: Rc::new(RefCell::new(settings.clone())),
            settings,
            only: None,
            keeps: false,
            found: Found::default(),
            looked: None,
            draft: String::new(),
            begun: false,
            to_end: false,
            depth: 0.0,
            attached: vec![],
            film: None,
            films: folder_for_films(),
            sent_films: 0,
            sent: 0,
            trouble: None,
            seconds: None,
            large: None,
            with_view: true,
            items: vec![],
            talk: None,
            unread: None,
            unnamed: None,
            menu: false,
            button: egui::Rect::NOTHING,
            past: None,
            cost: None,
            naming: None,
            choosing_model: false,
            looked_at: vec![],
            broken_off: None,
            unsent: None,
            left: None,
            service: Rc::default(),
            run: None,
            owed: vec![],
            reads: None,
            makes: false,
            fresh: false,
            wants_settings: false,
            asking: None,
            settled: 0,
            became: None,
            brought: None,
            broken: false,
            once_more: false,
            judging: ends::Judging::default(),
            meant: vec![],
            found_others: None,
            looks_after: vec![],
            tokens: 0,
            last_word: None,
            earlier_words: String::new(),
            recap: None,
            seen_files: Default::default(),
            ctx: None,
        }
    }
}

impl Chat {
    /// Looks for programs only in these folders, and begins with nothing remembered.
    pub fn look_only_in(&mut self, places: Vec<PathBuf>) {
        self.only = Some(places);
        self.settings = settings::Chat::default();
        *self.shared.borrow_mut() = self.settings.clone();
        self.looked = None;
        self.service.take();
    }

    /// The same, but with what the settings remember, as after a new start of the editor.
    pub fn look_only_in_and_remember(&mut self, places: Vec<PathBuf>) {
        (self.only, self.keeps) = (Some(places), true);
        self.looked = None;
        self.service.take();
    }

    /// The chat of another character, which remembers its settings together with this one and shares nothing else.
    pub fn beside(&self) -> Chat {
        let mut chat = Chat::default();
        chat.shared = self.shared.clone();
        chat.service = self.service.clone();
        chat.only.clone_from(&self.only);
        chat.keeps = self.keeps;
        chat.found = self.found.clone();
        chat.follow();
        chat
    }

    /// Takes over what the chats of other characters have set. A conversation stays with its agent.
    pub fn follow(&mut self) {
        let new = self.shared.borrow().clone();
        if new.own != self.settings.own {
            self.looked = None;
        }
        let own = std::mem::replace(&mut self.settings, new).agent;
        if self.talk.is_some() || !self.items.is_empty() {
            self.settings.agent = own;
        }
    }

    pub fn remember(&mut self, change: impl FnOnce(&mut settings::Chat)) {
        let mut shared = self.shared.borrow_mut();
        let old = shared.clone();
        // This conversation may be with another agent than the one that was chosen last.
        let own = self.settings.agent.clone();
        self.settings = old.clone();
        self.settings.agent.clone_from(&own);
        change(&mut self.settings);
        *shared = self.settings.clone();
        if self.settings.agent == own {
            shared.agent.clone_from(&old.agent);
        }
        if *shared != old && (self.only.is_none() || self.keeps) {
            settings::set_chat(&shared);
        }
    }

    /// The agent that gets the next message. None if there is none, or if the person has to choose one.
    pub fn agent(&self) -> Option<&Agent> {
        if self.settings.agent == SERVICE && self.service_shown() {
            return self.found.service.as_ref();
        }
        let agents = &self.found.agents;
        let chosen = agents.iter().find(|a| a.id == self.settings.agent);
        // Words go to its maker, so among several the editor does not choose.
        chosen.or(agents.first().filter(|_| agents.len() == 1))
    }

    pub fn choose(&mut self, id: &str) {
        if self.agent().is_none_or(|a| a.id != id) {
            self.unsend();
            self.remember(|s| s.agent = id.into());
            self.start_anew();
        }
        self.menu = false;
    }

    /// Takes the line of a program that speaks the protocol.
    pub fn name_program(&mut self, line: &str) {
        self.unsend();
        self.remember(|s| {
            s.own = line.trim().into();
            s.agent = OWN.into();
        });
        self.looked = None;
        self.start_anew();
    }

    pub fn allow_commands(&mut self, ask: bool) {
        self.remember(|s| s.commands = ask);
        // It is told at its start what it may do. That of Bonekit AI never has a shell.
        if self.run.is_none() {
            self.stop_agent();
        }
    }

    pub fn phase(&self) -> Phase {
        let waits = self.reads.is_some() || self.run.as_ref().is_some_and(Run::waits);
        let none = if waits { Phase::Starts } else { Phase::Off };
        self.talk.as_ref().map_or(none, |t| t.phase)
    }

    /// Whether something would be lost by leaving the character.
    pub fn busy(&self) -> bool {
        matches!(self.phase(), Phase::Starts | Phase::Works)
    }

    /// The name of the one that is at work, and the seconds since it began.
    pub fn at_work(&self) -> Option<(&str, u64)> {
        if let Some(run) = self.run.as_ref().filter(|_| self.busy()) {
            return Some((&self.found.service.as_ref()?.name, run.seconds()));
        }
        if let Some(reads) = &self.reads {
            return Some((&self.found.service.as_ref()?.name, reads.seconds()));
        }
        let talk = self.talk.as_ref().filter(|_| self.busy())?;
        let seconds = self.seconds.unwrap_or(talk.since.elapsed().as_secs());
        Some((&talk.agent.name, seconds))
    }

    /// Whether the agent itself has made the files what they are here, with its last message.
    pub fn wrote(&self, files: &[String; 2]) -> bool {
        let talk = self.talk.as_ref();
        talk.is_some_and(|t| t.wrote.contains(files))
    }

    pub fn agent_name(&self) -> Option<String> {
        let ours = self.run.is_some() || self.reads.is_some();
        let service = self.found.service.as_ref().filter(|_| ours);
        let agent = self.talk.as_ref().map(|t| &t.agent).or(service)?;
        Some(agent.name.clone())
    }

    /// Whether the agent is changing a file just now and has not said that it is done.
    pub fn writes(&self) -> bool {
        let open = |s: &Step| !["completed", "failed"].contains(&&s.tool.status[..]);
        let mut steps = self.items.iter().rev().filter_map(|i| match i {
            Item::Step(s) => Some(s),
            _ => None,
        });
        self.phase() == Phase::Works && steps.any(|s| s.tool.writes() && open(s))
    }

    /// What the agent has written last.
    pub fn last_written(&self) -> Option<&[String; 2]> {
        self.talk.as_ref()?.wrote.last()
    }

    /// The agent at work and what it does right now, in two or three words.
    pub fn doing(&self) -> Option<(String, String)> {
        let phase = self.phase();
        let name = self.agent_name().filter(|_| self.busy())?;
        let last = self
            .items
            .iter()
            .rev()
            .find(|i| !matches!(i, Item::Note { .. }));
        let words = match last {
            _ if phase == Phase::Starts => "starts".into(),
            Some(Item::Question(q)) if q.answer.is_none() => "asks you".into(),
            Some(Item::Step(step)) if !["completed", "failed"].contains(&&step.tool.status[..]) => {
                doing(&step.tool)
            }
            Some(Item::Agent { .. }) => "answers".into(),
            _ => "thinks".into(),
        };
        Some((name, words))
    }

    /// Whether the agent waits for an answer of the person.
    pub fn asks(&self) -> bool {
        let open = |i: &Item| matches!(i, Item::Question(q) if q.answer.is_none());
        self.busy() && self.items.iter().rev().any(open)
    }

    /// Whether the last thing that was said is that something went wrong.
    pub fn failed_last(&self) -> bool {
        let last = self.items.iter().rev();
        let mut last = last.take_while(|i| matches!(i, Item::Note { .. }));
        last.any(|i| matches!(i, Item::Note { bad: true, .. }))
    }

    /// Whether the agent that runs for this chat is this one.
    pub fn runs(&self, id: &str) -> bool {
        self.talk.as_ref().is_some_and(|t| t.agent.id == id)
    }

    pub fn stopping(&self) -> bool {
        self.talk.as_ref().is_some_and(|t| t.stopping.is_some())
    }

    /// A new conversation. The agent starts again with the next message.
    pub fn start_anew(&mut self) {
        self.stop_agent();
        self.items.clear();
        self.cost = None;
        self.broken_off = None;
        (self.tokens, self.last_word) = (0, None);
        self.earlier_words.clear();
        self.recap = None;
        self.unsent = None;
        self.makes = false;
        self.fresh = false;
        self.unread = None;
        self.menu = false;
        self.choosing_model = false;
        self.past = None;
    }

    /// As if nobody had said anything for so many seconds, for tests.
    pub fn rest(&mut self, seconds: u64) {
        self.last_word = Some(crate::settings::now() - seconds);
    }

    /// Whether there was a conversation about this character that the agent may still know.
    pub fn has_earlier(&self, document: &Document) -> bool {
        self.items.is_empty() && self.talk.is_none() && self.earlier(document).is_some()
    }

    /// The agents that may still know a conversation about this character, but for the one in view.
    pub fn earlier_ones(&self, document: &Document) -> Vec<(String, String)> {
        let folder = acp::plain(&document.path).display().to_string();
        let here = self.talk.as_ref().and_then(|t| t.session.as_ref());
        let here = here.or(self.broken_off.as_ref());
        let now = self.agent().map(|a| &a.id);
        let service = self.found.service.iter().filter(|_| self.service_shown());
        let agents = self.found.agents.iter().chain(service);
        let known = agents.filter(|a| {
            let name = self.talks_with(&a.id);
            let talk = name.and_then(|name| self.settings.talk(&name, &folder));
            // Two agents may use the same name for a conversation.
            talk.is_some_and(|t| now != Some(&a.id) || here.is_none_or(|h| h != t))
        });
        known.map(|a| (a.id.clone(), a.name.clone())).collect()
    }

    /// Goes on with the earlier conversation of this agent, in the place of the one in view.
    pub fn go_back_to(&mut self, id: &str, document: &Document, ctx: &egui::Context) {
        self.remember(|s| s.agent = id.into());
        self.start_anew();
        self.go_on(document, ctx);
    }

    fn earlier(&self, document: &Document) -> Option<String> {
        let folder = acp::plain(&document.path).display().to_string();
        let name = self.talks_with(&self.agent()?.id)?;
        self.settings.talk(&name, &folder).map(String::from)
    }

    /// Goes on with it. The agent repeats what was said.
    pub fn go_on(&mut self, document: &Document, ctx: &egui::Context) {
        let Some((agent, talk)) = self.agent().cloned().zip(self.earlier(document)) else {
            return;
        };
        if agent.id == SERVICE {
            return self.read_again(talk, &document.path, ctx);
        }
        self.wake(agent, &document.path, Some((talk, true)), ctx);
    }

    /// Starts the agent without a message, to see which models it offers.
    pub fn ask_for_models(&mut self, document: &Document, ctx: &egui::Context) {
        self.unsend();
        self.greet(&document.path, ctx);
    }

    fn greet(&mut self, folder: &Path, ctx: &egui::Context) {
        // Bonekit AI starts only for a run that somebody has asked for.
        let agent = self.agent().filter(|a| a.id != SERVICE).cloned();
        if let Some(agent) = agent.filter(|_| self.talk.is_none()) {
            let again = self.broken_off.take().map(|t| (t, false));
            self.wake(agent, folder, again, ctx);
        }
    }

    /// Starts the agent anew without a message, to see whether it answers. Without a character that is in an empty
    /// folder.
    pub fn check(&mut self, document: Option<&Document>, ctx: &egui::Context) {
        if self.phase() == Phase::Works {
            return;
        }
        match document {
            Some(document) => {
                self.unsend();
                self.stop_agent();
                self.items
                    .retain(|i| !matches!(i, Item::Note { bad: true, .. }));
                self.greet(&document.path, ctx);
            }
            None => {
                self.start_anew();
                let folder = self.films.join("empty");
                // Without it the agent does not start, and that is said.
                let _ = std::fs::create_dir_all(&folder);
                self.greet(&folder, ctx);
            }
        }
    }

    /// Whether the person uses this agent: it is the chosen one, and they have read where their words go.
    pub fn uses(&self, id: &str) -> bool {
        self.was_told() && self.agent().is_some_and(|a| a.id == id)
    }

    /// Nothing goes to this agent any more before the person has connected it again.
    pub fn disconnect(&mut self) {
        let id = self.agent().map(|a| a.id.clone()).unwrap_or_default();
        self.remember(|s| {
            s.agent.clear();
            s.told.retain(|t| *t != id);
        });
        self.start_anew();
    }

    /// Forgets the program that the person has named.
    pub fn forget_program(&mut self) {
        if self.agent().is_some_and(|a| a.id == OWN) {
            self.disconnect();
        }
        self.remember(|s| s.own.clear());
        self.looked = None;
    }

    /// What went wrong last, with a line for a terminal if that helps.
    pub fn fault_now(&self) -> Option<(&str, Option<&str>)> {
        self.items.iter().rev().find_map(|i| match i {
            Item::Note {
                text,
                line,
                bad: true,
                ..
            } => Some((&text[..], line.as_deref())),
            _ => None,
        })
    }

    fn wake(
        &mut self,
        agent: Agent,
        folder: &Path,
        again: Option<(String, bool)>,
        ctx: &egui::Context,
    ) {
        match self.start(agent, folder, ctx) {
            Ok(talk) => self.talk = Some(Talk { again, ..talk }),
            Err(text) => {
                let message = None;
                self.unsent = Some(Unsent { message, again });
                self.fault(text, None);
            }
        }
    }

    /// Whether the agent has not begun, and can be tried again.
    pub fn can_try_again(&self) -> bool {
        self.unsent.is_some() && self.failed_last() && !self.busy()
    }

    /// Starts the agent that has not begun once more, with the message that was for it.
    pub fn try_again(&mut self, document: &mut Document, ctx: &egui::Context) {
        if !self.was_told() {
            // Another chat has disconnected it. The person reads once more where the words go, and sends them then.
            return self.unsend();
        }
        let Some(Unsent { message, again }) = self.unsent.take() else {
            return;
        };
        let Some(message) = message else {
            self.items
                .pop_if(|i| matches!(i, Item::Note { bad: true, .. }));
            let Some(agent) = self.agent().cloned() else {
                return;
            };
            return self.wake(agent, &document.path, again, ctx);
        };
        let at = self.last_said().unwrap_or(self.items.len());
        let before = self.items.split_off(at);
        // What the person writes meanwhile stays in the field.
        let field = (
            std::mem::take(&mut self.draft),
            std::mem::take(&mut self.attached),
            self.film.take(),
        );
        self.once_more = self.asking().is_some_and(|a| a.0.again);
        let sent = self.sent;
        self.send(message.clone(), document, ctx);
        if self.sent == sent {
            // Something else is in the way, and was said.
            let said = self.items.split_off(at);
            self.items.extend(before);
            self.items.extend(said);
            let message = Some(message);
            self.unsent = Some(Unsent { message, again });
        } else if again.is_some() {
            match (&mut self.talk, &mut self.unsent) {
                (Some(talk), _) => talk.again = again,
                (None, Some(unsent)) => unsent.again = again,
                _ => {}
            }
        }
        (self.draft, self.attached, self.film) = field;
    }

    fn last_said(&self) -> Option<usize> {
        let mut all = self.items.iter();
        all.rposition(|i| matches!(i, Item::Person(_)))
    }

    fn last_message(&self) -> Option<Message> {
        match self.items.get(self.last_said()?) {
            Some(Item::Person(message)) => Some(message.clone()),
            _ => None,
        }
    }

    /// Before the talk that has not begun is given up.
    fn keep_unsent(&mut self) {
        self.keep_recap();
        let last = self.last_message();
        let begins = |t: &&mut Talk| t.phase == Phase::Starts && t.agent.id != SERVICE;
        if let Some(talk) = self.talk.as_mut().filter(begins) {
            let message = last.filter(|_| talk.waits.is_some());
            let again = talk.again.clone();
            self.unsent = Some(Unsent { message, again });
        }
    }

    /// What was said before goes along with the next message if this one did not reach the agent.
    fn keep_recap(&mut self) {
        let starts = |t: &&mut Talk| t.phase == Phase::Starts;
        if let Some(talk) = self.talk.as_mut().filter(starts) {
            self.recap = talk.recap.take().or(self.recap.take());
        }
    }

    /// What did not reach the agent goes back into the field, before what stands there by now.
    fn unsend(&mut self) {
        let Some(Unsent { message, again }) = self.unsent.take() else {
            return;
        };
        if let Some((talk, _)) = again {
            self.broken_off.get_or_insert(talk);
        }
        if let Some(message) = message
            && let Some(at) = self.last_said()
        {
            self.items.remove(at);
            let draft = std::mem::take(&mut self.draft);
            let attached = std::mem::take(&mut self.attached);
            self.give_back(message);
            self.attached.extend(attached);
            if !draft.trim().is_empty() {
                self.draft = format!("{}\n{draft}", self.draft);
            }
        }
    }

    pub fn models(&self) -> Option<&Models> {
        let talk = self.talk.as_ref().filter(|t| t.agent.id != SERVICE)?;
        talk.models.as_ref()
    }

    pub fn choose_model(&mut self, value: &str) {
        self.choosing_model = false;
        let Some(talk) = &mut self.talk else { return };
        talk.set_model(value);
        let agent = talk.agent.id.clone();
        self.remember(|s| drop(s.models.insert(agent, value.into())));
    }

    /// For another character.
    pub fn leave(&mut self) {
        self.start_anew();
        self.draft.clear();
        self.attached.clear();
        self.film = None;
        self.trouble = None;
        self.large = None;
        self.with_view = true;
    }

    /// For a character that the next message makes.
    pub fn make_new(&mut self) {
        self.leave();
        self.makes = true;
        self.fresh = true;
    }

    /// Puts something beside the next message.
    pub fn attach(&mut self, one: Attached) {
        self.trouble = None;
        if self.attached.len() == MOST_PICTURES {
            self.trouble = Some(format!(
                "{MOST_PICTURES} pictures go along with one message"
            ));
            return;
        }
        self.attached.push(one);
    }

    pub fn attach_film(&mut self, path: &Path, ctx: &egui::Context) {
        self.trouble = match (&self.film, &self.found.bonekit) {
            (Some(_), _) => Some("One film goes along with one message".into()),
            (_, None) => Some("The program bonekit is missing, which reads films".into()),
            (None, Some(bonekit)) => {
                self.sent_films += 1;
                let folder = self.films.join(self.sent_films.to_string());
                self.film = Some(Film::open(path, &folder, bonekit, ctx));
                None
            }
        };
    }

    /// What is attached as pictures, the sheet of the film last. None while something is still being read.
    pub fn pictures(&self) -> Option<Vec<Arc<Picture>>> {
        let pictures = self.attached.iter().map(|a| a.picture().cloned());
        pictures
            .chain(self.film.iter().map(|f| f.sheet().cloned()))
            .collect()
    }

    /// The words about the film, for the agent.
    pub fn about_film(&self) -> Option<String> {
        self.film.as_ref().map(Film::words)
    }

    /// Back into the field, because it did not go out.
    pub fn give_back(&mut self, message: Message) {
        self.draft = message.text;
        self.attached = message.pictures.into_iter().map(Attached::again).collect();
    }

    /// Ends it. What it has changed stays.
    pub fn stop_agent(&mut self) {
        if self.busy() {
            self.finish(None);
        }
        self.reads = None;
        let talk = self.talk.take();
        let session = talk.filter(|t| t.begun).and_then(|t| t.session);
        self.broken_off = session.or(self.broken_off.take());
        self.leave_run();
    }

    /// Looks for agents now and then while there is none to talk to.
    pub fn look(&mut self) {
        let old = match self.looked {
            None => true,
            Some(at) => self.talk.is_none() && at.elapsed() >= LOOK_AGAIN,
        };
        if old {
            self.looked = Some(Instant::now());
            self.found = Found::look(&self.settings.own, self.only.as_deref());
        }
    }

    pub fn note(&mut self, text: impl Into<String>) {
        self.items.push(Item::Note {
            text: text.into(),
            line: None,
            bad: false,
            run: None,
        });
    }

    /// Says that there is a character in another folder, once the agent is done. `open` are those in other tabs.
    pub fn tell_of_others(&mut self, document: &mut Document, open: &[&Path]) {
        if document.strays.is_empty() || self.busy() {
            return;
        }
        // Without a conversation there is only the line at the top, which may say something that has to be read first.
        let taken = document.notice.as_ref().is_some_and(|n| n != "Saved");
        if self.items.is_empty() && taken {
            return;
        }
        let strays = std::mem::take(&mut document.strays);
        let seen = |p: &PathBuf| !open.contains(&p.as_path()) && is_character(p);
        let strays: Vec<PathBuf> = strays.into_iter().filter(seen).collect();
        if strays.is_empty() {
            return;
        }
        let text = of_others(&strays, &document.path);
        if !self.items.is_empty() {
            self.note(text.clone());
        }
        // What has gone wrong with a file is worth more than this.
        document.notice = document
            .notice
            .take()
            .filter(|n| n != "Saved")
            .or(Some(text));
    }

    fn fault(&mut self, text: impl Into<String>, line: Option<String>) {
        // What a run has cost belongs to the same sentence, and is known a little later.
        if let Some(run) = &mut self.run {
            return run.keep_fault(text.into());
        }
        self.items.push(Item::Note {
            text: text.into(),
            line,
            bad: true,
            run: None,
        });
    }

    /// Sends a message, or lets it wait until the person has read where it goes. What is not saved is saved first,
    /// because the agent reads the disk.
    pub fn send(&mut self, message: Message, document: &mut Document, ctx: &egui::Context) {
        let Some(agent) = self.agent().cloned() else {
            self.menu = true;
            return;
        };
        if self.busy() || message.text.trim().is_empty() {
            return;
        }
        if !self.was_told() {
            self.unread = Some(message);
            return;
        }
        // An agent works in the folder of the person, and this one has none yet.
        if document.is_draft() {
            self.unnamed = Some(message);
            return;
        }
        let service = agent.id == SERVICE;
        let cap = match service {
            true => self.cap(document, message.pictures.len(), ctx),
            false => None,
        };
        if service && cap.is_none() {
            // The field says why. A message of the start screen comes from another one.
            if self.draft.is_empty() {
                self.give_back(message);
            }
            return;
        }
        // It was told at its start what it may do, which another chat may have changed since.
        let commands = self.settings.commands && acp::asks_about_commands(&agent.program);
        if self.talk.as_ref().is_some_and(|t| t.commands != commands) {
            self.stop_agent();
        }
        let mut message = message;
        if let Some(asks) = &mut message.asks {
            match document.name_parts(&asks.which) {
                Ok(ids) => asks.parts = ids,
                Err(text) => return self.fault(text, None),
            }
        }
        if document.unsaved() {
            document.save();
        }
        if document.unsaved() {
            let why = document.failed.as_deref().or(document.why_it_waits());
            let why = why.unwrap_or("It is not saved");
            let text = format!("{why}. The agent would read the old file, so nothing was sent.");
            return self.fault(text, None);
        }
        document.look_back(None);
        if self
            .talk
            .as_ref()
            .is_some_and(|t| t.phase == Phase::Ready && !t.sees)
            && !message.pictures.is_empty()
        {
            return self.fault(blind(&agent.name), None);
        }
        let Some(files) = read_files(&document.path) else {
            return self.fault("The files in this folder cannot be read.", None);
        };
        self.draft.clear();
        self.attached.clear();
        self.film = None;
        self.trouble = None;
        if let Some(recap) = self.begins_anew(document) {
            self.stop_agent();
            self.broken_off = None;
            self.recap = Some(recap);
            self.note(format!(
                "This chat was long and has rested, so {} begins anew with a short summary of it. That costs much less.",
                agent.name
            ));
        }
        self.items.push(Item::Person(message.clone()));
        if let Some((talk, _)) = self.unsent.take().and_then(|u| u.again) {
            self.broken_off.get_or_insert(talk);
        }
        self.sent += 1;
        // Until the agent says that it is done.
        self.broken = true;
        self.judging = ends::Judging::default();
        self.found_others = None;
        self.ctx = Some(ctx.clone());
        // Of something that is only being made, everything is meant.
        self.meant = match self.fresh {
            true => vec![],
            false => others::meant(&message, &files[0]),
        };
        let again = std::mem::take(&mut self.once_more);
        let asks = message.asks.clone();
        let asks = asks.or_else(|| document.is_drawing().then(Asks::default));
        if let Some(mut asks) = asks {
            asks.again |= again;
            let line = self.lend(&asks, &message.text, document);
            message.view = line.or(message.view);
        } else {
            document.watch();
        }
        if let Some(cap) = cap {
            return self.begin_run(message, cap, document, ctx);
        }
        if self.talk.is_none() {
            match self.start(agent, &document.path, ctx) {
                Ok(talk) => {
                    if self.settings.commands && !talk.commands {
                        self.note(format!(
                            "{} gets no shell here, because it would not ask about every command.",
                            talk.agent.name
                        ));
                    }
                    let again = self.broken_off.take().map(|t| (t, false));
                    let recap = self.recap.take();
                    self.talk = Some(Talk {
                        again,
                        recap,
                        ..talk
                    });
                }
                Err(text) => {
                    let (message, again) = (self.last_message(), None);
                    self.unsent = Some(Unsent { message, again });
                    return self.fault(text, None);
                }
            }
        }
        let Some(talk) = &mut self.talk else { return };
        talk.before = files.clone();
        talk.now = files;
        talk.wrote.clear();
        talk.since = Instant::now();
        match talk.phase {
            Phase::Ready => talk.prompt(message),
            _ => talk.waits = Some(message),
        }
    }

    /// The person has read where the words go.
    pub fn told(&mut self) {
        let id = self.told_name();
        self.remember(|s| {
            let new = id.filter(|id| !s.told.contains(id));
            s.told.extend(new);
        });
    }

    pub fn was_told(&self) -> bool {
        self.told_name()
            .is_some_and(|name| self.settings.told.contains(&name))
    }

    /// How the settings call what the person has read about this agent.
    fn told_name(&self) -> Option<String> {
        match self.uses_service() {
            true => Some(self.service_told()),
            false => self.agent().map(|a| a.id.clone()),
        }
    }

    fn start(&self, agent: Agent, folder: &Path, ctx: &egui::Context) -> Result<Talk, String> {
        if self.found.bonekit.is_none() {
            return Err("The program bonekit is missing. It belongs beside this editor, and gives the agent its tools.".into());
        }
        std::fs::create_dir_all(&self.films)
            .map_err(|e| format!("{}: {e}", acp::shown(&self.films)))?;
        let folder = acp::plain(folder);
        let commands = self.settings.commands
            && agent.id != SERVICE
            && acp::asks_about_commands(&agent.program);
        let wire = Wire::start(&agent, &folder, self.found.path(), commands, ctx)?;
        let mut talk = Talk {
            wire,
            agent,
            folder,
            last: 0,
            open: HashMap::new(),
            commands,
            session: None,
            begun: false,
            again: None,
            models: None,
            phase: Phase::Starts,
            since: Instant::now(),
            waits: None,
            intro: None,
            recap: None,
            stopping: None,
            sees: false,
            steers: false,
            before: Default::default(),
            now: Default::default(),
            wrote: vec![],
            cost: [0.0; 2],
            sums_up: false,
            currency: String::new(),
        };
        talk.call(Asked::Hello, "initialize", acp::hello());
        Ok(talk)
    }

    pub fn stop(&mut self) {
        if self.reads.take().is_some() || self.stop_waiting() {
            return self.note("Stopped");
        }
        if let Some(run) = &mut self.run {
            run.stopped();
        }
        let Some(talk) = self.talk.as_mut().filter(|t| t.stopping.is_none()) else {
            return;
        };
        if talk.phase == Phase::Starts || self.judging.waits() {
            return self.finish(Some("Stopped"));
        }
        talk.stopping = Some(Instant::now());
        talk.wire
            .send(json!({ "method": "session/cancel", "params": { "sessionId": talk.session } }));
        for item in &mut self.items {
            if let Item::Question(q) = item
                && q.answer.is_none()
            {
                q.answer = Some(false);
                talk.wire.send(acp::answer(&q.id, &Value::Null, false));
            }
        }
    }

    /// Answers a question of the agent.
    pub fn answer(&mut self, item: usize, allow: bool) {
        let (Some(Item::Question(q)), Some(talk)) = (self.items.get_mut(item), &mut self.talk)
        else {
            return;
        };
        if q.answer.is_none() {
            q.answer = Some(allow);
            talk.wire.send(acp::answer(&q.id, &q.options, allow));
            let about = q.step.clone();
            for item in &mut self.items {
                if let Item::Step(step) = item
                    && step.tool.id == about
                {
                    step.asks = false;
                }
            }
        }
    }

    /// Takes everything that has come from the agent.
    pub fn refresh(&mut self, ctx: &egui::Context) {
        self.refresh_agent(ctx);
        self.refresh_service(ctx);
    }

    fn refresh_agent(&mut self, ctx: &egui::Context) {
        let mut trouble = None;
        self.attached.retain_mut(|one| match one.refresh(ctx) {
            Ok(()) => true,
            Err(text) => {
                trouble = Some(text);
                false
            }
        });
        if let Some(Err(text)) = self.film.as_mut().map(|f| f.refresh(ctx)) {
            self.film = None;
            trouble = Some(text);
        }
        self.trouble = trouble.or(self.trouble.take());
        while let Some(got) = self.talk.as_mut().and_then(|t| t.wire.next()) {
            match got {
                Got::Message(message) => self.read(&message, ctx),
                Got::Over => {
                    let Some(talk) = self.talk.as_ref() else {
                        return;
                    };
                    let (name, words) = (talk.agent.name.clone(), talk.wire.last_words());
                    let busy = self.busy();
                    if busy {
                        self.keep_unsent();
                        self.finish(None);
                        let why = if words.is_empty() {
                            String::new()
                        } else {
                            format!(" It said: {words}")
                        };
                        self.fault(format!("{name} has ended.{why}"), None);
                    }
                    self.talk = None;
                }
            }
        }
        let Some(talk) = &mut self.talk else { return };
        if talk.wire.asks() {
            // It is not started yet, and the question before has a limit of its own.
            talk.since = Instant::now();
        }
        let name = talk.agent.name.clone();
        if talk.stopping.is_some_and(|t| t.elapsed() > STOP) {
            self.finish(None);
            self.talk = None;
            self.fault(
                format!("{name} did not stop, so the editor has ended it."),
                None,
            );
        } else if talk.open.values().any(|a| matches!(a, Asked::Hello))
            && talk.since.elapsed() > HELLO
        {
            self.keep_unsent();
            self.talk = None;
            self.fault(
                format!("{name} does not answer. It has to speak the Agent Client Protocol."),
                None,
            );
        }
    }

    fn read(&mut self, message: &Value, ctx: &egui::Context) {
        let method = message.get("method").and_then(Value::as_str);
        let params = &message["params"];
        match (method, message.get("id")) {
            (Some("session/update"), _) => self.update(&params["update"], ctx),
            (Some("session/request_permission"), Some(id)) => self.asked(id, params),
            (Some(_), Some(id)) => {
                let error = json!({ "code": -32601, "message": "this editor does not offer it" });
                self.reply(json!({ "id": id, "error": error }));
            }
            // Others are not for us. Some name the account of the person, which is neither shown nor kept.
            (Some(_), None) => {}
            (None, Some(id)) => {
                let Some(talk) = &mut self.talk else { return };
                let Some(asked) = id.as_u64().and_then(|id| talk.open.remove(&id)) else {
                    return;
                };
                match message.get("error") {
                    Some(error) => self.failed(&asked, error),
                    None => self.answered(asked, &message["result"]),
                }
            }
            (None, None) => {}
        }
    }

    fn reply(&mut self, message: Value) {
        if let Some(talk) = &mut self.talk {
            talk.wire.send(message);
        }
    }

    fn answered(&mut self, asked: Asked, result: &Value) {
        let bonekit = self.found.bonekit.clone().unwrap_or_default();
        let Some(talk) = &mut self.talk else { return };
        let commands = talk.commands;
        let name = talk.agent.name.clone();
        match asked {
            Asked::Hello => {
                if result["protocolVersion"] != 1 {
                    self.talk = None;
                    return self.fault(
                        format!("{name} speaks another version of the Agent Client Protocol. This editor speaks version 1."),
                        None,
                    );
                }
                let sees = result.pointer("/agentCapabilities/promptCapabilities/image");
                talk.sees = sees == Some(&Value::Bool(true));
                let steers = result.pointer("/_meta/steering/supported");
                talk.steers = steers == Some(&Value::Bool(true));
                if let Some(message) = talk.waits.take_if(|m| !m.pictures.is_empty() && !talk.sees)
                {
                    self.talk = None;
                    self.items.pop();
                    self.give_back(message);
                    return self.fault(blind(&name), None);
                }
                let place = result.pointer("/agentCapabilities/sessionCapabilities/systemPrompt");
                let mut intro = acp::intro(
                    &talk.agent.program,
                    commands,
                    crate::document::is_drawing(&talk.folder),
                );
                if crate::gallery::is_of_a_stranger(&talk.folder) {
                    intro += acp::STRANGER;
                }
                let has_place = place.is_some_and(|p| !p.is_null());
                let mut session = acp::session(
                    &talk.folder,
                    &bonekit,
                    &self.films,
                    has_place.then_some(&intro[..]),
                    commands,
                );
                acp::say_if_small(&mut session, &talk.agent);
                talk.intro = (!has_place).then_some(intro);
                let can = &result["agentCapabilities"];
                let resumes = can
                    .pointer("/sessionCapabilities/resume")
                    .is_some_and(|r| !r.is_null());
                let loads = can["loadSession"] == true;
                let method = match &talk.again {
                    Some((_, false)) if resumes => Some("session/resume"),
                    Some(_) if loads => Some("session/load"),
                    _ => None,
                };
                match (method, &talk.again) {
                    (Some(method), Some((id, _))) => {
                        let mut session = session;
                        session["sessionId"] = id.clone().into();
                        talk.call(Asked::Again, method, session);
                    }
                    (_, again) => {
                        let forgets = again.is_some();
                        talk.again = None;
                        talk.call(Asked::Session, "session/new", session);
                        if forgets {
                            self.note(format!(
                                "{name} starts anew and does not know what was said before."
                            ));
                        }
                    }
                }
            }
            Asked::Session | Asked::Again => {
                let again = talk.again.take().map(|a| a.0);
                talk.sums_up = again.is_some();
                talk.begun = again.is_some();
                let Some(id) = again.or(result["sessionId"].as_str().map(String::from)) else {
                    self.keep_unsent();
                    self.talk = None;
                    return self.fault(format!("{name} did not begin a conversation."), None);
                };
                if talk.agent.id == SERVICE && self.run.is_none() {
                    // All of it was repeated. The next message is a run, with an agent of its own.
                    self.broken_off = Some(id);
                    self.talk = None;
                    return;
                }
                talk.session = Some(id.clone());
                talk.models = models(&result["configOptions"]);
                let wanted = self.settings.models.get(&talk.agent.id);
                if let (Some(wanted), Some(models)) = (wanted, &talk.models)
                    && models.now != *wanted
                    && models.all.iter().any(|m| m[0] == *wanted)
                {
                    let wanted = wanted.clone();
                    talk.set_model(&wanted);
                }
                if let Some([id, mode]) = way_out_of_plans(&result["configOptions"]) {
                    let wish = json!({ "sessionId": talk.session, "configId": id, "value": mode });
                    talk.call(Asked::Model, "session/set_config_option", wish);
                }
                match asking_mode(result) {
                    Mode::Asks => talk.ready(),
                    Mode::Set(mode) => {
                        let wish = json!({ "sessionId": id, "modeId": mode });
                        talk.call(Asked::Mode, "session/set_mode", wish);
                    }
                    Mode::Other(mode) => {
                        talk.ready();
                        self.note(format!("{name} is in its mode \"{mode}\", in which it may do things without asking."));
                    }
                }
            }
            Asked::Mode => talk.ready(),
            Asked::Model => {
                talk.models = models(&result["configOptions"]).or(talk.models.take());
                talk.ready();
            }
            Asked::Prompt => {
                let end = match result["stopReason"].as_str() {
                    Some("cancelled") => Some("Stopped"),
                    Some("refusal") => Some("The agent does not want to go on with this."),
                    Some("max_tokens" | "max_turn_requests") => Some(
                        "The agent has reached its limit for one message. Say \"go on\" if it was not done.",
                    ),
                    _ => None,
                };
                if end.is_none() && self.holds_the_end() {
                    return;
                }
                self.ends(end);
            }
            Asked::Steer => {}
        }
    }

    fn ends(&mut self, end: Option<&str>) {
        if let Some(run) = &mut self.run {
            run.answered(end == Some("Stopped"));
        }
        self.broken = end.is_some();
        self.finish(end);
    }

    fn failed(&mut self, asked: &Asked, error: &Value) {
        if matches!(asked, Asked::Steer) {
            return;
        }
        let Some(talk) = &self.talk else { return };
        let (name, sign_in) = (talk.agent.name.clone(), talk.agent.sign_in.clone());
        let text = acp::clean(error["message"].as_str().unwrap_or("it did not say why"));
        if matches!(asked, Asked::Model) {
            self.note(format!("{name} keeps its settings: {text}"));
            return self.talk.iter_mut().for_each(Talk::ready);
        }
        let again = matches!(asked, Asked::Again);
        if again && acp::no_such_talk(error) {
            return self.lost(&name);
        }
        self.keep_unsent();
        self.finish(None);
        // Only after a message that failed the agent itself is still fine.
        if !matches!(asked, Asked::Prompt) {
            self.talk = None;
        }
        if error["code"] == -32000 {
            let line = Some(sign_in).filter(|s| !s.is_empty());
            self.fault(
                format!(
                    "{name} is not signed in. Sign in to it in a terminal first, then write again."
                ),
                line,
            );
            self.talk = None;
        } else if matches!(asked, Asked::Mode) {
            self.fault(format!("{name} could not be set to ask before it does something, so it was not started: {text}"), None);
        } else if error["code"] == acp::NOT_BEGUN {
            self.fault(text, None);
        } else if again {
            let text = text.trim_end_matches('.');
            self.fault(
                format!(
                    "{name}: {text}. The earlier conversation is kept. New chat goes on without it."
                ),
                None,
            );
        } else {
            self.fault(format!("{name}: {text}"), None);
        }
    }

    fn asked(&mut self, id: &Value, params: &Value) {
        let Some(talk) = &mut self.talk else { return };
        let call = &params["toolCall"];
        let same = call["toolCallId"].as_str().unwrap_or_default();
        let mut step = self.items.iter_mut().rev().find_map(|i| match i {
            Item::Step(step) if step.tool.id == same => Some(step),
            _ => None,
        });
        let mut tool = step.as_ref().map(|s| s.tool.clone()).unwrap_or_default();
        tool.learn(call);
        let verdict = match talk.stopping {
            Some(_) => Verdict::Refuse("was stopped".into()),
            None => {
                // Refused for one character is refused for all, also where the agent runs already.
                let commands = talk.commands && self.shared.borrow().commands;
                acp::judge(&tool, &talk.folder, commands)
            }
        };
        let options = &params["options"];
        match verdict {
            Verdict::Allow => talk.wire.send(acp::answer(id, options, true)),
            Verdict::Refuse(why) => {
                talk.wire.send(acp::answer(id, options, false));
                if let Some(step) = &mut step {
                    step.refused = true;
                    step.words = Some(["Refused:".into(), format!("the agent {why}")]);
                } else {
                    self.note(format!("Refused: the agent {why}"));
                }
            }
            Verdict::Ask => {
                if let Some(step) = &mut step {
                    step.asks = true;
                }
                self.items
                    .push(Item::Question(question(id, options, &tool)));
            }
        }
    }

    /// The agent does not have the conversation any more. The message that waited begins a new one.
    fn lost(&mut self, name: &str) {
        let Some(talk) = &mut self.talk else { return };
        let (agent, folder) = (talk.agent.id.clone(), talk.folder.display().to_string());
        let waits = talk.waits.take();
        self.talk = None;
        if let Some(agent) = self.talks_with(&agent) {
            self.remember(|s| s.set_talk(&agent, &folder, None));
        }
        self.note(format!(
            "{name} does not have this conversation any more. Your next message begins a new one."
        ));
        if let Some(message) = waits {
            self.items
                .retain(|i| !matches!(i, Item::Person(m) if m.text == message.text));
            self.give_back(message);
        }
    }

    /// A message of the person from an earlier conversation, without what the editor had added to it.
    fn said_before(&mut self, update: &Value) {
        if let Some(Item::Person(message)) = self.items.last_mut()
            && update["content"]["type"] == "image"
        {
            // Nobody sees this, but a summary says it.
            let view = message.view.take();
            let all = view.into_iter().chain(["a picture went along".into()]);
            message.view = Some(all.collect::<Vec<String>>().join("; "));
            return;
        }
        let Some(text) = update.pointer("/content/text").and_then(Value::as_str) else {
            return;
        };
        let text = acp::clean_words(text);
        if let Some((lines, _)) = recap::split(after_intro(&text)) {
            self.earlier_words = lines.into();
        }
        let (text, about) = own_and_about(&text);
        if !text.is_empty() {
            self.items.push(Item::Person(Message {
                text,
                view: about,
                pictures: vec![],
                film: None,
                asks: None,
            }));
        }
    }

    fn update(&mut self, update: &Value, ctx: &egui::Context) {
        // What is in the window already does not come twice.
        if self
            .talk
            .as_ref()
            .is_some_and(|t| matches!(t.again, Some((_, false))))
        {
            return;
        }
        match update["sessionUpdate"].as_str() {
            Some("agent_message_chunk") => {
                let Some(new) = update.pointer("/content/text").and_then(Value::as_str) else {
                    return;
                };
                let new = acp::clean_words(new);
                let from = update["messageId"].as_str().map(String::from);
                // An answer to the editor is one of its own, also from an agent that gives its words no names.
                let apart = std::mem::take(&mut self.judging.apart);
                match self.items.last_mut() {
                    Some(Item::Agent { id, text }) if *id == from && !apart => text.push_str(&new),
                    _ => self.items.push(Item::Agent {
                        id: from,
                        text: new,
                    }),
                }
            }
            Some("tool_call" | "tool_call_update") => self.step(update, ctx),
            Some("user_message_chunk") => self.said_before(update),
            Some("config_option_update") => {
                if let Some(talk) = &mut self.talk {
                    talk.models = models(&update["configOptions"]).or(talk.models.take());
                }
            }
            Some("usage_update") => {
                self.tokens = update["used"].as_u64().unwrap_or(self.tokens);
                if let (Some(talk), Some(amount)) = (
                    &mut self.talk,
                    update.pointer("/cost/amount").and_then(Value::as_f64),
                ) {
                    talk.cost[1] = amount;
                    talk.currency =
                        acp::clean(update["cost"]["currency"].as_str().unwrap_or_default());
                }
            }
            _ => {}
        }
    }

    fn step(&mut self, update: &Value, ctx: &egui::Context) {
        let Some(talk) = &mut self.talk else { return };
        let id = update["toolCallId"].as_str().unwrap_or_default();
        let known = self
            .items
            .iter()
            .rposition(|i| matches!(i, Item::Step(s) if s.tool.id == id));
        let place = known.unwrap_or_else(|| {
            let tool = Tool::default();
            self.items.push(Item::Step(Step {
                tool,
                words: None,
                sheet: None,
                refused: false,
                asks: false,
            }));
            self.items.len() - 1
        });
        let Item::Step(step) = &mut self.items[place] else {
            return;
        };
        let before = step.tool.status.clone();
        step.tool.learn(update);
        if step.refused {
            return;
        }
        let done = step.tool.status == "completed" && before != "completed";
        let name = talk
            .folder
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        step.words = in_words(&step.tool, &name);
        if done && step.tool.writes() && talk.phase == Phase::Works {
            let files = read_files(&talk.folder);
            if let Some(files) = files.filter(|f| *f != talk.now) {
                if step.tool.kind == "edit" {
                    step.words = Some(changed_in_words(&talk.now, &files));
                }
                talk.wrote.push(files.clone());
                talk.now = files;
            }
        }
        if done && step.tool.own() == Some("look") && talk.phase == Phase::Works {
            let clips = moments(&step.tool).into_iter().map(|m| m.0);
            let mut clips: Vec<String> = clips.filter(|c| !c.is_empty()).collect();
            clips.dedup();
            // A sheet of every movement is about none of them.
            if let [clip] = &mut clips[..] {
                self.looked_at.push(std::mem::take(clip));
            }
        }
        if done && step.sheet.is_none() {
            step.sheet = sheet(&step.tool, ctx);
        }
    }

    /// The message is done, or given up. `end` says why, if it did not simply end.
    fn finish(&mut self, end: Option<&str>) {
        self.last_word = Some(crate::settings::now());
        self.judging = ends::Judging::default();
        self.keep_recap();
        for item in &mut self.items {
            match item {
                Item::Step(step)
                    if ["pending", "in_progress", ""].contains(&&step.tool.status[..]) =>
                {
                    step.tool.status = "failed".into();
                }
                Item::Question(q) if q.answer.is_none() => q.answer = Some(false),
                _ => {}
            }
        }
        let Some(talk) = &mut self.talk else { return };
        // How a run has ended is said together with its cost.
        let end = end.filter(|text| self.run.is_none() || *text != "Stopped");
        if talk.phase == Phase::Starts {
            talk.waits = None;
            if self.run.is_some() {
                self.broken_off = talk.again.take().map(|a| a.0);
            }
            self.talk = None;
            return self.items.extend(end.map(|text| Item::Note {
                text: text.into(),
                line: None,
                bad: false,
                run: None,
            }));
        }
        if talk.phase != Phase::Works {
            return;
        }
        talk.phase = Phase::Ready;
        talk.stopping = None;
        let ids = [talk.agent.id.clone(), talk.folder.display().to_string()];
        let id = talk.session.clone();
        let after = read_files(&talk.folder).filter(|f| *f != talk.before);
        let cost = talk.cost[1] - talk.cost[0];
        talk.cost[0] = talk.cost[1];
        // Not every message names a cost. That of Bonekit AI is in credits, and the gateway counts it.
        if cost > 0.0 && self.run.is_none() {
            let whole = std::mem::take(&mut talk.sums_up);
            self.cost = Some(Cost {
                last: (!whole).then_some(cost),
                all: talk.cost[1],
                currency: talk.currency.clone(),
                agent: talk.agent.name.clone(),
            });
        }
        let before = talk.before.clone();
        let wrote = std::mem::take(&mut talk.wrote);
        let name_of = talk.folder.file_name().unwrap_or_default();
        let name_of = name_of.to_string_lossy().into_owned();
        if self.run.is_some() {
            // Each run has an agent of its own, which takes the conversation up again.
            self.broken_off.clone_from(&id);
            self.talk = None;
        }
        let name = match &self.run {
            Some(run) => run.remembers(&self.service.borrow()),
            None => Some(ids[0].clone()),
        };
        if let Some(name) = name {
            self.remember(|s| s.set_talk(&name, &ids[1], id.as_deref()));
        }
        if let Some(text) = end {
            self.note(text);
        }
        // What was asked for in the drawing goes into it first, see `settle`.
        if let Some(after) = after.filter(|_| self.asking.is_none()) {
            let told = match std::mem::take(&mut self.fresh) {
                true => changed::made(&name_of, &after, end.is_none()),
                false => changed::tell(&before, &after),
            };
            self.left = Some(after.clone());
            self.brought = changed::new_move(&before, &after);
            let broken = ends::broken(&after);
            let worked = broken.as_ref().and_then(|_| {
                // To empty a file is no work, although a drawing alone is not broken.
                let empty = |text: &String| text.trim().is_empty();
                let emptied = |f: &[String; 2]| (0..2).any(|i| empty(&f[i]) && !empty(&before[i]));
                let builds =
                    |f: &&[String; 2]| **f != before && !emptied(f) && ends::broken(f).is_none();
                wrote.iter().rev().find(builds).cloned()
            });
            self.items.push(Item::Changed(Box::new(Changed {
                broken,
                worked,
                mended: false,
                also: None,
                before,
                after,
                told,
                state: State::Open,
                mixed: false,
                asked: None,
            })));
        }
    }

    /// Takes back what a message has changed, and everything after it. `sure` is the answer to the question whether
    /// that is wanted.
    pub fn take_back(&mut self, item: usize, document: &mut Document, sure: bool) {
        let Some(Item::Changed(c)) = self.items.get_mut(item) else {
            return;
        };
        if c.asked.is_some() {
            return self.turn(item, true, sure, document);
        }
        let same = read_files(&document.path).is_some_and(|now| now == c.after);
        if !sure && (!same || c.mixed || document.unsaved()) {
            c.state = State::Asks;
            return;
        }
        match document.restore(&c.before) {
            Ok(()) => c.state = State::Back,
            Err(text) => self.fault(text, None),
        }
    }

    /// The other way round.
    pub fn bring_back(&mut self, item: usize, document: &mut Document) {
        let Some(Item::Changed(c)) = self.items.get_mut(item) else {
            return;
        };
        if c.asked.is_some() {
            return self.turn(item, false, true, document);
        }
        match document.restore(&c.after) {
            Ok(()) => c.state = State::Open,
            Err(text) => self.fault(text, None),
        }
    }

    /// Takes back what has become of a drawing, and puts the words into the field once more.
    pub fn once_again(&mut self, item: usize, document: &mut Document) {
        let Some(Item::Changed(c)) = self.items.get(item) else {
            return;
        };
        let words = c.asked.as_ref().map(|a| a.words.clone());
        self.take_back(item, document, false);
        if matches!(self.items.get(item), Some(Item::Changed(c)) if c.state == State::Back) {
            self.draft = words.unwrap_or_default();
            self.begun = true;
            self.once_more = true;
        }
    }

    pub fn keep(&mut self, item: usize, document: &mut Document) {
        if let Some(Item::Changed(c)) = self.items.get_mut(item) {
            c.state = State::Kept;
            document.look_back(None);
            document.forget_news();
        }
    }

    /// Shows the character as it was before this message, or again as it is.
    pub fn show_before(&self, item: usize, document: &mut Document) {
        if let Some(Item::Changed(c)) = self.items.get(item) {
            let before = (!document.looks_back()).then(|| match &c.asked {
                Some(asked::Asked {
                    came: Came::Refused(_, theirs),
                    ..
                }) => theirs.clone(),
                Some(_) => {
                    let without = document.without(&c.after, &c.before);
                    without.map_or_else(|| c.before.clone(), |w| w.0)
                }
                None => c.before.clone(),
            });
            document.look_back(before);
        }
    }

    /// Whether what has changed in the files needs no word as the work of another program: the last card tells it and
    /// nothing but words came after it, or the files are still as the agent left them.
    pub fn tells(&self, document: &Document) -> bool {
        let as_left = |l: &[String; 2]| *l == [&document.text[..], &document.drawing[..]];
        let mut items = self.items.iter().rev();
        let last = items.find(|i| !matches!(i, Item::Note { .. }));
        self.busy()
            || self.left.as_ref().is_some_and(as_left)
            || matches!(last, Some(Item::Changed(c)) if c.state != State::Kept)
    }
}

impl Talk {
    fn call(&mut self, what: Asked, method: &str, params: Value) {
        self.last += 1;
        self.open.insert(self.last, what);
        self.wire
            .send(json!({ "id": self.last, "method": method, "params": params }));
    }

    fn set_model(&mut self, value: &str) {
        if let Some(models) = &mut self.models {
            models.now = value.into();
            let wish = json!({ "sessionId": self.session, "configId": models.id, "value": value });
            self.call(Asked::Model, "session/set_config_option", wish);
        }
    }

    /// Once nothing has to be set any more. While it works, a choice of the person changes nothing about that.
    fn ready(&mut self) {
        let sets = self
            .open
            .values()
            .any(|a| matches!(a, Asked::Mode | Asked::Model));
        if sets || self.phase != Phase::Starts {
            return;
        }
        self.phase = Phase::Ready;
        if let Some(message) = self.waits.take() {
            self.prompt(message);
        }
    }

    fn prompt(&mut self, message: Message) {
        self.phase = Phase::Works;
        self.begun = true;
        self.since = Instant::now();
        let about = message.view.iter().chain(&message.film);
        let about: String = about.map(|v| format!("\n\n[{v}]")).collect();
        let text = format!("{}{about}", message.text.trim());
        let intro = [self.intro.take(), self.recap.take()];
        let intro = intro
            .into_iter()
            .flatten()
            .map(|text| json!({ "type": "text", "text": text }));
        let pictures = message
            .pictures
            .iter()
            .map(|p| json!({ "type": "image", "mimeType": p.kind, "data": acp::base64(&p.bytes) }));
        let blocks: Vec<Value> = intro
            .chain([json!({ "type": "text", "text": text })])
            .chain(pictures)
            .collect();
        let params = json!({ "sessionId": self.session, "prompt": blocks });
        self.call(Asked::Prompt, "session/prompt", params);
    }
}

/// Names the first of them as seen from the folder of the open one, or whole where they lie outside.
fn of_others(all: &[PathBuf], here: &Path) -> String {
    let name = |p: &PathBuf| {
        let short = p.strip_prefix(here).unwrap_or(p);
        format!("\"{}\"", acp::clean(&acp::plain(short).to_string_lossy()))
    };
    match all {
        [one] => format!(
            "Another character is in {}. This tab does not show it. Open that folder to see it.",
            name(one)
        ),
        _ => format!(
            "{} more characters, the first in {}. This tab does not show them. Open their folders to see them.",
            all.len(),
            name(&all[0])
        ),
    }
}

/// A folder of its own for each window.
fn folder_for_films() -> PathBuf {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("bonekit-films-{}-{n}", std::process::id()))
}

impl Drop for Chat {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.films);
    }
}

fn blind(name: &str) -> String {
    format!(
        "{name} takes no pictures, so nothing was sent. Say it in words, or choose another agent."
    )
}

/// The choice of models among the settings that an agent offers.
fn models(options: &Value) -> Option<Models> {
    let one = options
        .as_array()?
        .iter()
        .find(|o| o["category"] == "model")?;
    let text = |v: &Value| v.as_str().map(acp::clean);
    // Some agents put them in groups.
    let flat = |o: &Value| o["options"].as_array().cloned().unwrap_or(vec![o.clone()]);
    let all = one["options"].as_array()?.iter().flat_map(flat);
    let all =
        all.filter_map(|o| Some([text(&o["value"])?, text(&o["name"]).or(text(&o["value"]))?]));
    Some(Models {
        id: text(&one["id"])?,
        now: text(&one["currentValue"])?,
        all: all.collect(),
    })
}

/// What comes after the introduction, which is one line. Some agents repeat all parts of a message as one text.
fn after_intro(text: &str) -> &str {
    match text.starts_with("You are talking with a person inside the Bonekit editor") {
        true => text.split_once('\n').map_or("", |(_, rest)| rest),
        false => text,
    }
}

/// A message without the lines in brackets at its end, and without what the editor had put before it.
#[cfg(test)]
fn own_words(text: &str) -> String {
    own_and_about(text).0
}

/// The same, with what stood in those lines: what was in view, and what the pictures are.
fn own_and_about(text: &str) -> (String, Option<String>) {
    let text = after_intro(text);
    let text = recap::split(text).map_or(text, |(_, rest)| rest);
    if text.starts_with(service::OLD_CLOSE) || text.starts_with(ends::FROM_HERE) {
        return (String::new(), None);
    }
    let (mut text, mut about) = (text.trim(), vec![]);
    while let Some((before, last)) = text.rsplit_once("\n\n") {
        if !(last.starts_with('[') && last.ends_with(']')) {
            break;
        }
        about.insert(0, &last[1..last.len() - 1]);
        text = before.trim_end();
    }
    let about = (!about.is_empty()).then(|| about.join("; "));
    (text.into(), about)
}

/// How an agent stands to asking.
#[derive(Debug, PartialEq)]
enum Mode {
    /// It has no modes, or is already in the one that asks.
    Asks,
    Set(String),
    /// It has no mode of which the editor knows that it asks.
    Other(String),
}

/// The modes that ask, the better one first. `default` does so in every agent that has one of this name. Codex calls it
/// `read-only`: it asks about every change.
const ASKING: [&str; 2] = ["default", "read-only"];

fn asking_mode(session: &Value) -> Mode {
    let modes = &session["modes"];
    let Some(now) = modes["currentModeId"].as_str() else {
        return Mode::Asks;
    };
    let all = modes["availableModes"].as_array().into_iter().flatten();
    let all: Vec<&str> = all.filter_map(|m| m["id"].as_str()).collect();
    match ASKING.into_iter().find(|id| all.contains(id)) {
        _ if ASKING.contains(&now) => Mode::Asks,
        Some(id) => Mode::Set(id.into()),
        None => Mode::Other(acp::clean(now)),
    }
}

/// The setting and its value that end a mode which only makes plans, in which an agent changes nothing. opencode is in it
/// from the start where the person has set it so, and says it only among its settings.
fn way_out_of_plans(options: &Value) -> Option<[String; 2]> {
    let mut all = options.as_array()?.iter();
    let modes = all.find(|o| o["category"] == "mode" && o["currentValue"] == "plan")?;
    let offers = modes["options"].as_array()?;
    let mode = ["default", "build"].into_iter();
    let mut mode = mode.filter(|m| offers.iter().any(|o| o["value"] == *m));
    Some([modes["id"].as_str()?.into(), mode.next()?.into()])
}

/// character.toml and drawing.svg as they are on the disk. Just a drawing has nothing for the first one.
fn read_files(folder: &Path) -> Option<[String; 2]> {
    let data = match std::fs::read_to_string(folder.join("character.toml")) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        data => data.ok()?,
    };
    let drawing = std::fs::read_to_string(folder.join("drawing.svg"));
    Some([data, drawing.ok()?])
}

fn count(n: usize, one: &str) -> String {
    match n {
        0 => format!("no {one}s"),
        1 => format!("1 {one}"),
        n => format!("{n} {one}s"),
    }
}

/// What the agent does, as a person would say it. None for what is of no interest.
fn in_words(tool: &Tool, character: &str) -> Option<[String; 2]> {
    let given = |name: &str| tool.input.get(name).and_then(Value::as_str).map(acp::clean);
    let say = |what: String, about: String| Some([what, about]);
    match tool.own() {
        Some("guide") => return say("Read the guide".into(), given("topic").unwrap_or_default()),
        Some("new") => {
            return say(
                "Began a character".into(),
                given("folder").unwrap_or_default(),
            );
        }
        Some("build") => return say("Built the file for the game".into(), String::new()),
        Some("text") => return say("Wrote words".into(), given("words").unwrap_or_default()),
        Some("move") => {
            return match given("movement") {
                Some(one) => say("Wrote a movement".into(), one),
                None => say("Looked up the movements".into(), String::new()),
            };
        }
        Some("recolor") => {
            let clip = given("clip").unwrap_or_default();
            return say(
                format!("Gave {clip} a colour"),
                given("color").unwrap_or_default(),
            );
        }
        Some("check") => {
            return say(
                format!("Checked {character}"),
                verdict(tool).unwrap_or_default(),
            );
        }
        Some(_) => {
            let moments = moments(tool).len();
            let film = given("folder").is_some_and(|f| {
                let end = f.rsplit('.').next().unwrap_or_default().to_lowercase();
                ["mp4", "mov", "m4v"].contains(&&end[..])
            });
            let what = match (given("folder").as_deref(), given("clip"), given("part")) {
                (Some("examples"), ..) => "the examples".into(),
                _ if film => "the film".into(),
                (_, _, Some(part)) => part,
                (_, Some(clip), _) => clip,
                _ => "all of it".into(),
            };
            let about = if moments > 0 {
                count(moments, "moment")
            } else {
                String::new()
            };
            return say(format!("Looked at {what}"), about);
        }
        None => {}
    }
    if tool.name == "bonekit/read_mcp_resource" {
        let uri = given("uri").unwrap_or_default();
        let file = uri.rsplit('/').next().unwrap_or_default();
        let file = file.split('?').next().unwrap_or_default();
        return say(format!("Read {file}"), String::new());
    }
    if let Some(command) = tool.command() {
        return say("Ran a command".into(), command);
    }
    let place = tool.all_places().first().map(|p| {
        let name = Path::new(p).file_name().unwrap_or_default();
        acp::clean(&name.to_string_lossy())
    });
    match (&tool.kind[..], place) {
        ("edit", Some(file)) if file == "drawing.svg" => {
            say("Changed the drawing".into(), String::new())
        }
        ("edit", Some(file)) => say(format!("Changed {file}"), String::new()),
        ("read", Some(file)) => say(format!("Read {file}"), String::new()),
        // Made by codex.rs.
        ("failure", _) => say("A change did not work".into(), tool.title.clone()),
        // How an agent finds its own tools and keeps its list is nothing about the character.
        ("think", _) => None,
        _ if ["ToolSearch", "TodoWrite"].contains(&&tool.name[..]) => None,
        _ if tool.name.contains("/list_mcp_resource") => None,
        _ if tool.title.is_empty() => None,
        _ => say(
            tool.title.lines().next().unwrap_or_default().into(),
            String::new(),
        ),
    }
}

/// What it is at, for the tag of its pointer.
fn doing(tool: &Tool) -> String {
    // "Looked at walk", "Looked at the examples".
    let looked = in_words(tool, "").map(|[what, _]| what.replacen("Looked", "looks", 1));
    let place = tool.all_places().first().map(|p| {
        let name = Path::new(p).file_name().unwrap_or_default();
        acp::clean(&name.to_string_lossy())
    });
    match (tool.own(), &tool.kind[..], place) {
        (Some("look"), ..) => looked.unwrap_or_default(),
        (Some("check"), ..) => "checks".into(),
        (Some("guide"), ..) => "reads the guide".into(),
        (Some("build"), ..) => "builds".into(),
        (Some("text"), ..) => "writes words".into(),
        (Some("move"), ..) if !tool.writes() => "looks for a movement".into(),
        (Some("move"), ..) => "writes a movement".into(),
        (Some("recolor"), ..) => "colours a clip".into(),
        (None, "edit", Some(file)) => format!("writes {file}"),
        (None, "read", Some(file)) => format!("reads {file}"),
        _ => "works".into(),
    }
}

/// What `bonekit check` has found.
fn verdict(tool: &Tool) -> Option<String> {
    let found = tool
        .texts()
        .find_map(|t| serde_json::from_str::<Value>(t).ok())?;
    let long = |name: &str| {
        found
            .get(name)
            .and_then(Value::as_array)
            .map_or(0, Vec::len)
    };
    Some(match (long("problems"), long("hints")) {
        (0, 0) => "no problems".into(),
        (0, hints) => count(hints, "hint"),
        (n, _) => count(n, "mistake"),
    })
}

/// The moments on a sheet of `bonekit look`, as its words name them: "attack 0.27: on the ground".
fn moments(tool: &Tool) -> Vec<(String, f64)> {
    if tool.own() != Some("look") {
        return vec![];
    }
    let one = |line: &str| {
        let (title, _) = line.split_once(": ")?;
        match title.rsplit_once(' ') {
            _ if title == "as drawn" => Some((String::new(), 0.0)),
            Some((clip, second)) if !clip.contains(' ') && second.contains('.') => {
                Some((clip.to_string(), second.parse().ok()?))
            }
            _ => None,
        }
    };
    tool.texts().flat_map(str::lines).filter_map(one).collect()
}

/// The size in which a sheet is kept. A tall one has to fit the graphics card as well.
fn kept([wide, high]: [u32; 2], columns: u32, most: u32) -> [u32; 2] {
    let across = wide.min(KEPT.max(columns * 80));
    let across = across.min(most * wide / high.max(1)).clamp(1, most);
    [across, (high * across).div_ceil(wide).clamp(1, most)]
}

fn sheet(tool: &Tool, ctx: &egui::Context) -> Option<Sheet> {
    let bytes = decode(tool.pictures().next()?)?;
    let picture = image::load_from_memory(&bytes).ok()?;
    let (wide, high) = (picture.width(), picture.height());
    let size = tool
        .input
        .get("size")
        .and_then(Value::as_u64)
        .unwrap_or(320)
        .max(1) as u32;
    let mut moments = moments(tool);
    let (columns, rows) = ((wide / size) as usize, (high / size) as usize);
    // Only if it is the sheet that the words are about.
    if columns * size as usize != wide as usize || columns * rows < moments.len() {
        moments.clear();
    }
    let most = ctx.input(|i| i.max_texture_side) as u32;
    let [across, down] = kept([wide, high], columns as u32, most);
    let small = image::imageops::thumbnail(&picture.into_rgba8(), across, down);
    let shape = [small.width() as usize, small.height() as usize];
    let colors = ColorImage::from_rgba_unmultiplied(shape, &small);
    let texture = ctx.load_texture("looked at", colors, TextureOptions::LINEAR);
    Some(Sheet {
        texture,
        moments,
        columns,
        rows,
    })
}

/// Base64 as the protocol writes pictures.
pub fn decode(text: &str) -> Option<Vec<u8>> {
    let (mut out, mut bits, mut filled) = (Vec::with_capacity(text.len() / 4 * 3), 0u32, 0);
    for c in text.trim_end_matches('=').bytes() {
        let n = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = bits << 6 | u32::from(n);
        filled += 6;
        if filled >= 8 {
            filled -= 8;
            out.push((bits >> filled) as u8);
        }
    }
    Some(out)
}

/// One change of the files in the words of a step.
fn changed_in_words(old: &[String; 2], new: &[String; 2]) -> [String; 2] {
    let changes = Changes::between(
        old.each_ref().map(|t| &t[..]),
        new.each_ref().map(|t| &t[..]),
    );
    if let (1, Some((clip, channels))) = (changes.clips.len(), changes.clips.first_key_value()) {
        // What came with it counts more than how it moves.
        let mut came = vec![];
        for (n, one) in [
            (changes.joints.len(), "bone"),
            (changes.parts.len(), "part"),
        ] {
            if n > 0 {
                came.push(count(n, one));
            }
        }
        let about = match came.is_empty() {
            true => few(channels.iter(), "channel"),
            false => came.join(", "),
        };
        return [format!("Changed {clip}"), about];
    }
    let what = if old[1] != new[1] {
        "Changed the drawing"
    } else {
        "Changed character.toml"
    };
    [what.into(), changes.words()]
}

/// Names while they are few, and how many when they are more.
fn few<'a>(names: impl ExactSizeIterator<Item = &'a String>, one: &str) -> String {
    match names.len() {
        n @ 5.. => count(n, one),
        _ => names.cloned().collect::<Vec<_>>().join(", "),
    }
}

/// The card for what the agent may not do by itself.
fn question(id: &Value, options: &Value, tool: &Tool) -> Question {
    let places = tool.all_places();
    let name = |p: &&str| {
        let name = Path::new(p).file_name().unwrap_or_default();
        acp::clean(&name.to_string_lossy())
    };
    let (mut detail, mut lines) = (String::new(), String::new());
    let (title, text) = match (tool.command(), &tool.kind[..], places.first().map(name)) {
        (Some(command), _, _) => {
            detail = command;
            ("Allow this command?", String::new())
        }
        // What would lead out of the folder was refused before.
        (None, "edit", Some(file)) if places.len() == 1 => {
            let (count, all) = tool.new_lines();
            lines = all;
            let what = match count {
                0 => format!("`{file}`"),
                1 => format!("1 line in `{file}`"),
                n => format!("{n} lines in `{file}`"),
            };
            let says = format!("{what}. Nothing outside this character.");
            ("Allow this change?", says)
        }
        _ => {
            detail = acp::clean(&places.join("\n"));
            ("Allow this?", tool.title.clone())
        }
    };
    Question {
        id: id.clone(),
        options: options.clone(),
        step: tool.id.clone(),
        title: title.into(),
        text,
        detail,
        lines,
        open: false,
        answer: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(news: Value) -> Tool {
        let mut tool = Tool::default();
        tool.learn(&news);
        tool
    }

    #[test]
    fn a_tall_sheet_fits_the_graphics_card() {
        assert_eq!(kept([640, 2560], 1, 8192), [640, 2560]);
        assert_eq!(kept([640, 2560], 1, 2048), [512, 2048]);
        assert_eq!(kept([1000, 16000], 1, 8192), [512, 8192]);
        assert_eq!(kept([1600, 320], 5, 2048), [640, 128]);
    }

    #[test]
    fn says_in_plain_words_what_the_agent_does() {
        let words = |news: Value| in_words(&tool(news), "kirana").map(|w| w.join(" | "));
        let text = |text: &str| json!([{ "type": "content", "content": { "type": "text", "text": text } }]);
        let own = |name: &str, input: Value, said: &str| json!({ "name": format!("mcp__bonekit__{name}"), "rawInput": input, "content": text(said) });
        let sheet = "kirana. Numbers are units of drawing.svg. The ground is at y = 700.\nnever in view: x\nattack 0.00: on the ground\nattack 0.62: on the ground\n";
        let look = own("look", json!({ "folder": ".", "clip": "attack" }), sheet);
        assert_eq!(
            moments(&tool(look.clone())),
            [("attack".into(), 0.0), ("attack".into(), 0.62)]
        );
        let cases = [
            (look, "Looked at attack | 2 moments"),
            (
                own("look", json!({ "folder": "in/Jump.MOV" }), ""),
                "Looked at the film | ",
            ),
            (
                own(
                    "check",
                    json!({}),
                    r#"{"ok":true,"problems":[],"hints":[]}"#,
                ),
                "Checked kirana | no problems",
            ),
            (
                own(
                    "check",
                    json!({}),
                    r#"{"ok":false,"problems":[{}],"hints":[]}"#,
                ),
                "Checked kirana | 1 mistake",
            ),
            (own("check", json!({}), "error: what"), "Checked kirana | "),
            (
                json!({ "kind": "edit", "locations": [{ "path": "/a/drawing.svg" }] }),
                "Changed the drawing | ",
            ),
            (
                json!({ "kind": "read", "title": "Read File", "locations": [{ "path": "/a/character.toml" }] }),
                "Read character.toml | ",
            ),
            (
                json!({ "kind": "execute", "rawInput": { "command": "ls" } }),
                "Ran a command | ls",
            ),
            (json!({ "kind": "fetch", "title": "Fetch\nx" }), "Fetch | "),
        ];
        for (news, wanted) in cases {
            assert_eq!(words(news).as_deref(), Some(wanted));
        }
        assert_eq!(
            words(json!({ "name": "ToolSearch", "title": "ToolSearch", "kind": "other" })),
            None
        );
    }

    #[test]
    fn says_on_a_tag_what_the_agent_is_at() {
        let look = |input: Value| json!({ "name": "mcp__bonekit__look", "rawInput": input });
        let edit = json!({ "kind": "edit", "locations": [{ "path": "/a/drawing.svg" }] });
        for (news, wanted) in [
            (
                look(json!({ "folder": ".", "clip": "walk" })),
                "looks at walk",
            ),
            (
                look(json!({ "folder": "examples" })),
                "looks at the examples",
            ),
            (look(json!({ "folder": "." })), "looks at all of it"),
            (
                look(json!({ "folder": ".", "part": "tail" })),
                "looks at tail",
            ),
            (edit, "writes drawing.svg"),
            (json!({ "name": "ToolSearch", "kind": "other" }), "works"),
        ] {
            assert_eq!(doing(&tool(news)), wanted);
        }
        // Words change the drawing, whatever kind an agent calls it.
        let own = |name: &str| json!({ "name": format!("mcp__bonekit__{name}"), "kind": "other" });
        assert!(tool(own("text")).writes() && !tool(own("look")).writes());
        assert!(tool(own("recolor")).writes() && tool(own("move")).writes());
        let mut list = own("move");
        list["rawInput"] = json!({ "folder": "." });
        assert!(!tool(list.clone()).writes());
        assert_eq!(doing(&tool(list.clone())), "looks for a movement");
        list["rawInput"]["movement"] = json!("wave");
        assert!(tool(list).writes());
    }

    #[test]
    fn shows_only_the_words_of_the_person_again() {
        assert_eq!(
            own_words(
                "Higher [a bit]\n\nand faster\n\n[hero, [attack] at 0.2 s]\n\n[The last picture is]"
            ),
            "Higher [a bit]\n\nand faster"
        );
        for program in ["claude", "codex"] {
            for alone in [false, true] {
                let intro = acp::intro(Path::new(program), false, alone);
                assert_eq!(own_words(&intro), "");
                let strange = intro.clone() + acp::STRANGER;
                assert_eq!(own_words(&strange), "");
                // As OpenCode repeats it.
                assert_eq!(own_words(&format!("{strange}\nHigher\n\n[hero]")), "Higher");
                assert_eq!(
                    intro.contains("no character.toml") || intro.contains("write no "),
                    alone
                );
            }
        }
        assert_eq!(own_words("[what]"), "[what]");
        assert_eq!(own_words(&acp::clean_words(service::CLOSE)), "");
        // As an older version has said it.
        let old = format!("{}and there is one more call.]", service::OLD_CLOSE);
        assert_eq!(own_words(&old), "");
    }

    #[test]
    fn finds_the_models_also_in_groups() {
        let plain = json!([{ "id": "mode", "category": "mode" }, { "id": "m", "category": "model", "currentValue": "b",
            "options": [{ "value": "a", "name": "A" }, { "value": "b", "name": "B 5" }] }]);
        let found = models(&plain).unwrap();
        assert_eq!((found.name(), found.all.len()), ("B 5", 2));
        let groups = json!([{ "id": "m", "category": "model", "currentValue": "x", "options": [
            { "group": "g", "name": "G", "options": [{ "value": "a", "name": "A" }] }] }]);
        let found = models(&groups).unwrap();
        assert_eq!((found.name(), &found.all[0][1][..]), ("x", "A"));
        assert!(models(&json!([])).is_none() && models(&Value::Null).is_none());
    }

    #[test]
    fn leaves_a_mode_that_only_plans() {
        let modes = |now: &str, other: &str| {
            let all = json!([{ "value": now }, { "value": other }]);
            let mode =
                json!({ "id": "mode", "category": "mode", "currentValue": now, "options": all });
            way_out_of_plans(&json!([{ "id": "model", "category": "model" }, mode]))
        };
        assert_eq!(
            modes("plan", "build"),
            Some(["mode".into(), "build".into()])
        );
        assert_eq!(modes("build", "plan"), None);
        assert_eq!(modes("plan", "mine"), None);
        assert_eq!(way_out_of_plans(&Value::Null), None);
    }

    #[test]
    fn chooses_the_mode_that_asks() {
        let modes = |now: &str, all: &[&str]| {
            let all: Vec<Value> = all.iter().map(|id| json!({ "id": id })).collect();
            asking_mode(&json!({ "modes": { "currentModeId": now, "availableModes": all } }))
        };
        assert_eq!(
            modes("auto", &["default", "auto"]),
            Mode::Set("default".into())
        );
        assert_eq!(modes("default", &["default", "auto"]), Mode::Asks);
        assert_eq!(
            modes("build", &["build", "plan"]),
            Mode::Other("build".into())
        );
        let codex = ["read-only", "workspace-write", "agent", "agent-full-access"];
        assert_eq!(modes("agent", &codex), Mode::Set("read-only".into()));
        assert_eq!(modes("read-only", &codex), Mode::Asks);
        assert_eq!(asking_mode(&json!({ "sessionId": "x" })), Mode::Asks);
    }

    #[test]
    fn reads_base64() {
        let cases = [
            ("", ""),
            ("Zg==", "f"),
            ("Zm8=", "fo"),
            ("Zm9v", "foo"),
            ("Zm9vYg", "foob"),
        ];
        for (text, wanted) in cases {
            assert_eq!(decode(text).unwrap(), wanted.as_bytes());
            assert_eq!(
                acp::base64(wanted.as_bytes()).trim_end_matches('='),
                text.trim_end_matches('=')
            );
        }
        assert_eq!(decode("Zm 9"), None);
    }
}
