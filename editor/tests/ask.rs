//! Asking the agent for the selected part at the canvas, used the way a person uses it. In the place of the agent stands
//! `examples/stand_in.rs`, which writes the drawing that the test has put there. No AI and no account.

mod kit;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use bonekit_editor::LEAST;
use eframe::egui::{Event, Key, Modifiers, Pos2, Rect, Vec2, pos2, vec2};
use egui_kittest::kittest::Queryable;
use kit::own;
use kit::{Window, copy_of, own_folder, programs, settings, settings_alone};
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
        let _ = own::remove(self.folder.parent().unwrap().join("go"));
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
        let _ = own::remove(folder.parent().unwrap());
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

/// An agent is told how to write corners and gradients, and what it writes that way goes on in the panel.
#[test]
fn what_the_agent_rounds_and_colours_goes_on_by_hand() {
    let card = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 480 480">
  <rect id="plate" x="60" y="80" width="360" height="200" fill="#635BFF"/>
  <circle id="dot" cx="240" cy="380" r="40" fill="#17181B"/>
</svg>
"##;
    let mut t = Test::open("corners", card);
    let plate = t.at_shape("plate");
    t.click(plate);
    t.ask("Grow round corners and give it a gradient");
    let new = card
        .replace(
            "  <rect",
            r##"  <defs>
    <linearGradient id="plate-fill" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#635BFF"/><stop offset="1" stop-color="#B06BFF"/></linearGradient>
  </defs>
  <rect"##,
        )
        .replace(r##"height="200" fill="#635BFF""##, r##"height="200" rx="28" fill="url(#plate-fill)""##);
    t.draw(&new);
    t.end();
    t.wait_for("Before");
    assert_eq!(t.text(), new);
    let said = t.prompts().concat();
    for word in ["rx of a <rect>", "<linearGradient>", "stroke-dasharray"] {
        assert!(said.contains(word), "{word}: {said}");
    }
    t.window.run(30);
    t.window.picture("ask-corners-1");
    t.window.press("Keep");
    t.window.settle();
    if t.chosen() != ["plate"] {
        t.click(plate);
    }
    t.window.press("Design");
    t.window.settle();
    let type_in = |t: &mut Test, field: &str, value: &str| {
        t.window.press(field);
        t.window.command(Modifiers::COMMAND, Key::A);
        t.window.harness.event(Event::Text(value.into()));
        t.window.run(2);
        t.window.key(Key::Enter);
        t.window.settle();
    };
    type_in(&mut t, "How round the corners are", "40");
    type_in(&mut t, "To as text", "#F5A623");
    let mine = new
        .replace("rx=\"28\"", "rx=\"40\"")
        .replace("#B06BFF", "#F5A623");
    assert_eq!(t.text(), mine);
    t.window.press("Each corner by itself");
    t.window.settle();
    type_in(&mut t, "Corner at the bottom left", "0");
    assert!(
        t.text().contains(r#"<path id="plate" d="M100 80"#),
        "{}",
        t.text()
    );
    t.window.picture("ask-corners-2");
    for _ in 0..3 {
        t.window.command(Modifiers::COMMAND, Key::Z);
        t.window.run(2);
    }
    assert_eq!(t.text(), new);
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

/// What is in hand has another number in the drawing before the show than in the one after it, which may not have so many.
#[test]
fn the_line_around_a_part_of_a_character_stays_with_something_else_in_hand() {
    let folder = copy_of("kirana", "ask-kirana-line");
    let mut t = Test::at(folder, &["claude-agent-acp", "bonekit"]);
    t.window.press("Draw");
    t.window.run(3);
    let old = t.text();
    t.window.press("sash");
    t.ask("Grow the sash");
    t.wait_for("Grow the sash");
    t.window.press("mouth");
    assert_eq!(t.chosen(), ["mouth"]);
    let many: String = (0..2000)
        .map(|i| format!("<circle cx=\"{}\" cy=\"515\" r=\"2\"/>\n", 350 + i % 150))
        .collect();
    let begin = "<g id=\"sash\" data-line=\"6\">\n";
    assert!(old.contains(begin));
    t.draw(&old.replace(begin, &format!("{begin}{many}")));
    let mut waited = 0;
    while !t.window.harness.state().agent_draws() {
        t.window.run(1);
        waited += 1;
        assert!(waited < 300, "nothing comes");
    }
    // Another size asks for the line anew.
    let mouth = t.at_shape("mouth");
    t.window.harness.hover_at(mouth);
    t.window.run(1);
    t.window.harness.event(Event::Zoom(1.5));
    t.window.run(2);
    assert!(t.window.harness.state().agent_draws());
    assert_eq!(t.chosen(), ["mouth"]);
    t.end();
    t.gone();
}

/// A hat, a cheek and a scarf that were not there, a body in another colour, and a leg less.
fn dressed() -> String {
    let leg = NUBI.split_inclusive('\n').find(|l| l.contains("\"leg-2\""));
    let hat = r##"  <path id="hat" fill="#17181B" d="M250 150L290 40L380 52L392 162Z"/>
  <circle id="cheek" cx="292" cy="268" r="14" fill="#FF9EBB"/>
  <rect id="scarf" x="226" y="318" width="176" height="26" rx="13" fill="#FF5A3C"/>
</svg>"##;
    let text = NUBI.replace(leg.unwrap(), "").replace("</svg>", hat);
    text.replace(
        "id=\"belly\" fill=\"#A9A2FF\"",
        "id=\"belly\" fill=\"#FFD98A\"",
    )
}

impl Test {
    /// The box of a drawing in the window.
    fn place(&self, [x0, y0, x1, y1]: [f64; 4]) -> Rect {
        let whole = Rect::from_min_size(pos2(0.0, 0.0), SIZE);
        let app = self.window.harness.state();
        let at = |p| app.place_of_drawing(p, whole);
        Rect::from_min_max(at([x0, y0]), at([x1, y1]))
    }

    /// The colour in the window at a place of the drawing.
    fn colour(&mut self, at: [f64; 2]) -> [u8; 3] {
        let at = self.place([at[0], at[1], at[0], at[1]]).min;
        let zoom = self.window.harness.ctx.pixels_per_point();
        let picture = self.window.harness.render().unwrap();
        let [r, g, b, _] = picture
            .get_pixel((at.x * zoom) as u32, (at.y * zoom) as u32)
            .0;
        [r, g, b]
    }

    fn words(&self) -> Vec<String> {
        let all = self.window.harness.state().agent_pointers().iter();
        all.map(|p| p.2.clone()).collect()
    }
}

const HAT: [u8; 3] = [0x17, 0x18, 0x1B];

fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) < 12)
}

