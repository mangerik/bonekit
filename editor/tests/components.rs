//! UI components in the window: the shelf on the start screen, trying one with the mouse, and putting it into a page.

mod kit;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use bonekit_core::FINISHED;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, Vec2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use kit::Window;

/// An empty folder for the characters of a person.
fn home(test: &str) -> PathBuf {
    let place = kit::own_folder(test).join("characters");
    let _ = std::fs::remove_dir_all(&place);
    std::fs::create_dir_all(&place).unwrap();
    place
}

fn gone(home: PathBuf) {
    std::fs::remove_dir_all(home.parent().unwrap()).unwrap();
}

fn there(window: &Window, name: &str) -> bool {
    window.harness.query_by_label(name).is_some()
}

fn on(window: &Window, name: &str) -> bool {
    // The menu of the window is called "Open" too.
    let yes = Some(eframe::egui::accesskit::Toggled::True);
    let mut all = window.harness.query_all_by_label(name);
    all.any(|node| node.accesskit_node().toggled() == yes)
}

fn middle(window: &Window, name: &str) -> Pos2 {
    window.harness.get_by_label(name).rect().center()
}

/// Opens this one from the shelf, as a person does it.
fn taken(name: &str, home: &std::path::Path) -> Window {
    let mut window = Window::sized(Some(home.into()), vec2(1440.0, 900.0), 2.0);
    window.press("All 19");
    window.press(&format!("Take {name}"));
    window.settle();
    // The name at the top left gives way to the bar. It once lay on the first buttons of the slider.
    let says = format!(
        "{}, UI component",
        window.harness.state().document().unwrap().name
    );
    if let Some(name) = window.harness.query_by_label(&says) {
        for button in [
            "On", "Hover", "Focus", "Press", "Click", "Position", "Light",
        ] {
            let mut all = window.harness.query_all_by_label(button);
            assert!(all.all(|b| !b.rect().intersects(name.rect())), "{button}");
        }
    }
    window
}

const DRAWING: &str = "The drawing, to try it";

/// The panel of a part has it like that of a bone, and what it writes is one line.
#[test]
fn lets_a_part_fade_by_hand() {
    let home = home("fades");
    let folder = home.join("bin");
    std::fs::create_dir_all(&folder).unwrap();
    for file in ["character.toml", "drawing.svg"] {
        let from = kit::root().join("components/bin").join(file);
        std::fs::copy(from, folder.join(file)).unwrap();
    }
    let mut window = Window::open(Some(folder));
    let old = window.text();
    window.press("Pose");
    window.press("gulp");
    window.press("bone lid");
    let line = window.harness.get_by_label("Opacity").rect();
    window.pull(line.center(), vec2(5.0, 0.0));
    window.release(line.center() + vec2(5.0, 0.0));
    window.picture("ui-fades");
    let text = window.text();
    let new: Vec<&str> = text
        .lines()
        .filter(|l| !old.lines().any(|o| o == *l))
        .collect();
    assert!(
        new.len() == 1 && new[0].starts_with("\"lid.opacity\" = [["),
        "{new:?}"
    );
    let problems = &window.harness.state().document().unwrap().problems;
    assert!(problems.is_empty(), "{problems:?}");
    window.command(Modifiers::COMMAND, Key::Z);
    assert_eq!(window.text(), old);
    gone(home);
}

#[test]
fn all_of_them_are_in_view_without_scrolling() {
    let home = home("shelf");
    let sizes = [
        ("components-start", vec2(1280.0, 800.0)),
        ("components-start-small", bonekit_editor::LEAST),
        ("components-start-large", vec2(1920.0, 1080.0)),
    ];
    for (picture, size) in sizes {
        let mut window = Window::sized(Some(home.clone()), size, 2.0);
        window.run(3);
        // The first of them at once, and all with one press.
        window.harness.get_by_label("Take loader");
        window.picture(&format!("{picture}-first"));
        window.press("All 19");
        for one in FINISHED {
            let name = format!("Take {}", one.name);
            let r = window.harness.get_by_label(&name).rect();
            assert!(r.bottom() <= size.y && r.right() <= size.x, "{}", one.name);
        }
        window.picture(picture);
        // Under the pointer it lives, and says what it is.
        let at = middle(&window, "Take switch");
        window.harness.hover_at(at);
        window.run(60);
        window.picture(&format!("{picture}-hover"));
    }
    gone(home);
}

