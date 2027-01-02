//! Several characters open at once, each in its own tab. The agents are the stand-in, `examples/stand_in.rs`.

mod kit;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use eframe::egui::{Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, Pos2, TouchPhase};
use eframe::egui::{ViewportCommand, ViewportEvent, ViewportId, pos2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use kit::own;
#[cfg(unix)]
use kit::stand_in;
use kit::{Window, copy_of, drop_files, programs, root};

/// A folder with copies of these characters, and the stand-in as Claude Code.
fn home(test: &str, ids: &[&str]) -> PathBuf {
    let home = copy_of(ids[0], test).parent().unwrap().join("characters");
    for id in ids {
        std::fs::create_dir_all(home.join(id)).unwrap();
        for file in ["character.toml", "drawing.svg"] {
            let from = root().join("characters").join(id).join(file);
            std::fs::copy(from, home.join(id).join(file)).unwrap();
        }
    }
    home
}

/// Opens these characters one after the other. The last one is in view.
fn open(home: &Path, ids: &[&str]) -> Window {
    let mut window = open_untold(home, ids);
    window.harness.state_mut().told_about_agent();
    window
}

/// The same for a person who has not read yet where the words go.
fn open_untold(home: &Path, ids: &[&str]) -> Window {
    let mut window = Window::open(Some(home.into()));
    let places = programs(home, &["claude-agent-acp", "bonekit"]);
    window.harness.state_mut().look_for_agents_in(places);
    for id in ids {
        drop_files(&mut window, &[&home.join(id)]);
    }
    window.settle();
    window
}

fn gone(home: &Path) {
    // An agent that still ends may hold its folder on Windows.
    let _ = own::remove(home.parent().unwrap());
}

fn said(window: &Window, begin: &str) -> bool {
    let begins = |l: String| l.starts_with(begin);
    let mut all = window
        .harness
        .query_all_by(|n| n.label().or(n.value()).is_some_and(begins));
    all.next().is_some()
}

#[track_caller]
fn wait_for(window: &mut Window, begin: &str) {
    let start = Instant::now();
    while !said(window, begin) {
        let late = start.elapsed() > Duration::from_secs(20);
        assert!(!late, "nobody said: {begin}");
        std::thread::sleep(Duration::from_millis(10));
        window.run(1);
    }
    window.run(2);
}

fn write(window: &mut Window, text: &str) {
    let field = "Say what should change";
    window.harness.get_by_label(field).click();
    window.run(2);
    window.harness.event(Event::Text(text.into()));
    window.run(2);
}

fn tell(window: &mut Window, text: &str) {
    write(window, text);
    window.key(Key::Enter);
}

/// Presses an answer of the question, which stands over a button of the same name.
fn answer(window: &mut Window, name: &str) {
    let all = window.harness.query_all_by_label(name);
    all.last().expect("there is such an answer").click();
    window.run(3);
}

fn data(folder: &Path) -> String {
    std::fs::read_to_string(folder.join("character.toml")).unwrap()
}

fn name(window: &Window) -> Option<String> {
    let document = window.harness.state().document();
    document.map(|d| d.name.clone())
}

/// Moves the head up by one, which is a change that is not saved.
fn change(window: &mut Window) {
    window.press("Joints");
    window.press("head");
    window.key(Key::ArrowUp);
    window.settle();
}

/// What another program writes that has put the same joint somewhere else.
fn with_another_head(text: &str) -> String {
    let at = text.find("\nhead = [").unwrap() + 1;
    let end = at + text[at..].find('\n').unwrap();
    format!(
        "{}head = [\"neck\", [400, 200]]{}",
        &text[..at],
        &text[end..]
    )
}

fn ask_to_close_the_window(window: &mut Window) {
    let input = window.harness.input_mut();
    let events = &mut input.viewports.entry(ViewportId::ROOT).or_default().events;
    events.push(ViewportEvent::Close);
    window.run(3);
}

/// Turns the wheel over a place, and waits until the list stands still.
fn scroll(window: &mut Window, at: Pos2, by: f32) {
    window.harness.hover_at(at);
    window.harness.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, by),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    window.run(40);
}

