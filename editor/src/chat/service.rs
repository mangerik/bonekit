//! Bonekit AI in the chat: the account, what a run may cost, and the run itself. All of it comes from `bonekit-ai`, a
//! program of its own that speaks docs/ai-protocol.md; the editor opens no network, not for this either. As long as that
//! program is not here, or knows no gateway, nothing of this shows anywhere.
//!
//! No price, no model and no rule about credits stands here: they are what the gateway sends.

mod account;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui;
use serde_json::{Value, json};

use super::{Asked, Chat, Item, Message, Phase, Talk};
use crate::acp::{self, Got, Helper};
use crate::agents::{Agent, SERVICE};
use crate::document::Document;
use account::Books;
pub use account::Page;

/// How old the numbers of the account may be when somebody looks at the list of agents.
const OLD: Duration = Duration::from_secs(60);
/// How often the credits are asked for after somebody has gone to buy some, and for how long.
const LOOKS: Duration = Duration::from_secs(10);
const SHOPS: Duration = Duration::from_secs(1800);
/// The estimate asks for sizes in steps, so that not every key that is pressed asks again.
const STEP: usize = 4096;
/// Told to the agent once the gateway keeps what is left for a few short calls.
pub(super) const CLOSE: &str = "[From the Bonekit editor, not from the person: what this run may cost is almost used up. Bring the work to \
                     an end now, in a few short answers. Make one small edit that leaves both files whole: finish or undo what is half \
                     done, and begin nothing new. Never write a whole file again, it would be cut off in the middle, and do not look at \
                     pictures. Then call check. Then end, and say in one or two sentences, in the language of the person, what is done \
                     and what is not.]";

/// How it began up to 0.1.0-alpha.22, for the chats from that time.
pub(super) const OLD_CLOSE: &str = "[What this run may cost is almost used up, ";

/// What went wrong, as the protocol names it, and when.
struct Trouble {
    said: Value,
    at: Instant,
}

impl Trouble {
    fn new(said: Value) -> Trouble {
        let at = Instant::now();
        Trouble { said, at }
    }

    /// Something that `bonekit-ai` has no name for.
    fn own(why: String) -> Trouble {
        Trouble::new(json!({ "error": "", "error_description": why }))
    }

    fn is(&self, name: &str) -> bool {
        self.said["error"] == name
    }

    /// The seconds that are left of those that the gateway asks to wait. None if it names none.
    fn wait(&self) -> Option<u64> {
        let all = self.said["retry_after"].as_u64()?;
        Some(all.saturating_sub(self.at.elapsed().as_secs()))
    }

    /// In a title and a sentence, see [`in_words`], or with the time where it is only to wait.
    fn words(&self, maker: &str) -> [String; 2] {
        let [title, says] = in_words(&self.said, maker);
        [title, self.wait().map_or(says, goes_on_in)]
    }

    /// The button that may help, if there is one.
    fn way_on(&self) -> Option<(String, Act)> {
        let (name, act) = match self.said["error"].as_str() {
            _ if signed_out(&self.said) => ("Sign in", Act::SignIn),
            Some("access_denied" | "expired_token") => ("Sign in", Act::SignIn),
            Some("model_not_offered") => ("Choose a model", Act::Choose),
            _ if self.wait().is_some() => return None,
            _ => ("Try again", Act::Again),
        };
        Some((name.into(), act))
    }
}

