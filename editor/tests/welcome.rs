//! The welcome of the first start, used the way a person uses it. The agents in it are the stand-in.

mod kit;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use eframe::egui::accesskit::Toggled;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Vec2, pos2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use kit::own;
use kit::{Window, copy_of, programs, settings};

const SIZE: Vec2 = vec2(1440.0, 900.0);
/// The least that the window can be.
const NARROW: Vec2 = vec2(960.0, 600.0);

/// These tests share what is remembered, so they run one after the other.
static ALONE: Mutex<()> = Mutex::new(());

/// As on a computer on which the editor was never started, and with this word about motion.
fn never_started(motion: &str) -> MutexGuard<'static, ()> {
    let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    for name in [
        "welcome", "version", "recent", "folder", "backdrop", "size", "chat",
    ] {
        let _ = std::fs::remove_file(settings().join(format!("{name}.txt")));
    }
    std::fs::create_dir_all(settings()).unwrap();
    std::fs::write(settings().join("motion.txt"), motion).unwrap();
    alone
}

fn first_start() -> Window {
    first_start_in(SIZE)
}

fn first_start_in(size: Vec2) -> Window {
    let window = Window::started(None, size, 1.0);
    assert_eq!(step(&window), Some(1), "the welcome is there");
    window
}

fn step(window: &Window) -> Option<usize> {
    window.harness.state().welcome_step()
}

fn there(window: &Window, name: &str) -> bool {
    window.harness.query_by_label(name).is_some()
}