#[test]
fn two_characters_keep_what_is_their_own() {
    let home = home("tabs-own", &["kirana", "oren"]);
    let mut window = open(&home, &["kirana"]);
    change(&mut window);
    window.press("Pose");
    window.press("attack");
    window.harness.state_mut().seek(0.27);
    window.press("bone an_u");
    window.press("Larger");
    // Something is written that is not sent, and the list of moves is scrolled.
    let field = "Say what should change";
    window.harness.get_by_label(field).click();
    window.run(2);
    window.harness.event(Event::Text("only for kirana".into()));
    window.run(2);
    scroll(&mut window, pos2(120.0, 260.0), -90.0);
    let row = |w: &Window| w.harness.get_by_label("attack").rect();
    let seen = |w: &mut Window| {
        let line = w.for_agent();
        (w.text(), w.playing(), line, w.limb("an_u"), row(w))
    };
    let before = seen(&mut window);
    assert!(before.2.contains("0.27 s") && before.2.contains("an_u"));

    drop_files(&mut window, &[&home.join("oren")]);
    window.settle();
    assert_eq!(name(&window).unwrap(), "oren");
    // Nothing of the other one is here: it plays, and there is nothing to take back, to save or to send.
    let oren = window.text();
    assert_eq!(oren, data(&home.join("oren")));
    assert_eq!(window.playing().0, "idle");
    let draft = window.harness.get_by_label(field).value();
    assert_eq!(draft.unwrap_or_default(), "");
    window.command(Modifiers::COMMAND, Key::Z);
    window.command(Modifiers::COMMAND, Key::S);
    assert_eq!(window.text(), oren);
    change(&mut window);
    window.command(Modifiers::COMMAND, Key::S);
    let mine = window.text();
    assert!(mine != oren && mine == data(&home.join("oren")));
    let first = data(&home.join("kirana"));
    assert_eq!(first, data(&root().join("characters/kirana")));

    window.press("kirana, not saved");
    window.settle();
    window.run(40);
    let after = seen(&mut window);
    assert_eq!(
        (&after.0, &after.1, &after.2),
        (&before.0, &before.1, &before.2)
    );
    assert!(after.3.distance(before.3) < 0.5, "the view has moved");
    assert!(
        after.4.min.distance(before.4.min) < 0.5,
        "the list has moved"
    );
    let draft = window.harness.get_by_label(field).value();
    assert_eq!(draft.unwrap(), "only for kirana");
    // Its own step is still there to take back, and only its own.
    window.harness.hover_at(pos2(700.0, 300.0));
    window.key(Key::Escape);
    window.press("Undo");
    window.settle();
    assert_eq!(window.text(), first);
    assert_eq!(data(&home.join("oren")), mine);
    gone(&home);
}

#[test]
fn a_character_is_open_only_once() {
    let home = home("tabs-once", &["kirana", "oren"]);
    let mut window = open(&home, &["kirana", "oren"]);
    let open = |w: &Window| w.harness.state().open_characters();
    assert_eq!(open(&window), ["kirana", "oren"]);
    window.press("Home");
    window.settle();
    assert_eq!(name(&window), None);
    window.press("Open kirana");
    window.settle();
    // Also when one of its files is handed over, or its folder on another way.
    drop_files(&mut window, &[&home.join("oren/character.toml")]);
    window.settle();
    assert_eq!(name(&window).unwrap(), "oren");
    drop_files(&mut window, &[&home.join("oren/../kirana")]);
    window.settle();
    assert_eq!(name(&window).unwrap(), "kirana");
    assert_eq!(open(&window), ["kirana", "oren"]);
    gone(&home);
}

/// Tells the stand-in what to do next, see "Grow" there. It counts the orders.
fn order(home: &Path, n: usize, what: &str) {
    let folder = home.join("go");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(n.to_string()), format!("{what}\n")).unwrap();
}

