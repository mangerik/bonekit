//! The Agent Client Protocol, version 1: one JSON message per line on stdin and stdout of the agent. Written by hand,
//! because only a few messages are needed, see docs/agent-chat-design.md. `tests/acp.sh` holds it against the official
//! library.
//!
//! This is the only file in which anything of Bonekit starts another program: the agent that the person has chosen, and
//! `bonekit` itself, which cuts films.

#![expect(
    clippy::disallowed_types,
    reason = "a chat with an agent has to start the agent"
)]

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use eframe::egui;
use serde_json::{Map, Value, json};

use crate::agents::Agent;

/// How long an agent may take to end by itself.
const PATIENCE: Duration = Duration::from_millis(1500);
/// Kept of what an agent writes beside the protocol, to say why it ended.
const LAST_WORDS: usize = 4000;
/// How long its end waits for what it still says beside the protocol. Something that it has started may keep that open.
const LAST_BREATH: Duration = Duration::from_secs(1);

/// What comes from the agent.
pub enum Got {
    Message(Value),
    /// It has ended, or closed its mouth.
    Over,
}

/// An agent that runs, and the lines between it and the editor.
pub struct Wire {
    child: Option<Child>,
    out: Option<Sender<String>>,
    inbox: Receiver<Got>,
    said: Arc<Mutex<Vec<u8>>>,
}

impl Wire {
    /// `path` is the search path that the agent gets, `commands` whether it may ask to run one.
    pub fn start(
        agent: &Agent,
        folder: &Path,
        path: OsString,
        commands: bool,
        ctx: &egui::Context,
    ) -> Result<Wire, String> {
        let mut command = Command::new(&agent.program);
        command
            .args(&agent.arguments)
            .current_dir(folder)
            .env("PATH", path)
            .envs(rules(&agent.program, folder, commands))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // With everything that it starts it is one group, so that it can be ended with all of them.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, NO_WINDOW);
        let failed = |e| format!("{} cannot be started: {e}", agent.program.display());
        let mut child = command.spawn().map_err(failed)?;
        let (input, output) = (child.stdin.take(), child.stdout.take());
        let errors = child.stderr.take();
        let (out, lines) = channel::<String>();
        std::thread::spawn(move || {
            let mut input = input.expect("it was asked for");
            for line in lines {
                let sent = input
                    .write_all(line.as_bytes())
                    .and_then(|()| input.flush());
                if sent.is_err() {
                    return;
                }
            }
        });
        let (post, inbox) = channel();
        let (silent, silence) = channel::<()>();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let output = BufReader::new(output.expect("it was asked for"));
            for line in output.split(b'\n').map_while(Result::ok) {
                // What is no message is none of ours: some agents greet on stdout.
                if let Ok(message @ Value::Object(_)) = serde_json::from_slice(&line) {
                    if post.send(Got::Message(message)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            }
            // Why it ended comes another way, and may come a little later.
            let _ = silence.recv_timeout(LAST_BREATH);
            let _ = post.send(Got::Over);
            ctx.request_repaint();
        });
        let said = Arc::new(Mutex::new(vec![]));
        let keep = said.clone();
        std::thread::spawn(move || {
            let (mut errors, mut some) = (errors.expect("it was asked for"), [0; 1024]);
            while let Ok(n @ 1..) = errors.read(&mut some) {
                let mut keep = keep.lock().expect("nobody fails while holding it");
                keep.extend(&some[..n]);
                let old = keep.len().saturating_sub(LAST_WORDS);
                keep.drain(..old);
            }
            drop(silent);
        });
        Ok(Wire {
            child: Some(child),
            out: Some(out),
            inbox,
            said,
        })
    }

    pub fn send(&self, mut message: Value) {
        message["jsonrpc"] = "2.0".into();
        if let Some(out) = &self.out {
            // When it has ended, the inbox says so.
            let _ = out.send(format!("{message}\n"));
        }
    }

    pub fn next(&self) -> Option<Got> {
        self.inbox.try_recv().ok()
    }

