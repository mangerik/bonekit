//! The button of a newer version, its card and the dog, in the real window without a screen. A script stands in for
//! `bonekit-ai`; what that does by itself is tested by tests/update.sh, and both together by .github/workflows/update.yml.
#![cfg(unix)]

mod kit;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use eframe::egui::{Key, Vec2, pos2, vec2};
use egui_kittest::kittest::Queryable;
use kit::{Window, settings};
use serde_json::{Value, json};

const SIZE: Vec2 = vec2(1440.0, 900.0);
const NEW: &str = "9.0.0-alpha.16";
const BYTES: u64 = 18_000_000;

const BY_HAND: &str = "Fetch it by hand from its page";

/// All of them use the same settings, and so one place for the update.
static ONE: Mutex<()> = Mutex::new(());

/// The stand-in answers from the files in its folder: `look` at once, and `fetch-1`, `fetch-2` and so on as they come.
struct Place {
    top: PathBuf,
    _one: MutexGuard<'static, ()>,
}

impl Place {
    fn new(test: &str) -> Place {
        let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let top = kit::own_folder(&format!("update-{test}"));
        let _ = std::fs::remove_dir_all(&top);
        std::fs::create_dir_all(top.join("programs")).unwrap();
        for name in ["update", "updates.txt", "looked-for-updates.txt"] {
            let old = settings().join(name);
            let _ = std::fs::remove_file(&old);
            let _ = std::fs::remove_dir_all(old);
        }
        let text = format!(
            r#"#!/bin/sh
cd '{}' || exit 1
echo "$2" >>asked
case "$2" in
look | known) cat look ;;
fetch)
	n=1
	while [ ! -f end ]; do
		if [ -f "fetch-$n" ]; then cat "fetch-$n"; rm "fetch-$n"; n=$((n + 1)); else sleep 0.02; fi
	done
	rm end ;;
install) cat install; cat >heard; echo gone >>heard ;;
esac
"#,
            top.display()
        );
        let program = top.join("programs/bonekit-ai");
        std::fs::write(&program, text).unwrap();
        let may = std::os::unix::fs::PermissionsExt::from_mode(0o755);
        std::fs::set_permissions(&program, may).unwrap();
        let place = Place { top, _one: one };
        place.says(
            "install",
            &[json!({ "event": "ready", "version": NEW })],
            true,
        );
        place.news(json!({}));
        place
    }

    /// In one step, so that nobody reads half of it.
    fn says(&self, file: &str, lines: &[Value], ends: bool) {
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        std::fs::write(self.top.join("half"), text).unwrap();
        std::fs::rename(self.top.join("half"), self.top.join(file)).unwrap();
        if ends && file.starts_with("fetch") {
            while self.top.join(file).exists() {
                std::thread::sleep(Duration::from_millis(5));
            }
            std::fs::write(self.top.join("end"), "").unwrap();
        }
    }

    fn news(&self, more: Value) {
        let mut news = json!({ "event": "news", "version": NEW, "bytes": BYTES, "here": false, "trouble": null });
        for (name, value) in more.as_object().unwrap() {
            news[name] = value.clone();
        }
        self.says("look", &[news], true);
    }

    fn here(&self, n: usize, part: f64) {
        let bytes = (BYTES as f64 * part) as u64;
        let line = json!({ "event": "fetching", "bytes": bytes, "of": BYTES });
        self.says(&format!("fetch-{n}"), &[line], false);
    }

    fn asked(&self) -> String {
        let asked = std::fs::read_to_string(self.top.join("asked")).unwrap_or_default();
        asked.lines().collect::<Vec<_>>().join(" ")
    }

    fn window(&self, character: Option<PathBuf>) -> Window {
        let mut window = Window::sized(character, SIZE, 1.0);
        window.settle();
        self.look(&mut window);
        window
    }

    fn look(&self, window: &mut Window) {
        let ctx = window.harness.ctx.clone();
        let program = self.top.join("programs/bonekit-ai");
        window
            .harness
            .state_mut()
            .look_for_updates_with(program, &ctx);
        window.run(2);
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        std::fs::write(self.top.join("end"), "").unwrap();
        std::thread::sleep(Duration::from_millis(60));
        let _ = std::fs::remove_dir_all(&self.top);
    }
}