#[test]
fn an_agent_goes_on_behind_another_tab_and_changes_only_its_own() {
    let home = home("tabs-agent", &["kirana", "oren"]);
    let mut window = open(&home, &["oren", "kirana"]);
    let [kirana, oren] = ["kirana", "oren"].map(|id| data(&home.join(id)));
    let harder = home.parent().unwrap().join("harder");
    std::fs::create_dir_all(&harder).unwrap();
    let new = kirana.replace("[0.14, -22.0", "[0.14, -27.0");
    assert_ne!(new, kirana);
    std::fs::write(harder.join("character.toml"), &new).unwrap();
    let drawing = home.join("kirana/drawing.svg");
    std::fs::copy(drawing, harder.join("drawing.svg")).unwrap();
    tell(&mut window, "Grow");
    wait_for(&mut window, "Claude Code is at work");
    window.press("oren");
    window.settle();
    assert!(said(&window, "kirana, Claude Code is at work"));
    window.picture("tabs-works");
    // The other one can be told something meanwhile. It is another conversation.
    assert!(!said(&window, "Grow"));
    order(&home, 1, &format!("write {}", harder.display()));
    order(&home, 2, "say Done with the strike.");
    order(&home, 3, "end");
    wait_for(&mut window, "kirana, Claude Code is done");
    window.settle();
    assert_eq!(name(&window).unwrap(), "oren");
    assert_eq!(window.text(), oren);
    assert_eq!(data(&home.join("oren")), oren);
    assert!(!said(&window, "Done with the strike.") && !said(&window, "Changed in"));
    window.picture("tabs-done");
    window.press("kirana, Claude Code is done");
    // The files are looked at now and then, so this is a little later than the agent.
    let expected = new.clone();
    window.until(move |app| app.document().unwrap().text == expected);
    assert!(said(&window, "Done with the strike.") && said(&window, "Changed in attack"));
    // It was seen now.
    window.press("oren");
    window.settle();
    window.harness.get_by_label("kirana");
    // Its question waits in its own tab, and the answer goes to it.
    tell(&mut window, "wonder");
    wait_for(&mut window, "Allow");
    window.press("kirana");
    assert!(said(&window, "oren, Claude Code asks you something"));
    assert!(!said(&window, "Allow"));
    window.picture("tabs-asks");
    window.press("oren, Claude Code asks you something");
    window.press("Allow");
    wait_for(&mut window, "It was once.");
    assert_eq!(
        [data(&home.join("kirana")), data(&home.join("oren"))],
        [new, oren]
    );
    gone(&home);
}

#[test]
fn closing_asks_once_for_everything_that_would_be_lost() {
    let ids = ["kirana", "oren", "jalak"];
    let home = home("tabs-close", &ids);
    let mut window = open(&home, &ids);
    let open = |w: &Window| w.harness.state().open_characters();
    let first = ids.map(|id| data(&home.join(id)));
    // One without changes goes at once, also from behind.
    change(&mut window);
    let mine = window.text();
    window.press("Close oren");
    assert_eq!(open(&window), ["kirana", "jalak"]);
    window.press("Close jalak");
    assert!(said(&window, "Save jalak first?"));
    window.picture("tabs-close-one");
    // Behind the question no key does anything, and Escape goes back.
    window.command(Modifiers::COMMAND, Key::Comma);
    assert!(window.harness.query_by_label("Shortcuts").is_none());
    window.key(Key::Escape);
    assert!(!said(&window, "Save jalak first?"));
    assert_eq!((open(&window).len(), window.text()), (2, mine.clone()));
    // From another tab the question comes with its character.
    window.press("kirana");
    change(&mut window);
    window.press("Close jalak");
    assert_eq!(name(&window).unwrap(), "jalak");
    window.press("Go back");
    drop_files(&mut window, &[&home.join("oren")]);
    window.settle();
    tell(&mut window, "wait");
    wait_for(&mut window, "Claude Code is at work");
    ask_to_close_the_window(&mut window);
    assert!(said(&window, "Save 2 characters first?"));
    window.picture("tabs-close-all");
    window.press("Go back");
    assert_eq!(open(&window), ["kirana", "jalak", "oren"]);
    assert!(window.harness.state().agent_works());
    // One answer is for all of them.
    ask_to_close_the_window(&mut window);
    window.press("Save all");
    assert!(!window.harness.state().agent_works());
    assert!(!said(&window, "Save "));
    assert_eq!(data(&home.join("jalak")), mine);
    assert_ne!(data(&home.join("kirana")), first[0]);
    assert_eq!(data(&home.join("oren")), first[1]);
    gone(&home);
}

#[test]
fn a_save_closes_its_tab_while_another_one_is_unsaved() {
    let home = home("tabs-save-one", &["kirana", "oren"]);
    let mut window = open(&home, &["oren", "kirana"]);
    change(&mut window);
    let mine = window.text();
    window.press("oren");
    change(&mut window);
    window.press("Close kirana");
    answer(&mut window, "Save");
    assert_eq!(window.harness.state().open_characters(), ["oren"]);
    assert_eq!(data(&home.join("kirana")), mine);
    assert!(said(&window, "oren, not saved"));
    gone(&home);
}