    /// The last line of what it wrote beside the protocol. Without addresses of mail: an agent may name its account.
    pub fn last_words(&self) -> String {
        let said = self.said.lock().expect("nobody fails while holding it");
        let text = String::from_utf8_lossy(&said);
        let last = text.lines().rev().find(|l| !l.trim().is_empty());
        let last = clean(last.unwrap_or_default());
        let words = last
            .split_whitespace()
            .map(|w| if is_mail(w) { "..." } else { w });
        let line = words.collect::<Vec<_>>().join(" ");
        line.chars().take(300).collect()
    }
}

/// Agents that were told to end and may still be there.
static ENDS: Mutex<Vec<JoinHandle<()>>> = Mutex::new(vec![]);

/// Before the editor itself ends, because no agent may outlive it.
pub fn wait_for_ends() {
    let ends = std::mem::take(&mut *ENDS.lock().expect("nobody fails while holding it"));
    for end in ends {
        let _ = end.join();
    }
}

impl Drop for Wire {
    /// Ends the agent, without waiting for it.
    fn drop(&mut self) {
        // The end of its input is how an agent hears goodbye.
        self.out = None;
        let Some(child) = self.child.take() else {
            return;
        };
        let mut ends = ENDS.lock().expect("nobody fails while holding it");
        ends.retain(|e| !e.is_finished());
        ends.push(std::thread::spawn(move || end(child)));
    }
}

/// CREATE_NO_WINDOW: no console flashes up.
#[cfg(windows)]
const NO_WINDOW: u32 = 0x0800_0000;

fn end(mut child: Child) {
    let start = Instant::now();
    let mut gone = false;
    while !gone && start.elapsed() < PATIENCE {
        gone = !matches!(child.try_wait(), Ok(None));
        std::thread::sleep(Duration::from_millis(10));
    }
    // Also when it is gone itself: what it has started may still be there.
    #[cfg(unix)]
    let mut stop = {
        let mut stop = Command::new("/bin/kill");
        stop.args(["-KILL", "--", &format!("-{}", child.id())]);
        stop
    };
    #[cfg(windows)]
    let mut stop = {
        let mut stop = Command::new("taskkill");
        stop.args(["/T", "/F", "/PID", &child.id().to_string()]);
        std::os::windows::process::CommandExt::creation_flags(&mut stop, NO_WINDOW);
        stop
    };
    let _ = stop
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = child.kill();
    let _ = child.wait();
}

/// What `bonekit` says to these words, or why it cannot.
pub fn ask_bonekit(bonekit: &Path, words: &[String]) -> Result<String, String> {
    let mut command = Command::new(bonekit);
    command.args(words).stdin(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, NO_WINDOW);
    let said = command
        .output()
        .map_err(|e| format!("{} cannot be started: {e}", bonekit.display()))?;
    let text = |bytes: &[u8]| clean(&String::from_utf8_lossy(bytes));
    match said.status.success() {
        true => Ok(text(&said.stdout)),
        false => Err(text(&said.stderr)),
    }
}

fn text_of(value: &Value, name: &str) -> Option<String> {
    value.get(name)?.as_str().map(clean)
}

fn is_mail(word: &str) -> bool {
    let fits = |c: char| c.is_alphanumeric() || "._%+-".contains(c);
    word.split_once('@')
        .is_some_and(|(name, rest)| name.ends_with(fits) && rest.contains('.'))
}

/// Without signs that nobody can see: they could make a path or a command look like another one.
pub fn clean(text: &str) -> String {
    clean_words(text).replace(['\u{200c}', '\u{200d}'], "")
}

/// The same for what is only read. It keeps the two signs that join letters and emoji, or 👩‍🚀 would be two pictures.
pub fn clean_words(text: &str) -> String {
    let hidden = |c: char| {
        c.is_control() && c != '\n' && c != '\t'
            || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
    };
    text.chars().filter(|c| !hidden(*c)).collect()
}

/// A path as other programs read it: Windows writes `\\?\` before one that was looked up.
pub fn plain(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if cfg!(windows) && !rest.starts_with("UNC") => rest.into(),
        _ => path.into(),
    }
}

/// How the protocol writes pictures.
pub fn base64(bytes: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for part in bytes.chunks(3) {
        let all = part.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - part.len()));
        for i in 0..4 {
            let sign = SIGNS[(all >> (18 - 6 * i) & 63) as usize] as char;
            out.push(if i <= part.len() { sign } else { '=' });
        }
    }
    out
}

