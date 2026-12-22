//! Controls that did nothing, or something else than they say, used as a person uses them: one key after the other, and
//! the button of the mouse down in one frame and up in a later one.

mod kit;

use std::path::{Path, PathBuf};

use eframe::egui::accesskit::Toggled;
use eframe::egui::{Event, Key, Modifiers, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use kit::{Window, copy_of, drop_files, root};

/// Presses each letter by itself. The character is compiled in between, as it is while a person types.
fn type_slowly(window: &mut Window, text: &str) {
    for letter in text.chars() {
        window.harness.event(Event::Text(letter.into()));
        window.run(1);
        window.settle();
    }
}

fn says(window: &Window, part: &str) -> bool {
    let mut found = window.harness.query_all_by_label_contains(part);
    found.next().is_some()
}

/// Down and up again, a few frames apart.
fn click_slowly(window: &mut Window, name: &str) {
    let at = window.harness.get_by_label_contains(name).rect().center();
    window.harness.hover_at(at);
    window.run(2);
    window.harness.drag_at(at);
    window.run(4);
    window.harness.drop_at(at);
    window.run(3);
}

fn hover(window: &mut Window, name: &str) {
    let at = window.harness.get_by_label(name).rect().center();
    // After a press the pointer has to move before anything is said about what is below it.
    window.harness.hover_at(at + vec2(0.0, 300.0));
    window.run(3);
    window.harness.hover_at(at);
    // It appears after a moment.
    window.run(60);
}

/// What stands in a section of character.toml.
fn value(text: &str, section: &str, name: &str) -> String {
    let part = text.split(&format!("[{section}]\n")).nth(1).unwrap();
    let mut lines = part.lines().take_while(|l| !l.starts_with('['));
    let line = lines.find_map(|l| l.strip_prefix(&format!("{name} = ")));
    line.unwrap_or_else(|| panic!("no {name} in [{section}]"))
        .into()
}

fn gone(folder: &Path) {
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

/// A character that is built into a game, and its file there.
fn in_a_game(id: &str, test: &str) -> (Window, PathBuf, PathBuf) {
    build_into_a_game(copy_of(id, test))
}

fn build_into_a_game(folder: PathBuf) -> (Window, PathBuf, PathBuf) {
    let game = folder.parent().unwrap().join("game");
    std::fs::create_dir_all(&game).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    window.harness.state_mut().set_game(Some(game.clone()));
    window.settle();
    let name = folder.file_name().unwrap().to_string_lossy();
    let file = game.join(format!("{name}.bonekit"));
    (window, folder, file)
}

/// Moves a joint by one.
fn change(window: &mut Window) {
    window.press("Joints");
    window.press("head");
    window.key(Key::ArrowLeft);
    window.settle();
}

#[test]
fn a_number_typed_key_by_key_is_the_number() {
    let folder = copy_of("kirana", "typed");
    let mut window = Window::open(Some(folder.clone()));
    let before = window.text();
    window.press("Pose");
    window.press("attack");
    for typed in ["1.2", "12", "6.5", "0.75"] {
        window.press("Length");
        type_slowly(&mut window, typed);
        window.key(Key::Enter);
        window.settle();
        let is = value(&window.text(), "attack", "length");
        assert_eq!(is.parse::<f64>().unwrap(), typed.parse::<f64>().unwrap());
    }
    // One undo for each number, not for each key.
    for _ in 0..4 {
        window.command(Modifiers::COMMAND, Key::Z);
    }
    assert_eq!(window.text(), before);
    // With everything in it, from where it began and not from what "0" made of it.
    window.press("With all keys");
    type_slowly(&mut window, "0.7");
    window.key(Key::Enter);
    window.settle();
    let text = window.text();
    assert_eq!(value(&text, "attack", "length"), "0.7");
    assert_eq!(value(&text, "attack", "active"), "[0.226, 0.361]");
    window.command(Modifiers::COMMAND, Key::Z);
    assert_eq!(window.text(), before);
    // Pressing something else counts as much as the Enter key.
    window.press("Length");
    type_slowly(&mut window, "1.35");
    window.press("walk");
    window.settle();
    assert_eq!(value(&window.text(), "attack", "length"), "1.35");
    // The steps of a walk, where the 0 that a number begins with is a mistake for a moment.
    for (name, line, typed) in [
        ("Stride", "stride", "215.5"),
        ("Seconds", "cycle", "0.85"),
        ("On the ground", "duty", "0.55"),
    ] {
        window.press(name);
        type_slowly(&mut window, typed);
        window.key(Key::Enter);
        window.settle();
        assert_eq!(value(&window.text(), "walk", line), typed, "{name}");
    }
    gone(&folder);
}

#[test]
fn the_second_of_a_key_can_be_typed() {
    let folder = copy_of("kirana", "typed-time");
    let mut window = Window::open(Some(folder.clone()));
    window.press("Pose");
    window.press("attack");
    window.press("bone an_u");
    window.harness.state_mut().seek(0.25);
    window.settle();
    assert!(window.text().contains("[0.25, -72.0, 0.5]"));
    window.press("Time");
    type_slowly(&mut window, "0.28");
    window.key(Key::Enter);
    window.settle();
    assert!(window.text().contains("[0.28, -72.0, 0.5]"));
    // The moment in view goes with it.
    assert!((window.playing().1 - 0.28).abs() < 1e-6);
    gone(&folder);
}

#[test]
fn build_builds_each_time_and_only_the_settings_stop_it() {
    let (mut window, folder, file) = in_a_game("_template", "build");
    let same = || bonekit_core::compile_folder(&folder).ok().unwrap().bytes;
    window.picture("fixed-2-build-on");
    change(&mut window);
    std::fs::remove_file(&file).unwrap();
    window.press("Build for the game");
    window.settle();
    window.picture("fixed-2-build-again");
    let document = window.harness.state().document().unwrap();
    assert!(document.game.is_some(), "it still builds");
    assert!(!document.unsaved(), "it saves first");
    assert!(std::fs::read(&file).unwrap() == same());
    // Also when nothing is to be saved.
    std::fs::remove_file(&file).unwrap();
    window.press("Build for the game");
    window.settle();
    assert!(file.is_file());
    hover(&mut window, "Build for the game");
    window.picture("fixed-2-build-tooltip");
    assert!(says(&window, "Settings, Files"), "it says where to stop it");
    assert!(says(&window, "is in the game"));
    // Switched off, the bar no longer says so.
    window.command(Modifiers::COMMAND, Key::Comma);
    window.press("Files");
    let name = folder.parent().unwrap().file_name().unwrap();
    window.press(&format!("Stop building {}/_template", name.display()));
    window.key(Key::Escape);
    window.settle();
    window.picture("fixed-2-build-stopped");
    assert!(!says(&window, "is in the game"));
    gone(&folder);
}

#[test]
fn what_goes_along_can_be_left_out_while_the_character_plays() {
    let mut window = Window::open(Some(root().join("characters/kirana")));
    let (_, before) = window.playing();
    window.run(5);
    assert!(window.playing().1 > before, "it plays");
    click_slowly(&mut window, "Goes along: ");
    assert!(says(&window, "Stays here: "));
    click_slowly(&mut window, "Stays here: ");
    assert!(says(&window, "Goes along: "));
}

#[test]
fn a_folder_that_was_opened_stays_in_the_list() {
    let place = kit::own_folder("folders").canonicalize();
    let place = place.unwrap_or_else(|_| {
        let place = kit::own_folder("folders");
        std::fs::create_dir_all(&place).unwrap();
        place.canonicalize().unwrap()
    });
    let all = ["one", "two"].map(|n| place.join(n).join("mine"));
    all.iter().for_each(|f| std::fs::create_dir_all(f).unwrap());
    let mut window = Window::open(Some(all[0].clone()));
    drop_files(&mut window, &[&all[1]]);
    window.settle();
    let listed = |w: &Window, name: &str| w.harness.query_by_label(name).is_some();
    assert!(listed(&window, "one/mine") && listed(&window, "two/mine"));
    // Nothing in them was opened, and the next start still knows both.
    drop(window);
    let mut window = Window::open(None);
    assert!(listed(&window, "one/mine") && listed(&window, "two/mine"));
    // Only taking it out of the list does that.
    window.press("Settings");
    window.press("Files");
    window.press("Remove one/mine from the list");
    drop(window);
    let window = Window::open(None);
    assert!(!listed(&window, "one/mine") && listed(&window, "two/mine"));
    std::fs::remove_dir_all(place).unwrap();
}

#[test]
fn a_step_back_is_not_what_was_saved() {
    let (mut window, folder, _) = in_a_game("_template", "undo");
    change(&mut window);
    window.command(Modifiers::COMMAND, Key::S);
    assert!(says(&window, "is in the game"));
    window.command(Modifiers::COMMAND, Key::Z);
    window.picture("fixed-5-undo");
    assert!(!says(&window, "is in the game"));
    window.command(Modifiers::COMMAND, Key::S);
    assert!(says(&window, "is in the game"));
    window.command(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    assert!(!says(&window, "is in the game"));
    gone(&folder);
}

#[test]
fn hints_can_be_read_after_a_build() {
    // Under another name than the example it is a copy, which is worth a hint.
    let copy = copy_of("kirana", "hint");
    let other = copy.with_file_name("ayu");
    std::fs::rename(copy, &other).unwrap();
    let (mut window, folder, _) = build_into_a_game(other);
    window.until(|app| app.document().unwrap().hints.is_some());
    window.picture("fixed-6-hints");
    assert!(says(&window, "is in the game"));
    let hint = window.harness.state().document().unwrap().hints.clone();
    let hint = hint.unwrap().remove(0);
    click_slowly(&mut window, "1 hint");
    window.picture("fixed-6-hints-open");
    window.harness.get_by_label(&hint);
    gone(&folder);
}

#[test]
fn an_icon_that_is_off_says_its_name_and_why() {
    let mut window = Window::open(Some(root().join("characters/kirana")));
    hover(&mut window, "Hit area");
    window.picture("fixed-10-hit-area");
    for (name, why) in [
        ("Hit area", "This move hits nothing"),
        ("Undo", "Nothing was changed yet"),
        ("Redo", "Nothing was taken back"),
        (
            "On the move",
            "Only for a move that plays once, on the ground",
        ),
        ("New chat", "Nothing was said in this one yet"),
        (
            "Earlier conversations",
            "There is none about this character",
        ),
    ] {
        hover(&mut window, name);
        assert!(says(&window, why), "{name}");
    }
    window.press("Shown on the stage");
    window.press("Sky and grass");
    for name in ["Grid", "Ground", "Rulers"] {
        hover(&mut window, name);
        assert!(says(&window, "Not with sky and grass"), "{name}");
    }
    window.picture("fixed-10-rulers");
    window.press("Sky and grass");
    hover(&mut window, "Moment before");
    assert!(says(&window, "Only while you pose"));
}

#[test]
fn a_narrow_window_has_a_way_to_the_numbers() {
    let folder = root().join("characters/kirana");
    let mut window = Window::sized(Some(folder), vec2(1100.0, 760.0), 1.0);
    let alone = kit::settings_alone();
    assert!(
        !says(&window, "Show the numbers"),
        "nothing has numbers yet"
    );
    window.press("Joints");
    window.press("head");
    window.run(20);
    window.picture("fixed-11-numbers-away");
    assert!(window.harness.query_by_label("Across").is_none());
    window.press("Show the numbers");
    window.run(20);
    window.picture("fixed-11-numbers-shown");
    window.harness.get_by_label("Across");
    assert!(!says(&window, "Show the numbers"));
    // The chat comes back as before.
    window.press("Show the agent");
    window.run(3);
    window.harness.get_by_label("Show the numbers");
    std::fs::remove_file(kit::settings().join("dock.txt")).unwrap();
    drop(alone);
}

#[test]
fn the_end_of_a_clip_stops_at_its_last_key() {
    let folder = copy_of("kirana", "end");
    let mut window = Window::open(Some(folder.clone()));
    window.press("Pose");
    window.press("attack");
    window.run(3);
    let end = window.harness.get_by_label("End of the clip").rect();
    window.pull(end.center(), vec2(-90.0, 0.0));
    window.release(end.center() - vec2(90.0, 0.0));
    window.picture("fixed-12-end");
    assert_eq!(value(&window.text(), "attack", "length"), "0.62");
    gone(&folder);
}

#[test]
fn the_size_in_use_is_marked() {
    let mut window = Window::open(Some(root().join("characters/kirana")));
    let alone = kit::settings_alone();
    window.command(Modifiers::COMMAND, Key::Plus);
    window.command(Modifiers::COMMAND, Key::Plus);
    window.command(Modifiers::COMMAND, Key::Comma);
    window.press("Editor");
    window.picture("fixed-13-size");
    let chosen = window.harness.get_by_label("120%");
    assert_eq!(chosen.accesskit_node().toggled(), Some(Toggled::True));
    window.press("100%");
    assert!(window.harness.query_by_label("120%").is_none());
    std::fs::remove_file(kit::settings().join("size.txt")).unwrap();
    drop(alone);
}

#[test]
fn what_is_missing_is_said() {
    let folder = copy_of("_template", "missing");
    let mut window = Window::open(Some(folder.clone()));
    window.press("New clip");
    window.press("Make it");
    window.picture("fixed-9-new-clip");
    window.harness.get_by_label_contains("Type a name first");
    window.press("Go back");
    // A program of one's own, and a message.
    window.press("Agent: No agent");
    window.press("Choose a program");
    window.press("Use it");
    window.picture("fixed-9-program");
    window.harness.get_by_label_contains("Type the line first");
    window.press("Go back");
    window.press("Send");
    window.picture("fixed-9-send");
    let trouble = window.harness.state().chat_trouble();
    assert_eq!(trouble.as_deref(), Some("Write a message first"));
    // The field has the keyboard, and the first letter is enough.
    type_slowly(&mut window, "x");
    assert_eq!(window.harness.state().chat_trouble(), None);
    gone(&folder);
}

#[test]
fn the_keys_of_everywhere_work_over_the_settings() {
    let place = copy_of("kirana", "everywhere");
    let folder = place.parent().unwrap().canonicalize().unwrap();
    let mut window = Window::open(Some(root().join("characters/kirana")));
    let answer = folder.clone();
    window.harness.state_mut().dialog = Box::new(move || Some(answer.clone()));
    let open = |w: &Window| w.harness.query_by_label("Shortcuts").is_some();
    window.command(Modifiers::COMMAND, Key::Comma);
    assert!(open(&window));
    window.press("Shortcuts");
    window.picture("fixed-8-shortcuts");
    window.command(Modifiers::COMMAND, Key::Comma);
    assert!(!open(&window), "the same key ends them");
    window.command(Modifiers::COMMAND, Key::Comma);
    window.command(Modifiers::COMMAND, Key::O);
    assert!(!open(&window), "the folder is in view");
    assert!(window.harness.state().document().is_none());
    window.harness.get_by_label("Open kirana");
    gone(&place);
}
