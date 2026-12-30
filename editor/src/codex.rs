//! Codex in its own words: `codex app-server`, which its maker made for editors, on the sign-in that it has, without a
//! program between it and the editor. It speaks JSON-RPC, as the Agent Client Protocol does, but with other questions.
//! Here they become those of the protocol and back, so that the chat knows only one language.
//!
//! The names are those of the schema that `codex app-server generate-json-schema` writes, read off 0.178.0.

use std::collections::HashMap;
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::acp::{
    BESIDE, Heard, NOT_BEGUN, Tongue, Unknown, codex_rules, own_error, servers_in, unknown_servers,
    update,
};

/// Not signed in, in the protocol.
const SIGNED_OUT: i64 = -32000;

/// What an answer belongs to.
enum Asked {
    Hello(Value),
    Account,
    Models,
    Settings,
    /// Begun, or taken up again.
    Thread,
    Turn,
    Stop,
}

/// A conversation that is about to begin.
struct Begins {
    /// The question of the chat.
    id: Value,
    method: &'static str,
    params: Value,
    /// What was said is repeated.
    repeats: bool,
}

/// How the answer to a question of its own is written.
enum Wants {
    /// `accept` or `decline`.
    Decision,
    /// The same for a tool of a server.
    Action,
}

#[derive(Default)]
pub struct Codex {
    last: u64,
    open: HashMap<u64, Asked>,
    begins: Option<Begins>,
    folder: String,
    /// What it has to know before the next message.
    first: Option<Value>,
    thread: String,
    turn: String,
    /// The open message of the person.
    prompt: Option<Value>,
    stops: bool,
    /// All that it offers, as it describes them.
    models: Vec<Value>,
    model: String,
    /// The person has chosen it.
    chosen: bool,
    /// What it does and has not done yet.
    items: HashMap<String, Value>,
    /// The words that came in pieces already.
    streamed: String,
    wants: HashMap<String, (Value, Wants)>,
}

impl Tongue for Codex {
    fn say(&mut self, message: &Value) -> Heard {
        let (id, params) = (&message["id"], &message["params"]);
        match message["method"].as_str() {
            Some("initialize") => {
                let about = json!({ "clientInfo": params["clientInfo"] });
                self.ask(Asked::Hello(id.clone()), "initialize", about)
            }
            Some(way @ ("session/new" | "session/resume" | "session/load")) => {
                let mut wish = thread(params);
                self.folder = params["cwd"].as_str().unwrap_or_default().into();
                let again = way != "session/new";
                if again {
                    wish["threadId"] = params["sessionId"].clone();
                    // It keeps the instructions with which the conversation began, and does not read these.
                    self.first = Some(wish["developerInstructions"].clone());
                }
                self.begins = Some(Begins {
                    id: id.clone(),
                    method: if again {
                        "thread/resume"
                    } else {
                        "thread/start"
                    },
                    params: wish,
                    repeats: way == "session/load",
                });
                self.ask(Asked::Account, "account/read", json!({}))
            }
            Some("session/set_config_option") => {
                self.model = params["value"].as_str().unwrap_or_default().into();
                self.chosen = true;
                Heard::back(json!({ "id": id, "result": { "configOptions": self.options() } }))
            }
            Some("session/prompt") => {
                self.prompt = Some(id.clone());
                self.stops = false;
                self.turn.clear();
                let blocks = params["prompt"].as_array().into_iter().flatten();
                let text =
                    |text: &Value| json!({ "type": "text", "text": text, "text_elements": [] });
                let first = self.first.take().filter(Value::is_string);
                let first = first.iter().map(text);
                let input: Vec<Value> = first
                    .chain(blocks.map(|b| match b["type"].as_str() {
                        Some("image") => {
                            let text = |name: &str| b[name].as_str().unwrap_or_default();
                            let url = format!("data:{};base64,{}", text("mimeType"), text("data"));
                            json!({ "type": "image", "url": url })
                        }
                        _ => text(&b["text"]),
                    }))
                    .collect();
                let mut turn = json!({ "threadId": self.thread, "input": input });
                if self.chosen {
                    turn["model"] = self.model.clone().into();
                    // How long the model before was to think may be more than this one can.
                    let model = self.models.iter().find(|m| m["model"] == self.model);
                    if let Some(effort) = model.map(|m| &m["defaultReasoningEffort"]) {
                        turn["effort"] = effort.clone();
                    }
                }
                self.ask(Asked::Turn, "turn/start", turn)
            }
            Some("session/cancel") => {
                self.stops = true;
                self.interrupt()
            }
            Some(_) => Heard::default(),
            // The answer to a question of ours whether it may.
            None => {
                let Some((id, wants)) = self.wants.remove(&id.to_string()) else {
                    return Heard::default();
                };
                let allow = message["result"]["outcome"]["optionId"] == "allow";
                let word = if allow { "accept" } else { "decline" };
                let result = match wants {
                    Wants::Decision => json!({ "decision": word }),
                    Wants::Action => json!({ "action": word, "content": null, "_meta": null }),
                };
                Heard::out(json!({ "id": id, "result": result }))
            }
        }
    }

