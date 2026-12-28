//! The start screen: an empty canvas is one press away, and drawings of other programs come in as they are.

mod kit;

use std::path::{Path, PathBuf};

use eframe::egui::{Key, Vec2, vec2};
use egui_kittest::kittest::Queryable;
use kit::{Window, drop_files, own_folder, root, settings};

/// As a drawing program writes it, with a name that no folder can have.
const KEY: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<!-- Drawn elsewhere -->
<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" viewBox="0 0 200 120">
  <g inkscape:label="Layer 1" id="key" fill="none" stroke="#FFB224" stroke-width="16">
    <circle cx="50" cy="70" r="26"/>
    <path d="M72 56L150 14M126 28L140 50" stroke-linecap="square"/>
  </g>
</svg>
"##;

/// A folder as somebody has it after some days, with one of each kind.
fn home(test: &str) -> PathBuf {
    let home = own_folder(&format!("start-{test}")).join("my-game");
    for id in ["kirana", "gupala", "naga"] {
        std::fs::create_dir_all(home.join(id)).unwrap();
        for file in ["character.toml", "drawing.svg"] {
            let from = root().join("characters").join(id).join(file);
            std::fs::copy(from, home.join(id).join(file)).unwrap();
        }
    }
    std::fs::create_dir_all(home.join("key")).unwrap();
    std::fs::write(home.join("key/drawing.svg"), KEY).unwrap();
    home
}

fn gone(home: &Path) {
    std::fs::remove_dir_all(home.parent().unwrap()).unwrap();
}

fn there(window: &Window, name: &str) -> bool {
    window.harness.query_by_label(name).is_some()
}

fn drawing(window: &Window) -> (String, String) {
    let document = window.harness.state().document().expect("it is open");
    (document.name.clone(), document.drawing.clone())
}

/// Where a drawing without a name lies, which is not left behind in the settings of the tests.
fn forget(window: Window) {
    let path = window.harness.state().document().unwrap().path.clone();
    assert!(path.starts_with(settings()), "{path:?}");
    drop(window);
    std::fs::remove_dir_all(path).unwrap();
}

#[test]
fn begins_with_an_empty_canvas() {
    let home = home("looks");
    for (size, name) in [
        (vec2(1440.0, 900.0), "start-1440"),
        (vec2(1100.0, 700.0), "start-1100"),
        (bonekit_editor::LEAST, "start-least"),
    ] {
        let mut window = Window::sized(Some(home.clone()), size, 1.0);
        window.picture(name);
        assert!(there(&window, "Start drawing") && there(&window, "Open a drawing"));
        window.harness.get_by_label("Open key");
    }
    gone(&home);
}

#[test]
fn one_press_or_one_key_opens_a_canvas() {
    let home = home("canvas");
    for by_key in [false, true] {
        let mut window = Window::open(Some(home.clone()));
        match by_key {
            true => window.key(Key::N),
            false => window.press("Start drawing"),
        }
        window.settle();
        let (name, drawing) = drawing(&window);
        assert!(name.starts_with("untitled"), "{name}");
        assert_eq!(drawing, bonekit_editor::BLANK);
        window.harness.get_by_label("Rectangle");
        if !by_key {
            window.picture("draw-empty");
        }
        forget(window);
    }
    gone(&home);
}

#[test]
fn a_drawing_from_elsewhere_is_copied_and_opened() {
    let home = home("file");
    let file = home.join("my key (2).svg");
    std::fs::write(&file, KEY).unwrap();
    let mut window = Window::open(Some(home.clone()));
    let picked = file.clone();
    window.harness.state_mut().pick = Box::new(move || Some(picked.clone()));
    window.press("Open a drawing");
    window.settle();
    assert_eq!(drawing(&window), ("my-key-2".into(), KEY.into()));
    window.picture("draw-from-a-file");
    forget(window);

    // Pulled into the window it is the same.
    let mut window = Window::open(Some(home.clone()));
    drop_files(&mut window, &[&file]);
    window.settle();
    assert_eq!(drawing(&window).1, KEY);
    forget(window);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), KEY);

    // What is none says so and opens nothing.
    std::fs::write(&file, "<svg").unwrap();
    let mut window = Window::open(Some(home.clone()));
    drop_files(&mut window, &[&file]);
    window.run(3);
    assert!(window.harness.state().document().is_none());
    assert!(
        window
            .harness
            .query_by_label_contains("cannot be opened")
            .is_some()
    );
    gone(&home);
}

#[test]
fn a_picture_becomes_shapes() {
    let home = home("picture");
    let file = home.join("sun.png");
    let sun = |x: u32, y: u32| {
        let far = Vec2::new(x as f32 - 80.0, y as f32 - 80.0).length();
        match far < 60.0 {
            true => image::Rgba([255, 178, 36, 255]),
            false => image::Rgba([255, 255, 255, 0]),
        }
    };
    image::RgbaImage::from_fn(160, 160, sun)
        .save(&file)
        .unwrap();
    let mut window = Window::open(Some(home.clone()));
    let picked = file.clone();
    window.harness.state_mut().pick = Box::new(move || Some(picked.clone()));
    window.press("Open a drawing");
    window.settle();
    let (name, text) = drawing(&window);
    assert_eq!(name, "sun");
    assert!(text.contains("<path"), "{text}");
    window.picture("draw-from-a-picture");
    forget(window);
    gone(&home);
}