fn there(window: &Window, name: &str) -> bool {
    window.harness.query_by_label_contains(name).is_some()
}

#[track_caller]
fn wait(window: &mut Window, name: &str) {
    let start = Instant::now();
    while !there(window, name) {
        assert!(start.elapsed() < Duration::from_secs(20), "no {name}");
        std::thread::sleep(Duration::from_millis(10));
        window.run(1);
    }
    window.run(2);
}

fn click(window: &mut Window, at: eframe::egui::Pos2) {
    window.harness.hover_at(at);
    window.run(1);
    window.harness.drag_at(at);
    window.run(1);
    window.harness.drop_at(at);
    window.run(1);
}

fn closes(window: &Window) -> bool {
    let commands = window.harness.output().viewport_output.values();
    let mut commands = commands.flat_map(|v| &v.commands);
    commands.any(|c| matches!(c, eframe::egui::ViewportCommand::Close))
}

fn kirana(place: &Path) -> PathBuf {
    let folder = place.join("my-game/kirana");
    std::fs::create_dir_all(&folder).unwrap();
    for file in ["character.toml", "drawing.svg"] {
        let from = kit::root().join("characters/kirana").join(file);
        std::fs::copy(from, folder.join(file)).unwrap();
    }
    folder
}

#[test]
fn from_the_button_to_the_end_of_the_window() {
    let place = Place::new("whole");
    let folder = kirana(&place.top);
    let mut window = place.window(Some(folder.clone()));
    wait(&mut window, "Update to Bonekit alpha.16");
    window.run(10);
    window.picture("update-1-button");
    window.harness.hover_at(pos2(1390.0, 17.0));
    window.run(60);
    wait(&mut window, "Click to download it, 18 MB");
    window.picture("update-2-tip");

    // One click and it runs.
    window.press("Update to Bonekit alpha.16");
    wait(&mut window, "Downloading Bonekit alpha.16");
    place.here(1, 0.0);
    window.run(20);
    window.picture("update-3-begins");
    place.here(2, 0.42);
    wait(&mut window, "Update, 42%");
    window.run(60);
    window.picture("update-4-downloads");
    // He is stroked, and his eyes follow.
    window.harness.hover_at(pos2(1260.0, 90.0));
    window.run(40);
    window.picture("update-5-stroked");
    // A click beside the card closes it, and the button goes on.
    click(&mut window, pos2(700.0, 300.0));
    window.run(3);
    assert!(!there(&window, "Downloading Bonekit"));
    place.here(3, 0.5);
    wait(&mut window, "Update, 50%");
    window.press("Update, 50%");
    assert!(there(&window, "Downloading Bonekit"));

    // The line is cut.
    let cut = json!({ "event": "error", "error": "unreachable", "error_description": "No internet. Bonekit goes on where it stopped." });
    place.says("fetch-4", &[cut], true);
    wait(&mut window, "The download has stopped. No internet.");
    window.run(70);
    window.picture("update-6-no-internet");
    window.press("Try again");
    place.here(1, 1.0);
    let done = json!({ "event": "fetched", "version": NEW });
    place.says("fetch-2", &[done], true);
    wait(
        &mut window,
        "Bonekit alpha.16 is ready. Your work is saved first.",
    );
    window.run(80);
    window.picture("update-7-ready");
    assert_eq!(place.asked(), "look fetch fetch");

    window.press("Later");
    window.run(50);
    window.picture("update-8-later");
    window.run(80);
    assert!(!there(&window, "is ready") && there(&window, "Install update"));
    window.picture("update-9-after-later");

    // What was changed and not saved is on the disk before anything else happens.
    window.press("Install update");
    let text = window
        .text()
        .replacen("[character]", "[character]\n# not saved", 1);
    std::fs::write(folder.join("character.toml"), &text).unwrap();
    window.until(|app| app.document().unwrap().text.contains("# not saved"));
    window.harness.event(eframe::egui::Event::PointerGone);
    window.command(eframe::egui::Modifiers::COMMAND, Key::Z);
    assert!(
        !window.text().contains("# not saved")
            && window.harness.state().document().unwrap().unsaved()
    );
    if !there(&window, "Install now") {
        window.press("Install update");
    }
    window.press("Install now");
    let start = Instant::now();
    while !settings().join("update").exists() || place.asked().split(' ').count() < 4 {
        assert!(start.elapsed() < Duration::from_secs(20));
        window.run(1);
    }
    let mut pictures = 0;
    while !closes(&window) {
        window.run(1);
        pictures += 1;
        if pictures % 7 == 0 && pictures < 40 {
            window.picture(&format!("update-run-{:02}", pictures / 7));
        }
        assert!(start.elapsed() < Duration::from_secs(20), "it never closes");
    }
    let kept = std::fs::read_to_string(folder.join("character.unsaved.toml")).unwrap();
    assert_eq!(kept, window.text());
    let heard = || std::fs::read_to_string(place.top.join("heard")).unwrap_or_default();
    while !heard().contains("go") {
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(10));
    }
    // Its input ends with this program, not before.
    assert_eq!(heard(), "{\"go\":true}\n");
}

