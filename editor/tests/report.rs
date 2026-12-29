//! Reports about a problem, and what a crash leaves behind.
#![allow(
    clippy::disallowed_types,
    unused_imports,
    reason = "the real program is started, and not on every system"
)]

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use eframe::egui::{Key, Modifiers, Role, vec2};
use egui_kittest::kittest::{NodeT, Queryable};

mod kit;
use kit::{Window, copy_of, root};

const LINE: &str = "The editor closed unexpectedly last time";
const SLOW: &str = "This window is slow because the processor paints it. What helps: a graphics driver, or working without remote desktop";
const NAME: &str = "Report a problem";
const LAPTOP: [f32; 2] = [1440.0, 900.0];
const SMALL: [f32; 2] = [960.0, 634.0];

/// The crash of one test is not offered to the window of another.
fn alone() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn there(window: &Window, name: &str) -> bool {
    window.harness.query_by_label(name).is_some()
}

fn value(window: &Window, name: &str) -> String {
    let fields = window.harness.query_all_by_label(name);
    // The words beside a field have its name too.
    let fields = fields.filter(|f| f.accesskit_node().role() != Role::Label);
    let mut values = fields.filter_map(|f| f.accesskit_node().value());
    values.next().unwrap_or_default()
}

/// What is opened in the browser or the mail program goes into this list.
fn listen(window: &mut Window) -> Rc<RefCell<Vec<String>>> {
    let all = Rc::new(RefCell::new(vec![]));
    let list = all.clone();
    window.harness.state_mut().browse = Box::new(move |a| list.borrow_mut().push(a.into()));
    all
}

/// Starts the real program and lets it crash in the way that a released one does not have.
#[cfg(debug_assertions)]
fn crash(settings: &Path, why: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_bonekit-editor"))
        .env("BONEKIT_EDITOR_SETTINGS", settings)
        .env("BONEKIT_EDITOR_CRASH", why)
        .envs([("HOME", "/home/zebulon"), ("USERPROFILE", "/home/zebulon")])
        .envs([("USER", "zebulon"), ("USERNAME", "zebulon")])
        .output()
        .unwrap()
}

#[cfg(debug_assertions)]
#[test]
fn a_crash_is_written_down_and_not_hidden() {
    let settings = kit::own_folder("crash").join("not there yet");
    let why = "it broke for zebulon at /home/zebulon/Secret Game/grumbold.svg: too large";
    let said = crash(&settings, why);
    assert!(!said.status.success());
    let seen = String::from_utf8_lossy(&said.stderr);
    assert!(seen.contains("it broke for zebulon"), "{seen}");
    let text = std::fs::read_to_string(settings.join("crash.txt")).unwrap();
    let line = |name: &str| {
        let mut lines = text.lines().filter_map(|l| l.split_once(": "));
        lines.find(|l| l.0 == name).map(|l| l.1).unwrap()
    };
    assert_eq!(line("message"), "it broke for ~ at [path]: too large");
    assert_eq!(line("version"), env!("CARGO_PKG_VERSION"));
    assert!(line("place").starts_with("src/main.rs:"), "{text}");
    assert!(line("time").ends_with(" UTC") && !line("system").is_empty());
    std::fs::remove_dir_all(settings.parent().unwrap()).unwrap();
}

#[test]
fn a_crash_is_offered_once() {
    let _alone = alone();
    let folder = kit::settings();
    #[cfg(debug_assertions)]
    assert!(!crash(&folder, "it broke on purpose").status.success());
    #[cfg(not(debug_assertions))]
    std::fs::write(folder.join("crash.txt"), "message: it broke on purpose").unwrap();
    for (size, name) in [(LAPTOP, "laptop"), (SMALL, "small")] {
        let kept = std::fs::read(folder.join("crash.txt")).unwrap();
        let mut window = Window::sized(None, size.into(), 2.0);
        assert!(there(&window, LINE));
        window.picture(&format!("report-line-{name}"));
        window.press("Report");
        assert!(!there(&window, LINE), "it was answered");
        assert!(value(&window, "Last error").contains("message: it broke on purpose"));
        window.picture(&format!("report-crash-{name}"));
        assert!(
            !there(&Window::open(None), LINE),
            "another start asks again"
        );
        std::fs::write(folder.join("crash.txt"), kept).unwrap();
    }
    // Over a character, where the points of the drawing still lie under the pointer.
    // A copy, because what is pulled here and not saved is put aside in the folder.
    let kirana = copy_of("kirana", "report-line");
    let mut window = Window::open(Some(kirana.clone()));
    assert!(there(&window, LINE));
    let line = window.harness.get_by_label("Dismiss").rect();
    let below = window.harness.get_by_label("Joints").rect();
    assert!(line.bottom() < below.top(), "it lies over the bar");
    window.press("Joints");
    window.picture("report-line-character");
    let before = window.text();
    let elbow = window.spot("an_l");
    window.pull(elbow, vec2(-12.0, 9.0));
    window.release(elbow + vec2(-12.0, 9.0));
    assert_ne!(window.text(), before, "the point was not where it is shown");
    window.press("Dismiss");
    assert!(!there(&window, LINE) && !there(&window, "Copy"));
    assert!(!there(&Window::open(None), LINE));
    assert!(
        folder.join("last-crash.txt").is_file(),
        "it can still be read"
    );
    drop(window);
    std::fs::remove_dir_all(kirana.parent().unwrap()).unwrap();
}