#[test]
fn one_from_the_shelf_becomes_a_folder_and_can_be_tried() {
    let home = home("take");
    let mut window = taken("switch", &home);
    let folder = home.canonicalize().unwrap().join("switch");
    assert_eq!(window.harness.state().document().unwrap().path, folder);
    assert!(folder.join("use.html").is_file());
    window.picture("components-try-switch");
    let drawing = middle(&window, DRAWING);
    window.harness.hover_at(drawing);
    window.run(30);
    assert!(on(&window, "Hover") && !on(&window, "On") && !on(&window, "Press"));
    window.harness.drag_at(drawing);
    window.run(3);
    assert!(on(&window, "Press"));
    window.harness.drop_at(drawing);
    window.run(60);
    assert!(on(&window, "On") && !on(&window, "Press"));
    window.picture("components-try-switch-on");
    // The bar does the same, and holds what a mouse cannot.
    window.press("On");
    assert!(!on(&window, "On"));
    window.press("Dark");
    window.press("Hover");
    window.harness.hover_at(Pos2::new(5.0, 300.0));
    window.run(30);
    assert!(on(&window, "Hover"), "it is held on");
    window.picture("components-try-switch-dark");
    let line = window.for_agent();
    assert!(line.starts_with("switch, tried with the mouse"), "{line}");
    assert!(line.contains("[state.hover] on"), "{line}");
    // What it does not have is not shown.
    for name in ["Busy", "Click", "Focus", "Long press", "Position"] {
        assert!(!there(&window, name), "{name}");
    }
    // The other ways to look at it are still there, and a clip of the list leads to them.
    window.key(Key::Num3);
    assert!(there(&window, "Shown on the stage"));
    window.key(Key::Num2);
    assert!(there(&window, DRAWING));
    drop(window);
    // Untouched it is the same one again, and one that was changed is never written over.
    let window = taken("switch", &home);
    assert_eq!(window.harness.state().document().unwrap().name, "switch");
    drop(window);
    std::fs::write(folder.join("drawing.svg"), "mine").unwrap();
    let window = taken("switch", &home);
    assert_eq!(window.harness.state().document().unwrap().name, "switch2");
    drop(window);
    gone(home);
}

#[test]
fn a_slider_is_pulled_and_a_menu_opens() {
    let home = home("pull");
    let mut window = taken("slider", &home);
    let r = window.harness.get_by_label(DRAWING).rect();
    let value = |w: &Window| {
        let node = w.harness.get_by_label("Position");
        node.accesskit_node().numeric_value().unwrap()
    };
    assert!((value(&window) - 0.4).abs() < 1e-6);
    window.pull(r.center(), vec2(0.5 * r.width(), 0.0));
    window.run(20);
    assert_eq!(value(&window), 1.0);
    window.picture("components-try-slider");
    window.release(r.center());
    // And with the bar.
    let line = window.harness.get_by_label("Position").rect();
    window.pull(line.center(), vec2(-line.width(), 0.0));
    window.release(line.left_center());
    assert_eq!(value(&window), 0.0);
    drop(window);

    let mut window = taken("menu", &home);
    let at = middle(&window, DRAWING);
    for open in [true, false] {
        window.harness.hover_at(at);
        window.harness.drag_at(at);
        window.run(2);
        window.harness.drop_at(at);
        window.run(40);
        assert_eq!(on(&window, "Open"), open);
    }
    drop(window);

    // What a file answers has a button of its own.
    let mut window = taken("button", &home);
    for name in ["Click", "Comes into view", "Busy", "Focus"] {
        assert!(there(&window, name), "{name}");
    }
    window.press("Click");
    window.run(12);
    window.picture("components-try-button");
    drop(window);
    let mut window = Window::sized(Some(home.join("button")), bonekit_editor::LEAST, 2.0);
    window.run(20);
    window.picture("components-try-small");
    drop(window);
    gone(home);
}

