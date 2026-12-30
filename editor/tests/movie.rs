//! Saves films the way a person does, with every button that is there. What is in the films is looked at in
//! src/movie/tests.rs.

mod kit;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use eframe::egui::accesskit::Toggled;
use eframe::egui::{Key, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use kit::{Window, copy_of, own_folder, root, settings, settings_alone};

/// Without a graphics card two long films beside each other would not be done in time.
fn one_after_the_other() -> MutexGuard<'static, ()> {
    static FILM: Mutex<()> = Mutex::new(());
    FILM.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where the save window of the system puts the film, and the names it was asked with.
fn answers(window: &mut Window, places: Vec<Option<PathBuf>>) -> Rc<RefCell<Vec<String>>> {
    let asked = Rc::new(RefCell::new(vec![]));
    let (keeps, places) = (Rc::clone(&asked), RefCell::new(places));
    window.harness.state_mut().film = Box::new(move |name| {
        keeps.borrow_mut().push(name.to_string());
        places.borrow_mut().remove(0)
    });
    asked
}

/// Runs until these words are in the window.
#[track_caller]
fn until_it_says(window: &mut Window, words: &str) {
    let start = Instant::now();
    while window.harness.query_by_label_contains(words).is_none() {
        assert!(
            start.elapsed() < Duration::from_secs(limit()),
            "never: {words}"
        );
        std::thread::sleep(Duration::from_millis(20));
        window.run(1);
    }
    window.run(1);
}

/// Opens the card and waits for its first picture.
#[track_caller]
fn open(window: &mut Window, button: &str) {
    window.press(button);
    until_it_says(window, " s, no sound");
    window.run(3);
}

/// Presses the cross of the window.
fn close(window: &mut Window) {
    let input = window.harness.input_mut();
    let root = eframe::egui::ViewportId::ROOT;
    let events = &mut input.viewports.entry(root).or_default().events;
    events.push(eframe::egui::ViewportEvent::Close);
    window.run(3);
}

fn files(folder: &Path) -> Vec<String> {
    let all = std::fs::read_dir(folder).unwrap();
    all.map(|f| f.unwrap().file_name().to_string_lossy().into())
        .collect()
}

fn component(name: &str, test: &str) -> PathBuf {
    let folder = own_folder(test).join(name);
    std::fs::create_dir_all(&folder).unwrap();
    for file in ["character.toml", "drawing.svg", "use.html"] {
        let from = root().join("components").join(name).join(file);
        if from.exists() {
            std::fs::copy(from, folder.join(file)).unwrap();
        }
    }
    folder
}

#[test]
fn a_character_is_saved_and_can_be_played() {
    let folder = copy_of("kirana", "movie");
    let out = own_folder("movies ñ");
    std::fs::create_dir_all(&out).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    window.without_fonts();
    let opened = Rc::new(RefCell::new(vec![]));
    let keeps = Rc::clone(&opened);
    window.harness.state_mut().browse = Box::new(move |a| keeps.borrow_mut().push(a.to_string()));
    let target = out.join("kirana 影片.mp4");
    let asked = answers(
        &mut window,
        vec![None, Some(target.clone()), Some(target.clone())],
    );

    window.picture("film-button");
    open(&mut window, "Film");
    window.picture("film-card");
    // Nobody has to choose anything: the movement in view, upright, about four seconds.
    window.harness.get_by_label_contains("MP4, 1080 x 1920");
    // Without a place there is no film, and what was chosen is still there.
    window.press("Save the film");
    assert_eq!(*asked.borrow(), ["kirana-idle.mp4"]);
    window.press("Walk");
    window.press("And then Attack");
    window.press("16:9");
    window.press("Dark");
    window.press("30");
    until_it_says(&mut window, "MP4, 1920 x 1080, ");
    until_it_says(&mut window, "once, ");
    window.run(3);
    window.picture("film-card-two");
    window.press("Leave out Walk");
    until_it_says(&mut window, " s, no sound");
    window.press("One time less");
    window.press("Save the film");
    assert_eq!(asked.borrow()[1], "kirana-attack.mp4");
    until_it_says(&mut window, "Saved ");
    window.picture("film-saved");
    assert_eq!(files(&out).len(), 1);
    assert_eq!(&std::fs::read(&target).unwrap()[4..8], b"ftyp");
    window.press("Play it");
    window.press("Show the folder");
    assert_eq!(opened.borrow().len(), 2);
    assert!(opened.borrow()[0].ends_with(".mp4"));
    window.press("Close");
    assert!(window.harness.query_by_label_contains("Saved ").is_none());

    // A long one is stopped, and the film that was there stays.
    let old = std::fs::read(&target).unwrap();
    open(&mut window, "Film");
    for _ in 0..40 {
        window.press("One time more");
    }
    window.press("Save the film");
    until_it_says(&mut window, "Saving ");
    window.picture("film-saving");
    // The editor goes on beside it, and says why the next film has to wait.
    window.press("Film");
    until_it_says(&mut window, "One film at a time");
    window.key(Key::Escape);
    // Closing the window waits for an answer.
    close(&mut window);
    window.picture("film-close");
    window.press("Go on saving");
    window.harness.get_by_label_contains("Saving ");
    window.press("Stop saving the film");
    until_it_says(&mut window, "Stopped. No film was saved.");
    assert_eq!(files(&out).len(), 1);
    assert_eq!(std::fs::read(&target).unwrap(), old);
    std::fs::remove_dir_all(&out).unwrap();
}

#[test]
fn a_folder_that_is_not_there_is_said_plainly() {
    let mut window = Window::open(Some(copy_of("oren", "movie-nowhere")));
    let nowhere = own_folder("nowhere").join("a.mp4");
    answers(&mut window, vec![Some(nowhere)]);
    open(&mut window, "Film");
    window.press("Save the film");
    until_it_says(
        &mut window,
        "No film was saved. The folder is not there any more.",
    );
    window.picture("film-failed");
}

#[test]
fn a_component_is_used_and_a_name_without_ending_gets_it() {
    let _one = one_after_the_other();
    let folder = component("button", "movie-ui");
    let mut window = Window::sized(Some(folder.clone()), vec2(1100.0, 720.0), 1.0);
    window.press("Try");
    window.picture("film-narrow");
    let first = folder.with_file_name("other");
    std::fs::write(folder.with_file_name("other.mp4"), "older").unwrap();
    let second = folder.with_file_name("a.film");
    let asked = answers(&mut window, vec![Some(first), Some(second.clone())]);
    open(&mut window, "Save as a film");
    window.picture("film-card-ui");
    let used = window.harness.get_by_label("Somebody uses it");
    assert_eq!(used.accesskit_node().toggled(), Some(Toggled::True));
    window.press("Show the pointer");
    window.press("30");
    window.press("1:1");
    window.press("Another colour");
    window.picture("film-colour");
    window.key(Key::Escape);
    window.press("Save the film");
    // The older film would be replaced without a word, so the save window comes again.
    assert_eq!(*asked.borrow(), ["button.mp4", "other.mp4"]);
    until_it_says(&mut window, "Saved ");
    assert!(folder.with_file_name("a.film.mp4").exists());
    assert_eq!(
        std::fs::read(folder.with_file_name("other.mp4")).unwrap(),
        b"older"
    );
    std::fs::remove_dir_all(own_folder("movie-ui")).unwrap();
}

/// What the card shows of the film. Behind the card the stage goes on.
fn preview(window: &mut Window) -> Vec<u8> {
    let place = window.harness.get_by_label("The first picture of the film");
    let r = place.rect();
    let [x, y, w, h] = [r.left(), r.top(), r.width(), r.height()].map(|n| n as u32);
    let picture = window.harness.render().unwrap();
    image::imageops::crop_imm(&picture, x, y, w, h)
        .to_image()
        .into_raw()
}

/// The seconds that the line beside the button names.
fn seconds(window: &Window) -> f64 {
    let says = window.harness.get_by_label_contains(" s, no sound");
    let says = says.accesskit_node();
    let says = says.value().or(says.label()).unwrap();
    let words: Vec<_> = says.split(' ').collect();
    let at = words.iter().position(|w| *w == "s,").unwrap();
    words[at - 1].parse().unwrap()
}

/// A window of somebody who has chosen how much moves by itself.
fn with_motion(word: &str, folder: &Path) -> Window {
    let _alone = settings_alone();
    std::fs::create_dir_all(settings()).unwrap();
    std::fs::write(settings().join("welcome.txt"), "shown").unwrap();
    std::fs::write(settings().join("version.txt"), env!("CARGO_PKG_VERSION")).unwrap();
    std::fs::write(settings().join("motion.txt"), word).unwrap();
    let window = Window::started(Some(folder.into()), vec2(1440.0, 900.0), 1.0);
    std::fs::remove_file(settings().join("motion.txt")).unwrap();
    window
}

#[test]
fn whoever_wants_less_motion_sees_the_way_in_half_done() {
    let _one = one_after_the_other();
    let mut window = with_motion("less", &copy_of("kirana", "movie-calm"));
    open(&mut window, "Film");
    window.press("Blur");
    window.run(30);
    let still = preview(&mut window);
    window.picture("film-card-calm");
    window.run(50);
    assert!(preview(&mut window) == still);
}

#[test]
fn the_way_in_and_out_is_seen_before_it_is_saved() {
    let _one = one_after_the_other();
    let folder = copy_of("kirana", "movie-soft");
    let mut window = with_motion("full", &folder);
    open(&mut window, "Film");
    // Nobody gets it who did not ask for it.
    let none = window.harness.get_by_label("None");
    assert_eq!(none.accesskit_node().toggled(), Some(Toggled::True));
    let plain = seconds(&window);
    window.press("Blur");
    assert!((seconds(&window) - plain - 1.0).abs() < 0.11);
    // It comes in before the eyes of whoever chose it.
    let mut different = std::collections::HashSet::new();
    for i in 0..14 {
        window.run(5);
        if i == 0 {
            window.picture("film-card-soft");
        }
        different.insert(preview(&mut window));
    }
    assert!(different.len() > 4, "{}", different.len());
    window.press("1:1");
    window.press("30");
    let target = folder.with_file_name("soft.mp4");
    answers(&mut window, vec![Some(target.clone())]);
    let long = seconds(&window);
    window.press("Save the film");
    until_it_says(&mut window, "Saved ");
    // The number of pictures stands behind the name of the table of their lengths.
    let film = std::fs::read(&target).unwrap();
    let at = film.windows(4).position(|w| w == b"stsz").unwrap() + 12;
    let count = u32::from_be_bytes(film[at..at + 4].try_into().unwrap());
    assert!((f64::from(count) / 30.0 - long).abs() < 0.07, "{count}");
}

#[test]
fn a_drawing_and_a_finished_file_have_a_way_too() {
    let folder = own_folder("movie-drawing").join("leaf");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::copy(
        root().join("components/heart/drawing.svg"),
        folder.join("drawing.svg"),
    )
    .unwrap();
    let mut window = Window::open(Some(folder.clone()));
    open(&mut window, "Film");
    window
        .harness
        .get_by_label_contains("This is just a drawing");
    window.picture("film-card-drawing");
    let target = folder.with_file_name("leaf.mp4");
    answers(&mut window, vec![Some(target.clone())]);
    window.press("Save the film");
    until_it_says(&mut window, "Saved ");
    assert!(target.exists());
    std::fs::remove_dir_all(own_folder("movie-drawing")).unwrap();

    let mut window = Window::open(Some(root().join("godot/characters/jalak.bonekit")));
    window.picture("film-finished-file");
    open(&mut window, "Save as a film");
    window.press("Not now");
    assert!(window.harness.query_by_label("Save the film").is_none());
}

/// Seconds until something has to be there. Windows paints slowly without a graphics card.
fn limit() -> u64 {
    if cfg!(windows) { 240 } else { 30 }
}
