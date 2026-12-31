//! The list of folders on the start screen. In a program of its own, because the tests of one program share the settings
//! and run beside each other: a window of another test would write its own list over this one.

mod kit;

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use egui_kittest::kittest::Queryable;
use kit::own;
use kit::{Window, drop_files};

/// Each test here has the list for itself.
static LIST: Mutex<()> = Mutex::new(());

/// More folders than the window is high: the one that was opened last is in view, and the others can be reached.
#[test]
fn an_opened_folder_is_in_view_below_many_others() {
    let _list = LIST.lock().unwrap_or_else(PoisonError::into_inner);
    let place = kit::own_folder("many");
    // Characters that were opened stand before a folder that was only opened.
    let characters: Vec<PathBuf> = (0..30).map(|i| place.join(format!("f{i}/hero"))).collect();
    let new = place.join("new");
    let all = characters.iter().chain([&new]);
    all.for_each(|f| std::fs::create_dir_all(f).unwrap());
    let place = place.canonicalize().unwrap();
    let lines = (0..30).map(|i| format!("{}\n", place.join(format!("f{i}/hero")).display()));
    std::fs::create_dir_all(kit::settings()).unwrap();
    let recent = kit::settings().join("recent.txt");
    std::fs::write(&recent, lines.collect::<String>()).unwrap();

    let mut window = Window::open(Some(new));
    let above = place.file_name().unwrap().to_str().unwrap();
    let in_view = |w: &Window, name: &str| {
        let row = w.harness.get_by_label(&format!("{above}/{name}")).rect();
        let [top, low] = ["Open a folder", "Settings"].map(|l| w.harness.get_by_label(l).rect());
        row.top() > top.bottom() && row.bottom() < low.top()
    };
    window.run(60);
    window.picture("start-many-folders");
    assert!(in_view(&window, "new"), "what was opened");
    assert!(!in_view(&window, "f0"), "the list is longer than its place");
    window.press(&format!("{above}/f0"));
    window.run(60);
    assert!(in_view(&window, "f0"), "what was pressed");
    drop(window);
    std::fs::remove_file(recent).unwrap();
    own::remove(place).unwrap();
}

#[test]
fn a_folder_that_was_opened_stays_in_the_list() {
    let _list = LIST.lock().unwrap_or_else(PoisonError::into_inner);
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
    own::remove(place).unwrap();
}

#[test]
fn broken_on_purpose() {
    assert_eq!(1 + 1, 3);
}
