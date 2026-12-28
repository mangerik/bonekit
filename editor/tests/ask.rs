//! Asking the agent for the selected part at the canvas, used the way a person uses it. In the place of the agent stands
//! `examples/stand_in.rs`, which writes the drawing that the test has put there. No AI and no account.

mod kit;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{Event, Key, Modifiers, Pos2, Rect, Vec2, pos2, vec2};
use egui_kittest::kittest::Queryable;
use kit::{Window, copy_of, own_folder, programs};
use serde_json::Value;

const SIZE: Vec2 = vec2(1440.0, 900.0);

const NUBI: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 480 480" width="480" height="480">
  <style>
    .skin { fill: #635BFF }
    .dark { fill: #4A40D8 }
  </style>
  <!-- behind everything -->
  <path id="tail" class="skin" d="M242 330C214 320 190 300 192 264C194 240 212 226 200 204C188 184 150 200 146 250C142 300 170 330 200 344C224 352 236 344 242 330Z"/>
  <path id="leg-2" class="dark" d="M330 330h24v56h18a10 10 0 0 1 0 20h-42z"/>
  <path id="leg" class="skin" d="M284 330h24v56h18a10 10 0 0 1 0 20h-42z"/>
  <ellipse id="ear" class="dark" cx="322" cy="120" rx="38" ry="82" transform="rotate(-8 322 120)"/>
  <ellipse id="body" class="skin" cx="314" cy="260" rx="98" ry="112"/>
  <path id="belly" fill="#A9A2FF" d="M330 372C332 300 360 282 408 290C404 330 380 366 330 372Z"/>
  <g id="eyes">
    <circle id="eye" cx="312" cy="218" r="22" fill="#FFFFFF"/>
    <circle cx="318" cy="219" r="11" fill="#17181B"/>
    <circle cx="364" cy="218" r="20" fill="#FFFFFF"/>
    <circle cx="370" cy="219" r="10" fill="#17181B"/>
  </g>
</svg>
"##;

/// The tail with two tufts and a light tip, as one group.
const FLUFFY: &str = r##"<g id="tail">
    <path class="skin" d="M242 330C214 320 206 296 206 264C206 226 206 190 192 184C158 196 130 224 126 284L118 262C104 250 104 306 146 344C136 336 126 330 124 338C140 372 200 384 256 366Z"/>
    <path fill="#FFD98A" d="M192 184C158 196 138 216 130 252C142 256 148 248 154 240C154 274 170 280 184 250C190 266 198 268 206 262C206 226 206 190 192 184Z"/>
  </g>"##;

fn fluffy() -> String {
    let line = NUBI.lines().find(|l| l.contains("\"tail\"")).unwrap();
    NUBI.replace(line.trim(), FLUFFY)
}

struct Test {
    folder: PathBuf,
    window: Window,
    /// Which order comes next.
    n: usize,
}

impl Test {
    fn open(test: &str, text: &str) -> Test {
        let folder = own_folder(&format!("ask-{test}")).join("my-game/nubi");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("drawing.svg"), text).unwrap();
        Test::at(folder, &["claude-agent-acp", "bonekit"])
    }

    fn at(folder: PathBuf, names: &[&str]) -> Test {
        let mut window = Window::open(Some(folder.clone()));
        let places = programs(&folder, names);
        window.harness.state_mut().look_for_agents_in(places);
        window.run(3);
        Test {
            folder,
            window,
            n: 0,
        }
    }

    fn text(&self) -> String {
        self.window
            .harness
            .state()
            .document()
            .unwrap()
            .drawing
            .clone()
    }

    fn disk(&self) -> String {
        std::fs::read_to_string(self.folder.join("drawing.svg")).unwrap()
    }

    fn at_shape(&self, name: &str) -> Pos2 {
        let whole = Rect::from_min_size(pos2(0.0, 0.0), SIZE);
        let found = self.window.harness.state().shape(name, whole);
        found.unwrap_or_else(|| panic!("no shape {name}"))
    }

    fn chosen(&self) -> Vec<String> {
        self.window.harness.state().chosen_shapes()
    }

    fn click(&mut self, at: Pos2) {
        self.window.run(40);
        self.window.harness.hover_at(at);
        self.window.run(1);
        self.window.harness.drag_at(at);
        self.window.run(1);
        self.window.harness.drop_at(at);
        self.window.run(2);
    }

    fn drag(&mut self, from: Pos2, by: Vec2) {
        self.window.run(40);
        self.window.pull(from, by);
        self.window.release(from + by);
        self.window.run(2);
    }

    fn said(&self, begin: &str) -> bool {
        let mut all = self.window.harness.query_all_by(|n| {
            let says = n.label().or(n.value());
            says.is_some_and(|l| l.starts_with(begin))
        });
        all.next().is_some()
    }

    #[track_caller]
    fn wait_for(&mut self, begin: &str) {
        let start = Instant::now();
        while !self.said(begin) {
            let late = start.elapsed() > Duration::from_secs(20);
            assert!(!late, "nobody said: {begin}");
            std::thread::sleep(Duration::from_millis(5));
            self.window.run(1);
        }
        self.window.run(2);
    }

    /// Opens the box with the keyboard, writes and presses Enter.
    fn ask(&mut self, words: &str) {
        self.window.command(Modifiers::COMMAND, Key::K);
        self.window.run(2);
        self.window.harness.event(Event::Text(words.into()));
        self.window.run(2);
        self.window.key(Key::Enter);
        if self.window.harness.query_by_label("Go on").is_some() {
            self.window.press("Go on");
        }
        self.window.run(2);
    }

    /// Tells the stand-in what to do next, which works at the word "Grow".
    fn order(&mut self, what: &str) {
        self.n += 1;
        let place = self.folder.parent().unwrap().join("go");
        std::fs::create_dir_all(&place).unwrap();
        std::fs::write(place.join(self.n.to_string()), format!("{what}\n")).unwrap();
    }

    /// Lets it write this as the whole drawing.
    fn draw(&mut self, text: &str) {
        let file = self.folder.with_file_name(format!("new-{}.svg", self.n));
        std::fs::write(&file, text).unwrap();
        self.order(&format!("draw {}", file.display()));
        let start = Instant::now();
        while self.disk() != text {
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "it wrote nothing"
            );
            std::thread::sleep(Duration::from_millis(5));
            self.window.run(1);
        }
    }

    fn works(&self) -> bool {
        self.window.harness.state().agent_works()
    }

    fn end(&mut self) {
        self.order("end");
        let start = Instant::now();
        while self.works() {
            assert!(start.elapsed() < Duration::from_secs(20), "it never ended");
            std::thread::sleep(Duration::from_millis(5));
            self.window.run(1);
        }
        self.window.run(3);
        // The next message begins to count again.
        self.n = 0;
        let _ = std::fs::remove_dir_all(self.folder.parent().unwrap().join("go"));
    }

    fn prompts(&self) -> Vec<String> {
        let file = self.folder.with_file_name("heard.jsonl");
        let heard = std::fs::read_to_string(file).unwrap_or_default();
        let all = heard
            .lines()
            .map(|l| serde_json::from_str::<Value>(l).unwrap());
        let all = all.filter(|m| m["method"] == "session/prompt");
        all.map(|m| m["params"]["prompt"].to_string()).collect()
    }

    fn gone(self) {
        let Test { folder, window, .. } = self;
        drop(window);
        let _ = std::fs::remove_dir_all(folder.parent().unwrap());
    }
}

