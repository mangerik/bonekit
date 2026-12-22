//! Several characters open at once, each in its own tab. The agents are the stand-in, `examples/stand_in.rs`.

mod kit;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui::{Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, Pos2, TouchPhase};
use eframe::egui::{ViewportCommand, ViewportEvent, ViewportId, pos2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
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
    let mut window = Window::open(Some(home.into()));
    let places = programs(home, &["claude-agent-acp", "bonekit"]);
    window.harness.state_mut().look_for_agents_in(places);
    for id in ids {
        drop_files(&mut window, &[&home.join(id)]);
    }
    window.settle();
    window.harness.state_mut().told_about_agent();
    window
}

fn gone(home: &Path) {
    // An agent that still ends may hold its folder on Windows.
    let _ = std::fs::remove_dir_all(home.parent().unwrap());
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

fn tell(window: &mut Window, text: &str) {
    let field = "Say what should change";
    window.harness.get_by_label(field).click();
    window.run(2);
    window.harness.event(Event::Text(text.into()));
    window.run(2);
    window.key(Key::Enter);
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
fn a_save_that_cannot_be_done_keeps_the_window() {
    let home = home("tabs-clash", &["kirana", "oren"]);
    let mut window = open(&home, &["kirana", "oren"]);
    window.press("kirana");
    change(&mut window);
    let mine = window.text();
    window.press("oren");
    ask_to_close_the_window(&mut window);
    // Another program writes while the question stands there.
    let other = data(&home.join("kirana")).replace("size = ", "size  = ");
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
    window.key(Key::Num3);
    assert!(window.for_agent().contains("] at "));
    window.command(Modifiers::COMMAND, Key::W);
    assert_eq!(name(&window).unwrap(), "jalak");
    window.command(Modifiers::COMMAND, Key::W);
    assert_eq!(name(&window).unwrap(), "kirana");
    window.command(Modifiers::COMMAND, Key::W);
    assert_eq!(name(&window), None);
    gone(&home);
}

#[test]
fn opens_again_what_was_open() {
    let home = home("tabs-again", &["kirana", "oren", "jalak"]);
    let mut window = open(&home, &["kirana", "oren", "jalak"]);
    let remember = |w: &mut Window| {
        let ctx = w.harness.ctx.clone();
        w.harness.state_mut().remember_tabs(&ctx);
        w.settle();
    };
    remember(&mut window);
    window.press("oren");
    drop(window);
    std::fs::remove_dir_all(home.join("jalak")).unwrap();
    let mut window = Window::open(None);
    remember(&mut window);
    assert_eq!(window.harness.state().open_characters(), ["kirana", "oren"]);
    assert_eq!(name(&window).unwrap(), "oren");
    // One that is asked for by name stays in view.
    let mut window = Window::open(Some(home.join("kirana")));
    remember(&mut window);
    assert_eq!(window.harness.state().open_characters(), ["kirana", "oren"]);
    assert_eq!(name(&window).unwrap(), "kirana");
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
        let [home, plus] = ["Home", "Open or make another character"]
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
    let [tab, plus] = [&long[5][..], "Open or make another character"]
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
