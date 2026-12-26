//! A long list of folders on the start screen. In a program of its own, because the tests of one program share the settings
//! and run beside each other.

mod kit;

use std::path::PathBuf;

use egui_kittest::kittest::Queryable;
use kit::Window;

/// More folders than the window is high: the one that was opened last is in view, and the others can be reached.
#[test]
fn an_opened_folder_is_in_view_below_many_others() {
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
    std::fs::remove_dir_all(place).unwrap();
}
