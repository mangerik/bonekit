//! Starts `bonekit mcp` and speaks to it as clients do: those of today, which say with every request what they are, and
//! older ones, which begin with a handshake. tests/mcp.sh lets the official clients do the same.
#![allow(clippy::disallowed_types)]

#[path = "../../../tests/own.rs"]
mod own;

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

/// An empty folder of its own for each test, with a project in it and something beside the project.
fn scratch(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("mcp-{name}"));
    let _ = own::remove(&folder);
    fs::create_dir_all(folder.join("project")).unwrap();
    folder.canonicalize().unwrap()
}

struct Talk {
    program: Child,
    to: Option<ChildStdin>,
    from: BufReader<ChildStdout>,
    modern: bool,
    asked: u64,
}

impl Talk {
    fn start(project: &Path, modern: bool) -> Talk {
        Talk::start_with(project, &["mcp"], modern)
    }

    fn start_with(project: &Path, words: &[&str], modern: bool) -> Talk {
        Talk::start_as(project, words, modern, None)
    }

    /// As `bonekit-ai` starts it for a small model.
    fn start_as(project: &Path, words: &[&str], modern: bool, small: Option<&str>) -> Talk {
        let mut program = Command::new(env!("CARGO_BIN_EXE_bonekit"))
            .args(words)
            .envs(small.map(|name| (name, "1")))
            .current_dir(project)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let to = program.stdin.take();
        let from = BufReader::new(program.stdout.take().unwrap());
        let mut talk = Talk {
            program,
            to,
            from,
            modern,
            asked: 0,
        };
        if !modern {
            let hello = json!({ "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } });
            talk.ask("initialize", hello);
            talk.write(
                &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string(),
            );
        }
        talk
    }

    fn write(&mut self, line: &str) {
        writeln!(self.to.as_mut().unwrap(), "{line}").unwrap();
    }

    fn read(&mut self) -> Value {
        let mut line = String::new();
        self.from.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line:?}"))
    }

    /// The whole answer, checked to be one to this question.
    fn ask(&mut self, method: &str, mut params: Value) -> Value {
        self.asked += 1;
        if self.modern {
            params["_meta"] = json!({
                "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                "io.modelcontextprotocol/clientCapabilities": {},
            });
        }
        let question =
            json!({ "jsonrpc": "2.0", "id": self.asked, "method": method, "params": params });
        self.write(&question.to_string());
        let answer = self.read();
        assert_eq!(
            (&answer["jsonrpc"], &answer["id"]),
            (&json!("2.0"), &json!(self.asked))
        );
        answer
    }

    /// Whether a tool worked, the text it gave, and the whole result.
    fn call(&mut self, tool: &str, arguments: Value) -> (bool, String, Value) {
        let answer = self.ask(
            "tools/call",
            json!({ "name": tool, "arguments": arguments }),
        );
        let result = answer["result"].clone();
        let text = result["content"][0]["text"].as_str();
        let text = text.unwrap_or_else(|| panic!("{answer}")).to_string();
        (result["isError"] == false, text, result)
    }
}

impl Drop for Talk {
    /// The end of the input ends the program, by itself and in peace.
    fn drop(&mut self) {
        drop(self.to.take());
        let code = self.program.wait().unwrap().code();
        if !std::thread::panicking() {
            assert_eq!(code, Some(0));
        }
    }
}

/// What the same words give in a terminal.
fn bonekit(project: &Path, words: &[&str]) -> String {
    let program = Command::new(env!("CARGO_BIN_EXE_bonekit"))
        .args(words)
        .current_dir(project)
        .output()
        .unwrap();
    String::from_utf8(program.stdout).unwrap()
}

#[test]
fn a_client_of_today_is_answered_without_a_handshake() {
    let mut talk = Talk::start(&scratch("modern").join("project"), true);
    let found = talk.ask("server/discover", json!({}))["result"].clone();
    assert_eq!(found["supportedVersions"], json!(["2026-07-28"]));
    let abilities = &found["capabilities"];
    assert!(abilities["tools"].is_object() && abilities["resources"].is_object());
    assert!(abilities["extensions"]["io.modelcontextprotocol/skills"].is_object());
    let first = found["instructions"].as_str().unwrap();
    assert!(
        first.len() <= 1500 && first.contains("Call `guide` first"),
        "{}",
        first.len()
    );
    assert!(first.contains("no hints about what you changed"), "{first}");
    for method in [
        "server/discover",
        "tools/list",
        "resources/list",
        "skills/list",
    ] {
        let result = talk.ask(method, json!({}))["result"].clone();
        assert_eq!(result["resultType"], "complete", "{method}");
        assert!(
            result["ttlMs"].is_u64() && result["cacheScope"] == "public",
            "{method}"
        );
        assert_eq!(
            result["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
            "bonekit"
        );
    }
    let tools = talk.ask("tools/list", json!({}))["result"]["tools"].clone();
    let tools = tools.as_array().unwrap();
    let names: Vec<_> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "guide", "new", "check", "look", "move", "recolor", "text", "build"
        ]
    );
    for tool in tools {
        let only_reads =
            !["new", "move", "recolor", "text", "build"].contains(&tool["name"].as_str().unwrap());
        assert_eq!(tool["annotations"]["readOnlyHint"], only_reads);
        assert_eq!(tool["inputSchema"]["additionalProperties"], false);
    }
}