#[test]
fn a_slow_window_says_why_once() {
    let _alone = alone();
    let said = kit::settings().join("slow.txt");
    let _ = std::fs::remove_file(&said);
    let [quick, slow] = [60, 400].map(Duration::from_millis);
    let mut window = Window::sized(None, SMALL.into(), 2.0);
    let painted = |window: &mut Window, by_processor, all: &[Duration]| {
        for took in all {
            window.harness.state().painted(by_processor, *took);
        }
        window.run(2);
        there(window, SLOW)
    };
    assert!(!painted(&mut window, false, &[slow; 20]), "a graphics card");
    assert!(!painted(&mut window, true, &[quick; 20]), "quick enough");
    let hiccup = [slow, slow, slow, quick, slow, slow, slow, slow, slow];
    assert!(!painted(&mut window, true, &hiccup), "only a hiccup");
    assert!(!said.exists());
    assert!(painted(&mut window, true, &[slow; 8]));
    window.picture("slow-line-small");
    let words = window.harness.get_by_label(SLOW).rect();
    let dismiss = window.harness.get_by_label("Dismiss").rect();
    assert!(words.right() < dismiss.left() && dismiss.right() < SMALL[0]);
    window.press("Dismiss");
    assert!(!there(&window, SLOW));
    assert!(!painted(&mut window, true, &[slow; 20]), "it was said");
    let mut window = Window::open(None);
    assert!(!painted(&mut window, true, &[slow; 20]), "another start");
    std::fs::remove_file(&said).unwrap();

    // The line after a crash comes first, and this one is not lost.
    let crash = kit::settings().join("crash.txt");
    std::fs::write(&crash, "message: it broke on purpose").unwrap();
    let mut window = Window::open(None);
    assert!(there(&window, LINE));
    assert!(!painted(&mut window, true, &[slow; 8]));
    assert!(!said.exists(), "nobody has seen it");
    // Where it cannot be remembered, it is still said once in this window.
    std::fs::create_dir(&said).unwrap();
    window.press("Dismiss");
    assert!(painted(&mut window, true, &[slow; 8]));
    window.press("Dismiss");
    assert!(!painted(&mut window, true, &[slow; 20]), "it was said");
    std::fs::remove_dir(said).unwrap();
}

#[test]
fn a_broken_file_of_a_crash_does_no_harm() {
    let _alone = alone();
    let file = kit::settings().join("crash.txt");
    std::fs::create_dir_all(kit::settings()).unwrap();
    let broken: [&[u8]; 4] = [
        b"",
        b"time: 2026-12-",
        b"\xff\xc3\x00\x1b[31m",
        &[0xc3; 99_999],
    ];
    for bytes in broken {
        std::fs::write(&file, bytes).unwrap();
        let mut window = Window::open(None);
        window.press("Report");
        window.press("Copy");
        window.press("Close");
        assert!(!there(&Window::open(None), LINE), "{} bytes", bytes.len());
    }
    std::fs::create_dir(&file).unwrap();
    Window::open(None);
    std::fs::remove_dir(&file).unwrap();
}

#[test]
fn a_report_goes_out_in_three_ways_and_only_by_the_person() {
    let _alone = alone();
    let mut window = Window::open(None);
    let opened = listen(&mut window);
    window.press(NAME);
    // The field has the keyboard.
    let words = "Café #1 & 100%";
    window
        .harness
        .event(eframe::egui::Event::Text(words.into()));
    window.run(3);
    assert_eq!(value(&window, "What happened?"), words);
    assert_eq!(value(&window, "Version"), env!("CARGO_PKG_VERSION"));
    assert!(!value(&window, "System").is_empty() && !value(&window, "Graphics").is_empty());
    assert!(opened.borrow().is_empty());
    window.press("Open on GitHub");
    window.press("Write an e-mail");
    let all = opened.borrow().clone();
    assert_eq!(all.len(), 2);
    assert!(all[0].starts_with("https://github.com/mangerik/bonekit/issues/new?template=bug.yml"));
    assert!(all[1].starts_with("mailto:erik@bonekit.com?"));
    let coded = "Caf%C3%A9%20%231%20%26%20100%25";
    assert!(all.iter().all(|a| a.contains(coded)), "{all:?}");
    window.harness.get_by_label("Copy").click();
    window.run(1);
    let copied = window.copied();
    window.run(1);
    let copied = copied
        .or(window.copied())
        .expect("the text is on the clipboard");
    assert!(copied.contains(words) && copied.contains("Version: "));
    // What was written is still there after the key that closes it.
    window.key(Key::Escape);
    assert!(!there(&window, "Copy"));
    window.press(NAME);
    assert_eq!(value(&window, "What happened?"), words);
}

