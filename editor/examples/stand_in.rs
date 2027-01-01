//! An agent without an AI, for the tests of the chat: it speaks the Agent Client Protocol and does what the first word
//! of a message says. Everything it hears goes into `heard.jsonl` beside the folder in which it was started. In the place of
//! Bonekit AI's agent it has only the files that one has, on macOS in the same sandbox, and uses its home for that.

use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

struct Agent {
    lines: std::io::Lines<std::io::StdinLock<'static>>,
    heard: std::fs::File,
    asked: u64,
}

/// A clip that is begun and not done.
const HALF: &str = "\n[clip.half]\nbones = 1\n";

fn say(mut message: Value) {
    message["jsonrpc"] = "2.0".into();
    let mut out = std::io::stdout().lock();
    writeln!(out, "{message}")
        .and_then(|()| out.flush())
        .expect("the editor listens");
}

fn update(update: Value) {
    say(json!({ "method": "session/update", "params": { "sessionId": "s1", "update": update } }));
}

fn words(text: &str) {
    // In pieces, as a model writes.
    let (a, b) = text.split_at(text.ceil_char_boundary(text.len() / 2));
    for part in [a, b] {
        let content = json!({ "type": "text", "text": part });
        let mut new = json!({ "sessionUpdate": "agent_message_chunk", "messageId": text, "content": content });
        if Path::new("../nameless").exists() {
            new.as_object_mut().unwrap().remove("messageId");
        }
        update(new);
    }
}

fn step(id: &str, about: Value, done: Value) {
    let mut first = about;
    first["sessionUpdate"] = "tool_call".into();
    first["toolCallId"] = id.into();
    first["status"] = "pending".into();
    update(first);
    if !done.is_null() {
        finish(id, done);
    }
}

fn finish(id: &str, mut done: Value) {
    done["sessionUpdate"] = "tool_call_update".into();
    done["toolCallId"] = id.into();
    if done["status"].is_null() {
        done["status"] = "completed".into();
    }
    update(done);
}

/// Where the test looks for what this program has heard, and puts what it needs.
fn beside() -> PathBuf {
    match Model::new() {
        Some(_) => std::env::home_dir().expect("bonekit-ai gives it one"),
        None => "..".into(),
    }
}

impl Agent {
    fn hear(&mut self) -> Option<Value> {
        let line = self.lines.next()?.ok()?;
        writeln!(self.heard, "{line}").expect("the folder of the test is there");
        Some(serde_json::from_str(&line).expect("the editor writes JSON"))
    }

    /// Asks whether it may, and gives what was chosen.
    fn may(&mut self, call: Value) -> String {
        self.asked += 1;
        let id = format!("ask {}", self.asked);
        let option = |id: &str, kind: &str| json!({ "optionId": id, "name": id, "kind": kind });
        let options = [
            option("always", "allow_always"),
            option("once", "allow_once"),
            option("no", "reject_once"),
        ];
        let params = json!({ "sessionId": "s1", "toolCall": call, "options": options });
        say(json!({ "id": id, "method": "session/request_permission", "params": params }));
        loop {
            let answer = self.hear().expect("an answer comes");
            if answer["id"] == id {
                let outcome = &answer["result"]["outcome"];
                return outcome["optionId"].as_str().unwrap_or("cancelled").into();
            }
        }
    }

    /// Changes character.toml as an agent does: it asks, writes, and says so.
    fn edit(&mut self, from: &str, to: &str) {
        let place = std::env::current_dir().unwrap().join("character.toml");
        let text = std::fs::read_to_string(&place).unwrap();
        assert!(text.contains(from), "no {from}");
        let about = json!({ "name": "Edit", "title": "Edit", "kind": "edit", "locations": [{ "path": place }] });
        step("edit", about, Value::Null);
        assert_eq!(self.may(json!({ "toolCallId": "edit" })), "once");
        std::fs::write(&place, text.replacen(from, to, 1)).unwrap();
        finish("edit", json!({}));
    }

    /// Leaves the file in the middle of a change, where nothing can be built from it, or ends that change.
    fn half(&mut self, whole: bool) {
        let place = std::env::current_dir().unwrap().join("character.toml");
        let text = std::fs::read_to_string(&place).unwrap();
        let new = match whole {
            true => text.replace(HALF, "# The end of it\n"),
            false => text + HALF,
        };
        let about = json!({ "name": "Edit", "title": "Edit", "kind": "edit", "locations": [{ "path": place }] });
        step("half", about, Value::Null);
        assert_eq!(self.may(json!({ "toolCallId": "half" })), "once");
        std::fs::write(&place, new).unwrap();
        finish("half", json!({}));
    }