    fn hear(&mut self, message: &Value) -> Heard {
        let params = &message["params"];
        let Some(method) = message["method"].as_str() else {
            let asked = message["id"].as_u64().and_then(|id| self.open.remove(&id));
            return match (asked, message.get("error")) {
                (None, _) => Heard::default(),
                (Some(asked), Some(error)) => self.failed(asked, error),
                (Some(asked), None) => self.answered(asked, &message["result"]),
            };
        };
        if let Some(id) = message.get("id") {
            return self.asks(id, method, params);
        }
        if method == BESIDE {
            let why = no_change(params.as_str().unwrap_or_default(), &self.folder);
            return Heard::all(why.map(|why| self.did_not_work(&why)).into_iter().collect());
        }
        // A helper of the agent has a conversation of its own.
        if params["threadId"]
            .as_str()
            .is_some_and(|t| t != self.thread)
        {
            return Heard::default();
        }
        match method {
            "turn/started" => {
                self.turn = params["turn"]["id"].as_str().unwrap_or_default().into();
                // The person was quicker.
                match self.stops {
                    true => self.interrupt(),
                    false => Heard::default(),
                }
            }
            "item/started" => Heard::all(self.item(&params["item"], false)),
            "item/completed" => Heard::all(self.item(&params["item"], true)),
            "item/agentMessage/delta" => {
                self.streamed = params["itemId"].as_str().unwrap_or_default().into();
                Heard::back(words(&params["itemId"], &params["delta"]))
            }
            "turn/completed" => self.ended(&params["turn"]),
            _ => Heard::default(),
        }
    }
}

impl Codex {
    fn ask(&mut self, what: Asked, method: &str, params: Value) -> Heard {
        self.last += 1;
        self.open.insert(self.last, what);
        Heard::out(json!({ "id": self.last, "method": method, "params": params }))
    }

    /// Only a turn that has a name can be stopped.
    fn interrupt(&mut self) -> Heard {
        if self.turn.is_empty() {
            return Heard::default();
        }
        let params = json!({ "threadId": self.thread, "turnId": self.turn });
        self.ask(Asked::Stop, "turn/interrupt", params)
    }

    fn answered(&mut self, asked: Asked, result: &Value) -> Heard {
        match asked {
            Asked::Hello(id) => Heard {
                start: None,
                out: vec![json!({ "method": "initialized" })],
                back: vec![json!({ "id": id, "result": {
                    "protocolVersion": 1,
                    "agentCapabilities": {
                        "promptCapabilities": { "image": true },
                        "loadSession": true,
                        "sessionCapabilities": { "resume": {}, "systemPrompt": {} },
                    },
                } })],
            },
            Asked::Account => {
                if result["account"].is_null() && result["requiresOpenaiAuth"] == true {
                    let begins = self.begins.take();
                    let error = |b: Begins| own_error(&b.id, SIGNED_OUT, "not signed in");
                    return Heard::all(begins.map(error).into_iter().collect());
                }
                self.ask(Asked::Models, "model/list", json!({}))
            }
            Asked::Models => {
                let all = result["data"].as_array().into_iter().flatten();
                self.models = all.filter(|m| m["hidden"] != true).cloned().collect();
                self.begin()
            }
            Asked::Settings => match servers_in(&result["config"], "mcp_servers") {
                Some(theirs) => self.start(&theirs),
                None => self.unknown(),
            },
            Asked::Thread => {
                let Some(begins) = self.begins.take() else {
                    return Heard::default();
                };
                let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
                self.thread = text(&result["thread"]["id"]);
                self.model = text(&result["model"]);
                let mut back = vec![];
                if begins.repeats {
                    let turns = result["thread"]["turns"].as_array().into_iter().flatten();
                    for item in turns.flat_map(|t| t["items"].as_array().into_iter().flatten()) {
                        back.extend(self.item(item, true));
                    }
                }
                back.push(json!({ "id": begins.id, "result": {
                    "sessionId": self.thread, "configOptions": self.options(),
                } }));
                Heard::all(back)
            }
            Asked::Turn | Asked::Stop => Heard::default(),
        }
    }

    /// The settings of the person come first: their servers would be in the conversation too.
    fn begin(&mut self) -> Heard {
        let about = json!({ "cwd": self.folder });
        self.ask(Asked::Settings, "config/read", about)
    }

    fn start(&mut self, theirs: &[String]) -> Heard {
        let Some(begins) = &mut self.begins else {
            return Heard::default();
        };
        without_others(&mut begins.params["config"]["mcp_servers"], theirs);
        let (method, params) = (begins.method, begins.params.clone());
        self.ask(Asked::Thread, method, params)
    }

    /// Without the names the servers of the person would come along, so nothing begins.
    fn unknown(&mut self) -> Heard {
        let begins = self.begins.take();
        let why = unknown_servers("Codex", Unknown::NoAnswer);
        let error = |b: Begins| own_error(&b.id, NOT_BEGUN, &why);
        Heard::all(begins.map(error).into_iter().collect())
    }

