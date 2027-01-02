//! `bonekit mcp`: the commands of this program for agents that speak the Model Context Protocol, one message per line on
//! stdin and stdout. Written by hand, because only a few methods are needed.
//!
//! It reads and writes in one project folder, asks nobody anything and starts nothing. clippy.toml holds the last two.

use std::cell::{Cell, RefCell};
use std::io::{BufRead, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use bonekit_core::Begin;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::look::Order;
use crate::{
    FINISHED, FINISHED_FLAT, FINISHED_SMALL, Report, bytes, compile, film, guide, is_small, looked,
};

/// Has no handshake: every request says which revision it speaks.
const MODERN: &str = "2026-07-28";
/// Begin with `initialize`. The newest first, which is the answer to a revision that nobody knows.
const OLDER: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
const CLIENT_KEY: &str = "io.modelcontextprotocol/clientCapabilities";
const SERVER_KEY: &str = "io.modelcontextprotocol/serverInfo";

const INVALID: i64 = -32602;

/// What an agent reads unasked. Some programs cut it off, so the first sentences count.
const INSTRUCTIONS: &str = "\
Bonekit makes vector characters that move, for games and as mascots, from two text files in a folder: drawing.svg and \
character.toml. You write both with your own file tools; these check them and show the result.

Call `guide` first, without a topic, and follow it: it says which one recipe to read for a wish. Then `new`, with \
`mascot` for one that plays clips, `from` for a finished web component, or `ui` to draw one yourself, `check` after each \
change until it finds no mistakes and no hints about what you changed, and `look` after each change that can be seen. `move` writes a ready wave; \
`recolor` makes one clip red. Write words with `text`, never draw letters. `build` writes the file for the game or the web \
page, which plays it with `bonekit.js` and `bonekit.wasm`: `guide` with the topic button says where they are.

If drawing.svg and character.toml lie in the project folder itself, that is the one to work on: do not call `new`, name \
the folder \".\", and make no other character anywhere. Only drawing.svg there is \
just a drawing: `check` and `look` take it. Write no character.toml unless it shall move; then follow `guide` with the \
topic alive. If you will \
not do what was asked, say so in one sentence and stop; make nothing else instead.

Every folder is a path inside the project. Where the guide names a command such as `bonekit look hero --clip attack`, \
call that tool with the same words: folder hero, clip attack. The picture comes back with the answer, so \
there is no -o.";

pub const HELP: &str = "\
bonekit mcp [<project folder> [--films <folder>]]

Connects an agent by the Model Context Protocol (MCP) over stdin and stdout. The agent gets eight tools: guide, new,
check, look, move, recolor, text and build. They work in one folder, the one named here or else the one it is started in, and in nothing
else. You do not start it yourself; the program in which the agent runs does. With --films, look also takes the films of
that other folder by their whole path. The editor uses it for the films that are dropped on its chat.

Claude Code, in the folder of your project:

  claude mcp add bonekit -- bonekit mcp

opencode, in the same place:

  opencode mcp add bonekit -- bonekit mcp

Many other programs have a file with this form. If yours starts servers somewhere else, name the project as here:

  { \"mcpServers\": { \"bonekit\": { \"command\": \"bonekit\", \"args\": [\"mcp\", \"/path/to/project\"] } } }

An agent that can run commands needs none of this: let it begin with `bonekit guide`.";

pub fn serve(folder: Option<&str>, films: Option<&str>) -> Result<ExitCode, String> {
    let films = films.map(|f| Path::new(f).canonicalize().map_err(|e| format!("{f}: {e}")));
    let films = films.transpose()?;
    let root = project(Path::new(folder.unwrap_or(".")))?;
    // Everything from here on is named as seen from the project.
    std::env::set_current_dir(&root).map_err(|e| format!("{}: {e}", root.display()))?;
    // The editor makes the folder before the agent comes, with the drawing of the template.
    let drawing = std::fs::read_to_string("drawing.svg").unwrap_or_default();
    let begun = [
        bonekit_core::TEMPLATE,
        bonekit_core::MASCOT,
        bonekit_core::SWITCH,
        bonekit_core::LOADER,
    ];
    let begun = begun.iter().any(|files| files[0].1 == drawing);
    let mut server = Server {
        root,
        films,
        older: false,
        new: RefCell::new(begun.then(|| ".".into()).into_iter().collect()),
        told: Cell::new(false),
    };
    let (mut input, mut line) = (std::io::stdin().lock(), vec![]);
    loop {
        line.clear();
        // The end of the input is how a client says goodbye.
        if input.read_until(b'\n', &mut line).map_or(true, |n| n == 0) {
            return Ok(ExitCode::SUCCESS);
        }
        if line.trim_ascii().is_empty() {
            continue;
        }
        if let Some(answer) = server.read(&line) {
            let mut out = std::io::stdout().lock();
            if writeln!(out, "{answer}")
                .and_then(|()| out.flush())
                .is_err()
            {
                return Ok(ExitCode::SUCCESS);
            }
        }
    }
}

/// The folder to work in. Some programs start their servers in the home folder or at the top of the disk, and an agent
/// has no business with all of that.
fn project(folder: &Path) -> Result<PathBuf, String> {
    let root = folder
        .canonicalize()
        .map_err(|e| format!("{}: {e}", folder.display()))?;
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    let home = home.and_then(|h| Path::new(&h).canonicalize().ok());
    if !root.is_dir() {
        return Err(format!("{} is no folder", root.display()));
    }
    if root.parent().is_none() || home.is_some_and(|home| home.starts_with(&root)) {
        return Err(format!(
            "bonekit mcp works in the folder of one project, and {} is more than that. Name the project: bonekit mcp <folder>",
            root.display()
        ));
    }
    Ok(root)
}

/// What an agent hears that turns to another character than the open one.
const ONE: &str = "This project is the folder of one character: work on that one, with the folder \".\", and on no other. If you will not do what the person asked, say so in one sentence and stop";

struct Server {
    root: PathBuf,
    /// Another folder, of which only films are read.
    films: Option<PathBuf>,
    /// The client began with `initialize`.
    older: bool,
    /// The characters that began while it runs. Only they are held to what a finished one has: whoever changes an older
    /// one keeps it as it is.
    new: RefCell<Vec<PathBuf>>,
    /// The way of working was given.
    told: Cell<bool>,
}

struct Fault {
    code: i64,
    text: String,
    data: Value,
}

fn fault(code: i64, text: impl Into<String>) -> Fault {
    let (text, data) = (text.into(), Value::Null);
    Fault { code, text, data }
}

impl Server {
    /// The answer to one line. None if there is nothing to answer.
    fn read(&mut self, line: &[u8]) -> Option<Value> {
        let Ok(message) = serde_json::from_slice::<Value>(line) else {
            return Some(failed(None, fault(-32700, "this line is no JSON")));
        };
        match message {
            // Only the revision 2025-03-26 sends several at once.
            Value::Array(all) if !all.is_empty() => {
                let answers: Vec<Value> = all.iter().filter_map(|one| self.message(one)).collect();
                (!answers.is_empty()).then(|| answers.into())
            }
            one => self.message(&one),
        }
    }

    fn message(&mut self, message: &Value) -> Option<Value> {
        let id = message
            .get("id")
            .filter(|id| id.is_string() || id.is_number());
        let Some(method) = message.get("method").and_then(Value::as_str) else {
            // An answer to a question that was never asked needs none itself.
            let answer = message.get("result").or(message.get("error")).is_some();
            let wrong = || failed(id, fault(-32600, "this is no request"));
            return (!answer).then(wrong);
        };
        // Without an id it is a notification, and these are never answered.
        message.get("id")?;
        let Some(id) = id else {
            return Some(failed(
                None,
                fault(-32600, "an id has to be a text or a number"),
            ));
        };
        let none = Map::new();
        let params = message
            .get("params")
            .and_then(Value::as_object)
            .unwrap_or(&none);
        let meta = params
            .get("_meta")
            .and_then(Value::as_object)
            .unwrap_or(&none);
        let result = self.era(method, meta).and_then(|modern| {
            let mut result = self.answer(method, params)?;
            if modern {
                let fields = result.as_object_mut().expect("every result is an object");
                fields.insert("resultType".into(), "complete".into());
                fields.insert("_meta".into(), json!({ SERVER_KEY: about() }));
                // What a client may keep: it changes only with the program, which then starts anew. Not so the files of
                // the character.
                if method != "tools/call" && method != "ping" {
                    let keeps = !method.starts_with("resources/");
                    fields.insert("ttlMs".into(), if keeps { 3_600_000 } else { 0 }.into());
                    fields.insert("cacheScope".into(), "public".into());
                }
            }
            Ok(result)
        });
        Some(match result {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err(fault) => failed(Some(id), fault),
        })
    }

    /// Whether the request is of the revision without a handshake.
    fn era(&mut self, method: &str, meta: &Map<String, Value>) -> Result<bool, Fault> {
        if method == "initialize" {
            self.older = true;
            return Ok(false);
        }
        match meta.get(VERSION_KEY).map(Value::as_str) {
            Some(Some(MODERN)) if meta.get(CLIENT_KEY).is_some_and(Value::is_object) => Ok(true),
            Some(Some(MODERN)) => Err(fault(INVALID, format!("_meta needs {CLIENT_KEY}"))),
            Some(version) => Err(Fault {
                data: json!({ "supported": [MODERN], "requested": version }),
                ..fault(-32022, "Unsupported protocol version")
            }),
            None if self.older || method == "ping" => Ok(false),
            None => Err(fault(
                INVALID,
                format!("_meta needs {VERSION_KEY}, or begin with initialize"),
            )),
        }
    }

    fn answer(&self, method: &str, params: &Map<String, Value>) -> Result<Value, Fault> {
        let text = |name: &str| params.get(name).and_then(Value::as_str);
        match method {
            "initialize" => {
                let asked = text("protocolVersion");
                let version = OLDER.into_iter().find(|v| asked == Some(v));
                Ok(json!({
                    "protocolVersion": version.unwrap_or(OLDER[0]),
                    "capabilities": abilities(),
                    "serverInfo": about(),
                    "instructions": INSTRUCTIONS,
                }))
            }
            "server/discover" => Ok(json!({
                "supportedVersions": [MODERN],
                "capabilities": abilities(),
                "instructions": INSTRUCTIONS,
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tools() })),
            "tools/call" => {
                let name = text("name").ok_or_else(|| fault(INVALID, "tools/call needs a name"))?;
                let given = params.get("arguments").filter(|a| !a.is_null());
                self.call(name, given.cloned().unwrap_or(json!({})))
            }
            "resources/list" => {
                let one = |f: &File| json!({ "uri": f.uri, "name": f.name, "mimeType": f.kind, "size": f.bytes.len() });
                let own = OWN
                    .iter()
                    .filter(|(_, name, _)| self.root.join(name).is_file());
                let own = own.map(|(uri, name, kind)| {
                    json!({ "uri": uri, "name": name, "mimeType": kind,
                        "description": format!("The file {name} of the character as it is now. Of a long one {uri}?from=1&to=200 gives these lines") })
                });
                Ok(json!({ "resources": own.chain(SKILL.iter().map(one)).collect::<Vec<_>>() }))
            }
            "resources/templates/list" => Ok(json!({ "resourceTemplates": [] })),
            "resources/read" => {
                let uri = text("uri").unwrap_or_default();
                if let Some(content) = self.own_file(uri) {
                    let content = content.map_err(|e| fault(INVALID, e))?;
                    return Ok(json!({ "contents": [content] }));
                }
                let file = SKILL
                    .iter()
                    .find(|f| f.uri == uri)
                    .ok_or_else(|| lost(uri))?;
                let (key, value) = match std::str::from_utf8(file.bytes) {
                    Ok(text) => ("text", text.to_string()),
                    Err(_) => ("blob", bytes::base64(file.bytes)),
                };
                let content = json!({ "uri": uri, "mimeType": file.kind, key: value });
                Ok(json!({ "contents": [content] }))
            }
            "skills/list" => Ok(json!({ "skills": [skill()] })),
            "skills/get" if text("uri") == Some(SKILL[0].uri) => Ok(json!({ "skill": skill() })),
            "skills/get" => Err(lost(text("uri").unwrap_or_default())),
            _ => Err(fault(-32601, format!("there is no method \"{method}\""))),
        }
    }

    /// One of the two files of the character in this folder, or some of its lines. None if the address means no such file.
    fn own_file(&self, uri: &str) -> Option<Result<Value, String>> {
        let (place, part) = uri.split_once('?').unwrap_or((uri, ""));
        let (_, name, kind) = OWN.iter().find(|f| f.0 == place)?;
        let number = |key: &str| {
            let mut all = part.split('&').filter_map(|p| p.split_once('='));
            all.find(|p| p.0 == key)?.1.parse::<usize>().ok()
        };
        let (from, to) = (number("from").unwrap_or(1).max(1), number("to"));
        let read = |file: PathBuf| {
            let text = std::fs::read_to_string(file).map_err(|e| format!("{name}: {e}"))?;
            let lines = text.split_inclusive('\n').skip(from - 1);
            let some: String = lines
                .take(to.map_or(usize::MAX, |to| (to + 1).saturating_sub(from)))
                .collect();
            Ok(json!({ "uri": uri, "mimeType": kind, "text": some }))
        };
        Some(self.inside(name).and_then(read))
    }

    /// Mistakes go back as a result, so that the model reads them and not only the program around it.
    fn call(&self, name: &str, given: Value) -> Result<Value, Fault> {
        let run: fn(&Server, Value) -> Result<Value, String> = match name {
            "guide" => Server::guide,
            "new" => Server::begin,
            "check" => Server::check,
            "look" => Server::look,
            "move" => Server::ready,
            "recolor" => Server::recolor,
            "text" => Server::text,
            "build" => Server::build,
            _ => return Err(fault(INVALID, format!("Unknown tool: {name}"))),
        };
        let done = catch_unwind(AssertUnwindSafe(|| run(self, given)));
        let done = done.unwrap_or_else(|_| {
            Err("this is a fault of bonekit itself, not of your files. Try something else".into())
        });
        Ok(done.unwrap_or_else(|text| said(&format!("error: {text}"), true)))
    }

    fn guide(&self, given: Value) -> Result<Value, String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Ask {
            topic: Option<String>,
        }
        let ask: Ask = read(given)?;
        let topic = ask.topic.as_deref();
        let own = is_small()
            .then(|| guide::for_a_small_model(topic))
            .flatten();
        let text = own.or_else(|| guide::guide(topic));
        let mut text = text.ok_or(guide::NO_SUCH_TOPIC)?;
        // An agent that goes to its topic at once has not read how to look at its own picture.
        if !self.told.replace(true) && ask.topic.is_some() {
            let way = guide::guide(None).unwrap_or_default();
            text = format!("{way}\n---\n\n{text}");
        }
        Ok(said(&text, false))
    }

    fn begin(&self, given: Value) -> Result<Value, String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Ask {
            folder: String,
            #[serde(default)]
            mascot: bool,
            ui: Option<String>,
            from: Option<String>,
            picture: Option<String>,
        }
        let ask: Ask = read(given)?;
        let folder = self.inside(&ask.folder)?;
        if self.is_character() {
            return Err(format!(
                "\"{}\" would be a second character, and nothing was made. {ONE}",
                ask.folder
            ));
        }
        if let Some(name) = ask.from {
            if ask.mascot || ask.ui.is_some() || ask.picture.is_some() {
                return Err("from is for a finished one, and goes with nothing but folder".into());
            }
            let one = bonekit_core::Finished::named(&name)?;
            bonekit_core::make_folder(&folder, Begin::Finished(one))?;
            return Ok(said(&crate::taken(&folder, one), false));
        }
        let begin = match (ask.ui.as_deref(), ask.mascot) {
            (None, false) => Begin::Game,
            (None, true) => Begin::Mascot,
            (Some("switch"), false) => Begin::Switch,
            (Some("loader"), false) => Begin::Loader,
            (Some(_), true) => return Err("it is either a mascot or for a ui, not both".into()),
            (Some(other), _) => {
                return Err(format!("ui is \"switch\" or \"loader\", not \"{other}\""));
            }
        };
        if let Some(picture) = ask.picture {
            if !ask.mascot {
                return Err("picture is for a mascot, so mascot has to be true".into());
            }
            return Ok(said(
                &crate::from_picture(&folder, &self.inside(&picture)?)?,
                false,
            ));
        }
        bonekit_core::make_folder(&folder, begin)?;
        // A drawn thing is seen small, and has no use for so much detail.
        if ask.ui.is_none() {
            self.new.borrow_mut().push(folder.clone());
        }
        let mut text = format!(
            "made {0}: drawing.svg is the character, character.toml its joints and movements. It moves already: look at {0}",
            folder.display()
        );
        if ask.ui.is_some() {
            text += ". Read the guide with the topic \"ui\" before you draw";
        }
        Ok(said(&text, false))
    }

    fn check(&self, given: Value) -> Result<Value, String> {
        let ask: Folder = read(given)?;
        Ok(self.reported(&self.character(&ask.folder)?, None))
    }

    fn ready(&self, given: Value) -> Result<Value, String> {
        let ask: crate::ready::Ask = read(given)?;
        let folder = self.character(&ask.folder)?;
        // It is written beside its place first.
        let data = self.inside(&folder.join("character.toml").to_string_lossy())?;
        self.inside(&format!("{}.draft", data.display()))?;
        Ok(said(&crate::ready::write(&folder, &ask)?, false))
    }

    fn recolor(&self, given: Value) -> Result<Value, String> {
        let ask: crate::recolor::Ask = read(given)?;
        let folder = self.character(&ask.folder)?;
        for file in ["drawing.svg", "character.toml"] {
            let file = self.inside(&folder.join(file).to_string_lossy())?;
            self.inside(&format!("{}.draft", file.display()))?;
        }
        Ok(said(&crate::recolor::write(&folder, &ask)?, false))
    }

    fn text(&self, given: Value) -> Result<Value, String> {
        let ask: crate::text::Ask = read(given)?;
        let folder = self.character(&ask.folder)?;
        // It is written beside its place first.
        let drawing = self.inside(&folder.join("drawing.svg").to_string_lossy())?;
        self.inside(&format!("{}.draft", drawing.display()))?;
        Ok(said(&crate::text::write(&folder, &ask)?, false))
    }

    fn build(&self, given: Value) -> Result<Value, String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Ask {
            folder: String,
            into: Option<String>,
        }
        let ask: Ask = read(given)?;
        let folder = self.character(&ask.folder)?;
        let out = crate::target(&folder, ask.into.as_deref().map(Path::new));
        let out = self.inside(&out.to_string_lossy())?;
        // It is written beside its place first.
        self.inside(&format!("{}.draft", out.display()))?;
        Ok(self.reported(&folder, Some(&out)))
    }

    /// The same object as `--json`, as text and as data.
    fn reported(&self, folder: &Path, out: Option<&Path>) -> Value {
        let mut report = Report::default();
        report.add(folder, out);
        if self.new.borrow().iter().any(|new| new == folder) {
            report.unfinished = unfinished(folder, &report);
        }
        let mut result = said(&report.json(), !report.problems.is_empty());
        result["structuredContent"] =
            serde_json::to_value(&report).expect("it holds only text and numbers");
        result
    }

    fn look(&self, given: Value) -> Result<Value, String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Ask {
            folder: String,
            clip: Option<String>,
            moments: Option<u32>,
            size: Option<u32>,
            from: Option<f64>,
            to: Option<f64>,
            #[serde(default)]
            joints: bool,
            #[serde(default)]
            left: bool,
            #[serde(default)]
            picture: bool,
            part: Option<String>,
        }
        let ask: Ask = read(given)?;
        if guide::are_examples(Path::new(&ask.folder)) {
            return Ok(shown(guide::ABOUT_EXAMPLES, guide::EXAMPLES));
        }
        let place = match self.film_beside(&ask.folder) {
            Some(film) => film,
            None => self.inside(&ask.folder)?,
        };
        let is_film = film::is_film(&place);
        let folder = match is_film {
            true => place,
            false => self.character(&ask.folder)?,
        };
        let folder = folder.display().to_string();
        let [moments, size] = [ask.moments, ask.size].map(|n| n.map(|n| n.to_string()));
        let [from, to] = [ask.from, ask.to].map(|n| n.map(|n| n.to_string()));
        // The same words as in a terminal, so both are understood in the same way. The picture is painted, not written.
        let mut words = vec![&folder[..], "-o", "picture.png"];
        for (name, value) in [
            ("--clip", &ask.clip),
            ("--moments", &moments),
            ("--size", &size),
            ("--from", &from),
            ("--to", &to),
            ("--part", &ask.part),
        ] {
            if let Some(value) = value {
                words.extend([name, value]);
            }
        }
        words.extend(ask.joints.then_some("--joints"));
        words.extend(ask.left.then_some("--left"));
        words.extend(ask.picture.then_some("--picture"));
        let order = Order::read(&words)?;
        if is_film {
            let seen = film::look(&order)?;
            return Ok(shown(&seen.words, &seen.png.unwrap_or_default()));
        }
        if order.part.is_some() || crate::drawing::is_alone(order.folder) {
            let seen = crate::drawn_alone(&order)?;
            return Ok(shown(&seen.words, &seen.png.unwrap_or_default()));
        }
        let built = compile(order.folder).map_err(|problems| {
            let lines = problems.iter().map(|p| format!("{p}\nerror: "));
            let all = lines.collect::<String>();
            all.trim_end_matches("\nerror: ").to_string()
        })?;
        let seen = looked(&order, &built)?;
        Ok(shown(&seen.words, &seen.png.unwrap_or_default()))
    }

    /// A film of the other folder, with every link in its path followed.
    fn film_beside(&self, path: &str) -> Option<PathBuf> {
        let films = self.films.as_ref()?;
        let file = Path::new(path).canonicalize().ok()?;
        (file.starts_with(films) && file.is_file() && film::is_film(&file)).then_some(file)
    }

    /// The folder of a character whose two files lie in the project too, and not behind a link that leads out.
    fn character(&self, folder: &str) -> Result<PathBuf, String> {
        let named = folder;
        let folder = self.inside(folder)?;
        if folder != Path::new(".") && self.is_character() {
            return Err(format!(
                "\"{named}\" is not the character that is open. {ONE}"
            ));
        }
        for file in ["drawing.svg", "character.toml", bonekit_core::PICTURE] {
            self.inside(&folder.join(file).to_string_lossy())?;
        }
        Ok(folder)
    }

    /// Whether the project is the folder of one character, as in the chat of the editor. Then there is no other.
    fn is_character(&self) -> bool {
        OWN.iter()
            .any(|(_, name, _)| self.root.join(name).is_file())
    }

    /// A path as seen from the project, with every link in it followed. Refused if it leads out.
    fn inside(&self, path: &str) -> Result<PathBuf, String> {
        let outside = || {
            format!(
                "\"{path}\" lies outside the project, which is {}",
                self.root.display()
            )
        };
        let whole = self.root.join(path);
        // What does not exist yet has no links to follow. Its nearest folder that does exist decides.
        let (mut there, mut missing) = (whole.as_path(), vec![]);
        let real = loop {
            match there.canonicalize() {
                Ok(real) => break real,
                // A link to nothing: whatever is made there would be made where it points.
                Err(_) if there.symlink_metadata().is_ok() => return Err(outside()),
                Err(_) => {
                    // There is no name if it ends in "..".
                    missing.push(there.file_name().ok_or_else(outside)?);
                    there = there.parent().ok_or_else(outside)?;
                }
            }
        };
        let within = real.strip_prefix(&self.root).map_err(|_| outside())?;
        let within: PathBuf = within.iter().chain(missing.into_iter().rev()).collect();
        match within.as_os_str().is_empty() {
            true => Ok(".".into()),
            false => Ok(within),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Folder {
    folder: String,
}

fn read<T: serde::de::DeserializeOwned>(given: Value) -> Result<T, String> {
    serde_json::from_value(given).map_err(|e| e.to_string().replace('`', "\""))
}

fn failed(id: Option<&Value>, fault: Fault) -> Value {
    let mut error = json!({ "code": fault.code, "message": fault.text });
    if !fault.data.is_null() {
        error["data"] = fault.data;
    }
    let mut out = json!({ "jsonrpc": "2.0", "error": error });
    if let Some(id) = id {
        out["id"] = id.clone();
    }
    out
}

fn lost(uri: &str) -> Fault {
    Fault {
        data: json!({ "uri": uri }),
        ..fault(INVALID, "Resource not found")
    }
}

fn said(text: &str, wrong: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": wrong })
}

fn shown(text: &str, png: &[u8]) -> Value {
    let picture = json!({ "type": "image", "data": bytes::base64(png), "mimeType": "image/png" });
    json!({ "content": [{ "type": "text", "text": text }, picture], "isError": false })
}

/// What sends an agent on that would stop too early.
fn unfinished(folder: &Path, report: &Report) -> Option<String> {
    let count = &report.drawn.first()?.count;
    // What comes after a picture has what the picture has.
    if folder.join(bonekit_core::PICTURE).is_file() {
        return None;
    }
    let wanted = match is_small() {
        _ if is_flat_mascot(folder) => FINISHED_FLAT,
        true => FINISHED_SMALL,
        false => FINISHED,
    };
    let thin = count.shapes < wanted.shapes || count.colours < wanted.colours;
    thin.then(|| {
        format!(
            "This new character is not finished: it has {} shapes and {} colours, and a finished one has at least {} and {}. Go on as guide says with the topic character, the face first, two or three parts at a time. Stop here only if the person asked for a simple one",
            count.shapes, count.colours, wanted.shapes, wanted.colours
        )
    })
}

/// One that is drawn in flat shapes on purpose, as the recipe allows it for a mascot.
fn is_flat_mascot(folder: &Path) -> bool {
    let read = |file| std::fs::read_to_string(folder.join(file)).unwrap_or_default();
    let (data, drawing) = (read("character.toml"), read("drawing.svg"));
    let mut lines = data.lines().map(|line| line.replace(' ', ""));
    let finish = bonekit_core::finish(&drawing);
    lines.any(|line| line.starts_with("kind=\"mascot\""))
        && !drawing.contains("data-line=\"")
        && finish.is_some_and(|f| !f.gradient && !f.outline)
}

fn about() -> Value {
    json!({ "name": "bonekit", "version": env!("CARGO_PKG_VERSION") })
}

fn abilities() -> Value {
    json!({ "tools": {}, "resources": {}, "extensions": { "io.modelcontextprotocol/skills": {} } })
}

fn tools() -> Value {
    let folder = json!({ "type": "string", "description": "Folder of the character, as a path inside the project" });
    let tool = |name, text, properties: Value, required: &[&str], hints: Value| {
        json!({
            "name": name,
            "description": text,
            "inputSchema": { "type": "object", "properties": properties, "required": required, "additionalProperties": false },
            "annotations": hints,
        })
    };
    let topics: Vec<_> = guide::topics().collect();
    let names: Vec<_> = bonekit_core::FINISHED.iter().map(|f| f.name).collect();
    let each = bonekit_core::FINISHED
        .iter()
        .map(|f| format!("{} ({})", f.name, f.what));
    let finished = format!(
        "A finished component for a web page, to use as it is or in other colours: {}",
        each.collect::<Vec<_>>().join("; ")
    );
    let fonts: Vec<_> = bonekit_words::FACES.iter().map(|f| f.name).collect();
    let looks = bonekit_words::FACES.iter();
    let looks = looks.map(|f| format!("{}: {}", f.name, f.about));
    let looks = format!("Inter without it. {}", looks.collect::<Vec<_>>().join("; "));
    let moves: Vec<_> = bonekit_moves::all().iter().map(|m| &m.id).collect();
    let sizes = bonekit_moves::Size::ALL.map(|s| s.name());
    let speeds = bonekit_moves::Speed::ALL.map(|s| s.name());
    let reads = json!({ "readOnlyHint": true, "openWorldHint": false });
    json!([
        tool(
            "guide",
            "How to make a character. Without a topic: the way of working. Call this first, before you draw or change anything. Then the one recipe that fits the wish: face, gesture, walk, strike, leap, character, cut or peek.",
            json!({ "topic": { "type": "string", "enum": topics, "description": "The recipe for the wish, or rules to look up" } }),
            &[],
            reads.clone(),
        ),
        tool(
            "new",
            "Makes a folder with a small character on two legs that already has every movement of a game, or with mascot: a small mascot that stands, waves, cheers, nods and talks, or that is the picture you name. With from: a finished switch, checkbox, slider, loader, icon or button with a character for a web page, and the HTML that puts it there. With ui: a small switch or loader to draw your own over. Never changes a folder that exists. Refused where the project itself is the folder of a character.",
            json!({
                "folder": folder,
                "mascot": { "type": "boolean", "description": "For a mascot, as for a web page or a brand: it stands and plays clips by name, and does not walk, jump or fight" },
                "ui": { "type": "string", "enum": ["switch", "loader"], "description": "For a drawn thing in a web page, still until something happens. An icon or another drawn control begins with one of the two as well. A plain button is made with CSS and not here" },
                "from": { "type": "string", "enum": names, "description": finished },
                "picture": { "type": "string", "description": "With mascot: a PNG of the project that shows the character. The mascot then begins as this picture, traced into shapes, and not as the small figure" },
            }),
            &["folder"],
            json!({ "readOnlyHint": false, "destructiveHint": false, "openWorldHint": false }),
        ),
        tool(
            "check",
            "Finds every mistake in both files, with its line and what would be right, and hints about oversights. Takes drawing.svg without a character.toml too. Counts the shapes and colours of every part. Writes nothing.",
            json!({ "folder": folder }),
            &["folder"],
            reads.clone(),
        ),
        tool(
            "look",
            "Shows the character as a game draws it, as a picture and in words. Without clip: as drawn, and every clip and lasting state once. With clip: that one moment by moment, or up to four clips on one sheet, each in its row. The words also name the values and who gives their numbers, what [on] answers, the marks of the clips and what follows the pointer, and end with the hints of check. The folder \"examples\" shows the finish that is expected, of characters and of drawn things for a page. With an .mp4 or .mov film of the project instead of the folder: moments of the film with their seconds, to imitate a movement. A folder with drawing.svg and no character.toml is just a drawing, and is shown whole; with part, one part of it large.",
            json!({
                "folder": { "type": "string", "description": "Folder of the character, or the file of a film, as a path inside the project" },
                "clip": { "type": "string", "description": "Name of a clip, such as attack, or up to four, such as walk,run,attack. A lasting state is state.on, value.fill shows a value at numbers from 0 to 1 side by side, and follow shows what follows the pointer, in up to eight directions" },
                "moments": { "type": "integer", "minimum": 1, "maximum": 50, "description": "How many moments of the clip or film, 8 without it. Of a clip, 1 shows the most telling one. Of several clips 5 each, and no more" },
                "size": { "type": "integer", "minimum": 100, "maximum": 1000, "description": "Px of each moment, 320 without it. 900 with moments 1 to judge the face" },
                "from": { "type": "number", "minimum": 0, "description": "Second at which the moments of a film begin" },
                "to": { "type": "number", "minimum": 0, "description": "Second at which they end, at most 10 later" },
                "joints": { "type": "boolean", "description": "Names every joint, adds a ruler in the units of the drawing, and gives the places as numbers" },
                "left": { "type": "boolean", "description": "Facing left" },
                "picture": { "type": "boolean", "description": "Only the picture that the character is made after, picture.png in its folder, and the drawing beside it, large, with how much they look the same. Goes with joints and size" },
                "part": { "type": "string", "description": "Only this part of drawing.svg, by its id, large and with what lies around it, as the file has it. Goes with size. 800 px without it" },
            }),
            &["folder"],
            reads,
        ),
        tool(
            "move",
            "Ready-made movements, such as a wave, a nod, a cheer, sad, angry, a laugh, a sneeze, dizzy or a wobble. Without movement: which ones this character can make, and why it cannot make the others. With movement: writes it into character.toml as a clip, fitted to the joints and the pose of the character, and says its name. Angry, laugh, sneeze and dizzy also draw the mouth and eyes that they need into drawing.svg. Begin with one of these where it comes near to what is wanted, look at it, and then change its keys until it belongs to this character. Never overwrites a clip.",
            json!({
                "folder": folder,
                "movement": { "type": "string", "enum": moves, "description": "Which one is written. Without it nothing is written" },
                "arm": { "type": "string", "enum": ["left", "right"], "description": "Which arm does it, as seen in the picture. Without it the one that is seen best" },
                "size": { "type": "string", "enum": sizes, "description": "How far it swings" },
                "speed": { "type": "string", "enum": speeds },
            }),
            &["folder"],
            json!({ "readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false }),
        ),
        tool(
            "recolor",
            "Lets the character pass over to another colour in one clip, and back: red when it is angry, blue when it is cold. Use it for every such wish, and never change the colours of the drawing for it, which would change every clip. Makes the second drawing of each part that has the main colour, with its eyelids, hides it in [rest], and writes the keys of its opacity into this clip, in one step that leaves both files whole. Every other clip stays as it is. The clip has to be there. Said again for the same clip, it makes the colour anew.",
            json!({
                "folder": folder,
                "clip": { "type": "string", "description": "The clip that it passes over in, such as angry" },
                "color": { "type": "string", "description": "The new colour, such as #E8303A. Lighter and darker shades of the old one go with it" },
                "parts": { "type": "array", "items": { "type": "string" }, "description": "Only these parts, such as [\"head\"] for a face that gets red. Without it the whole character, as far as it has the main colour" },
                "from": { "type": "number", "minimum": 0, "description": "Second of the clip at which it begins. 0 without it" },
                "to": { "type": "number", "minimum": 0, "description": "Second at which the old colour is back. The end of the clip without it" },
                "stay": { "type": "boolean", "description": "Stays in the new colour until the clip ends" },
            }),
            &["folder", "clip", "color"],
            json!({ "readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false }),
        ),
        tool(
            "text",
            "Writes words into drawing.svg: a label, a title, a number. Use it for all words, and never draw letters yourself. They become shapes, one for each letter, so everything shows them, and they can be written again: with the id of words that are there, it changes what they say or how, and their place, colour and movement stay. Says where they are. The person changes them in the editor too.",
            json!({
                "folder": folder,
                "words": { "type": "string", "description": "What they say. A new line begins a new line. Not needed to change only the look of words that are there" },
                "id": { "type": "string", "description": "Name of the group. If words with it are there, they are changed, and everything that is left out here stays as it is" },
                "at": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2, "description": "x and y in the units of the drawing: x as align says, y the line on which the letters of the first line stand. Needed for new words" },
                "size": { "type": "number", "description": "Of the font, in the units of the drawing. Capitals are about 0.7 of it high. Needed for new words" },
                "align": { "type": "string", "enum": ["left", "center", "right"], "description": "What of each line is at x. left without it, center for a button" },
                "font": { "type": "string", "enum": fonts, "description": looks },
                "weight": { "type": "number", "description": "400 is usual, 700 is bold. The nearest that the font has is taken" },
                "spacing": { "type": "number", "description": "More room between the letters, or less, in the units of the drawing" },
                "fill": { "type": "string", "description": "Colour, such as #FFFFFF. #17181B without it" },
                "into": { "type": "string", "description": "Id of the group that new words go into, such as the part that they move with" },
                "anew": { "type": "boolean", "description": "Writes them also where letters were changed by hand, which is lost then. Only after the person has agreed" },
            }),
            &["folder"],
            json!({ "readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false }),
        ),
        tool(
            "build",
            "Writes <name>.bonekit, the file that a game loads. Replaces an older one.",
            json!({ "folder": folder, "into": { "type": "string", "description": "Folder of the project for the file. Without it, the folder of the character" } }),
            &["folder"],
            json!({ "readOnlyHint": false, "idempotentHint": true, "openWorldHint": false }),
        ),
    ])
}

/// The files of the character, if the project is the folder of one, as in the chat of the editor. For an agent that reads
/// files only with a shell and has none, such as Codex there.
const OWN: [(&str, &str, &str); 2] = [
    (
        "bonekit://character.toml",
        "character.toml",
        "application/toml",
    ),
    ("bonekit://drawing.svg", "drawing.svg", "image/svg+xml"),
];

struct File {
    uri: &'static str,
    name: &'static str,
    kind: &'static str,
    bytes: &'static [u8],
}

/// The skill for programs that know the skills extension (SEP-2640). The same text as the tool `guide` gives.
const SKILL: [File; 2] = [
    File {
        uri: "skill://bonekit/SKILL.md",
        name: "SKILL.md",
        kind: "text/markdown",
        bytes: guide::SKILL.as_bytes(),
    },
    File {
        uri: "skill://bonekit/examples.png",
        name: "examples.png",
        kind: "image/png",
        bytes: guide::EXAMPLES,
    },
];

fn skill() -> Value {
    let one = |f: &File| {
        let digest = format!("sha256:{}", bytes::sha256(f.bytes));
        json!({ "uri": f.uri, "digest": digest, "size": f.bytes.len() })
    };
    json!({
        "uri": SKILL[0].uri,
        "frontmatter": guide::head().collect::<std::collections::BTreeMap<_, _>>(),
        "resources": SKILL.iter().map(one).collect::<Vec<_>>(),
    })
}
