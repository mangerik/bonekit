//! A person works on in the window while an agent writes the same files, and saves. The agent knows only the files as they
//! were when it read them. In its place stands `examples/stand_in.rs`. No AI and no account.

mod kit;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{Event, Key, Modifiers, ViewportEvent, ViewportId, pos2, vec2};
use egui_kittest::kittest::Queryable;
use kit::own;
use kit::{Window, copy_of, programs};

const FILES: [&str; 2] = ["character.toml", "drawing.svg"];
const NOD: &str = "\n[clip.nod]\nlength = 0.8\nneck = [[0.0, 0.0], [0.4, 9.0], [0.8, 0.0]]\n";

struct Test {
    folder: PathBuf,
    window: Window,
    /// The files as the agent has read them.
    read: [String; 2],
    /// Which order comes next.
    n: usize,
}

impl Test {
    /// The agent has been asked, from *Watch*.
    fn open(test: &str) -> Test {
        let folder = copy_of("kirana", &format!("watched-{test}"));
        let window = Window::open(Some(folder.clone()));
        let mut test = Test {
            read: FILES.map(|f| std::fs::read_to_string(folder.join(f)).unwrap()),
            folder,
            window,
            n: 0,
        };
        let places = programs(&test.folder, &["claude-agent-acp", "bonekit"]);
        let app = test.window.harness.state_mut();
        app.look_for_agents_in(places);
        app.show_agent(true);
        test.window.run(3);
        test.ask();
        test
    }

    fn ask(&mut self) {
        self.asks_for("Grow");
    }

    fn asks_for(&mut self, what: &str) {
        self.window.press("Say what should change");
        self.window.harness.event(Event::Text(what.into()));
        self.window.run(2);
        self.window.key(Key::Enter);
        if self.window.harness.query_by_label("Go on").is_some() {
            self.window.press("Go on");
        }
        self.wait(|test| test.works());
    }

    fn order(&mut self, what: &str) {
        self.n += 1;
        let place = self.folder.with_file_name("go");
        std::fs::create_dir_all(&place).unwrap();
        std::fs::write(place.join(self.n.to_string()), format!("{what}\n")).unwrap();
    }

    /// The agent writes both files, and the window has looked at them.
    fn writes(&mut self, files: [&str; 2]) {
        let place = self.folder.with_file_name(format!("made-{}", self.n));
        std::fs::create_dir_all(&place).unwrap();
        for (name, text) in FILES.iter().zip(files) {
            std::fs::write(place.join(name), text).unwrap();
        }
        let time = |test: &Test| {
            let about = std::fs::metadata(test.folder.join(FILES[0])).unwrap();
            about.modified().unwrap()
        };
        let before = time(self);
        self.order(&format!("write {}", place.display()));
        // It writes this one last.
        self.wait(|test| time(test) != before);
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(900) {
            std::thread::sleep(Duration::from_millis(20));
            self.window.run(1);
        }
    }

    fn ends(&mut self) {
        self.order("end");
        self.wait(|test| !test.works());
        self.window.run(3);
        self.n = 0;
        own::remove(self.folder.with_file_name("go")).unwrap();
    }

    /// A whole message.
    fn writes_for(&mut self, what: &str, files: [&str; 2]) {
        self.asks_for(what);
        self.writes(files);
        self.ends();
        self.window.run(5);
    }

    fn works(&self) -> bool {
        self.window.harness.state().agent_works()
    }

    #[track_caller]
    fn wait(&mut self, done: impl Fn(&Test) -> bool) {
        let start = Instant::now();
        while !done(self) {
            assert!(start.elapsed() < Duration::from_secs(30), "it never comes");
            std::thread::sleep(Duration::from_millis(10));
            self.window.run(1);
        }
    }

    /// How often this stands in the window.
    fn said(&self, what: &str) -> usize {
        let all = self.window.harness.query_all_by(|n| {
            let says = n.label().or(n.value());
            says.is_some_and(|l| l.contains(what))
        });
        all.count()
    }

    fn asks(&self) -> bool {
        self.window.harness.query_by_label("Keep mine").is_some()
    }

    fn disk(&self) -> [String; 2] {
        FILES.map(|f| std::fs::read_to_string(self.folder.join(f)).unwrap())
    }

    fn here(&self) -> [String; 2] {
        let document = self.window.harness.state().document().unwrap();
        [document.text.clone(), document.drawing.clone()]
    }

    /// The person adds the ready-made movement and saves.
    fn adds_a_nod(&mut self) -> String {
        self.window.press("Add a movement");
        self.window.settle();
        self.window.press("Add Nod");
        self.window.settle();
        self.saves();
        let text = self.window.text();
        text[text.rfind("[clip.nod").unwrap()..].trim_end().into()
    }

    /// The person moves the head by one and saves.
    fn moves_the_head(&mut self) -> [String; 2] {
        self.window.press("Joints");
        self.window.press("head");
        self.window.key(Key::ArrowUp);
        self.saves();
        self.disk()
    }

    fn saves(&mut self) {
        self.window.command(Modifiers::COMMAND, Key::S);
        self.window.settle();
        assert_eq!(self.disk(), self.here());
    }

    fn undo(&mut self) {
        self.window.command(Modifiers::COMMAND, Key::Z);
        self.window.settle();
    }