    /// Says once more what was said, also before this program was started.
    fn repeat(&self) {
        let heard =
            std::fs::read_to_string(beside().join("heard.jsonl")).expect("it is written here");
        let heard = heard
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok());
        for message in heard.filter(|m| m["method"] == "session/prompt") {
            // All parts in one text, as OpenCode does it.
            let parts = message["params"]["prompt"].as_array().unwrap().iter();
            let parts: Vec<&str> = parts.filter_map(|p| p["text"].as_str()).collect();
            let text = parts.join("\n");
            if text.contains("remember") {
                // It was a long one.
                update(json!({ "sessionUpdate": "usage_update", "used": 50_000, "size": 200_000 }));
            }
            let content = json!({ "type": "text", "text": text });
            update(json!({ "sessionUpdate": "user_message_chunk", "content": content }));
            let edit = json!({ "name": "Edit", "title": "Edit", "kind": "edit", "locations": [{ "path": "drawing.svg" }] });
            step("then", edit, json!({}));
            words("I said this then.");
        }
    }

    /// What the message asks for. Gives why it ended.
    fn work(&mut self, text: &str) -> &'static str {
        match text.split_whitespace().next().unwrap_or_default() {
            // Does what the files `../go/1`, `../go/2` and so on say, as soon as each is there, for a film of the window.
            "Grow" => {
                for n in 1.. {
                    let file = format!("../go/{n}");
                    let order = loop {
                        match std::fs::read_to_string(&file) {
                            Ok(order) if order.ends_with('\n') => break order,
                            // The test is over and took its folder away, perhaps before its last order was read.
                            Err(_) if std::env::current_dir().is_err() => std::process::exit(0),
                            _ => std::thread::sleep(std::time::Duration::from_millis(2)),
                        }
                    };
                    let (what, about) = order.trim().split_once(' ').unwrap_or((order.trim(), ""));
                    let id = format!("step {n}");
                    let places = ["drawing.svg", "character.toml"]
                        .map(|f| std::env::current_dir().unwrap().join(f));
                    let edit = |place: &Path| json!({ "title": "Edit", "kind": "edit", "locations": [{ "path": place }] });
                    match what {
                        "draft" => step(
                            "draft",
                            edit(&places[usize::from(about != "drawing.svg")]),
                            Value::Null,
                        ),
                        "write" => {
                            for (i, place) in places.iter().enumerate() {
                                let name = place.file_name().unwrap();
                                std::fs::copy(Path::new(about).join(name), place).unwrap();
                                if i == 0 {
                                    finish("draft", json!({}));
                                }
                            }
                            step(&id, edit(&places[1]), json!({}));
                        }
                        "look" => {
                            let look = json!({ "name": "mcp__bonekit__look", "title": "bonekit: look", "kind": "other",
                                "rawInput": { "folder": ".", "clip": about, "size": 320 } });
                            let moments =
                                (0..8).map(|i| format!("{about} 0.{i}0: on the ground\n"));
                            let text =
                                json!({ "type": "text", "text": moments.collect::<String>() });
                            step(
                                &id,
                                look,
                                json!({ "content": [{ "type": "content", "content": text }] }),
                            );
                        }
                        "check" => {
                            let found = r#"{"ok":true,"problems":[],"hints":[]}"#;
                            let check = json!({ "name": "mcp__bonekit__check", "title": "bonekit: check", "kind": "other",
                                "rawInput": { "folder": "." } });
                            let content = json!([{ "type": "content", "content": { "type": "text", "text": found } }]);
                            step(&id, check, json!({ "content": content }));
                        }
                        "say" => words(about),
                        "guide" => {
                            let guide = json!({ "name": "mcp__bonekit__guide", "title": "bonekit: guide", "kind": "other",
                                "rawInput": { "topic": about } });
                            step(&id, guide, json!({}));
                        }
                        // The whole drawing anew, or something that is none.
                        "draw" => {
                            std::fs::copy(about, &places[0]).unwrap();
                            step(&id, edit(&places[0]), json!({}));
                        }
                        "die" => std::process::exit(3),
                        _ => break,
                    }
                }
            }
            "strike" => {
                let real = beside().join("sheet.png").is_file();
                let size = if real || std::env::var_os("STAND_IN_SHEET").is_some() {
                    320
                } else {
                    100
                };
                let look = json!({ "name": "mcp__bonekit__look", "title": "bonekit: look", "kind": "other",
                    "rawInput": { "folder": ".", "clip": "attack", "size": size } });
                step("look", look, json!({ "content": seen() }));
                let hidden =
                    json!({ "name": "ToolSearch", "title": "ToolSearch", "kind": "other" });
                step("search", hidden, json!({}));
                self.edit(
                    "chest = [[0.0, 0.0], [0.14, -22.0",
                    "chest = [[0.0, 0.0], [0.14, -26.0",
                );
                let found = r#"{"ok":true,"problems":[],"hints":[]}"#;
                let check = json!({ "name": "mcp__bonekit__check", "title": "bonekit: check", "kind": "other",
                    "rawInput": { "folder": "." } });
                let content =
                    json!([{ "type": "content", "content": { "type": "text", "text": found } }]);
                step("check", check, json!({ "content": content }));
                words(
                    "The wind-up now reaches **-26 degrees** at 0.14 s, so the strike lands harder.",
                );
                let cost = json!({ "amount": 0.25, "currency": "USD" });
                update(
                    json!({ "sessionUpdate": "usage_update", "used": 1, "size": 9, "cost": cost }),
                );
            }
            // The two messages of the picture in the documents. The test lays out what the first one writes.
            "Make" => {
                let place = std::env::current_dir().unwrap().join("character.toml");
                let read =
                    json!({ "title": "Read", "kind": "read", "locations": [{ "path": place }] });
                step("read", read, json!({}));
                let look = json!({ "name": "mcp__bonekit__look", "title": "bonekit: look", "kind": "other",
                    "rawInput": { "folder": ".", "clip": "attack", "size": 320 } });
                step("look", look, json!({ "content": seen() }));
                let about =
                    json!({ "title": "Edit", "kind": "edit", "locations": [{ "path": place }] });
                step("edit", about, Value::Null);
                std::fs::copy("../after.toml", &place).unwrap();
                finish("edit", json!({}));
                let check = json!({ "name": "mcp__bonekit__check", "title": "bonekit: check", "kind": "other",
                    "rawInput": { "folder": "." } });
                let found = r#"{"ok":true,"problems":[],"hints":[]}"#;
                let content =
                    json!([{ "type": "content", "content": { "type": "text", "text": found } }]);
                step("check", check, json!({ "content": content }));
                words(
                    "The bite is now a flame. She draws back until 0.14 s, then breathes fire from 0.23 to 0.41 s, and the hit area follows the flame.",
                );
                let cost = json!({ "amount": 0.31, "currency": "USD" });
                update(
                    json!({ "sessionUpdate": "usage_update", "used": 1, "size": 9, "cost": cost }),
                );
            }
            "Do" => {
                let look = json!({ "name": "mcp__bonekit__look", "title": "bonekit: look", "kind": "other",
                    "rawInput": { "folder": ".", "clip": "attack_air", "size": 320 } });
                let moments = (0..8).map(|i| format!("attack_air 0.{i}0: in the air\n"));
                let text = moments.collect::<String>();
                let content =
                    json!([{ "type": "content", "content": { "type": "text", "text": text } }]);
                step("look air", look, json!({ "content": content }));
                let new = (1..=22).map(|i| format!("{i}. What the flame does\n"));
                let change = json!([{ "type": "diff", "path": "notes.md", "oldText": null, "newText": new.collect::<String>() }]);
                let about = json!({ "title": "Edit", "kind": "edit", "locations": [{ "path": "notes.md" }], "content": change });
                step("notes", about, Value::Null);
                let answer = self.may(json!({ "toolCallId": "notes" }));
                let status = if answer == "once" {
                    "completed"
                } else {
                    "failed"
                };
                finish("notes", json!({ "status": status }));
                words(&format!("It was {answer}."));
            }
            "again" => {
                self.edit("[0.14, -26.0", "[0.14, -30.0");
                words("Further still.");
            }
            "leave" => {
                let call = json!({ "toolCallId": "out", "title": "Write", "kind": "edit",
                    "locations": [{ "path": "../elsewhere.txt" }] });
                let first = self.may(call);
                let run = json!({ "name": "Bash", "title": "ls", "kind": "execute", "rawInput": { "command": "ls -la" } });
                step("run", run, Value::Null);
                let second = self.may(json!({ "toolCallId": "run" }));
                finish("run", json!({ "status": "failed" }));
                words(&format!("Outside: {first}. Command: {second}."));
            }
            // Makes a character of its own in a folder of the open one: with the tool of bonekit, and by writing its file.
            "second" => {
                let new = json!({ "name": "mcp__bonekit__new", "title": "bonekit: new", "kind": "other",
                    "rawInput": { "folder": "original" } });
                step("new", new, Value::Null);
                let first = self.may(json!({ "toolCallId": "new" }));
                finish(
                    "new",
                    json!({ "status": if first == "once" { "completed" } else { "failed" } }),
                );
                let place = std::env::current_dir().unwrap().join("original");
                let call = json!({ "toolCallId": "own", "title": "Write", "kind": "edit",
                    "locations": [{ "path": place.join("drawing.svg") }] });
                let second = self.may(call);
                if [&first, &second].contains(&&"once".to_string()) {
                    std::fs::create_dir_all(&place).unwrap();
                }
                words(&format!("New: {first}. Write: {second}."));
            }
            // The same without a question, as an agent does that does not ask.
            "behind" => {
                let here = std::env::current_dir().unwrap();
                for place in ["original", "../sibling"] {
                    std::fs::create_dir_all(here.join(place)).unwrap();
                    for file in ["drawing.svg", "character.toml"] {
                        std::fs::copy(here.join(file), here.join(place).join(file)).unwrap();
                    }
                }
                words("Riko is ready.");
            }
            "wonder" => {
                let call =
                    json!({ "toolCallId": "net", "title": "Fetch example.org", "kind": "fetch" });
                let answer = self.may(call);
                words(&format!("It was {answer}."));
            }
            "wait" => loop {
                let next = self.hear().expect("it is stopped before the end");
                if next["method"] == "session/cancel" {
                    return "cancelled";
                }
            },
            "die" => {
                eprintln!("no more credit for somebody@example.org");
                std::process::exit(3);
            }
            // Is cut off in the middle of a change, as the second word says. Without one it believes that it is done.
            "halve" => {
                self.half(false);
                return match text.split_whitespace().nth(1) {
                    Some("refuse") => "refuse",
                    // Somebody else still writes when the agent says that it is done.
                    Some("soon") => {
                        std::thread::spawn(|| {
                            std::thread::sleep(std::time::Duration::from_millis(100));
                            let text = std::fs::read_to_string("character.toml").unwrap();
                            std::fs::write(
                                "character.toml",
                                text.replace(HALF, "# The end of it\n"),
                            )
                            .unwrap();
                        });
                        "end_turn"
                    }
                    Some(next) => self.work(next),
                    None => "end_turn",
                };
            }
            // What the editor says at the end. This one does not get it right.
            "[From" if Path::new("../stubborn").is_file() => words("That is how it should be."),
            // Or it has an answer ready: a folder with both files as they should be, or something to say.
            "[From" if Path::new("../answer").is_file() => {
                let answer = std::fs::read_to_string("../answer").unwrap();
                if !Path::new(&answer).is_dir() {
                    words(&answer);
                    return "end_turn";
                }
                for file in ["drawing.svg", "character.toml"] {
                    let edit =
                        json!({ "title": "Edit", "kind": "edit", "locations": [{ "path": file }] });
                    std::fs::copy(Path::new(&answer).join(file), file).unwrap();
                    step(file, edit, json!({}));
                }
                words("Only that one now.");
            }
            "[From" | "Finish" => {
                self.half(true);
                words("It is whole now.");
            }
            // One colour of the drawing, wherever it runs.
            "tint" => {
                let place = std::env::current_dir().unwrap().join("drawing.svg");
                let text = std::fs::read_to_string(&place).unwrap();
                std::fs::write(&place, text.replacen("#F6B73C", "#00FF66", 1)).unwrap();
                words("It is green now.");
            }
            "greet" => {
                words(
                    "Selesai! Rubahnya sekarang melompat lebih tinggi 🦊🎉\n\n狐が高く跳ぶようになりました。\n\n한국어, ไทย, हिन्दी, 👩‍🚀 👍🏽 🇮🇩\n\nالثعلب يقفز عاليا 123\n\nהשועל קופץ גבוה",
                );
            }
            "pay" => {
                let cost = json!({ "amount": 0.5, "currency": "USD" });
                update(
                    json!({ "sessionUpdate": "usage_update", "used": 1, "size": 9, "cost": cost }),
                );
            }
            // Asks its model until there is only one call left, is told to finish, and does so.
            "spend" => {
                let model = Model::new().expect("Bonekit AI has started it");
                while !model
                    .call()
                    .expect("it answers")
                    .contains("Bonekit-Closing: true")
                {}
                let told = self.hear().expect("the editor says so");
                assert_eq!(told["method"], "_session/steering");
                let _ = model.call();
                words("The arm is done. The scarf is not.");
            }
            // The same, but does not listen.
            "waste" => {
                let model = Model::new().expect("Bonekit AI has started it");
                while model.call().is_ok() {}
                self.hear();
            }
            _ => words("Yes."),
        }
        "end_turn"
    }
}

