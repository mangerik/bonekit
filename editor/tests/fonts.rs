//! Words in a font of the computer. In a program of its own: these tests say themselves which fonts there are.

mod kit;

use std::path::PathBuf;

use bonekit_core::Scene;
use bonekit_words::{Align, Words};
use eframe::egui::{Event, Key, Modifiers};
use egui_kittest::kittest::{NodeT, Queryable};
use kit::Window;

const FREDOKA: &[u8] = include_bytes!("../../crates/words/fonts/Fredoka.ttf");
const BANGERS: &[u8] = include_bytes!("../../crates/words/fonts/Bangers.ttf");
const BUTTON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 156">
  <rect id="rectangle-1" x="56" y="56" width="127" height="41" rx="13" fill="#5B5BFF"/>
</svg>
"##;

/// The same font, whose maker says that it may not be embedded.
fn locked(font: &[u8]) -> Vec<u8> {
    let mut out = font.to_vec();
    let tables = u16::from_be_bytes([font[4], font[5]]) as usize;
    let entries = (0..tables).map(|n| 12 + 16 * n);
    let entry = entries.into_iter().find(|e| &font[*e..e + 4] == b"OS/2");
    let place = entry.unwrap() + 8;
    let table = u32::from_be_bytes(font[place..place + 4].try_into().unwrap()) as usize;
    out[table + 8..table + 10].copy_from_slice(&2u16.to_be_bytes());
    out
}

fn drawing(test: &str, text: &str) -> PathBuf {
    let folder = kit::own_folder(&format!("fonts-{test}")).join("my-game/button");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("drawing.svg"), text).unwrap();
    folder
}

fn text(window: &Window) -> String {
    window.harness.state().document().unwrap().drawing.clone()
}

fn words(window: &Window) -> Words {
    let scene = Scene::read(&text(window), None).unwrap();
    scene
        .elements
        .iter()
        .find_map(|e| e.words.clone())
        .unwrap()
        .0
}

/// Opens the list of the computer and waits until it is there.
fn of_computer(window: &mut Window, font: &str) {
    window.press(&format!("Font: {font}"));
    window.press("On this computer");
    for _ in 0..200 {
        window.run(1);
        if window.harness.query_by_label("My Own Font").is_some() {
            return window.run(8);
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("the fonts of the computer do not come");
}

#[test]
fn words_have_a_font_of_the_computer() {
    let mut fonts = vec![
        ("My Own Font", FREDOKA.to_vec()),
        ("Loud", BANGERS.to_vec()),
        ("Secret", locked(FREDOKA)),
    ];
    let more: Vec<String> = (1..=20).map(|n| format!("Plain {n}")).collect();
    fonts.extend(more.iter().map(|n| (&n[..], BANGERS.to_vec())));
    bonekit_editor::fonts::instead(fonts);
    let first = Words {
        text: "Buy now".into(),
        font: "Inter".into(),
        size: 22.0,
        weight: 900.0,
        spacing: 0.0,
        align: Align::Center,
    };
    let at = (119.5, 84.0).into();
    let start = bonekit_words::add(BUTTON, 0, "words-1", "#FFFFFF", at, &first);
    let start = start.unwrap().0;
    let folder = drawing("list", &start);
    let mut window = Window::open(Some(folder.clone()));
    window.press("Buy now");
    window.press("Font: Inter");
    window.picture("fonts-ours");
    window.key(Key::Escape);
    of_computer(&mut window, "Inter");
    window.run(30);
    window.picture("fonts-of-computer");
    // One that may not be embedded is there, and cannot be chosen.
    window.harness.event(Event::Text("sec".into()));
    window.run(3);
    let secret = window.harness.get_by_label("Secret");
    assert!(secret.accesskit_node().is_disabled());
    window.command(Modifiers::COMMAND, Key::A);
    // What is typed looks for it, and Enter takes the first one.
    window.harness.event(Event::Text("own".into()));
    window.run(3);
    assert!(window.harness.query_by_label("Loud").is_none());
    window.key(Key::Enter);
    window.settle();
    let now = words(&window);
    assert_eq!((&now.font[..], now.weight), ("My Own Font", 700.0));
    assert_ne!(text(&window), start);
    window.picture("fonts-chosen");
    // They are typed as any other, and one step back is the font before.
    window.command(Modifiers::COMMAND, Key::Z);
    assert_eq!(text(&window), start);
    // The arrow leads back to those of Bonekit, and Escape closes the list and changes nothing.
    of_computer(&mut window, "Inter");
    window.key(Key::Escape);
    assert_eq!(text(&window), start);
    kit::own::remove(folder.ancestors().nth(2).unwrap()).unwrap();

    // A font that comes later is found when somebody looks again.
    let gone = start.replace("data-font=\"Inter\"", "data-font=\"Late\"");
    let folder = drawing("late", &gone);
    let mut window = Window::open(Some(folder.clone()));
    window.press("Buy now");
    assert!(bonekit_words::face("Late").is_none());
    let fonts = vec![
        ("My Own Font", FREDOKA.to_vec()),
        ("Late", FREDOKA.to_vec()),
    ];
    bonekit_editor::fonts::instead(fonts);
    of_computer(&mut window, "Late");
    window.key(Key::Escape);
    let late = bonekit_words::face("Late").unwrap();
    assert!(!late.ours() && late.weights == [300.0, 700.0]);
    kit::own::remove(folder.ancestors().nth(2).unwrap()).unwrap();
}
