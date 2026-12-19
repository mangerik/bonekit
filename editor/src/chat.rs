//! The chat with the person's own agent: what was said and done, and the way through the protocol. How it looks is in
//! chat_panel.rs.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use serde_json::{Value, json};

use crate::acp::{self, Got, Tool, Verdict, Wire};
use crate::agent::Changes;
use crate::agents::{Agent, Found, OWN};
use crate::attach::{Attached, MOST_PICTURES, Picture};
use crate::document::Document;
use crate::film::Film;
use crate::settings;

/// Somebody may install an agent while the panel says that there is none.
const LOOK_AGAIN: Duration = Duration::from_secs(2);
/// How long an agent may take to say hello, and to stop.
const HELLO: Duration = Duration::from_secs(30);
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
    Changed(Changed),
    /// Said by the editor itself, with a line for a terminal if there is something to do.
    Note {
        text: String,
        line: Option<String>,
        bad: bool,
    },
}

/// One thing that the agent has done.
pub struct Step {
    pub tool: Tool,
    /// What it did in plain words, and what came of it. None for what is of no interest.
    pub words: Option<[String; 2]>,
    pub sheet: Option<Sheet>,
    pub refused: bool,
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
    pub title: String,
    pub detail: String,
    pub answer: Option<bool>,
}

/// What one message has changed in the two files.
pub struct Changed {
    before: [String; 2],
    after: [String; 2],
    pub rows: Vec<[String; 2]>,
    pub state: State,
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
    Mode,
    Prompt,
}

/// An agent that runs, and where the talk with it stands.
struct Talk {
    wire: Wire,
    agent: Agent,
    folder: PathBuf,
    last: u64,
    open: HashMap<u64, Asked>,
    session: Option<String>,
    phase: Phase,
    since: Instant,
    /// Goes out as soon as the agent is ready.
    waits: Option<Message>,
    /// The words before the first message, for an agent that has no other place for them.
    intro: Option<String>,
    stopping: Option<Instant>,
    /// Whether it takes pictures.
    sees: bool,
    /// Both files before this message, and after the last change of it.
    before: [String; 2],
    now: [String; 2],
    /// What the agent says it has cost, before this message and by now.
    cost: [f64; 2],
    currency: String,
}

pub struct Chat {
    pub settings: settings::Chat,
    /// Only these folders are looked through, and nothing is remembered. For tests.
    only: Option<Vec<PathBuf>>,
    pub found: Found,
    looked: Option<Instant>,
    pub draft: String,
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
    talk: Option<Talk>,
    /// Waits until the person has read where it goes.
    pub unread: Option<Message>,
    /// The list at the name of the agent is open.
    pub menu: bool,
    /// The line of a program while it is typed.
    pub naming: Option<String>,
}

impl Default for Chat {
    fn default() -> Self {
        Chat {
            settings: settings::chat(),
            only: None,
            found: Found::default(),
            looked: None,
            draft: String::new(),
            attached: vec![],
            film: None,
            films: folder_for_films(),
            sent_films: 0,
            trouble: None,
            large: None,
            with_view: true,
            items: vec![],
            talk: None,
            unread: None,
            menu: false,
            naming: None,
        }
    }
}

impl Chat {
    /// Looks for programs only in these folders, and begins with nothing remembered.
    pub fn look_only_in(&mut self, places: Vec<PathBuf>) {
        self.only = Some(places);
        self.settings = settings::Chat::default();
        self.looked = None;
    }

    pub fn remember(&mut self, change: impl FnOnce(&mut settings::Chat)) {
        let old = self.settings.clone();
        change(&mut self.settings);
        if self.settings != old && self.only.is_none() {
            settings::set_chat(&self.settings);
        }
    }

    /// The agent that gets the next message. None if there is none, or if the person has to choose one.
    pub fn agent(&self) -> Option<&Agent> {
        let agents = &self.found.agents;
        let chosen = agents.iter().find(|a| a.id == self.settings.agent);
        // Words go to its maker, so among several the editor does not choose.
        chosen.or(agents.first().filter(|_| agents.len() == 1))
    }

    pub fn choose(&mut self, id: &str) {
        if self.agent().is_none_or(|a| a.id != id) {
            self.remember(|s| s.agent = id.into());
            self.start_anew();
        }
        self.menu = false;
    }