#[test]
fn what_the_agent_draws_has_its_line_first_and_then_its_colour() {
    let mut t = Test::open("line", NUBI);
    t.ask("Grow a hat, a cheek and a scarf");
    t.wait_for("Grow a hat");
    t.order("draft drawing.svg");
    t.window.run(60);
    let paper = t.colour([300.0, 60.0]);
    t.draw(&dressed());
    // What it has drawn, each with its box.
    let new = [
        t.place([250.0, 40.0, 392.0, 162.0]),
        t.place([278.0, 254.0, 306.0, 282.0]),
        t.place([226.0, 318.0, 402.0, 344.0]),
    ];
    let mut said: Vec<String> = vec![];
    let mut coloured = None;
    let mut frames = 0;
    let mut began = false;
    while !began || t.window.harness.state().agent_draws() {
        t.window.run(1);
        if t.window.harness.state().agent_draws() {
            began = true;
            frames += 1;
            let seen = t.window.harness.state().agent_pointers().to_vec();
            for (_, tag, words) in &seen {
                for (tag, new) in tag.iter().flat_map(|t| new.iter().map(move |n| (t, n))) {
                    let over = tag.intersect(*new);
                    assert!(!over.is_positive(), "{words} at {frames}: {tag} {new}");
                }
                if tag.is_some() && !said.contains(words) {
                    said.push(words.clone());
                }
            }
            if frames % 12 == 0 {
                t.window.picture(&format!("pointer-{:02}", frames / 12));
                let has = near(t.colour([300.0, 60.0]), HAT);
                assert!(has || coloured.is_none(), "it goes again");
                if has && coloured.is_none() {
                    coloured = Some(frames);
                }
            }
        }
        assert!(frames < 200, "it takes too long");
    }
    // Its line needs some time before the colour comes.
    assert!(coloured.is_some_and(|f| f > 24), "{coloured:?}");
    assert!(frames <= 185, "{frames}");
    let has = |begin: &str| said.iter().any(|w| w.starts_with(begin));
    assert!(has("draws") && has("colours"), "{said:?}");
    assert!(!near(paper, HAT));
    assert_eq!(t.text(), NUBI, "nothing of it is in the drawing yet");
    t.window.run(2);
    t.window.picture("pointer-there");
    assert!(near(t.colour([300.0, 60.0]), HAT));
    // The agent goes on, and then it is done: nothing comes a second time.
    t.end();
    assert!(!t.window.harness.state().agent_draws());
    assert_eq!(t.text(), dressed());
    assert!(near(t.colour([300.0, 60.0]), HAT));
    t.gone();
}