    fn gone(mut self) {
        if self.works() {
            self.ends();
        }
        // An agent that still ends may hold its folder on Windows.
        let _ = own::remove(self.folder.parent().unwrap());
    }
}

/// What the agent was asked for: another length of a clip that is there.
fn longer(text: &str) -> String {
    let (before, walk) = text.split_once("[walk]").unwrap();
    let at = walk.find("length = ").unwrap() + 9;
    let end = at + walk[at..].find('\n').unwrap();
    format!("{before}[walk]{}1.75{}", &walk[..at], &walk[end..])
}

#[test]
fn a_saved_movement_that_the_agent_does_not_know_stays() {
    let mut test = Test::open("missing");
    let [text, drawing] = test.read.clone();
    let nod = test.adds_a_nod();
    let mine = test.here();
    let theirs = longer(&text);
    for _ in 0..2 {
        test.writes([&theirs, &drawing]);
        assert_eq!(test.disk(), test.here(), "nothing waits to be saved");
        let now = &test.disk()[0];
        assert!(now.contains(&nod) && now.contains("length = 1.75"));
        assert!(!test.asks() && test.said("Yours is kept: nod") > 0);
    }
    test.window.press("Chat");
    test.window.run(2);
    assert!(test.said("The agent wrote over what you had saved, and it is back: nod") > 0);
    test.window.picture("watched-back");
    test.ends();
    assert!(test.disk()[0].contains(&nod));
    // One step back is what the person had.
    let now = test.disk();
    test.undo();
    assert_eq!(test.here(), mine);
    assert_eq!(test.disk(), now);
    test.gone();
}

#[test]
fn two_movements_with_one_name_are_both_there() {
    let mut test = Test::open("same");
    let [text, drawing] = test.read.clone();
    let nod = test.adds_a_nod();
    let mine = test.here();
    test.writes([&format!("{text}{NOD}"), &drawing]);
    let now = &test.disk()[0];
    assert!(now.contains(NOD.trim_end()), "the one of the agent");
    assert!(now.contains(&nod.replace("[clip.nod]", "[clip.nod_2]")));
    assert_eq!(test.here(), test.disk());
    assert!(!test.asks() && test.said("nod as nod_2") > 0);
    test.window.picture("watched-two");
    test.undo();
    assert_eq!(test.here(), mine);
    test.gone();
}

#[test]
fn a_changed_part_stays_or_the_person_is_asked() {
    let mut test = Test::open("part");
    let [text, drawing] = test.read.clone();
    let mine = test.moves_the_head();
    let first = mine.clone();
    assert_ne!(mine[0], text);
    // The agent has an older file, and has not touched the head.
    test.writes([&longer(&text), &drawing]);
    assert_eq!(test.disk()[0], longer(&mine[0]));
    assert_eq!(test.disk(), test.here());
    assert!(!test.asks() && test.said("Yours is kept: the joint head") > 0);
    // Now it has moved the head as well.
    let mine = test.here();
    let at = text.find("\nhead = [").unwrap();
    let end = at + 1 + text[at + 1..].find('\n').unwrap();
    let head = "\nhead = [\"neck\", [400, 200]]";
    let theirs = format!("{}{head}{}", &text[..at], &text[end..]);
    test.writes([&theirs, &drawing]);
    assert!(test.asks() && test.said("the joint head") > 0);
    assert_eq!(test.here(), mine);
    test.window.picture("watched-asks");
    test.window.press("Keep mine");
    test.window.settle();
    // Only the head is as the person has it. The attack is as the agent has it now, which is no longer than before.
    let mine = first;
    assert_eq!([test.here(), test.disk()], [mine.clone(), mine.clone()]);
    // And once more, for the other answer.
    test.writes([&theirs, &drawing]);
    test.window.press("Take the agent's");
    test.window.settle();
    assert_eq!(test.here()[0], theirs);
    assert_eq!(test.disk(), test.here());
    test.undo();
    assert_eq!(test.here(), mine);
    test.gone();
}

/// The person has made a movement quicker, and the agent has given the old one another key at its end. Joined entry by
/// entry no character could be built from that.
#[test]
fn what_does_not_work_together_is_asked_about() {
    for answer in ["Keep mine", "Take the agent's"] {
        let mut test = Test::open("together");
        test.adds_a_nod();
        test.ends();
        test.ask();
        let [text, drawing] = test.disk();
        test.window.press("Design");
        test.window.settle();
        test.window.press("Quick");
        test.window.settle();
        test.saves();
        let mine = test.disk()[0].clone();
        let nod = |text: &str| {
            text[text.rfind("[clip.nod").unwrap()..]
                .trim_end()
                .to_string()
        };
        let old = nod(&text);
        let length = old.split_once("length = ").unwrap().1;
        let length = length.lines().next().unwrap();
        assert_ne!(nod(&mine), old);
        let more = format!("\"root.scale\" = [[0, [1, 1]], [{length}, [1.1, 0.9]]]");
        let theirs = format!("{}\n{more}\n", longer(&text).trim_end());
        test.writes([&theirs, &drawing]);
        assert!(test.said("do not work together: nod. Which one") > 0);
        test.window.picture("watched-together");
        test.window.press(answer);
        test.window.settle();
        let now = test.disk();
        assert_eq!(now, test.here());
        let whose = if answer == "Keep mine" {
            &mine
        } else {
            &theirs
        };
        assert_eq!(nod(&now[0]), nod(whose), "{answer}");
        // What the agent has done elsewhere is there either way.
        assert_eq!(longer(&now[0]), now[0]);
        bonekit_core::compile_text("kirana", &now[0], &now[1]).unwrap();
        test.gone();
    }
}

