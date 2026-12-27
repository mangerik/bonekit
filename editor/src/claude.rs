//! Claude Code in its own words: `claude` as its maker installs it, on the sign-in that it has, without a program
//! between it and the editor. It writes one JSON message per line, as the Agent Client Protocol does, but others. Here
//! they become those of the protocol and back, so that the chat knows only one language.
//!
//! These lines are what the SDK of its maker reads and writes. They were read off `claude` 2.1.354; what is not known
//! here is left out.

use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::acp::{Heard, Tongue, own_error, update};

/// Not signed in, in the protocol.
const SIGNED_OUT: i64 = -32000;
/// What the editor asks before everything else.
const HELLO: &str = "hello";

#[derive(Default)]
pub struct Claude {
    session: String,
    /// The question of the chat that began the conversation, while it is open, and whether what was said is repeated.
    begins: Option<(Value, bool)>,
    /// The open message of the person.
    prompt: Option<Value>,
    stops: bool,
    model: String,
    models: Vec<Value>,
    /// Models that were asked for, with the question of the chat.
    sets: HashMap<String, (Value, String)>,
    asked: usize,
    /// What it wants to do, by its question.
    wants: HashMap<String, Value>,
    /// The name of each tool that it has called.
    tools: HashMap<String, String>,
    /// The message whose words came in pieces already.
    streamed: String,
    /// Words that no model has written, and whether they say that nobody is signed in.
    notice: Option<(String, bool)>,
}

impl Tongue for Claude {
    fn say(&mut self, message: &Value) -> Heard {
        let (id, params) = (&message["id"], &message["params"]);
        match message["method"].as_str() {
            // It starts only once it is known which conversation it is about.
            Some("initialize") => Heard::back(json!({ "id": id, "result": {
                "protocolVersion": 1,
                "agentCapabilities": {
                    "promptCapabilities": { "image": true },
                    "loadSession": true,
                    "sessionCapabilities": { "resume": {}, "systemPrompt": {} },
                },
            } })),
            Some(way @ ("session/new" | "session/resume" | "session/load")) => {
                self.begins = Some((id.clone(), way == "session/load"));
                let again = params["sessionId"].as_str();
                self.session = again.map_or_else(new_name, String::from);
                let request = json!({ "subtype": "initialize" });
                Heard {
                    start: Some(arguments(params, &self.session, again.is_some())),
                    out: vec![ask(HELLO, request)],
                    back: vec![],
                }
            }
            Some("session/set_config_option") => {
                self.asked += 1;
                let name = format!("model {}", self.asked);
                let model = params["value"].as_str().unwrap_or_default();
                let mut request = json!({ "subtype": "set_model" });
                if model != "default" {
                    request["model"] = model.into();
                }
                self.sets.insert(name.clone(), (id.clone(), model.into()));
                Heard::out(ask(&name, request))
            }
            Some("session/prompt") => {
                self.prompt = Some(id.clone());
                self.stops = false;
                self.notice = None;
                let blocks = params["prompt"].as_array().into_iter().flatten();
                let content: Vec<Value> = blocks
                    .map(|b| match b["type"].as_str() {
                        Some("image") => json!({ "type": "image", "source": {
                            "type": "base64", "media_type": b["mimeType"], "data": b["data"],
                        } }),
                        _ => b.clone(),
                    })
                    .collect();
                Heard::out(json!({
                    "type": "user",
                    "message": { "role": "user", "content": content },
                    "parent_tool_use_id": null,
                }))
            }
            Some("session/cancel") => {
                self.stops = true;
                Heard::out(ask("stop", json!({ "subtype": "interrupt" })))
            }
            Some(_) => Heard::default(),
            // The answer to a question of ours whether it may.
            None => {
                let name = id.as_str().unwrap_or_default();
                let Some(input) = self.wants.remove(name) else {
                    return Heard::default();
                };
                let chosen = &message["result"]["outcome"]["optionId"];
                let answer = match chosen == "allow" {
                    true => json!({ "behavior": "allow", "updatedInput": input }),
                    false => json!({
                        "behavior": "deny",
                        "message": "The person or the editor has refused this. Go on without it.",
                    }),
                };
                Heard::out(json!({ "type": "control_response", "response": {
                    "subtype": "success", "request_id": name, "response": answer,
                } }))
            }
        }
    }