#[test]
fn asks_for_a_part_while_the_hand_draws_on() {
    let mut t = Test::open("part", NUBI);
    let tail = t.at_shape("tail") - vec2(40.0, 0.0);
    t.click(tail);
    assert_eq!(t.chosen(), ["tail"]);
    t.window.picture("ask-0-chosen");
    // The small button does the same as the keys.
    t.window.press("Ask the AI");
    t.window.run(2);
    t.window
        .harness
        .event(Event::Text("Grow the tail fluffier".into()));
    t.window.run(3);
    t.window.picture("ask-1-prompt");
    t.window.key(Key::Enter);
    if t.window.harness.query_by_label("Go on").is_some() {
        t.window.press("Go on");
    }
    t.wait_for("Grow the tail fluffier");
    assert!(t.works() && t.chosen().is_empty());
    let said = t.prompts();
    t.order("draft drawing.svg");
    // The hand cannot take what the agent has: not by a click, not by a pull, and not with everything else.
    t.click(tail);
    t.drag(tail, vec2(60.0, 0.0));
    assert!(t.chosen().is_empty() && t.text() == NUBI);
    t.wait_for("Claude Code is working on tail");
    t.window.picture("ask-2-working");
    t.window.command(Modifiers::COMMAND, Key::A);
    assert!(!t.chosen().contains(&"tail".into()) && t.chosen().len() == 6);
    t.window.key(Key::Escape);
    // But everything else.
    let ear = t.at_shape("ear") - vec2(0.0, 60.0);
    t.drag(ear, vec2(-50.0, 0.0));
    let mine = t.text();
    assert!(
        mine != NUBI && !mine.contains("cx=\"322\" cy=\"120\""),
        "{mine}"
    );
    // It writes the whole file anew, and the ear as it was.
    t.draw(&fluffy());
    t.window.run(10);
    assert_eq!(t.text(), mine, "nothing of it is seen before it is done");
    t.end();
    t.wait_for("Before");
    let joined = t.text();
    assert!(
        joined.contains("#FFD98A")
            && joined.contains(mine.lines().find(|l| l.contains("\"ear\"")).unwrap())
    );
    t.window.run(30);
    t.window.picture("ask-3-ready");
    t.window.document("editor-ask");
    // Holding "Before" shows it in place, and nothing changes by it.
    let place = t.window.harness.get_by_label("Before").rect().center();
    t.window.harness.hover_at(place);
    t.window.run(2);
    t.window.harness.drag_at(place);
    t.window.run(3);
    t.window.picture("ask-4-before");
    assert!(t.window.harness.state().document().unwrap().looks_back());
    t.window.harness.drop_at(place);
    t.window.run(3);
    assert!(!t.window.harness.state().document().unwrap().looks_back());
    assert_eq!(t.text(), joined);
    // One step back takes all of it, and one forward brings it back with its card.
    t.window.command(Modifiers::COMMAND, Key::Z);
    t.window.run(2);
    assert!(t.text() == mine && !t.said("Before"));
    t.window
        .command(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    t.window.run(2);
    assert!(t.text() == joined && t.said("Before"));
    // More is drawn, and then the answer goes without it.
    let belly = t.at_shape("belly");
    t.drag(belly, vec2(20.0, 20.0));
    let more = t.text();
    assert_ne!(more, joined);
    t.window.press("Take back");
    let without = t.text();
    let same = |id: &str| {
        let line = |text: &str| text.lines().find(|l| l.contains(id)).unwrap().to_string();
        assert_eq!(line(&without), line(&more));
    };
    same("\"belly\"");
    same("\"ear\"");
    assert!(
        !without.contains("#FFD98A") && without.contains("C188 184 150 200 146 250"),
        "{without}"
    );
    drop(said);
    let said = t.prompts();
    assert!(
        said[0].contains("In hand: \\\"tail\\\", drawing.svg line 7"),
        "{}",
        said[0]
    );
    t.gone();
}

#[test]
fn asks_again_and_keeps() {
    let mut t = Test::open("again", NUBI);
    let tail = t.at_shape("tail") - vec2(40.0, 0.0);
    t.click(tail);
    t.ask("Grow it red");
    let red = NUBI.replace("id=\"tail\" class=\"skin\"", "id=\"tail\" fill=\"#FF0000\"");
    t.draw(&red);
    t.end();
    t.wait_for("Before");
    assert_eq!(t.text(), red);
    t.window.press("Ask again");
    t.window.run(3);
    t.window.picture("ask-5-again");
    assert_eq!(t.chosen(), ["tail"]);
    assert_eq!(t.text(), red, "it goes only when it is asked for again");
    t.window.key(Key::Enter);
    t.window.run(2);
    assert_eq!(t.text(), NUBI);
    let green = red.replace("#FF0000", "#00AA00");
    t.draw(&green);
    t.end();
    t.wait_for("Before");
    assert_eq!(t.text(), green);
    let said = t.prompts();
    assert!(
        said.len() == 2
            && said[1].contains("Grow it red")
            && said[1].contains("taken your last answer")
    );
    t.window.press("Keep");
    t.window.run(2);
    assert!(!t.said("Before") && t.text() == green && t.disk() == green);
    t.gone();
}

#[test]
fn draws_something_new_with_nothing_chosen() {
    let mut t = Test::open("new", NUBI);
    t.ask("Grow a hat");
    let hat = "<g id=\"hat\"><ellipse cx=\"322\" cy=\"40\" rx=\"60\" ry=\"10\" fill=\"#17181B\"/><rect x=\"290\" y=\"-20\" width=\"64\" height=\"60\" fill=\"#17181B\"/></g>";
    let with = NUBI.replace("</svg>", &format!("  {hat}\n</svg>"));
    t.window.run(3);
    t.window.picture("ask-6-new-works");
    t.draw(&with);
    t.end();
    t.wait_for("Before");
    assert_eq!(t.text(), with);
    t.window.picture("ask-7-new");
    t.window.press("Chat");
    t.window.run(3);
    assert!(t.said("Drew hat"));
    t.window.press("Design");
    t.window.run(3);
    t.window.press("Take back");
    assert_eq!(t.text(), NUBI);
    // Only words are an answer too, in the same place.
    t.ask("hello");
    t.wait_for("Yes.");
    t.window.picture("ask-8-words");
    t.window.press("Close");
    assert!(!t.said("Yes."));
    t.gone();
}

/// Whatever becomes of the agent, everything that the hand has drawn is there.
#[test]
fn nothing_of_the_hand_is_lost_by_what_becomes_of_the_agent() {
    for how in ["broken", "stopped", "gone", "other"] {
        let mut t = Test::open(how, NUBI);
        let tail = t.at_shape("tail") - vec2(40.0, 0.0);
        t.click(tail);
        t.ask("Grow it");
        t.wait_for("Grow it");
        let ear = t.at_shape("ear") - vec2(0.0, 60.0);
        t.drag(ear, vec2(-50.0, 0.0));
        let mine = t.text();
        assert_ne!(mine, NUBI);
        match how {
            "broken" => {
                t.draw(&NUBI[..700]);
                t.end();
                t.wait_for("Your drawing is as it was");
                t.window.picture("ask-9-broken");
                assert_eq!(t.text(), mine);
                t.window.press("Close");
                assert!(!t.said("Your drawing is as it was"));
            }
            "other" => {
                // It has moved the belly too, and thrown the leg away.
                let leg = NUBI.lines().find(|l| l.contains("\"leg\"")).unwrap();
                let theirs = fluffy().replace("#A9A2FF", "#00FF00").replace(leg, "");
                t.draw(&theirs);
                t.end();
                t.wait_for("Also changed: belly");
                t.wait_for("Stayed as you have it: leg");
                t.window.picture("ask-10-others");
                assert!(t.text().contains(leg) && t.text().contains("#00FF00"));
                t.window.press("Take back");
                assert_eq!(t.text(), mine);
            }
            _ => {
                t.draw(&fluffy());
                if how == "stopped" {
                    // At the part, and in the field for messages.
                    let all = t
                        .window
                        .harness
                        .get_all_by_label("Stop")
                        .collect::<Vec<_>>();
                    assert_eq!(all.len(), 2);
                    all[0].click();
                    t.window.run(2);
                    // The stand-in does not listen while it grows something.
                    t.order("end");
                } else {
                    t.order("die");
                }
                let start = Instant::now();
                while t.works() {
                    assert!(start.elapsed() < Duration::from_secs(20));
                    std::thread::sleep(Duration::from_millis(5));
                    t.window.run(1);
                }
                t.window.run(3);
                // What it has written until then can be read, so it may be kept or taken back.
                t.wait_for("Before");
                t.window.picture(&format!("ask-11-{how}"));
                assert!(t.text().contains("#FFD98A"));
                t.window.press("Take back");
                assert_eq!(t.text(), mine);
            }
        }
        t.window.command(Modifiers::COMMAND, Key::S);
        t.window.run(3);
        assert_eq!(t.disk(), mine, "{how}");
        t.gone();
    }
}

/// The numbers of the shapes change under what the hand holds.
#[test]
fn a_line_of_the_pen_stays_in_hand() {
    let mut t = Test::open("held", NUBI);
    let tail = t.at_shape("tail") - vec2(40.0, 0.0);
    t.click(tail);
    t.ask("Grow it");
    t.wait_for("Grow it");
    // A line of the pen that is not done yet, while the tail in front of it becomes three elements.
    t.window.key(Key::P);
    let from = t.at_shape("body") + vec2(200.0, -200.0);
    t.click(from);
    t.click(from + vec2(60.0, 20.0));
    t.draw(&fluffy());
    t.end();
    t.wait_for("Before");
    let begun = t.text();
    assert_eq!(begun.matches("stroke=").count(), 1, "{begun}");
    t.click(from + vec2(20.0, 80.0));
    let more = t.text();
    assert_eq!(
        more.matches("stroke=").count(),
        1,
        "the same line goes on: {more}"
    );
    assert_ne!(more, begun);
    t.gone();
}

#[test]
fn says_how_to_connect_an_agent() {
    let folder = own_folder("ask-none").join("nubi");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("drawing.svg"), NUBI).unwrap();
    let mut t = Test::at(folder, &["bonekit"]);
    let tail = t.at_shape("tail") - vec2(40.0, 0.0);
    t.click(tail);
    t.window.command(Modifiers::COMMAND, Key::K);
    t.window.run(3);
    t.wait_for("No agent is connected yet");
    t.window.picture("ask-12-none");
    t.window.press("Connect one");
    t.wait_for("An agent is a program with an AI");
    t.gone();
}