#[test]
fn nothing_behind_a_question_gets_the_keyboard_or_a_file() {
    let home = home("tabs-behind", &["kirana", "oren", "jalak"]);
    let mut window = open(&home, &["oren", "kirana"]);
    change(&mut window);
    // The field of the chat has the keyboard when the question comes.
    write(&mut window, "one");
    ask_to_close_the_window(&mut window);
    assert!(said(&window, "Save kirana first?"));
    window.harness.event(Event::Text(" and two".into()));
    window.run(2);
    let focused = |w: &Window| {
        let mut all = w.harness.query_all_by(|n| n.is_focused());
        all.next().and_then(|n| n.accesskit_node().label())
    };
    for answer in ["Save", "Throw away", "Go back", "Save"] {
        window.key(Key::Tab);
        assert_eq!(focused(&window).as_deref(), Some(answer));
    }
    // What is dropped would bring another tab into view.
    drop_files(&mut window, &[&home.join("jalak")]);
    window.run(3);
    assert_eq!(name(&window).unwrap(), "kirana");
    assert!(said(&window, "Save kirana first?"));
    window.key(Key::Escape);
    assert_eq!(window.harness.state().open_characters(), ["oren", "kirana"]);
    let field = window.harness.get_by_label("Say what should change");
    assert_eq!(field.value().unwrap(), "one");
    gone(&home);
}

#[test]
fn escape_goes_back_from_every_question_that_has_a_way_back() {
    let home = home("tabs-escape", &["kirana"]);
    let mut window = open_untold(&home, &["kirana"]);
    let left = |window: &mut Window, question: &str| {
        assert!(said(window, question), "{question}");
        window.key(Key::Escape);
        assert!(!said(window, question), "Escape stays in: {question}");
    };
    window.press("New clip");
    left(&mut window, "A new clip");
    let goes = "This goes to the maker";
    tell(&mut window, "wait");
    left(&mut window, goes);
    let field = window.harness.get_by_label("Say what should change");
    assert_eq!(field.value().unwrap(), "wait", "it did not go out");
    window.press("Agent: Claude Code");
    window.press("Choose a program");
    left(&mut window, "Another agent");
    // Only the question ends, and not the settings below it.
    window.command(Modifiers::COMMAND, Key::Comma);
    window.press("Connect Claude Code");
    left(&mut window, goes);
    assert!(said(&window, "Shortcuts"));
    window.key(Key::Escape);
    window.harness.state_mut().told_about_agent();
    window.press("Send");
    wait_for(&mut window, "Claude Code is at work");
    window.press("Close kirana");
    left(&mut window, "Claude Code is still at work");
    assert!(window.harness.state().agent_works());
    window.press("Stop");
    change(&mut window);
    window.command(Modifiers::COMMAND, Key::Comma);
    ask_to_close_the_window(&mut window);
    left(&mut window, "Save kirana first?");
    assert!(said(&window, "Shortcuts"));
    window.key(Key::Escape);
    // Here one of both would be lost, so the person has to say which.
    let file = home.join("kirana/character.toml");
    let other = with_another_head(&data(&home.join("kirana")));
    std::fs::write(file, other).unwrap();
    wait_for(&mut window, "Two versions of character.toml");
    window.key(Key::Escape);
    assert!(said(&window, "Two versions of character.toml"));
    gone(&home);
}

#[test]
fn asks_before_words_that_were_not_sent_are_gone() {
    let home = home("tabs-unsent", &["kirana", "oren"]);
    let mut window = open(&home, &["oren", "kirana"]);
    let open = |w: &Window| w.harness.state().open_characters();
    write(&mut window, "a long text");
    window.press("Close kirana");
    let question = "Close without sending?";
    assert!(said(&window, question));
    window.picture("tabs-unsent");
    window.press("Go back");
    ask_to_close_the_window(&mut window);
    assert!(said(&window, question));
    window.press("Go back");
    // It is part of the question about everything else.
    change(&mut window);
    window.press("Close kirana");
    assert!(said(&window, "Save kirana first?"));
    assert!(
        window
            .harness
            .query_by_label_contains("about kirana was not sent")
            .is_some()
    );
    window.press("Throw away");
    assert_eq!(open(&window), ["oren"]);
    // A sentence that the editor has put there is nobody's work.
    window.settle();
    window.press("Change the drawing");
    window.press("Close oren");
    assert!(open(&window).is_empty());
    gone(&home);
}

