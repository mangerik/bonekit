//! What is typed before a command counts for that command, also when the computer is so slow to paint that both come in
//! one picture.

mod kit;

use std::path::{Path, PathBuf};

use bonekit_core::Scene;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Rect, vec2};
use eframe::egui::{ViewportCommand, ViewportEvent, ViewportId, pos2};
use egui_kittest::kittest::Queryable;
use kit::{Window, own, own_folder};

const BUTTON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 156">
  <rect id="plate" x="56" y="56" width="127" height="41" fill="#5B5BFF"/>
</svg>
"##;

fn open(test: &str) -> (PathBuf, Window) {
    let folder = own_folder(&format!("order-{test}")).join("my-game/button");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("drawing.svg"), BUTTON).unwrap();
    let window = Window::open(Some(folder.clone()));
    (folder, window)
}

fn gone(folder: &Path) {
    own::remove(folder.ancestors().nth(2).unwrap()).unwrap();
}

fn saved(folder: &Path) -> String {
    std::fs::read_to_string(folder.join("drawing.svg")).unwrap()
}

fn text(window: &Window) -> String {
    window.harness.state().document().unwrap().drawing.clone()
}

fn says(drawing: &str) -> String {
    let scene = Scene::read(drawing, None).unwrap();
    let mut all = scene.elements.iter().filter_map(|e| e.words.clone());
    all.next().map(|w| w.0.text).unwrap_or_default()
}

fn letters(typed: &str) -> Vec<Event> {
    typed.chars().map(|c| Event::Text(c.into())).collect()
}