#[test]
fn a_shape_that_was_changed_and_saved_stays_too() {
    let mut test = Test::open("shape");
    let [text, drawing] = test.read.clone();
    let end = drawing.rfind("</svg>").unwrap();
    let with = |more: &str| format!("{}{more}{}", &drawing[..end], &drawing[end..]);
    let dot = "<path id=\"dot\" d=\"M40 40h9v9z\"/>\n";
    test.window.key(Key::Num1);
    test.window.settle();
    test.window.key(Key::R);
    let from = pos2(330.0, 200.0);
    test.window.pull(from, vec2(40.0, 30.0));
    test.window.release(from + vec2(40.0, 30.0));
    for _ in 0..3 {
        test.window.key(Key::Escape);
    }
    test.saves();
    test.writes([&text, &with(dot)]);
    let now = test.disk();
    let lines = now[1].lines().map(str::trim);
    let own = lines.clone().find(|l| l.contains("rectangle-1")).unwrap();
    assert!(now[1].contains(dot.trim()) && !drawing.contains(own));
    assert_eq!(now, test.here());
    assert!(!test.asks() && test.said("Yours is kept: rectangle-1") > 0);
    test.writes([
        &text,
        &with(&own.replace("rx=", "ry=").replace("width=\"", "width=\"1")),
    ]);
    assert!(test.asks() && test.said("Two versions of drawing.svg") > 0);
    test.window.picture("watched-asks-drawing");
    test.window.press("Keep mine");
    test.window.settle();
    // The rectangle is the one of the person, and the dot has gone as the agent has it now.
    let kept = test.disk();
    assert!(kept[1].contains(own) && !kept[1].contains(dot.trim()));
    assert_eq!(kept, test.here());
    test.gone();
}

/// The person moves the head by one in another window with the same character, and saves.
fn moves_the_head_in(window: &mut Window) -> String {
    window.press("Joints");
    window.press("head");
    window.key(Key::ArrowUp);
    window.command(Modifiers::COMMAND, Key::S);
    window.settle();
    window.text()
}

/// Both windows have looked at the files.
fn both_look(test: &mut Test, second: &mut Window) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(900) {
        std::thread::sleep(Duration::from_millis(20));
        test.window.run(1);
        second.run(1);
    }
}

/// An agent works in the first window. What is saved in the second one waits, and that window says why.
#[test]
fn a_save_in_a_second_window_waits_until_the_agent_is_done() {
    let mut test = Test::open("two-wait");
    let [text, drawing] = test.read.clone();
    let mut second = Window::open(Some(test.folder.clone()));
    second.press("Chat");
    let mine = moves_the_head_in(&mut second);
    assert!(mine != text && test.disk()[0] == text);
    let waits = |w: &Window| {
        let why = "Not saved until the agent in another window is done";
        w.harness.query_all_by_label_contains(why).count() > 0
    };
    assert!(waits(&second));
    second.picture("watched-second-window");
    test.writes([&longer(&text), &drawing]);
    both_look(&mut test, &mut second);
    assert!(waits(&second) && test.disk()[0] == longer(&text));
    let both = longer(&mine);
    assert_eq!(second.text(), both);
    test.ends();
    both_look(&mut test, &mut second);
    assert_eq!(test.disk()[0], both);
    assert_eq!([&test.here()[0], &second.text()], [&both; 2]);
    assert!(!test.asks() && !waits(&second));
    drop(second);
    test.gone();
}

/// Both have moved the same joint, so the second window asks when it is its turn.
#[test]
fn a_save_that_waited_asks_where_the_agent_has_changed_the_same() {
    for answer in ["Keep mine", "Take the file"] {
        let mut test = Test::open("two-ask");
        let [text, drawing] = test.read.clone();
        let mut second = Window::open(Some(test.folder.clone()));
        let mine = moves_the_head_in(&mut second);
        let at = text.find("\nhead = [").unwrap();
        let end = at + 1 + text[at + 1..].find('\n').unwrap();
        let head = "\nhead = [\"neck\", [400, 200]]";
        let theirs = longer(&format!("{}{head}{}", &text[..at], &text[end..]));
        test.writes([&theirs, &drawing]);
        test.ends();
        both_look(&mut test, &mut second);
        assert!(!test.asks());
        second.picture("watched-second-asks");
        second.press(answer);
        second.settle();
        both_look(&mut test, &mut second);
        let goes_on = match answer {
            "Keep mine" => longer(&mine),
            _ => theirs,
        };
        let all = [&test.disk()[0], &test.here()[0], &second.text()];
        assert_eq!(all, [&goes_on; 3], "{answer}");
        drop(second);
        test.gone();
    }
}