/// A folder of its own for the characters that a test makes.
fn home(test: &str) -> PathBuf {
    let folder = format!("bonekit-welcome-{}-{test}", std::process::id());
    let folder = std::env::temp_dir().join(folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder.canonicalize().unwrap().join("home")
}

fn remove(home: &Path) {
    own::remove(home.parent().unwrap()).unwrap();
}

#[test]
fn comes_at_the_first_start_only() {
    let _alone = never_started("less");
    let window = first_start();
    assert!(there(&window, "Welcome to Bonekit"));
    // Closed in the middle of it, the next start is not the first one.
    drop(window);
    let window = Window::started(None, SIZE, 1.0);
    assert_eq!(step(&window), None);
    assert!(there(&window, "Open a folder"));
}

#[test]
fn stays_away_from_who_opens_a_character_or_has_opened_one() {
    let _alone = never_started("less");
    let folder = copy_of("kirana", "welcome-path");
    let window = Window::started(Some(folder.clone()), SIZE, 1.0);
    assert_eq!(step(&window), None);
    drop(window);
    // From before there was a welcome.
    assert!(!settings().join("welcome.txt").exists());
    let window = Window::started(None, SIZE, 1.0);
    assert_eq!(step(&window), None);
    own::remove(folder.parent().unwrap()).unwrap();
}

#[test]
fn can_be_skipped_at_every_step() {
    for steps in 0..5 {
        for (size, escape) in [(SIZE, true), (SIZE, false), (NARROW, false)] {
            let _alone = never_started("less");
            let mut window = first_start_in(size);
            for _ in 0..steps {
                match step(&window) {
                    Some(4) => window.press("Kirana"),
                    _ => window.key(Key::Enter),
                }
            }
            assert_eq!(step(&window), Some(steps + 1));
            match escape {
                true => window.key(Key::Escape),
                false => window.press("Skip for now"),
            }
            assert_eq!(step(&window), None);
            // What is below it works, and nothing was opened or written.
            window.settle();
            assert!(window.harness.state().document().is_none());
            assert!(there(&window, "Open a folder"));
            window.press("Settings");
            assert!(there(&window, "Agents"));
        }
    }
}

/// Without a graphics card a picture can take longer than a second. A click that begins before it and ends after it is still
/// one, and so is a click after which the pointer is somewhere else before the next picture.
#[test]
fn a_click_counts_on_a_slow_computer() {
    let slow = 1.5;
    for away in [None, Some(pos2(20.0, 300.0))] {
        for pictures in [1, 2] {
            let _alone = never_started("less");
            let mut window = first_start();
            let at = window.harness.get_by_label("Skip for now").rect().center();
            window.harness.hover_at(at);
            window.run(1);
            let button = |pressed| Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            window.harness.input_mut().events.push(button(true));
            if pictures == 2 {
                window.run(1);
                let now = window.harness.ctx.input(|i| i.time);
                window.harness.input_mut().time = Some(now + slow);
            }
            let events = &mut window.harness.input_mut().events;
            events.push(button(false));
            events.extend(away.map(Event::PointerMoved));
            window.run(3);
            assert_eq!(step(&window), None, "{pictures} pictures, {away:?}");
        }
    }
}

/// Somebody new has the program alone, no folder and no agent. Whoever skips the welcome lands on the UI components, and
/// takes one without choosing a folder first.
#[test]
fn skipped_it_leads_to_the_components_and_one_is_taken_without_a_folder() {
    let _alone = never_started("full");
    let _ = std::fs::remove_file(settings().join("folders.txt"));
    let home = home("components");
    let size = vec2(1280.0, 800.0);
    let mut window = Window::started(None, size, 2.0);
    assert_eq!(step(&window), Some(1));
    // In place of the folder Bonekit of the person, which is not there yet either.
    window.harness.state_mut().set_home(home.clone());
    window.press("Skip for now");
    window.settle();
    assert!(step(&window).is_none() && !home.exists());
    window.press("All 19");
    for one in bonekit_core::FINISHED {
        let name = format!("Take {}", one.name);
        let r = window.harness.get_by_label(&name).rect();
        assert!(r.bottom() <= size.y && r.right() <= size.x, "{name}");
    }
    window.picture("components-first-start");
    let heart = window.harness.get_by_label("Take heart").rect().center();
    window.harness.hover_at(heart);
    window.run(60);
    window.harness.get_by_label_contains("yours goes into");
    window.picture("components-first-start-hover");
    window.press("Take heart");
    window.settle();
    let folder = home.canonicalize().unwrap().join("heart");
    assert_eq!(window.harness.state().document().unwrap().path, folder);
    assert!(there(&window, "The drawing, to try it"));
    window.picture("components-first-start-taken");
    drop(window);
    remove(&home);
}

/// Goes there with Tab, as somebody without a mouse does.
fn tab_to(window: &mut Window, name: &str) {
    for _ in 0..120 {
        window.key(Key::Tab);
        let on = |w: &Window| {
            let mut all = w.harness.query_all_by_label(name);
            all.any(|n| n.is_focused())
        };
        if on(window) {
            return;
        }
    }
    panic!("Tab does not lead to {name}");
}

#[test]
fn leads_past_the_gallery_with_the_keys_and_with_less_motion() {
    let _alone = never_started("less");
    let _ = std::fs::remove_file(settings().join("folders.txt"));
    let home = home("gallery");
    let mut window = first_start();
    window.harness.state_mut().set_home(home.clone());
    let ctx = window.harness.ctx.clone();
    // Nothing is asked of this program, so it need not be there.
    let program = home.join("bonekit-ai");
    window
        .harness
        .state_mut()
        .show_gallery(program.clone(), program, &ctx);
    window.press("Skip for now");
    window.settle();
    window.picture("gallery-after-the-welcome");
    tab_to(&mut window, "Kirana, By Bonekit");
    window.key(Key::Enter);
    window.settle();
    window.run(10);
    let before = window.harness.render().unwrap();
    window.run(60);
    assert!(
        before == window.harness.render().unwrap(),
        "it stands still"
    );
    tab_to(&mut window, "Open in Bonekit");
    window.key(Key::Enter);
    window.until(|app| app.document().is_some());
    assert!(home.join("kirana/drawing.svg").is_file());
    drop(window);
    remove(&home);
}

#[test]
fn goes_on_and_back_with_the_keys_and_opens_a_copy_of_an_example() {
    let _alone = never_started("less");
    let home = home("keys");
    let mut window = first_start();
    window.harness.state_mut().set_home(home.clone());
    window.key(Key::ArrowLeft);
    assert_eq!(step(&window), Some(1), "there is nothing before it");
    window.key(Key::Enter);
    window.key(Key::ArrowRight);
    assert_eq!(step(&window), Some(3));
    window.key(Key::ArrowLeft);
    assert_eq!(step(&window), Some(2));
    window.key(Key::Enter);
    window.key(Key::Enter);
    assert_eq!(step(&window), Some(4));
    // The first example has the keyboard, and the next one is a Tab away.
    window.key(Key::Tab);
    window.key(Key::Enter);
    assert_eq!(step(&window), Some(5));
    assert!(there(&window, "Open Kirana"));
    assert!(!home.exists(), "nothing is written before the end");
    window.key(Key::Enter);
    assert_eq!(step(&window), None);
    window.settle();
    let document = window.harness.state().document().unwrap();
    assert!(document.problems.is_empty());
    assert_eq!(document.path, home.join("kirana"));
    remove(&home);
}

#[test]
fn leads_to_the_words_for_a_character_of_ones_own() {
    for (tile, button) in [
        ("Your own character", "Describe your character"),
        ("A mascot", "Describe your mascot"),
    ] {
        let _alone = never_started("less");
        let home = home("own");
        let mut window = first_start();
        window.harness.state_mut().set_home(home.clone());
        let place = programs(&home, &["claude-agent-acp", "bonekit"]);
        window.harness.state_mut().look_for_agents_in(place);
        for _ in 0..3 {
            window.key(Key::Enter);
        }
        window.press(tile);
        window.press(button);
        assert_eq!(step(&window), None);
        window.settle();
        assert!(window.harness.state().document().is_none());
        let focused = window.harness.ctx.memory(|m| m.focused());
        assert!(focused.is_some(), "the field waits for words");
        window.picture(&format!("welcome-to-{}", &tile[..1]));
        remove(&home);
    }
}

#[test]
fn leads_to_the_agents_when_there_is_nobody_who_draws() {
    for tile in ["Your own character", "A mascot"] {
        let _alone = never_started("less");
        let home = home("nobody");
        let mut window = first_start();
        window.harness.state_mut().set_home(home.clone());
        for _ in 0..3 {
            window.key(Key::Enter);
        }
        window.press(tile);
        window.picture("fixed-7-welcome");
        window.press("Connect an agent");
        window.settle();
        window.picture("fixed-7-after");
        assert_eq!(step(&window), None);
        assert!(there(&window, "Shortcuts"), "the settings, at the agents");
        assert!(there(&window, "Choose a program"));
        // Once there is one, the way back leads to the field, which waits for words.
        let place = programs(&home, &["claude-agent-acp", "bonekit"]);
        window.harness.state_mut().look_for_agents_in(place);
        window.run(3);
        window.press("Start screen");
        window.settle();
        let focused = window.harness.ctx.memory(|m| m.focused());
        assert!(focused.is_some(), "{tile}");
        remove(&home);
    }
}

/// The whole way of a new person: the welcome, a blank canvas, two shapes, "Make it move", and into a page. The stand-in
/// writes what an agent would.
#[test]
fn goes_from_the_blank_canvas_to_a_page_of_ones_own() {
    let _alone = never_started("less");
    let home = home("whole-way");
    let mut window = first_start();
    window.harness.state_mut().set_home(home.clone());
    let place = programs(&home, &["claude-agent-acp", "bonekit"]);
    window.harness.state_mut().look_for_agents_in(place);
    for _ in 0..3 {
        window.key(Key::Enter);
    }
    window.press("Blank canvas");
    window.picture("way-1-welcome");
    window.press("Start drawing");
    window.settle();
    assert_eq!(step(&window), None);
    window.picture("way-2-canvas");
    assert!(!there(&window, "Make it move"), "there is nothing yet");
    for (key, from, by) in [
        (Key::O, pos2(520.0, 300.0), vec2(260.0, 240.0)),
        (Key::R, pos2(620.0, 200.0), vec2(40.0, 130.0)),
    ] {
        window.key(key);
        window.run(40);
        window.pull(from, by);
        window.release(from + by);
        window.run(2);
    }
    window.picture("way-3-drawn");
    let draft = window.harness.state().document().unwrap().path.clone();
    let made = home.with_file_name("made");
    let go = home.join("go");
    for folder in [&made, &go] {
        std::fs::create_dir_all(folder).unwrap();
    }
    let drawn = window.harness.state().document().unwrap().drawing.clone();
    std::fs::write(made.join("drawing.svg"), &drawn).unwrap();
    let data = r#"[character]
kind = "ui"
box = [0, 0, 512, 512]

[parts]
body = { art = "ellipse-1", at = [226, 207] }
hat = { art = "rectangle-1", on = "body", at = [217, 130] }

[clip.wave]
length = 1.0
hat = [[0.0, 0], [0.5, 12], [1.0, 0]]
"#;
    std::fs::write(made.join("character.toml"), data).unwrap();
    std::fs::write(go.join("1"), format!("write {}\n", made.display())).unwrap();
    std::fs::write(go.join("2"), "end\n").unwrap();
    window.press("Make it move");
    window.run(3);
    window.picture("way-4-asks");
    // The word at which the stand-in begins.
    window.command(Modifiers::COMMAND, Key::A);
    window
        .harness
        .event(Event::Text("Grow and make it move".into()));
    window.run(2);
    window.key(Key::Enter);
    // Where it goes, and in which folder the agent works.
    if there(&window, "Go on") {
        window.press("Go on");
    }
    window.run(3);
    window.picture("way-5-name");
    window.harness.get_by_label("Name of the drawing");
    window.harness.event(Event::Text("nubi".into()));
    window.run(2);
    window.key(Key::Enter);
    let start = Instant::now();
    while !there(&window, "Keep") || window.harness.state().agent_works() {
        assert!(start.elapsed().as_secs() < 20, "nothing came");
        std::thread::sleep(std::time::Duration::from_millis(5));
        window.run(1);
    }
    window.run(30);
    window.picture("way-6-moves");
    window.press("Keep");
    window.run(5);
    window.picture("way-7-kept");
    // A shape of the canvas is a part now, and can fade like every other.
    let made = window.text();
    window.press("Pose");
    window.press("wave");
    window.press("bone hat");
    let line = window.harness.get_by_label("Opacity").rect();
    window.pull(line.center(), vec2(5.0, 0.0));
    window.release(line.center() + vec2(5.0, 0.0));
    assert!(
        window.text().contains("\"hat.opacity\" = [["),
        "{}",
        window.text()
    );
    window.picture("way-7-fades");
    window.command(Modifiers::COMMAND, Key::Z);
    assert_eq!(window.text(), made);
    window.harness.state_mut().browse = Box::new(|_| {});
    window.press("Put it in a web page");
    window.run(5);
    window.picture("way-8-page");
    let document = window.harness.state().document().unwrap();
    assert_eq!(document.path, home.canonicalize().unwrap().join("nubi"));
    assert!(!draft.exists(), "nothing is left behind");
    let begun = document.path.join("drawing.before.svg");
    assert!(!begun.exists(), "it would come back at the next start");
    if cfg!(bonekit_player) {
        let page = std::fs::read(document.path.join("web/nubi.bonekit")).unwrap();
        assert!(
            page == bonekit_core::compile_folder(&document.path)
                .ok()
                .unwrap()
                .bytes
        );
    }
    remove(&home);
}

/// Whoever wants a component gets to where they are, with an agent or without.
#[test]
fn leads_to_the_components() {
    for (agent, size) in [(true, SIZE), (false, SIZE), (true, NARROW), (false, NARROW)] {
        let _alone = never_started("full");
        let home = home("component");
        let mut window = first_start_in(size);
        if agent {
            let place = programs(&home, &["claude-agent-acp", "bonekit"]);
            window.harness.state_mut().look_for_agents_in(place);
        }
        let name = |what: &str| format!("onboarding-{what}-{}-{agent}", size.x);
        for _ in 0..3 {
            window.key(Key::Enter);
        }
        window.run(150);
        window.picture(&name("page"));
        // Only now, so that the picture shows the folder that everybody has.
        window.harness.state_mut().set_home(home.clone());
        window.press("UI component");
        window.run(30);
        window.picture(&name("ready"));
        window.press(match agent {
            true => "Describe your component",
            false => "Choose a component",
        });
        window.settle();
        assert_eq!(step(&window), None);
        window.picture(&name("start"));
        let shown = window.harness.get_by_label("Take switch").rect();
        assert!(shown.bottom() < size.y, "a finished one is in sight");
        if agent {
            let kinds = ["UI component", "UI"].map(|kind| window.harness.query_by_label(kind));
            let kind = kinds.into_iter().flatten().next().unwrap();
            assert_eq!(kind.accesskit_node().toggled(), Some(Toggled::True));
            let focused = window.harness.ctx.memory(|m| m.focused());
            assert!(focused.is_some(), "the field waits for words");
        } else {
            assert!(there(&window, "Connect an agent"));
            window.press("Take switch");
            window.settle();
            let folder = home.canonicalize().unwrap().join("switch");
            assert_eq!(window.harness.state().document().unwrap().path, folder);
        }
        drop(window);
        remove(&home);
    }
}

#[test]
fn says_when_the_choice_cannot_be_opened() {
    let _alone = never_started("less");
    let home = home("trouble");
    // A file stands where the folder should be.
    std::fs::write(&home, "in the way").unwrap();
    let mut window = first_start();
    window.harness.state_mut().set_home(home.clone());
    for _ in 0..3 {
        window.key(Key::Enter);
    }
    window.press("Oren");
    window.press("Open Oren");
    assert_eq!(step(&window), Some(5), "it stays, and says why");
    window.picture("welcome-trouble");
    window.key(Key::Escape);
    assert_eq!(step(&window), None);
    remove(&home);
}

#[test]
fn can_be_seen_again_from_the_settings() {
    let _alone = never_started("less");
    let folder = copy_of("kirana", "welcome-again");
    let mut window = Window::started(Some(folder.clone()), SIZE, 1.0);
    window.command(Modifiers::COMMAND, Key::Comma);
    window.press("About");
    window.press("See the welcome again");
    window.settle();
    assert_eq!(step(&window), Some(1));
    // The character that was open is still there afterwards.
    window.key(Key::Escape);
    assert_eq!(step(&window), None);
    window.settle();
    let document = window.harness.state().document().unwrap();
    assert_eq!(document.path, folder.canonicalize().unwrap());
    own::remove(folder.parent().unwrap()).unwrap();
}

#[test]
fn the_key_that_closes_ends_it_and_not_the_character_below() {
    let _alone = never_started("less");
    let folder = copy_of("kirana", "welcome-close");
    let mut window = Window::started(Some(folder.clone()), SIZE, 1.0);
    window.command(Modifiers::COMMAND, Key::Comma);
    window.press("About");
    window.press("See the welcome again");
    window.settle();
    window.command(Modifiers::COMMAND, Key::W);
    assert_eq!(step(&window), None);
    assert_eq!(window.harness.state().open_characters(), ["kirana"]);
    own::remove(folder.parent().unwrap()).unwrap();
}

/// Whoever has a folder of characters gets the example beside them, as the last step says.
#[test]
fn seen_again_it_puts_an_example_into_the_folder_that_is_shown() {
    let _alone = never_started("less");
    let folder = copy_of("oren", "welcome-shown");
    let shown = folder.parent().unwrap().canonicalize().unwrap();
    let mut window = Window::started(Some(shown.clone()), SIZE, 1.0);
    window.command(Modifiers::COMMAND, Key::Comma);
    window.press("About");
    window.press("See the welcome again");
    window.settle();
    for _ in 0..3 {
        window.key(Key::Enter);
    }
    window.press("Kirana");
    window.press("Open Kirana");
    window.settle();
    let document = window.harness.state().document().unwrap();
    assert_eq!(document.path, shown.join("kirana"));
    own::remove(shown).unwrap();
}

#[test]
fn a_key_that_stays_down_is_one_step() {
    let _alone = never_started("less");
    let home = home("held");
    let mut window = first_start();
    window.harness.state_mut().set_home(home.clone());
    let hold = |window: &mut Window, key: Key| {
        for repeat in [false, true, true, true] {
            window.harness.event(Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat,
                modifiers: Modifiers::NONE,
            });
            window.run(2);
        }
        window.harness.key_up(key);
        window.run(2);
    };
    for at in 2..=4 {
        hold(&mut window, Key::Enter);
        assert_eq!(step(&window), Some(at));
    }
    // Here an example has the keyboard, which is another way to press it.
    hold(&mut window, Key::Space);
    assert_eq!(step(&window), Some(5));
    assert!(!home.exists(), "nothing is written");
    hold(&mut window, Key::Enter);
    assert_eq!(step(&window), None);
    remove(&home);
}