/// The model, `new` or `change`, and the sizes.
type About = (String, &'static str, [usize; 3]);

struct Estimate {
    about: About,
    asks: Option<Helper>,
    said: Option<Result<Value, Trouble>>,
}

/// What is known about Bonekit AI, for the chats of all characters together.
#[derive(Default)]
pub struct Service {
    asks: Option<Helper>,
    asked: Option<Instant>,
    account: Option<Value>,
    trouble: Option<Trouble>,
    /// Somebody signs in: the program that waits for it, and the code with its page.
    signs_in: Option<(Helper, Option<Value>)>,
    /// The page for credits was opened: by which program, how many there were, and when.
    buys: Option<(Helper, u64, Instant)>,
    /// To be read once after signing in.
    note: Option<String>,
    estimate: Option<Estimate>,
    /// It has shown before. The page of the account stays while its numbers are asked for once more.
    known: bool,
    books: Books,
    /// What earlier runs have cost, as `bonekit-ai` finishes them, until their chats have told it.
    settled: Vec<Value>,
    /// The conversations are being forgotten, and when that was asked for last.
    forgets: Option<Helper>,
    forgot: Option<Instant>,
}

impl Service {
    fn ask(&mut self, program: &Path, ctx: &egui::Context) {
        self.asked = Some(Instant::now());
        self.books.old = true;
        self.asks = Helper::start(program, &["account"], false, ctx).ok();
    }

    fn refresh(&mut self, program: &Path, ctx: &egui::Context) {
        self.refresh_books();
        let over = |t: &&mut Trouble| t.wait() == Some(0);
        let again = self.trouble.as_mut().filter(over);
        if let Some(trouble) = again.filter(|_| self.asks.is_none()) {
            trouble.at = Instant::now();
            self.ask(program, ctx);
        } else if self.asked.is_none() {
            self.ask(program, ctx);
        }
        while let Some(got) = self.asks.as_ref().and_then(Helper::next) {
            match got {
                Got::Message(said) if said["event"] == "settled" => self.settled.push(said),
                Got::Message(said) => self.learn(said),
                Got::Over => self.asks = None,
            }
        }
        while let Some(got) = self.signs_in.as_ref().and_then(|s| s.0.next()) {
            let Got::Message(said) = got else {
                self.signs_in = None;
                break;
            };
            match (said["event"].as_str(), &mut self.signs_in) {
                (Some("code"), Some((_, code))) => *code = Some(said),
                (Some("signed_in"), _) => {
                    self.signs_in = None;
                    self.trouble = None;
                    self.note = said["note"].as_str().map(acp::clean);
                    self.ask(program, ctx);
                }
                (Some("error"), _) => {
                    self.signs_in = None;
                    self.trouble = Some(Trouble::new(said));
                }
                // `waiting` says that the account has no room for another device. There is no sentence for it yet.
                _ => {}
            }
        }
        self.wait_for_credits(program, ctx);
        while let Some(got) = self.forgets.as_ref().and_then(Helper::next) {
            if matches!(got, Got::Over) {
                self.forgets = None;
            }
        }
        if let Some(estimate) = &mut self.estimate {
            while let Some(got) = estimate.asks.as_ref().and_then(Helper::next) {
                match got {
                    Got::Message(said) if said["event"] == "error" => {
                        estimate.said = Some(Err(Trouble::new(said)));
                    }
                    Got::Message(said) => estimate.said = Some(Ok(said)),
                    Got::Over => {
                        estimate.asks = None;
                        let lost = || Err(Trouble::new(json!({ "error": "unreachable" })));
                        estimate.said.get_or_insert_with(lost);
                    }
                }
            }
            if let Some(Err(trouble)) = &estimate.said
                && signed_out(&trouble.said)
            {
                let said = trouble.said.clone();
                self.leave(said);
            }
        }
    }

    /// What was bought in the browser shows here by itself.
    fn wait_for_credits(&mut self, program: &Path, ctx: &egui::Context) {
        let Some((opens, had, since)) = &self.buys else {
            return;
        };
        while opens.next().is_some_and(|got| !matches!(got, Got::Over)) {}
        if self.available().is_none_or(|n| n > *had) || since.elapsed() > SHOPS {
            self.buys = None;
            return;
        }
        let old = self.asked.is_none_or(|t| t.elapsed() >= LOOKS);
        if old && self.asks.is_none() && self.trouble.is_none() && ctx.input(|i| i.focused) {
            self.ask(program, ctx);
        }
        ctx.request_repaint_after(LOOKS);
    }

    fn learn(&mut self, said: Value) {
        self.trouble = None;
        self.known = said["error"] != "not_available";
        if said["event"] == "account" {
            self.account = Some(said);
            return;
        }
        if signed_out(&said) {
            return self.leave(said);
        }
        let trouble = Trouble::new(said);
        if trouble.is("not_available") {
            self.account = None;
        }
        self.trouble = (!trouble.is("not_available")).then_some(trouble);
    }

    fn shown(&self) -> bool {
        let asks = self.known && self.asks.is_some();
        self.account.is_some() || self.trouble.is_some() || self.signs_in.is_some() || asks
    }

    /// While somebody signs in.
    fn signing_in(&self) -> Option<Card> {
        let (_, code) = self.signs_in.as_ref()?;
        let buttons = vec![("Cancel".into(), Act::Cancel)];
        let Some(code) = code else {
            return Some(Card {
                title: "Signing in".into(),
                buttons,
                ..Card::default()
            });
        };
        let text = |name: &str| code[name].as_str().map(acp::clean);
        let page = text("verification_uri_complete").or(text("verification_uri"));
        Some(Card {
            title: "Say yes in your browser".into(),
            says: "Its page shows this code. Only say yes if both are the same.".into(),
            code: Some([
                text("user_code").unwrap_or_default(),
                page.unwrap_or_default(),
            ]),
            buttons,
        })
    }

    /// What is to be read once afterwards.
    fn after_signing_in(&self) -> Option<Card> {
        Some(Card {
            title: "You are signed in".into(),
            says: self.note.clone()?,
            code: None,
            buttons: vec![("Go on".into(), Act::Read)],
        })
    }

    fn models(&self) -> &[Value] {
        let models = self.account.as_ref().and_then(|a| a["models"].as_array());
        models.map_or(&[], |m| m)
    }

    fn available(&self) -> Option<u64> {
        self.account.as_ref()?["credits"]["available"].as_u64()
    }

    /// The page where credits are bought, if `bonekit-ai` knows one.
    fn credits_page(&self) -> Option<String> {
        self.account.as_ref()?["credits_page"]
            .as_str()
            .map(acp::clean)
    }

    /// What this may cost, once it is known. Asks for it if nobody has yet.
    fn estimate(&mut self, program: &Path, about: About, ctx: &egui::Context) -> &Estimate {
        let over = |e: &Estimate| matches!(&e.said, Some(Err(t)) if t.wait() == Some(0));
        self.estimate.take_if(|e| e.about != about || over(e));
        self.estimate.get_or_insert_with(|| {
            let (model, purpose, sizes) = &about;
            let [drawing, character, pictures] = sizes.map(|n| n.to_string());
            let words = [
                "estimate",
                model,
                purpose,
                "--drawing",
                &drawing,
                "--character",
                &character,
                "--pictures",
                &pictures,
            ];
            let (asks, said) = match Helper::start(program, &words, false, ctx) {
                Ok(helper) => (Some(helper), None),
                Err(why) => (None, Some(Err(Trouble::own(why)))),
            };
            Estimate { about, asks, said }
        })
    }
}

fn signed_out(said: &Value) -> bool {
    let names = [
        "signed_out",
        "invalid_token",
        "session_expired",
        "session_revoked",
    ];
    names.iter().any(|n| said["error"] == *n)
}

/// A model that the gateway offers.
pub struct Offer {
    pub id: String,
    pub name: String,
    /// The credits of a run with it, about.
    pub about: Option<u64>,
}

/// What pressing a button of a card does.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    SignIn,
    Cancel,
    Again,
    Own,
    Choose,
    Model(String),
    Read,
    SignOut,
    /// Bonekit AI gets the next message.
    Use,
    /// Opens the page where credits are bought.
    Buy,
    /// Further back in the past runs.
    More,
}

/// What stands between the person and a run.
#[derive(Debug, Default, PartialEq)]
pub struct Card {
    pub title: String,
    pub says: String,
    /// The code of a sign-in, and the address of its page.
    pub code: Option<[String; 2]>,
    pub buttons: Vec<(String, Act)>,
}

/// How things stand before a run.
pub enum Stand {
    /// It can begin: with this model, what it may cost, and where the words go.
    Ready([String; 3]),
    /// That is still being asked.
    Asks,
    Card(Card),
}