    fn hear(&mut self, message: &Value) -> Heard {
        match message["type"].as_str() {
            Some("control_response") => self.answered(&message["response"]),
            Some("control_request") => self.asks(message),
            Some("stream_event") => self.piece(message),
            Some("assistant" | "user") => Heard::all(self.whole(message, false)),
            Some("result") => self.ended(message),
            // How it is doing, and what the hooks of the person say.
            _ => Heard::default(),
        }
    }
}

impl Claude {
    fn answered(&mut self, response: &Value) -> Heard {
        let name = response["request_id"].as_str().unwrap_or_default();
        let failed = response["error"].as_str();
        if name == HELLO {
            let Some((id, repeats)) = self.begins.take() else {
                return Heard::default();
            };
            if let Some(why) = failed {
                return Heard::back(own_error(&id, -32603, why));
            }
            let about = &response["response"];
            let models = about["models"].as_array().into_iter().flatten();
            self.models = models
                .map(|m| json!({ "value": m["value"], "name": m["displayName"] }))
                .collect();
            self.model = "default".into();
            let mut result = json!({ "sessionId": self.session, "configOptions": self.options() });
            // It was started in the mode that asks. Only a rule of a company could put it in another.
            let mode = about["current_permission_mode"].as_str();
            if let Some(mode) = mode.filter(|m| *m != "default") {
                result["modes"] = json!({ "currentModeId": mode, "availableModes": [] });
            }
            let mut back = if repeats { self.earlier() } else { vec![] };
            back.push(json!({ "id": id, "result": result }));
            return Heard::all(back);
        }
        let Some((id, model)) = self.sets.remove(name) else {
            return Heard::default();
        };
        if let Some(why) = failed {
            return Heard::back(own_error(&id, -32603, why));
        }
        self.model = model;
        Heard::back(json!({ "id": id, "result": { "configOptions": self.options() } }))
    }

    /// The choice of models, as the protocol has it.
    fn options(&self) -> Value {
        if self.models.is_empty() {
            return json!([]);
        }
        json!([{
            "id": "model", "category": "model", "name": "Model", "type": "select",
            "currentValue": self.model, "options": self.models,
        }])
    }

    /// It asks whether it may.
    fn asks(&mut self, message: &Value) -> Heard {
        let (name, request) = (&message["request_id"], &message["request"]);
        if request["subtype"] != "can_use_tool" {
            return Heard::out(json!({ "type": "control_response", "response": {
                "subtype": "error", "request_id": name, "error": "this editor does not offer it",
            } }));
        }
        let input = &request["input"];
        let key = name.as_str().unwrap_or_default();
        self.wants.insert(key.into(), input.clone());
        let mut call = describe(request["tool_name"].as_str().unwrap_or_default(), input);
        call["toolCallId"] = request["tool_use_id"].clone();
        // The place that it stumbles over itself counts too.
        if let (Some(place), Some(places)) = (
            request["blocked_path"].as_str(),
            call["locations"].as_array_mut(),
        ) {
            places.push(json!({ "path": place }));
        }
        let options = json!([
            { "optionId": "allow", "name": "Allow", "kind": "allow_once" },
            { "optionId": "refuse", "name": "Refuse", "kind": "reject_once" },
        ]);
        let params = json!({ "sessionId": self.session, "toolCall": call, "options": options });
        Heard::back(json!({ "id": name, "method": "session/request_permission", "params": params }))
    }

    /// Words as they are written, and a tool as soon as its name is there: a long change is written for a while.
    fn piece(&mut self, message: &Value) -> Heard {
        let event = &message["event"];
        // What a helper of the agent says is for the agent.
        let helper = !message["parent_tool_use_id"].is_null();
        match event["type"].as_str() {
            Some("message_start") if !helper => {
                self.streamed = event["message"]["id"].as_str().unwrap_or_default().into();
                Heard::default()
            }
            Some("content_block_delta") if !helper && event["delta"]["type"] == "text_delta" => {
                Heard::back(self.words(&self.streamed, &event["delta"]["text"]))
            }
            Some("content_block_start") if event["content_block"]["type"] == "tool_use" => {
                Heard::back(self.call(&event["content_block"], "pending"))
            }
            _ => Heard::default(),
        }
    }