#[test]
fn what_stands_in_the_way_is_said() {
    let place = Place::new("way");
    place.news(json!({ "here": true }));
    let mut window = place.window(None);
    // It is here since yesterday: nobody is asked again.
    wait(&mut window, "Install update");
    window.run(30);
    assert!(!there(&window, "Install now"));
    window.press("Install update");
    // A second window of the same copy.
    let mut second = Window::sized(None, SIZE, 1.0);
    place.look(&mut second);
    window.press("Install now");
    wait(
        &mut window,
        "Another window of Bonekit is open. Close it first.",
    );
    window.picture("update-another-window");
    drop(second);
    // The helper refuses.
    let no = json!({ "event": "error", "error": "not_allowed", "error_description": "Nothing was changed, because the password was not given." });
    place.says("install", &[no], true);
    window.press("Install now");
    wait(&mut window, "The update did not work. Nothing was changed");
    window.run(60);
    window.picture("update-failed");
    assert!(there(&window, BY_HAND));
    assert!(!closes(&window));
}

#[test]
fn a_copy_that_cannot_be_replaced_is_only_told() {
    let place = Place::new("told");
    place.news(json!({ "bytes": null }));
    let mut window = place.window(None);
    let opened = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
    let page = opened.clone();
    window.harness.state_mut().browse = Box::new(move |a| *page.borrow_mut() = a.into());
    wait(&mut window, "Update to Bonekit");
    window.press("Update to Bonekit alpha.16");
    wait(
        &mut window,
        "This copy does not come from a file of Bonekit",
    );
    window.run(20);
    window.picture("update-not-ours");
    window.press("What is new");
    let page = "https://github.com/mangerik/bonekit/releases/tag/v9.0.0-alpha.16";
    assert_eq!(*opened.borrow(), page);
    window.key(Key::Escape);
    assert!(!there(&window, "What is new"));
    drop(window);
    let why = "Bonekit lies in a folder that you may not change.";
    place.news(json!({ "trouble": why }));
    let mut window = place.window(None);
    // The day is not over: only what was said last is looked at.
    wait(&mut window, "Update to Bonekit");
    assert_eq!(place.asked(), "look known");
    window.press("Update to Bonekit alpha.16");
    wait(&mut window, why);
}

#[test]
fn no_news_is_not_seen_and_the_switch_holds() {
    let place = Place::new("none");
    let no =
        json!({ "event": "error", "error": "unreachable", "error_description": "No internet." });
    place.says("look", &[no], true);
    let mut window = place.window(None);
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(600) {
        window.run(1);
    }
    assert_eq!(place.asked(), "look");
    assert!(!there(&window, "Update") && !there(&window, "internet"));
    // The settings say it, and look when they are asked.
    window.press("Settings");
    window.press("About");
    wait(&mut window, "No internet.");
    window.picture("update-settings");
    place.says("look", &[json!({ "event": "no_news" })], true);
    window.press("Look now");
    wait(&mut window, "This is the newest version");
    window.press("Look for new versions");
    assert_eq!(
        std::fs::read_to_string(settings().join("updates.txt")).unwrap(),
        "off"
    );
    drop(window);
    let mut window = place.window(None);
    window.run(40);
    assert_eq!(place.asked(), "look look");
}