#[test]
fn a_colour_is_changed_taken_back_and_saved() {
    let home = home("colour");
    let mut window = taken("switch", &home);
    let file = home.join("switch/drawing.svg");
    let before = std::fs::read_to_string(&file).unwrap();
    let drawing = |w: &Window| w.harness.state().document().unwrap().drawing.clone();
    window.press("On");
    window.press("Colour on");
    window.picture("components-colour");
    window.press("Take #F04A1D");
    window.settle();
    let wanted = before.replace("#0B9D6C", "#F04A1D");
    assert_eq!(drawing(&window), wanted);
    assert!(window.harness.state().document().unwrap().unsaved());
    // One pull over the field is one step, however far it goes.
    let r = window.harness.get_by_label("Hue").rect();
    window.pull(r.left_center(), vec2(0.5 * r.width(), 0.0));
    window.run(3);
    window.release(r.center());
    assert!(drawing(&window) != wanted && drawing(&window) != before);
    window.settle();
    window.picture("components-colour-changed");
    window.press("Undo");
    assert_eq!(drawing(&window), wanted);
    window.press("Undo");
    assert_eq!(drawing(&window), before);
    assert!(!window.harness.state().document().unwrap().unsaved());
    window.press("Redo");
    window.settle();
    // Another program writes the drawing meanwhile. What was chosen here stays, and so does what was drawn there.
    std::fs::write(&file, before.replace("rx=\"52\"", "rx=\"40\"")).unwrap();
    window.until(|app| app.document().unwrap().drawing.contains("rx=\"40\""));
    window.settle();
    let both = wanted.replace("rx=\"52\"", "rx=\"40\"");
    assert_eq!(drawing(&window), both);
    window.press("Save");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), both);
    window.settle();
    // What came from there is a step of its own, and the colour is the one before it.
    window.press("Undo");
    assert_eq!(drawing(&window), wanted);
    window.press("Undo");
    assert_eq!(drawing(&window), before);
    drop(window);
    gone(home);
}

/// Both panels are open, and the window is as narrow as that of a small computer.
#[test]
fn the_card_of_a_colour_covers_nothing_of_the_drawing() {
    let home = home("beside");
    let mut window = taken("switch", &home);
    let drawing = |w: &Window| w.harness.get_by_label(DRAWING).rect();
    let before = drawing(&window);
    for near in [false, true] {
        if near {
            (0..6).for_each(|_| window.press("Larger"));
        }
        window.press("Colour off");
        window.settle();
        let hue = window.harness.get_by_label("Hue").rect();
        let (seen, wide) = (drawing(&window), before.width() * 0.4);
        assert!(seen.left() > hue.right() + 20.0 && seen.right() < before.right() + 200.0);
        assert!(seen.width() > wide, "{seen:?}");
        // It can be tried meanwhile, and a press beside it ends the choice.
        window.press(DRAWING);
        window.settle();
        assert!(window.harness.query_by_label("Hue").is_some());
        if !near {
            window.picture("components-colour-beside");
        }
        window.harness.key_press(Key::Escape);
        window.settle();
        assert!(window.harness.query_by_label("Hue").is_none());
        assert_eq!(drawing(&window), before);
    }
    drop(window);
    gone(home);
}