    fn words(&self, from: &str, text: &Value) -> Value {
        let content = json!({ "type": "text", "text": text });
        update(
            json!({ "sessionUpdate": "agent_message_chunk", "messageId": from, "content": content }),
        )
    }

    fn call(&mut self, block: &Value, status: &str) -> Value {
        let name = block["name"].as_str().unwrap_or_default();
        let id = block["id"].as_str().unwrap_or_default();
        self.tools.insert(id.into(), name.into());
        let mut call = describe(name, &block["input"]);
        call["sessionUpdate"] = "tool_call".into();
        call["toolCallId"] = id.into();
        call["status"] = status.into();
        update(call)
    }

    /// A message that is complete, live or `kept` in its record of an earlier conversation.
    fn whole(&mut self, message: &Value, kept: bool) -> Vec<Value> {
        let inner = &message["message"];
        let from = inner["id"].as_str().unwrap_or_default();
        let helper = !message["parent_tool_use_id"].is_null();
        let person = message["type"] == "user";
        let mut out = vec![];
        // Claude Code writes notes of its own in the place of the person.
        let own = |t: &&str| person && kept && !t.starts_with('<') && !t.starts_with("[Request ");
        out.extend(inner["content"].as_str().filter(own).map(said));
        for block in inner["content"].as_array().into_iter().flatten() {
            let text = block["text"].as_str().unwrap_or_default();
            match block["type"].as_str() {
                Some("text") if person => out.extend(Some(text).filter(own).map(said)),
                Some("text") if helper => {}
                Some("text") if inner["model"] == "<synthetic>" => {
                    let signed_out = message["error"] == "authentication_failed";
                    self.notice = Some((text.into(), signed_out));
                }
                Some("text") if kept || from != self.streamed => {
                    out.push(self.words(from, &block["text"]));
                }
                Some("tool_use") => out.push(self.call(block, "in_progress")),
                Some("tool_result") => out.push(self.done(block)),
                _ => {}
            }
        }
        out
    }

    /// What came of a tool.
    fn done(&self, block: &Value) -> Value {
        let id = block["tool_use_id"].as_str().unwrap_or_default();
        let failed = block["is_error"] == true;
        let status = if failed { "failed" } else { "completed" };
        let mut news =
            json!({ "sessionUpdate": "tool_call_update", "toolCallId": id, "status": status });
        let name = self.tools.get(id).map_or("", |n| &n[..]);
        // Of a change its lines are worth more than the word that it is done.
        if kind(name) != "edit" {
            let one = |b: &Value| {
                let content = match b["type"].as_str()? {
                    "text" => json!({ "type": "text", "text": b["text"] }),
                    "image" => json!({
                        "type": "image", "data": b["source"]["data"], "mimeType": b["source"]["media_type"],
                    }),
                    _ => return None,
                };
                Some(json!({ "type": "content", "content": content }))
            };
            news["content"] = match &block["content"] {
                Value::String(text) => one(&json!({ "type": "text", "text": text }))
                    .into_iter()
                    .collect(),
                Value::Array(all) => all.iter().filter_map(one).collect(),
                _ => json!([]),
            };
        }
        update(news)
    }

    fn ended(&mut self, message: &Value) -> Heard {
        let failed = message["is_error"] == true;
        let why = || {
            let first = message["errors"][0].as_str();
            let why = first.or(message["result"].as_str());
            why.unwrap_or("it did not say why").to_string()
        };
        // Before it was ready: the conversation that it should take up is gone.
        if let Some((id, _)) = self.begins.take_if(|_| failed) {
            return Heard::back(own_error(&id, -32603, &why()));
        }
        let Some(id) = self.prompt.take() else {
            return Heard::default();
        };
        let notice = self.notice.take();
        let mut back = vec![];
        if let Some(cost) = message["total_cost_usd"].as_f64().filter(|c| *c > 0.0) {
            let cost = json!({ "amount": cost, "currency": "USD" });
            back.push(update(
                json!({ "sessionUpdate": "usage_update", "cost": cost }),
            ));
        }
        let reason = match (message["subtype"].as_str(), message["stop_reason"].as_str()) {
            _ if std::mem::take(&mut self.stops) => "cancelled",
            (Some("error_max_turns"), _) => "max_turn_requests",
            (_, Some("max_tokens")) => "max_tokens",
            (_, Some("refusal")) => "refusal",
            _ if failed => {
                let (text, signed_out) = notice.unwrap_or_else(|| (why(), false));
                let code = if signed_out { SIGNED_OUT } else { -32603 };
                back.push(own_error(&id, code, &text));
                return Heard::all(back);
            }
            _ => "end_turn",
        };
        back.extend(notice.map(|(text, _)| self.words("notice", &text.into())));
        back.push(json!({ "id": id, "result": { "stopReason": reason } }));
        Heard::all(back)
    }