/// An agent that stays when its input ends.
#[test]
#[cfg(unix)]
#[allow(clippy::disallowed_types, reason = "kill has no window")]
fn no_agent_outlives_the_editor() {
    use eframe::App as _;
    use std::process::{Command, Stdio};
    let alive = |pid: &str| {
        let mut asks = Command::new("/bin/kill");
        let asks = asks.args(["-0", pid]).stderr(Stdio::null());
        asks.status().unwrap().success()
    };
    // The window is closed at once, after a question, and just after its tab was closed.
    for (n, way) in ["at once", "Throw away", "Close kirana"].iter().enumerate() {
        let home = home(&format!("tabs-outlives-{n}"), &["kirana"]);
        let mut window = open(&home, &["kirana"]);
        let [agent, pid] =
            ["programs/claude-agent-acp", "pid"].map(|name| home.parent().unwrap().join(name));
        std::fs::remove_file(&agent).unwrap();
        let lines = format!(
            "#!/bin/sh\necho $$ > '{}'\n'{}'\nexec /bin/sleep 60\n",
            pid.display(),
            stand_in().display()
        );
        std::fs::write(&agent, lines).unwrap();
        let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
        std::fs::set_permissions(&agent, mode).unwrap();
        tell(&mut window, "hello");
        wait_for(&mut window, "Yes.");
        window.until(|app| !app.agent_works());
        let pid = std::fs::read_to_string(pid).unwrap();
        assert!(alive(pid.trim()));
        match n {
            0 => {}
            1 => {
                change(&mut window);
                ask_to_close_the_window(&mut window);
                window.press(way);
            }
            _ => window.press(way),
        }
        window.harness.state_mut().on_exit();
        assert!(!alive(pid.trim()), "{way}: it is still there");
        gone(&home);
    }
}

#[test]
fn a_save_that_cannot_be_done_keeps_the_window() {
    let home = home("tabs-clash", &["kirana", "oren"]);
    let mut window = open(&home, &["kirana", "oren"]);
    window.press("kirana");
    change(&mut window);
    let mine = window.text();
    window.press("oren");
    ask_to_close_the_window(&mut window);
    // Another program writes while the question stands there.
    let other = with_another_head(&data(&home.join("kirana")));
    std::fs::write(home.join("kirana/character.toml"), &other).unwrap();
    window.press("Save");
    assert_eq!(name(&window).unwrap(), "kirana");
    assert!(said(&window, "Two versions of character.toml"));
    assert_eq!((window.text(), data(&home.join("kirana"))), (mine, other));
    gone(&home);
}

#[test]
fn keys_go_from_tab_to_tab() {
    let ids = ["kirana", "oren", "jalak"];
    let home = home("tabs-keys", &ids);
    let mut window = open(&home, &ids);
    let shifted = Modifiers::COMMAND | Modifiers::SHIFT;
    let back = Modifiers::CTRL | Modifiers::SHIFT;
    for (modifiers, key, here) in [
        (Modifiers::CTRL, Key::Tab, None),
        (Modifiers::CTRL, Key::Tab, Some("kirana")),
        (back, Key::Tab, None),
        (back, Key::Tab, Some("jalak")),
        (shifted, Key::OpenCurlyBracket, Some("oren")),
        (shifted, Key::CloseCurlyBracket, Some("jalak")),
        (Modifiers::COMMAND, Key::Num2, Some("kirana")),
        (Modifiers::COMMAND, Key::Num9, Some("kirana")),
        (Modifiers::COMMAND, Key::Num1, None),
        // The start screen cannot be closed.
        (Modifiers::COMMAND, Key::W, None),
        (Modifiers::COMMAND, Key::Num3, Some("oren")),
    ] {
        window.command(modifiers, key);
        assert_eq!(name(&window).as_deref(), here, "{modifiers:?} {key:?}");
    }
    // Without Cmd the numbers are still the modes.
    window.key(Key::Num4);
    assert!(window.for_agent().contains("] at "));
    window.command(Modifiers::COMMAND, Key::W);
    assert_eq!(name(&window).unwrap(), "jalak");
    window.command(Modifiers::COMMAND, Key::W);
    assert_eq!(name(&window).unwrap(), "kirana");
    window.command(Modifiers::COMMAND, Key::W);
    assert_eq!(name(&window), None);
    gone(&home);
}

/// Only one editor at a time has the list of open characters, and the tests of a program share it.
static LIST: Mutex<()> = Mutex::new(());

fn empty_list() -> MutexGuard<'static, ()> {
    let alone = LIST.lock().unwrap_or_else(PoisonError::into_inner);
    let _ = std::fs::remove_file(kit::settings().join("tabs.txt"));
    // Drawings without a name open again as well, and `cargo test` gives every program the same settings.
    let _ = own::remove(kit::settings().join("drawings"));
    alone
}

fn remember(window: &mut Window) {
    let ctx = window.harness.ctx.clone();
    window.harness.state_mut().remember_tabs(&ctx);
    window.settle();
}