/// The first window has a change that is not saved yet, and saves after the second one.
#[test]
fn both_windows_save_by_hand_and_nothing_is_lost() {
    let mut test = Test::open("two-by-hand");
    test.ends();
    let mut second = Window::open(Some(test.folder.clone()));
    test.window.press("Joints");
    test.window.press("chest");
    test.window.key(Key::ArrowUp);
    let head = moves_the_head_in(&mut second);
    test.window.command(Modifiers::COMMAND, Key::S);
    test.window.settle();
    both_look(&mut test, &mut second);
    let line = |text: &str, joint: &str| {
        let own = |l: &&str| l.starts_with(&format!("{joint} = ["));
        text.lines().find(own).unwrap().to_string()
    };
    let now = test.disk()[0].clone();
    assert_eq!(line(&now, "head"), line(&head, "head"));
    assert_ne!(line(&now, "chest"), line(&head, "chest"));
    assert_eq!([&test.here()[0], &second.text()], [&now; 2]);
    drop(second);
    test.gone();
}

#[test]
fn an_agent_that_works_on_the_file_as_it_is_makes_no_noise() {
    let mut test = Test::open("quiet");
    test.adds_a_nod();
    let [mine, drawing] = test.disk();
    // It changes some lines, and then takes out what it was told to.
    test.writes([&longer(&mine), &drawing]);
    assert_eq!(test.here()[0], longer(&mine));
    let (before, rest) = mine.split_once("[clip.wave]").unwrap();
    let rest = &rest[rest.find("\n[").unwrap() + 1..];
    let less = format!("{before}{rest}");
    test.writes([&less, &drawing]);
    test.ends();
    assert_eq!(
        [test.here(), test.disk()],
        [
            [less.clone(), drawing.clone()],
            [less.clone(), drawing.clone()]
        ]
    );
    assert!(!test.asks() && test.said("Yours is kept") == 0);
    // With the next message the nod is nothing that came meanwhile, and may be taken out.
    test.ask();
    let none = less[..less.rfind("\n[clip.nod]").unwrap()].to_string() + "\n";
    test.writes([&none, &drawing]);
    test.ends();
    assert_eq!(test.disk()[0], none);
    assert!(!test.asks() && test.said("Yours is kept") == 0);
    test.window.press("Chat");
    test.window.run(3);
    assert_eq!(test.said("What you had saved"), 0);
    test.gone();
}

#[test]
fn a_second_message_guards_what_is_saved_during_it() {
    let mut test = Test::open("second");
    let [text, drawing] = test.read.clone();
    let nod = test.adds_a_nod();
    test.writes([&longer(&text), &drawing]);
    test.ends();
    test.ask();
    let old = test.disk()[0].clone();
    test.moves_the_head();
    let head = |text: &str| {
        let at = text.find("\nhead = [").unwrap() + 1;
        text[at..].lines().next().unwrap().to_string()
    };
    let mine = head(&test.disk()[0]);
    test.writes([&old.replace("length = 1.75", "length = 1.5"), &drawing]);
    test.ends();
    let now = &test.disk()[0];
    assert!(now.contains(&nod), "{now}");
    assert!(now.contains("length = 1.5"), "{now}");
    assert_eq!(head(now), mine);
    assert_eq!(test.disk(), test.here());
    test.gone();
}

/// The agent has read the file after the first of two saves.
#[test]
fn what_was_saved_last_counts() {
    let mut test = Test::open("again");
    let [_, drawing] = test.read.clone();
    for twice in [false, true] {
        test.moves_the_head();
        let [seen, _] = test.disk();
        match twice {
            true => test.window.key(Key::ArrowUp),
            false => test.undo(),
        }
        test.saves();
        let [mine, _] = test.disk();
        assert_ne!(mine, seen);
        test.writes([&longer(&seen), &drawing]);
        assert_eq!(
            [test.disk(), test.here()].map(|t| t[0].clone()),
            [longer(&mine), longer(&mine)]
        );
        assert!(!test.asks() && test.said("Yours is kept: the joint head") > 0);
    }
    // A movement that was added and taken out again does not come back.
    let nod = test.adds_a_nod();
    let [seen, _] = test.disk();
    test.undo();
    test.saves();
    assert!(seen.contains(&nod) && !test.disk()[0].contains(&nod));
    test.writes([&longer(&seen).replace("1.75", "1.5"), &drawing]);
    test.ends();
    let now = test.disk();
    assert!(!now[0].contains("[clip.nod") && now[0].contains("length = 1.5"));
    assert_eq!(now, test.here());
    test.window.press("Chat");
    test.window.run(3);
    assert!(!test.asks() && test.said("it is back: nod deleted") > 0);
    test.gone();
}

#[test]
fn take_back_leaves_what_the_person_has_saved() {
    // The agent has an older file, or the one as it is.
    for old in [true, false] {
        let mut test = Test::open(if old { "take-old" } else { "take-new" });
        let [text, drawing] = test.read.clone();
        test.adds_a_nod();
        let mine = test.disk();
        let from = if old { &text } else { &mine[0] };
        test.writes([&longer(from), &drawing]);
        test.ends();
        let both = test.disk();
        test.window.press("Chat");
        test.window.run(3);
        assert!(test.said("Changed in") > 0 && test.said("moves") == 0);
        if old {
            test.window.picture("watched-card");
        }
        test.window.press("Take back");
        test.window.settle();
        assert_eq!([test.disk(), test.here()], [mine.clone(), mine]);
        test.window.press("Bring it back");
        test.window.settle();
        assert_eq!(test.disk(), both);
        test.gone();
    }
    // Nothing is the work of an agent that has done nothing.
    let mut test = Test::open("take-none");
    test.adds_a_nod();
    test.ends();
    test.window.press("Chat");
    test.window.run(3);
    assert_eq!(test.said("Take back"), 0);
    test.gone();
}