    fn failed(&mut self, asked: Asked, error: &Value) -> Heard {
        let why = error["message"].as_str().unwrap_or("it did not say why");
        let id = match asked {
            Asked::Hello(id) => Some(id),
            // An older one may not know the question. The conversation itself says whether it can begin.
            Asked::Account | Asked::Models => return self.begin(),
            Asked::Settings => return self.unknown(),
            Asked::Thread => self.begins.take().map(|b| b.id),
            Asked::Turn => self.prompt.take(),
            Asked::Stop => None,
        };
        Heard::all(
            id.map(|id| own_error(&id, -32603, why))
                .into_iter()
                .collect(),
        )
    }

    /// The choice of models, as the protocol has it.
    fn options(&self) -> Value {
        if self.models.is_empty() {
            return json!([]);
        }
        let one = |m: &Value| json!({ "value": m["model"], "name": m["displayName"] });
        let all: Vec<Value> = self.models.iter().map(one).collect();
        json!([{
            "id": "model", "category": "model", "name": "Model", "type": "select",
            "currentValue": self.model, "options": all,
        }])
    }

    /// It asks whether it may.
    fn asks(&mut self, id: &Value, method: &str, params: &Value) -> Heard {
        let item = params["itemId"].as_str().unwrap_or_default();
        let known = self.items.get(item);
        let (call, wants) = match method {
            "item/fileChange/requestApproval" => {
                let mut call = known.map_or_else(|| json!({ "kind": "edit" }), describe);
                if let (Some(root), Some(places)) = (
                    params["grantRoot"].as_str(),
                    call["locations"].as_array_mut(),
                ) {
                    places.push(json!({ "path": root }));
                }
                call["toolCallId"] = item.into();
                (call, Wants::Decision)
            }
            "item/commandExecution/requestApproval" => {
                let command = params["command"].as_str().unwrap_or("a command");
                let call = json!({
                    "toolCallId": item, "kind": "execute", "title": command, "rawInput": { "command": command },
                });
                (call, Wants::Decision)
            }
            // Before it uses a tool. It does not say which call that is, but it is the open one of this server.
            "mcpServer/elicitation/request"
                if params["_meta"]["codex_approval_kind"] == "mcp_tool_call" =>
            {
                let open = self
                    .items
                    .values()
                    .filter(|i| i["type"] == "mcpToolCall" && i["server"] == params["serverName"]);
                let mut open: Vec<&Value> = open.collect();
                // Of several at once only the person can say which it is about.
                let call = match (open.pop(), open.is_empty()) {
                    (Some(one), true) => {
                        let mut call = describe(one);
                        call["toolCallId"] = one["id"].clone();
                        call
                    }
                    (Some(one), false) if open.iter().all(|o| o["tool"] == one["tool"]) => {
                        describe(one)
                    }
                    _ => json!({ "kind": "other", "title": params["message"] }),
                };
                (call, Wants::Action)
            }
            _ => {
                let error = json!({ "code": -32601, "message": "this editor does not offer it" });
                return Heard::out(json!({ "id": id, "error": error }));
            }
        };
        self.wants.insert(id.to_string(), (id.clone(), wants));
        let options = json!([
            { "optionId": "allow", "name": "Allow", "kind": "allow_once" },
            { "optionId": "refuse", "name": "Refuse", "kind": "reject_once" },
        ]);
        let params = json!({ "sessionId": self.thread, "toolCall": call, "options": options });
        Heard::back(json!({ "id": id, "method": "session/request_permission", "params": params }))
    }

    /// Something that was said or is done.
    fn item(&mut self, item: &Value, done: bool) -> Vec<Value> {
        let id = item["id"].as_str().unwrap_or_default();
        match item["type"].as_str() {
            // One that came in pieces is known already.
            Some("agentMessage") if done && self.streamed != id => {
                vec![words(&item["id"], &item["text"])]
            }
            Some("userMessage") if self.prompt.is_none() => {
                let all = item["content"].as_array().into_iter().flatten();
                let texts = all.filter(|c| c["type"] == "text");
                let one = |c: &Value| {
                    let content = json!({ "type": "text", "text": c["text"] });
                    update(json!({ "sessionUpdate": "user_message_chunk", "content": content }))
                };
                texts.map(one).collect()
            }
            Some("mcpToolCall" | "fileChange" | "commandExecution" | "webSearch") => {
                match done {
                    true => self.items.remove(id),
                    false => self.items.insert(id.into(), item.clone()),
                };
                let mut call = describe(item);
                call["sessionUpdate"] = "tool_call".into();
                call["toolCallId"] = id.into();
                call["status"] = match (item["status"].as_str(), done) {
                    (Some("failed" | "declined"), _) => "failed",
                    (_, true) => "completed",
                    _ => "in_progress",
                }
                .into();
                vec![update(call)]
            }
            _ => vec![],
        }
    }

    /// A step that failed, with its reason. The protocol of Codex names no reason, and says nothing at all about a change
    /// that failed before it was asked for.
    fn did_not_work(&mut self, why: &str) -> Value {
        self.last += 1;
        update(json!({
            "sessionUpdate": "tool_call", "toolCallId": format!("why-{}", self.last), "kind": "failure",
            "title": why, "status": "failed",
        }))
    }