#[test]
fn ends_when_a_tab_is_pressed_and_opens_an_example_beside_the_others() {
    let _alone = never_started("less");
    let home = home("tabs");
    let folder = copy_of("oren", "welcome-tabs");
    let mut window = Window::started(Some(folder.clone()), SIZE, 1.0);
    let again = |window: &mut Window| {
        window.command(Modifiers::COMMAND, Key::Comma);
        window.press("About");
        window.press("See the welcome again");
        window.settle();
        window.harness.state_mut().set_home(home.clone());
        assert_eq!(step(window), Some(1));
    };
    again(&mut window);
    window.press("Home");
    assert_eq!(step(&window), None);
    window.settle();
    again(&mut window);
    for _ in 0..3 {
        window.key(Key::Enter);
    }
    window.press("Kirana");
    window.press("Open Kirana");
    window.settle();
    assert_eq!(window.harness.state().open_characters(), ["oren", "kirana"]);
    remove(&home);
    own::remove(folder.parent().unwrap()).unwrap();
}

#[test]
fn changes_what_the_settings_change() {
    let _alone = never_started("full");
    let mut window = first_start();
    window.key(Key::Enter);
    window.run(60);
    window.press("Less");
    window.press("Sky and grass");
    window.press("110%");
    let word = |name: &str| std::fs::read_to_string(settings().join(name)).unwrap();
    assert_eq!(word("motion.txt").trim(), "less");
    assert_eq!(word("size.txt").trim(), "1.1");
    window.key(Key::Escape);
    window.press("Settings");
    window.press("Editor");
    window.picture("welcome-set");
    window.press("100%");
}