    /// What was said in this conversation, from the record that Claude Code keeps in the folder of the person.
    fn earlier(&mut self) -> Vec<Value> {
        let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
        let home = || Some(std::env::home_dir()?.join(".claude"));
        let top = var("CLAUDE_CONFIG_DIR").map(PathBuf::from).or_else(home);
        // It is the name of a file, and comes from a file of the settings.
        let fits = |c: char| c.is_ascii_alphanumeric() || c == '-';
        if !self.session.chars().all(fits) {
            return vec![];
        }
        let name = format!("{}.jsonl", self.session);
        let folders = top.and_then(|top| std::fs::read_dir(top.join("projects")).ok());
        let files = folders
            .into_iter()
            .flatten()
            .flatten()
            .map(|f| f.path().join(&name));
        let Some(file) = files.into_iter().find_map(|f| std::fs::File::open(f).ok()) else {
            return vec![];
        };
        self.repeat(BufReader::new(file))
    }

    fn repeat(&mut self, record: impl BufRead) -> Vec<Value> {
        let mut out = vec![];
        for line in record.lines().map_while(Result::ok) {
            let Ok(message) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            let aside = ["isMeta", "isSidechain", "isCompactSummary"];
            if !aside.iter().any(|a| message[a] == true)
                && ["user", "assistant"].contains(&message["type"].as_str().unwrap_or_default())
            {
                out.extend(self.whole(&message, true));
            }
        }
        self.notice = None;
        out
    }
}

fn said(text: &str) -> Value {
    let content = json!({ "type": "text", "text": text });
    update(json!({ "sessionUpdate": "user_message_chunk", "content": content }))
}

fn ask(name: &str, request: Value) -> Value {
    json!({ "type": "control_request", "request_id": name, "request": request })
}

/// How it is started for a conversation. These rules stand above the settings of the person: it asks before it does
/// something, sees no server but that of Bonekit, and believes no settings in the folder of a character, which may come
/// from a stranger and could start programs.
fn arguments(params: &Value, session: &str, again: bool) -> Vec<String> {
    let servers = params["mcpServers"].as_array().into_iter().flatten();
    let servers = servers.map(|s| {
        let server =
            json!({ "type": "stdio", "command": s["command"], "args": s["args"], "env": {} });
        (s["name"].as_str().unwrap_or_default().to_string(), server)
    });
    let servers = json!({ "mcpServers": servers.collect::<serde_json::Map<_, _>>() });
    let mut out: Vec<String> = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--include-partial-messages",
        "--permission-prompt-tool",
        "stdio",
        "--permission-mode",
        "default",
        "--setting-sources",
        "user",
        "--strict-mcp-config",
    ]
    .map(String::from)
    .into();
    out.push(format!("--mcp-config={servers}"));
    // A question of its own in the terminal has no place here, nor has a mode that only plans: the way out of it is refused.
    let mut refused = vec!["AskUserQuestion", "EnterPlanMode"];
    let more = params.pointer("/_meta/claudeCode/options/disallowedTools");
    let more = more.and_then(Value::as_array).into_iter().flatten();
    refused.extend(more.filter_map(Value::as_str));
    out.push(format!("--disallowedTools={}", refused.join(",")));
    if let Some(intro) = params["systemPrompt"]["content"][0]["text"].as_str() {
        out.push(format!("--append-system-prompt={intro}"));
    }
    let way = if again { "--resume" } else { "--session-id" };
    out.push(format!("{way}={session}"));
    out
}

/// A name for a conversation, as Claude Code wants it: a random UUID.
fn new_name() -> String {
    // The keys of a new hasher are random.
    let some = || RandomState::new().hash_one(std::time::Instant::now());
    let (a, b) = (some(), some());
    format!(
        "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
        a >> 32,
        a >> 16 & 0xffff,
        a & 0xfff,
        b >> 48 & 0x3fff | 0x8000,
        b & 0xffff_ffff_ffff
    )
}