#[test]
fn a_press_ends_the_show_and_the_hand_goes_on() {
    let mut t = Test::open("press", NUBI);
    let tail = t.at_shape("tail") - vec2(40.0, 0.0);
    t.click(tail);
    t.ask("Grow the tail fluffier");
    t.order("draft drawing.svg");
    t.wait_for("Grow the tail fluffier");
    t.draw(&fluffy());
    let mut waited = 0;
    while !t.window.harness.state().agent_draws() {
        t.window.run(1);
        waited += 1;
        assert!(waited < 300, "nothing comes");
    }
    t.window.run(80);
    t.window.picture("pointer-change");
    let tail_box = t.place([117.0, 183.0, 257.0, 386.0]);
    for (_, tag, words) in t.window.harness.state().agent_pointers() {
        let over = tag.map(|t| t.intersect(tail_box));
        assert!(over.is_none_or(|o| !o.is_positive()), "{words}");
    }
    assert!(t.window.harness.state().agent_draws());
    // The ear is pulled away in the middle of it. All of the tail is there at once, and the hand has the ear.
    let ear = t.at_shape("ear") - vec2(0.0, 60.0);
    t.window.pull(ear, vec2(60.0, 0.0));
    assert!(!t.window.harness.state().agent_draws());
    assert!(near(t.colour([160.0, 240.0]), [0xFF, 0xD9, 0x8A]));
    t.window.picture("pointer-pulls");
    t.window.release(ear + vec2(60.0, 0.0));
    t.window.run(2);
    let mine = t.text();
    assert!(mine != NUBI && !mine.contains("#FFD98A"));
    assert!(near(t.colour([160.0, 240.0]), [0xFF, 0xD9, 0x8A]));
    // The next thing it writes comes the same way, and is taken back while the pointer still moves.
    t.draw(&fluffy().replace("#FFD98A", "#00AA55"));
    t.window.run(6);
    t.end();
    t.wait_for("Before");
    t.window.press("Take back");
    t.window.run(3);
    assert_eq!(t.text(), mine);
    assert!(!t.window.harness.state().agent_draws());
    t.window.picture("pointer-back");
    let there = t.colour([160.0, 240.0]);
    assert!(near(there, [0x63, 0x5B, 0xFF]), "{there:?}");
    t.gone();
}

#[test]
fn what_is_done_can_be_kept_while_the_pointer_still_moves() {
    let mut t = Test::open("kept", NUBI);
    let tail = t.at_shape("tail") - vec2(40.0, 0.0);
    t.click(tail);
    t.ask("Grow the tail fluffier");
    t.order("draft drawing.svg");
    t.wait_for("Grow the tail fluffier");
    // Its write and its end come at once, so that all of the show is after the end.
    let file = t.folder.with_file_name("new.svg");
    std::fs::write(&file, fluffy()).unwrap();
    t.order(&format!("draw {}", file.display()));
    t.end();
    t.wait_for("Keep");
    assert!(t.window.harness.state().agent_draws());
    t.window.run(20);
    t.window.press("Keep");
    t.window.run(3);
    assert!(t.text().contains("#FFD98A") && !t.said("Before"));
    t.window.run(200);
    assert!(!t.window.harness.state().agent_draws());
    assert!(near(t.colour([160.0, 240.0]), [0xFF, 0xD9, 0x8A]));
    assert!(t.window.harness.state().agent_pointers().is_empty());
    t.gone();
}