#[test]
fn a_second_editor_leaves_the_tabs_of_the_first_alone() {
    use eframe::App as _;
    let _alone = empty_list();
    let ids = ["kirana", "oren", "jalak", "naga"];
    let home = home("tabs-second", &ids);
    let list = || std::fs::read_to_string(kit::settings().join("tabs.txt")).unwrap();
    let open_in = |w: &Window| w.harness.state().open_characters();
    let mut first = open(&home, &["kirana", "oren"]);
    remember(&mut first);
    let before = list();
    // It begins with the start screen, and what it opens and closes is not written down.
    let mut second = Window::open(None);
    remember(&mut second);
    assert!(open_in(&second).is_empty());
    drop_files(&mut second, &[&home.join("jalak")]);
    second.settle();
    assert_eq!(open_in(&second), ["jalak"]);
    assert_eq!(list(), before);
    // One that is asked for by name comes alone.
    let mut named = Window::open(Some(home.join("naga")));
    remember(&mut named);
    assert_eq!(open_in(&named), ["naga"]);
    drop(named);
    assert_eq!(list(), before);
    // The first one still writes.
    first.press("Close oren");
    let after = list();
    assert!(after != before && after.contains("kirana") && !after.contains("oren"));
    // It ends first, and the second one, which is closed last, takes nothing from its list.
    first.harness.state_mut().on_exit();
    drop(first);
    drop_files(&mut second, &[&home.join("oren")]);
    second.settle();
    second.harness.state_mut().on_exit();
    drop(second);
    assert_eq!(list(), after);
    let mut next = Window::open(None);
    remember(&mut next);
    assert_eq!(open_in(&next), ["kirana"]);
    next.press("Close kirana");
    drop(next);
    gone(&home);
}

/// A drawing without a name that another editor still has open was not left behind by a crash.
#[test]
fn a_new_drawing_stays_with_the_editor_that_has_it() {
    let _alone = empty_list();
    let home = home("tabs-drawing", &["kirana"]);
    let mut draws = Window::open(Some(home.clone()));
    draws.press("Start drawing");
    draws.settle();
    draws.key(Key::O);
    draws.pull(pos2(560.0, 380.0), vec2(200.0, 140.0));
    draws.release(pos2(760.0, 520.0));
    let folder = draws.harness.state().document().unwrap().path.clone();
    let drawn = draws.harness.state().document().unwrap().drawing.clone();
    assert!(drawn.contains("<ellipse"));
    while !folder.join("drawing.unsaved.svg").exists() {
        std::thread::sleep(Duration::from_millis(50));
        draws.run(1);
    }
    let mut second = Window::open(None);
    remember(&mut second);
    assert!(second.harness.state().open_characters().is_empty());
    drop(second);
    assert!(folder.join("drawing.unsaved.svg").exists());
    // The first one goes without a word, as in a crash.
    drop(draws);
    let mut next = Window::open(None);
    remember(&mut next);
    let open = next.harness.state().open_characters();
    assert_eq!(open.len(), 1);
    // It waits in a tab of its own.
    next.press(&format!("{}, not saved", open[0]));
    assert_eq!(next.harness.state().document().unwrap().drawing, drawn);
    drop(next);
    let _ = own::remove(folder);
    gone(&home);
}

/// Nothing is lost any more, so what was asked for is done without an answer.
#[test]
fn closes_by_itself_when_the_agent_ends_during_the_question() {
    for whole in [false, true] {
        let home = home(&format!("tabs-ends-{whole}"), &["kirana", "oren"]);
        let mut window = open(&home, &["oren", "kirana"]);
        tell(&mut window, "Grow");
        wait_for(&mut window, "Claude Code is at work");
        match whole {
            true => ask_to_close_the_window(&mut window),
            false => window.press("Close kirana"),
        }
        let question = "Claude Code is still at work";
        assert!(said(&window, question));
        order(&home, 1, "end");
        let start = Instant::now();
        let mut closes = false;
        while said(&window, question) {
            assert!(start.elapsed().as_secs() < 20, "the question stays");
            std::thread::sleep(Duration::from_millis(10));
            window.run(1);
            let out = &window.harness.output().viewport_output[&ViewportId::ROOT];
            closes |= out.commands.contains(&ViewportCommand::Close);
        }
        assert_eq!(closes, whole);
        if !whole {
            assert_eq!(window.harness.state().open_characters(), ["oren"]);
        }
        gone(&home);
    }
}