/// Also after it was saved, closed and opened again, and as one step to undo. A page gets the colours that are seen.
#[test]
fn the_original_colours_come_back() {
    let home = home("original");
    let mut window = taken("switch", &home);
    let back = "Back to the original colours";
    let file = home.join("switch/drawing.svg");
    let before = std::fs::read_to_string(&file).unwrap();
    assert!(window.harness.query_by_label(back).is_none());
    window.press("Colour on");
    window.press("Take #635BFF");
    window.press("Colour off");
    window.press("Take #E8356D");
    window.press("Save");
    window.settle();
    window.picture("components-colour-original");
    let changed = std::fs::read_to_string(&file).unwrap();
    assert!(changed.contains("#635BFF") && changed.contains("#E8356D"));
    if cfg!(bonekit_player) {
        window.harness.state_mut().browse = Box::new(|_| {});
        window.press("Put it in a web page");
        window.run(3);
        let page = std::fs::read(home.join("switch/web/switch.bonekit")).unwrap();
        let same = bonekit_core::compile_folder(&home.join("switch"));
        assert!(page == same.ok().unwrap().bytes);
    }
    drop(window);

    let mut window = Window::sized(Some(home.join("switch")), vec2(1440.0, 900.0), 2.0);
    window.settle();
    let drawing = |w: &Window| w.harness.state().document().unwrap().drawing.clone();
    window.press(back);
    assert_eq!(drawing(&window), before);
    window.settle();
    assert!(window.harness.query_by_label(back).is_none());
    window.press("Undo");
    assert_eq!(drawing(&window), changed);
    drop(window);
    gone(home);
}

