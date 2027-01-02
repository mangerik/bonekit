//! Bonekit AI in the real window without a screen: the real `bonekit-ai`, the fake gateway of tests/gateway/fake.mjs and
//! the stand-in in the place of opencode. No AI, no account and no network but this computer's own. Started by
//! tests/ai-editor.sh, which starts the gateway too. Every state is painted into target/pictures/ai-*.png.
#![cfg(unix)]

mod kit;

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui::{Event, Key, Modifiers, Vec2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use kit::own;
use kit::{Window, programs, stand_in};
use serde_json::{Value, json};

const LARGE: Vec2 = vec2(1600.0, 1000.0);
const OWN: [&str; 2] = ["claude-agent-acp", "bonekit"];

fn gateway() -> String {
    std::env::var("FAKE_GATEWAY").expect("tests/ai-editor.sh starts it")
}

/// An order that only the fake gateway knows.
#[allow(clippy::disallowed_types, reason = "the gateway is another program")]
fn order(path: &str, body: Value) -> Value {
    let address = gateway();
    let host = address.strip_prefix("http://").unwrap();
    let mut stream = std::net::TcpStream::connect(host).unwrap();
    let (body, mut answer) = (body.to_string(), String::new());
    write!(
        stream,
        "POST /fake/{path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    stream.read_to_string(&mut answer).unwrap();
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    let from = answer.find('{').unwrap();
    let to = answer.rfind('}').unwrap();
    serde_json::from_str(&answer[from..=to]).unwrap()
}

fn copy(id: &str, folder: &Path) {
    std::fs::create_dir_all(folder).unwrap();
    for file in ["character.toml", "drawing.svg"] {
        let from = kit::root().join("characters").join(id).join(file);
        std::fs::copy(from, folder.join(file)).unwrap();
    }
}

/// A character in a folder of its own, with programs beside it.
struct Place {
    folder: PathBuf,
}

impl Place {
    fn new(test: &str) -> Place {
        order("switch", json!({}));
        let folder = kit::own_folder(test).join("my-game/kirana");
        copy("kirana", &folder);
        Place { folder }
    }

    fn top(&self) -> &Path {
        self.folder.parent().unwrap()
    }

    /// The name of the account of this test.
    fn account(&self) -> String {
        let own = self.top().parent().unwrap().file_name().unwrap();
        own.to_str().unwrap().into()
    }

    fn settings(&self) -> PathBuf {
        self.top().join("bonekit-ai")
    }

    /// All that the agent may write beside the character, on macOS.
    fn home(&self) -> PathBuf {
        self.settings().join("agent/home")
    }

    /// The real `bonekit-ai`, which keeps everything in the folder of this test and says when it has answered.
    fn bring(&self) {
        let settings = self.settings();
        let agent = settings.join("agent/opencode-2.6.6");
        std::fs::create_dir_all(&agent).unwrap();
        std::fs::copy(stand_in(), agent.join("opencode")).unwrap();
        // What it looks at, painted by the real `bonekit`.
        let sheet = PathBuf::from(std::env::var("SHEET").expect("tests/ai-editor.sh paints it"));
        std::fs::create_dir_all(self.home()).unwrap();
        for end in ["png", "txt"] {
            let to = self.home().join("sheet").with_extension(end);
            std::fs::copy(sheet.with_extension(end), to).unwrap();
        }
        let real = std::env::var("BONEKIT_AI").expect("tests/ai-editor.sh builds it");
        let (kept, answered) = (settings.display(), self.top().join("answered"));
        let program = self.top().join("programs/bonekit-ai");
        let text = format!(
            "#!/bin/sh\nBONEKIT_AI_SETTINGS='{kept}' '{real}' \"$@\"\nend=$?\n: > '{}'\nexit $end\n",
            answered.display()
        );
        std::fs::write(&program, text).unwrap();
        let may = std::os::unix::fs::PermissionsExt::from_mode(0o755);
        std::fs::set_permissions(&program, may).unwrap();
    }

    fn connect(&self) {
        let page = format!("{}/credits", gateway());
        let settings = json!({ "gateway": gateway(), "credits_page": page }).to_string();
        std::fs::write(self.settings().join("settings.json"), settings).unwrap();
    }

    /// As it is after somebody has signed in, with these credits.
    fn sign_in(&self, credits: u64) {
        self.signs_in(json!({ "credits": credits }));
    }

    /// The same with everything that the fake gateway can set.
    fn signs_in(&self, mut what: Value) {
        what["account"] = self.account().into();
        let said = order("account", what);
        let token = json!({ "gateway": gateway(), "token": said["token"] }).to_string();
        std::fs::write(self.settings().join("token.json"), token).unwrap();
    }

    /// A run of the past.
    fn ran(&self, hours: u64, model: &str, purpose: &str, result: &str, cost: u64) {
        let run = json!({
            "account": self.account(), "model": model, "purpose": purpose, "result": result,
            "charged_credits": cost, "hours_ago": hours,
        });
        order("run", run);
    }

    fn window(&self, path: &Path, names: &[&str]) -> Window {
        self.sized(path, names, LARGE)
    }

    fn sized(&self, path: &Path, names: &[&str], size: Vec2) -> Window {
        let mut window = Window::sized(Some(path.into()), size, 2.0);
        let places = programs(&self.folder, names);
        let _ = std::fs::remove_file(self.top().join("answered"));
        window.harness.state_mut().look_for_agents_in(places);
        window.harness.state_mut().show_agent(true);
        window.run(3);
        window
    }

    /// With Bonekit AI on offer and these credits.
    fn ready(&self, names: &[&str], credits: Option<u64>) -> Window {
        programs(&self.folder, names);
        self.bring();
        self.connect();
        if let Some(credits) = credits {
            self.sign_in(credits);
        }
        let mut window = self.window(&self.folder.clone(), names);
        self.answered(&mut window);
        window
    }

    /// The editor after a new start, with everything that it has remembered.
    fn once_more(&self) -> Window {
        let mut window = Window::sized(Some(self.folder.clone()), LARGE, 2.0);
        let _ = std::fs::remove_file(self.top().join("answered"));
        let places = [self.top().join("programs")];
        let app = window.harness.state_mut();
        app.look_for_agents_in_and_remember(&places);
        self.answered(&mut window);
        window
    }

    /// How often the editor has asked the agent for this.
    fn asked(&self, method: &str) -> usize {
        let heard = self.heard();
        heard.iter().filter(|m| m["method"] == method).count()
    }

    /// Until `bonekit-ai` has said how things are.
    fn answered(&self, window: &mut Window) {
        let start = Instant::now();
        while !self.top().join("answered").exists() {
            assert!(start.elapsed() < Duration::from_secs(20), "no answer");
            std::thread::sleep(Duration::from_millis(10));
            window.run(1);
        }
        for _ in 0..20 {
            std::thread::sleep(Duration::from_millis(10));
            window.run(1);
        }
    }

    fn heard(&self) -> Vec<Value> {
        let text = std::fs::read_to_string(self.home().join("heard.jsonl")).unwrap_or_default();
        // The agent may be writing the last line right now.
        text.split_inclusive('\n')
            .filter(|l| l.ends_with('\n'))
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = own::remove(self.top().parent().unwrap());
    }
}

fn said(window: &Window, begin: &str) -> bool {
    let has = |l: String| l.starts_with(begin);
    let mut all = window
        .harness
        .query_all_by(|n| n.label().or(n.value()).is_some_and(has));
    all.next().is_some()
}

/// All of what begins with these words.
fn words(window: &Window, begin: &str) -> String {
    let text = |n: &egui_kittest::kittest::AccessKitNode| n.label().or(n.value());
    let mut all = window
        .harness
        .query_all_by(|n| text(n).is_some_and(|l| l.starts_with(begin)));
    text(&all.next().unwrap().accesskit_node()).unwrap()
}

/// What the past runs in the settings have cost, from the top down.
fn costs(window: &Window) -> Vec<u64> {
    let cost = |n: &egui_kittest::kittest::AccessKitNode| {
        let said = n.label().or(n.value())?;
        said.strip_suffix(" credits")?.parse::<u64>().ok()
    };
    let all = window.harness.query_all_by(|n| cost(n).is_some());
    let place = |n: egui_kittest::Node| (n.rect().top() as i32, cost(&n.accesskit_node()).unwrap());
    let mut all: Vec<_> = all.map(place).collect();
    all.sort_by_key(|(top, _)| *top);
    all.into_iter().map(|(_, cost)| cost).collect()
}

/// The code of a sign-in, such as 1A2B-3C4D.
fn code(window: &Window) -> String {
    let text = |n: &egui_kittest::kittest::AccessKitNode| n.label().or(n.value());
    let is_code = |l: String| l.len() == 9 && l.as_bytes()[4] == b'-';
    let node = window.harness.get_by(|n| text(n).is_some_and(is_code));
    text(&node.accesskit_node()).unwrap()
}

#[track_caller]
fn wait_for(window: &mut Window, begin: &str) {
    let start = Instant::now();
    while !said(window, begin) {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "nobody said: {begin}"
        );
        std::thread::sleep(Duration::from_millis(10));
        window.run(1);
    }
    window.run(2);
}

fn show(window: &mut Window, name: &str) {
    window.harness.event(Event::PointerGone);
    window.run(3);
    window.picture(&format!("ai-{name}"));
}

fn write(window: &mut Window, field: &str, text: &str) {
    window.harness.get_by_label(field).click();
    window.run(2);
    window.harness.event(Event::Text(text.into()));
    window.run(2);
}

fn tell(window: &mut Window, text: &str) {
    write(window, "Say what should change", text);
    window.key(Key::Enter);
    if window.harness.query_by_label("Go on").is_some() {
        window.press("Go on");
    }
}

/// Opens the list and presses this row. The name of the model alone is a button of the list.
fn choose(window: &mut Window, from: &str, row: &str) {
    window.press(from);
    window.press(row);
}

const COST: &str = "About 5 to 15 credits, never more than 20";

/// A copy without `bonekit-ai`, as one that was built from the source, or with one that knows no gateway.
#[test]
#[ignore = "needs bonekit-ai"]
fn without_a_gateway_nothing_shows() {
    let place = Place::new("ai-none");
    let paint = |all: &mut Vec<image::RgbaImage>, window: &mut Window| {
        window.harness.event(Event::PointerGone);
        window.run(5);
        all.push(window.harness.render().unwrap());
    };
    let some = ["claude-agent-acp", "codex-acp", "bonekit"];
    let round = |here: bool, gateway: bool| {
        let mut all = vec![];
        for names in [&["bonekit"][..], &OWN, &some] {
            let _ = own::remove(place.top().join("programs"));
            let _ = own::remove(place.settings());
            programs(&place.folder, names);
            if here {
                place.bring();
            }
            if gateway {
                place.connect();
            }
            for path in [&place.folder, &place.top().join("empty")] {
                std::fs::create_dir_all(path).unwrap();
                let mut window = place.window(path, names);
                if here {
                    place.answered(&mut window);
                } else {
                    window.run(20);
                }
                window.harness.state_mut().seek(0.0);
                paint(&mut all, &mut window);
                let agent = [
                    "Agent: Claude Code",
                    "Agent: Choose an agent",
                    "Agent: No agent",
                ];
                for name in agent {
                    if window.harness.query_by_label(name).is_some() {
                        window.press(name);
                        paint(&mut all, &mut window);
                        window.key(Key::Escape);
                    }
                }
                window.command(Modifiers::COMMAND, Key::Comma);
                for page in ["Agents", "Editor", "Files", "Shortcuts", "About"] {
                    window.press(page);
                    paint(&mut all, &mut window);
                    assert_eq!(said(&window, "Bonekit AI"), gateway);
                }
                window.key(Key::Escape);
                guide(&mut window);
                paint(&mut all, &mut window);
                assert_eq!(said(&window, "Bonekit AI."), gateway);
                let today = names.len() == 1 && !gateway;
                assert_eq!(said(&window, "None is on this computer yet"), today);
            }
        }
        all
    };
    // Nobody in the welcome moves by itself, or no two pictures would be the same.
    let motion = kit::settings().join("motion.txt");
    let before = std::fs::read(&motion).ok();
    std::fs::create_dir_all(kit::settings()).unwrap();
    std::fs::write(&motion, "less").unwrap();
    // The settings list the folders that were opened, so both have been before the first picture.
    for path in [&place.folder, &place.top().join("empty")] {
        std::fs::create_dir_all(path).unwrap();
        place.window(path, &OWN);
    }
    let today = round(false, false);
    let ours = round(true, false);
    assert!(today.len() >= 44, "{}", today.len());
    assert_eq!(today.len(), ours.len());
    for (i, (a, b)) in today.iter().zip(&ours).enumerate() {
        assert!(a == b, "picture {i} is another one");
    }
    // The same pictures do see it once there is a gateway.
    let with = round(true, true);
    let same = today.iter().zip(&with).filter(|(a, b)| a == b).count();
    assert!(same < today.len());
    match before {
        Some(text) => std::fs::write(&motion, text).unwrap(),
        None => std::fs::remove_file(&motion).unwrap(),
    }
}

#[test]
#[ignore = "needs bonekit-ai and the fake gateway"]
fn signs_in_and_goes_from_the_estimate_to_the_cost() {
    let place = Place::new("ai-run");
    let mut window = place.ready(&OWN, None);
    // The person's own agent stays the one that is chosen.
    window.harness.get_by_label("Agent: Claude Code");
    window.press("Agent: Claude Code");
    show(&mut window, "list-signed-out");
    window.press("Bonekit AI, not signed in");
    wait_for(&mut window, "Sign in to use Bonekit AI");
    show(&mut window, "signed-out");
    order("switch", json!({ "interval": 1 }));
    window.press("Sign in");
    wait_for(&mut window, "Say yes in your browser");
    show(&mut window, "signing-in");
    let code = code(&window);
    // Another device has the only place. The code stays, until there is room and the person says yes again.
    order(
        "account",
        json!({ "account": place.account(), "credits": 1000 }),
    );
    order("switch", json!({ "max_devices": 1 }));
    order(
        "approve",
        json!({ "user_code": code, "account": place.account() }),
    );
    for _ in 0..25 {
        std::thread::sleep(Duration::from_millis(100));
        window.run(1);
    }
    assert!(said(&window, "Say yes in your browser") && said(&window, &code));
    order("switch", json!({ "max_devices": 2 }));
    order(
        "approve",
        json!({ "user_code": code, "account": place.account() }),
    );
    wait_for(&mut window, "You are signed in");
    show(&mut window, "kept-in-a-file");
    window.press("Go on");
    wait_for(&mut window, "Choose a model");
    show(&mut window, "choose-a-model");
    choose(&mut window, "Agent: Bonekit AI", "Fake small");
    wait_for(&mut window, COST);
    window.press("Agent: Bonekit AI");
    show(&mut window, "list-of-models");
    window.key(Key::Escape);
    show(&mut window, "before-a-run");

    // Where the words go, once for each model.
    write(&mut window, "Say what should change", "strike harder");
    show(&mut window, "ready-to-send");
    window.key(Key::Enter);
    wait_for(&mut window, "This goes to Nobody through Bonekit");
    show(&mut window, "where-the-words-go");
    assert!(place.heard().is_empty());
    order("switch", json!({ "word_ms": 100 }));
    window.press("Go on");
    wait_for(&mut window, "Bonekit AI is at work");
    show(&mut window, "at-work");
    wait_for(&mut window, "Changed in attack");
    wait_for(&mut window, "Done in ");
    show(&mut window, "after-a-run");
    let line = words(&window, "Done in ");
    assert!(line.contains(" · 13 credits · 987 left"), "{line}");
    // What the agent says about dollars is none of our numbers.
    assert!(!said(&window, "0.25"));

    // It gets the environment that bonekit-ai has set down, and no rules of the editor.
    let heard = place.heard();
    let names = heard[0]["environment"].as_array().unwrap();
    let known = [
        "PATH",
        "LANG",
        "LC_ALL",
        "HOME",
        "USERPROFILE",
        "TMPDIR",
        "TEMP",
        "TMP",
        "OPENCODE_CONFIG_CONTENT",
        "OPENCODE_DISABLE_PROJECT_CONFIG",
        "OPENCODE_DISABLE_CLAUDE_CODE",
        "OPENCODE_DISABLE_MODELS_FETCH",
        "OPENCODE_DISABLE_AUTOUPDATE",
        "BONEKIT_SMALL_MODEL",
        // macOS gives it to every program by itself.
        "__CF_USER_TEXT_ENCODING",
    ];
    for name in names {
        assert!(known.contains(&name.as_str().unwrap()), "{name}");
    }
    // This model is not Claude, so the tools of Bonekit are told to ask less of it.
    let begun = heard.iter().find(|m| m["method"] == "session/new").unwrap();
    assert_eq!(
        begun["params"]["mcpServers"][0]["env"],
        json!([{ "name": "BONEKIT_SMALL_MODEL", "value": "1" }])
    );

    // The next message goes on with the same conversation, in a run of its own.
    order("switch", json!({}));
    tell(&mut window, "again");
    wait_for(&mut window, "Further still.");
    wait_for(&mut window, COST);
    assert!(
        place
            .heard()
            .iter()
            .any(|m| m["method"] == "session/resume")
    );

    // Stopped by the person.
    // The editor needs a moment to see on the disk what the message before has written.
    std::thread::sleep(Duration::from_secs(1));
    window.run(3);
    std::thread::sleep(Duration::from_secs(1));
    window.run(3);
    tell(&mut window, "wait");
    wait_for(&mut window, "Bonekit AI is at work");
    window.run(30);
    window.press("Stop");
    wait_for(&mut window, "Stopped after ");
    show(&mut window, "stopped");
}

/// The gateway says that the cap is close, and what happens when the agent does not listen.
#[test]
#[ignore = "needs bonekit-ai and the fake gateway"]
fn ends_before_it_costs_more_than_was_said() {
    let place = Place::new("ai-cap");
    let mut window = place.ready(&OWN, Some(1240));
    choose(&mut window, "Agent: Claude Code", "Fake small");
    wait_for(&mut window, COST);
    tell(&mut window, "spend it all on the arm and the scarf");
    wait_for(
        &mut window,
        "The most that this run may cost is almost reached",
    );
    wait_for(&mut window, "Done in ");
    show(&mut window, "cap-is-close");
    let line = words(&window, "Done in ");
    assert!(line.contains(" · 20 credits · 1,220 left"), "{line}");
    wait_for(&mut window, COST);
    tell(&mut window, "waste the rest of it");
    wait_for(&mut window, "The most that this run may cost is reached");
    show(&mut window, "cap-is-reached");

    // In the middle of a change, and the files build nothing then.
    let whole = window.text();
    for (what, why) in [("the cap", 1240), ("the credits", 20)] {
        let place = Place::new(&format!("ai-half-{why}"));
        let mut window = place.ready(&OWN, Some(why));
        choose(&mut window, "Agent: Claude Code", "Fake small");
        wait_for(&mut window, COST);
        tell(&mut window, "halve waste the rest of it");
        wait_for(&mut window, "Not finished");
        window.run(10);
        assert!(
            said(&window, "Let it finish") && !said(&window, "Keep"),
            "{what}"
        );
        show(&mut window, &format!("half-{why}"));
        window.press("Take back");
        window.settle();
        assert_eq!(window.text(), whole);
    }
}

/// The welcome of the first start, at its third step.
fn guide(window: &mut Window) {
    window.command(Modifiers::COMMAND, Key::Comma);
    window.press("About");
    window.press("See the welcome again");
    let start = Instant::now();
    while !window.harness.state().settled() {
        assert!(start.elapsed() < Duration::from_secs(20), "nobody comes");
        window.run(1);
    }
    window.run(60);
    window.key(Key::Enter);
    window.key(Key::Enter);
    window.run(120);
    assert_eq!(window.harness.state().welcome_step(), Some(3));
}

/// Until somebody walks through behind the two cards of the third step. Nothing of it shows between them.
fn walks_behind(window: &mut Window, offer: &str) {
    // The pictures show the mouse, which still stands where the last button was.
    window.harness.event(Event::PointerGone);
    // From where all of them stand side by side.
    window.key(Key::ArrowLeft);
    window.key(Key::ArrowLeft);
    window.run(300);
    window.key(Key::Enter);
    window.key(Key::Enter);
    window.run(30);
    let mut seen = 0;
    for _ in 0..400 {
        window.run(1);
        let cast = window.harness.state().cast();
        // The step has come into view, and most of its body is behind them.
        let behind = |x: f32| x.abs() < 200.0;
        if !cast.iter().any(|(_, at, _)| behind(at.x)) {
            continue;
        }
        let middle = window.harness.ctx.content_rect().center().x;
        let y = top(window, offer) - 6.0;
        let picture = window.harness.render().unwrap();
        let pixel = |x: f32, y: f32| *picture.get_pixel((2.0 * x) as u32, (2.0 * y) as u32);
        let ground = pixel(middle, y);
        for i in -240..=240 {
            let x = middle + i as f32;
            assert_eq!(pixel(x, y), ground, "something shows at {x}, {y}");
        }
        seen += 1;
        if seen == 10 {
            return;
        }
    }
    panic!("nobody walks behind the cards");
}

fn top(window: &Window, begin: &str) -> f32 {
    let has = |l: String| l.starts_with(begin);
    let mut all = window
        .harness
        .query_all_by(|n| n.label().or(n.value()).is_some_and(has));
    all.next().unwrap().rect().top()
}

/// Bonekit AI stands below the person's own agents in the welcome, and is never chosen by itself.
#[test]
#[ignore = "needs bonekit-ai and the fake gateway"]
fn the_welcome_offers_it_below_the_agents() {
    let place = Place::new("ai-guide");
    let offer = "Bonekit AI. Needs an account and credits";
    let truth = "With your own agent, making from words is free and needs no account.";
    for (name, names) in [("none", &["bonekit"][..]), ("own", &OWN)] {
        let _ = own::remove(place.top().join("programs"));
        drop(place.ready(names, None));
        for (end, size) in [
            ("", vec2(1440.0, 900.0)),
            ("-narrow", bonekit_editor::LEAST),
        ] {
            let mut window = place.sized(&place.folder, names, size);
            place.answered(&mut window);
            guide(&mut window);
            assert!(top(&window, "Claude Code") < top(&window, offer));
            assert_eq!(said(&window, truth), name == "none");
            assert!(!said(&window, "None is on this computer yet"));
            // In the smallest window they stay beside the cards.
            if end.is_empty() {
                walks_behind(&mut window, offer);
            }
            show(&mut window, &format!("guide-{name}{end}"));

            // The sign-in that there is, and back into the welcome.
            window.press("Sign in");
            wait_for(&mut window, "Say yes in your browser");
            window.run(100);
            show(&mut window, &format!("guide-{name}-signing-in{end}"));
            window.press("Cancel");
            wait_for(&mut window, offer);
            assert_eq!(window.harness.state().welcome_step(), Some(3));
        }
    }
    let _ = own::remove(place.top().join("programs"));
    drop(place.ready(&["bonekit"], None));
    let mut window = place.sized(&place.folder, &["bonekit"], vec2(1440.0, 900.0));
    place.answered(&mut window);
    guide(&mut window);
    order("switch", json!({ "interval": 1 }));
    window.press("Sign in");
    wait_for(&mut window, "Say yes in your browser");
    let code = code(&window);
    order(
        "account",
        json!({ "account": place.account(), "credits": 0 }),
    );
    order(
        "approve",
        json!({ "user_code": code, "account": place.account() }),
    );
    wait_for(&mut window, "You are signed in");
    window.press("Go on");
    wait_for(&mut window, "Bonekit AI. 0 credits left. Get more on ");
    window.run(100);
    show(&mut window, "guide-no-credits");
    // What is bought in the browser shows by itself.
    window.press("Buy credits");
    order(
        "account",
        json!({ "account": place.account(), "credits": 1000 }),
    );
    wait_for(&mut window, "Bonekit AI. 1,000 credits left");
    show(&mut window, "guide-signed-in");
    assert!(!said(&window, "Bonekit AI is chosen"));
    window.press("Use");
    wait_for(&mut window, "Bonekit AI is chosen");
    show(&mut window, "guide-chosen");
    // Whoever begins with a character of their own is not sent to the settings any more.
    window.key(Key::Enter);
    window.press("Your own character");
    window.harness.get_by_label("Describe your character");
}

/// The way to the page where credits are bought, only where `bonekit-ai` knows one.
#[test]
#[ignore = "needs bonekit-ai and the fake gateway"]
fn leads_to_where_credits_are_bought() {
    let place = Place::new("ai-buy");
    let page = format!("{}/credits", gateway());
    let mut window = place.ready(&OWN, None);
    choose(
        &mut window,
        "Agent: Claude Code",
        "Bonekit AI, not signed in",
    );
    wait_for(&mut window, "Sign in to use Bonekit AI");
    order("switch", json!({ "interval": 1 }));
    window.press("Sign in");
    wait_for(&mut window, "Say yes in your browser");
    let code = code(&window);
    order(
        "account",
        json!({ "account": place.account(), "credits": 0 }),
    );
    order(
        "approve",
        json!({ "user_code": code, "account": place.account() }),
    );
    wait_for(&mut window, "You are signed in");
    window.press("Go on");
    let none = format!("You have no credits. They are bought on {page}.");
    wait_for(&mut window, &none);
    show(&mut window, "no-credits-after-signing-in");
    choose(&mut window, "Agent: Bonekit AI", "Fake small");
    let less = format!("This needs up to 20 credits. You have 0. Credits are bought on {page}.");
    wait_for(&mut window, &less);
    show(&mut window, "no-credits");
    window.command(Modifiers::COMMAND, Key::Comma);
    window.press("Bonekit AI");
    wait_for(&mut window, "None yet");
    wait_for(&mut window, &format!("Copy {page}"));
    show(&mut window, "settings-no-credits");
    window.press("Buy credits");
    window.key(Key::Escape);
    order(
        "account",
        json!({ "account": place.account(), "credits": 1000 }),
    );
    wait_for(&mut window, COST);
    drop(window);

    // Another gateway that names no page.
    place.sign_in(0);
    let settings = json!({ "gateway": gateway() }).to_string();
    std::fs::write(place.settings().join("settings.json"), settings).unwrap();
    let mut window = place.window(&place.folder, &OWN);
    place.answered(&mut window);
    choose(&mut window, "Agent: Claude Code", "Fake small");
    wait_for(&mut window, "This needs up to 20 credits. You have 0.");
    assert!(!said(&window, &less[..60]));
    assert!(window.harness.query_by_label("Buy credits").is_none());
}

/// Everything else that can stand between a person and a run.
#[test]
#[ignore = "needs bonekit-ai and the fake gateway"]
fn says_what_is_in_the_way() {
    let place = Place::new("ai-states");
    let mut window = place.ready(&OWN, Some(30));
    choose(&mut window, "Agent: Claude Code", "Fake large");
    wait_for(&mut window, "This needs up to 40 credits. You have 30.");
    show(&mut window, "not-enough-credits");
    // Nothing goes out by the key either.
    tell(&mut window, "hello");
    assert!(place.heard().is_empty());
    window.press("Use Fake small, about 10");
    wait_for(&mut window, COST);

    // It is switched off between the estimate and the press. The message is not lost.
    order("switch", json!({ "off": true }));
    window
        .harness
        .get_by_label("Say what should change")
        .click();
    window.run(2);
    window.key(Key::Enter);
    if window.harness.query_by_label("Go on").is_some() {
        window.press("Go on");
    }
    wait_for(&mut window, "Bonekit AI is switched off at the moment");
    assert!(said(&window, "hello"), "the message is in the field again");
    show(&mut window, "switched-off");
    for (switch, says, name) in [
        (
            json!({ "paused": true }),
            "Your Bonekit account is paused",
            "paused",
        ),
        (
            json!({ "busy": true, "retry_after": 42 }),
            "Too many requests. It goes on in 4",
            "too-many-requests",
        ),
        (
            json!({ "busy": true, "retry_after": 19988 }),
            "Too many requests. It goes on in 5 h 33 min by itself.",
            "too-many-requests-for-long",
        ),
    ] {
        order("switch", json!({}));
        if window.harness.query_by_label("Try again").is_some() {
            window.press("Try again");
        } else {
            // It has to wait, so somebody opens the editor anew.
            drop(window);
            window = place.window(&place.folder, &OWN);
            place.answered(&mut window);
            choose(&mut window, "Agent: Claude Code", "Fake small");
        }
        wait_for(&mut window, COST);
        order("switch", switch);
        window.press("Agent: Bonekit AI");
        window.press("Fake large");
        wait_for(&mut window, says);
        show(&mut window, name);
        if name == "paused" {
            // Looking again helps once it is active, and not before.
            let _ = std::fs::remove_file(place.top().join("answered"));
            window.press("Try again");
            place.answered(&mut window);
            wait_for(&mut window, says);
            order("switch", json!({ "paused": false }));
            window.press("Try again");
            wait_for(&mut window, "This needs up to 40 credits. You have 30.");
            assert!(!said(&window, says));
            order("switch", json!({ "off": true }));
            window.press("Agent: Bonekit AI");
            window.press("Fake small");
            wait_for(&mut window, "Bonekit AI is switched off at the moment");
        }
    }
    window.press("Use my own agent");
    window.harness.get_by_label("Agent: Claude Code");
    drop(window);

    // The limit of the whole service is not the hurry of this person.
    order("switch", json!({}));
    let mut window = place.window(&place.folder, &OWN);
    place.answered(&mut window);
    choose(&mut window, "Agent: Claude Code", "Fake small");
    wait_for(&mut window, COST);
    order(
        "switch",
        json!({ "service_limit": true, "retry_after": 19988 }),
    );
    tell(&mut window, "hello");
    wait_for(
        &mut window,
        "Bonekit AI cannot go on. It goes on in 5 h 33 min by itself.",
    );
    assert!(!said(&window, "Too many requests"));
    assert!(window.harness.query_by_label("Try again").is_none());
    assert!(said(&window, "hello"), "the message is in the field again");
    show(&mut window, "service-limit");
    drop(window);

    // The maker of the model is away, in the middle of a run.
    order("switch", json!({}));
    order("switch", json!({ "maker": "down" }));
    let mut window = place.window(&place.folder, &OWN);
    place.answered(&mut window);
    choose(&mut window, "Agent: Claude Code", "Fake small");
    wait_for(&mut window, COST);
    tell(&mut window, "hello");
    wait_for(
        &mut window,
        "The model does not answer right now. Its maker is Nobody.",
    );
    show(&mut window, "maker-does-not-answer");
    drop(window);

    // Nobody is at the address.
    let nobody = json!({ "gateway": "http://127.0.0.1:9" });
    std::fs::write(place.settings().join("settings.json"), nobody.to_string()).unwrap();
    let token = json!({ "gateway": "http://127.0.0.1:9", "token": "made up" });
    std::fs::write(place.settings().join("token.json"), token.to_string()).unwrap();
    let mut window = place.window(&place.folder, &OWN);
    place.answered(&mut window);
    choose(&mut window, "Agent: Claude Code", "Bonekit AI");
    wait_for(
        &mut window,
        "Bonekit's server does not answer. Your own agent and the editor",
    );
    show(&mut window, "unreachable");
}

#[test]
#[ignore = "needs bonekit-ai and the fake gateway"]
fn makes_a_character_from_the_start_screen() {
    let place = Place::new("ai-start");
    let home = place.top().join("characters");
    std::fs::create_dir_all(&home).unwrap();
    for id in ["oren", "gupala"] {
        copy(id, &home.join(id));
    }
    // Somebody without an agent of their own.
    programs(&place.folder, &["bonekit"]);
    place.bring();
    place.connect();
    let mut window = place.window(&place.folder, &["bonekit"]);
    place.answered(&mut window);
    wait_for(&mut window, "Your own agent");
    show(&mut window, "two-ways");
    drop(window);
    let mut window = place.window(&home, &["bonekit"]);
    place.answered(&mut window);
    window.settle();
    show(&mut window, "start-no-agent");
    window.press("Use Bonekit AI");
    wait_for(&mut window, "Sign in to use Bonekit AI");
    show(&mut window, "start-signed-out");
    drop(window);

    place.sign_in(1240);
    programs(&place.folder, &OWN);
    let mut window = place.window(&home, &OWN);
    place.answered(&mut window);
    // The field opens when it is taken in hand.
    window.harness.get_by_label("What should it be?").click();
    window.run(3);
    choose(&mut window, "Agent: Claude Code", "Fake large");
    let cost = "Fake large · About 40 to 120 credits, never more than 160 · Goes to Nobody through Bonekit";
    wait_for(&mut window, cost);
    write(
        &mut window,
        "What should it be?",
        "hello, a fox with a scarf, with a kick of its own",
    );
    window.press("Agent: Bonekit AI");
    show(&mut window, "start-list");
    window.key(Key::Escape);
    show(&mut window, "start-before-a-run");
    // The row at the side leads to the account.
    window.press("Bonekit AI");
    wait_for(&mut window, "b…@example.com");
    window.key(Key::Escape);
    window.press("Make it");
    window.press("Go on");
    wait_for(&mut window, "Yes.");
    wait_for(&mut window, "Done in ");
    show(&mut window, "start-made");
    // The next message is a change, which costs less.
    wait_for(&mut window, "About 10 to 30 credits, never more than 40");
}

/// Its page in the settings.
#[test]
#[ignore = "needs bonekit-ai and the fake gateway"]
fn has_its_page_in_the_settings() {
    let place = Place::new("ai-settings");
    drop(place.ready(&OWN, None));
    let open = |size| {
        let mut window = place.sized(&place.folder, &OWN, size);
        place.answered(&mut window);
        window.command(Modifiers::COMMAND, Key::Comma);
        window.press("Bonekit AI");
        window
    };
    let mut window = open(LARGE);
    wait_for(&mut window, "Sign in to use Bonekit AI");
    show(&mut window, "settings-signed-out");

    // The code is the same as in the chat, and can be left.
    window.press("Sign in");
    wait_for(&mut window, "Say yes in your browser");
    show(&mut window, "settings-signing-in");
    window.press("Cancel");
    wait_for(&mut window, "Sign in to use Bonekit AI");
    window.press("Sign in");
    wait_for(&mut window, "Say yes in your browser");
    let code = code(&window);
    order("switch", json!({ "interval": 1 }));
    order(
        "approve",
        json!({ "user_code": code, "account": place.account() }),
    );
    wait_for(&mut window, "You are signed in");
    show(&mut window, "settings-kept-in-a-file");
    window.press("Go on");
    wait_for(&mut window, "None yet");
    show(&mut window, "settings-no-runs");
    drop(window);

    // Somebody with a plan, credits of their own and runs behind them, which the gateway did not learn of in their order.
    place.signs_in(json!({ "credits": 1000, "plan": {
        "name": "Example plan", "ends_at": "2030-01-31T00:00:00Z", "renews": true, "credits": 240,
    } }));
    order("switch", json!({ "page": 6 }));
    for (hours, size, purpose, result, cost) in [
        (20, "large", "change", "done", 31),
        (65, "large", "new", "done", 96),
        (2, "small", "change", "done", 11),
        (29, "small", "change", "stopped", 3),
        (56, "small", "change", "done", 9),
        (11, "small", "new", "done", 52),
        (47, "small", "change", "failed", 0),
        (38, "small", "change", "done", 14),
    ] {
        place.ran(hours, &format!("fake-{size}"), purpose, result, cost);
    }
    let mut window = open(LARGE);
    wait_for(&mut window, "Earlier runs");
    wait_for(
        &mut window,
        "From the plan: 240 credits, until 31 January 2030",
    );
    show(&mut window, "settings-signed-in");
    assert_eq!(costs(&window), [11, 52, 31, 3, 14, 0]);
    drop(window);
    let mut window = open(bonekit_editor::LEAST);
    wait_for(&mut window, "b…@example.com");
    wait_for(&mut window, "11 credits");
    show(&mut window, "settings-narrow");
    drop(window);
    let mut window = open(LARGE);
    wait_for(&mut window, "Earlier runs");
    window.press("Show more");
    wait_for(&mut window, "96 credits");
    assert!(!said(&window, "Earlier runs"));
    assert_eq!(costs(&window), [11, 52, 31, 3, 14, 0, 9, 96]);
    show(&mut window, "settings-all-runs");

    // The account itself answers in both, so only an estimate can know.
    order("switch", json!({ "off": true }));
    drop(window);
    let mut window = open(LARGE);
    wait_for(&mut window, "Bonekit AI is switched off at the moment");
    wait_for(&mut window, "Earlier runs");
    show(&mut window, "settings-switched-off");
    order("switch", json!({ "off": false, "paused": true }));
    window.press("Try again");
    wait_for(&mut window, "Your Bonekit account is paused");
    show(&mut window, "settings-paused");
    order("switch", json!({ "paused": false }));
    window.press("Try again");
    let start = Instant::now();
    while said(&window, "Your Bonekit account is paused") {
        assert!(start.elapsed() < Duration::from_secs(20), "it stays");
        std::thread::sleep(Duration::from_millis(10));
        window.run(1);
    }

    window.press("Sign out");
    wait_for(&mut window, "Sign in to use Bonekit AI");
    assert!(!place.settings().join("token.json").exists());
    assert!(!said(&window, "From the plan"));
    show(&mut window, "settings-signed-out-again");
    drop(window);

    // Nobody is at the address, first for signing out and then from the beginning.
    let away = || {
        let nobody = json!({ "gateway": "http://127.0.0.1:9", "token": "made up" }).to_string();
        for name in ["settings.json", "token.json"] {
            std::fs::write(place.settings().join(name), &nobody).unwrap();
        }
    };
    place.sign_in(1240);
    let mut window = open(LARGE);
    wait_for(&mut window, "b…@example.com");
    away();
    window.press("Sign out");
    wait_for(&mut window, "You are signed out");
    assert!(!place.settings().join("token.json").exists());
    show(&mut window, "settings-signed-out-unheard");
    drop(window);
    away();
    let mut window = open(LARGE);
    wait_for(&mut window, "Bonekit's server does not answer");
    show(&mut window, "settings-unreachable");
}

/// A gateway may say more than the fake one usually does: other forms of calls, more about a model, all kinds of credits,
/// and a least charge.
#[test]
#[ignore = "needs bonekit-ai and the fake gateway"]
fn shows_what_other_gateways_say() {
    let place = Place::new("ai-others");
    order("switch", json!({ "all_forms": true }));
    drop(place.ready(&OWN, None));
    place.signs_in(json!({ "credits": 1000, "given": 25, "plan": {
        "name": "Example plan", "ends_at": "2030-01-31T00:00:00.511Z", "renews": false, "credits": 240,
    } }));
    place.ran(3, "fake-other-2", "new", "done", 72);
    place.ran(1, "fake-other-1", "change", "done", 5);
    let mut window = place.window(&place.folder, &OWN);
    place.answered(&mut window);
    window.press("Agent: Claude Code");
    window.harness.get_by_label("Fake large");
    assert!(
        !said(&window, "Fake other"),
        "the agent cannot speak with it"
    );
    show(&mut window, "list-of-other-models");
    window.press("Fake small");
    wait_for(&mut window, COST);
    window.command(Modifiers::COMMAND, Key::Comma);
    window.press("Bonekit AI");
    for text in [
        "Left: 1,265 credits",
        "From the plan: 240 credits, until 31 January 2030",
        "Given: 25 credits",
        "Bought: 1,000 credits",
        "Plan: Example plan, until 31 January 2030",
        "fake-other-1. A change, 1 h ago",
        "fake-other-2. A new character, 3 h ago",
        "Fake small. About 40 credits for a new character, 10 for a change.",
    ] {
        wait_for(&mut window, text);
    }
    assert_eq!(costs(&window), [5, 72]);
    assert!(!said(&window, "Fake other"));
    show(&mut window, "settings-other-models");
    drop(window);

    // None that it can speak with is the same as none at all.
    order("switch", json!({ "all_forms": "others" }));
    let mut window = place.window(&place.folder, &OWN);
    place.answered(&mut window);
    choose(&mut window, "Agent: Claude Code", "Bonekit AI");
    wait_for(&mut window, "Choose a model");
    assert!(!said(&window, "Fake other"));
}

/// The system would start this program outside of the sandbox. Nobody does, and no run is begun.
#[test]
#[cfg(target_os = "macos")]
#[ignore = "needs bonekit-ai and the fake gateway"]
fn without_its_sandbox_the_agent_does_not_start() {
    let place = Place::new("ai-sandbox");
    let mut window = place.ready(&OWN, Some(1240));
    choose(&mut window, "Agent: Claude Code", "Fake small");
    wait_for(&mut window, COST);
    let program = place.settings().join("agent/opencode-2.6.6/opencode");
    let began = place.folder.join("began");
    // The sandbox starts no shell, and this program is nothing else.
    let text = format!("#!/bin/sh\n: > '{}'\n", began.display());
    std::fs::write(&program, text).unwrap();
    tell(&mut window, "hello");
    wait_for(&mut window, "Bonekit AI cannot go on");
    let why = format!("{} cannot be started: ", program.display());
    assert!(said(&window, &why), "it says what cannot be started");
    assert!(said(&window, "hello"), "the message is in the field again");
    show(&mut window, "no-sandbox");
    assert!(!began.exists() && place.heard().is_empty());
    let runs = std::fs::read_dir(place.settings().join("runs")).into_iter();
    assert_eq!(runs.flatten().count(), 0, "a run is written down first");
}

const UNKNOWN: &str = "What this run has cost is not known yet";

/// The gateway does not answer when a run ends, and does later.
#[test]
#[ignore = "needs bonekit-ai and the fake gateway"]
fn tells_later_what_a_run_has_cost() {
    let place = Place::new("ai-later");
    let mut window = place.ready(&OWN, Some(1240));
    choose(&mut window, "Agent: Claude Code", "Fake small");
    for (text, end, now) in [
        ("strike harder", " s · 13 credits · 1,227 left", "Done in "),
        ("wait", " s · 13 credits · 1,201 left", "Stopped after "),
    ] {
        wait_for(&mut window, COST);
        order("switch", json!({ "lose_finish": true }));
        let before = place.asked("session/prompt");
        tell(&mut window, text);
        if text == "wait" {
            wait_for(&mut window, "Bonekit AI is at work");
            // The agent needs a moment to start, and only then it calls the model.
            let start = Instant::now();
            while place.asked("session/prompt") == before {
                assert!(
                    start.elapsed() < Duration::from_secs(20),
                    "it hears nothing"
                );
                window.run(1);
            }
            window.run(30);
            window.press("Stop");
        }
        wait_for(&mut window, UNKNOWN);
        assert!(!said(&window, now));
        order("switch", json!({ "lose_finish": false }));
        wait_for(&mut window, COST);
        // The editor needs a moment to see on the disk what the message has written.
        std::thread::sleep(Duration::from_secs(1));
        window.run(3);
        // The next message has it finished first.
        tell(&mut window, "hello");
        wait_for(&mut window, now);
        let line = words(&window, now);
        assert!(line.contains(end), "{line}");
        assert!(!said(&window, UNKNOWN));
    }
    wait_for(&mut window, COST);
    show(&mut window, "known-later");
    window.command(Modifiers::COMMAND, Key::Comma);
    window.press("Bonekit AI");
    wait_for(&mut window, "Fake small. A change, just now, stopped");
    assert!(!said(&window, "Fake small. A change, just now, failed"));
}

/// The sign-in is over while the editor is open: what is said about the account goes, and nobody blames the server.
#[test]
#[ignore = "needs bonekit-ai and the fake gateway"]
fn an_account_that_is_gone() {
    let place = Place::new("ai-gone");
    let mut window = place.ready(&OWN, Some(1240));
    choose(&mut window, "Agent: Claude Code", "Fake small");
    wait_for(&mut window, COST);
    tell(&mut window, "wait");
    wait_for(&mut window, "Bonekit AI is at work");
    window.run(30);
    order("switch", json!({ "session": "revoked" }));
    window.press("Stop");
    let ended = "This run has ended before it was done. Nobody is signed in on this computer.";
    wait_for(&mut window, ended);
    wait_for(&mut window, "Sign in to use Bonekit AI");
    assert!(!said(&window, UNKNOWN));
    show(&mut window, "gone-during-a-run");

    // The same person signs in again, and then the run can be finished.
    order("switch", json!({ "session": "", "interval": 1 }));
    window.press("Sign in");
    wait_for(&mut window, "Say yes in your browser");
    let code = code(&window);
    order(
        "approve",
        json!({ "user_code": code, "account": place.account() }),
    );
    wait_for(&mut window, "You are signed in");
    window.press("Go on");
    wait_for(&mut window, "Stopped after ");
    assert!(!said(&window, ended));
    drop(window);

    // Only the usage is asked for, because the numbers are not old yet.
    let mut window = place.window(&place.folder, &OWN);
    place.answered(&mut window);
    order("switch", json!({ "session": "revoked" }));
    window.command(Modifiers::COMMAND, Key::Comma);
    window.press("Bonekit AI");
    wait_for(&mut window, "Sign in to use Bonekit AI");
    for gone in ["b…@example.com", "Left", "Usage", "Signed in on"] {
        assert!(!said(&window, gone), "{gone}");
    }
    show(&mut window, "settings-gone");
    drop(window);

    // Too many requests there says how long, and goes on by itself.
    order("switch", json!({ "session": "" }));
    let mut window = place.window(&place.folder, &OWN);
    place.answered(&mut window);
    order("switch", json!({ "busy": true, "retry_after": 3 }));
    window.command(Modifiers::COMMAND, Key::Comma);
    window.press("Bonekit AI");
    wait_for(&mut window, "Too many requests. It goes on in ");
    order("switch", json!({ "busy": false }));
    wait_for(&mut window, "Fake small. A change, just now, stopped");
    assert!(!said(&window, "Too many requests"));
}

/// An agent sends the whole chat with every call, and after a while its maker has forgotten it and wants the full price.
#[test]
#[ignore = "needs bonekit-ai and the fake gateway"]
fn a_long_chat_that_has_rested_begins_anew() {
    let place = Place::new("ai-long");
    let _ = std::fs::remove_file(kit::settings().join("chat.txt"));
    drop(place.ready(&OWN, Some(1240)));
    let go_on = "Go on with the earlier conversation";
    let note =
        "This chat was long and has rested, so Bonekit AI begins anew with a short summary of it.";

    let mut window = place.once_more();
    choose(&mut window, "Agent: Claude Code", "Fake small");
    wait_for(&mut window, COST);
    tell(&mut window, "remember that her cheeks are always yellow");
    wait_for(&mut window, "Done in ");
    drop(window);

    let mut window = place.once_more();
    window.press(go_on);
    wait_for(&mut window, "I said this then.");
    wait_for(&mut window, COST);
    window.harness.state_mut().rest_chat(3600);
    tell(&mut window, "hello again");
    wait_for(&mut window, "Done in ");
    wait_for(&mut window, note);
    show(&mut window, "long-rested");
    assert_eq!(
        ["new", "resume"].map(|m| place.asked(&format!("session/{m}"))),
        [2, 0]
    );
    let heard = place.heard();
    let last = heard.iter().rfind(|m| m["method"] == "session/prompt");
    let parts = last.unwrap()["params"]["prompt"]
        .as_array()
        .unwrap()
        .clone();
    let texts: Vec<&str> = parts.iter().filter_map(|p| p["text"].as_str()).collect();
    let [.., recap, words] = texts[..] else {
        panic!("{texts:?}");
    };
    assert!(
        recap.contains("Person: remember that her cheeks are always yellow [kirana, [idle] at ")
            && recap.contains("]\nYou: I said this then."),
        "{recap}"
    );
    assert!(words.starts_with("hello again"), "{words}");

    // The next message goes into the same chat, and is not preceded by it once more.
    tell(&mut window, "hello once more");
    while place.asked("session/prompt") < 3 || window.harness.state().agent_works() {
        std::thread::sleep(Duration::from_millis(10));
        window.run(1);
    }
    let heard = place.heard();
    let last = heard.iter().rfind(|m| m["method"] == "session/prompt");
    assert!(!last.unwrap().to_string().contains("begins anew"));
    drop(window);

    // Read again, it has the words of the person and not those of the editor.
    let mut window = place.once_more();
    window.press(go_on);
    wait_for(&mut window, "I said this then.");
    assert!(said(&window, "hello again") && !said(&window, "[From the Bonekit editor"));
}

/// The agent of Bonekit AI keeps what was said, and the editor which conversation it was.
#[test]
#[ignore = "needs bonekit-ai and the fake gateway"]
fn goes_on_after_the_editor_was_closed() {
    let place = Place::new("ai-memory");
    let remembered = kit::settings().join("chat.txt");
    let _ = std::fs::remove_file(&remembered);
    let talks = || {
        let text = std::fs::read_to_string(&remembered).unwrap_or_default();
        text.lines().filter(|l| l.starts_with("talk\t")).count()
    };
    let home = place.settings().join("agent/home");
    let go_on = "Go on with the earlier conversation";
    let anew = "Bonekit AI starts anew and does not know what was said before.";
    drop(place.ready(&OWN, Some(1240)));

    let mut window = place.once_more();
    choose(&mut window, "Agent: Claude Code", "Fake small");
    wait_for(&mut window, COST);
    tell(&mut window, "hello, nod twice");
    wait_for(&mut window, "Done in ");
    drop(window);

    // Reading it again is no run: nothing is sent to the agent, and nothing is paid.
    let mut window = place.once_more();
    assert!(!said(&window, "hello, nod twice"));
    show(&mut window, "earlier");
    window.press(go_on);
    wait_for(&mut window, "I said this then.");
    wait_for(&mut window, COST);
    assert!(said(&window, "hello, nod twice") && !said(&window, "Changed in"));
    assert_eq!(
        ["new", "load", "resume", "prompt"].map(|m| place.asked(&format!("session/{m}"))),
        [1, 1, 0, 1]
    );
    show(&mut window, "earlier-again");
    tell(&mut window, "hello again");
    wait_for(&mut window, "Done in ");
    assert!(!said(&window, anew));
    assert_eq!(
        (place.asked("session/new"), place.asked("session/resume")),
        (1, 1)
    );

    // The list has it too, while another agent is chosen.
    choose(&mut window, "Agent: Bonekit AI", "Claude Code");
    window.press("Earlier conversations");
    show(&mut window, "earlier-in-the-list");
    window.press("With Bonekit AI");
    wait_for(&mut window, "I said this then.");
    drop(window);

    // Another account does not see it, and nobody does while nobody is signed in. What is counted is what can be gone on
    // with, and all of it can still be forgotten.
    let token = place.settings().join("token.json");
    let counted = |window: &mut Window, count: &str| {
        window.command(Modifiers::COMMAND, Key::Comma);
        window.press("Agents");
        wait_for(
            window,
            &format!("Earlier conversations. {count} is remembered"),
        );
        let forget = "Forget earlier conversations";
        assert!(window.harness.query_by_label(forget).is_some());
        window.key(Key::Escape);
    };
    let is_offered = |offered: bool| {
        let mut window = place.once_more();
        assert!(said(&window, "Agent: Bonekit AI"));
        assert_eq!(said(&window, go_on), offered);
        counted(&mut window, if offered { "One" } else { "None" });
    };
    let other = order(
        "account",
        json!({ "account": "somebody else", "credits": 1240 }),
    );
    let other = json!({ "gateway": gateway(), "token": other["token"] }).to_string();
    std::fs::write(&token, other).unwrap();
    is_offered(false);
    std::fs::remove_file(&token).unwrap();
    is_offered(false);

    // The same person comes back, on a new sign-in.
    place.sign_in(1240);
    is_offered(true);

    // A gateway that does not say which account it is. Then every sign-in may be somebody else, and what was remembered
    // for an account is left alone.
    order("switch", json!({ "no_account_id": true }));
    is_offered(false);
    let mut window = place.once_more();
    tell(&mut window, "hello, nameless");
    wait_for(&mut window, "Done in ");
    drop(window);
    is_offered(true);
    place.sign_in(1240);
    is_offered(false);
    assert_eq!(talks(), 2);
    order("switch", json!({}));
    is_offered(true);

    // Signing out and in while it is in view, in the same window.
    let mut window = place.once_more();
    window.press(go_on);
    wait_for(&mut window, "I said this then.");
    window.command(Modifiers::COMMAND, Key::Comma);
    window.press("Bonekit AI");
    window.press("Sign out");
    wait_for(&mut window, "Sign in to use Bonekit AI");
    order("switch", json!({ "interval": 1 }));
    window.press("Sign in");
    wait_for(&mut window, "Say yes in your browser");
    let code = code(&window);
    order(
        "approve",
        json!({ "user_code": code, "account": place.account() }),
    );
    wait_for(&mut window, "You are signed in");
    window.press("Go on");
    window.key(Key::Escape);
    wait_for(&mut window, COST);
    let before = (place.asked("session/new"), place.asked("session/resume"));
    tell(&mut window, "hello, once more");
    wait_for(&mut window, "Done in ");
    assert!(!said(&window, anew));
    let after = (place.asked("session/new"), place.asked("session/resume"));
    assert_eq!(after, (before.0, before.1 + 1));
    drop(window);
    order("switch", json!({}));

    // Forgotten while it is in view: the next message begins a new one, and says so.
    let forget = |window: &mut Window| {
        window.command(Modifiers::COMMAND, Key::Comma);
        window.press("Agents");
        wait_for(window, "Earlier conversations. One is remembered");
        window.press("Forget earlier conversations");
        wait_for(window, "Earlier conversations. None is remembered yet");
        window.key(Key::Escape);
    };
    let is_gone = |window: &mut Window| {
        let start = Instant::now();
        while home.exists() {
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "it is still there"
            );
            std::thread::sleep(Duration::from_millis(10));
            window.run(1);
        }
    };
    let mut window = place.once_more();
    window.press(go_on);
    wait_for(&mut window, "I said this then.");
    assert!(home.exists());
    forget(&mut window);
    is_gone(&mut window);
    assert_eq!(talks(), 0);
    wait_for(&mut window, COST);
    tell(&mut window, "hello, stranger");
    wait_for(&mut window, anew);
    wait_for(&mut window, "Done in ");
    // What the agent had heard before is gone too.
    assert_eq!((place.asked("session/new"), talks()), (1, 1));

    // Forgotten during a run: it ends as usual, and then nothing of it is left.
    wait_for(&mut window, COST);
    tell(&mut window, "wait");
    wait_for(&mut window, "Bonekit AI is at work");
    forget(&mut window);
    assert!(home.exists());
    window.press("Stop");
    wait_for(&mut window, "Stopped after ");
    is_gone(&mut window);
    assert_eq!(talks(), 0);
    drop(window);
    let window = place.once_more();
    assert!(!said(&window, go_on));
    let _ = std::fs::remove_file(&remembered);
}

/// The same as with one's own agent: the words at the part, and the answer in their place.
#[test]
#[ignore = "needs bonekit-ai and the fake gateway"]
fn is_asked_for_a_part_at_the_canvas() {
    let place = Place::new("ai-part");
    let mut window = place.ready(&["bonekit"], Some(1000));
    choose(&mut window, "Agent: No agent", "Fake small");
    window.press("Draw");
    window.press("sash");
    let drawing = |window: &Window| window.harness.state().document().unwrap().drawing.clone();
    let old = drawing(&window);
    window.command(Modifiers::COMMAND, Key::K);
    window.run(2);
    window.harness.event(Event::Text("tint it green".into()));
    wait_for(&mut window, COST);
    show(&mut window, "part-prompt");
    window.key(Key::Enter);
    if window.harness.query_by_label("Go on").is_some() {
        window.press("Go on");
    }
    wait_for(&mut window, "Before");
    window.run(20);
    show(&mut window, "part-ready");
    assert_eq!(drawing(&window), old.replacen("#F6B73C", "#00FF66", 1));
    window.press("Take back");
    assert_eq!(drawing(&window), old);
}