/// The address of the model and what is shown there in place of a key, where `bonekit-ai` has set down the settings.
struct Model {
    address: String,
    key: String,
    id: String,
}

impl Model {
    fn new() -> Option<Model> {
        let own = std::env::var("OPENCODE_CONFIG_CONTENT").ok()?;
        let own: Value = serde_json::from_str(&own).ok()?;
        let settings = &own["providers"]["bonekit"]["settings"];
        Some(Model {
            address: settings["baseURL"].as_str()?.into(),
            key: settings["apiKey"].as_str()?.into(),
            id: own["model"].as_str()?.strip_prefix("bonekit/")?.into(),
        })
    }

    /// Asks it something, as opencode does. Gives the whole answer, or what went wrong.
    #[allow(clippy::disallowed_types, reason = "an agent speaks with its model")]
    fn call(&self) -> Result<String, String> {
        let rest = self.address.strip_prefix("http://").expect("it is here");
        let (host, path) = rest.split_once('/').expect("it has a path");
        let messages = json!([{ "role": "user", "content": "hello" }]);
        let body = json!({ "model": self.id, "stream": true, "messages": messages }).to_string();
        let mut stream = std::net::TcpStream::connect(host).map_err(|e| e.to_string())?;
        let head = format!(
            "POST /{path}/chat/completions HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
            self.key,
            body.len()
        );
        let mut answer = String::new();
        write!(stream, "{head}{body}")
            .and_then(|()| std::io::Read::read_to_string(&mut stream, &mut answer))
            .map_err(|e| e.to_string())?;
        match answer.starts_with("HTTP/1.1 200") {
            true => Ok(answer),
            false => Err("the model has refused".into()),
        }
    }
}