#[test]
fn taking_the_file_and_then_back_leaves_what_the_person_has_saved() {
    let mut test = Test::open("file-back");
    let [text, drawing] = test.read.clone();
    let mine = test.moves_the_head();
    let own = mine[0].lines().find(|l| l.starts_with("head = [")).unwrap();
    let head = "head = [\"neck\", [400, 200]]";
    let theirs = longer(&mine[0].replacen(own, head, 1));
    assert!(theirs.contains(head) && theirs != text);
    test.writes([&theirs, &drawing]);
    assert!(test.asks());
    test.window.press("Take the agent's");
    test.window.settle();
    assert_eq!(test.disk()[0], theirs);
    // And something more, after the answer.
    let nod = test.adds_a_nod();
    test.ends();
    test.window.press("Chat");
    test.window.run(3);
    test.window.press("Take back");
    test.window.settle();
    assert_eq!(test.said("You have saved changes meanwhile"), 0);
    let now = &test.disk()[0];
    assert!(now.contains(own) && !now.contains(head) && !now.contains("length = 1.75"));
    assert!(now.contains(&nod));
    assert_eq!(test.disk(), test.here());
    test.gone();
}

#[test]
fn what_was_saved_between_two_messages_does_not_go_without_a_word() {
    let mut test = Test::open("between");
    let [text, drawing] = test.read.clone();
    test.writes([&longer(&text), &drawing]);
    test.ends();
    test.window.press("Chat");
    test.window.run(3);
    assert_eq!(test.said("What you had saved"), 0);
    let nod = test.adds_a_nod();
    test.ask();
    // It writes what it knew. The person may have asked for that, so it stays so.
    let theirs = longer(&text).replace("1.75", "1.5");
    test.writes([&theirs, &drawing]);
    test.ends();
    assert_eq!(test.disk()[0], theirs);
    test.window.press("Chat");
    test.window.run(3);
    let line = "What you had saved before this message is gone: nod. Undo brings it back.";
    assert!(!test.asks() && test.said(line) > 0);
    test.window.picture("watched-between");
    test.window.press("Joints");
    test.window.settle();
    test.undo();
    assert!(test.here()[0].contains(&nod));
    test.gone();
}

/// What the person takes back is no save, and the agent may be asked for the same once more.
#[test]
fn only_a_save_is_missed_after_take_back() {
    let mut test = Test::open("same-again");
    let [text, drawing] = test.read.clone();
    let gone = "What you had saved before this message is gone";
    test.writes([&longer(&text), &drawing]);
    test.ends();
    for saves in [false, true] {
        test.window.press("Chat");
        test.window.run(3);
        test.window.press("Take back");
        test.window.settle();
        assert_eq!(test.disk()[0], text);
        if saves {
            test.adds_a_nod();
        }
        test.ask();
        test.writes([&longer(&text), &drawing]);
        test.ends();
        test.window.press("Chat");
        test.window.run(3);
        assert_eq!(test.said(gone) > 0, saves);
    }
    assert!(test.said(&format!("{gone}: nod.")) > 0);
    test.gone();
}

/// What was saved while the agent worked is not known to it, and still missed when the agent writes an older file after
/// its work was taken back.
#[test]
fn a_save_from_before_take_back_is_missed_too() {
    let mut test = Test::open("before-back");
    let [text, drawing] = test.read.clone();
    let nod = test.adds_a_nod();
    test.writes([&longer(&text), &drawing]);
    test.ends();
    assert!(test.disk()[0].contains(&nod));
    test.window.press("Chat");
    test.window.run(3);
    test.window.press("Take back");
    test.window.settle();
    assert!(test.disk()[0].contains(&nod) && !test.disk()[0].contains("1.75"));
    test.ask();
    test.writes([&longer(&text), &drawing]);
    test.ends();
    test.window.press("Chat");
    test.window.run(3);
    let line = "What you had saved before this message is gone: nod. Undo brings it back.";
    assert!(test.said(line) > 0);
    test.gone();
}

/// Taking back an older card while the agent works on the next message lasts.
#[test]
fn an_older_card_taken_back_meanwhile_stays_so() {
    let mut test = Test::open("older-card");
    let [text, drawing] = test.read.clone();
    let hurt = ["[0.26, [50, 6,", "[0.26, [-90, 6,"];
    test.writes([&longer(&text), &drawing]);
    test.ends();
    test.ask();
    test.window.press("Chat");
    test.window.run(3);
    test.window.press("Take back");
    test.window.settle();
    assert_eq!(test.disk()[0], text);
    let new = text.replacen(hurt[0], hurt[1], 1);
    test.writes([&new, &drawing]);
    test.ends();
    test.window.press("Chat");
    test.window.run(3);
    assert_eq!(test.disk()[0], new);
    test.window.press("Take back");
    test.window.settle();
    assert_eq!(test.disk()[0], text);
    test.gone();
}