#[test]
fn it_is_found_in_the_settings_and_at_an_open_character() {
    let _alone = alone();
    let folder = copy_of("kirana", "report");
    let mut window = Window::open(Some(folder.clone()));
    let home = std::env::home_dir().unwrap();
    let pasted = format!("I saved {}", home.join("x").display());
    window.press("Open");
    window.press(NAME);
    window.harness.event(eframe::egui::Event::Paste(pasted));
    window.run(3);
    let says = value(&window, "What happened?");
    assert!(says.starts_with("I saved ~"), "{says}");
    window.harness.get_by_label("Copy").click();
    window.run(1);
    let copied = window.copied();
    window.run(1);
    let copied = copied.or(window.copied()).unwrap();
    assert!(!copied.contains("kirana"), "{copied}");
    window.press("Close");
    window.command(Modifiers::COMMAND, Key::Comma);
    window.press("About");
    window.picture("report-about");
    window.press(NAME);
    assert!(there(&window, "Open on GitHub"));
    // The keys of the window wait for the card.
    window.command(Modifiers::COMMAND, Key::Comma);
    window.press("Close");
    assert!(there(&window, "Shortcuts"));
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

/// Nobody compares these pictures.
#[test]
fn paints_the_card() {
    let _alone = alone();
    for (size, name) in [(LAPTOP, "laptop"), (SMALL, "small")] {
        let mut window = Window::sized(Some(root().join("characters")), size.into(), 2.0);
        listen(&mut window);
        window.press(NAME);
        window.picture(&format!("report-{name}"));
        let long = "I pressed Save and the window was gone.\n".repeat(60);
        window.harness.event(eframe::egui::Event::Text(long));
        window.run(3);
        window.press("Open on GitHub");
        window.picture(&format!("report-{name}-long"));
    }
}

/// On a system without a screen, or without a way of drawing that the editor was told to take.
#[cfg(any(windows, target_os = "linux"))]
fn without_a_window(folder: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_bonekit-editor"));
    command
        .env("BONEKIT_EDITOR_SETTINGS", folder)
        .env("WGPU_BACKEND", "metal")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAYLAND_SOCKET")
        .stderr(std::process::Stdio::piped());
    command
}

/// A stand-in for zenity writes down what it is asked to show.
#[cfg(target_os = "linux")]
#[test]
fn a_box_says_that_there_is_no_window() {
    use std::os::unix::fs::PermissionsExt;
    let folder: PathBuf = kit::own_folder("box");
    std::fs::create_dir_all(&folder).unwrap();
    let (program, shown) = (folder.join("zenity"), folder.join("shown"));
    let script = format!("#!/bin/sh\nprintf '%s\\n' \"$@\" >'{}'\n", shown.display());
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, PermissionsExt::from_mode(0o755)).unwrap();
    let path = format!("{}:/usr/bin:/bin", folder.display());
    let said = without_a_window(&folder)
        .env("PATH", path)
        .output()
        .unwrap();
    assert_eq!(said.status.code(), Some(1));
    let seen = String::from_utf8_lossy(&said.stderr).into_owned();
    let shown = std::fs::read_to_string(shown).unwrap();
    for text in [seen, shown] {
        for part in [
            "cannot open its window",
            "newest driver",
            "erik@bonekit.com",
        ] {
            assert!(text.contains(part), "{text}");
        }
    }
    // Without zenity the terminal still says it.
    let said = without_a_window(&folder)
        .env("PATH", "/nowhere")
        .output()
        .unwrap();
    assert_eq!(said.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&said.stderr).contains("newest driver"));
    std::fs::remove_dir_all(folder).unwrap();
}

#[cfg(windows)]
#[test]
fn a_box_says_that_there_is_no_window() {
    use std::time::{Duration, Instant};
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_CLOSE};
    let folder: PathBuf = kit::own_folder("box");
    std::fs::create_dir_all(&folder).unwrap();
    let mut child = without_a_window(&folder).spawn().unwrap();
    let title = "Bonekit Editor cannot open its window\0".encode_utf16();
    let title: Vec<u16> = title.collect();
    let start = Instant::now();
    let found = loop {
        // SAFETY: the title ends with a zero, and any class of window will do.
        let found = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
        if !found.is_null() || start.elapsed() > Duration::from_secs(60) {
            break found;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    if found.is_null() {
        let _ = child.kill();
        let said = child.wait_with_output().unwrap();
        panic!("no box: {}", String::from_utf8_lossy(&said.stderr));
    }
    // SAFETY: a message to a window that may be gone does nothing.
    unsafe { PostMessageW(found, WM_CLOSE, 0, 0) };
    let said = child.wait_with_output().unwrap();
    assert_eq!(said.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&said.stderr).contains("newest driver"));
    std::fs::remove_dir_all(folder).unwrap();
}