#[test]
fn less_motion_calms_it() {
    let _alone = never_started("less");
    let mut window = first_start();
    for at in 1..=5 {
        assert_eq!(step(&window), Some(at));
        window.run(5);
        let before = window.harness.state().cast();
        let seen = window.harness.render().unwrap();
        window.run(240);
        let after = window.harness.state().cast();
        assert_eq!(before, after, "step {at}");
        let now = window.harness.render().unwrap();
        if seen != now {
            seen.save(settings().join("../pictures/calm-1.png"))
                .unwrap();
            now.save(settings().join("../pictures/calm-2.png")).unwrap();
            panic!("something moved in step {at}");
        }
        match at {
            4 => window.press("Naga"),
            5 => {}
            _ => window.key(Key::Enter),
        }
    }
}

#[test]
fn everybody_comes_on_and_answers_when_pressed() {
    let _alone = never_started("full");
    let mut window = first_start();
    let at = |window: &Window| -> Vec<Vec2> {
        let cast = window.harness.state().cast();
        cast.into_iter().map(|c| c.1).collect()
    };
    let edge = SIZE.x / 2.0;
    let gone = at(&window).iter().filter(|a| a.x.abs() > edge).count();
    assert!(gone >= 2, "they are not there from the beginning");
    window.run(500);
    for (i, place) in at(&window).iter().enumerate() {
        assert!(place.x.abs() < edge && place.y <= 0.0, "{i}: {place:?}");
    }
    let state = |window: &Window| window.harness.state().cast()[1].2.clone();
    let start = Instant::now();
    while state(&window) != "idle" {
        window.run(1);
        assert!(start.elapsed().as_secs() < 20, "Kirana never rests");
    }
    window.harness.get_by_label("Kirana on the stage").click();
    window.run(10);
    assert_ne!(state(&window), "idle");
    // Nobody is lost on the way through the steps, forwards and back.
    for key in [Key::Enter, Key::Enter, Key::Enter, Key::ArrowLeft] {
        window.key(key);
        window.run(200);
        for place in at(&window) {
            assert!(place.x.is_finite() && place.y.is_finite());
        }
    }
}