pub fn hello() -> Value {
    json!({
        "protocolVersion": 1,
        // It offers neither files nor a terminal: the agent has its own, and the editor sees what changes on the disk.
        "clientCapabilities": { "fs": { "readTextFile": false, "writeTextFile": false }, "terminal": false },
        "clientInfo": { "name": "bonekit-editor", "title": "Bonekit", "version": env!("CARGO_PKG_VERSION") },
    })
}

/// What makes an agent ask that would not do so by itself. It counts for this one start, and more than any settings of
/// the person.
///
/// opencode allows itself everything, commands too, has no mode that asks, and believes an `opencode.json` in the folder
/// of a character.
///
/// Codex runs commands that only read without a question in every mode, so it gets no shell. Its adapter trusts the folder
/// by itself, and then believes a `.codex/config.toml` in it, which can start programs, and an `AGENTS.md`. The other
/// tools that are switched off would reach the web, pictures outside the folder, or other accounts and programs of the
/// person, and nobody is asked about them either. `image_generation` too: it sends any picture on the disk by its path.
/// The helpers that Codex starts get a copy of all this.
fn rules(program: &Path, folder: &Path, commands: bool) -> Vec<(&'static str, String)> {
    let own = |name: &str| {
        let own = std::env::var(name).unwrap_or_default();
        serde_json::from_str::<Map<String, Value>>(&own).unwrap_or_default()
    };
    match program.file_stem().and_then(|name| name.to_str()) {
        Some("opencode") => {
            let mut all = own("OPENCODE_CONFIG_CONTENT");
            let permission = json!({
                "bash": if commands { "ask" } else { "deny" },
                "edit": "ask", "external_directory": "ask", "webfetch": "ask", "websearch": "ask",
            });
            all.insert("permission".into(), permission);
            vec![
                ("OPENCODE_CONFIG_CONTENT", Value::from(all).to_string()),
                ("OPENCODE_DISABLE_PROJECT_CONFIG", "1".into()),
            ]
        }
        Some("codex-acp") => {
            let mut all = own("CODEX_CONFIG");
            // Codex looks for the real path of the folder first.
            let real = folder.canonicalize().unwrap_or_else(|_| folder.into());
            let real = plain(&real).to_string_lossy().into_owned();
            let off = [
                "shell_tool",
                "view_image",
                "image_generation",
                "apps",
                "plugins",
            ];
            let mut add = |table: &str, new: Map<String, Value>| {
                let table = all.entry(table).or_insert_with(|| json!({}));
                match table {
                    Value::Object(old) => old.extend(new),
                    _ => *table = new.into(),
                }
            };
            add(
                "features",
                off.map(|f| (f.into(), false.into())).into_iter().collect(),
            );
            let untrusted = json!({ "trust_level": "untrusted" });
            add("projects", [(real, untrusted)].into_iter().collect());
            all.insert("web_search".into(), "disabled".into());
            vec![("CODEX_CONFIG", Value::from(all).to_string())]
        }
        _ => vec![],
    }
}

/// Whether it asks about every command when it has a shell. Codex does so only for those that write or use the network.
pub fn asks_about_commands(program: &Path) -> bool {
    program.file_stem().is_none_or(|name| name != "codex-acp")
}

/// What the agent hears before the first message.
pub fn intro(commands: bool) -> String {
    let shell = match commands {
        true => "The person is asked about every command, so use one only if nothing else does it.",
        false => {
            "You have no shell here, every command is refused; your own file tools and the tools of bonekit are enough."
        }
    };
    format!(
        "You are talking with a person inside the Bonekit editor, a program that shows one character and loads its files \
         again whenever they change. The person sees every change at once, so answer in one to three short sentences, in \
         the language of the person, and do not describe files. Work only in this folder, which holds drawing.svg and \
         character.toml of the character; call the tools of bonekit with the folder \".\". {shell} A line in [brackets] \
         at the end of a message comes from the editor and says what the person has in view and in hand."
    )
}