#[test]
fn after_the_update_it_is_said_once() {
    let own = env!("CARGO_PKG_VERSION");
    let place = Place::new("once");
    place.says("look", &[json!({ "event": "no_news" })], true);
    let folder = settings().join("update");
    // After one that worked, the card with what is new says it: see tests/news.rs.
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("told.txt"), format!("done\n{own}\n")).unwrap();
    std::fs::write(settings().join("welcome.txt"), "shown").unwrap();
    std::fs::write(settings().join("version.txt"), "0.1.0-alpha.16").unwrap();
    for shown in [true, false] {
        let mut window = Window::started(None, SIZE, 1.0);
        place.look(&mut window);
        window.run(20);
        assert_eq!(there(&window, "Got it"), shown);
        assert_eq!(
            there(&window, &format!("Now {own}. You had 0.1.0-alpha.16.")),
            shown
        );
        assert!(!folder.exists());
        if shown {
            window.picture("update-told-done");
            window.press("Got it");
        }
    }
    let told = format!(
        "failed\n{NEW}\nmacOS did not allow Bonekit to replace the app. The old version is still there.\n"
    );
    let says = "The update did not work. macOS did not allow Bonekit to replace the app. The old version is still there.";
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("told.txt"), &told).unwrap();
    let mut window = place.window(None);
    wait(&mut window, says);
    window.run(20);
    window.picture("update-told-not-done");
    assert!(!folder.exists());
    // From there it can be fetched by hand.
    let opened = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
    let page = opened.clone();
    window.harness.state_mut().browse = Box::new(move |a| *page.borrow_mut() = a.into());
    window.press(BY_HAND);
    let page = format!("https://github.com/mangerik/bonekit/releases/tag/v{NEW}");
    assert_eq!(*opened.borrow(), page);
    click(&mut window, pos2(700.0, 500.0));
    window.run(3);
    assert!(!there(&window, says));
    drop(window);
    let mut window = place.window(None);
    window.run(10);
    assert!(!there(&window, says));
}

#[test]
fn with_less_motion_he_stands_still() {
    let place = Place::new("calm");
    std::fs::write(settings().join("motion.txt"), "less").unwrap();
    let mut window = place.window(None);
    std::fs::remove_file(settings().join("motion.txt")).unwrap();
    wait(&mut window, "Update to Bonekit");
    window.press("Update to Bonekit alpha.16");
    place.here(1, 0.6);
    wait(&mut window, "Update, 60%");
    window.run(60);
    let one = window.harness.render().unwrap();
    window.picture("update-less-motion");
    window.run(37);
    assert!(one == window.harness.render().unwrap(), "something moves");
}

/// Neither the button nor a dog that nobody looks at asks for another picture.
#[test]
fn at_rest_nothing_is_painted_for_it() {
    let place = Place::new("rest");
    place.news(json!({ "here": true }));
    let mut window = Window::sized(Some(kirana(&place.top)), SIZE, 1.0);
    window.press("Draw");
    window.settle();
    let again = |window: &mut Window| {
        window.run(3);
        let all = window.harness.output().viewport_output.values();
        all.map(|v| v.repaint_delay).min().unwrap()
    };
    window.run(120);
    let before = again(&mut window);
    // It looks for changes of the files now and then.
    assert!(before > Duration::from_millis(200), "{before:?}");
    place.look(&mut window);
    wait(&mut window, "Install update");
    window.run(120);
    let with = again(&mut window);
    assert!(with >= before, "{with:?} with the button");
    window.press("Install update");
    wait(&mut window, "Bonekit alpha.16 is ready");
    // The pointer stays on the button, longer than they are given.
    window.run(60 * 25);
    let open = again(&mut window);
    assert!(open >= before, "{open:?} with the card");
}