#[test]
fn connects_an_agent_and_shows_its_models() {
    let _alone = never_started("less");
    let home = home("agent");
    let mut window = first_start();
    let place = programs(&home, &["claude-agent-acp", "bonekit"]);
    window.harness.state_mut().look_for_agents_in(place);
    window.key(Key::Enter);
    window.key(Key::Enter);
    window.press("Connect Claude Code");
    // Where the words go is read first, as in the settings.
    window.press("Connect");
    let start = Instant::now();
    while !there(&window, "Large 5") {
        window.run(1);
        std::thread::sleep(std::time::Duration::from_millis(10));
        if start.elapsed().as_secs() > 20 {
            window.picture("welcome-agent-trouble");
            panic!("it never answers");
        }
    }
    window.run(30);
    window.picture("welcome-agent");
    window.key(Key::ArrowRight);
    assert_eq!(step(&window), Some(4));
    drop(window);
    remove(&home);
}

#[test]
fn folds_the_agents_that_are_not_here() {
    for size in [SIZE, NARROW] {
        let _alone = never_started("less");
        let home = home("fold");
        let mut window = first_start_in(size);
        let place = programs(&home, &["claude-agent-acp", "opencode", "bonekit"]);
        window.harness.state_mut().look_for_agents_in(place);
        window.key(Key::Enter);
        window.key(Key::Enter);
        let codex = match cfg!(windows) {
            true => "Codex. Copy the line that installs it",
            false => "Codex. npm install -g @openai/codex",
        };
        let fold = "6 more that are not installed";
        assert!(there(&window, "Connect opencode"));
        assert!(!there(&window, codex));
        window.press(fold);
        assert!(there(&window, codex) && there(&window, "Connect opencode"));
        window.press(fold);
        assert!(!there(&window, codex));
        // With none here there is nothing to fold them behind.
        let none = programs(&home.join("none"), &["bonekit"]);
        window.harness.state_mut().look_for_agents_in(none);
        window.run(2);
        assert!(there(&window, codex) && !there(&window, "Connect opencode"));
        assert!(!there(&window, "8 more that are not installed"));
        window.picture(&format!("welcome-no-agent-{}", size.x));
        remove(&home);
    }
}