#[test]
fn an_older_client_is_answered_after_its_handshake() {
    let project = scratch("older").join("project");
    let mut talk = Talk::start(&project, false);
    let hello = |version| json!({ "protocolVersion": version, "capabilities": {} });
    for version in ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"] {
        let result = talk.ask("initialize", hello(version))["result"].clone();
        assert_eq!(result["protocolVersion"], version);
        assert_eq!(result["serverInfo"]["name"], "bonekit");
        assert!(
            result["instructions"]
                .as_str()
                .unwrap()
                .contains("Call `guide` first")
        );
    }
    // Who asks for another one gets the newest of these, and decides.
    let result = talk.ask("initialize", hello("2031-01-01"))["result"].clone();
    assert_eq!(result["protocolVersion"], "2025-11-25");
    assert_eq!(talk.ask("ping", json!({}))["result"], json!({}));
    let result = talk.ask("tools/list", json!({}))["result"].clone();
    assert_eq!(result["tools"].as_array().unwrap().len(), 8);
    assert!(result.get("resultType").is_none() && result.get("ttlMs").is_none());
    // 2025-03-26 may send several at once.
    talk.write(r#"[{"jsonrpc":"2.0","id":"a","method":"ping"},{"jsonrpc":"2.0","method":"x"},{"jsonrpc":"2.0","id":"b","method":"ping"}]"#);
    let both = talk.read();
    assert_eq!(
        (both.as_array().unwrap().len(), &both[1]["id"]),
        (2, &json!("b"))
    );
}

#[test]
fn the_files_of_the_character_can_be_read_where_it_is_the_project() {
    let project = scratch("own-files").join("project");
    let mut talk = Talk::start(&project, true);
    let listed = |talk: &mut Talk| {
        let result = talk.ask("resources/list", json!({}))["result"].clone();
        assert_eq!(result["ttlMs"], 0, "they change");
        let all = result["resources"].as_array().unwrap().clone();
        let all = all
            .into_iter()
            .map(|r| r["uri"].as_str().unwrap().to_string());
        all.filter(|uri| uri.starts_with("bonekit://"))
            .collect::<Vec<_>>()
    };
    assert!(listed(&mut talk).is_empty());
    let uri = "bonekit://character.toml";
    let code = |answer: Value| answer["error"]["code"].clone();
    assert_eq!(
        code(talk.ask("resources/read", json!({ "uri": uri }))),
        -32602
    );
    fs::write(project.join("drawing.svg"), "<svg/>").unwrap();
    fs::write(project.join("character.toml"), "a\nb\nc\nd").unwrap();
    assert_eq!(listed(&mut talk), [uri, "bonekit://drawing.svg"]);
    for (part, wanted) in [
        ("", "a\nb\nc\nd"),
        ("?from=2&to=3", "b\nc\n"),
        ("?from=4", "d"),
        ("?from=9", ""),
        ("?from=3&to=1", ""),
    ] {
        let answer = talk.ask("resources/read", json!({ "uri": format!("{uri}{part}") }));
        assert_eq!(answer["result"]["contents"][0]["text"], wanted, "{part}");
    }
    for other in ["bonekit://../secret", "bonekit://notes.md", "bonekit://"] {
        assert_eq!(
            code(talk.ask("resources/read", json!({ "uri": other }))),
            -32602,
            "{other}"
        );
    }
    #[cfg(unix)]
    {
        fs::write(project.parent().unwrap().join("secret"), "x").unwrap();
        fs::remove_file(project.join("drawing.svg")).unwrap();
        std::os::unix::fs::symlink("../secret", project.join("drawing.svg")).unwrap();
        let answer = talk.ask("resources/read", json!({ "uri": "bonekit://drawing.svg" }));
        assert_eq!(code(answer), -32602, "a link that leads out");
    }
}