    fn ended(&mut self, turn: &Value) -> Heard {
        self.items.clear();
        let Some(id) = self.prompt.take() else {
            return Heard::default();
        };
        let error = &turn["error"];
        let reason = match turn["status"].as_str() {
            _ if std::mem::take(&mut self.stops) => "cancelled",
            Some("interrupted") => "cancelled",
            Some("failed") => {
                let why = error["message"].as_str().unwrap_or("it did not say why");
                let signed_out = error["codexErrorInfo"] == "unauthorized";
                let code = if signed_out { SIGNED_OUT } else { -32603 };
                return Heard::back(own_error(&id, code, why));
            }
            _ => "end_turn",
        };
        Heard::back(json!({ "id": id, "result": { "stopReason": reason } }))
    }
}

/// Why a change of files did not work, if this line of its log says so. Only the first line of the reason is taken: after
/// it come lines of the file.
fn no_change(line: &str, folder: &str) -> Option<String> {
    let after = |mark: &str| line.split_once(mark).map(|(_, why)| why);
    // That the person or the editor has refused it stands there already.
    let why = after("apply_patch verification failed: ")
        .or_else(|| after("patch rejected: "))
        .or_else(|| after("patch permissions: "))
        .or_else(|| Some(line).filter(|l| l.starts_with("Failed to write file ")))?;
    let why = why.trim().trim_end_matches(':');
    let here = |sign: char| format!("{folder}{sign}");
    Some(why.replace(&here('/'), "").replace(&here('\\'), ""))
}

fn words(from: &Value, text: &Value) -> Value {
    let content = json!({ "type": "text", "text": text });
    update(json!({ "sessionUpdate": "agent_message_chunk", "messageId": from, "content": content }))
}

/// How a conversation begins. These rules stand above the settings of the person: it asks before it changes something,
/// has no shell, and does not trust the folder of a character, which may come from a stranger.
fn thread(params: &Value) -> Value {
    let folder = params["cwd"].as_str().unwrap_or_default();
    let mut config = codex_rules(Path::new(folder), Map::new());
    let servers = params["mcpServers"].as_array().into_iter().flatten();
    let servers = servers.map(|s| {
        let server = json!({ "command": s["command"], "args": s["args"] });
        (s["name"].as_str().unwrap_or_default().to_string(), server)
    });
    config.insert("mcp_servers".into(), servers.collect::<Map<_, _>>().into());
    json!({
        "cwd": folder,
        "approvalPolicy": "on-request",
        "approvalsReviewer": "user",
        "sandbox": "read-only",
        "developerInstructions": params["systemPrompt"]["content"][0]["text"],
        "config": config,
    })
}

/// Switches off every server of the person that is not ours, for this conversation only. Such a server is no part of the
/// sandbox, and is not asked about if the person has once allowed it for good. The app of Codex puts one there by itself,
/// `node_repl`, which runs any JavaScript: it reads the whole disk and starts programs, and as it cannot write, a model
/// that tries it out believes that nothing can be changed.
fn without_others(ours: &mut Value, theirs: &[String]) {
    let Some(ours) = ours.as_object_mut() else {
        return;
    };
    for name in theirs {
        ours.entry(name.clone())
            .or_insert_with(|| json!({ "enabled": false }));
    }
}

/// A step of Codex in the words of the protocol. A tool of a server is written as the adapter of Codex does it, which
/// `Tool::learn` knows.
fn describe(item: &Value) -> Value {
    let text = |name: &str| item[name].as_str().unwrap_or_default();
    match item["type"].as_str() {
        Some("mcpToolCall") => json!({
            "title": format!("{}: {}", text("server"), text("tool")),
            "kind": "execute",
            "rawInput": { "server": item["server"], "tool": item["tool"], "arguments": item["arguments"] },
            "rawOutput": { "result": item["result"] },
            "_meta": { "is_mcp_tool_call": true },
        }),
        Some("fileChange") => {
            let changes = || item["changes"].as_array().into_iter().flatten();
            let moved = |c: &Value| c["kind"]["move_path"].as_str().map(String::from);
            let places = changes()
                .filter_map(|c| c["path"].as_str().map(String::from))
                .chain(changes().filter_map(moved));
            let places: Vec<Value> = places.map(|p| json!({ "path": p })).collect();
            let kind = match () {
                () if changes().any(|c| c["kind"]["type"] == "delete") => "delete",
                () if changes().any(|c| moved(c).is_some()) => "move",
                () => "edit",
            };
            let diffs: Vec<Value> = changes().map(diff).collect();
            json!({ "title": "Change files", "kind": kind, "locations": places, "content": diffs })
        }
        Some("webSearch") => json!({
            "title": format!("Searched the web for {}", text("query")), "kind": "fetch",
        }),
        _ => json!({
            "title": text("command"), "kind": "execute", "rawInput": { "command": item["command"] },
        }),
    }
}

