//! A drawing that the person has made begins to move: the way to ask for it, what is seen meanwhile, what it has become,
//! and the way back. In the place of the agent stands `examples/stand_in.rs`, which writes what an agent has written in a
//! trial. No AI and no account.

mod kit;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, Vec2, pos2, vec2};
use egui_kittest::kittest::Queryable;
use kit::own;
use kit::{Window, own_folder, programs};
use serde_json::Value;

const SIZE: Vec2 = vec2(1440.0, 900.0);

/// What was drawn, and both files as an agent has left them.
struct Drawn {
    before: &'static str,
    drawing: &'static str,
    data: &'static str,
}

macro_rules! drawn {
    ($name:literal) => {
        Drawn {
            before: include_str!(concat!("alive/", $name, ".svg")),
            drawing: include_str!(concat!("alive/", $name, "-moves.svg")),
            data: include_str!(concat!("alive/", $name, ".toml")),
        }
    };
}

/// It faces left.
const DOG: Drawn = drawn!("dog");
/// Only dark lines.
const BIRD: Drawn = drawn!("bird");
/// A thing of a page.
const BUTTON: Drawn = drawn!("button");

struct Test {
    folder: PathBuf,
    window: Window,
    /// Which order comes next.
    n: usize,
}

impl Test {
    fn open(test: &str, text: &str) -> Test {
        let folder = own_folder(&format!("alive-{test}")).join("my-game/nubi");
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
}

impl Test {
    /// Lets the agent write both files as it has done it in the trial.
    fn make(&mut self, of: &Drawn) {
        let folder = self.folder.with_file_name("made");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("drawing.svg"), of.drawing).unwrap();
        std::fs::write(folder.join("character.toml"), of.data).unwrap();
        self.order(&format!("write {}", folder.display()));
        self.wait_for_file(of.data);
    }

    fn wait_for_file(&mut self, data: &str) {
        let start = Instant::now();
        let file = self.folder.join("character.toml");
        while std::fs::read_to_string(&file).unwrap_or_default() != data {
            assert!(start.elapsed() < Duration::from_secs(20), "nothing came");
            std::thread::sleep(Duration::from_millis(5));
            self.window.run(1);
        }
    }
}

/// The folder from which the stand-in copies is a character too, and the editor says so a little later. That line moves
/// the card, and a press of a test that has looked for a button just before goes beside it.
const LINE: &str = "Another character is in";

/// Until all of what has come is on the stage.
fn lands(test: &mut Test) {
    test.end();
    test.wait_for("The drawing");
    test.wait_for(LINE);
    test.window.settle();
    test.window.run(20);
}

fn disk_has_data(test: &Test) -> bool {
    test.folder.join("character.toml").exists()
}

#[test]
fn a_drawing_begins_to_move_and_goes_back() {
    let mut test = Test::open("dog", DOG.before);
    test.window.picture("alive-0-drawn");
    test.window.press("Make it move");
    test.window
        .harness
        .event(Event::Text(": Grow a walk".into()));
    test.window.run(3);
    test.window.picture("alive-1-asked");
    // The stand-in works at its own first word, so these are written instead.
    test.window.command(Modifiers::COMMAND, Key::A);
    test.window.harness.event(Event::Text("Grow a walk".into()));
    test.window.run(2);
    test.window.key(Key::Enter);
    if test.window.harness.query_by_label("Go on").is_some() {
        test.window.press("Go on");
    }
    test.order("guide alive");
    test.wait_for("Claude Code");
    test.window.run(5);
    test.window.picture("alive-2-works");
    // All of it is the agent's, so the hand changes nothing, and can look all the same.
    let head = test.at_shape("path 64");
    test.drag(head, vec2(80.0, 0.0));
    assert_eq!(test.text(), DOG.before);
    test.make(&DOG);
    lands(&mut test);
    test.window.picture("alive-3-moves");
    test.window.document("editor-alive");
    assert_eq!(test.window.harness.state().playing().unwrap().0, "walk");
    assert!(test.said("nubi is a game character now"));
    assert!(test.said("It can also run, jump"));
    assert!(!test.said("The drawing itself changed too"));
    assert!(test.said("nubi, Game character"));
    assert_eq!(test.disk(), DOG.drawing);
    assert_eq!(test.prompts().len(), 1);
    assert!(test.prompts()[0].contains("topic alive"));
    for (key, name) in [
        (Key::Num1, "draw"),
        (Key::Num3, "joints"),
        (Key::Num4, "pose"),
        (Key::Num2, "watch"),
    ] {
        test.window.key(key);
        test.window.settle();
        test.window.run(10);
        test.window.picture(&format!("alive-4-{name}"));
    }
    // Before is the drawing alone, and afterwards the same movement goes on.
    test.window.press("The drawing");
    test.window.run(5);
    test.window.picture("alive-5-before");
    test.window.press("Moving");
    test.window.settle();
    assert_eq!(test.window.harness.state().playing().unwrap().0, "walk");
    test.window.press("Take back");
    test.window.run(5);
    test.window.picture("alive-6-back");
    assert_eq!([test.text(), test.disk()], [DOG.before, DOG.before]);
    assert!(!disk_has_data(&test));
    test.window.press("Bring it back");
    test.window.settle();
    assert_eq!(test.window.harness.state().playing().unwrap().0, "walk");
    assert_eq!([test.text(), test.disk()], [DOG.drawing, DOG.drawing]);
    test.window.press("Ask again");
    test.window.run(3);
    test.window.picture("alive-7-again");
    assert_eq!(test.text(), DOG.before);
    test.window.key(Key::Enter);
    test.window.run(3);
    test.order("guide alive");
    test.make(&DOG);
    lands(&mut test);
    assert!(test.prompts()[1].contains("taken your last answer"));
    test.window.press("Keep");
    test.window.run(3);
    assert!(!test.said("The drawing"));
}