/// Only the apps of two makers are here, which cannot be talked to.
#[test]
fn says_what_helps_where_only_the_app_is_here() {
    let _alone = never_started("less");
    let home = home("apps");
    let mut window = first_start();
    let place = programs(&home, &["bonekit"]);
    let apps = place[0].with_file_name("apps");
    let antigravity = if cfg!(target_os = "macos") {
        "Applications/Antigravity.app"
    } else {
        "Programs/antigravity/Antigravity.exe"
    };
    for app in [antigravity, "Packages/OpenAI.Codex_2p2nqsd0c76g0"] {
        std::fs::create_dir_all(apps.join(app)).unwrap();
    }
    window.harness.state_mut().look_for_agents_in(place);
    window.key(Key::Enter);
    window.key(Key::Enter);
    let codex = "Codex. Windows blocks the Codex of its app. Install another one";
    let antigravity =
        "Antigravity. Only its app is here. Bonekit needs the command line version too";
    assert!(there(&window, &format!("{codex}.")) && there(&window, &format!("{antigravity}.")));
    window.picture("welcome-only-apps");
    window.key(Key::Escape);
    window.settle();
    window.press("Settings");
    assert!(there(&window, &format!("{codex}:")) && there(&window, &format!("{antigravity}:")));
    assert!(there(&window, "opencode. npm install -g opencode-ai"));
    window.picture("settings-only-apps");
    remove(&home);
}

