//! What is new after an update: seen once, by whoever had an older version, and never in the way of something else.

mod kit;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Mutex, MutexGuard, PoisonError};

use eframe::egui::{Key, Modifiers, Vec2, vec2};
use egui_kittest::kittest::Queryable;
use kit::{Window, copy_of, own, settings};

const SIZE: Vec2 = vec2(1440.0, 900.0);
const OWN: &str = env!("CARGO_PKG_VERSION");

/// These tests share what is remembered, so they run one after the other.
static ALONE: Mutex<()> = Mutex::new(());

/// Settings with these files in them and no others.
fn left_by(files: &[(&str, &str)]) -> MutexGuard<'static, ()> {
    let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    std::fs::create_dir_all(settings()).unwrap();
    for one in std::fs::read_dir(settings()).unwrap() {
        let one = one.unwrap().path();
        if one.is_dir() {
            own::remove(one).unwrap();
        } else {
            std::fs::remove_file(one).unwrap();
        }
    }
    for (name, text) in files {
        std::fs::write(settings().join(name), text).unwrap();
    }
    alone
}

fn told() -> Option<String> {
    std::fs::read_to_string(settings().join("version.txt")).ok()
}

fn there(window: &Window, name: &str) -> bool {
    window.harness.query_all_by_label(name).next().is_some()
}

/// The card, by its button.
fn shown(window: &Window) -> bool {
    there(window, "Got it")
}

fn draft(window: &Window) -> String {
    let field = window.harness.get_by_label("Say what should change");
    field.value().unwrap_or_default()
}

/// The leaf in the picture, green or red, which is read and drawn beside the window.
fn wait_for_the_picture(window: &mut Window) {
    let begun = std::time::Instant::now();
    let leaf = |p: &image::Rgba<u8>| match p.0 {
        [r, g, b, _] => g > 200 && r < 130 && b < 150 || r > 200 && g < 110 && b < 110,
    };
    while window
        .harness
        .render()
        .unwrap()
        .pixels()
        .filter(|p| leaf(p))
        .count()
        < 3000
    {
        assert!(begun.elapsed().as_secs() < 30, "there is no picture");
        std::thread::sleep(std::time::Duration::from_millis(20));
        window.run(1);
    }
}

fn start() -> Window {
    let mut window = Window::started(None, SIZE, 1.0);
    window.run(3);
    window
}

/// As if this were v0.1.0-alpha.20, for somebody who had this one before.
fn tell(window: &mut Window, seen: &str) {
    let app = window.harness.state_mut();
    app.tell_news(Some(&format!("0.1.0-alpha.{seen}")), "0.1.0-alpha.20");
    window.run(3);
}

#[test]
fn who_comes_from_a_version_that_wrote_nothing_down_sees_it_once() {
    let folder = copy_of("kirana", "news-recent");
    let recent = format!("{}\n", folder.canonicalize().unwrap().display());
    // What v0.1.0-alpha.18 leaves behind: with the welcome, and from before there was one.
    for files in [
        &[("welcome.txt", "shown"), ("recent.txt", &recent)][..],
        &[("recent.txt", &recent)],
    ] {
        let _alone = left_by(files);
        let mut window = start();
        assert!(shown(&window));
        assert!(there(&window, &format!("Now {OWN}.")));
        assert!(!there(&window, "you missed this one"));
        window.press("Got it");
        assert!(!shown(&window));
        assert_eq!(told().as_deref(), Some(OWN));
        drop(window);
        assert!(!shown(&start()));
    }
    own::remove(folder.parent().unwrap()).unwrap();
}

#[test]
fn a_fresh_install_only_notes_its_version() {
    let _alone = left_by(&[("motion.txt", "less")]);
    let mut window = start();
    assert_eq!(window.harness.state().welcome_step(), Some(1));
    assert!(!shown(&window));
    window.key(Key::Escape);
    window.run(3);
    assert!(!shown(&window));
    assert_eq!(told().as_deref(), Some(OWN));
    drop(window);
    assert!(!shown(&start()));
}

/// Also when a file was double-clicked, which is how many begin.
#[test]
fn waits_for_what_is_open_and_covers_nothing_that_asks() {
    let _alone = left_by(&[("welcome.txt", "shown"), ("version.txt", OWN)]);
    let folder = copy_of("kirana", "news-waits");
    let mut window = Window::started(Some(folder.clone()), SIZE, 1.0);
    assert!(!shown(&window));
    window.command(Modifiers::COMMAND, Key::Comma);
    window.press("About");
    tell(&mut window, "19");
    assert!(!shown(&window), "not over the settings");
    window.press("Report a problem");
    window.key(Key::Escape);
    assert!(!shown(&window));
    window.key(Key::Escape);
    window.run(3);
    window.picture("news-waits");
    assert!(shown(&window));
    window.key(Key::Escape);
    assert!(!shown(&window));
    // With work that would be lost, the question about it comes first.
    window.press("Joints");
    window.press("bone hips");
    window.key(Key::ArrowRight);
    window.run(3);
    assert!(window.harness.state().document().unwrap().unsaved());
    window.command(Modifiers::COMMAND, Key::W);
    let asks = |w: &Window| {
        w.harness
            .query_all_by_label_contains("Save kirana first?")
            .next()
            .is_some()
    };
    assert!(asks(&window));
    tell(&mut window, "19");
    assert!(asks(&window) && !shown(&window));
    window.key(Key::Escape);
    window.run(3);
    assert!(!asks(&window) && shown(&window));
    drop(window);
    own::remove(folder.parent().unwrap()).unwrap();
}