/// What a tool of Claude Code does, in the words of the protocol.
fn kind(name: &str) -> &'static str {
    match name {
        "Read" | "NotebookRead" => "read",
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => "edit",
        "Glob" | "Grep" | "LS" => "search",
        "Bash" | "PowerShell" => "execute",
        "WebFetch" | "WebSearch" => "fetch",
        "EnterPlanMode" | "ExitPlanMode" => "switch_mode",
        "TodoWrite" | "TaskCreate" | "TaskUpdate" | "TaskList" | "TaskGet" => "think",
        _ => "other",
    }
}

fn describe(name: &str, input: &Value) -> Value {
    let given = |name: &str| input[name].as_str();
    let kind = kind(name);
    let mut places: Vec<String> = ["file_path", "notebook_path", "path"]
        .iter()
        .filter_map(|n| Some(from_home(given(n)?)))
        .collect();
    // A pattern may lead out of the folder too.
    if let Some(pattern) = given("pattern").filter(|_| name == "Glob")
        && (pattern.contains("..")
            || pattern.starts_with(['/', '~', '\\'])
            || pattern.contains(':'))
    {
        places.push(from_home(pattern));
    }
    let title = match (name, given("pattern"), given("url"), given("query")) {
        ("Glob" | "Grep", Some(pattern), ..) => format!("Looked for {pattern}"),
        ("WebFetch", _, Some(url), _) => format!("Read {url}"),
        ("WebSearch", .., Some(query)) => format!("Searched the web for {query}"),
        _ => match name.strip_prefix("mcp__").and_then(|n| n.split_once("__")) {
            Some((server, tool)) => format!("{server}: {tool}"),
            None => name.into(),
        },
    };
    let places: Vec<Value> = places.iter().map(|p| json!({ "path": p })).collect();
    let mut out = json!({
        "name": name, "title": title, "kind": kind, "locations": places, "rawInput": input,
    });
    let old = given("old_string").map_or(Value::Null, Value::from);
    let new = given("new_string").or(given("content"));
    if let (Some(place), Some(new), "edit") = (given("file_path"), new, kind) {
        out["content"] = json!([{ "type": "diff", "path": place, "oldText": old, "newText": new }]);
    }
    out
}