/// Everybody who stands beside a card does all that it does without going behind it or out of the window.
fn nobody_is_cut(size: Vec2) {
    let _alone = never_started("full");
    let mut window = first_start_in(size);
    window.run(300);
    for (left, right, two) in [
        ("As the system", "Less", ["Kirana", "Naga"]),
        ("Agents that Bonekit knows", "", ["Jalak", "Oren"]),
    ] {
        window.key(Key::Enter);
        window.run(400);
        let ends = |name: &str| {
            let mut all = window.harness.query_all_by_label_contains(name);
            all.next().unwrap().rect()
        };
        // The card has an edge of 16 px around these.
        let start = ends(left).left() - 16.0;
        let end = match right {
            // In a narrow window nobody belongs on the other side of it.
            _ if size == NARROW => size.x,
            "" => size.x - start,
            _ => ends(right).right() + 16.0,
        };
        for name in two {
            for _ in 0..3 {
                let label = format!("{name} on the stage");
                window.harness.get_by_label(&label).click();
                for _ in 0..40 {
                    window.run(4);
                    let seen = window.harness.state().seen();
                    let r = seen.iter().find(|s| s.0 == name).unwrap().1;
                    let beside = r.right() <= start + 1.0 || r.left() >= end - 1.0;
                    let inside = r.left() >= -1.0 && r.right() <= size.x + 1.0 && r.top() >= 34.0;
                    assert!(
                        beside && inside,
                        "{name} at {r:?}, the card {start} to {end}: {:?}",
                        window.harness.state().cast()
                    );
                }
            }
        }
    }
}