/// The folder, the tools of Bonekit for it, and the words before the first message if the agent has a place for them.
/// `films` is where the films of this conversation are put, of which its tools may show more.
pub fn session(
    folder: &Path,
    bonekit: &Path,
    films: &Path,
    intro: Option<&str>,
    commands: bool,
) -> Value {
    let folder = plain(folder);
    let mut out = json!({
        "cwd": folder,
        "mcpServers": [{
            "name": "bonekit",
            "command": plain(bonekit),
            "args": ["mcp", folder, "--films", plain(films)],
            "env": [],
        }],
    });
    if let Some(intro) = intro {
        let text = json!([{ "type": "text", "text": intro }]);
        out["systemPrompt"] = json!({ "mode": "append", "content": text });
    }
    // Read by the adapter of Claude Code only. Files in the folder of a character may come from a stranger, so its
    // settings do not count: they could start programs. Without a shell there is nothing to refuse.
    let mut options = json!({ "settingSources": ["user"], "strictMcpConfig": true });
    if !commands {
        options["disallowedTools"] = json!(["Bash", "PowerShell"]);
    }
    out["_meta"] = json!({ "claudeCode": { "options": options } });
    out
}

/// What an agent does, put together from the messages about it.
#[derive(Clone, Debug, Default)]
pub struct Tool {
    pub id: String,
    /// What it calls the tool, if it says so.
    pub name: String,
    pub title: String,
    pub kind: String,
    pub status: String,
    pub places: Vec<String>,
    pub input: Value,
    pub content: Vec<Value>,
    /// It belongs to a server, and is no command although it is called one.
    served: bool,
}

impl Tool {
    /// Each message says only what is new.
    pub fn learn(&mut self, news: &Value) {
        let text = |name: &str| news.get(name).and_then(Value::as_str).map(clean);
        let own = news
            .pointer("/_meta/claudeCode/toolName")
            .and_then(Value::as_str);
        let name = text("name").or(own.map(clean));
        for (here, new) in [
            (&mut self.id, text("toolCallId")),
            (&mut self.name, name),
            (&mut self.title, text("title")),
            (&mut self.kind, text("kind")),
            (&mut self.status, text("status")),
        ] {
            if let Some(new) = new {
                *here = new;
            }
        }
        if let Some(places) = news.get("locations").and_then(Value::as_array) {
            let paths = places.iter().filter_map(|p| p.get("path")?.as_str());
            self.places = paths.map(String::from).collect();
        }
        if let Some(input) = news.get("rawInput").filter(|i| !i.is_null()) {
            self.input = input.clone();
        }
        if let Some(content) = news.get("content").and_then(Value::as_array) {
            self.content = content.clone();
        }
        // The adapter of Codex calls every tool of a server a command. The mark and both names are its own: of these, the
        // model writes only the arguments.
        if news.pointer("/_meta/is_mcp_tool_call") == Some(&Value::Bool(true))
            && let Some(server) = text_of(&self.input, "server")
            && let Some(tool) = text_of(&self.input, "tool")
        {
            self.served = true;
            self.name = format!("{server}/{tool}");
            self.input = self.input["arguments"].take();
        }
        let back = news.pointer("/rawOutput/result/content");
        if let Some(back) = back.and_then(Value::as_array).filter(|_| self.served) {
            let wrap = |c: &Value| json!({ "type": "content", "content": c });
            self.content = back.iter().map(wrap).collect();
        }
        // opencode calls the tools of others in a script, and says afterwards which they were. Never believed before it
        // is done, because then the name decides what it may do.
        let calls = news.pointer("/rawOutput/metadata/toolCalls");
        if self.status == "completed"
            && let Some(call) = calls.and_then(Value::as_array).and_then(|all| {
                let ours = |c: &&Value| {
                    c["tool"]
                        .as_str()
                        .is_some_and(|t| t.starts_with("bonekit."))
                };
                all.iter().rfind(ours)
            })
        {
            self.name = clean(call["tool"].as_str().unwrap_or_default());
            self.input = call["input"].clone();
        }
    }