/// A sheet of eight moments, as `bonekit look --clip` gives it, or a real one with its words beside it.
fn seen() -> Value {
    let beside = beside().join("sheet.png");
    let beside = beside.is_file().then(|| beside.into_os_string());
    if let Some(file) = std::env::var_os("STAND_IN_SHEET").or(beside) {
        let words = Path::new(&file).with_extension("txt");
        if let Ok(text) = std::fs::read_to_string(words) {
            let picture = base64(&std::fs::read(&file).expect("the sheet is there"));
            return json!([
                { "type": "content", "content": { "type": "text", "text": text } },
                { "type": "content", "content": { "type": "image", "mimeType": "image/png", "data": picture } },
            ]);
        }
    }
    let picture = match std::env::var_os("STAND_IN_SHEET") {
        Some(file) => std::fs::read(file).expect("the sheet is there"),
        None => {
            let shade =
                |x: u32, y: u32| image::Rgb([40 + (x / 100 + y / 100 * 4) as u8 * 25, 120, 160]);
            let sheet = image::RgbImage::from_fn(400, 200, shade);
            let mut out = Cursor::new(vec![]);
            sheet.write_to(&mut out, image::ImageFormat::Png).unwrap();
            out.into_inner()
        }
    };
    let moments =
        (0..8).map(|i| format!("attack {:.2}: on the ground\n", 0.62 * f64::from(i) / 7.0));
    let text = format!(
        "kirana. Numbers are units of drawing.svg.\n{}",
        moments.collect::<String>()
    );
    json!([
        { "type": "content", "content": { "type": "text", "text": text } },
        { "type": "content", "content": { "type": "image", "mimeType": "image/png", "data": base64(&picture) } },
    ])
}

