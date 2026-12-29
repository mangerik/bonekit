//! The points of Joints over every kind of drawing: the finished UI components, a mascot and the example characters. What
//! has begun on the canvas is in alive.rs.

mod kit;

use std::path::PathBuf;

use kit::joints::{Dots, dotted, go_by_hand, lie_on_the_drawing};
use kit::{Window, own_folder, root};

/// Every drawing of a folder that has a character.toml, by its name.
fn all_in(kind: &str) -> Vec<String> {
    let folders = std::fs::read_dir(root().join(kind)).unwrap();
    let folders = folders.map(|f| f.unwrap().path());
    let mut names: Vec<String> = folders
        .filter(|f| f.join("character.toml").is_file())
        .map(|f| f.file_name().unwrap().to_str().unwrap().into())
        .collect();
    names.sort();
    names
}

/// A copy with two dots drawn into it.
fn opened(kind: &str, name: &str, test: &str) -> (Window, PathBuf, Dots) {
    let from = root().join(kind).join(name);
    let files = ["character.toml", "drawing.svg"];
    let (new, dots) = dotted(files.map(|f| std::fs::read_to_string(from.join(f)).unwrap()));
    let folder = own_folder(test).join(kind).join(name);
    std::fs::create_dir_all(&folder).unwrap();
    for (file, text) in files.iter().zip(new) {
        std::fs::write(folder.join(file), text).unwrap();
    }
    let mut window = Window::open(Some(folder.clone()));
    window.press("Joints");
    window.settle();
    (window, folder, dots)
}

fn lie_right(kind: &str, least: usize) {
    let names = all_in(kind);
    assert!(names.len() >= least);
    let mut wrong = vec![];
    for name in names {
        let look = || {
            let (mut window, _, dots) = opened(kind, &name, "joints-lie");
            lie_on_the_drawing(&mut window, &name, dots);
        };
        if std::panic::catch_unwind(look).is_err() {
            wrong.push(name);
        }
    }
    assert!(wrong.is_empty(), "wrong: {wrong:?}");
    let _ = std::fs::remove_dir_all(own_folder("joints-lie").join(kind));
}

#[test]
fn every_joint_of_the_components_lies_on_its_drawing() {
    lie_right("components", 19);
}

#[test]
fn every_joint_of_the_characters_lies_on_its_drawing() {
    lie_right("characters", 10);
}

fn go(kind: &str) {
    for name in all_in(kind) {
        let (window, folder, dots) = opened(kind, &name, "joints-go");
        go_by_hand(window, &folder, &name, dots);
    }
    std::fs::remove_dir_all(own_folder("joints-go").join(kind)).unwrap();
}

#[test]
fn joints_of_the_components_are_dragged_and_saved() {
    go("components");
}

#[test]
fn joints_of_the_characters_are_dragged_and_saved() {
    go("characters");
}