#[test]
fn opens_again_what_was_open() {
    let _alone = empty_list();
    let home = home("tabs-again", &["kirana", "oren", "jalak"]);
    let mut window = open(&home, &["kirana", "oren", "jalak"]);
    remember(&mut window);
    window.press("oren");
    drop(window);
    own::remove(home.join("jalak")).unwrap();
    let mut window = Window::open(None);
    remember(&mut window);
    assert_eq!(window.harness.state().open_characters(), ["kirana", "oren"]);
    assert_eq!(name(&window).unwrap(), "oren");
    drop(window);
    // One that is asked for by name stays in view.
    let mut window = Window::open(Some(home.join("kirana")));
    remember(&mut window);
    assert_eq!(window.harness.state().open_characters(), ["kirana", "oren"]);
    assert_eq!(name(&window).unwrap(), "kirana");
    drop(window);
    // So does a folder of characters, which is the start screen.
    let mut window = Window::open(Some(home.clone()));
    remember(&mut window);
    assert_eq!(window.harness.state().open_characters(), ["kirana", "oren"]);
    assert_eq!(name(&window), None);
    window.press("Close kirana");
    window.press("Close oren");
    gone(&home);
}

#[test]
fn many_tabs_scroll_and_the_one_in_view_is_seen() {
    let ids = ["kirana", "oren", "jalak", "naga", "raka", "gupala"];
    let home = home("tabs-many", &ids);
    for id in ids {
        std::fs::rename(home.join(id), home.join(format!("{id}_with_a_long_name"))).unwrap();
    }
    let long = ids.map(|id| format!("{id}_with_a_long_name"));
    let mut window = open(&home, &long.each_ref().map(|id| &id[..]));
    window.harness.set_size(vec2(960.0, 640.0));
    window.run(3);
    for id in [&long[0], &long[5], &long[3]] {
        let at = long.iter().position(|l| l == id).unwrap();
        let keys = [
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
        ];
        window.command(Modifiers::COMMAND, keys[at]);
        window.run(2);
        assert_eq!(&name(&window).unwrap(), id);
        let tab = window.harness.get_by_label(id).rect();
        let [home, plus] = ["Home", "Open or make another one"]
            .map(|name| window.harness.get_by_label(name).rect());
        assert!(
            tab.left() >= home.right() && tab.right() <= plus.left(),
            "{id}: {tab:?}"
        );
        assert!(tab.width() > 100.0 && plus.right() < 960.0);
    }
    window.picture("tabs-many");

    // The last one stays in sight when the window becomes so narrow that the row scrolls.
    window.command(Modifiers::COMMAND, Key::Num7);
    window.harness.set_size(vec2(700.0, 640.0));
    window.run(3);
    let [tab, plus] = [&long[5][..], "Open or make another one"]
        .map(|name| window.harness.get_by_label(name).rect());
    assert!(tab.width() > 100.0 && tab.right() <= plus.left(), "{tab:?}");
    window.picture("tabs-scrolled");
    gone(&home);
}

#[test]
fn a_tab_out_of_sight_that_needs_somebody_says_so() {
    let ids = ["kirana", "oren", "jalak", "naga", "raka", "gupala"];
    let home = home("tabs-away", &ids);
    let mut window = open(&home, &ids);
    window.harness.set_size(vec2(700.0, 640.0));
    let sign = |w: &Window| {
        let mut all = w.harness.query_all_by_label_contains("Out of sight, ");
        all.next()
            .map(|n| (n.accesskit_node().label().unwrap(), n.rect()))
    };
    window.command(Modifiers::COMMAND, Key::Num7);
    assert!(sign(&window).is_none(), "nobody needs anything");

    // At the left: first only what is not saved, then a question, which is more urgent.
    window.command(Modifiers::COMMAND, Key::Num2);
    change(&mut window);
    window.command(Modifiers::COMMAND, Key::Num3);
    tell(&mut window, "wonder");
    wait_for(&mut window, "Allow");
    window.command(Modifiers::COMMAND, Key::Num7);
    let asks = "oren: Claude Code asks you something";
    let (says, place) = sign(&window).unwrap();
    assert_eq!(says, format!("Out of sight, {asks}; kirana: not saved"));
    window.picture("tabs-away");
    let row = window.harness.get_by_label("Home").rect().right();
    let left_of = |w: &Window, begin: &str| w.harness.get_by_label_contains(begin).rect().left();
    assert!(!said(&window, "oren, Claude"));

    // A press brings it into sight, and the character in view stays the same.
    window.press(&says);
    assert!(left_of(&window, "oren, Claude") >= place.right());
    assert_eq!(&name(&window).unwrap(), "gupala");
    assert_eq!(sign(&window).unwrap().0, *"Out of sight, kirana: not saved");
    window.press("Out of sight, kirana: not saved");
    assert!(left_of(&window, "kirana, not saved") >= row);
    assert!(sign(&window).is_none());

    // The same at the right.
    window.command(Modifiers::COMMAND, Key::Num7);
    change(&mut window);
    window.command(Modifiers::COMMAND, Key::Num2);
    let (says, place) = sign(&window).unwrap();
    assert_eq!(&says[..], "Out of sight, gupala: not saved");
    assert!(place.left() > 350.0);
    window.press(&says);
    assert!(sign(&window).is_none_or(|(says, _)| !says.contains("gupala")));
    gone(&home);
}