/// The agent cuts the drawing anew, so nothing is added to it meanwhile.
#[test]
fn a_ready_made_movement_waits_for_the_agent() {
    let mut test = Test::open("wall", DOG.before);
    test.window.press("Make it move");
    test.window.command(Modifiers::COMMAND, Key::A);
    test.window.harness.event(Event::Text("Grow a walk".into()));
    test.window.run(2);
    test.window.key(Key::Enter);
    if test.window.harness.query_by_label("Go on").is_some() {
        test.window.press("Go on");
    }
    test.order("guide alive");
    test.wait_for("Claude Code");
    test.window.press("Add a movement");
    test.wait_for("An agent makes nubi move just now.");
    test.window.picture("alive-wall");
    assert!(!test.said("Add Wobble") && !test.said("Show me the arm"));
    test.window.press("Add a movement");
    test.make(&DOG);
    lands(&mut test);
    test.window.press("Add a movement");
    test.wait_for("Add Wobble");
    assert!(!test.said("An agent makes"));
    assert_eq!(test.text(), DOG.drawing);
}

/// Asked from the message field, with a part in hand and in another language. What the agent does says what it is about.
#[test]
fn nobody_has_to_choose_a_kind_or_the_right_words() {
    for (drawn, name, says) in [
        (&BIRD, "bird", "nubi is a "),
        (&BUTTON, "button", "nubi is a UI component now"),
    ] {
        let mut test = Test::open(name, drawn.before);
        test.window.run(10);
        test.window.picture(&format!("alive-{name}-0"));
        test.window.command(Modifiers::COMMAND, Key::A);
        test.window.run(3);
        test.ask("Grow gerakkan dong");
        // Before it has begun with all of it, the hand can go on.
        test.wait_for("Grow gerakkan");
        test.make(drawn);
        lands(&mut test);
        test.window.picture(&format!("alive-{name}-1"));
        assert!(test.said(says), "{name}");
        assert!(!test.said("The drawing itself changed too"), "{name}");
        let changed = test.window.harness.state().changed_at_rest().unwrap();
        assert!(changed < 0.004, "{name}: {changed}");
        test.window.press("Take back");
        test.window.run(5);
        assert_eq!([test.text(), test.disk()], [drawn.before, drawn.before]);
        assert!(!disk_has_data(&test));
    }
}

#[test]
fn what_it_is_stands_at_the_top_left_and_can_be_changed() {
    let mut test = Test::open("kind", DOG.before);
    test.ask("Grow a walk");
    test.make(&DOG);
    lands(&mut test);
    test.window.press("nubi, Game character");
    test.window.run(3);
    test.window.picture("alive-kinds");
    test.window
        .harness
        .get_all_by_label("Mascot")
        .last()
        .unwrap()
        .click();
    test.window.run(5);
    test.wait_for("Make a mascot of it");
    let start = Instant::now();
    while test.prompts().len() < 2 {
        assert!(start.elapsed() < Duration::from_secs(20));
        test.window.run(1);
    }
    assert!(test.prompts()[1].contains("Make a mascot of it"));
}

/// The agent has moved an eye without being asked for it.
#[test]
fn says_that_the_drawing_itself_has_changed() {
    let mut test = Test::open("other", DOG.before);
    test.ask("Grow a walk");
    let drawing = DOG.drawing.replace("#D98A45", "#45D98A");
    let other = Drawn {
        before: DOG.before,
        drawing: drawing.leak(),
        data: DOG.data,
    };
    test.make(&other);
    lands(&mut test);
    test.wait_for("The drawing itself changed too");
    test.window.run(3);
    test.window.picture("alive-changed");
}