/// It takes `~` for the folder of the person, so the editor has to as well.
fn from_home(path: &str) -> String {
    match (path.strip_prefix('~'), std::env::home_dir()) {
        (Some(rest), Some(home)) => format!("{}{rest}", home.display()),
        _ => path.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOLDER: &str = "/tmp/oren";

    /// One that has begun a conversation.
    fn begun() -> Claude {
        let mut claude = Claude::default();
        let new = json!({ "id": 2, "method": "session/new", "params": {
            "cwd": FOLDER,
            "mcpServers": [{ "name": "bonekit", "command": "/bin/bonekit", "args": ["mcp"] }],
            "systemPrompt": { "content": [{ "text": "You are in Bonekit" }] },
            "_meta": { "claudeCode": { "options": { "disallowedTools": ["Bash"] } } },
        } });
        let heard = claude.say(&new);
        let words = heard.start.unwrap();
        for word in [
            "--strict-mcp-config",
            "--append-system-prompt=You are in Bonekit",
            "--disallowedTools=AskUserQuestion,EnterPlanMode,Bash",
            &format!("--session-id={}", claude.session),
        ] {
            assert!(words.iter().any(|w| w == word), "{word}");
        }
        let mode = words.iter().position(|w| w == "--permission-mode").unwrap();
        assert_eq!(words[mode + 1], "default");
        let answer = json!({ "type": "control_response", "response": {
            "subtype": "success", "request_id": HELLO, "response": {
                "models": [{ "value": "default", "displayName": "Large 5" }],
                "current_permission_mode": "default",
            },
        } });
        let result = &claude.hear(&answer).back[0];
        assert_eq!(result["id"], 2);
        assert_eq!(result["result"]["sessionId"], claude.session);
        assert_eq!(
            result["result"]["configOptions"][0]["options"][0]["name"],
            "Large 5"
        );
        claude
    }

    fn prompt(claude: &mut Claude) {
        let block = json!({ "type": "text", "text": "hello" });
        let ask = json!({ "id": 3, "method": "session/prompt", "params": { "prompt": [block] } });
        assert_eq!(claude.say(&ask).out[0]["type"], "user");
    }

    #[test]
    fn names_a_conversation_as_a_uuid() {
        let (one, other) = (new_name(), new_name());
        assert_ne!(one, other);
        let sizes: Vec<usize> = one.split('-').map(str::len).collect();
        assert_eq!(sizes, [8, 4, 4, 4, 12]);
        assert_eq!(&one[14..15], "4");
        assert!("89ab".contains(&one[19..20]));
    }

    #[test]
    fn asks_before_a_change_and_passes_the_answer_on() {
        for (choice, behavior) in [("allow", "allow"), ("refuse", "deny")] {
            let mut claude = begun();
            prompt(&mut claude);
            let input = json!({ "file_path": "/tmp/oren/a", "old_string": "1", "new_string": "2" });
            let may = json!({ "type": "control_request", "request_id": "r1", "request": {
                "subtype": "can_use_tool", "tool_name": "Edit", "tool_use_id": "t1", "input": input,
                "blocked_path": "/etc/hosts",
            } });
            let asks = &claude.hear(&may).back[0];
            assert_eq!(asks["method"], "session/request_permission");
            let call = &asks["params"]["toolCall"];
            assert_eq!(call["kind"], "edit");
            // The editor sees every place that it is about.
            assert_eq!(
                call["locations"],
                json!([{ "path": "/tmp/oren/a" }, { "path": "/etc/hosts" }])
            );
            let outcome = json!({ "outcome": { "outcome": "selected", "optionId": choice } });
            let said = &claude.say(&json!({ "id": "r1", "result": outcome })).out[0];
            assert_eq!(said["response"]["request_id"], "r1");
            assert_eq!(said["response"]["response"]["behavior"], behavior);
        }
    }

    #[test]
    fn says_that_nobody_is_signed_in() {
        let mut claude = begun();
        prompt(&mut claude);
        let text = json!([{ "type": "text", "text": "Not logged in" }]);
        let notice = json!({
            "type": "assistant", "error": "authentication_failed", "message": { "model": "<synthetic>", "content": text },
        });
        assert!(claude.hear(&notice).back.is_empty());
        let end = json!({ "type": "result", "subtype": "success", "is_error": true });
        let error = &claude.hear(&end).back[0]["error"];
        assert_eq!(error["code"], SIGNED_OUT);
    }

    #[test]
    fn stops_and_says_so() {
        let mut claude = begun();
        prompt(&mut claude);
        let stop = claude.say(&json!({ "method": "session/cancel", "params": {} }));
        assert_eq!(stop.out[0]["request"]["subtype"], "interrupt");
        let end =
            json!({ "type": "result", "subtype": "error_during_execution", "is_error": true });
        assert_eq!(
            claude.hear(&end).back[0]["result"]["stopReason"],
            "cancelled"
        );
    }

    #[test]
    fn repeats_what_was_said_without_the_notes_of_the_program() {
        let record = [
            json!({ "type": "user", "message": { "content": "make it nod" } }),
            json!({ "type": "user", "isMeta": true, "message": { "content": "a note" } }),
            json!({ "type": "user", "message": { "content": "<command-name>/clear</command-name>" } }),
            json!({ "type": "assistant", "message": { "id": "m1", "content": [{ "type": "text", "text": "Done." }] } }),
            json!({ "type": "assistant", "isSidechain": true, "message": { "id": "m2", "content": [{ "type": "text", "text": "aside" }] } }),
        ];
        let record = record.map(|m| m.to_string()).join("\n") + "\nbroken";
        let all = Claude::default().repeat(record.as_bytes());
        let texts: Vec<&Value> = all
            .iter()
            .map(|m| &m["params"]["update"]["content"]["text"])
            .collect();
        assert_eq!(texts, ["make it nod", "Done."]);
    }

    #[test]
    fn a_pattern_that_leads_out_counts_as_a_place() {
        for (pattern, places) in [("*.svg", 0), ("../*", 1), ("/etc/*", 1), ("~/x", 1)] {
            let call = describe("Glob", &json!({ "pattern": pattern }));
            assert_eq!(
                call["locations"].as_array().unwrap().len(),
                places,
                "{pattern}"
            );
        }
    }
}