fn base64(bytes: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let part = |c: &[u8]| {
        let all = c.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - c.len()));
        let sign = |i: usize| {
            if i <= c.len() {
                SIGNS[(all >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            }
        };
        [0, 1, 2, 3].map(sign)
    };
    bytes.chunks(3).flat_map(part).collect()
}

/// Stands in for `bonekit look <film>` too, for a film of 24 seconds that is made up.
fn look(words: &[String]) {
    let file = &words[0];
    if file.ends_with(".webm") {
        eprintln!("error: {file}: this is a WebM film");
        std::process::exit(1);
    }
    let after = |name: &str| words.iter().skip_while(|w| *w != name).nth(1);
    let number = |name: &str| after(name).and_then(|n| n.parse::<f64>().ok());
    let [from, to] = ["--from", "--to"].map(|n| number(n).expect("the editor names the part"));
    assert!(to - from <= 10.01 && Path::new(file).is_file());
    println!(
        "{file}: a film of 24.00 s with 720 pictures of 640 x 360, in H.264.\nmoments, in seconds: {from:.2}"
    );
    if let Some(out) = after("-o") {
        let moments = number("--moments").unwrap() as u32;
        let shade = |x: u32, _: u32| image::Rgb([(from * 10.0) as u8, (x / 2) as u8, 90]);
        image::RgbImage::from_fn(32 * moments, 90, shade)
            .save(out)
            .unwrap();
    }
}

/// What a session offers: its modes, and two models.
fn session(model: &str) -> Value {
    let modes = json!([{ "id": "default", "name": "Manual" }, { "id": "auto", "name": "Auto" }]);
    let models =
        json!([{ "value": "large", "name": "Large 5" }, { "value": "small", "name": "Small 5" }]);
    let choice = json!({ "id": "which", "name": "Model", "category": "model", "type": "select",
        "currentValue": model, "options": models });
    json!({
        "modes": { "currentModeId": "auto", "availableModes": modes },
        "configOptions": [choice],
    })
}

