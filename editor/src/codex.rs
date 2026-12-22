//! Codex in its own words: `codex app-server`, which its maker made for editors, on the sign-in that it has, without a
//! program between it and the editor. It speaks JSON-RPC, as the Agent Client Protocol does, but with other questions.
//! Here they become those of the protocol and back, so that the chat knows only one language.
//!
//! The names are those of the schema that `codex app-server generate-json-schema` writes, read off 0.178.0.

use std::collections::HashMap;
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::acp::{Heard, Tongue, codex_rules, own_error, update};

/// Not signed in, in the protocol.
const SIGNED_OUT: i64 = -32000;

/// What an answer belongs to.
enum Asked {
    Hello(Value),
    Account,
    Models,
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
                let again = way != "session/new";
                if again {
                    wish["threadId"] = params["sessionId"].clone();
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
                let input: Vec<Value> = blocks
                    .map(|b| match b["type"].as_str() {
                        Some("image") => {
                            let text = |name: &str| b[name].as_str().unwrap_or_default();
                            let url = format!("data:{};base64,{}", text("mimeType"), text("data"));
                            json!({ "type": "image", "url": url })
                        }
                        _ => json!({ "type": "text", "text": b["text"], "text_elements": [] }),
                    })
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

    fn begin(&mut self) -> Heard {
        let Some(begins) = &self.begins else {
            return Heard::default();
        };
        let (method, params) = (begins.method, begins.params.clone());
        self.ask(Asked::Thread, method, params)
    }

    fn failed(&mut self, asked: Asked, error: &Value) -> Heard {
        let why = error["message"].as_str().unwrap_or("it did not say why");
        let id = match asked {
            Asked::Hello(id) => Some(id),
            // An older one may not know the question. The conversation itself says whether it can begin.
            Asked::Account | Asked::Models => return self.begin(),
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
        let start = codex.hear(&json!({ "id": 3, "result": models }));
        let wish = &start.out[0]["params"];
        assert_eq!(
            (&wish["sandbox"], &wish["approvalPolicy"]),
            (&"read-only".into(), &"on-request".into())
        );
        assert_eq!(wish["config"]["features"]["shell_tool"], false);
        let thread = json!({ "thread": { "id": "t1" }, "model": "a" });
        let result = &codex.hear(&json!({ "id": 4, "result": thread })).back[0]["result"];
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