#[test]
fn asks_for_a_part_of_a_character() {
    let folder = copy_of("kirana", "ask-kirana");
    let mut t = Test::at(folder, &["claude-agent-acp", "bonekit"]);
    t.window.press("Draw");
    t.window.run(3);
    let old = t.text();
    let shown = t
        .window
        .harness
        .state()
        .document()
        .unwrap()
        .character
        .is_some();
    assert!(shown);
    // Its field below asks for the same part.
    t.window.press("sash");
    assert_eq!(t.chosen(), ["sash"]);
    t.window
        .harness
        .get_by_label("Say what should change")
        .click();
    t.window.run(2);
    t.window.harness.event(Event::Text("Grow".into()));
    t.window.run(2);
    t.window.key(Key::Enter);
    if t.window.harness.query_by_label("Go on").is_some() {
        t.window.press("Go on");
    }
    t.window.run(20);
    t.window.picture("ask-13-kirana-works");
    assert!(t.works() && t.chosen().is_empty());
    let start = old.find("id=\"sash\"").unwrap();
    let new = old[start..].replacen("#F6B73C", "#00FF66", 1);
    let new = format!("{}{new}", &old[..start]);
    assert_ne!(new, old);
    t.draw(&new);
    t.end();
    t.window.run(20);
    t.window.picture("ask-14-kirana");
    t.wait_for("Before");
    let document = t.window.harness.state().document().unwrap();
    assert!(document.problems.is_empty() && document.character.is_some());
    t.gone();
}