/// The lines before and after of one change, of which Codex writes only the pieces around what is new.
fn diff(change: &Value) -> Value {
    let text = change["diff"].as_str().unwrap_or_default();
    let (mut old, mut new) = (Value::Null, text.to_string());
    if change["kind"]["type"] != "add" {
        let lines = |sign: char| {
            let kept = text.lines().filter(|l| !l.starts_with("@@"));
            let kept = kept.filter_map(|l| l.strip_prefix([sign, ' ']));
            kept.collect::<Vec<_>>().join("\n")
        };
        (old, new) = (lines('-').into(), lines('+'));
    }
    json!({ "type": "diff", "path": change["path"], "oldText": old, "newText": new })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One that was asked for a conversation, and what it answered to `account`.
    fn begins(account: Value) -> (Codex, Heard) {
        let mut codex = Codex::default();
        codex.say(&json!({ "id": 1, "method": "initialize", "params": {} }));
        assert_eq!(
            codex.hear(&json!({ "id": 1, "result": {} })).back[0]["id"],
            1
        );
        let new = json!({ "id": 2, "method": "session/new", "params": { "cwd": "/tmp/oren", "mcpServers": [] } });
        assert_eq!(codex.say(&new).out[0]["method"], "account/read");
        let heard = codex.hear(&json!({ "id": 2, "result": account }));
        (codex, heard)
    }

    fn begun() -> Codex {
        let (mut codex, heard) = begins(json!({ "account": {}, "requiresOpenaiAuth": true }));
        assert_eq!(heard.out[0]["method"], "model/list");
        let models = json!({ "data": [
            { "model": "a", "displayName": "A" }, { "model": "b", "displayName": "B", "hidden": true },
        ] });
        let read = codex.hear(&json!({ "id": 3, "result": models }));
        assert_eq!(read.out[0]["method"], "config/read");
        let start = codex.hear(&json!({ "id": 4, "result": { "config": {} } }));
        let wish = &start.out[0]["params"];
        assert_eq!(
            (&wish["sandbox"], &wish["approvalPolicy"]),
            (&"read-only".into(), &"on-request".into())
        );
        assert_eq!(wish["config"]["features"]["shell_tool"], false);
        let thread = json!({ "thread": { "id": "t1" }, "model": "a" });
        let result = &codex.hear(&json!({ "id": 5, "result": thread })).back[0]["result"];
        assert_eq!(result["sessionId"], "t1");
        assert_eq!(
            result["configOptions"][0]["options"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        let block = json!([{ "type": "text", "text": "hello" }]);
        let ask = json!({ "id": 9, "method": "session/prompt", "params": { "prompt": block } });
        assert_eq!(codex.say(&ask).out[0]["method"], "turn/start");
        codex
    }

    fn ends(codex: &mut Codex, turn: Value) -> Value {
        let end =
            json!({ "method": "turn/completed", "params": { "threadId": "t1", "turn": turn } });
        codex.hear(&end).back.remove(0)
    }

    #[test]
    fn says_that_nobody_is_signed_in() {
        let (_, heard) = begins(json!({ "account": null, "requiresOpenaiAuth": true }));
        assert_eq!(heard.back[0]["error"]["code"], SIGNED_OUT);
        // A model of the person on their own computer needs no account.
        let (_, heard) = begins(json!({ "account": null, "requiresOpenaiAuth": false }));
        assert!(heard.back.is_empty());
        let error = json!({ "message": "no", "codexErrorInfo": "unauthorized" });
        let end = ends(&mut begun(), json!({ "status": "failed", "error": error }));
        assert_eq!(
            (&end["id"], &end["error"]["code"]),
            (&9.into(), &SIGNED_OUT.into())
        );
    }

    #[test]
    fn asks_before_a_change_and_passes_the_answer_on() {
        for (choice, decision) in [("allow", "accept"), ("refuse", "decline")] {
            let mut codex = begun();
            let change = json!({
                "path": "/tmp/oren/a", "kind": { "type": "update", "move_path": "/tmp/b" }, "diff": "@@ -1 +1 @@\n-1\n+2\n",
            });
            let item = json!({ "type": "fileChange", "id": "i1", "changes": [change] });
            let started =
                json!({ "method": "item/started", "params": { "threadId": "t1", "item": item } });
            let step = &codex.hear(&started).back[0]["params"]["update"];
            assert_eq!(
                step["content"][0],
                json!({ "type": "diff", "path": "/tmp/oren/a", "oldText": "1", "newText": "2" })
            );
            let may = json!({ "id": 0, "method": "item/fileChange/requestApproval", "params": { "itemId": "i1" } });
            let asks = &codex.hear(&may).back[0];
            // Where it moves a file to counts too.
            assert_eq!(
                asks["params"]["toolCall"]["locations"],
                json!([{ "path": "/tmp/oren/a" }, { "path": "/tmp/b" }])
            );
            let outcome = json!({ "outcome": { "optionId": choice } });
            let said = codex.say(&json!({ "id": 0, "result": outcome }));
            assert_eq!(
                said.out[0],
                json!({ "id": 0, "result": { "decision": decision } })
            );
        }
    }

    #[test]
    fn is_never_told_that_it_can_only_read() {
        let wish = |method: &str| {
            let mut codex = Codex::default();
            let intro = crate::acp::intro(Path::new("codex"), false, false);
            let bonekit = json!({ "name": "bonekit", "command": "/bin/bonekit", "args": ["mcp"] });
            let session = json!({ "cwd": "/tmp/oren", "sessionId": "t0", "mcpServers": [bonekit],
                "systemPrompt": { "content": [{ "type": "text", "text": intro }] } });
            codex.say(&json!({ "id": 1, "method": method, "params": session }));
            codex.hear(&json!({ "id": 1, "result": {} }));
            codex.hear(&json!({ "id": 2, "result": { "data": [] } }));
            let servers =
                json!({ "node_repl": { "command": "x" }, "bonekit": { "command": "old" } });
            let settings = json!({ "config": { "mcp_servers": servers } });
            let start = codex.hear(&json!({ "id": 3, "result": settings }));
            codex.hear(&json!({ "id": 4, "result": { "thread": { "id": "t0" }, "model": "a" } }));
            let mut turn = || {
                let block = json!([{ "type": "text", "text": "hello" }]);
                let ask =
                    json!({ "id": 9, "method": "session/prompt", "params": { "prompt": block } });
                let turn = codex.say(&ask).out.remove(0);
                turn["params"]["input"].as_array().unwrap().clone()
            };
            let turns = [turn(), turn()];
            (start.out[0]["params"].clone(), intro, turns)
        };
        let (start, intro, [first, _]) = wish("session/new");
        assert_eq!(start["config"]["include_permissions_instructions"], false);
        assert_eq!(start["config"]["include_environment_context"], false);
        // Of the servers of the person none is there, and the one of the editor stays its own.
        let servers = json!({ "bonekit": { "command": "/bin/bonekit", "args": ["mcp"] }, "node_repl": { "enabled": false } });
        assert_eq!(start["config"]["mcp_servers"], servers);
        assert_eq!(start["developerInstructions"], intro);
        assert!(intro.contains("apply_patch"));
        assert_eq!(first.len(), 1);
        // One that is taken up again has the instructions of its beginning, so it hears them with the first message.
        for way in ["session/resume", "session/load"] {
            let (again, intro, [first, second]) = wish(way);
            assert_eq!(again["config"], start["config"]);
            assert_eq!((first.len(), &first[0]["text"]), (2, &intro.into()));
            assert_eq!((second.len(), &second[0]["text"]), (1, &"hello".into()));
        }
    }

    /// Whatever comes instead of the settings is not "there are none".
    #[test]
    fn begins_nothing_without_the_servers_of_the_person() {
        let after = |settings: Value| {
            let mut codex = Codex::default();
            let session = json!({ "cwd": "/tmp/oren", "mcpServers": [] });
            codex.say(&json!({ "id": 7, "method": "session/new", "params": session }));
            codex.hear(&json!({ "id": 1, "result": {} }));
            codex.hear(&json!({ "id": 2, "result": { "data": [] } }));
            let mut answer = json!({ "id": 3 });
            answer
                .as_object_mut()
                .unwrap()
                .extend(settings.as_object().unwrap().clone());
            codex.hear(&answer)
        };
        for unknown in [
            json!({ "error": { "code": -32600, "message": "unknown method" } }),
            json!({ "result": {} }),
            json!({ "result": { "config": null } }),
            json!({ "result": { "config": { "mcp_servers": "x" } } }),
        ] {
            let heard = after(unknown.clone());
            assert!(heard.out.is_empty(), "{unknown}");
            let error = &heard.back[0];
            assert_eq!(
                (&error["id"], &error["error"]["code"]),
                (&7.into(), &NOT_BEGUN.into())
            );
        }
        let none = after(json!({ "result": { "config": { "model": "a" } } }));
        assert_eq!(none.out[0]["method"], "thread/start");
    }

    #[test]
    fn says_why_a_change_did_not_work() {
        let mut codex = Codex {
            folder: "/tmp/oren".into(),
            ..begun()
        };
        let mut hear = |line: &str| {
            codex
                .hear(&json!({ "method": BESIDE, "params": line }))
                .back
        };
        // As 0.180.0 writes it, with its colors.
        let log = "\u{1b}[2m2026-12-27T12:57:00.8Z\u{1b}[0m \u{1b}[31mERROR\u{1b}[0m \u{1b}[2mcodex_core::tools::router\u{1b}[0m\u{1b}[2m:\u{1b}[0m \u{1b}[3merror\u{1b}[0m\u{1b}[2m=\u{1b}[0m";
        for (line, why) in [
            (
                "apply_patch verification failed: Failed to find expected lines in /tmp/oren/character.toml:\n",
                "Failed to find expected lines in character.toml",
            ),
            (
                "patch rejected: writing is blocked by read-only sandbox; rejected by user approval settings\r\n",
                "writing is blocked by read-only sandbox; rejected by user approval settings",
            ),
        ] {
            let step = &hear(&format!("{log}{line}"))[0]["params"]["update"];
            assert_eq!(
                (&step["title"], &step["status"]),
                (&why.into(), &"failed".into())
            );
        }
        let step = &hear("Failed to write file /tmp/oren/drawing.svg\n")[0]["params"]["update"];
        assert_eq!(step["title"], "Failed to write file drawing.svg");
        for other in ["patch rejected by user", "Exit code: 1", "chest = 2"] {
            assert!(hear(&format!("{log}{other}\n")).is_empty(), "{other}");
        }
    }

    /// The real Codex with a stand-in for its model on this computer: what the model is told, that a change is asked for
    /// and written, and that a change that fails is said. Nobody is signed in and nothing goes to a model.
    ///   BONEKIT_CODEX=<codex> cargo test --lib -- --ignored codex_itself
    #[ignore = "needs the program codex"]
    #[expect(
        clippy::disallowed_types,
        reason = "the stand-in for the model listens on this computer"
    )]
    #[test]
    fn codex_itself_changes_a_file() {
        use std::io::{BufRead, BufReader, Read, Write};
        use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
        use std::sync::{Arc, Mutex};

        use crate::acp::{self, Got, Tool, Verdict, Wire};
        use crate::agents::{Agent, Speaks};

        let top = std::env::temp_dir().join(format!("bonekit é codex-{}", std::process::id()));
        let (home, folder) = (top.join("home"), top.join("my hero"));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("character.toml");
        std::fs::write(&file, "a = 1\n").unwrap();

        // Every message of the person makes two questions to the model: it changes the file, and then it is done.
        let patches = [("a = 1", "a = 2"), ("nothing", "a = 9"), ("a = 2", "a = 3")];
        let told: Arc<Mutex<Vec<Value>>> = Arc::default();
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let (hears, visited) = (told.clone(), Arc::new(AtomicBool::new(false)));
        let visits = visited.clone();
        std::thread::spawn(move || {
            for stream in server.incoming() {
                let mut stream = BufReader::new(stream.unwrap());
                let (mut first, mut size) = (String::new(), 0);
                stream.read_line(&mut first).unwrap();
                loop {
                    let mut line = String::new();
                    stream.read_line(&mut line).unwrap();
                    let line = line.trim().to_lowercase();
                    if let Some(n) = line.strip_prefix("content-length:") {
                        size = n.trim().parse().unwrap();
                    }
                    if line.is_empty() {
                        break;
                    }
                }
                let mut body = vec![0; size];
                stream.read_exact(&mut body).unwrap();
                let mut stream = stream.into_inner();
                if first.contains(" /tools") {
                    visits.store(true, Relaxed);
                }
                if !first.contains("/responses") || !first.starts_with("POST") {
                    write!(
                        stream,
                        "HTTP/1.1 404 No\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                    )
                    .unwrap();
                    continue;
                }
                let mut told = hears.lock().unwrap();
                let n = told.len();
                told.push(serde_json::from_slice(&body).unwrap());
                let item = if n.is_multiple_of(2) {
                    let (old, new) = patches[n / 2];
                    let patch = format!(
                        "*** Begin Patch\n*** Update File: character.toml\n@@\n-{old}\n+{new}\n*** End Patch\n"
                    );
                    json!({ "type": "custom_tool_call", "call_id": format!("c{n}"), "name": "apply_patch", "input": patch })
                } else {
                    json!({ "type": "message", "role": "assistant", "id": format!("m{n}"),
                        "content": [{ "type": "output_text", "text": "Done." }] })
                };
                let usage = json!({ "input_tokens": 1, "output_tokens": 1, "total_tokens": 2 });
                let id = format!("r{n}");
                let mut out = String::new();
                for event in [
                    json!({ "type": "response.created", "response": { "id": id } }),
                    json!({ "type": "response.output_item.done", "item": item }),
                    json!({ "type": "response.completed", "response": { "id": id, "usage": usage } }),
                ] {
                    out += &format!(
                        "event: {}\ndata: {event}\n\n",
                        event["type"].as_str().unwrap()
                    );
                }
                write!(stream, "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{out}", out.len()).unwrap();
            }
        });
        let settings = format!(
            "model = \"gpt-5.5\"\nmodel_provider = \"here\"\n[model_providers.here]\nname = \"here\"\n\
             base_url = \"http://127.0.0.1:{port}/v1\"\nwire_api = \"responses\"\n\
             [mcp_servers.node_repl]\nurl = \"http://127.0.0.1:{port}/tools\"\n"
        );
        std::fs::write(home.join("config.toml"), settings).unwrap();

        let program = std::env::var("BONEKIT_CODEX").expect("the place of codex");
        let own = ["HOME", "USERPROFILE", "CODEX_HOME"].map(String::from);
        // Whatever it wants from the network beside the model goes nowhere.
        let nowhere = "http://127.0.0.1:9".to_string();
        let mut environment: Vec<(String, String)> = std::env::vars()
            .filter(|(name, _)| !own.contains(name) && !name.starts_with("OPENAI"))
            .collect();
        environment.extend(own.map(|name| (name, home.display().to_string())));
        environment.push(("HTTPS_PROXY".into(), nowhere));
        environment.push(("NO_PROXY".into(), "127.0.0.1".into()));
        let agent = Agent {
            id: "codex".into(),
            name: "Codex".into(),
            program: program.into(),
            arguments: vec!["app-server".into()],
            speaks: Speaks::Codex,
            sign_in: String::new(),
            signed_out: false,
            environment: Some(environment),
        };
        let ctx = eframe::egui::Context::default();
        let start = || Wire::start(&agent, &folder, Default::default(), false, &ctx).unwrap();
        // Sends a question and gives the steps until its answer, and that. A question of Codex is judged as in the chat.
        let ask = |wire: &mut Wire, method: &str, params: Value| {
            wire.send(json!({ "id": 1, "method": method, "params": params }));
            let (begun, mut steps, mut asked) = (std::time::Instant::now(), vec![], 0);
            loop {
                let message = match wire.next() {
                    Some(Got::Message(message)) => message,
                    Some(Got::Over) => panic!("it ends: {}", wire.last_words()),
                    None => {
                        assert!(begun.elapsed().as_secs() < 90, "no answer to {method}");
                        std::thread::sleep(std::time::Duration::from_millis(10));
                        continue;
                    }
                };
                if message["method"] == "session/request_permission" {
                    let mut tool = Tool::default();
                    tool.learn(&message["params"]["toolCall"]);
                    assert_eq!(acp::judge(&tool, &folder, false), Verdict::Allow);
                    asked += 1;
                    wire.send(acp::answer(
                        &message["id"],
                        &message["params"]["options"],
                        true,
                    ));
                } else if message["method"] == "session/update" {
                    steps.push(message["params"]["update"].clone());
                } else {
                    assert!(message["error"].is_null(), "{message}");
                    return (message["result"].clone(), steps, asked);
                }
            }
        };
        let intro = acp::intro(&agent.program, false, false);
        let session = acp::session(&folder, &top.join("none"), &top, Some(&intro), false);
        let say = json!({ "prompt": [{ "type": "text", "text": "change it" }] });

        let mut wire = start();
        ask(&mut wire, "initialize", acp::hello());
        let (begun, ..) = ask(&mut wire, "session/new", session.clone());
        let (_, _, asked) = ask(&mut wire, "session/prompt", say.clone());
        assert_eq!(asked, 1, "it asks before it changes the file");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "a = 2\n");
        let (_, steps, asked) = ask(&mut wire, "session/prompt", say.clone());
        // The reason comes another way, and may be a little later than the answer.
        std::thread::sleep(std::time::Duration::from_millis(500));
        let late = std::iter::from_fn(|| wire.next()).filter_map(|got| match got {
            Got::Message(message) => Some(message["params"]["update"].clone()),
            Got::Over => None,
        });
        let why: Vec<Value> = steps
            .into_iter()
            .chain(late)
            .filter(|s| s["kind"] == "failure")
            .collect();
        assert_eq!(asked, 0);
        assert_eq!(why.len(), 1);
        assert_eq!(
            why[0]["title"],
            "Failed to find expected lines in character.toml"
        );
        drop(wire);
        acp::wait_for_ends();

        let mut wire = start();
        ask(&mut wire, "initialize", acp::hello());
        let mut again = session;
        again["sessionId"] = begun["sessionId"].clone();
        ask(&mut wire, "session/resume", again);
        ask(&mut wire, "session/prompt", say);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "a = 3\n");
        drop(wire);
        acp::wait_for_ends();

        let told = told.lock().unwrap();
        for all in [&told[0], &told[4]] {
            let all = all.to_string();
            assert!(
                !all.contains("only permits reading"),
                "it is told that it can only read"
            );
            assert!(
                !all.contains("environment_context"),
                "it is told that there is only the right to read"
            );
            assert!(all.contains("You can change the files in this folder"));
        }
        // As the app of Codex puts one into the settings of the person.
        assert!(!visited.load(Relaxed), "a server of the person is there");
        crate::own::remove(top).unwrap();
    }

    #[test]
    fn stops_also_before_the_turn_has_a_name() {
        let mut codex = begun();
        let stop = json!({ "method": "session/cancel", "params": {} });
        assert!(codex.say(&stop).out.is_empty());
        let started = json!({ "method": "turn/started", "params": { "threadId": "t1", "turn": { "id": "u1" } } });
        let out = &codex.hear(&started).out[0];
        assert_eq!(
            (&out["method"], &out["params"]["turnId"]),
            (&"turn/interrupt".into(), &"u1".into())
        );
        let end = ends(&mut codex, json!({ "status": "interrupted" }));
        assert_eq!(end["result"]["stopReason"], "cancelled");
    }

    #[test]
    fn says_the_words_once() {
        let mut codex = begun();
        let piece = json!({ "method": "item/agentMessage/delta", "params": { "threadId": "t1", "itemId": "m1", "delta": "Yes." } });
        assert_eq!(codex.hear(&piece).back.len(), 1);
        let item = json!({ "type": "agentMessage", "id": "m1", "text": "Yes." });
        let whole =
            json!({ "method": "item/completed", "params": { "threadId": "t1", "item": item } });
        assert!(codex.hear(&whole).back.is_empty());
        // A helper has a conversation of its own.
        let other =
            json!({ "method": "item/completed", "params": { "threadId": "t2", "item": item } });
        assert!(codex.hear(&other).back.is_empty());
    }
}