#[test]
fn with_less_motion_a_change_is_there_at_once() {
    let folder = own_folder("ask-still").join("my-game/nubi");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("drawing.svg"), NUBI).unwrap();
    let mut window = {
        let _alone = settings_alone();
        std::fs::create_dir_all(settings()).unwrap();
        std::fs::write(settings().join("welcome.txt"), "shown").unwrap();
        std::fs::write(settings().join("version.txt"), env!("CARGO_PKG_VERSION")).unwrap();
        std::fs::write(settings().join("motion.txt"), "less").unwrap();
        let window = Window::started(Some(folder.clone()), SIZE, 1.0);
        std::fs::remove_file(settings().join("motion.txt")).unwrap();
        window
    };
    let places = programs(&folder, &["claude-agent-acp", "bonekit"]);
    window.harness.state_mut().look_for_agents_in(places);
    window.run(3);
    let mut t = Test {
        folder,
        window,
        n: 0,
    };
    t.ask("Grow a hat, a cheek and a scarf");
    t.wait_for("Grow a hat");
    t.draw(&dressed());
    let start = Instant::now();
    while !near(t.colour([300.0, 60.0]), HAT) {
        t.window.run(1);
        assert!(!t.window.harness.state().agent_draws());
        assert!(start.elapsed() < Duration::from_secs(20), "it never comes");
    }
    assert!(t.window.harness.state().agent_pointers().is_empty());
    t.end();
    assert_eq!(t.text(), dressed());
    t.gone();
}

/// Rows of stones, each row a group.
fn wall(rows: usize, across: usize, colour: impl Fn(usize) -> String) -> String {
    let mut out = String::from(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 480 480\">\n<g id=\"wall\">\n",
    );
    for row in 0..rows {
        out += &format!("<g id=\"row-{row}\">\n");
        for n in 0..across {
            let (x, y) = (20 + n * 440 / across, 20 + row * 440 / rows);
            let (w, h) = (360 / across, 360 / rows);
            out += &format!(
                "<path id=\"stone-{row}-{n}\" fill=\"{}\" d=\"M{x} {y}h{w}c4 0 4 4 4 8v{h}h-{w}c-4 0 -4 -4 -4 -8z\"/>\n",
                colour(row)
            );
        }
        out += "</g>\n";
    }
    out + "</g>\n</svg>\n"
}

#[test]
fn a_whole_drawing_anew_comes_in_groups_and_without_a_stop() {
    // Twenty rows of twenty, more than twelve groups.
    let mut t = Test::open("wall", &wall(20, 20, |_| "#445566".into()));
    t.ask("Grow it colourful");
    t.wait_for("Grow it");
    let new = wall(20, 20, |row| {
        format!("#{:02X}66{:02X}", 80 + row * 8, 200 - row * 8)
    });
    t.draw(&new);
    let (mut frames, mut slowest) = (0, Duration::ZERO);
    let mut began = false;
    let mut words: Vec<String> = vec![];
    while !began || t.window.harness.state().agent_draws() {
        let start = Instant::now();
        t.window.run(1);
        began |= t.window.harness.state().agent_draws();
        if began {
            slowest = slowest.max(start.elapsed());
            frames += 1;
            words.extend(t.words());
        }
        if frames == 90 {
            t.window.picture("pointer-wall");
        }
        assert!(frames < 200, "it takes too long");
    }
    words.sort();
    words.dedup();
    println!("{frames} pictures, the slowest took {slowest:?}, {words:?}");
    assert!(words.iter().any(|w| w.ends_with("shapes")), "{words:?}");
    assert!(near(t.colour([25.0, 25.0]), [80, 0x66, 200]));
    t.end();
    assert_eq!(t.text(), new);
    t.gone();
}

#[test]
fn it_is_at_work_in_the_smallest_window_too() {
    let mut t = Test::open("small", NUBI);
    t.window.harness.set_size(LEAST);
    t.window.run(5);
    t.ask("Grow a hat, a cheek and a scarf");
    t.wait_for("Grow a hat");
    t.draw(&dressed());
    let start = Instant::now();
    while !t.window.harness.state().agent_draws() {
        t.window.run(1);
        assert!(start.elapsed() < Duration::from_secs(20), "it never comes");
    }
    t.window.run(75);
    t.window.picture("pointer-small-line");
    t.window.run(40);
    t.window.picture("pointer-small-colour");
    t.end();
    t.gone();
}
