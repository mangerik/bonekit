//! A save that fails, and what was to follow it: a tab or the window that closes, or an agent that begins. Nothing of it
//! happens, nothing is lost, and the reason can be read. The agent is the stand-in, `examples/stand_in.rs`.

mod kit;

use std::path::Path;
use std::time::{Duration, Instant};

use bonekit_editor::LEAST;
use eframe::egui::{Event, Key, Modifiers, Rect, Vec2, ViewportCommand, ViewportEvent, ViewportId};
use eframe::egui::{pos2, vec2};
use egui_kittest::kittest::Queryable;
use kit::{Window, copy_of, drop_files, hold, own, programs};

/// The usual window and the smallest one.
const SIZES: [(&str, Vec2); 2] = [("wide", vec2(1440.0, 900.0)), ("least", LEAST)];

fn open(folder: &Path, size: Vec2) -> Window {
    let mut window = Window::sized(Some(folder.into()), size, 1.0);
    let places = programs(folder, &["claude-agent-acp", "bonekit"]);
    window.harness.state_mut().look_for_agents_in(places);
    window.run(3);
    window
}

/// Moves the head up by one, which is a change that is not saved.
fn change(window: &mut Window) {
    window.press("Joints");
    window.press("head");
    window.key(Key::ArrowUp);
    window.settle();
}

fn data(folder: &Path) -> String {
    std::fs::read_to_string(folder.join("character.toml")).unwrap()
}

/// Where words that begin like this stand, if they do.
fn place(window: &Window, begin: &str) -> Option<Rect> {
    let mut all = window.harness.query_all_by(|n| {
        let says = n.label().or(n.value());
        says.is_some_and(|l| l.starts_with(begin))
    });
    all.next().map(|n| n.rect())
}

/// The line below the tabs says why, all of it and inside the window.
#[track_caller]
fn says_why(window: &Window, file: &str, size: Vec2) {
    let begin = format!("{file} cannot be saved: ");
    let line = window.harness.query_all_by(|n| {
        let whole = |l: String| l.starts_with(&begin) && l.contains("still in this window");
        n.label().or(n.value()).is_some_and(whole)
    });
    let words = line.last().expect("the reason stands there").rect();
    let button = window.harness.get_by_label("Try again").rect();
    let dismiss = window.harness.get_by_label("Dismiss").rect();
    assert!(words.width() > 300.0 && words.right() < button.left());
    assert!(dismiss.right() < size.x && words.top() > 0.0 && words.bottom() < 120.0);
}

fn closes(window: &Window) -> bool {
    let out = &window.harness.output().viewport_output[&ViewportId::ROOT];
    out.commands.contains(&ViewportCommand::Close)
}

fn ask_to_close_the_window(window: &mut Window) {
    let input = window.harness.input_mut();
    let events = &mut input.viewports.entry(ViewportId::ROOT).or_default().events;
    events.push(ViewportEvent::Close);
    window.run(3);
}

/// Presses an answer of the question, and says whether the window was to close in a frame after it.
fn answer(window: &mut Window, name: &str) -> bool {
    let all = window.harness.query_all_by_label(name);
    all.last().expect("there is such an answer").click();
    (0..4).fold(false, |closed, _| {
        window.run(1);
        closed | closes(window)
    })
}

/// How many messages the agent has got.
fn sent(folder: &Path) -> usize {
    let file = folder.with_file_name("heard.jsonl");
    let heard = std::fs::read_to_string(file).unwrap_or_default();
    heard.matches("\"session/prompt\"").count()
}

fn wait_until_sent(window: &mut Window, folder: &Path) {
    let start = Instant::now();
    while sent(folder) == 0 {
        assert!(start.elapsed().as_secs() < 20, "it was never sent");
        std::thread::sleep(Duration::from_millis(10));
        window.run(1);
    }
}