/// On a Mac the row is the title bar.
#[test]
#[cfg(target_os = "macos")]
fn the_window_is_taken_by_the_row_but_not_by_a_tab() {
    let mut window = Window::open(Some(root().join("characters/kirana")));
    let tab = window.harness.get_by_label("kirana").rect().center();
    for (from, takes) in [(pos2(1000.0, 15.0), true), (tab, false)] {
        window.harness.hover_at(from);
        window.run(1);
        window.harness.drag_at(from);
        window.run(1);
        let mut sent = false;
        for i in 1..=4 {
            window.harness.hover_at(from + vec2(6.0, 4.0) * i as f32);
            window.run(1);
            let out = &window.harness.output().viewport_output[&ViewportId::ROOT];
            sent |= out.commands.contains(&ViewportCommand::StartDrag);
        }
        window.release(from);
        assert_eq!(sent, takes, "from {from:?}");
    }
}

/// What the characters behind the one in view cost.
#[test]
#[ignore = "only measures"]
fn how_long_a_frame_takes_with_many_tabs() {
    let ids = ["kirana", "oren", "jalak", "naga", "raka", "gupala"];
    let home = home("tabs-speed", &ids);
    let more = ["kirana", "oren", "naga", "raka"].map(|id| {
        let new = home.join(format!("{id}2"));
        std::fs::create_dir_all(&new).unwrap();
        for file in ["character.toml", "drawing.svg"] {
            std::fs::copy(home.join(id).join(file), new.join(file)).unwrap();
        }
        new
    });
    let mut window = open(&home, &["gupala"]);
    let measure = |window: &mut Window, count: usize| {
        window.command(Modifiers::COMMAND, Key::Num2);
        window.run(120);
        let mut all: Vec<f64> = (0..600)
            .map(|_| {
                let start = Instant::now();
                window.run(1);
                start.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        all.sort_by(f64::total_cmp);
        let (middle, late) = (all[300], all[594]);
        println!("{count} open: {middle:.2} ms a frame, 1 in 100 takes {late:.2} ms or more");
    };
    measure(&mut window, 1);
    for id in &ids[..5] {
        drop_files(&mut window, &[&home.join(id)]);
    }
    for folder in &more {
        drop_files(&mut window, &[folder]);
    }
    window.settle();
    assert_eq!(window.harness.state().open_characters().len(), 10);
    measure(&mut window, 10);
    let start = Instant::now();
    for _ in 0..50 {
        window
            .harness
            .key_press_modifiers(Modifiers::CTRL, Key::Tab);
        window.run(1);
    }
    let each = start.elapsed().as_secs_f64() * 1000.0 / 50.0;
    println!("going to the next tab: {each:.2} ms");
    gone(&home);
}

/// They had one ID on the start screen, and egui painted a warning over them.
#[test]
fn folders_with_the_same_name_are_both_in_the_list() {
    let home = home("tabs-same-name", &["_template"]);
    let of = |n: &str| home.join(n).join("my-game/characters/one");
    let all = [of("a"), of("b")];
    for folder in &all {
        std::fs::create_dir_all(folder).unwrap();
        for file in ["character.toml", "drawing.svg"] {
            std::fs::copy(home.join("_template").join(file), folder.join(file)).unwrap();
        }
    }
    let mut window = Window::open(Some(home.clone()));
    for folder in &all {
        drop_files(&mut window, &[folder]);
    }
    window.press("Home");
    window.run(3);
    let both = window.harness.query_all_by_label("my-game/characters");
    let both: Vec<_> = both.map(|n| n.rect()).collect();
    assert!(both.len() >= 2 && both[0] != both[1]);
    window.picture("start-same-name");
    gone(&home);
}