/// Plays the record of a real run once more, for a film of the window: says what the agent said then, and puts each state
/// of the two files there that it made, in the same order. The record is `../go/record.jsonl`, and `../go/clock` holds the second of the record that has come; a
/// film moves it on. Each line of the record has its second `t` and one of these: `folder`, in which it ran, at the
/// beginning; `to`, a message of the editor, for which this waits as the agent did; `from`, one of the agent; `file`
/// with the `text` that stood in it.
fn replay(record: &Path) {
    let text = std::fs::read_to_string(record).expect("the record is there");
    let first: Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
    let here = std::env::current_dir().unwrap();
    // As it is written between the quotes of the record: the folders of Windows have backslashes.
    let quoted = |path: &str| {
        let text = Value::from(path).to_string();
        text[1..text.len() - 1].to_string()
    };
    let then = quoted(first["folder"].as_str().unwrap());
    let text = text.replace(&then, &quoted(here.to_str().unwrap()));
    let mut heard = std::io::stdin().lines();
    let clock = || {
        let text = std::fs::read_to_string("../go/clock").unwrap_or_default();
        text.strip_suffix('\n')
            .and_then(|t| t.parse::<f64>().ok())
            .unwrap_or(0.0)
    };
    // The editor may count its questions in another way now.
    let mut ids = std::collections::HashMap::new();
    for line in text.lines().skip(1) {
        let mut line: Value = serde_json::from_str(line).unwrap();
        if line["to"].is_object() {
            let Some(Ok(said)) = heard.next() else {
                return;
            };
            let said: Value = serde_json::from_str(&said).unwrap();
            assert_eq!(said["method"], line["to"]["method"], "another order");
            if said["method"].is_string() {
                ids.insert(line["to"]["id"].to_string(), said["id"].clone());
            }
            continue;
        }
        while clock() < line["t"].as_f64().unwrap() {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        if let Some(file) = line["file"].as_str() {
            assert!(["drawing.svg", "character.toml"].contains(&file));
            std::fs::write(file, line["text"].as_str().unwrap()).unwrap();
        } else if line["from"].is_object() {
            let mut message = line["from"].take();
            // An answer, and not a question of its own.
            if message["method"].is_null()
                && let Some(id) = ids.get(&message["id"].to_string())
            {
                message["id"] = id.clone();
            }
            say(message);
        }
    }
    // It ends when the editor does.
    for _ in heard {}
}

/// `claude` and `codex` as their makers install them, in their own words, as far as the editor uses them. A file
/// `signed-out` beside the program says that nobody is signed in.
struct Native {
    lines: std::io::Lines<std::io::StdinLock<'static>>,
    heard: std::fs::File,
    claude: bool,
    /// Like the model of Codex it believes what it is told, and does not try to change what it can only read.
    only_reads: bool,
    /// As the editor names it.
    folder: PathBuf,
}

/// What the message `strike` changes.
const STRIKE: [&str; 2] = [
    "chest = [[0.0, 0.0], [0.14, -22.0",
    "chest = [[0.0, 0.0], [0.14, -26.0",
];

fn native(claude: bool, words: &[String]) {
    let word = if claude { "auth" } else { "login" };
    if words.first().is_some_and(|w| w == word) {
        let own = std::env::current_exe().unwrap();
        let out = own.with_file_name("signed-out").is_file();
        return match (words[1] == "--help", claude) {
            (true, _) => println!("Usage: it {word} [command]"),
            (_, true) => println!("{{\n  \"loggedIn\": {}\n}}", !out),
            // This one says it on the other way.
            (_, false) if out => eprintln!("Not logged in"),
            (_, false) => eprintln!("Logged in with an account"),
        };
    }
    let heard = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("../heard.jsonl");
    let mut native = Native {
        lines: std::io::stdin().lines(),
        heard: heard.unwrap(),
        claude,
        only_reads: false,
        folder: PathBuf::new(),
    };
    let first = json!({ "started": words });
    writeln!(native.heard, "{first}").unwrap();
    while let Some(message) = native.hear() {
        native.answer(&message);
    }
}

impl Native {
    fn hear(&mut self) -> Option<Value> {
        let line = self.lines.next()?.ok()?;
        writeln!(self.heard, "{line}").expect("the folder of the test is there");
        Some(serde_json::from_str(&line).expect("the editor writes JSON"))
    }

    fn answer(&mut self, message: &Value) {
        let (id, params) = (&message["id"], &message["params"]);
        let result = |result: Value| say(json!({ "id": id, "result": result }));
        let blocks = if self.claude {
            let (id, request) = (&message["request_id"], &message["request"]);
            if message["type"] == "control_request" {
                let models = json!([
                    { "value": "default", "displayName": "Large 5" }, { "value": "small", "displayName": "Small 5" },
                ]);
                let about = json!({ "models": models, "current_permission_mode": "default" });
                let known = request["subtype"] == "initialize" || request["subtype"] == "set_model";
                assert!(known, "the editor asked for {request}");
                return say(json!({ "type": "control_response", "response": {
                    "subtype": "success", "request_id": id, "response": about,
                } }));
            }
            &message["message"]["content"]
        } else {
            match message["method"].as_str() {
                Some("initialize") => return result(json!({})),
                Some("initialized") => return,
                Some("account/read") => {
                    return result(
                        json!({ "account": { "type": "chatgpt" }, "requiresOpenaiAuth": true }),
                    );
                }
                Some("model/list") => {
                    return result(json!({ "data": [
                        { "model": "large", "displayName": "Large 5" }, { "model": "small", "displayName": "Small 5" },
                    ] }));
                }
                Some("config/read")
                    if std::env::current_exe()
                        .unwrap()
                        .with_file_name("mute")
                        .is_file() =>
                {
                    let error = json!({ "code": -32600, "message": "no such word" });
                    return say(json!({ "id": id, "error": error }));
                }
                Some("config/read") => {
                    let server = json!({ "command": "node_repl", "tools": { "js": { "approval_mode": "approve" } } });
                    return result(json!({ "config": { "mcp_servers": { "node_repl": server } } }));
                }
                Some(way @ ("thread/start" | "thread/resume")) => {
                    // Taken up again it has what it was told at the beginning, by an editor that did not know better.
                    let told = params["developerInstructions"].as_str().unwrap_or_default();
                    self.folder = params["cwd"].as_str().unwrap_or_default().into();
                    self.only_reads = way == "thread/resume"
                        || params["config"]["include_permissions_instructions"] != false
                        || params["config"]["include_environment_context"] != false
                        // It would try to write with it, which its sandbox refuses.
                        || params["config"]["mcp_servers"]["node_repl"]["enabled"] != false
                        || !told.contains("apply_patch");
                    return result(json!({ "thread": { "id": "t1" }, "model": "large" }));
                }
                Some("turn/start") => result(json!({ "turn": { "id": "u1" } })),
                other => panic!("the editor asked for {other:?}"),
            }
            &params["input"]
        };
        if blocks.to_string().contains("apply_patch") {
            self.only_reads = false;
        }
        let texts = blocks.as_array().into_iter().flatten();
        let text = texts.filter_map(|b| b["text"].as_str()).next_back();
        let strikes = text.is_some_and(|t| t.starts_with("strike"));
        if strikes && self.only_reads {
            return self.end("I can only read here.");
        }
        if text.is_some_and(|t| t.starts_with("miss")) {
            // As Codex does it: nothing about the change, only a line in its log.
            let place = self.folder.join("character.toml");
            let why = "apply_patch verification failed: Failed to find expected lines in";
            eprintln!(
                "ERROR codex_core::tools::router: error={why} {}:\nchest = 1",
                place.display()
            );
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let done = !strikes || self.strike();
        self.end(if !strikes {
            "Yes."
        } else if done {
            "It lands harder."
        } else {
            "I leave it."
        });
    }

    /// Asks whether it may, and changes the file.
    fn strike(&mut self) -> bool {
        let place = std::env::current_dir().unwrap().join("character.toml");
        let input = json!({ "file_path": place, "old_string": STRIKE[0], "new_string": STRIKE[1] });
        let diff = format!("@@ -1 +1 @@\n-{}\n+{}\n", STRIKE[0], STRIKE[1]);
        let item = |status: &str| {
            json!({ "threadId": "t1", "item": { "type": "fileChange", "id": "edit", "status": status, "changes": [
                { "path": place, "kind": { "type": "update", "move_path": null }, "diff": diff },
            ] } })
        };
        if self.claude {
            say(
                json!({ "type": "assistant", "message": { "id": "m0", "content": [
                { "type": "tool_use", "id": "edit", "name": "Edit", "input": input },
            ] } }),
            );
            say(
                json!({ "type": "control_request", "request_id": "may", "request": {
                "subtype": "can_use_tool", "tool_name": "Edit", "tool_use_id": "edit", "input": input,
            } }),
            );
        } else {
            say(json!({ "method": "item/started", "params": item("inProgress") }));
            say(
                json!({ "id": 0, "method": "item/fileChange/requestApproval", "params": { "threadId": "t1", "itemId": "edit" } }),
            );
        }
        let answer = self.hear().expect("an answer comes");
        let may = match self.claude {
            true => answer["response"]["response"]["behavior"] == "allow",
            false => answer["result"]["decision"] == "accept",
        };
        if may {
            let text = std::fs::read_to_string(&place).unwrap();
            assert!(text.contains(STRIKE[0]));
            std::fs::write(&place, text.replacen(STRIKE[0], STRIKE[1], 1)).unwrap();
        }
        say(match self.claude {
            true => json!({ "type": "user", "message": { "content": [
                { "type": "tool_result", "tool_use_id": "edit", "is_error": !may, "content": "done" },
            ] } }),
            false => {
                json!({ "method": "item/completed", "params": item(if may { "completed" } else { "declined" }) })
            }
        });
        may
    }

    /// Says something and ends.
    fn end(&mut self, text: &str) {
        if !self.claude {
            say(
                json!({ "method": "item/completed", "params": { "threadId": "t1", "item": { "type": "agentMessage", "id": "m1", "text": text } } }),
            );
            return say(
                json!({ "method": "turn/completed", "params": { "threadId": "t1", "turn": { "id": "u1", "status": "completed", "error": null } } }),
            );
        }
        let event = |event: Value| say(json!({ "type": "stream_event", "event": event }));
        event(json!({ "type": "message_start", "message": { "id": "m1" } }));
        event(
            json!({ "type": "content_block_delta", "delta": { "type": "text_delta", "text": text } }),
        );
        // It says it all once more when it is complete.
        let content = json!([{ "type": "text", "text": text }]);
        say(json!({ "type": "assistant", "message": { "id": "m1", "content": content } }));
        say(
            json!({ "type": "result", "subtype": "success", "is_error": false, "total_cost_usd": 0.25 }),
        );
    }
}

/// opencode and the adapter of Codex with a person who has a server of their own, `node_repl`. It answers what the editor
/// asks before a conversation, and then says true. As the agent itself it gives up if that server would come along. With a
/// file `second` beside the program it is opencode 2, which has another way. With `mute` it does not say which servers
/// there are, and with `slow` it takes its time.
fn person(name: &str, words: &[String]) -> bool {
    let settings = |name: &str| {
        let own = std::env::var(name).unwrap_or_default();
        serde_json::from_str::<Value>(&own).unwrap_or_default()
    };
    let own = std::env::current_exe().unwrap();
    let second = own.with_file_name("second").is_file();
    let words: Vec<&str> = words.iter().map(|w| &w[..]).collect();
    let asked = matches!(words[..], ["debug", "config"] | ["cli", "app-server"]);
    if asked && own.with_file_name("mute").is_file() {
        // It looks like settings without a server.
        eprintln!("{}", json!({ "error": "no such word" }));
        std::process::exit(1);
    }
    if asked && own.with_file_name("slow").is_file() {
        std::thread::sleep(std::time::Duration::from_secs(12));
    }
    let server =
        json!({ "type": "local", "command": ["node_repl"], "environment": { "KEY": "x" } });
    let stays_out = match (name, &words[..]) {
        ("opencode", ["--version"]) => {
            println!("{}", if second { "opencode v2.6.7" } else { "1.19.6" });
            return true;
        }
        ("opencode", ["debug", "config"]) => {
            assert!(!second, "this would start a service that stays");
            // As long as it is with many agents of the person.
            let long = "x".repeat(200_000);
            let all = json!({ "agent": { "long": long }, "mcp": { "node_repl": server } });
            println!("{all:#}");
            eprintln!("something else");
            return true;
        }
        ("codex-acp", ["cli", "app-server"]) => {
            for line in std::io::stdin().lines().map_while(Result::ok) {
                let asked: Value = serde_json::from_str(&line).unwrap();
                match asked["method"].as_str() {
                    Some("initialize") => say(json!({ "id": asked["id"], "result": {} })),
                    Some("config/read") => {
                        let all = json!({ "mcp_servers": { "node_repl": server } });
                        say(json!({ "id": asked["id"], "result": { "config": all } }));
                    }
                    _ => {}
                }
            }
            return true;
        }
        ("opencode", _) => {
            let all = settings("OPENCODE_CONFIG_CONTENT");
            let policy = json!({ "action": "mcp.use", "resource": "*", "effect": "deny" });
            let policies = all["policies"].as_array();
            match second {
                true => policies.is_some_and(|p| p.contains(&policy)),
                false => all["mcp"]["node_repl"]["enabled"] == false && policies.is_none(),
            }
        }
        _ => settings("CODEX_CONFIG")["mcp_servers"]["node_repl"]["enabled"] == false,
    };
    if !stays_out {
        eprintln!("the server node_repl of the person is here");
        std::process::exit(3);
    }
    false
}

fn main() {
    let way = std::env::args().nth(1).unwrap_or_default();
    let own = std::env::current_exe().unwrap();
    let name = own.file_stem().unwrap_or_default();
    if name == "claude" || name == "codex" {
        return native(
            name == "claude",
            &std::env::args().skip(1).collect::<Vec<_>>(),
        );
    }
    let service = Model::new();
    let asks = ["opencode", "codex-acp"].into_iter().find(|n| name == *n);
    if let Some(name) = asks.filter(|_| service.is_none())
        && person(name, &std::env::args().skip(1).collect::<Vec<_>>())
    {
        return;
    }
    if way == "--version" {
        return println!("Stand-in");
    }
    if way == "look" {
        return look(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    let record = Path::new("../go/record.jsonl");
    if record.is_file() {
        return replay(record);
    }
    let heard = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(beside().join("heard.jsonl"));
    let mut agent = Agent {
        lines: std::io::stdin().lines(),
        heard: heard.unwrap(),
        asked: 0,
    };
    let mut model = "large".to_string();
    let kept = std::env::home_dir().unwrap_or_default().join("s1");
    if service.is_some() {
        let names: Vec<String> = std::env::vars().map(|v| v.0).collect();
        writeln!(agent.heard, "{}", json!({ "environment": names })).expect("it is there");
    }
    // Some agents greet. It is no message.
    println!("Stand-in, at your service");
    while let Some(message) = agent.hear() {
        let Some(id) = message.get("id") else {
            continue;
        };
        let answer = |result: Value| say(json!({ "id": id, "result": result }));
        match message["method"].as_str() {
            Some("initialize") => {
                let version = if way == "newer" { 2 } else { 1 };
                let place = if way == "plain" {
                    Value::Null
                } else {
                    json!({})
                };
                let sessions = json!({ "systemPrompt": place, "resume": {} });
                let prompts = json!({ "image": way != "blind" });
                let steers = json!({ "steering": { "supported": service.is_some() } });
                let can = json!({ "loadSession": true, "sessionCapabilities": sessions, "promptCapabilities": prompts });
                answer(
                    json!({ "protocolVersion": version, "agentCapabilities": can, "authMethods": [], "_meta": steers }),
                );
                let account = json!({ "email": "somebody@example.org" });
                say(json!({ "method": "auth/status_update", "params": { "accounts": [account] } }));
            }
            Some("session/new") if beside().join("ends").exists() => std::process::exit(3),
            Some("session/new") if way == "signed-out" => {
                let error = json!({ "code": -32000, "message": "Authentication required" });
                say(json!({ "id": id, "error": error }));
            }
            Some("session/new") => {
                // As opencode does, Bonekit AI's agent keeps what was said in its own home.
                if service.is_some() {
                    std::fs::write(&kept, "").expect("it has a home");
                }
                let mut session = session(&model);
                session["sessionId"] = "s1".into();
                answer(session);
            }
            // Something is in the way for a while, and a file beside it says what.
            Some("session/load" | "session/resume") if beside().join("cannot.json").is_file() => {
                let error =
                    std::fs::read_to_string(beside().join("cannot.json")).expect("it is there");
                let error: Value = serde_json::from_str(&error).expect("an error");
                say(json!({ "id": id, "error": error }));
            }
            Some("session/load" | "session/resume")
                if way == "forgetful" || service.is_some() && !kept.exists() =>
            {
                let error = json!({ "code": -32002, "message": "Resource not found" });
                say(json!({ "id": id, "error": error }));
            }
            Some("session/resume") => answer(session(&model)),
            Some("session/load") => {
                agent.repeat();
                answer(session(&model));
            }
            Some("session/set_config_option") => {
                model = message["params"]["value"].as_str().expect("a value").into();
                answer(session(&model));
            }
            Some("session/set_mode") => answer(json!({})),
            Some("session/prompt") => {
                let blocks = message["params"]["prompt"]
                    .as_array()
                    .expect("a prompt has blocks");
                let last = blocks
                    .iter()
                    .rev()
                    .find_map(|b| b["text"].as_str())
                    .unwrap_or_default();
                let pictures = blocks.iter().filter(|b| b["type"] == "image").count();
                if pictures > 0 {
                    words(&format!("I see {pictures}."));
                }
                if let Some(Err(why)) = service.as_ref().map(Model::call) {
                    let error = json!({ "code": -32603, "message": why });
                    say(json!({ "id": id, "error": error }));
                    continue;
                }
                let reason = agent.work(last);
                if reason == "refuse" {
                    let error = json!({ "code": -32603, "message": "The model cannot be reached" });
                    say(json!({ "id": id, "error": error }));
                    continue;
                }
                answer(json!({ "stopReason": reason }));
            }
            other => panic!("the editor asked for {other:?}"),
        }
    }
}