#[test]
fn nobody_is_cut_beside_a_card() {
    nobody_is_cut(SIZE);
}

#[test]
fn nobody_is_cut_beside_a_card_in_a_narrow_window() {
    nobody_is_cut(NARROW);
}

#[test]
fn the_line_between_bones_and_drawing_follows_the_pointer() {
    let _alone = never_started("less");
    let mut window = first_start();
    (0..3).for_each(|_| window.key(Key::Enter));
    let r = window.harness.get_by_label("Your own character").rect();
    let mut seen = vec![];
    for part in [0.1, 0.9] {
        let at = r.left_top() + vec2(part * r.width(), 40.0);
        window.harness.hover_at(at);
        window.run(3);
        let picture = window.harness.render().unwrap();
        // In the middle there is the figure at first, and then its bones.
        let at = r.left_top() + vec2(0.5 * r.width(), 10.0);
        seen.push(*picture.get_pixel(at.x as u32, at.y as u32));
    }
    assert_ne!(seen[0], seen[1]);
}

#[test]
fn paints_every_step() {
    paint("1440", SIZE, 1.5);
}

#[test]
fn paints_every_step_in_a_narrow_window() {
    paint("960", NARROW, 1.5);
}

fn paint(name: &str, size: Vec2, zoom: f32) {
    let _alone = never_started("full");
    let any = kit::own_folder(&format!("welcome-pictures-{name}")).join("any");
    let mut window = Window::started(None, size, zoom);
    let place = programs(&any, &["opencode", "claude-agent-acp", "bonekit"]);
    window.harness.state_mut().look_for_agents_in(place);
    for t in 1..=5 {
        window.run(70);
        window.picture(&format!("welcome-{name}-1-{t}"));
    }
    for n in 2..=5 {
        match n {
            5 => window.press("Kirana"),
            _ => window.key(Key::Enter),
        }
        for (t, frames) in [20, 160].into_iter().enumerate() {
            window.run(frames);
            window.picture(&format!("welcome-{name}-{n}-{}", t + 1));
        }
        if n == 3 {
            window.press("6 more that are not installed");
            window.run(60);
            window.picture(&format!("welcome-{name}-{n}-3"));
        }
    }
    drop(window);
    let _ = own::remove(any.parent().unwrap());
}

#[test]
#[ignore = "only measures"]
fn how_long_a_frame_of_the_welcome_takes() {
    let _alone = never_started("full");
    let mut window = Window::started(None, SIZE, 2.0);
    for at in 1..=5 {
        let mut all = vec![];
        for _ in 0..400 {
            let start = Instant::now();
            window.run(1);
            all.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        all.sort_by(f64::total_cmp);
        let [half, most, longest] = [200, 395, 399].map(|i| all[i]);
        println!("step {at}: {half:.2} ms a frame, 99 % below {most:.2}, the longest {longest:.2}");
        match at {
            4 => window.press("Kirana"),
            _ => window.key(Key::Enter),
        }
    }
}