#[derive(Clone, Copy, PartialEq)]
enum At {
    /// The agent comes from the network, once: bytes, and of how many.
    Fetches([u64; 2]),
    Begins,
    Goes,
    /// The gateway adds up what it has cost.
    Ends,
}

/// One message that Bonekit AI works on, from the press on the button until its cost is known.
pub struct Run {
    helper: Helper,
    /// Its name at the gateway, once it has begun.
    id: String,
    /// Who the model comes from.
    maker: String,
    at: At,
    about: About,
    cap: u64,
    /// The name of its conversations in the settings, see [`Chat::talks_with`].
    talks: Option<String>,
    /// Goes out once the run has begun.
    message: Message,
    folder: PathBuf,
    since: Instant,
    seconds: u64,
    /// In the words of the protocol: `done`, `stopped` or `failed`.
    result: &'static str,
    /// Why the last call to the model failed, if it did.
    trouble: Option<Trouble>,
    /// What the editor itself has seen go wrong.
    fault: Option<String>,
    closing: bool,
}

impl Run {
    /// The agent has not started yet.
    pub fn waits(&self) -> bool {
        matches!(self.at, At::Fetches(_) | At::Begins)
    }

    pub fn seconds(&self) -> u64 {
        self.since.elapsed().as_secs()
    }

    pub fn stopped(&mut self) {
        self.result = "stopped";
    }

    /// The agent has given its answer. A call that failed right before it says that this was not all.
    pub fn answered(&mut self, stopped: bool) {
        self.result = match (stopped, &self.trouble) {
            (true, _) => "stopped",
            (false, None) => "done",
            (false, Some(_)) => "failed",
        };
    }

    pub fn keep_fault(&mut self, text: String) {
        self.fault.get_or_insert(text);
    }

    /// The name under which its conversation is remembered. None if the person has had all of them forgotten meanwhile.
    pub fn remembers(&self, service: &Service) -> Option<String> {
        let forgotten = service.forgot.is_some_and(|t| t >= self.since);
        self.talks.clone().filter(|_| !forgotten)
    }

    fn finish(&self) {
        // The same as `bonekit check`.
        let check = bonekit_core::compile_folder(&self.folder).is_ok();
        self.helper
            .send(&json!({ "finish": self.result, "check": check }));
    }

    /// The line under it: how it ended, what it has cost and what is left. And whether something went wrong.
    fn in_the_end(&self, said: &Value) -> (String, bool) {
        let charged = said["charged_credits"].as_u64().unwrap_or(0);
        let left = said["credits"]["available"].as_u64().unwrap_or(0);
        let time = time(self.seconds);
        let line = format!("{time} · {} · {} left", credits(charged), number(left));
        match self.result {
            "done" if self.trouble.is_none() => (format!("Done in {line}"), false),
            "stopped" => (format!("Stopped after {line}"), false),
            _ => {
                let [title, says] = match (&self.trouble, &self.fault) {
                    (Some(trouble), _) => in_words(&trouble.said, &self.maker),
                    (None, Some(text)) => {
                        let (title, says) = text.split_once(". ").unwrap_or((text, ""));
                        [title.trim_end_matches('.').into(), says.into()]
                    }
                    (None, None) => [BROKE_OFF.into(), String::new()],
                };
                let cost = match charged {
                    0 => "Nothing was charged".into(),
                    n => format!("{} charged", credits(n)),
                };
                let says = format!("{says} {cost}, {} left.", number(left));
                (format!("{title}. {}", says.trim()), true)
            }
        }
    }

    /// The same as long as the gateway has not said what it has cost, because of `said`.
    fn without_cost(&self, said: &Value) -> String {
        if !signed_out(said) {
            return "What this run has cost is not known yet. Bonekit's server did not answer. It is added up the next time that it does, and what was done is in the files.".into();
        }
        let done = self.result == "done" && self.trouble.is_none();
        let [title, says] = match done {
            true => in_words(said, ""),
            false => [BROKE_OFF.into(), NOBODY.into()],
        };
        format!("{title}. {says}")
    }
}

const BROKE_OFF: &str = "This run has ended before it was done";
const NOBODY: &str = "Nobody is signed in on this computer.";

/// The bytes of the agent that have come, and of how many.
fn fetched(said: &Value) -> [u64; 2] {
    ["bytes", "of"].map(|n| said[n].as_u64().unwrap_or(0))
}