#[test]
fn tells_all_that_was_missed_and_what_to_do() {
    let _alone = left_by(&[
        ("welcome.txt", "shown"),
        ("version.txt", OWN),
        ("motion.txt", "full"),
    ]);
    let folder = copy_of("kirana", "news-tried");
    let mut window = Window::started(Some(folder.clone()), SIZE, 1.0);
    window.run(3);
    tell(&mut window, "16");
    wait_for_the_picture(&mut window);
    window.picture("news");
    assert!(there(
        &window,
        "Now 0.1.0-alpha.20. You had 0.1.0-alpha.16."
    ));
    let top = |w: &Window, name: &str| w.harness.get_by_label(name).rect().top();
    let order = [
        "Do this after the update",
        "Update the Godot addon and the web player too.",
        "Share what you made with everybody.",
        "Take back what you shared.",
        "0.1.0-alpha.19",
        "Write words in a drawing.",
        "Round corners, blend two colours, join shapes.",
        "See where your agent draws.",
        "Something new starts with an empty stage.",
        "0.1.0-alpha.18",
        "Films can begin and end softly.",
        "0.1.0-alpha.17",
        "A part fades slowly.",
    ];
    for two in order.windows(2) {
        assert!(top(&window, two[0]) < top(&window, two[1]), "{two:?}");
    }
    // Not the version that was here already.
    assert!(!there(&window, "The editor updates itself."));
    let before = top(&window, "0.1.0-alpha.17");
    window.key(Key::PageDown);
    window.run(30);
    let after = top(&window, "0.1.0-alpha.17");
    assert!(after < before - 100.0, "{before} {after}");
    window.picture("news-below");
    let opened = Rc::new(RefCell::new(String::new()));
    let page = opened.clone();
    window.harness.state_mut().browse = Box::new(move |a| *page.borrow_mut() = a.into());
    window.press("Full changelog");
    assert_eq!(*opened.borrow(), "https://bonekit.com/changelog/");
    assert!(shown(&window));
    window.key(Key::Enter);
    assert!(!shown(&window));
    // Without anything to do there is no box, and in the smallest window all of it has its place.
    window.harness.set_size(bonekit_editor::LEAST);
    tell(&mut window, "19");
    wait_for_the_picture(&mut window);
    window.picture("news-least");
    assert!(!there(&window, "Do this after the update"));
    for name in ["Got it", "Try it", "Full changelog", "Close"] {
        let r = window.harness.get_by_label(name).rect();
        assert!(r.bottom() < bonekit_editor::LEAST.y - 12.0, "{name} {r}");
    }
    window.press("Try it");
    window.run(3);
    assert!(!shown(&window));
    // On the character that is in view.
    assert!(there(&window, "New clip") && !there(&window, "Try it"));
    let document = window.harness.state().document().unwrap();
    assert_eq!((&document.name[..], document.unsaved()), ("kirana", false));
    window.settle();
    assert_eq!(draft(&window), "Let it turn red in this clip");
    drop(window);
    own::remove(folder.parent().unwrap()).unwrap();
}

/// Who has nothing open gets a copy of Kirana, beside the characters that are there.
#[test]
fn leads_to_the_chat_without_a_character() {
    let _alone = left_by(&[("welcome.txt", "shown"), ("version.txt", OWN)]);
    let home = kit::own_folder("news-home").join("my-game");
    std::fs::create_dir_all(&home).unwrap();
    for _ in 0..2 {
        let mut window = Window::started(Some(home.clone()), SIZE, 1.0);
        tell(&mut window, "19");
        window.press("Try it");
        window.settle();
        let open = window.harness.state().document().unwrap();
        assert_eq!(open.path, home.join("kirana").canonicalize().unwrap());
        assert_eq!(draft(&window), "Let it turn red in this clip");
        window.picture("news-tried");
    }
    own::remove(home.parent().unwrap()).unwrap();
}

#[test]
fn stands_still_with_less_motion() {
    for (word, moves) in [("less", false), ("full", true)] {
        let _alone = left_by(&[
            ("welcome.txt", "shown"),
            ("version.txt", OWN),
            ("motion.txt", word),
        ]);
        let mut window = start();
        tell(&mut window, "19");
        wait_for_the_picture(&mut window);
        // Behind the card the start screen may still draw its own pictures.
        let picture = |window: &mut Window| {
            let mut all = window.harness.render().unwrap();
            image::imageops::crop(&mut all, 341, 160, 298, 440).to_image()
        };
        // It comes to rest at the picture that is whole.
        window.run(20);
        let one = picture(&mut window);
        // The leaf is red at first, and green after two seconds.
        window.run(120);
        let two = picture(&mut window);
        assert_eq!(one != two, moves, "{word}");
        window.picture(&format!("news-{word}"));
    }
}

#[test]
fn is_found_again_in_the_settings() {
    let _alone = left_by(&[("welcome.txt", "shown"), ("version.txt", OWN)]);
    let mut window = start();
    window.command(Modifiers::COMMAND, Key::Comma);
    window.press("About");
    window.picture("news-about");
    window.press("Read what is new");
    wait_for_the_picture(&mut window);
    window.picture("news-again");
    assert!(shown(&window));
    // All of them, as what they are and not as something that was missed.
    assert!(there(&window, "The editor updates itself."));
    assert!(there(&window, "After the update"));
    assert!(!there(&window, "you missed this one"));
    window.key(Key::Escape);
    assert!(!shown(&window));
    assert!(
        there(&window, "Read what is new"),
        "the settings are still there"
    );
}