fn key(modifiers: Modifiers, key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// All of this comes in one picture. The kit alone makes a picture of its own for each.
fn at_once(window: &mut Window, typed: &str, then: Vec<Event>) {
    let events = &mut window.harness.input_mut().events;
    events.extend(letters(typed));
    events.extend(then);
    window.run(4);
    window.settle();
}

fn click(window: &Window, name: &str) -> Vec<Event> {
    let pos = window.harness.get_by_label(name).rect().center();
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    vec![Event::PointerMoved(pos), button(true), button(false)]
}

/// Words are begun on the plate, and the file has the first of them.
fn begin_words(window: &mut Window) {
    window.key(Key::T);
    let whole = Rect::from_min_size(pos2(0.0, 0.0), vec2(1440.0, 900.0));
    let at = window.harness.state().place_of_drawing([80.0, 76.0], whole);
    window.harness.hover_at(at);
    window.harness.drag_at(at);
    window.harness.drop_at(at);
    window.run(3);
    for event in letters("Click") {
        window.harness.event(event);
    }
    window.run(3);
    window.command(Modifiers::COMMAND, Key::S);
}

fn choose_plate(window: &mut Window) {
    window.press("plate");
}

fn begin_field(window: &mut Window, field: &str) {
    choose_plate(window);
    window.press(field);
    window.command(Modifiers::COMMAND, Key::A);
}

#[test]
fn letters_before_a_save_are_saved() {
    let (folder, mut window) = open("save");
    begin_words(&mut window);
    assert_eq!(says(&saved(&folder)), "Click");
    at_once(&mut window, " me", vec![key(Modifiers::COMMAND, Key::S)]);
    assert_eq!(says(&saved(&folder)), "Click me");
    assert!(!window.harness.state().document().unwrap().unsaved());
    // Whoever goes on typing at once still types the same words.
    let mut then = vec![key(Modifiers::COMMAND, Key::S)];
    then.extend(letters("w"));
    at_once(&mut window, " no", then);
    assert_eq!(says(&saved(&folder)), "Click me no");
    assert_eq!(says(&text(&window)), "Click me now");
    // What a command does inside of the field counts as well.
    let then = vec![
        key(Modifiers::COMMAND, Key::A),
        key(Modifiers::COMMAND, Key::Backspace),
        key(Modifiers::COMMAND, Key::S),
    ];
    at_once(&mut window, "", then);
    assert_eq!(says(&saved(&folder)), "");
    gone(&folder);
}

#[test]
fn letters_before_esc_are_written() {
    let (folder, mut window) = open("esc");
    begin_words(&mut window);
    at_once(&mut window, " me", vec![key(Modifiers::NONE, Key::Escape)]);
    assert_eq!(says(&text(&window)), "Click me");
    gone(&folder);
}

#[test]
fn letters_before_undo_and_redo_are_steps() {
    let (folder, mut window) = open("undo");
    begin_words(&mut window);
    let redo = key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    let undo = key(Modifiers::COMMAND, Key::Z);
    at_once(&mut window, " me", vec![undo]);
    assert_ne!(says(&text(&window)), "Click me");
    at_once(&mut window, "", vec![redo]);
    assert_eq!(says(&text(&window)), "Click me");
    gone(&folder);
}

#[test]
fn letters_before_the_tab_changes_are_written() {
    let (folder, mut window) = open("tab");
    for (typed, then) in [
        (" m", vec![key(Modifiers::COMMAND, Key::Num1)]),
        ("e", click(&window, "Home")),
    ] {
        match typed {
            " m" => begin_words(&mut window),
            _ => {
                // The caret stands after the words again.
                window.press("What the words say");
                window.key(Key::End);
            }
        }
        let before = says(&text(&window));
        at_once(&mut window, typed, then);
        assert!(window.harness.state().document().is_none(), "another tab");
        window.command(Modifiers::COMMAND, Key::Num2);
        assert_eq!(says(&text(&window)), before + typed);
        window.command(Modifiers::COMMAND, Key::S);
    }
    gone(&folder);
}

#[test]
fn letters_before_a_tab_is_closed_make_it_ask() {
    let (folder, mut window) = open("close-tab");
    begin_words(&mut window);
    at_once(&mut window, " me", vec![key(Modifiers::COMMAND, Key::W)]);
    window.press("Go back");
    assert_eq!(says(&text(&window)), "Click me");
    gone(&folder);
}

fn close(window: &mut Window) -> Vec<ViewportCommand> {
    let input = window.harness.input_mut();
    let root = input.viewports.entry(ViewportId::ROOT).or_default();
    root.events.push(ViewportEvent::Close);
    window.run(1);
    let output = &window.harness.output().viewport_output[&ViewportId::ROOT];
    output.commands.clone()
}

/// As the window library does it: who does not say no is closed, and who asks for it hears it again.
fn close_with(window: &mut Window, typed: &str) {
    window.harness.input_mut().events.extend(letters(typed));
    for _ in 0..3 {
        let told = close(window);
        assert!(told.contains(&ViewportCommand::CancelClose), "it is closed");
        if !told.contains(&ViewportCommand::Close) {
            break;
        }
    }
    window.run(3);
    window.press("Go back");
}

#[test]
fn letters_before_the_window_is_closed_make_it_ask() {
    let (folder, mut window) = open("close-window");
    begin_words(&mut window);
    close_with(&mut window, " me");
    assert_eq!(says(&text(&window)), "Click me");
    window.command(Modifiers::COMMAND, Key::S);
    assert!(!close(&mut window).contains(&ViewportCommand::CancelClose));
    gone(&folder);
}

#[test]
fn letters_before_a_wish_belong_to_it() {
    let (folder, mut window) = open("wish");
    begin_words(&mut window);
    let then = click(&window, "Make it move");
    at_once(&mut window, " me", then);
    assert_eq!(says(&text(&window)), "Click me");
    gone(&folder);
}

#[test]
fn a_number_before_a_command_counts() {
    let (folder, mut window) = open("number");
    begin_field(&mut window, "Width");
    at_once(&mut window, "90", vec![key(Modifiers::COMMAND, Key::S)]);
    assert!(
        saved(&folder).contains(r#"width="90""#),
        "{}",
        saved(&folder)
    );
    window.command(Modifiers::COMMAND, Key::A);
    at_once(&mut window, "80", vec![key(Modifiers::COMMAND, Key::W)]);
    window.press("Go back");
    assert!(text(&window).contains(r#"width="80""#));
    gone(&folder);
}

#[test]
fn a_name_before_a_command_counts() {
    let (folder, mut window) = open("name");
    let at = window.harness.get_by_label("plate").rect().center();
    for _ in 0..2 {
        window.harness.drag_at(at);
        window.harness.drop_at(at);
    }
    window.run(3);
    window.command(Modifiers::COMMAND, Key::A);
    at_once(&mut window, "lid", vec![key(Modifiers::COMMAND, Key::W)]);
    window.press("Go back");
    assert!(text(&window).contains(r#"id="lid""#));
    gone(&folder);
}

/// The button is there as soon as something is not saved, and it is pressed while somebody still types.
#[test]
fn letters_before_the_button_that_saves_are_saved() {
    let (folder, mut window) = open("button");
    begin_words(&mut window);
    for field in ["on the stage", "in the panel"] {
        if field == "in the panel" {
            window.press("What the words say");
            window.key(Key::End);
        }
        at_once(&mut window, ".", vec![]);
        let before = says(&text(&window));
        let then = click(&window, "Save");
        at_once(&mut window, " me", then);
        assert_eq!(says(&saved(&folder)), before + " me", "{field}");
    }
    gone(&folder);
}

#[test]
fn letters_in_the_panel_before_a_save_are_saved() {
    let (folder, mut window) = open("panel");
    begin_words(&mut window);
    window.press("What the words say");
    window.command(Modifiers::COMMAND, Key::A);
    for typed in ["Buy", " now", " or never"] {
        let before = match typed {
            "Buy" => String::new(),
            _ => says(&saved(&folder)),
        };
        at_once(&mut window, typed, vec![key(Modifiers::COMMAND, Key::S)]);
        assert_eq!(says(&saved(&folder)), before + typed);
    }
    gone(&folder);
}

/// Three digits may become six, so the field waits with them until somebody leaves it. A command does leave it.
#[test]
fn a_short_colour_before_a_command_counts() {
    let (folder, mut window) = open("colour");
    let red = |drawing: &str| drawing.to_uppercase().contains("#FF0000");
    begin_field(&mut window, "Fill as text");
    // This time in pictures of their own, because no picture has to be slow for it.
    window.harness.event(Event::Text("#F00".into()));
    window.run(3);
    assert!(!red(&text(&window)));
    window.command(Modifiers::COMMAND, Key::S);
    assert!(red(&saved(&folder)), "{}", saved(&folder));

    let blue = |drawing: &str| drawing.to_uppercase().contains("#0000FF");
    begin_field(&mut window, "Fill as text");
    at_once(&mut window, "#00F", vec![key(Modifiers::COMMAND, Key::W)]);
    window.press("Go back");
    assert!(blue(&text(&window)));
    window.command(Modifiers::COMMAND, Key::S);

    begin_field(&mut window, "Fill as text");
    close_with(&mut window, "#F00");
    assert!(red(&text(&window)));

    begin_field(&mut window, "Fill as text");
    let then = click(&window, "Home");
    at_once(&mut window, "#00F", then);
    window.command(Modifiers::COMMAND, Key::Num2);
    assert!(blue(&text(&window)));

    // What works inside of the field does not leave it.
    begin_field(&mut window, "Fill as text");
    let mut then = vec![key(Modifiers::COMMAND, Key::A)];
    then.extend(letters("#123456"));
    at_once(&mut window, "#F00", then);
    assert!(text(&window).contains("#123456"));
    gone(&folder);
}