/// The agent has filled dark lines with white, so what moves is bright. The drawing beside it still needs the light.
#[test]
fn a_dark_drawing_is_seen_beside_what_is_bright_now() {
    let mut test = Test::open("bright", BIRD.before);
    test.ask("Grow a walk");
    let drawing = BIRD.drawing.replace("#3A3A3C", "#FFFFFF");
    test.make(&Drawn {
        drawing: drawing.leak(),
        ..BIRD
    });
    lands(&mut test);
    test.window.run(3);
    test.window.picture("alive-bright");
    let harness = &mut test.window.harness;
    let card = harness.get_by_label("The drawing").rect();
    let picture = harness.render().unwrap();
    let ground = picture.get_pixel(card.left() as u32 + 4, card.center().y as u32);
    assert!(ground[0] > 200, "{ground:?}");
}

#[test]
fn nothing_is_lost_and_nothing_half_made_stays_without_a_word() {
    for how in ["stopped", "gone", "half"] {
        let mut test = Test::open(how, DOG.before);
        test.ask("Grow a walk");
        test.order("guide alive");
        if how == "half" {
            let half = Drawn {
                data: "[character]\norigin = [382, 628]\n[bones]\nroot = ",
                ..DOG
            };
            test.make(&half);
            test.end();
        } else {
            test.make(&DOG);
            match how {
                "gone" => test.order("die"),
                _ => {
                    let all = test.window.harness.get_all_by_label("Stop");
                    all.last().unwrap().click();
                }
            }
            let start = Instant::now();
            while test.works() {
                assert!(start.elapsed() < Duration::from_secs(20), "it never ended");
                std::thread::sleep(Duration::from_millis(5));
                test.window.run(1);
            }
            // The stand-in does not hear Stop while it waits for an order, and the editor ends it a little later. These
            // tests may be over before that, and it would stay.
            test.order("end");
            test.wait_for(LINE);
        }
        test.window.settle();
        test.window.run(10);
        test.window.picture(&format!("alive-{how}"));
        if how == "half" {
            assert_eq!([test.text(), test.disk()], [DOG.before, DOG.before]);
            assert!(!disk_has_data(&test));
            assert!(test.said("Your drawing is as it was"));
            continue;
        }
        assert!(test.said("nubi is not finished"), "{how}");
        test.window.press("Take back");
        test.window.run(5);
        assert!(!test.said("Take all of it back"), "{how}: it asks first");
        assert_eq!([test.text(), test.disk()], [DOG.before, DOG.before]);
        assert!(!disk_has_data(&test));
    }
}

/// A line comes into the chat while the button is held down, and the card moves away from the pointer.
#[test]
fn a_press_counts_though_the_card_moves() {
    let mut test = Test::open("moves", DOG.before);
    test.ask("Grow a walk");
    test.order("guide alive");
    test.make(&DOG);
    lands(&mut test);
    let place = |test: &Test| test.window.harness.get_by_label("Take back").rect();
    // Without a scroll to it, or the chat would not stay at its end.
    let before = place(&test);
    let press = |test: &mut Test, pressed: bool| {
        test.window.harness.event(Event::PointerButton {
            pos: before.center(),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::default(),
        });
        test.window.run(1);
    };
    // However many frames it takes, this is one click.
    test.window.harness.ctx.options_mut(|o| {
        o.input_options.max_click_duration = f64::INFINITY;
    });
    test.window
        .harness
        .event(Event::PointerMoved(before.center()));
    test.window.run(1);
    press(&mut test, true);
    // A long name, so that the line needs more room than there is left on any system.
    let name = "another-dog-with-a-long-name-".repeat(3);
    let other = test.folder.with_file_name(name);
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("character.toml"), DOG.data).unwrap();
    std::fs::write(other.join("drawing.svg"), DOG.drawing).unwrap();
    let start = Instant::now();
    while place(&test).contains(before.center()) {
        assert!(start.elapsed() < Duration::from_secs(20), "it never moved");
        std::thread::sleep(Duration::from_millis(5));
        test.window.run(1);
    }
    assert_eq!(test.text(), DOG.drawing);
    press(&mut test, false);
    test.window.run(5);
    assert_eq!([test.text(), test.disk()], [DOG.before, DOG.before]);
}