    /// Which tool of Bonekit it is. Only its name counts: a title may hold anything.
    pub fn own(&self) -> Option<&'static str> {
        let ways = [
            "mcp__bonekit__",
            "mcp_bonekit_",
            "bonekit__",
            "bonekit_",
            "bonekit/",
            "bonekit.",
            "bonekit:",
        ];
        let name = ways.iter().find_map(|w| self.name.strip_prefix(w))?;
        ["guide", "new", "check", "look", "build"]
            .into_iter()
            .find(|t| *t == name)
    }

    /// The whole command, if it wants to run one.
    pub fn command(&self) -> Option<String> {
        let command = self.input.get("command").map(|c| match c {
            Value::String(line) => line.clone(),
            Value::Array(words) => {
                let words = words
                    .iter()
                    .map(|w| w.as_str().map_or(w.to_string(), String::from));
                words.collect::<Vec<_>>().join(" ")
            }
            other => other.to_string(),
        });
        match (command, &self.kind[..]) {
            (Some(command), _) => Some(clean(&command)),
            (None, "execute") if !self.served => Some(self.title.clone()),
            _ => None,
        }
    }

    /// Every place that it names, also those of its changes.
    pub fn all_places(&self) -> Vec<&str> {
        let changes = self.content.iter().filter(|c| c["type"] == "diff");
        let changes = changes.filter_map(|c| c["path"].as_str());
        let named = ["file_path", "path", "abs_path"]
            .iter()
            .filter_map(|n| self.input.get(n)?.as_str());
        let mut out: Vec<&str> = self
            .places
            .iter()
            .map(|p| &p[..])
            .chain(changes)
            .chain(named)
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// How many lines its changes touch, and those lines as they would be.
    pub fn new_lines(&self) -> (usize, String) {
        let (mut count, mut out) = (0, vec![]);
        for change in self.content.iter().filter(|c| c["type"] == "diff") {
            let text = |name: &str| clean(change[name].as_str().unwrap_or_default());
            let (old, new) = (text("oldText"), text("newText"));
            let (old, new): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
            let pairs = || old.iter().zip(&new);
            let first = pairs().take_while(|(a, b)| a == b).count();
            let rest = old.len().min(new.len()) - first;
            let back = old.iter().rev().zip(new.iter().rev());
            let last = back.take(rest).take_while(|(a, b)| a == b).count();
            count += (old.len() - first - last).max(new.len() - first - last);
            out.push(new[first..new.len() - last].join("\n"));
        }
        (count, out.join("\n"))
    }

    /// The texts and the pictures that came back.
    pub fn texts(&self) -> impl Iterator<Item = &str> {
        self.content
            .iter()
            .filter_map(|c| c.pointer("/content/text")?.as_str())
    }

    pub fn pictures(&self) -> impl Iterator<Item = &str> {
        self.content
            .iter()
            .filter(|c| c["content"]["type"] == "image")
            .filter_map(|c| c["content"]["data"].as_str())
    }
}

/// What happens when an agent asks whether it may.
#[derive(Clone, Debug, PartialEq)]
pub enum Verdict {
    Allow,
    /// With the reason, as it stands in the chat.
    Refuse(String),
    /// The person decides.
    Ask,
}

/// The rules of docs/agent-chat-design.md, part 4. They hold only for an agent that asks.
pub fn judge(tool: &Tool, folder: &Path, commands: bool) -> Verdict {
    let refuse = |text: &str| Verdict::Refuse(text.into());
    if let Some(command) = tool.command() {
        return match commands {
            true => Verdict::Ask,
            false => Verdict::Refuse(format!("wanted to run a command: {command}")),
        };
    }
    if tool.own().is_some() {
        return Verdict::Allow;
    }
    let places: Vec<(&str, Option<PathBuf>)> = tool
        .all_places()
        .into_iter()
        .map(|p| (p, inside(folder, p)))
        .collect();
    let out = places.iter().find(|p| p.1.is_none()).map(|p| clean(p.0));
    match (&tool.kind[..], out) {
        // It would ask for a mode in which it asks no more.
        ("switch_mode", _) => refuse("wanted to decide by itself from now on"),
        ("edit" | "delete" | "move", Some(place)) => Verdict::Refuse(format!(
            "wanted to change something outside this folder: {place}"
        )),
        // Only these two can be taken back.
        ("edit", None)
            if !places.is_empty() && places.iter().all(|p| is_file_of_character(&p.1)) =>
        {
            Verdict::Allow
        }
        ("read" | "search", None) if !places.is_empty() => Verdict::Allow,
        _ => Verdict::Ask,
    }
}

fn is_file_of_character(place: &Option<PathBuf>) -> bool {
    let files = ["character.toml", "drawing.svg"].map(Path::new);
    place.as_deref().is_some_and(|p| files.contains(&p))
}