fn gone(window: Window, folder: &Path) {
    drop(window);
    // An agent that still ends may hold its folder on Windows.
    let _ = own::remove(folder.parent().unwrap());
}

#[test]
fn a_tab_stays_open() {
    for (name, size) in SIZES {
        let folder = copy_of("kirana", &format!("not-saved-tab-{name}"));
        let mut window = open(&folder, size);
        let before = data(&folder);
        change(&mut window);
        let mine = window.text();
        let held = hold(&folder.join("character.toml"));
        window.press("Close kirana");
        answer(&mut window, "Save");
        assert_eq!(window.harness.state().open_characters(), ["kirana"]);
        assert_eq!((window.text(), data(&folder)), (mine.clone(), before));
        says_why(&window, "character.toml", size);
        window.picture(&format!("not-saved-tab-{name}"));
        // Still in the way, then not any more.
        window.press("Try again");
        says_why(&window, "character.toml", size);
        drop(held);
        window.press("Try again");
        assert_eq!(data(&folder), mine);
        assert!(window.harness.query_by_label("Try again").is_none());
        window.press("Close kirana");
        assert!(window.harness.state().open_characters().is_empty());
        gone(window, &folder);
    }
}

#[test]
fn the_window_stays_open() {
    for (name, size) in SIZES {
        let folder = copy_of("kirana", &format!("not-saved-window-{name}"));
        let other = copy_of("oren", &format!("not-saved-window-{name}"));
        let mut window = open(&folder, size);
        change(&mut window);
        let mine = window.text();
        drop_files(&mut window, &[&other]);
        window.settle();
        change(&mut window);
        let theirs = window.text();
        let held = hold(&folder.join("character.toml"));
        ask_to_close_the_window(&mut window);
        assert!(!answer(&mut window, "Save all"), "it closes all the same");
        // The one that is not saved comes into view, the other one is.
        assert_eq!(window.text(), mine);
        assert_ne!(data(&folder), mine);
        assert_eq!(data(&other), theirs);
        says_why(&window, "character.toml", size);
        window.picture(&format!("not-saved-window-{name}"));
        drop(held);
        ask_to_close_the_window(&mut window);
        assert!(answer(&mut window, "Save"));
        assert_eq!(data(&folder), mine);
        gone(window, &folder);
    }
}

#[test]
fn no_agent_begins_on_the_old_file() {
    for (name, size) in SIZES {
        let folder = copy_of("kirana", &format!("not-saved-chat-{name}"));
        let mut window = open(&folder, size);
        change(&mut window);
        let mine = window.text();
        let field = "Say what should change";
        window.press(field);
        window.harness.event(Event::Text("strike".into()));
        window.run(2);
        let held = hold(&folder.join("character.toml"));
        window.press("Save and send");
        // The first time it is read where the words go.
        window.press("Go on");
        window.run(30);
        assert!(!window.harness.state().agent_works() && sent(&folder) == 0);
        assert_ne!(data(&folder), mine);
        says_why(&window, "character.toml", size);
        // The chat says it as well, and the words are still there.
        let said = window.harness.query_all_by(|n| {
            let whole = |l: String| {
                l.starts_with("character.toml cannot be saved: ") && l.contains("nothing was sent")
            };
            n.label().or(n.value()).is_some_and(whole)
        });
        assert!(said.count() > 0);
        let words = window.harness.get_by_label(field).value();
        assert_eq!(words.as_deref(), Some("strike"));
        window.picture(&format!("not-saved-chat-{name}"));
        drop(held);
        window.press("Save and send");
        // A fast agent has changed it already, and then its change stands in the saved file.
        let chest = |degrees: &str| format!("chest = [[0.0, 0.0], [0.14, {degrees}");
        assert_eq!(
            data(&folder).replace(&chest("-26.0"), &chest("-22.0")),
            mine
        );
        wait_until_sent(&mut window, &folder);
        gone(window, &folder);
    }
}