/// 1240 as `1,240`.
pub fn number(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

fn credits(n: u64) -> String {
    match n {
        1 => "1 credit".into(),
        n => format!("{} credits", number(n)),
    }
}

/// Where credits are bought, as people write an address.
fn plain(page: &str) -> &str {
    let page = page.strip_prefix("https://").unwrap_or(page);
    page.trim_end_matches('/')
}

fn goes_on_in(seconds: u64) -> String {
    format!("It goes on in {} by itself.", time(seconds))
}

fn time(seconds: u64) -> String {
    match (seconds / 3600, seconds / 60 % 60, seconds % 60) {
        (0, 0, s) => format!("{s} s"),
        (0, min, s) => format!("{min} min {s} s"),
        (h, min, _) => format!("{h} h {min} min"),
    }
}

/// Who gets the words of a run with this model.
fn goes_to(model: &Value) -> String {
    let all = model["data_goes_to"].as_array().into_iter().flatten();
    let all = all.filter_map(|v| v.as_str().map(acp::clean));
    let all = all.collect::<Vec<_>>().join(" and ").replace('\n', " ");
    match all.is_empty() {
        true => format!("the maker of {}", name_of(model)),
        false => all,
    }
}

fn name_of(model: &Value) -> String {
    let name = model["name"].as_str().or(model["id"].as_str());
    acp::clean(name.unwrap_or_default())
}

/// What went wrong in a title and a sentence. `maker` is who the model comes from.
fn in_words(said: &Value, maker: &str) -> [String; 2] {
    let own = "Your own agent and the editor work as before.";
    let [title, says] = match said["error"].as_str().unwrap_or_default() {
        _ if signed_out(said) => [
            "Sign in to use Bonekit AI",
            "Your own agent needs no account.",
        ],
        "unreachable" | "internal" => ["Bonekit's server does not answer", own],
        "service_off" => ["Bonekit AI is switched off at the moment", own],
        "account_paused" => ["Your Bonekit account is paused", own],
        "too_many_requests" => ["Too many requests", ""],
        "too_many_runs" => [
            "Another run is still going on",
            "Try again when it has ended.",
        ],
        "model_not_offered" => [
            "This model is not on offer any more",
            "Choose another one, or your own agent.",
        ],
        "model_unavailable" => {
            let says = format!("Its maker is {maker}. {own}");
            return ["The model does not answer right now".into(), says];
        }
        "cap_reached" => [
            "The most that this run may cost is reached",
            "What was done until then is in the files.",
        ],
        "access_denied" => ["The sign-in was refused", NOBODY],
        "expired_token" => ["The code is too old", "Sign in again to get a new one."],
        _ => {
            let says = acp::clean(said["error_description"].as_str().unwrap_or_default());
            return ["Bonekit AI cannot go on".into(), says];
        }
    };
    [title.into(), says.into()]
}

/// These words for `bonekit-ai`, and where its agent works: what it may read beside its own home. That is the folder of
/// the character by the name it has here, which can be a link, the tools of Bonekit, and the films of the chat, of
/// which they show more.
fn with_places(words: &[&str], places: [Option<&Path>; 3]) -> Vec<String> {
    let places = places.into_iter().flatten();
    let places = places.flat_map(|p| ["--read".into(), acp::plain(p).display().to_string()]);
    let words = words.iter().map(|w| w.to_string());
    words.chain(places).collect()
}

/// An earlier conversation that is about to be repeated, without a run.
pub struct Reads {
    helper: Helper,
    session: String,
    folder: PathBuf,
    since: Instant,
    /// What has come of an agent that has to be fetched again, in bytes, and of how many.
    fetched: [u64; 2],
}

impl Reads {
    pub fn seconds(&self) -> u64 {
        self.since.elapsed().as_secs()
    }
}

impl Chat {
    /// The name of the conversations with this agent in the settings. Those with Bonekit AI belong to one account, and
    /// where the gateway does not say which one it is, to one sign-in.
    pub(super) fn talks_with(&self, agent: &str) -> Option<String> {
        if agent != SERVICE {
            return Some(agent.into());
        }
        let service = self.service.borrow();
        let word = service.account.as_ref()?["remembered_as"].as_str()?;
        Some(format!("{SERVICE} {word}"))
    }

    /// How many earlier conversations are remembered, without those of somebody else with Bonekit AI.
    pub fn talks_to_go_on_with(&self) -> usize {
        let (ours, now) = (format!("{SERVICE} "), self.talks_with(SERVICE));
        let all = self.settings.talks.iter().map(|t| &t[0]);
        all.filter(|name| !name.starts_with(&ours) || now.as_ref() == Some(name))
            .count()
    }

    /// Forgets all earlier conversations. Those with Bonekit AI are kept by an agent that nobody else can reach, so
    /// `bonekit-ai` removes them there too.
    pub fn forget_talks(&mut self, ctx: &egui::Context) {
        if let Some(agent) = &self.found.service {
            let mut service = self.service.borrow_mut();
            service.forgot = Some(Instant::now());
            service.forgets = Helper::start(&agent.program, &["forget"], true, ctx).ok();
        }
        self.remember(|s| {
            s.talks.clear();
            s.lasts.clear();
        });
    }

    /// First `bonekit-ai` says how the agent is started for it.
    pub(super) fn read_again(&mut self, session: String, folder: &Path, ctx: &egui::Context) {
        let Some(service) = &self.found.service else {
            return;
        };
        let places = [
            Some(folder),
            self.found.bonekit.as_deref(),
            Some(&self.films),
        ];
        let words = with_places(&["agent"], places);
        match Helper::start(&service.program, &words, false, ctx) {
            Ok(helper) => {
                let folder = folder.into();
                self.reads = Some(Reads {
                    helper,
                    session,
                    folder,
                    since: Instant::now(),
                    fetched: [0; 2],
                });
            }
            Err(why) => self.fault(why, None),
        }
    }

    fn refresh_reads(&mut self, ctx: &egui::Context) {
        while let Some((reads, got)) = self.reads.as_mut().and_then(|r| {
            let got = r.helper.next()?;
            Some((r, got))
        }) {
            let said = match got {
                Got::Message(said) if said["event"] == "fetching" => {
                    reads.fetched = fetched(&said);
                    continue;
                }
                Got::Message(said) => said,
                Got::Over => json!({ "error_description": "The program bonekit-ai has ended." }),
            };
            let Some(reads) = self.reads.take() else {
                return;
            };
            match self.agent_of(&said["read"]) {
                Some(agent) => self.wake(agent, &reads.folder, Some((reads.session, true)), ctx),
                None => {
                    let [title, says] = in_words(&said, "");
                    self.fault(format!("{title}. {says}"), None);
                }
            }
        }
    }

    /// Whether Bonekit AI is a choice at all.
    pub fn service_shown(&self) -> bool {
        self.found.service.is_some() && self.service.borrow().shown()
    }

    /// Whether it is the one that gets the next message.
    pub fn uses_service(&self) -> bool {
        self.agent().is_some_and(|a| a.id == SERVICE)
    }

    pub fn signed_out_of_service(&self) -> bool {
        let service = self.service.borrow();
        let known = |t: &Trouble| signed_out(&t.said);
        service.account.is_none() && service.trouble.as_ref().is_none_or(known)
    }

    /// What there is to do or to read while somebody signs in.
    pub fn sign_in_card(&self) -> Option<Card> {
        let service = self.service.borrow();
        service.signing_in().or(service.after_signing_in())
    }

    /// How things stand with it in one line, whether something is wrong, and the button that leads on.
    pub fn service_in_a_line(&self) -> (String, bool, Option<(String, Act)>) {
        let service = self.service.borrow();
        let wrong = service.trouble.as_ref();
        if let Some(trouble) = wrong.filter(|t| !signed_out(&t.said)) {
            let [title, _] = trouble.words("");
            return (title, true, trouble.way_on());
        }
        let Some(left) = service.available() else {
            if service.asks.is_some() && !self.signed_out_of_service() {
                return ("Being asked for".into(), false, None);
            }
            let says = "Needs an account and credits. Nothing to install.";
            return (says.into(), false, Some(("Sign in".into(), Act::SignIn)));
        };
        let page = service.credits_page().filter(|_| left == 0);
        if let Some(page) = page {
            let says = format!("0 credits left. Get more on {}.", plain(&page));
            return (says, false, Some(("Buy credits".into(), Act::Buy)));
        }
        let says = format!("{} left", credits(left));
        let button = (!self.uses_service()).then(|| ("Use".into(), Act::Use));
        (says, false, button)
    }

    /// The models on offer, with what a new character or a change costs.
    pub fn offers(&self, new: bool) -> Vec<Offer> {
        let service = self.service.borrow();
        let purpose = if new { "new" } else { "change" };
        let offers = service.models().iter().map(|m| Offer {
            id: m["id"].as_str().unwrap_or_default().into(),
            name: name_of(m),
            about: m["about_credits"][purpose].as_u64(),
        });
        offers.collect()
    }

    pub fn credits_left(&self) -> Option<String> {
        let left = self.service.borrow().available()?;
        Some(format!("{} left", credits(left)))
    }

    /// The model that the person has chosen, or the only one.
    fn offered(&self) -> Option<Value> {
        let service = self.service.borrow();
        let models = service.models();
        let wanted = self.settings.models.get(SERVICE);
        let chosen = models
            .iter()
            .find(|m| m["id"].as_str() == wanted.map(|w| &w[..]));
        chosen
            .or(models.first().filter(|_| models.len() == 1))
            .cloned()
    }

    pub fn chosen_offer(&self) -> Option<Offer> {
        let id = self.offered()?["id"].as_str()?.to_string();
        self.offers(false).into_iter().find(|o| o.id == id)
    }

    pub fn choose_offer(&mut self, id: &str) {
        self.remember(|s| drop(s.models.insert(SERVICE.into(), id.into())));
        self.choose(SERVICE);
    }

    /// The numbers are asked for again when somebody looks at them and they are old.
    pub fn look_at_service(&self, ctx: &egui::Context) {
        let mut service = self.service.borrow_mut();
        let old = service.asked.is_some_and(|t| t.elapsed() > OLD);
        if let Some(agent) = &self.found.service
            && service.shown()
            && service.asks.is_none()
            && old
        {
            service.ask(&agent.program, ctx);
        }
    }

    /// The name of the choice to talk to a model, for what the person has read about it. Another model or another place
    /// for the words is something new to read.
    pub(super) fn service_told(&self) -> String {
        let model = self.offered().unwrap_or_default();
        let id = model["id"].as_str().unwrap_or_default();
        format!("{SERVICE} {id} {}", goes_to(&model)).replace(['\n', '\t'], " ")
    }

    pub fn service_notice(&self) -> [String; 2] {
        let model = self.offered().unwrap_or_default();
        [
            format!("This goes to {} through Bonekit", goes_to(&model)),
            "Your words, your pictures, the moments cut from your films, and the files of this character. Bonekit's \
             server passes them on and does not store them. It does store facts about each run, such as when it was, \
             its model, its size and its cost. The full list is on bonekit.com/bonekit-ai/privacy. A picture of somebody \
             else's character is somebody else's.\n\nThe agent works in the folder of this character, and the editor \
             refuses what leads out of it. It has no shell and opens no page."
                .into(),
        ]
    }

    /// Whether the next message makes a character, which costs something else than a change.
    pub fn makes_new(&self, document: Option<&Document>) -> bool {
        self.makes || document.is_none()
    }

    fn about(&self, document: Option<&Document>, pictures: usize) -> Option<About> {
        let id = self.offered()?["id"].as_str()?.to_string();
        Some(match document.filter(|_| !self.makes) {
            None => (id, "new", [0, 0, pictures]),
            Some(d) => {
                let [drawing, data] = [&d.drawing, &d.text].map(|t| t.len().div_ceil(STEP) * STEP);
                (id, "change", [drawing, data, pictures])
            }
        })
    }

    /// How things stand before the next message. None if it does not go to Bonekit AI, or while it is at work.
    pub fn stand(&self, document: Option<&Document>, ctx: &egui::Context) -> Option<Stand> {
        if !self.uses_service() || self.run.is_some() {
            return None;
        }
        let pictures = self.attached.len() + usize::from(self.film.is_some());
        self.stand_with(document, pictures, ctx)
    }

    fn stand_with(
        &self,
        document: Option<&Document>,
        pictures: usize,
        ctx: &egui::Context,
    ) -> Option<Stand> {
        let program = &self.found.service.as_ref()?.program;
        let model = self.offered();
        let about = self.about(document, pictures);
        let service = &mut *self.service.borrow_mut();
        let card = |title: &str, says: &str, buttons: &[(&str, Act)]| {
            let buttons = buttons.iter().map(|(n, a)| (n.to_string(), a.clone()));
            Some(Stand::Card(Card {
                title: title.into(),
                says: says.into(),
                code: None,
                buttons: buttons.collect(),
            }))
        };
        let own = match self.found.agents.is_empty() {
            true => ("Set up my own agent", Act::Own),
            false => ("Use my own agent", Act::Own),
        };
        if let Some(card) = service.signing_in().or(service.after_signing_in()) {
            return Some(Stand::Card(card));
        }
        if service.account.is_none() && service.trouble.is_none() && service.asks.is_some() {
            return Some(Stand::Asks);
        }
        let maker = model.as_ref().map(goes_to).unwrap_or_default();
        let fault = |trouble: &Trouble| {
            let [title, says] = trouble.words(&maker);
            if trouble.wait().is_some() {
                ctx.request_repaint_after(Duration::from_millis(500));
            }
            let own = (own.0.to_string(), own.1.clone());
            Some(Stand::Card(Card {
                title,
                says,
                code: None,
                buttons: trouble.way_on().into_iter().chain([own]).collect(),
            }))
        };
        // Numbers that are asked for again need not be shown as wrong before the answer.
        let known = service.asks.is_some() && service.account.is_some();
        if let Some(trouble) = service.trouble.as_ref().filter(|_| !known) {
            return fault(trouble);
        }
        let available = service.available().unwrap_or(0);
        let page = service.credits_page();
        let Some(about) = about else {
            if let Some(page) = page.filter(|_| available == 0) {
                let says = format!("They are bought on {}.", plain(&page));
                let title = "You have no credits";
                return card(title, &says, &[own, ("Buy credits", Act::Buy)]);
            }
            let says = "The list says about what each one costs.";
            return card(
                "Choose a model",
                says,
                &[("Choose a model", Act::Choose), own],
            );
        };
        let estimate = match &service.estimate(program, about.clone(), ctx).said {
            None => return Some(Stand::Asks),
            Some(Err(trouble)) => return fault(trouble),
            Some(Ok(said)) => said.clone(),
        };
        let of = |name: &str| estimate[name].as_u64().unwrap_or(0);
        let [low, high, cap] = ["low_credits", "high_credits", "cap_credits"].map(of);
        if cap > available {
            let title = format!("This needs up to {}", credits(cap));
            let mut says = format!("You have {}.", number(available));
            let mut buttons = vec![own];
            // Another one that costs less, with its price, and never by itself.
            let costs = |m: &Value| m["about_credits"][about.1].as_u64();
            let now = model.as_ref().and_then(costs);
            let less = service.models().iter().filter(|m| costs(m) < now);
            let less = less.filter(|m| costs(m).is_some_and(|c| c <= available));
            let name = less.max_by_key(|m| costs(m)).map(|m| {
                let price = number(costs(m).unwrap_or(0));
                let id = m["id"].as_str().unwrap_or_default();
                (format!("Use {}, about {price}", name_of(m)), id.to_string())
            });
            if let Some((name, id)) = &name {
                buttons.push((name, Act::Model(id.clone())));
            }
            if let Some(page) = page {
                says += &format!(" Credits are bought on {}.", plain(&page));
                buttons.push(("Buy credits", Act::Buy));
            }
            return card(&title, &says, &buttons);
        }
        let about = match low == high {
            true => format!("About {}", credits(high)),
            false => format!("About {} to {}", number(low), credits(high)),
        };
        Some(Stand::Ready([
            model.as_ref().map(name_of).unwrap_or_default(),
            format!("{about}, never more than {}", number(cap)),
            format!("Goes to {maker} through Bonekit"),
        ]))
    }

    /// Does what a button of a card says.
    pub fn act(&mut self, act: Act, ctx: &egui::Context) {
        let Some(program) = self.found.service.as_ref().map(|a| a.program.clone()) else {
            return;
        };
        let mut service = self.service.borrow_mut();
        match act {
            Act::SignIn => {
                service.trouble = None;
                service.books.parted();
                match Helper::start(&program, &["sign-in"], false, ctx) {
                    Ok(helper) => service.signs_in = Some((helper, None)),
                    Err(why) => service.trouble = Some(Trouble::own(why)),
                }
            }
            Act::Cancel => {
                service.signs_in = None;
                service.ask(&program, ctx);
            }
            Act::Buy => {
                let had = service.available().unwrap_or(0);
                match Helper::start(&program, &["buy"], true, ctx) {
                    Ok(helper) => service.buys = Some((helper, had, Instant::now())),
                    Err(why) => service.trouble = Some(Trouble::own(why)),
                }
            }
            Act::Use => {
                drop(service);
                self.choose(SERVICE);
            }
            Act::Again => {
                service.estimate = None;
                service.ask(&program, ctx);
            }
            Act::Read => service.note = None,
            Act::SignOut => service.books.sign_out(&program, ctx),
            Act::More => service.books.go_on(&program, ctx),
            Act::Own => {
                drop(service);
                let own: Vec<String> = self.found.agents.iter().map(|a| a.id.clone()).collect();
                match &own[..] {
                    [] => self.wants_settings = true,
                    [one] => self.choose(one),
                    _ => self.menu = true,
                }
            }
            Act::Choose => self.menu = true,
            Act::Model(id) => {
                drop(service);
                self.choose_offer(&id);
            }
        }
    }

    /// The most that this message may cost, if a run can begin.
    pub(super) fn cap(
        &self,
        document: &Document,
        pictures: usize,
        ctx: &egui::Context,
    ) -> Option<u64> {
        if self.run.is_some() {
            return None;
        }
        let stand = self.stand_with(Some(document), pictures, ctx);
        let Some(Stand::Ready(_)) = stand else {
            return None;
        };
        let service = self.service.borrow();
        let said = service.estimate.as_ref()?.said.as_ref()?.as_ref().ok()?;
        said["cap_credits"].as_u64()
    }

    /// First the agent has to be here, which `bonekit-ai` brings the first time.
    pub(super) fn begin_run(
        &mut self,
        message: Message,
        cap: u64,
        document: &Document,
        ctx: &egui::Context,
    ) {
        let pictures = message.pictures.len();
        let about = self.about(Some(document), pictures);
        let Some((service, about)) = self.found.service.as_ref().zip(about) else {
            return;
        };
        let talks = self.talks_with(SERVICE);
        let maker = self.offered().as_ref().map(goes_to).unwrap_or_default();
        match Helper::start(&service.program, &["agent"], false, ctx) {
            Ok(helper) => {
                self.run = Some(Run {
                    talks,
                    helper,
                    id: String::new(),
                    maker,
                    at: At::Fetches([0; 2]),
                    about,
                    cap,
                    message,
                    folder: document.path.clone(),
                    since: Instant::now(),
                    seconds: 0,
                    result: "failed",
                    trouble: None,
                    fault: None,
                    closing: false,
                });
            }
            Err(why) => self.fault(why, None),
        }
    }

    /// What the run is at, where the chat says more than that somebody is at work.
    pub fn run_in_words(&self) -> Option<String> {
        let mb = |bytes: u64| bytes / 1_000_000;
        let fetches = |[bytes, of]: [u64; 2]| {
            format!("The agent is fetched once, {} of {} MB", mb(bytes), mb(of))
        };
        if let Some(reads) = &self.reads {
            return (!reads.fetched.contains(&0)).then(|| fetches(reads.fetched));
        }
        let run = self.run.as_ref()?;
        Some(match run.at {
            At::Fetches(all) if !all.contains(&0) => fetches(all),
            At::Fetches(_) | At::Begins => "Bonekit AI begins".into(),
            At::Ends => "The credits are added up".into(),
            At::Goes => {
                let trouble = run.trouble.as_ref()?;
                match (trouble.wait(), trouble.is("unreachable")) {
                    (Some(0), _) => return None,
                    (Some(seconds), _) => {
                        format!("Too many requests, it goes on in {}", time(seconds))
                    }
                    (None, true) => "Bonekit's server does not answer, it tries again".into(),
                    (None, false) => return None,
                }
            }
        })
    }

    /// The seconds since the cost of the last run is being asked for.
    pub fn adds_up(&self) -> Option<u64> {
        let run = self.run.as_ref().filter(|r| r.at == At::Ends)?;
        Some(run.seconds().saturating_sub(run.seconds))
    }

    /// Takes everything that `bonekit-ai` has said.
    pub(super) fn refresh_service(&mut self, ctx: &egui::Context) {
        if let Some(agent) = &self.found.service {
            self.service.borrow_mut().refresh(&agent.program, ctx);
        }
        self.refresh_reads(ctx);
        while let Some(got) = self.run.as_ref().and_then(|r| r.helper.next()) {
            match got {
                Got::Message(said) => self.run_says(said, ctx),
                Got::Over => self.run_is_over(&Value::Null),
            }
        }
        self.tell_what_was_owed();
        // Whatever has ended the agent ends the run too, and its credits are free again.
        if let Some(run) = self.run.as_mut().filter(|r| r.at == At::Goes)
            && self.talk.is_none()
        {
            run.at = At::Ends;
            run.seconds = run.seconds();
            run.finish();
        }
    }

    fn run_says(&mut self, said: Value, ctx: &egui::Context) {
        let Some(run) = &mut self.run else { return };
        match (said["event"].as_str().unwrap_or_default(), run.at) {
            ("fetching", _) => {
                run.at = At::Fetches(fetched(&said));
            }
            ("agent", _) => {
                let Some(service) = &self.found.service else {
                    return;
                };
                let (model, purpose, _) = &run.about;
                let cap = run.cap.to_string();
                let bonekit = self.found.bonekit.as_deref();
                let places = [Some(run.folder.as_path()), bonekit, Some(&self.films)];
                let words = with_places(&["run", model, purpose, "--cap", &cap], places);
                match Helper::start(&service.program, &words, true, ctx) {
                    Ok(helper) => (run.helper, run.at) = (helper, At::Begins),
                    Err(why) => self.refused(Trouble::own(why), ctx),
                }
            }
            ("settled", _) => self.service.borrow_mut().settled.push(said),
            ("ready", _) => {
                run.id = said["run_id"].as_str().unwrap_or_default().into();
                self.run_begins(&said["agent"], ctx);
            }
            // Of two programs, the agent may be heard first.
            ("call", At::Ends) if said["error"].is_string() => {
                run.trouble = Some(Trouble::new(said));
            }
            ("call", At::Goes) => {
                let failed = said["error"].is_string();
                let closing = said["closing"] == true && !run.closing;
                run.closing |= closing;
                run.trouble = failed.then(|| Trouble::new(said));
                if run.trouble.as_ref().is_some_and(|t| t.is("cap_reached")) {
                    self.finish(None);
                } else if closing {
                    self.close_the_work();
                }
            }
            ("finished", _) => {
                let (text, bad) = run.in_the_end(&said);
                self.run = None;
                match bad {
                    true => self.fault(text, None),
                    false => self.note(text),
                }
                self.ask_again(ctx);
            }
            ("error", At::Ends) => self.run_is_over(&said),
            ("error", At::Fetches(_) | At::Begins) => self.refused(Trouble::new(said), ctx),
            _ => {}
        }
    }

    fn ask_again(&mut self, ctx: &egui::Context) {
        let mut service = self.service.borrow_mut();
        service.estimate = None;
        if let Some(agent) = &self.found.service {
            service.ask(&agent.program, ctx);
        }
    }

    /// The run did not begin. The message goes back into the field, and a card says why.
    fn refused(&mut self, trouble: Trouble, ctx: &egui::Context) {
        self.message_back();
        let old = trouble.is("not_enough_credits") || trouble.is("model_not_offered");
        let mut service = self.service.borrow_mut();
        match signed_out(&trouble.said) {
            true => service.leave(trouble.said),
            false => service.trouble = Some(trouble),
        }
        drop(service);
        if old {
            self.ask_again(ctx);
        }
    }

    fn message_back(&mut self) {
        if let Some(run) = self.run.take() {
            let mine = |i: &Item| matches!(i, Item::Person(m) if m.text == run.message.text);
            if let Some(at) = self.items.iter().rposition(mine) {
                self.items.remove(at);
            }
            self.give_back(run.message);
        }
    }

    /// The agent with the environment that `bonekit-ai` has set down and nothing else.
    fn agent_of(&self, how: &Value) -> Option<Agent> {
        let program = how["program"].as_str()?.into();
        let words = how["arguments"].as_array().into_iter().flatten();
        let all = how["environment"].as_object().into_iter().flatten();
        let all = all.filter_map(|(name, v)| Some((name.clone(), v.as_str()?.to_string())));
        Some(Agent {
            program,
            arguments: words.filter_map(|w| Some(w.as_str()?.into())).collect(),
            environment: Some(all.collect()),
            ..self.found.service.clone()?
        })
    }

    /// Starts the agent for the message of this run.
    fn run_begins(&mut self, how: &Value, ctx: &egui::Context) {
        let Some(agent) = self.agent_of(how) else {
            let why = "The agent for it is not on this computer.";
            return self.refused(Trouble::own(why.into()), ctx);
        };
        let Some(run) = &mut self.run else { return };
        run.at = At::Goes;
        self.makes = false;
        let (message, folder) = (run.message.clone(), run.folder.clone());
        let files = super::read_files(&folder).unwrap_or_default();
        // The one in view may have been forgotten, or belong to somebody who has signed out.
        let plain = acp::plain(&folder).display().to_string();
        let before = self.broken_off.take();
        let known = run.talks.as_ref().and_then(|name| {
            let shared = self.shared.borrow();
            shared.talk(name, &plain).map(String::from)
        });
        let again = before.clone().filter(|_| known == before);
        if before != again {
            self.note(format!(
                "{} starts anew and does not know what was said before.",
                agent.name
            ));
        }
        match self.start(agent, &folder, ctx) {
            Ok(talk) => {
                let again = again.map(|t| (t, false));
                self.talk = Some(Talk {
                    again,
                    before: files.clone(),
                    now: files,
                    waits: Some(message),
                    recap: self.recap.take(),
                    ..talk
                });
            }
            Err(why) => self.fault(why, None),
        }
    }

    /// Whether the gateway lets this run do nothing more.
    pub(super) fn run_is_stuck(&self) -> bool {
        self.run.as_ref().is_some_and(|r| r.trouble.is_some())
    }

    /// The gateway keeps what is left for a few short calls, so the agent is asked to close its work with them.
    fn close_the_work(&mut self) {
        let Some(talk) = self
            .talk
            .as_mut()
            .filter(|t| t.steers && t.phase == Phase::Works)
        else {
            return;
        };
        let prompt = json!([{ "type": "text", "text": CLOSE }]);
        let params = json!({ "sessionId": talk.session, "prompt": prompt });
        talk.call(Asked::Steer, "_session/steering", params);
        self.note(
            "The most that this run may cost is almost reached. The agent is asked to finish now.",
        );
    }

    /// `bonekit-ai` has ended, or cannot say what the run has cost, because of `said`.
    fn run_is_over(&mut self, said: &Value) {
        let Some(run) = &self.run else { return };
        if run.waits() {
            self.message_back();
            let why = "The program bonekit-ai has ended.".into();
            self.service.borrow_mut().trouble = Some(Trouble::own(why));
            return;
        }
        if self.busy() {
            self.finish(None);
        }
        let Some(mut run) = self.run.take() else {
            return;
        };
        self.items.push(Item::Note {
            text: run.without_cost(said),
            line: None,
            bad: true,
            run: Some(run.id.clone()),
        });
        if signed_out(said) {
            // Somebody has signed in again by the time that it is finished.
            run.trouble.take_if(|t| signed_out(&t.said));
            self.service.borrow_mut().leave(said.clone());
        }
        self.owed.push(run);
    }

    /// Puts what a run has cost where it was not known.
    fn tell_what_was_owed(&mut self) {
        let settled = &mut self.service.borrow_mut().settled;
        let items = &mut self.items;
        self.owed.retain(|owed| {
            let Some(at) = settled.iter().position(|s| s["run_id"] == owed.id) else {
                return true;
            };
            let said = settled.swap_remove(at);
            for item in &mut *items {
                if let Item::Note { text, bad, run, .. } = item
                    && run.as_ref() == Some(&owed.id)
                {
                    (*text, *bad) = owed.in_the_end(&said);
                    *run = None;
                }
            }
            false
        });
    }

    /// The person stops a run whose agent has not started yet.
    pub(super) fn stop_waiting(&mut self) -> bool {
        let Some(run) = self.run.as_mut().filter(|r| r.waits()) else {
            return false;
        };
        run.stopped();
        run.finish();
        self.message_back();
        true
    }

    /// Nobody waits any more for what a run has cost. `bonekit-ai` settles it all the same.
    pub(super) fn leave_run(&mut self) {
        let Some(mut run) = self.run.take() else {
            return;
        };
        if run.at != At::Ends {
            run.stopped();
            run.finish();
        }
        // What was asked meanwhile is old.
        let mut service = self.service.borrow_mut();
        service.estimate = None;
        service.asked = service.asked.map(|t| t.checked_sub(OLD).unwrap_or(t));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_numbers_and_times_as_people_do() {
        let all = [0, 7, 120, 1240, 1_000_000].map(number);
        assert_eq!(all, ["0", "7", "120", "1,240", "1,000,000"]);
        assert_eq!([credits(1), credits(0)], ["1 credit", "0 credits"]);
        let times = [42, 364, 3599, 3600, 19988].map(time);
        let all = [
            "42 s",
            "6 min 4 s",
            "59 min 59 s",
            "1 h 0 min",
            "5 h 33 min",
        ];
        assert_eq!(times, all);
    }

    /// Every error of docs/ai-protocol.md that a person can meet has words of its own, and an unknown one says what the
    /// gateway says.
    #[test]
    fn says_what_went_wrong() {
        for name in [
            "invalid_token",
            "session_expired",
            "session_revoked",
            "cap_reached",
            "account_paused",
            "too_many_runs",
            "too_many_requests",
            "internal",
            "model_unavailable",
            "model_not_offered",
            "service_off",
            "unreachable",
        ] {
            let [title, _] = in_words(&json!({ "error": name }), "Nobody");
            assert_ne!(title, "Bonekit AI cannot go on", "{name}");
        }
        let said = json!({ "error": "new", "error_description": "Something new." });
        assert_eq!(in_words(&said, "")[1], "Something new.");
    }

    #[test]
    fn names_who_gets_the_words() {
        let model = json!({ "name": "Fake", "data_goes_to": ["A (country)", "B"] });
        assert_eq!(goes_to(&model), "A (country) and B");
        assert_eq!(goes_to(&json!({ "name": "Fake" })), "the maker of Fake");
    }
}