/// *Let it finish* does not lie over the eye of *Before*.
#[test]
fn the_buttons_of_what_is_not_finished_have_room_in_a_narrow_window() {
    let mut test = Test::open("narrow-card");
    test.ends();
    let [text, drawing] = test.disk();
    std::fs::write(test.folder.with_file_name("stubborn"), "").unwrap();
    let half = format!("{text}\n[clip.half]\nbones = 1\n");
    test.window.press("Chat");
    test.writes_for("Grow a slower attack", [&half, &drawing]);
    for wide in [1024.0, 1440.0] {
        test.window.harness.set_size(vec2(wide, 700.0));
        test.window.run(5);
        let names = ["Take back", "Let it finish", "Before"];
        let all = names.map(|n| test.window.harness.get_by_label(n).rect());
        for (i, one) in all.iter().enumerate() {
            let other = all[i + 1..].iter().find(|o| one.intersects(**o));
            assert!(other.is_none(), "{wide}: {all:?}");
        }
        test.window.picture(&format!("not-finished-{wide}"));
    }
    test.gone();
}

/// A question that changes nothing has no card, and says nothing about the one before.
#[test]
fn a_question_leaves_the_card_before_alone() {
    let mut test = Test::open("question");
    let [text, drawing] = test.read.clone();
    test.writes([&longer(&text), &drawing]);
    test.ends();
    test.asks_for("Grow why does hurt look so stiff");
    test.ends();
    test.window.press("Chat");
    assert_eq!(found(&mut test), 0);
    test.gone();
}

/// The mistake that the agent is asked to mend names a clip, and that one is not the wish.
#[test]
fn what_finishes_a_wish_for_everything_is_about_everything() {
    let mut test = Test::open("finish-all");
    test.ends();
    let [text, drawing] = test.disk();
    std::fs::write(test.folder.with_file_name("stubborn"), "").unwrap();
    test.asks_for("Grow her hair red");
    let half = format!("{text}\n[clip.half]\nbones = 1\n");
    test.writes([&half, &red(&drawing)]);
    test.ends();
    test.window.press("Chat");
    test.window.run(3);
    test.window.press("Let it finish");
    test.wait(|t| !t.works() && t.said("It is whole now.") > 0);
    assert_eq!(found(&mut test), 0);
    test.gone();
}

/// The agent breaks its own work at the end. What it had before that is not lost.
#[test]
fn what_worked_before_the_last_change_can_be_used() {
    let mut test = Test::open("worked");
    std::fs::write(test.folder.with_file_name("stubborn"), "").unwrap();
    let [text, drawing] = test.disk();
    let half = |text: &str| format!("{text}\n[clip.half]\nbones = 1\n");
    let good = longer(&text);
    test.writes([&good, &drawing]);
    test.writes([&half(&good), &drawing]);
    test.ends();
    test.window.press("Chat");
    test.window.run(3);
    assert_eq!((test.said("Not finished"), test.said("Keep")), (1, 0));
    test.window.picture("use-what-worked");
    test.window.press("Use what worked");
    test.window.settle();
    assert_eq!(test.disk(), [good.clone(), drawing.clone()]);
    assert_eq!((test.said("Not finished"), test.said("Keep")), (0, 1));
    test.window.press("Take back");
    test.window.settle();
    assert_eq!(test.disk(), [text.clone(), drawing.clone()]);

    // Somebody has changed the files since, and that would be lost.
    test.asks_for("Grow");
    test.writes([&good, &drawing]);
    test.writes([&half(&good), &drawing]);
    test.ends();
    test.window.press("Chat");
    test.window.run(3);
    assert_eq!(test.said("Use what worked"), 1);
    let more = half(&good) + "# more\n";
    std::fs::write(test.folder.join(FILES[0]), &more).unwrap();
    test.wait(|t| t.said("Use what worked") == 0);
    assert_eq!(test.disk()[0], more);

    // Nothing of it ever worked.
    std::fs::write(test.folder.join(FILES[0]), &text).unwrap();
    test.wait(|t| t.said("Not finished") == 0);
    test.writes_for("Grow hurt", [&half(&text), &drawing]);
    assert_eq!(test.said("Not finished"), 1);
    assert_eq!(test.said("Use what worked"), 0);
    test.gone();
}

#[test]
fn an_emptied_file_is_nothing_that_worked() {
    let mut test = Test::open("nothing-worked");
    std::fs::write(test.folder.with_file_name("stubborn"), "").unwrap();
    let [text, drawing] = test.disk();
    let half = format!("{text}\n[clip.half]\nbones = 1\n");
    test.writes(["", &drawing]);
    test.writes([&half, &drawing]);
    test.ends();
    test.window.press("Chat");
    test.wait(|t| t.said("Not finished") == 1);
    assert_eq!(test.said("Use what worked"), 0);
    test.gone();
}

/// A later message breaks the files again. That is its own work, and not that of the one before.
#[test]
fn what_somebody_has_mended_by_hand_stays_mended() {
    let mut test = Test::open("mended-by-hand");
    test.ends();
    let [text, drawing] = test.disk();
    std::fs::write(test.folder.with_file_name("stubborn"), "").unwrap();
    let half = |text: &str| format!("{text}\n[clip.half]\nbones = 1\n");
    test.window.press("Chat");
    test.writes_for("Grow a slower attack", [&half(&longer(&text)), &drawing]);
    assert_eq!(test.said("Not finished"), 1);
    std::fs::write(test.folder.join(FILES[0]), longer(&text)).unwrap();
    test.wait(|t| t.said("Not finished") == 0);
    test.writes_for("Grow hurt", [&half(&text), &drawing]);
    assert_eq!(test.said("Not finished"), 1);
    test.gone();
}