/// The same where the words stand at a part of the drawing.
#[test]
fn what_was_written_at_a_part_stays() {
    let drawing = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 480 480" width="480" height="480">
  <ellipse id="body" fill="#635BFF" cx="240" cy="240" rx="98" ry="112"/>
</svg>
"##;
    for (name, size) in SIZES {
        let folder = kit::own_folder(&format!("not-saved-part-{name}")).join("nubi");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("drawing.svg"), drawing).unwrap();
        let mut window = open(&folder, size);
        let whole = Rect::from_min_size(pos2(0.0, 0.0), size);
        let body = window.harness.state().shape("body", whole).unwrap();
        window.harness.hover_at(body);
        window.run(1);
        window.harness.drag_at(body);
        window.run(1);
        window.harness.drop_at(body);
        window.run(2);
        assert_eq!(window.harness.state().chosen_shapes(), ["body"]);
        window.key(Key::ArrowUp);
        window.settle();
        let held = hold(&folder.join("drawing.svg"));
        window.command(Modifiers::COMMAND, Key::K);
        window.run(2);
        window.harness.event(Event::Text("Grow it red".into()));
        window.run(2);
        window.key(Key::Enter);
        window.press("Go on");
        window.run(30);
        // From now on it goes without that question.
        window.press("Ask for it");
        window.run(30);
        assert!(!window.harness.state().agent_works() && sent(&folder) == 0);
        says_why(&window, "drawing.svg", size);
        window.picture(&format!("not-saved-part-{name}"));
        let field = "What should change here";
        let words = window.harness.get_by_label(field).value();
        assert_eq!(words.as_deref(), Some("Grow it red"));
        drop(held);
        window.press("Ask for it");
        let disk = std::fs::read_to_string(folder.join("drawing.svg")).unwrap();
        assert_ne!(disk, drawing);
        wait_until_sent(&mut window, &folder);
        assert!(place(&window, field).is_none());
        gone(window, &folder);
    }
}

/// A drawing without a name gets one first, and then its folder cannot be made.
#[test]
fn a_new_drawing_stays_open() {
    let size = LEAST;
    let home = kit::own_folder("not-saved-new").join("my-game");
    std::fs::create_dir_all(&home).unwrap();
    let mut window = Window::sized(Some(home.clone()), size, 1.0);
    window.press("Start drawing");
    window.settle();
    window.key(Key::R);
    let from = pos2(360.0, 280.0);
    window.pull(from, vec2(150.0, 100.0));
    window.release(from + vec2(150.0, 100.0));
    window.settle();
    let mine = window.harness.state().document().unwrap().drawing.clone();
    assert!(mine.contains("rectangle-1"));
    // A file lies where the folder of the characters was.
    std::fs::remove_dir(&home).unwrap();
    std::fs::write(&home, "").unwrap();
    window.command(Modifiers::COMMAND, Key::W);
    window.run(3);
    answer(&mut window, "Save");
    window.harness.event(Event::Text("robot".into()));
    window.run(2);
    window.key(Key::Enter);
    window.settle();
    let left = window.harness.state().document().expect("it is still open");
    assert_eq!(left.drawing, mine);
    window.picture("not-saved-new");
    let line = window.harness.query_all_by(|n| {
        let whole = |l: String| l.contains("robot cannot be made: ") && l.contains("this window");
        n.label().or(n.value()).is_some_and(whole)
    });
    assert!(line.count() > 0);
    // As soon as there is a place for it, the name is asked for once more.
    std::fs::remove_file(&home).unwrap();
    window.press("Try again");
    window.harness.event(Event::Text("robot".into()));
    window.run(2);
    window.key(Key::Enter);
    window.settle();
    let disk = std::fs::read_to_string(home.join("robot/drawing.svg")).unwrap();
    assert_eq!(disk, mine);
    assert!(window.harness.query_by_label("Try again").is_none());
    gone(window, &home);
}