/// Strokes of the hand before the message, in its first seconds and afterwards, and another movement for what moves
/// already.
#[test]
fn the_hand_goes_on_before_and_after() {
    let mut test = Test::open("on", DOG.before);
    let stroke = |test: &mut Test, at: Pos2| {
        test.window.key(Key::R);
        test.drag(at, vec2(40.0, 30.0));
        for _ in 0..3 {
            test.window.key(Key::Escape);
        }
        test.window.run(3);
    };
    stroke(&mut test, pos2(360.0, 250.0));
    let first = test.text();
    assert!(first.contains("rectangle-1"));
    test.ask("Grow a walk");
    test.wait_for("Grow a walk");
    stroke(&mut test, pos2(700.0, 250.0));
    let second = test.text();
    assert!(
        second.contains("rectangle-2"),
        "the agent has not begun with all of it"
    );
    // The agent has seen the first one only, and has left it alone.
    let one = first.lines().find(|l| l.contains("rectangle-1")).unwrap();
    let with = DOG.drawing.replace("</svg>", &format!("{one}\n</svg>"));
    let other = Drawn {
        before: DOG.before,
        drawing: with.leak(),
        data: DOG.data,
    };
    test.order("guide alive");
    test.make(&other);
    lands(&mut test);
    test.window.picture("alive-on-0");
    assert!(test.text().contains("rectangle-1") && test.text().contains("rectangle-2"));
    assert!(test.said("rectangle-1 and rectangle-2 lie in no part yet"));
    let made = test.text();
    // One more on the thing that moves, which lies in its mirror and is seen where it was drawn.
    test.window.key(Key::Num1);
    test.window.settle();
    stroke(&mut test, pos2(840.0, 250.0));
    test.window.picture("alive-on-1");
    let whole = Rect::from_min_size(pos2(0.0, 0.0), SIZE);
    let third = test
        .window
        .harness
        .state()
        .shape("rectangle-3", whole)
        .unwrap();
    assert!(
        Rect::from_min_size(pos2(838.0, 248.0), vec2(46.0, 36.0)).contains(third),
        "{third}"
    );
    assert_ne!(test.text(), made);
    let third = test.text();
    // Another movement. Only character.toml changes, so the card is one of the usual kind, and the new clip is on.
    test.window.key(Key::Num2);
    test.window.settle();
    test.window.press("Say what should change");
    test.window.harness.event(Event::Text("Grow a nod".into()));
    test.window.run(2);
    test.window.key(Key::Enter);
    let more = format!(
        "{}\n[clip.nod]\nlength = 1.0\nhead = [[0.0, 0], [0.5, 12], [1.0, 0]]\n",
        DOG.data
    );
    let folder = test.folder.with_file_name("more");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("character.toml"), &more).unwrap();
    std::fs::write(folder.join("drawing.svg"), &third).unwrap();
    test.order(&format!("write {}", folder.display()));
    test.wait_for_file(&more);
    test.end();
    test.window.settle();
    // It arrives a moment after the last word of the agent.
    let start = Instant::now();
    while test.window.playing().0 != "nod" && start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(5));
        test.window.run(1);
    }
    test.window.picture("alive-on-2");
    assert_eq!(test.window.playing().0, "nod", "what was asked for is seen");
    assert_eq!(test.text(), third);
    assert_eq!(test.prompts().len(), 2);
}

/// What has begun to move can be set by hand: its joints lie on what was drawn, and are dragged, taken back and saved.
#[test]
fn what_was_made_to_move_has_joints_for_the_hand() {
    for (drawn, name) in [(&DOG, "dog"), (&BIRD, "bird"), (&BUTTON, "button")] {
        let ([data, drawing], dots) =
            kit::joints::dotted([drawn.data.into(), drawn.drawing.into()]);
        let made = Drawn {
            before: drawn.before,
            drawing: drawing.leak(),
            data: data.leak(),
        };
        let mut test = Test::open(&format!("joints-{name}"), made.before);
        test.window.run(10);
        test.window.press("Make it move");
        test.window.command(Modifiers::COMMAND, Key::A);
        test.window.harness.event(Event::Text("Grow a walk".into()));
        test.window.run(2);
        test.window.key(Key::Enter);
        if test.window.harness.query_by_label("Go on").is_some() {
            test.window.press("Go on");
        }
        test.make(&made);
        lands(&mut test);
        test.window.press("Keep");
        test.window.run(3);
        test.window.press("Joints");
        test.window.settle();
        test.window.picture(&format!("alive-joints-{name}"));
        kit::joints::lie_on_the_drawing(&mut test.window, name, dots);
        let Test { folder, window, .. } = test;
        kit::joints::go_by_hand(window, &folder, name, dots);
        own::remove(folder.ancestors().nth(2).unwrap()).unwrap();
    }
}