/// `attack_air` is asked for. That `attack` changes too is said.
#[test]
fn a_name_within_another_is_not_meant() {
    let mut test = Test::open("within");
    test.ends();
    let [text, drawing] = test.disk();
    answers(&test, "That is how it should be.");
    test.asks_for("Grow a slower attack_air");
    test.writes([&longer(&text), &drawing]);
    test.ends();
    test.window.press("Chat");
    assert!(found(&mut test) > 0);
    test.gone();
}

/// The next message goes out while the clips of the one before are still looked at.
#[test]
fn the_card_says_what_else_has_changed_after_stop_and_the_next_message() {
    let mut test = Test::open("stop-and-next");
    test.ends();
    let [text, drawing] = test.disk();
    let hurt = ["[0.26, [50, 6,", "[0.26, [-90, 6,"];
    let both = longer(&text).replacen(hurt[0], hurt[1], 1);
    test.asks_for("Grow a slower attack");
    test.writes([&both, &drawing]);
    // The agent is done, and the clips are being looked at.
    test.order("end");
    std::thread::sleep(Duration::from_millis(300));
    test.window.run(2);
    assert!(test.works());
    test.window.press("Stop");
    test.n = 0;
    own::remove(test.folder.with_file_name("go")).unwrap();
    test.asks_for("Grow a nod");
    test.writes([&format!("{both}{NOD}"), &drawing]);
    test.ends();
    test.window.press("Chat");
    assert!(found(&mut test) > 0);
    test.gone();
}

/// *Keep only* lasts when the agent is at the next message, and where it cannot do anything then it stays.
#[test]
fn keep_only_lasts_or_stays_while_the_agent_works() {
    let hurt = ["[0.26, [50, 6,", "[0.26, [-90, 6,"];
    for late in [false, true] {
        let mut test = Test::open(if late { "only-late" } else { "only-soon" });
        test.ends();
        let [text, drawing] = test.disk();
        let both = longer(&text).replacen(hurt[0], hurt[1], 1);
        answers(&test, "That is how it should be.");
        test.asks_for("Grow a slower attack");
        test.writes([&both, &drawing]);
        test.ends();
        test.window.press("Chat");
        assert!(found(&mut test) > 0);
        test.asks_for("Grow a nod");
        if late {
            test.writes([&format!("{both}{NOD}"), &drawing]);
            test.window.press("Keep only attack");
            test.window.settle();
            assert!(test.said("The agent is still at work.") > 0);
            assert!(test.said("Keep only attack") > 0);
        } else {
            test.window.press("Keep only attack");
            test.window.settle();
            let now = test.disk()[0].clone();
            assert!(now.contains("1.75") && !now.contains(hurt[1]));
            test.writes([&format!("{now}{NOD}"), &drawing]);
            test.ends();
            assert_eq!(found(&mut test), 0);
        }
        test.gone();
    }
}

/// The agent is stopped between emptying its file and filling it.
#[test]
fn a_file_that_was_only_emptied_is_asked_about() {
    let mut test = Test::open("emptied");
    let nod = test.adds_a_nod();
    std::fs::write(test.folder.join(FILES[0]), "").unwrap();
    test.ends();
    test.wait(|t| t.asks());
    assert!(test.here()[0].contains(&nod));
    test.window.press("Keep mine");
    test.window.settle();
    assert!(test.disk()[0].contains(&nod));
    test.gone();
}

/// Whoever closes the window while the question stands there, or whose computer goes down, has both the next time.
#[test]
fn closing_in_between_loses_neither() {
    let mut test = Test::open("closed");
    let [text, drawing] = test.read.clone();
    let mine = test.moves_the_head();
    let at = text.find("\nhead = [").unwrap();
    let end = at + 1 + text[at + 1..].find('\n').unwrap();
    let theirs = format!(
        "{}\nhead = [\"neck\", [400, 200]]{}",
        &text[..at],
        &text[end..]
    );
    test.writes([&theirs, &drawing]);
    assert!(test.asks());
    let input = test.window.harness.input_mut();
    let root = input.viewports.entry(ViewportId::ROOT).or_default();
    root.events.push(ViewportEvent::Close);
    test.window.run(3);
    assert!(test.asks(), "the question comes first");
    eframe::App::on_exit(test.window.harness.state_mut());
    assert_eq!(test.disk()[0], theirs);
    let mut again = Window::open(Some(test.folder.clone()));
    assert_eq!(again.text(), mine[0]);
    assert!(again.harness.state().document().unwrap().unsaved());
    again.command(Modifiers::COMMAND, Key::Z);
    assert_eq!(again.text(), theirs);
    drop(again);
    let _ = own::remove(test.folder.parent().unwrap());
}

/// The agent writes its file in the last moment, when the window goes already.
#[test]
fn what_comes_while_the_window_closes_is_not_lost() {
    let mut test = Test::open("late");
    let [text, _] = test.read.clone();
    let nod = test.adds_a_nod();
    std::fs::write(test.folder.join(FILES[0]), longer(&text)).unwrap();
    eframe::App::on_exit(test.window.harness.state_mut());
    let again = Window::open(Some(test.folder.clone()));
    assert!(again.text().contains(&nod) && again.text().contains("length = 1.75"));
    drop(again);
    let _ = own::remove(test.folder.parent().unwrap());
}