/// What a browser does with an address.
#[allow(clippy::disallowed_types)]
fn visit(address: &str) {
    use std::io::{Read, Write};
    let host = address.trim_start_matches("http://").trim_end_matches('/');
    let mut line = std::net::TcpStream::connect(host).unwrap();
    write!(line, "GET / HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
    let mut said = String::new();
    line.read_to_string(&mut said).unwrap();
    assert!(said.starts_with("HTTP/1.1 200"), "{said}");
}

/// A press, letting go and leaving may all come between two pictures, and the letting go and leaving too.
#[test]
fn a_quick_click_counts() {
    let home = home("quick");
    let mut window = taken("switch", &home);
    let at = middle(&window, DRAWING);
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let whole = vec![
        Event::PointerMoved(at),
        button(true),
        button(false),
        Event::PointerGone,
    ];
    let parts = [
        vec![vec![Event::PointerMoved(at)], whole.clone()],
        vec![whole.clone()],
        vec![
            whole[..2].to_vec(),
            vec![button(false), Event::PointerMoved(Pos2::ZERO)],
        ],
        // Without leaving it counts once.
        vec![whole[..3].to_vec()],
    ];
    for (i, pictures) in parts.into_iter().enumerate() {
        for events in pictures {
            window.harness.input_mut().events.extend(events);
            window.run(1);
        }
        window.run(3);
        assert_eq!(on(&window, "On"), i % 2 == 0, "click {i}");
        window.harness.input_mut().events.push(Event::PointerGone);
        window.run(30);
    }
    // Pressed on it and let go elsewhere is none.
    let mut away = whole[..2].to_vec();
    away.push(Event::PointerMoved(Pos2::ZERO));
    away.push(Event::PointerButton {
        pos: Pos2::ZERO,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    window.harness.input_mut().events.extend(away);
    window.run(4);
    assert!(!on(&window, "On"));
    drop(window);
    gone(home);
}

/// The stage shows the button as the page has it, with its words, and they can be typed.
#[test]
fn the_words_on_a_button_are_seen_and_typed() {
    let home = home("words");
    let mut window = taken("button", &home);
    let field = "Words on the button";
    let says = |window: &Window| window.harness.get_by_label(field).value();
    assert_eq!(says(&window).as_deref(), Some("Order again"));
    window.harness.get_by_label(field).click();
    window.run(2);
    window.command(Modifiers::COMMAND, Key::A);
    window.harness.event(Event::Text("Buy now".into()));
    window.run(2);
    window.settle();
    window.picture("components-words");
    let line = std::fs::read_to_string(home.join("button/use.html")).unwrap();
    assert!(line.contains("</bonekit-view>Buy now</button>"), "{line}");
    // One with an icon has none.
    drop(window);
    let window = taken("bell", &home);
    assert!(!there(&window, field));
    drop(window);
    gone(home);
}

/// With the player inside the program all of it is written and opened, and without it that is said.
#[test]
fn one_button_puts_it_into_a_page() {
    let home = home("page");
    let mut window = taken("switch", &home);
    let opened = Rc::new(RefCell::new(vec![]));
    let list = opened.clone();
    let browse = move |address: &str| list.borrow_mut().push(address.to_string());
    window.harness.state_mut().browse = Box::new(browse);
    window.press("Put it in a web page");
    window.run(3);
    let folder = home.canonicalize().unwrap().join("switch/web");
    if !cfg!(bonekit_player) {
        assert!(!folder.exists() && opened.borrow().is_empty());
        window
            .harness
            .get_by_label_contains("built without the player");
        return gone(home);
    }
    window.picture("components-page");
    let mut names: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|f| f.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    let all = [
        "NOTICES.txt",
        "bonekit.js",
        "bonekit.wasm",
        "drawn.css",
        "index.html",
        "switch.bonekit",
    ];
    assert_eq!(names, all);
    let bytes = std::fs::read(folder.join("switch.bonekit")).unwrap();
    let same = bonekit_core::compile_folder(&home.join("switch"));
    assert!(bytes == same.ok().unwrap().bytes);
    let page = std::fs::read_to_string(folder.join("index.html")).unwrap();
    let line = FINISHED[0].html("switch");
    assert!(page.contains(line.trim()));
    let address = opened.borrow()[0].clone();
    assert!(address.starts_with("http://127.0.0.1:"));
    // The browser of this test does nothing yet, and after a while the card says so.
    window.harness.get_by_label_contains("It opens in your");
    window.run(310);
    window
        .harness
        .get_by_label_contains("No browser has opened it");
    window.harness.get_by_label_contains(&address);
    window.picture("components-page-unseen");
    window.press("Open it again");
    assert_eq!(opened.borrow_mut().pop(), Some(address.clone()));
    window.harness.get_by_label_contains("It opens in your");
    visit(&address);
    window.run(2);
    window
        .harness
        .get_by_label_contains("It is open in your browser");
    window.harness.get_by_label("Copy the lines").click();
    window.run(1);
    let mut copied = window.copied();
    if copied.is_none() {
        window.run(1);
        copied = window.copied();
    }
    let copied = copied.expect("the lines are on the clipboard");
    assert!(copied.contains(line.trim()) && copied.contains("bonekit.js"));
    window.run(2);
    window.press("Show the folder");
    assert_eq!(opened.borrow()[1], folder.display().to_string());
    window.press("Close");
    // The page of the person stays, and the address too.
    std::fs::write(folder.join("index.html"), "mine").unwrap();
    window.press("Put it in a web page");
    let page = std::fs::read_to_string(folder.join("index.html")).unwrap();
    assert_eq!(page, "mine");
    assert_eq!(opened.borrow()[2], opened.borrow()[0]);
    window.harness.get_by_label_contains("stayed as it was");
    drop(window);
    gone(home);
}

#[test]
fn says_where_no_folder_can_be_made() {
    let home = home("refused");
    let mut window = Window::open(Some(home.clone()));
    std::fs::remove_dir_all(&home).unwrap();
    std::fs::write(&home, "a file").unwrap();
    window.press("All 19");
    window.press("Take bell");
    window.run(3);
    assert!(window.harness.state().document().is_none());
    window.harness.get_by_label_contains("cannot be made");
    drop(window);
    gone(home);
}

/// Every component on the stage, to look at.
#[test]
fn paints_each_of_them_on_the_stage() {
    let home = home("each");
    for name in ["night", "search", "progress", "loader", "button"] {
        let mut window = taken(name, &home);
        let at: Vec2 = middle(&window, DRAWING).to_vec2();
        window.harness.hover_at(at.to_pos2());
        window.run(25);
        window.picture(&format!("components-try-{name}"));
    }
    gone(home);
}