    /// Takes the line of a program that speaks the protocol.
    pub fn name_program(&mut self, line: &str) {
        self.remember(|s| {
            s.own = line.trim().into();
            s.agent = OWN.into();
        });
        self.looked = None;
        self.start_anew();
    }

    pub fn allow_commands(&mut self, ask: bool) {
        self.remember(|s| s.commands = ask);
        // It is told at its start what it may do.
        self.stop_agent();
    }

    pub fn phase(&self) -> Phase {
        self.talk.as_ref().map_or(Phase::Off, |t| t.phase)
    }

    /// Whether something would be lost by leaving the character.
    pub fn busy(&self) -> bool {
        matches!(self.phase(), Phase::Starts | Phase::Works)
    }

    /// The name of the one that is at work, and the seconds since it began.
    pub fn at_work(&self) -> Option<(&str, u64)> {
        let talk = self.talk.as_ref().filter(|_| self.busy())?;
        Some((&talk.agent.name, talk.since.elapsed().as_secs()))
    }

    pub fn stopping(&self) -> bool {
        self.talk.as_ref().is_some_and(|t| t.stopping.is_some())
    }

    /// A new conversation. The agent starts again with the next message.
    pub fn start_anew(&mut self) {
        self.stop_agent();
        self.items.clear();
        self.unread = None;
        self.menu = false;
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
    fn give_back(&mut self, message: Message) {
        self.draft = message.text;
        self.attached = message.pictures.into_iter().map(Attached::again).collect();
    }

    /// Ends it. What it has changed stays.
    pub fn stop_agent(&mut self) {
        if self.busy() {
            self.finish(None);
        }
        self.talk = None;
    }

    /// Before the editor itself ends.
    pub fn end(&mut self) {
        if let Some(talk) = &mut self.talk {
            talk.wire.end();
        }
        self.talk = None;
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
        let (text, line, bad) = (text.into(), None, false);
        self.items.push(Item::Note { text, line, bad });
    }

    fn fault(&mut self, text: impl Into<String>, line: Option<String>) {
        let (text, bad) = (text.into(), true);
        self.items.push(Item::Note { text, line, bad });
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
        if document.unsaved() {
            document.save();
        }
        if document.unsaved() {
            return self.fault(
                "The character could not be saved, and the agent would read the old file.",
                None,
            );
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
            return self.fault("The files of the character cannot be read.", None);
        };
        self.draft.clear();
        self.attached.clear();
        self.film = None;
        self.trouble = None;
        self.items.push(Item::Person(message.clone()));
        if self.talk.is_none() {
            match self.start(agent, &document.path, ctx) {
                Ok(talk) => self.talk = Some(talk),
                Err(text) => return self.fault(text, None),
            }
        }
        let Some(talk) = &mut self.talk else { return };
        talk.before = files.clone();
        talk.now = files;
        talk.since = Instant::now();
        match talk.phase {
            Phase::Ready => talk.prompt(message),
            _ => talk.waits = Some(message),
        }
    }

    /// The person has read where the words go.
    pub fn told(&mut self) {
        let id = self.agent().map(|a| a.id.clone());
        self.remember(|s| s.told.extend(id));
    }

    pub fn was_told(&self) -> bool {
        self.agent()
            .is_some_and(|a| self.settings.told.contains(&a.id))
    }

    fn start(&self, agent: Agent, folder: &Path, ctx: &egui::Context) -> Result<Talk, String> {
        if self.found.bonekit.is_none() {
            return Err("The program bonekit is missing. It belongs beside this editor, and gives the agent its tools.".into());
        }
        std::fs::create_dir_all(&self.films)
            .map_err(|e| format!("{}: {e}", self.films.display()))?;
        let folder = acp::plain(folder);
        let wire = Wire::start(&agent, &folder, self.found.path(), ctx)?;
        let mut talk = Talk {
            wire,
            agent,
            folder,
            last: 0,
            open: HashMap::new(),
            session: None,
            phase: Phase::Starts,
            since: Instant::now(),
            waits: None,
            intro: None,
            stopping: None,
            sees: false,
            before: Default::default(),
            now: Default::default(),
            cost: [0.0; 2],
            currency: String::new(),
        };
        talk.call(Asked::Hello, "initialize", acp::hello());
        Ok(talk)
    }

    pub fn stop(&mut self) {
        let Some(talk) = self.talk.as_mut().filter(|t| t.stopping.is_none()) else {
            return;
        };
        if talk.phase == Phase::Starts {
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
        let (Some(Item::Question(q)), Some(talk)) = (self.items.get_mut(item), &self.talk) else {
            return;
        };
        if q.answer.is_none() {
            q.answer = Some(allow);
            talk.wire.send(acp::answer(&q.id, &q.options, allow));
        }
    }

    /// Takes everything that has come from the agent.
    pub fn refresh(&mut self, ctx: &egui::Context) {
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
        while let Some(got) = self.talk.as_ref().and_then(|t| t.wire.next()) {
            match got {
                Got::Message(message) => self.read(&message, ctx),
                Got::Over => {
                    let Some(talk) = self.talk.as_ref() else {
                        return;
                    };
                    let (name, words) = (talk.agent.name.clone(), talk.wire.last_words());
                    let busy = self.busy();
                    if busy {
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
        let Some(talk) = &self.talk else { return };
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

    fn reply(&self, message: Value) {
        if let Some(talk) = &self.talk {
            talk.wire.send(message);
        }
    }

    fn answered(&mut self, asked: Asked, result: &Value) {
        let commands = self.settings.commands;
        let bonekit = self.found.bonekit.clone().unwrap_or_default();
        let Some(talk) = &mut self.talk else { return };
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
                if let Some(message) = talk.waits.take_if(|m| !m.pictures.is_empty() && !talk.sees)
                {
                    self.talk = None;
                    self.items.pop();
                    self.give_back(message);
                    return self.fault(blind(&name), None);
                }
                let place = result.pointer("/agentCapabilities/sessionCapabilities/systemPrompt");
                let intro = acp::intro(commands);
                let has_place = place.is_some_and(|p| !p.is_null());
                let session = acp::session(
                    &talk.folder,
                    &bonekit,
                    &self.films,
                    has_place.then_some(&intro[..]),
                    commands,
                );
                talk.intro = (!has_place).then_some(intro);
                talk.call(Asked::Session, "session/new", session);
            }
            Asked::Session => {
                let Some(id) = result["sessionId"].as_str() else {
                    self.talk = None;
                    return self.fault(format!("{name} did not begin a conversation."), None);
                };
                talk.session = Some(id.into());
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
            Asked::Prompt => {
                let end = match result["stopReason"].as_str() {
                    Some("cancelled") => Some("Stopped"),
                    Some("refusal") => Some("The agent does not want to go on with this."),
                    Some("max_tokens" | "max_turn_requests") => Some(
                        "The agent has reached its limit for one message. Say \"go on\" if it was not done.",
                    ),
                    _ => None,
                };
                self.finish(end);
            }
        }
    }

    fn failed(&mut self, asked: &Asked, error: &Value) {
        let Some(talk) = &self.talk else { return };
        let (name, sign_in) = (talk.agent.name.clone(), talk.agent.sign_in.clone());
        let text = acp::clean(error["message"].as_str().unwrap_or("it did not say why"));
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
        } else {
            self.fault(format!("{name}: {text}"), None);
        }
    }

    fn asked(&mut self, id: &Value, params: &Value) {
        let Some(talk) = &self.talk else { return };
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
            None => acp::judge(&tool, &talk.folder, self.settings.commands),
        };
        let options = &params["options"];
        match verdict {
            Verdict::Allow => talk.wire.send(acp::answer(id, options, true)),
            Verdict::Refuse(why) => {
                talk.wire.send(acp::answer(id, options, false));
                if let Some(step) = &mut step {
                    step.refused = true;
                    step.words = Some(["Refused".into(), why]);
                } else {
                    self.note(format!("Refused: the agent {why}"));
                }
            }
            Verdict::Ask => {
                let detail = tool
                    .command()
                    .unwrap_or_else(|| acp::clean(&tool.all_places().join("\n")));
                let title = match tool.command() {
                    Some(_) => "May it run this command?".into(),
                    None => format!("May it do this? {}", tool.title),
                };
                self.items.push(Item::Question(Question {
                    id: id.clone(),
                    options: options.clone(),
                    title,
                    detail,
                    answer: None,
                }));
            }
        }
    }

    fn update(&mut self, update: &Value, ctx: &egui::Context) {
        match update["sessionUpdate"].as_str() {
            Some("agent_message_chunk") => {
                let Some(new) = update.pointer("/content/text").and_then(Value::as_str) else {
                    return;
                };
                let new = acp::clean(new);
                let from = update["messageId"].as_str().map(String::from);
                match self.items.last_mut() {
                    Some(Item::Agent { id, text }) if *id == from => text.push_str(&new),
                    _ => self.items.push(Item::Agent {
                        id: from,
                        text: new,
                    }),
                }
            }
            Some("tool_call" | "tool_call_update") => self.step(update, ctx),
            Some("usage_update") => {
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
            let (tool, words, sheet, refused) = (Tool::default(), None, None, false);
            self.items.push(Item::Step(Step {
                tool,
                words,
                sheet,
                refused,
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
        if done && step.tool.kind == "edit" {
            let files = read_files(&talk.folder);
            if let Some(files) = files.filter(|f| *f != talk.now) {
                step.words = Some(changed_in_words(&talk.now, &files));
                talk.now = files;
            }
        }
        if done && step.sheet.is_none() {
            step.sheet = sheet(&step.tool, ctx);
        }
    }

    /// The message is done, or given up. `end` says why, if it did not simply end.
    fn finish(&mut self, end: Option<&str>) {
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
        if talk.phase == Phase::Starts {
            talk.waits = None;
            self.talk = None;
            return self.items.extend(end.map(|text| Item::Note {
                text: text.into(),
                line: None,
                bad: false,
            }));
        }
        if talk.phase != Phase::Works {
            return;
        }
        talk.phase = Phase::Ready;
        talk.stopping = None;
        let after = read_files(&talk.folder).filter(|f| *f != talk.before);
        let cost = talk.cost[1] - talk.cost[0];
        talk.cost[0] = talk.cost[1];
        let cost = (cost > 0.0).then(|| {
            format!(
                "{cost:.2} {}, as {} counts it",
                talk.currency, talk.agent.name
            )
        });
        let before = talk.before.clone();
        if let Some(text) = end {
            self.note(text);
        }
        if let Some(after) = after {
            let rows = rows(&Changes::between(
                before.each_ref().map(|t| &t[..]),
                after.each_ref().map(|t| &t[..]),
            ));
            self.items.push(Item::Changed(Changed {
                before,
                after,
                rows,
                state: State::Open,
            }));
        }
        if let Some(cost) = cost {
            self.note(cost);
        }
    }

    /// Takes back what a message has changed, and everything after it. `sure` is the answer to the question whether
    /// that is wanted.
    pub fn take_back(&mut self, item: usize, document: &mut Document, sure: bool) {
        let Some(Item::Changed(c)) = self.items.get_mut(item) else {
            return;
        };
        let same = read_files(&document.path).is_some_and(|now| now == c.after);
        if !sure && (!same || document.unsaved()) {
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
        match document.restore(&c.after) {
            Ok(()) => c.state = State::Open,
            Err(text) => self.fault(text, None),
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
            let before = (!document.looks_back()).then(|| c.before.clone());
            document.look_back(before);
        }
    }

    /// Whether what another program has changed is already on the last card.
    pub fn tells(&self) -> bool {
        self.busy()
            || matches!(self.items.iter().rev().find(|i| !matches!(i, Item::Note { .. })), Some(Item::Changed(c)) if c.state != State::Kept)
    }
}

impl Talk {
    fn call(&mut self, what: Asked, method: &str, params: Value) {
        self.last += 1;
        self.open.insert(self.last, what);
        self.wire
            .send(json!({ "id": self.last, "method": method, "params": params }));
    }

    fn ready(&mut self) {
        self.phase = Phase::Ready;
        if let Some(message) = self.waits.take() {
            self.prompt(message);
        }
    }

    fn prompt(&mut self, message: Message) {
        self.phase = Phase::Works;
        self.since = Instant::now();
        let about = message.view.iter().chain(&message.film);
        let about: String = about.map(|v| format!("\n\n[{v}]")).collect();
        let text = format!("{}{about}", message.text.trim());
        let intro = self
            .intro
            .take()
            .map(|text| json!({ "type": "text", "text": text }));
        let pictures = message
            .pictures
            .iter()
            .map(|p| json!({ "type": "image", "mimeType": p.kind, "data": acp::base64(&p.bytes) }));
        let blocks: Vec<Value> = intro
            .into_iter()
            .chain([json!({ "type": "text", "text": text })])
            .chain(pictures)
            .collect();
        let params = json!({ "sessionId": self.session, "prompt": blocks });
        self.call(Asked::Prompt, "session/prompt", params);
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

/// How an agent stands to asking.
#[derive(Debug, PartialEq)]
enum Mode {
    /// It has no modes, or is already in the one that asks.
    Asks,
    Set(String),
    /// It has no mode of which the editor knows that it asks.
    Other(String),
}

/// `default` is the mode that asks, in every agent that has one of this name.
fn asking_mode(session: &Value) -> Mode {
    let modes = &session["modes"];
    let Some(now) = modes["currentModeId"].as_str() else {
        return Mode::Asks;
    };
    let all = modes["availableModes"].as_array().into_iter().flatten();
    let mut all = all.filter_map(|m| m["id"].as_str());
    match now {
        "default" => Mode::Asks,
        _ if all.any(|id| id == "default") => Mode::Set("default".into()),
        _ => Mode::Other(acp::clean(now)),
    }
}

/// character.toml and drawing.svg as they are on the disk.
fn read_files(folder: &Path) -> Option<[String; 2]> {
    let read = |name| std::fs::read_to_string(folder.join(name)).ok();
    Some([read("character.toml")?, read("drawing.svg")?])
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
            let what = match (given("folder").as_deref(), given("clip")) {
                (Some("examples"), _) => "the examples".into(),
                _ if film => "the film".into(),
                (_, Some(clip)) => clip,
                _ => "every movement".into(),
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
        // How an agent finds its own tools and keeps its list is nothing about the character.
        ("think", _) => None,
        _ if ["ToolSearch", "TodoWrite"].contains(&&tool.name[..]) => None,
        _ if tool.title.is_empty() => None,
        _ => say(
            tool.title.lines().next().unwrap_or_default().into(),
            String::new(),
        ),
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
        (0, hints) => format!("fine, {}", count(hints, "hint")),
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
    let across = wide.min(KEPT.max(columns as u32 * 80));
    let down = (high * across).div_ceil(wide).max(1);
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
fn decode(text: &str) -> Option<Vec<u8>> {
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
    let only_clips = changes.joints.is_empty() && changes.parts.is_empty() && !changes.face;
    if let (1, true, Some((clip, channels))) = (
        changes.clips.len(),
        only_clips,
        changes.clips.first_key_value(),
    ) {
        return [format!("Changed {clip}"), few(channels.iter(), "channel")];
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

/// What has changed, one line for each thing. The editor knows the channel and not the key.
fn rows(changes: &Changes) -> Vec<[String; 2]> {
    let mut out = vec![];
    let joints = changes.joints.iter();
    if joints.len() > 0 {
        out.push(["joints".into(), few(joints, "point")]);
    }
    if !changes.parts.is_empty() {
        out.push(["parts".into(), few(changes.parts.keys(), "part")]);
    }
    if changes.face {
        out.push(["face".into(), "changed".into()]);
    }
    // A whole new character changes all of them.
    if changes.clips.len() > 6 {
        let names: Vec<&str> = changes.clips.keys().take(4).map(|c| &c[..]).collect();
        let more = changes.clips.len() - names.len();
        out.push([
            "moves".into(),
            format!("{} and {more} more", names.join(", ")),
        ]);
        return with_settings(out, changes);
    }
    for (clip, channels) in &changes.clips {
        let about = if channels.is_empty() {
            "changed".into()
        } else {
            few(channels.iter(), "channel")
        };
        out.push([clip.clone(), about]);
    }
    with_settings(out, changes)
}

fn with_settings(mut out: Vec<[String; 2]>, changes: &Changes) -> Vec<[String; 2]> {
    if !changes.others().is_empty() {
        out.push(["settings".into(), few(changes.others().iter(), "setting")]);
    }
    out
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
                "Checked kirana | fine, no hints",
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
        assert_eq!(asking_mode(&json!({ "sessionId": "x" })), Mode::Asks);
    }

    #[test]
    fn lists_clips_while_they_are_few() {
        let clips = |n: usize| {
            let all = (0..n)
                .map(|i| format!("[clip.c{i}]\nhead = 1\n"))
                .collect::<String>();
            rows(&Changes::between(["", "<svg/>"], [&all, "<svg/>"]))
        };
        assert_eq!(clips(2), [["c0", "head"], ["c1", "head"]]);
        assert_eq!(clips(9), [["moves", "c0, c1, c2, c3 and 5 more"]]);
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