#[test]
fn what_is_wrong_is_named_and_the_server_goes_on() {
    let mut talk = Talk::start(&scratch("wrong").join("project"), true);
    let code = |answer: &Value| {
        answer["error"]["code"]
            .as_i64()
            .unwrap_or_else(|| panic!("{answer}"))
    };
    assert_eq!(code(&talk.ask("tools/lists", json!({}))), -32601);
    assert_eq!(code(&talk.ask("tools/call", json!({}))), -32602);
    assert_eq!(
        code(&talk.ask("tools/call", json!({ "name": "shell" }))),
        -32602
    );
    let answer = talk.ask("resources/read", json!({ "uri": "file:///etc/passwd" }));
    assert_eq!(
        (code(&answer), &answer["error"]["data"]["uri"]),
        (-32602, &json!("file:///etc/passwd"))
    );
    assert_eq!(
        code(&talk.ask("skills/get", json!({ "uri": "skill://other/SKILL.md" }))),
        -32602
    );
    for (line, wanted) in [
        ("{ this is not", -32700),
        ("[]", -32600),
        (r#"{"jsonrpc":"2.0","id":7}"#, -32600),
        (r#"{"jsonrpc":"2.0","id":{},"method":"ping"}"#, -32600),
        (r#"{"jsonrpc":"2.0","id":7,"method":"tools/list"}"#, -32602),
        (
            r#"{"jsonrpc":"2.0","id":7,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28"}}}"#,
            -32602,
        ),
        (
            r#"{"jsonrpc":"2.0","id":7,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"1900-01-01"}}}"#,
            -32022,
        ),
    ] {
        talk.write(line);
        let answer = talk.read();
        assert_eq!(code(&answer), wanted, "{line}");
        if wanted == -32022 {
            assert_eq!(answer["error"]["data"]["supported"], json!(["2026-07-28"]));
        }
    }
    // Notifications, answers nobody asked for and empty lines get no answer. Two questions at once get two.
    talk.write("\n{\"jsonrpc\":\"2.0\",\"method\":\"notifications/cancelled\"}\n{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{}}");
    talk.write("{\"jsonrpc\":\"2.0\",\"id\":21,\"method\":\"ping\"}\n{\"jsonrpc\":\"2.0\",\"id\":22,\"method\":\"ping\"}");
    assert_eq!(
        [talk.read()["id"].clone(), talk.read()["id"].clone()],
        [21, 22]
    );
    // Wrong arguments are for the model to read.
    for (tool, arguments, message) in [
        ("look", json!({}), "missing field \"folder\""),
        (
            "look",
            json!({ "folder": "hero", "clips": "run" }),
            "unknown field \"clips\"",
        ),
        (
            "guide",
            json!({ "topic": "drawings" }),
            "guide knows the topics drawing, data,",
        ),
        ("check", json!({ "folder": "hero" }), "hero"),
        ("new", json!({ "folder": "two words" }), "use only letters"),
    ] {
        let (ok, text, _) = talk.call(tool, arguments);
        assert!(!ok && text.contains(message), "{message}\n{text}");
    }
}

#[test]
fn the_first_topic_comes_with_the_way_of_working() {
    let project = scratch("first-topic").join("project");
    let mut talk = Talk::start(&project, true);
    let [way, walk] = [&["guide"][..], &["guide", "walk"]].map(|words| bonekit(&project, words));
    let mut ask = || talk.call("guide", json!({ "topic": "walk" })).1;
    let first = ask();
    assert!(
        first.starts_with(way.trim_end()) && first.ends_with(&walk),
        "{first}"
    );
    assert_eq!(ask(), walk);
}

#[test]
fn a_character_is_made_with_the_tools_alone() {
    let project = scratch("tools").join("project");
    for modern in [true, false] {
        // As the system writes it, because the server answers so.
        let folder = Path::new(if modern { "a" } else { "b" }).join("hero");
        let folder = folder.to_str().unwrap();
        let mut talk = Talk::start(&project, modern);
        for topic in [
            None,
            Some("drawing"),
            Some("data"),
            Some("movement"),
            Some("game"),
            Some("example"),
            Some("mascot"),
            Some("picture"),
        ] {
            let arguments = topic.map_or(json!({}), |t| json!({ "topic": t }));
            let words: Vec<&str> = ["guide"].into_iter().chain(topic).collect();
            assert_eq!(talk.call("guide", arguments).1, bonekit(&project, &words));
        }
        let (ok, text, _) = talk.call("new", json!({ "folder": folder }));
        assert!(
            ok && project.join(folder).join("AGENTS.md").exists(),
            "{text}"
        );
        assert!(!talk.call("new", json!({ "folder": folder })).0);
        let pip = folder.replace("hero", "pip");
        assert!(talk.call("new", json!({ "folder": pip, "mascot": true })).0);
        let data = std::fs::read_to_string(project.join(&pip).join("character.toml")).unwrap();
        assert!(data.contains("kind = \"mascot\""));
        let toggle = folder.replace("hero", "toggle");
        let (ok, text, _) = talk.call("new", json!({ "folder": toggle, "ui": "switch" }));
        assert!(ok && text.contains("topic \"ui\""), "{text}");
        let data = fs::read_to_string(project.join(&toggle).join("character.toml")).unwrap();
        assert!(data.contains("kind = \"ui\""));
        // It is not held to the detail of a character.
        let (ok, _, result) = talk.call("build", json!({ "folder": toggle }));
        let said = &result["structuredContent"]["unfinished"];
        assert!(ok && said.is_null(), "{said}");
        // A finished one comes with its line for the page.
        let light = folder.replace("hero", "light");
        let (ok, text, _) = talk.call("new", json!({ "folder": light, "from": "switch" }));
        assert!(ok && text.contains("src=\"light.bonekit\""), "{text}");
        assert!(project.join(&light).join("drawn.css").exists());
        let (ok, text, _) = talk.call("new", json!({ "folder": "no", "from": "dog" }));
        assert!(!ok && text.contains("slider, progress"), "{text}");
        let two = json!({ "folder": "both", "ui": "loader", "mascot": true });
        assert!(!talk.call("new", two).0 && !project.join("both").exists());
        // A mascot that begins as a picture of the project, and the two side by side.
        let after = folder.replace("hero", "after");
        let picture = "picture-of-pip.png";
        bonekit(
            &project,
            &[
                "look",
                &pip,
                "--clip",
                "idle",
                "--moments",
                "1",
                "-o",
                picture,
            ],
        );
        let given = |name: &str| json!({ "folder": after, "mascot": true, "picture": name });
        assert!(!talk.call("new", given("../outside.png")).0);
        let (ok, text, _) = talk.call("new", given(picture));
        assert!(ok, "{text}");
        let (ok, text, result) = talk.call("look", json!({ "folder": after, "picture": true }));
        assert!(ok && text.contains("look the same in"), "{text}");
        assert_eq!(result["content"][1]["type"], "image");
        assert!(
            !talk
                .call("look", json!({ "folder": folder, "picture": true }))
                .0
        );

        let (ok, text, result) = talk.call("check", json!({ "folder": folder }));
        assert!(ok);
        let mut said: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(result["structuredContent"], said);
        // Only the server knows that the character is new.
        assert!(said["unfinished"].is_string(), "{text}");
        said.as_object_mut().unwrap().remove("unfinished");
        let printed = bonekit(&project, &["check", "--json", folder]);
        assert_eq!(said, serde_json::from_str::<Value>(&printed).unwrap());

        let arguments = json!({ "folder": folder, "clip": "walk", "moments": 4, "size": 200, "joints": true, "left": true });
        let (ok, text, result) = talk.call("look", arguments);
        let words = [
            "look",
            folder,
            "--clip",
            "walk",
            "--moments",
            "4",
            "--size",
            "200",
            "--joints",
            "--left",
            "-o",
            "walk.png",
        ];
        assert!(ok);
        // The command also says where the picture is.
        let printed = bonekit(&project, &words);
        assert_eq!(text, printed.split("painted ").next().unwrap());
        let picture = &result["content"][1];
        assert_eq!(
            (&picture["type"], &picture["mimeType"]),
            (&json!("image"), &json!("image/png"))
        );
        assert!(picture["data"].as_str().unwrap().starts_with("iVBORw0KGgo"));
        let (ok, text, _) = talk.call(
            "look",
            json!({ "folder": folder, "clip": "walk, run", "moments": 2 }),
        );
        assert!(
            ok && text.contains("walk 0.") && text.contains("run 0."),
            "{text}"
        );
        let (ok, text, _) = talk.call("look", json!({ "folder": folder, "clip": "jog" }));
        assert!(
            !ok && text.contains("there is no clip \"jog\", only idle"),
            "{text}"
        );
        let (ok, text, _) = talk.call("look", json!({ "folder": folder, "size": 5000 }));
        assert!(
            !ok && text.contains("--size has to be a number from 100 to 1000"),
            "{text}"
        );
        let (ok, text, _) = talk.call("look", json!({ "folder": "examples" }));
        assert!(ok && text.contains("CC BY 4.0"));

        let label = json!({ "folder": folder, "words": "Go!", "id": "label", "at": [100, 200], "size": 30, "into": "body" });
        let (ok, text, _) = talk.call("text", label);
        assert!(ok && text.contains("wrote \"Go!\""), "{text}");
        let (ok, text, _) = talk.call(
            "text",
            json!({ "folder": folder, "words": "Stop", "id": "label" }),
        );
        assert!(ok && text.contains("size 30"), "{text}");
        let (ok, text, _) = talk.call(
            "text",
            json!({ "folder": "../..", "words": "Hi", "id": "label" }),
        );
        assert!(!ok && text.contains("outside the project"), "{text}");
        let (ok, text, _) = talk.call("move", json!({ "folder": folder }));
        assert!(ok && text.contains("  nod "), "{text}");
        let nod = json!({ "folder": folder, "movement": "nod", "size": "big" });
        let (ok, text, _) = talk.call("move", nod);
        assert!(ok && text.contains("wrote [clip.nod]"), "{text}");
        let (ok, text, _) = talk.call("move", json!({ "folder": "../..", "movement": "nod" }));
        assert!(!ok && text.contains("outside the project"), "{text}");
        let (ok, _, result) = talk.call(
            "build",
            json!({ "folder": folder, "into": "game/characters" }),
        );
        let file = Path::new("game").join("characters").join("hero.bonekit");
        assert!(ok && project.join(&file).exists());
        assert_eq!(
            result["structuredContent"]["built"][0],
            file.display().to_string()
        );

        let data = project.join(folder).join("character.toml");
        let good = fs::read_to_string(&data).unwrap();
        fs::write(&data, good + "\n[walk]\nhesd = 3.0\n").unwrap();
        for tool in ["check", "build", "look"] {
            let (ok, text, _) = talk.call(tool, json!({ "folder": folder }));
            assert!(
                !ok && text.contains("[walk] hesd") && text.contains("character.toml"),
                "{tool}: {text}"
            );
        }
        // Nobody else is left behind in the project.
        assert!(!project.join("picture.png").exists());
    }
}

/// Everything in a folder with its content, also behind links.
/// An agent once stopped at 84 shapes. The editor makes the folder before the agent comes, so the server is started in it.
#[test]
fn a_new_character_that_is_still_thin_is_not_called_finished() {
    let project = scratch("thin").join("project");
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../characters");
    let put = |from: &str, to: &str| {
        for file in ["drawing.svg", "character.toml"] {
            fs::copy(examples.join(from).join(file), project.join(to).join(file)).unwrap();
        }
    };
    let unfinished = |talk: &mut Talk, tool: &str, folder: &str| {
        let (ok, text, result) = talk.call(tool, json!({ "folder": folder }));
        assert!(ok, "{text}");
        // The editor counts the hints for the person.
        let hints = result["structuredContent"]["hints"].to_string();
        assert!(!hints.contains("not finished"), "{hints}");
        let said = result["structuredContent"]["unfinished"].as_str();
        said.map(String::from)
    };
    for template in ["_template", "_mascot", "_switch"] {
        put(template, ".");
        let mut talk = Talk::start(&project, true);
        // An agent asks before it draws.
        assert!(talk.call("guide", json!({})).0);
        // Jalak has 47 shapes and 35 colours.
        put("jalak", ".");
        for tool in ["check", "build"] {
            let said = unfinished(&mut talk, tool, ".").expect(tool);
            assert!(said.contains("47 shapes and 35 colours"), "{said}");
            assert!(said.contains("at least 150 and 50"), "{said}");
        }
        put("oren", ".");
        assert_eq!(unfinished(&mut talk, "check", "."), None);
    }
    // A mascot may be flat, as the recipe says, but not thin. After a picture nothing is counted.
    put("_mascot", ".");
    let mut talk = Talk::start(&project, true);
    let rich = fs::read_to_string(project.join("drawing.svg")).unwrap();
    let flat: Vec<&str> = rich
        .lines()
        .filter(|l| !l.contains("Gradient id="))
        .collect();
    let mut flat = flat.join("\n");
    for n in 1..10 {
        flat = flat.replace(&format!(" data-line=\"{n}\""), "");
    }
    for (name, colour) in ["head", "leaf", "coat", "shoe", "iris", "blush"]
        .iter()
        .zip(1..)
    {
        for end in ["_g", "_l", "_r"] {
            flat = flat.replace(
                &format!("url(#{name}{end})"),
                &format!("#{colour}{colour}8844"),
            );
        }
    }
    // All in one colour.
    let thin = flat.split("=\"#").map(|piece| match piece.get(..6) {
        Some(c) if c.chars().all(|c| c.is_ascii_hexdigit()) => format!("101010{}", &piece[6..]),
        _ => piece.into(),
    });
    let thin = thin.collect::<Vec<_>>().join("=\"#");
    for (drawing, wanted) in [
        (&rich, Some("at least 150 and 50")),
        (&flat, None),
        (&thin, Some("at least 35 and 13")),
    ] {
        fs::write(project.join("drawing.svg"), drawing).unwrap();
        let said = unfinished(&mut talk, "check", ".");
        assert_eq!(said.is_some(), wanted.is_some(), "{said:?}");
        assert!(
            said.unwrap_or_default()
                .contains(wanted.unwrap_or_default())
        );
    }
    fs::write(project.join("picture.png"), "").unwrap();
    assert_eq!(unfinished(&mut talk, "check", "."), None);
    fs::remove_file(project.join("picture.png")).unwrap();
    // A small model is asked for less, in the recipe too.
    for (small, sizes) in [
        (None, [Some("at least 150 and 50"), None]),
        (
            Some("BONEKIT_SMALL_MODEL"),
            [Some("at least 60 and 25"), None],
        ),
    ] {
        put("_template", ".");
        let mut talk = Talk::start_as(&project, &["mcp"], true, small);
        let recipe = talk.call("guide", json!({ "topic": "character" })).1;
        let asked = ["at least 150 and 50", "**Draw at once, in four edits"];
        let asked = asked.map(|a| recipe.contains(a));
        assert_eq!(asked, [small.is_none(), small.is_some()]);
        for (from, wanted) in ["jalak", "oren"].iter().zip(sizes) {
            put(from, ".");
            let said = unfinished(&mut talk, "check", ".");
            assert_eq!(said.is_some(), wanted.is_some(), "{said:?}");
            assert!(
                said.unwrap_or_default()
                    .contains(wanted.unwrap_or_default())
            );
        }
    }
    // Whoever changes a character that was there before is left in peace, however small it is.
    put("jalak", ".");
    let mut talk = Talk::start(&project, true);
    assert_eq!(unfinished(&mut talk, "check", "."), None);
    assert_eq!(unfinished(&mut talk, "build", "."), None);
}

/// An agent once would not animate the character that was open, and made one of its own in a folder of it.
#[test]
fn where_the_project_is_a_character_there_is_no_second_one() {
    let project = scratch("second").join("project");
    let mut talk = Talk::start(&project, true);
    // In the folder of a game there may be many.
    assert!(talk.call("new", json!({ "folder": "old" })).0);
    for file in ["drawing.svg", "character.toml"] {
        fs::copy(project.join("old").join(file), project.join(file)).unwrap();
    }
    let whole = project.join("riko").display().to_string();
    for folder in ["original", "a/b", "./original", &whole, "."] {
        for mascot in [false, true] {
            let given = json!({ "folder": folder, "mascot": mascot });
            let (ok, text, _) = talk.call("new", given);
            assert!(!ok && text.contains("nothing was made"), "{folder}: {text}");
        }
    }
    assert_eq!(fs::read_dir(&project).unwrap().count(), 3);
    for tool in ["check", "look", "move", "recolor", "text", "build"] {
        let given = |folder: &str| match tool {
            "text" => {
                json!({ "folder": folder, "id": "label", "words": "Hi", "at": [0, 0], "size": 9 })
            }
            "recolor" => json!({ "folder": folder, "clip": "idle", "color": "#E8303A" }),
            _ => json!({ "folder": folder }),
        };
        let (ok, text, _) = talk.call(tool, given("old"));
        assert!(
            !ok && text.contains("not the character that is open"),
            "{tool}: {text}"
        );
        assert!(talk.call(tool, given(".")).0, "{tool}");
    }
    assert!(talk.call("look", json!({ "folder": "examples" })).0);
}

fn content(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = vec![];
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        match path.is_dir() {
            true => {
                out.push((path.clone(), vec![]));
                out.extend(content(&path));
            }
            false => out.push((path.clone(), fs::read(&path).unwrap_or_default())),
        }
    }
    out.sort();
    out
}

fn film() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/films/square-h264.mp4")
}

#[test]
fn a_film_of_the_project_comes_back_as_a_sheet() {
    let project = scratch("film").join("project");
    fs::copy(film(), project.join("jump.mp4")).unwrap();
    fs::write(project.join("notes.mp4"), "only words").unwrap();
    let mut talk = Talk::start(&project, true);
    let part = json!({ "folder": "jump.mp4", "from": 0.25, "to": 0.5, "moments": 4, "size": 200 });
    let (ok, text, result) = talk.call("look", part);
    let words = "look jump.mp4 --from 0.25 --to 0.5 --moments 4 --size 200";
    let words: Vec<&str> = words.split(' ').collect();
    assert!(ok && text.contains("moments, in seconds: 0.25 0.33 0.42 0.50"));
    assert_eq!(text, bonekit(&project, &words));
    let picture = &result["content"][1];
    assert_eq!(picture["mimeType"], "image/png");
    assert!(picture["data"].as_str().unwrap().len() > 1000);
    for (arguments, message) in [
        (
            json!({ "folder": "notes.mp4" }),
            "no film that bonekit knows",
        ),
        (
            json!({ "folder": "jump.mp4", "from": 3 }),
            "only 1.00 s long",
        ),
        (
            json!({ "folder": "jump.mp4", "clip": "walk" }),
            "--clip is for a character",
        ),
    ] {
        let (ok, text, _) = talk.call("look", arguments);
        assert!(!ok && text.contains(message), "{message}\n{text}");
    }
}

#[test]
fn a_second_folder_gives_films_and_nothing_else() {
    let top = scratch("films");
    let films = top.join("films");
    fs::create_dir_all(&films).unwrap();
    fs::copy(film(), films.join("jump.mp4")).unwrap();
    fs::copy(film(), top.join("other.mp4")).unwrap();
    // It is read for what it is, not for its name.
    fs::create_dir_all(films.join("hero")).unwrap();
    fs::write(films.join("hero/character.toml"), "").unwrap();
    let words = ["mcp", ".", "--films", films.to_str().unwrap()];
    let mut talk = Talk::start_with(&top.join("project"), &words, true);
    let whole = |path: &str| films.join(path).display().to_string();
    let (ok, text, _) = talk.call(
        "look",
        json!({ "folder": whole("jump.mp4"), "from": 0.1, "moments": 2 }),
    );
    assert!(ok && text.contains("a film of"), "{text}");
    for path in [whole("../other.mp4"), whole("hero"), whole("gone.mp4")] {
        let (ok, text, _) = talk.call("look", json!({ "folder": path }));
        assert!(
            !ok && text.contains("lies outside the project"),
            "{path}: {text}"
        );
    }
    let (ok, text, _) = talk.call("look", json!({ "folder": whole("hero/character.toml") }));
    assert!(!ok && text.contains("this is no film"), "{text}");
    let (ok, text, _) = talk.call("check", json!({ "folder": whole("hero") }));
    assert!(!ok && text.contains("lies outside the project"), "{text}");
    // Without it the same film is refused.
    let mut talk = Talk::start(&top.join("project"), true);
    let (ok, _, _) = talk.call("look", json!({ "folder": whole("jump.mp4") }));
    assert!(!ok);
}

#[test]
fn nothing_outside_the_project_is_read_or_written() {
    let top = scratch("outside");
    let (project, outside) = (top.join("project"), top.join("outside"));
    for name in ["outside/secret", "project/own"] {
        bonekit(&top, &["new", name]);
    }
    fs::copy(film(), outside.join("jump.mp4")).unwrap();
    let mut paths: Vec<String> = [
        "..",
        "../outside/secret",
        "own/../../outside/secret",
        "missing/../../outside/secret",
        "../outside/new",
        "../outside/jump.mp4",
        "own/../../outside/jump.mp4",
        "/",
    ]
    .map(String::from)
    .into();
    paths.push(outside.join("secret").display().to_string());
    paths.push(outside.join("new").display().to_string());
    paths.push(outside.join("jump.mp4").display().to_string());
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink(&outside, project.join("link")).unwrap();
        symlink(outside.join("nothing"), project.join("dangling")).unwrap();
        // A film of the project that is a link to another.
        symlink(outside.join("jump.mp4"), project.join("jump.mp4")).unwrap();
        paths.extend(
            [
                "jump.mp4",
                "link/jump.mp4",
                "link/secret",
                "link/new",
                "link",
                "dangling",
                "dangling/new",
                "own/../link/secret",
            ]
            .map(String::from),
        );
        // A folder of the project whose files are links to others.
        for (folder, file, other) in [
            ("a", "drawing.svg", "character.toml"),
            ("b", "character.toml", "drawing.svg"),
        ] {
            fs::create_dir(project.join(folder)).unwrap();
            symlink(
                outside.join("secret").join(file),
                project.join(folder).join(file),
            )
            .unwrap();
            fs::copy(
                project.join("own").join(other),
                project.join(folder).join(other),
            )
            .unwrap();
            paths.push(folder.into());
        }
    }
    let before = content(&outside);
    let mut talk = Talk::start(&project, true);
    for path in &paths {
        for tool in ["new", "check", "look", "text", "build"] {
            // Folder "a" and "b" exist, which is another reason not to make them.
            let (ok, text, _) = talk.call(tool, json!({ "folder": path }));
            let refused =
                text.contains("lies outside the project") || (tool == "new" && path.len() == 1);
            assert!(!ok && refused, "{tool} {path}: {text}");
        }
        if path.len() > 1 {
            let (ok, text, _) = talk.call("build", json!({ "folder": "own", "into": path }));
            assert!(
                !ok && text.contains("lies outside the project"),
                "into {path}: {text}"
            );
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        // The file to write, and the draft beside it, may be links as well.
        for name in ["own.bonekit", "own.bonekit.draft"] {
            let link = project.join("own").join(name);
            symlink(outside.join("secret/drawing.svg"), &link).unwrap();
            let (ok, text, _) = talk.call("build", json!({ "folder": "own" }));
            assert!(
                !ok && text.contains("lies outside the project"),
                "{name}: {text}"
            );
            fs::remove_file(link).unwrap();
        }
        // So may the drawing be, and then its draft lies beside the file that it leads to.
        let [own, shared] = ["own/drawing.svg", "shared.svg"].map(|f| project.join(f));
        fs::rename(&own, &shared).unwrap();
        symlink(&shared, &own).unwrap();
        let draft = project.join("shared.svg.draft");
        symlink(outside.join("secret/drawing.svg"), &draft).unwrap();
        let ask = json!({ "folder": "own", "words": "Buy" });
        let (ok, text, _) = talk.call("text", ask);
        assert!(!ok && text.contains("lies outside the project"), "{text}");
        fs::remove_file(draft).unwrap();
        fs::remove_file(&own).unwrap();
        fs::rename(shared, own).unwrap();
    }
    assert_eq!(content(&outside), before);
    // What is inside works, whichever way it is named.
    for path in [
        "own",
        "./own",
        "own/../own",
        &project.join("own").display().to_string(),
    ] {
        let (ok, text, _) = talk.call("check", json!({ "folder": path }));
        assert!(ok, "{path}: {text}");
    }
}

#[test]
fn a_whole_home_is_no_project() {
    let top = scratch("home");
    let project = top.join("project");
    let start = |folder: &Path, home: &Path| {
        let program = Command::new(env!("CARGO_BIN_EXE_bonekit"))
            .arg("mcp")
            .arg(folder)
            .env("HOME", home)
            .env("USERPROFILE", home)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        (
            program.status.code(),
            String::from_utf8(program.stderr).unwrap(),
        )
    };
    let disk = project.ancestors().last().unwrap();
    for (folder, home) in [(&top, &top), (&top, &project), (&disk.to_path_buf(), &top)] {
        let (code, text) = start(folder, home);
        assert!(
            code == Some(2) && text.contains("Name the project: bonekit mcp <folder>"),
            "{text}"
        );
    }
    assert_eq!(start(&project, &top), (Some(0), String::new()));
    assert_eq!(start(&project.join("missing"), &top).0, Some(2));
}

#[test]
fn the_skill_comes_as_the_extension_asks() {
    let mut talk = Talk::start(&scratch("skill").join("project"), true);
    let skill = talk.ask("skills/list", json!({}))["result"]["skills"][0].clone();
    let uri = "skill://bonekit/SKILL.md";
    assert_eq!(
        (&skill["uri"], &skill["frontmatter"]["name"]),
        (&json!(uri), &json!("bonekit"))
    );
    assert!(skill["frontmatter"]["description"].as_str().unwrap().len() > 100);
    assert_eq!(
        talk.ask("skills/get", json!({ "uri": uri }))["result"]["skill"],
        skill
    );
    let files = skill["resources"].as_array().unwrap();
    assert_eq!((files.len(), &files[0]["uri"]), (2, &json!(uri)));
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills/bonekit");
    for file in files {
        let name = file["uri"].as_str().unwrap().rsplit('/').next().unwrap();
        let bytes = fs::read(source.join(name)).unwrap();
        assert_eq!(file["size"], bytes.len());
        assert_eq!(file["digest"].as_str().unwrap().len(), "sha256:".len() + 64);
        let read = talk.ask("resources/read", json!({ "uri": file["uri"] }))["result"]["contents"]
            [0]
        .clone();
        match name {
            "SKILL.md" => assert_eq!(read["text"].as_str().unwrap().as_bytes(), bytes),
            _ => assert!(read["blob"].as_str().unwrap().starts_with("iVBORw0KGgo")),
        }
    }
}

#[test]
fn a_drawing_alone_is_shown_and_not_made_a_character() {
    let project = scratch("alone").join("project");
    let text = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 9 9\"><path id=\"tail\" d=\"M1 1h7v7z\"/></svg>";
    fs::write(project.join("drawing.svg"), text).unwrap();
    let mut talk = Talk::start(&project, true);
    let (ok, said, whole) = talk.call("look", json!({ "folder": "." }));
    assert!(ok && said.contains("just a drawing"), "{said}");
    assert!(whole["content"][1]["data"].is_string());
    let (ok, said, _) = talk.call("look", json!({ "folder": ".", "part": "tail" }));
    assert!(ok && said.contains("\"tail\""), "{said}");
    let (ok, said, _) = talk.call("check", json!({ "folder": "." }));
    assert!(ok && said.contains("just a drawing"), "{said}");
    let (ok, said, _) = talk.call("build", json!({ "folder": "." }));
    assert!(!ok && said.contains("just a drawing"), "{said}");
    assert!(!project.join("character.toml").exists());
}