/// What the agent says when the editor asks it about the other clips: a folder with both files, or words.
fn answers(test: &Test, what: &str) {
    std::fs::write(test.folder.with_file_name("answer"), what).unwrap();
}

/// How many messages the agent was given.
fn prompts(test: &Test) -> usize {
    let heard = std::fs::read_to_string(test.folder.with_file_name("heard.jsonl")).unwrap();
    heard.matches("\"session/prompt\"").count()
}

/// Her hair is red, and not only when she strikes.
fn red(drawing: &str) -> String {
    let shades = ["#6B3F86", "#4C2A66", "#40225A"];
    let red = shades
        .iter()
        .fold(drawing.to_string(), |d, s| d.replace(s, "#D02010"));
    assert_ne!(red, drawing);
    red
}

/// How often the window names other clips, after time enough to look at them.
fn found(test: &mut Test) -> usize {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(1500) {
        std::thread::sleep(Duration::from_millis(20));
        test.window.run(1);
    }
    test.said("Also changed")
}

#[test]
fn a_wish_for_one_clip_stays_in_that_clip() {
    let mut test = Test::open("one-clip");
    test.ends();
    let [text, drawing] = test.disk();
    let (slow, all_red) = (longer(&text), red(&drawing));
    let place = test.folder.with_file_name("slow");
    std::fs::create_dir_all(&place).unwrap();
    std::fs::write(place.join(FILES[0]), &slow).unwrap();
    std::fs::write(place.join(FILES[1]), &drawing).unwrap();
    let take_back = |test: &mut Test| {
        test.window.press("Take back");
        test.window.settle();
        assert_eq!(test.disk(), [text.clone(), drawing.clone()]);
    };

    // It hears that the other clips are red too, and mends that in the same run.
    let so_far = prompts(&test);
    answers(&test, &place.display().to_string());
    test.asks_for("Grow red hair in attack");
    test.writes([&slow, &all_red]);
    test.ends();
    assert_eq!(prompts(&test), so_far + 2);
    assert_eq!(found(&mut test), 0);
    assert_eq!(test.disk(), [slow.clone(), drawing.clone()]);
    take_back(&mut test);

    // It does not get it right, and the person reads which ones. One press keeps only what was meant.
    answers(&test, "That is how it should be.");
    test.asks_for("Grow red hair in attack");
    test.writes([&slow, &all_red]);
    test.ends();
    assert_eq!(prompts(&test), so_far + 4);
    assert!(found(&mut test) > 0);
    test.window.picture("chat-also-changed");
    // Here the red of the strike would go as well, so the agent has to do it.
    answers(&test, "EVERYWHERE");
    test.window.press("Keep only attack");
    test.wait(|test| test.said("Only attack was meant to change") > 0 && !test.works());

    test.gone();
}

#[test]
fn one_press_takes_back_what_was_not_meant() {
    let mut test = Test::open("one-press");
    test.ends();
    let [text, drawing] = test.disk();
    let hurt = ["[0.26, [50, 6,", "[0.26, [-90, 6,"];
    let both = |text: &str| longer(text).replacen(hurt[0], hurt[1], 1);
    assert_ne!(both(&text), longer(&text));

    // The whole character was meant, and nobody is bothered.
    answers(&test, "EVERYWHERE");
    test.asks_for("Grow attack and all the others");
    test.writes([&both(&text), &drawing]);
    test.ends();
    assert_eq!(prompts(&test), 3);
    assert_eq!(found(&mut test), 0);
    assert_eq!(test.said("EVERYWHERE"), 0);
    test.window.press("Take back");
    test.window.settle();

    // Also if the agent gives its words no names, so that only the editor knows where the answer begins.
    std::fs::write(test.folder.with_file_name("nameless"), "").unwrap();
    test.asks_for("Grow attack and all the others");
    test.writes([&both(&text), &drawing]);
    test.order("say It is done now.");
    test.ends();
    assert_eq!(found(&mut test), 0);
    assert!(test.said("It is done now.") > 0 && test.said("EVERYWHERE") == 0);
    test.window.press("Take back");
    test.window.settle();

    // The agent leaves it, and the person has worked on another clip meanwhile. That one is no change of the agent.
    answers(&test, "That is how it should be.");
    test.asks_for("Grow a slower attack");
    let nod = test.adds_a_nod();
    test.writes([&both(&text), &drawing]);
    test.ends();
    assert!(test.here()[0].contains(&nod));
    test.window.press("Chat");
    assert!(found(&mut test) > 0);
    assert_eq!(test.said("Also changed hurt"), 1);
    test.window.picture("chat-also-changed-one");
    test.window.press("Keep only attack");
    test.window.settle();
    let now = test.disk();
    assert!(now[0].contains(&nod) && now[0].contains("1.75"));
    assert!(now[0].contains(hurt[0]) && !now[0].contains(hurt[1]));
    assert_eq!((test.said("Also changed"), &now[1]), (0, &drawing));
    test.undo();
    assert!(test.here()[0].contains(hurt[1]));
    test.gone();
}