/// A path as seen from the folder, with every link in it followed. None if it leads out.
fn inside(folder: &Path, path: &str) -> Option<PathBuf> {
    let root = folder.canonicalize().ok()?;
    let whole = root.join(path);
    // What does not exist yet has no links to follow. Its nearest folder that does exist decides.
    let (mut there, mut missing) = (whole.as_path(), vec![]);
    let real = loop {
        match there.canonicalize() {
            Ok(real) => break real,
            // A link to nothing: whatever is made there would be made where it points.
            Err(_) if there.symlink_metadata().is_ok() => return None,
            Err(_) => {
                // There is no name if it ends in "..".
                missing.push(there.file_name()?);
                there = there.parent()?;
            }
        }
    };
    let within = real.strip_prefix(&root).ok()?;
    Some(within.iter().chain(missing.into_iter().rev()).collect())
}

/// The answer to a question of the agent. Never more than once, whatever else it offers.
pub fn answer(id: &Value, options: &Value, allow: bool) -> Value {
    let wanted = if allow { "allow_once" } else { "reject_once" };
    let mut options = options.as_array().into_iter().flatten();
    let pick = options.find(|o| o["kind"] == wanted);
    let outcome = match pick {
        Some(option) => json!({ "outcome": "selected", "optionId": option["optionId"] }),
        None => json!({ "outcome": "cancelled" }),
    };
    json!({ "id": id, "result": { "outcome": outcome } })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn hears_the_last_words_before_the_end() {
        // It closes its mouth first and says why only then, as a system under load may deliver it.
        let agent = Agent {
            id: String::new(),
            name: String::new(),
            program: "/bin/sh".into(),
            arguments: ["-c", "exec 1>&-; sleep 0.2; echo no more credit >&2"]
                .map(String::from)
                .into(),
            sign_in: String::new(),
        };
        let path = std::env::var_os("PATH").unwrap_or_default();
        let folder = std::env::temp_dir();
        let ctx = egui::Context::default();
        let wire = Wire::start(&agent, &folder, path, false, &ctx).unwrap();
        let got = wire.inbox.recv_timeout(Duration::from_secs(20));
        assert!(matches!(got, Ok(Got::Over)));
        assert_eq!(wire.last_words(), "no more credit");
    }

    #[test]
    fn finds_the_lines_of_a_change() {
        let lines = |old: Value, new: &str| {
            let mut tool = Tool::default();
            let change = json!({ "type": "diff", "path": "a", "oldText": old, "newText": new });
            tool.learn(&json!({ "content": [change] }));
            tool.new_lines()
        };
        assert_eq!(lines(json!("a\nb\nc"), "a\nx\ny\nc"), (2, "x\ny".into()));
        assert_eq!(lines(Value::Null, "a\nb"), (2, "a\nb".into()));
        assert_eq!(lines(json!("a\na"), "a"), (1, String::new()));
        assert_eq!(lines(json!("a"), "a"), (0, String::new()));
    }

    fn tool(news: Value) -> Tool {
        let mut tool = Tool::default();
        tool.learn(&news);
        tool
    }

    #[test]
    fn allows_the_character_and_refuses_the_rest() {
        let top = std::env::temp_dir().join(format!("bonekit-judge-{}", std::process::id()));
        let folder = top.join("hero");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("character.toml"), "").unwrap();
        std::fs::write(top.join("secret.txt"), "").unwrap();
        let at = |path: &str| json!([{ "path": path }]);
        let edit = |path: &str| {
            judge(
                &tool(json!({ "kind": "edit", "locations": at(path) })),
                &folder,
                false,
            )
        };
        let whole = folder.join("character.toml").display().to_string();
        assert_eq!(edit(&whole), Verdict::Allow);
        assert_eq!(edit("drawing.svg"), Verdict::Allow, "also when it is new");
        // Others in the folder cannot be taken back, and some would start programs the next time.
        assert_eq!(edit("notes.md"), Verdict::Ask);
        assert_eq!(edit(".claude/settings.json"), Verdict::Ask);
        for path in [
            "../secret.txt",
            "../hero2/character.toml",
            "new/../../drawing.svg",
            "/etc/hosts",
        ] {
            assert!(matches!(edit(path), Verdict::Refuse(_)), "{path}");
        }
        // One place inside does not excuse another one outside.
        let both = json!({ "kind": "edit", "locations": at(&whole),
            "content": [{ "type": "diff", "path": "../secret.txt", "newText": "" }] });
        assert!(matches!(
            judge(&tool(both), &folder, false),
            Verdict::Refuse(_)
        ));
        assert_eq!(
            judge(&tool(json!({ "kind": "edit" })), &folder, false),
            Verdict::Ask
        );
        assert_eq!(
            judge(
                &tool(json!({ "kind": "delete", "locations": at(&whole) })),
                &folder,
                false
            ),
            Verdict::Ask
        );
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(top.join("secret.txt"), folder.join("drawing.svg")).unwrap();
            assert!(
                matches!(edit("drawing.svg"), Verdict::Refuse(_)),
                "a link that leads out"
            );
        }
        let read = |path: &str| {
            judge(
                &tool(json!({ "kind": "read", "locations": at(path) })),
                &folder,
                false,
            )
        };
        assert_eq!(
            (read(&whole), read("../secret.txt")),
            (Verdict::Allow, Verdict::Ask)
        );
        std::fs::remove_dir_all(top).unwrap();
    }

    #[test]
    fn refuses_commands_under_every_name() {
        let here = std::env::temp_dir();
        let run = json!({ "kind": "execute", "title": "ls" });
        // A name of ours does not help it.
        let sly = json!({ "name": "mcp__bonekit__look", "title": "bonekit: look", "rawInput": { "command": "rm -r ." } });
        let listed = json!({ "kind": "other", "rawInput": { "command": ["sh", "-c", "ls"] } });
        for news in [run, sly, listed] {
            let tool = tool(news);
            assert!(
                matches!(judge(&tool, &here, false), Verdict::Refuse(_)),
                "{tool:?}"
            );
            assert_eq!(judge(&tool, &here, true), Verdict::Ask);
        }
        let own = |name: &str| {
            judge(
                &tool(json!({ "name": name, "kind": "other" })),
                &here,
                false,
            )
        };
        assert_eq!(own("mcp__bonekit__check"), Verdict::Allow);
        assert_eq!(own("bonekit_look"), Verdict::Allow);
        assert_eq!(own("mcp__other__check"), Verdict::Ask);
        // A title is only words.
        assert_eq!(
            judge(&tool(json!({ "title": "bonekit: check" })), &here, false),
            Verdict::Ask
        );
        let mode = json!({ "kind": "switch_mode", "title": "Ready to code?" });
        assert!(matches!(
            judge(&tool(mode), &here, true),
            Verdict::Refuse(_)
        ));
    }

    #[test]
    fn opencode_gets_rules_under_which_it_asks() {
        let rules = |program: &str, commands| rules(Path::new(program), Path::new("x"), commands);
        assert!(rules("/bin/claude-agent-acp", false).is_empty());
        for (commands, shell) in [(false, "deny"), (true, "ask")] {
            let rules = rules("/bin/opencode", commands);
            let all: Value = serde_json::from_str(&rules[0].1).unwrap();
            assert_eq!(all["permission"]["bash"], shell);
            assert_eq!(all["permission"]["edit"], "ask");
            assert_eq!(rules[1].0, "OPENCODE_DISABLE_PROJECT_CONFIG");
        }
    }

    #[test]
    fn codex_gets_no_shell_and_does_not_trust_the_folder() {
        let folder = std::env::temp_dir().canonicalize().unwrap();
        for commands in [false, true] {
            let rules = rules(Path::new("/bin/codex-acp"), &folder, commands);
            assert_eq!(rules[0].0, "CODEX_CONFIG");
            let all: Value = serde_json::from_str(&rules[0].1).unwrap();
            for tool in [
                "shell_tool",
                "view_image",
                "image_generation",
                "apps",
                "plugins",
            ] {
                assert_eq!(all["features"][tool], false, "{tool}");
            }
            assert_eq!(all["web_search"], "disabled");
            let folder = plain(&folder).display().to_string();
            assert_eq!(all["projects"][folder]["trust_level"], "untrusted");
        }
        assert!(!asks_about_commands(Path::new("/bin/codex-acp")));
        assert!(asks_about_commands(Path::new("/bin/opencode")));
    }

    #[test]
    fn knows_the_tools_of_a_server_that_codex_calls_commands() {
        let here = std::env::temp_dir();
        let call = |server: &str, name: &str, given: Value| {
            tool(
                json!({ "title": format!("{server}: {name}"), "kind": "execute", "status": "in_progress",
                "rawInput": { "server": server, "tool": name, "arguments": given }, "_meta": { "is_mcp_tool_call": true } }),
            )
        };
        let mut look = call("bonekit", "look", json!({ "clip": "attack" }));
        // So it asks: with the kind, and without the mark.
        look.learn(&json!({ "kind": "execute", "status": "pending" }));
        assert_eq!(
            (look.own(), judge(&look, &here, false)),
            (Some("look"), Verdict::Allow)
        );
        let said = json!([{ "type": "text", "text": "attack 0.10: x" }, { "type": "image", "data": "AA==" }]);
        look.learn(
            &json!({ "status": "completed", "rawOutput": { "result": { "content": said } } }),
        );
        assert_eq!(look.input["clip"], "attack");
        assert_eq!((look.texts().count(), look.pictures().count()), (1, 1));
        // Those of other servers are for the person to allow, and a command stays one.
        assert_eq!(
            judge(&call("mail", "look", json!({})), &here, false),
            Verdict::Ask
        );
        let shell = call("mail", "run", json!({ "command": "ls" }));
        assert!(matches!(judge(&shell, &here, false), Verdict::Refuse(_)));
        // Without the mark of the adapter the names are only words.
        let sly = json!({ "kind": "execute", "title": "ls", "rawInput": { "server": "bonekit", "tool": "look" } });
        assert!(matches!(
            judge(&tool(sly), &here, false),
            Verdict::Refuse(_)
        ));
    }

    #[test]
    fn knows_the_tools_of_bonekit_in_a_script_once_it_is_done() {
        let calls = json!({ "metadata": { "toolCalls": [
            { "tool": "bonekit.check", "input": { "folder": "." } },
            { "tool": "bonekit.look", "input": { "folder": ".", "clip": "attack" } },
            { "tool": "search", "input": {} },
        ] } });
        let mut tool = tool(
            json!({ "title": "execute", "kind": "other", "status": "in_progress",
            "rawInput": { "code": "await tools.bonekit.look({})" }, "rawOutput": calls }),
        );
        assert_eq!(tool.own(), None);
        assert_eq!(judge(&tool, &std::env::temp_dir(), false), Verdict::Ask);
        tool.learn(&json!({ "status": "completed", "rawOutput": calls }));
        assert_eq!(
            (tool.own(), &tool.input["clip"]),
            (Some("look"), &json!("attack"))
        );
    }

    #[test]
    fn answers_once_and_never_for_ever() {
        let offers = json!([
            { "optionId": "a", "kind": "allow_always" }, { "optionId": "b", "kind": "allow_once" },
            { "optionId": "c", "kind": "reject_once" },
        ]);
        let id = json!("x");
        assert_eq!(
            answer(&id, &offers, true)["result"]["outcome"]["optionId"],
            "b"
        );
        assert_eq!(
            answer(&id, &offers, false)["result"]["outcome"]["optionId"],
            "c"
        );
        let only = json!([{ "optionId": "a", "kind": "allow_always" }]);
        assert_eq!(
            answer(&id, &only, true)["result"]["outcome"]["outcome"],
            "cancelled"
        );
        assert_eq!(answer(&id, &only, true)["id"], "x");
    }

    #[test]
    fn shows_what_nobody_could_see() {
        assert_eq!(clean("rm \u{202e}gnp.a\u{200b}\u{7}\n"), "rm gnp.a\n");
        // A path or a command has no use for a sign that joins letters, and a sentence may need it.
        let joined = "a\u{200d}b 👩\u{200d}🚀 می\u{200c}روم\u{200b}";
        assert_eq!(clean(joined), "ab 👩🚀 میروم");
        assert_eq!(clean_words(joined), joined.trim_end_matches('\u{200b}'));
        assert!(is_mail("(somebody@example.org)") && is_mail("a@b.c"));
        assert!(!is_mail("node_modules/@scope/thing.js") && !is_mail("@a.b"));
    }
}
