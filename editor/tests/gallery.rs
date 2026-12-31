//! Sharing a piece in the real window without a screen. A script stands in for `bonekit-ai`; what that does by itself is
//! tested by crates/ai/tests/gallery.rs, and both together below, where somebody has built it.
#![cfg(unix)]
#![allow(clippy::disallowed_types)]

mod kit;
#[path = "../../tests/gallery/server.rs"]
mod server;

use std::path::{Path, PathBuf};
use std::sync::{RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::{Duration, Instant};

use bonekit_core::gate;
use eframe::egui::accesskit::Role;
use eframe::egui::{Key, Vec2, vec2};
use egui_kittest::kittest::Queryable;
use kit::own;
use kit::{Window, settings};
use serde_json::{Value, json};

const SIZE: Vec2 = vec2(1440.0, 900.0);
const LEAST: Vec2 = vec2(960.0, 635.0);

/// All tests here share the settings. While one turns the daily look on, no other may begin a window.
static SWITCH: RwLock<()> = RwLock::new(());

enum Turn {
    With(#[allow(dead_code)] RwLockReadGuard<'static, ()>),
    Alone(#[allow(dead_code)] RwLockWriteGuard<'static, ()>),
}

/// The stand-in answers with the file of the name of its order, once there is no file `hold`.
struct Place {
    top: PathBuf,
    _turn: Turn,
}

impl Place {
    fn new(test: &str) -> Place {
        let turn = SWITCH.read().unwrap_or_else(|e| e.into_inner());
        Place::on(test, Turn::With(turn))
    }

    fn alone(test: &str) -> Place {
        let turn = SWITCH.write().unwrap_or_else(|e| e.into_inner());
        Place::on(test, Turn::Alone(turn))
    }

    fn on(test: &str, turn: Turn) -> Place {
        let top = kit::own_folder(&format!("gallery-{test}"));
        let _ = own::remove(&top);
        std::fs::create_dir_all(top.join("programs")).unwrap();
        let text = format!(
            r#"#!/bin/sh
cd '{}' || exit 1
echo "$*" >>asked
if [ "$2" = files ]; then
  known=; if [ "$3" = --known ]; then known=1; shift; fi
  name=$3; shift 3
  if [ -n "$known" ] && [ -f new-here ]; then
    for id in "$@"; do echo "{{\"event\":\"no_file\",\"id\":\"$id\",\"name\":\"$name\",\"why\":\"not_here\"}}"; done
    exit
  fi
  if [ -f offline ]; then cat offline; exit 1; fi
  for id in "$@"; do
    if [ -f "files/$id/$name" ]; then
      echo "{{\"event\":\"file\",\"id\":\"$id\",\"name\":\"$name\",\"path\":\"$PWD/files/$id/$name\"}}"
    else echo "{{\"event\":\"no_file\",\"id\":\"$id\",\"name\":\"$name\",\"why\":\"gone\"}}"; fi
  done
  exit
fi
if [ "$*" = "gallery list --known" ]; then cat known; exit; fi
if [ "$2" = list ] && [ -f offline ]; then cat offline; exit 1; fi
if [ "$2" = send ]; then IFS= read -r line; printf '%s' "$line" >body; fi
while [ -f hold ] && [ "$2" != mine ]; do sleep 0.02; done
if [ -f "$2" ]; then cat "$2"; fi
"#,
            top.display()
        );
        let program = top.join("programs/bonekit-ai");
        script(&program, &text);
        let place = Place { top, _turn: turn };
        place.says(
            "mine",
            json!({ "event": "mine", "asked": false, "pieces": [] }),
        );
        place
    }

    fn says(&self, order: &str, line: Value) {
        std::fs::write(self.top.join("half"), format!("{line}\n")).unwrap();
        std::fs::rename(self.top.join("half"), self.top.join(order)).unwrap();
    }

    fn holds(&self, yes: bool) {
        match yes {
            true => std::fs::write(self.top.join("hold"), "").unwrap(),
            false => std::fs::remove_file(self.top.join("hold")).unwrap(),
        }
    }

    fn body(&self) -> Value {
        let text = std::fs::read_to_string(self.top.join("body")).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    fn asked(&self) -> Vec<String> {
        let asked = std::fs::read_to_string(self.top.join("asked")).unwrap_or_default();
        asked.lines().map(Into::into).collect()
    }

    /// A folder with a copy of this one.
    fn copy(&self, from: &str, name: &str) -> PathBuf {
        let folder = self.top.join("my-game").join(name);
        std::fs::create_dir_all(&folder).unwrap();
        for file in ["character.toml", "drawing.svg"] {
            let from = kit::root().join(from).join(file);
            std::fs::copy(from, folder.join(file)).unwrap();
        }
        folder
    }

    fn window(&self, piece: &Path, size: Vec2) -> Window {
        // The name of the last one that was sent.
        let _ = std::fs::remove_file(settings().join("maker.txt"));
        let mut window = Window::sized(Some(piece.into()), size, 1.0);
        self.show(&mut window);
        window
    }

    fn show(&self, window: &mut Window) {
        let ctx = window.harness.ctx.clone();
        let program = self.top.join("programs/bonekit-ai");
        let editor = self.top.join("programs/editor");
        let editor = match editor.exists() {
            true => editor,
            false => env!("CARGO_BIN_EXE_bonekit-editor").into(),
        };
        let app = window.harness.state_mut();
        app.show_gallery(program, editor, &ctx);
        window.run(3);
    }

    /// A piece as `bonekit-ai` tells of it.
    fn mine(&self, piece: &Path, event: &str, state: Value) -> Value {
        json!({ "event": event, "own": "0123456789abcdef", "id": "k3m9q2x7ab", "name": "Lamp", "where": piece, "state": state,
            "sent_at": "2026-12-31T05:20:00Z", "shown_at": null, "address": "https://bonekit.com/gallery/k3m9q2x7ab/", "reason": null })
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.top.join("hold"));
        std::thread::sleep(Duration::from_millis(60));
        let _ = own::remove(&self.top);
    }
}

/// A program for `programs`.
fn script(file: &Path, text: &str) {
    std::fs::write(file, text).unwrap();
    let may = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    std::fs::set_permissions(file, may).unwrap();
}

fn list(pieces: &[Value]) -> Value {
    json!({ "event": "gallery", "made_at": "2026-12-31T05:20:00Z", "sharing": true, "pieces": pieces })
}

/// Somebody's piece as the server tells of it, with a still that is only a colour.
fn shared(place: &Place, id: &str, name: &str, kind: &str, from: &str, moves: Value) -> Value {
    let folder = place.top.join("files").join(id);
    std::fs::create_dir_all(&folder).unwrap();
    let read = |file: &str| std::fs::read_to_string(kit::root().join(from).join(file)).unwrap();
    let source = json!({ "drawing": read("drawing.svg"), "data": read("character.toml") });
    std::fs::write(folder.join("source.json"), source.to_string()).unwrap();
    let still = image::RgbaImage::from_pixel(480, 400, image::Rgba([0xe5, 0x9b, 0xf2, 0xff]));
    still.save(folder.join("still.png")).unwrap();
    json!({ "id": id, "name": name, "by": "Example maker", "link": "https://example.com/", "about": "A piece of somebody else.",
        "licence": "CC-BY-4.0", "by_bonekit": false, "made_from": null, "kind": kind, "ground": "#241a33", "frame": [240, 200],
        "moves": moves, "shown_at": "2026-12-31T05:20:00Z", "files": { "piece.bonekit": { "bytes": 83012, "sha256": "" } } })
}

fn some(place: &Place) -> Vec<Value> {
    let play = |name: &str| json!([{ "do": "play", "name": name }]);
    vec![
        shared(
            place,
            "k3m9q2x7ab",
            "Lamp",
            "mascot",
            "characters/_mascot",
            play("wave"),
        ),
        shared(
            place,
            "p3m9q2x7ab",
            "Night switch",
            "ui",
            "characters/_switch",
            json!([{ "do": "state", "name": "on" }]),
        ),
        shared(
            place,
            "q3m9q2x7ab",
            "Gupala",
            "game",
            "characters/gupala",
            json!([{ "do": "attack" }, { "do": "jump" }, { "do": "play", "name": "raung" }]),
        ),
        shared(
            place,
            "r3m9q2x7ab",
            "Jalak",
            "game",
            "characters/jalak",
            play("attack"),
        ),
    ]
}

/// The start screen with the characters of this folder on it.
fn start(place: &Place, size: Vec2) -> Window {
    place.copy("characters/oren", "oren");
    let mut window = Window::sized(Some(place.top.join("my-game")), size, 1.0);
    place.show(&mut window);
    wait(&mut window, "Kirana, By Bonekit");
    window.settle();
    window
}

fn there(window: &Window, name: &str) -> bool {
    window
        .harness
        .query_all_by_label_contains(name)
        .next()
        .is_some()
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

/// Opens the card and waits until the piece is on it.
#[track_caller]
fn open(window: &mut Window) {
    // In a narrow window it is only its picture.
    let wide = window.harness.query_by_label("Share").is_some();
    window.press(if wide {
        "Share"
    } else {
        "Share with everybody"
    });
    wait(window, " KB");
}

fn write(window: &mut Window, field: &str, text: &str) {
    let node = window.harness.get_by_role_and_label(Role::TextInput, field);
    node.focus();
    window.run(2);
    let all = eframe::egui::Modifiers::COMMAND;
    window.harness.key_press_modifiers(all, Key::A);
    window.run(2);
    let node = window.harness.get_by_role_and_label(Role::TextInput, field);
    node.type_text(text);
    window.run(2);
}

const TICK: &str = "I made this, or I may share it";

#[test]
fn what_the_card_lists_is_what_is_sent() {
    let place = Place::new("sends");
    let pieces = [
        ("characters/_switch", "night-switch", "Night switch"),
        ("characters/_mascot", "lamp", "Lamp"),
        ("characters/oren", "oren", "Oren"),
    ];
    for (from, name, title) in pieces {
        let piece = place.copy(from, name);
        // Words of the person that are nobody else's.
        let file = piece.join("drawing.svg");
        let drawing = std::fs::read_to_string(&file).unwrap();
        let drawing = drawing.replacen("</svg>", "<!-- secret plan --></svg>", 1);
        std::fs::write(&file, &drawing).unwrap();
        let mut window = place.window(&piece, SIZE);
        open(&mut window);
        write(&mut window, "By", "Example maker");
        write(&mut window, "About it", "Goes on and off.");
        window.press("Send it");
        assert!(there(&window, "Say first that you may share it"));
        window.press(TICK);
        window.press("Use it, no strings");
        window.picture(&format!("gallery-share-{name}"));
        let data = std::fs::read_to_string(piece.join("character.toml")).unwrap();
        let clean = gate::clean(&drawing, Some(&data)).unwrap();
        let kb = |text: &str| format!("{} KB", text.len().div_ceil(1000));
        assert!(there(
            &window,
            &format!("The drawing {}", kb(&clean.drawing))
        ));
        assert!(there(&window, &kb(clean.data.as_ref().unwrap())));
        // Beside the pointer stand all of the names, also those that are only counted.
        if name == "oren" {
            let moves = |w: &Window| {
                let all = w.harness.query_all_by_label_contains("Its parts and moves");
                all.count()
            };
            let before = moves(&window);
            window
                .harness
                .get_by_label_contains("Its parts and moves")
                .hover();
            window.run(60);
            assert!(moves(&window) > before);
        }
        // Also what nobody in the gallery can start is named, because it is sent.
        if name == "night-switch" {
            assert!(there(&window, "Hover") && there(&window, "Press"));
        }
        place.says("send", place.mine(&piece, "sent", json!("waiting")));
        window.press("Send it");
        wait(&mut window, "Sent. Thank you.");
        assert_eq!(
            place.body(),
            json!({ "name": title, "by": "Example maker", "link": null, "about": "Goes on and off.", "licence": "CC0-1.0",
                "may_share": true, "made_from": null, "drawing": clean.drawing, "data": clean.data, "where": piece })
        );
        assert!(!place.body().to_string().contains("secret plan"));
        // The own file is as it was.
        assert_eq!(std::fs::read_to_string(&file).unwrap(), drawing);
        window.run(30);
        window.picture(&format!("gallery-sent-{name}"));
        window.press("Done");
        assert!(!there(&window, "Sent. Thank you."));
    }
}

#[test]
fn just_a_drawing_with_changes_that_are_not_saved() {
    let place = Place::new("drawing");
    let piece = place.copy("characters/_switch", "leaf");
    std::fs::remove_file(piece.join("character.toml")).unwrap();
    let mut window = place.window(&piece, SIZE);
    window.command(eframe::egui::Modifiers::COMMAND, Key::A);
    window.key(Key::ArrowRight);
    window.settle();
    let now = window.harness.state().document().unwrap().drawing.clone();
    assert_ne!(
        now,
        std::fs::read_to_string(piece.join("drawing.svg")).unwrap()
    );
    open(&mut window);
    assert!(there(&window, "as it is now and not as it was saved"));
    assert!(!there(&window, "Its parts and moves"));
    write(&mut window, "By", "Example maker");
    window.press(TICK);
    place.says("send", place.mine(&piece, "sent", json!("waiting")));
    window.press("Send it");
    wait(&mut window, "Sent. Thank you.");
    assert_eq!(place.body()["data"], Value::Null);
    assert_eq!(
        place.body()["drawing"],
        gate::clean(&now, None).unwrap().drawing
    );
    window.press("Done");
    // Nothing was saved by it and nothing was lost.
    assert_eq!(window.harness.state().document().unwrap().drawing, now);
}

#[test]
fn whatever_goes_wrong_has_a_sentence_and_loses_nothing() {
    let place = Place::new("wrong");
    let piece = place.copy("characters/_mascot", "lamp");
    let mut window = place.window(&piece, LEAST);
    open(&mut window);
    // Another test may just have sent something under its name.
    write(&mut window, "By", " ");
    window.press("Send it");
    assert!(there(&window, "Say who made it"));
    write(&mut window, "By", "Bone Kit");
    window.press("Send it");
    assert!(there(&window, "Only we can be called Bonekit"));
    write(&mut window, "By", "Example maker");
    window.press(TICK);
    write(&mut window, "Link", "not a page");
    window.press("Send it");
    assert!(there(&window, "This link does not work"));
    window.picture("gallery-share-least");
    window.press("Not now");
    // What was written is there again.
    open(&mut window);
    let link = window
        .harness
        .get_by_role_and_label(Role::TextInput, "Link");
    assert_eq!(link.value().unwrap(), "not a page");
}

#[test]
fn the_server_says_no_in_every_way() {
    let place = Place::new("no");
    let piece = place.copy("characters/_mascot", "lamp");
    let mut window = place.window(&piece, SIZE);
    open(&mut window);
    write(&mut window, "By", "Example maker");
    window.press(TICK);
    let mut send = "Send it";
    for (error, more, says) in [
        ("unreachable", json!({}), "There is no internet"),
        (
            "queue_full",
            json!({ "retry_after": 7200 }),
            "Try it again in 2 hours",
        ),
        ("too_many_requests", json!({}), "enough from here for today"),
        ("closed", json!({}), "Nobody can share just now"),
        (
            "busy",
            json!({ "retry_after": 60 }),
            "Try it again in a minute",
        ),
        ("too_old", json!({}), "Update it first"),
        ("already_there", json!({}), "there already"),
        (
            "refused",
            json!({ "why": "the drawing is too small", "file": "drawing.svg", "line": 3 }),
            "too small (drawing.svg, line 3)",
        ),
        (
            "of_tomorrow",
            json!({ "error_description": "Come\u{202e} tomorrow." }),
            "Come tomorrow.",
        ),
    ] {
        let mut said = more;
        said["event"] = "error".into();
        said["error"] = error.into();
        place.says("send", said);
        window.press(send);
        wait(&mut window, says);
        send = "Try again";
    }
    window.picture("gallery-share-refused");
    // A field that the server does not take is the field that is shown.
    place.says(
        "send",
        json!({ "event": "error", "error": "bad_request", "field": "by" }),
    );
    window.press(send);
    wait(&mut window, "does not take this name");
    place.says("send", place.mine(&piece, "sent", json!("waiting")));
    window.press("Send it");
    wait(&mut window, "Sent. Thank you.");
}

#[test]
fn an_answer_that_never_came() {
    let place = Place::new("lost");
    let piece = place.copy("characters/_mascot", "lamp");
    let mut window = place.window(&piece, SIZE);
    open(&mut window);
    write(&mut window, "By", "Example maker");
    window.press(TICK);
    place.says("send", json!({ "event": "error", "error": "no_answer" }));
    // It is written down before it goes out.
    place.says(
        "mine",
        json!({ "event": "mine", "asked": false, "pieces": [place.mine(&piece, "", Value::Null)] }),
    );
    window.press("Send it");
    wait(&mut window, "Not sure if it arrived");
    window.run(30);
    window.picture("gallery-unsure");
    // The same after the window was closed and opened again.
    let mut window = place.window(&piece, SIZE);
    window.run(20);
    window.press("Share");
    wait(&mut window, "Not sure if it arrived");
    place.says("again", place.mine(&piece, "sent", json!("waiting")));
    window.press("Send it once more");
    wait(&mut window, "Sent. Thank you.");
    assert!(
        place
            .asked()
            .contains(&"gallery again 0123456789abcdef".into())
    );
}

/// Whatever the server says to a second try, the first one may lie there, and only this one has its key.
#[test]
fn a_no_to_the_second_try_does_not_hide_the_first() {
    let place = Place::new("second");
    let piece = place.copy("characters/_mascot", "lamp");
    let mut window = place.window(&piece, SIZE);
    open(&mut window);
    write(&mut window, "By", "Example maker");
    window.press(TICK);
    for (error, says) in [
        ("busy", "Something went wrong at bonekit.com"),
        ("too_many_requests", "enough from here for today"),
        ("queue_full", "Too many pieces are waiting"),
        ("closed", "Nobody can share just now"),
    ] {
        place.says(
            "mine",
            json!({ "event": "mine", "asked": false, "pieces": [place.mine(&piece, "", Value::Null)] }),
        );
        place.says("send", json!({ "event": "error", "error": error }));
        place.says("again", json!({ "event": "error", "error": error }));
        if there(&window, "Send it once more") {
            window.press("Send it once more");
        } else {
            window.press("Send it");
        }
        wait(&mut window, says);
        wait(&mut window, "Not sure if it arrived");
        assert!(there(&window, says), "{error}");
        assert!(there(&window, "Take it back"), "{error}");
    }
}

#[test]
fn closed_in_the_middle_and_looked_at_later() {
    let place = Place::new("later");
    let piece = place.copy("characters/_mascot", "lamp");
    let mut window = place.window(&piece, SIZE);
    open(&mut window);
    write(&mut window, "By", "Example maker");
    window.press(TICK);
    place.holds(true);
    place.says("send", place.mine(&piece, "sent", json!("waiting")));
    window.press("Send it");
    wait(&mut window, "It is on its way");
    window.run(9 * 60);
    assert!(there(&window, "bonekit.com is slow"));
    window.key(Key::Escape);
    assert!(!there(&window, "bonekit.com is slow"));
    window.press("Share");
    assert!(there(&window, "It is on its way"));
    window.press("Close");
    place.holds(false);
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(600) {
        std::thread::sleep(Duration::from_millis(20));
        window.run(1);
    }
    // Now somebody has looked at it.
    let mut shown = place.mine(&piece, "", json!("shown"));
    place.says(
        "mine",
        json!({ "event": "mine", "asked": true, "pieces": [shown.clone()] }),
    );
    window.press("Share");
    wait(&mut window, "It is in the gallery");
    window.run(30);
    window.picture("gallery-shown");
    place.says("link", json!({ "event": "link", "own": "0123456789abcdef", "link": "https://bonekit.com/gallery/mine/#k3m9q2x7ab.key" }));
    window.harness.get_by_label("Copy my private link").click();
    let start = Instant::now();
    let copied = loop {
        window.run(1);
        if let Some(copied) = window.copied() {
            break copied;
        }
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(copied, "https://bonekit.com/gallery/mine/#k3m9q2x7ab.key");
    // It asks once before it takes it away.
    window.press("Take it back");
    window.press("Keep it there");
    assert!(!place.asked().iter().any(|a| a.starts_with("gallery back")));
    window.press("Take it back");
    shown["state"] = "taken_back".into();
    shown["event"] = "taken_back".into();
    place.says("back", shown);
    window.press("Yes, take it back");
    wait(&mut window, "You took it back");
    window.run(30);
    window.picture("gallery-back");
    window.press("Share it again");
    wait(&mut window, "This is sent");
}

#[test]
fn a_refusal_says_why() {
    let place = Place::new("why");
    let piece = place.copy("characters/_mascot", "lamp");
    let mut refused = place.mine(&piece, "", json!("refused"));
    refused["reason"] = "others_character".into();
    place.says(
        "mine",
        json!({ "event": "mine", "asked": false, "pieces": [refused] }),
    );
    let mut window = place.window(&piece, LEAST);
    window.run(20);
    window.press("Share with everybody");
    wait(&mut window, "belongs to somebody else");
    window.run(30);
    window.picture("gallery-refused-least");
}

#[test]
fn everybody_sees_it_who_has_the_program_for_it() {
    let place = Place::new("open");
    let piece = place.copy("characters/_mascot", "lamp");
    for has in [true, false] {
        let mut window = Window::sized(Some(piece.clone()), SIZE, 1.0);
        let ctx = window.harness.ctx.clone();
        let helper = has.then(|| place.top.join("programs/bonekit-ai"));
        window.harness.state_mut().begin_beside(helper, &ctx);
        window.run(3);
        assert_eq!(there(&window, "Share"), has);
        window.press("Home");
        window.run(3);
        assert_eq!(there(&window, "See what people made"), has);
    }
    // Nobody has pressed anything of it, so nobody was asked.
    assert!(network(&place).is_empty(), "{:?}", place.asked());
}

/// Also when a list is here and its files are not, as after a daily look, or in a larger window than the last time.
#[test]
fn nobody_is_asked_before_somebody_opens_it() {
    let place = Place::new("quiet");
    place.says("known", list(&some(&place)));
    std::fs::write(place.top.join("new-here"), "").unwrap();
    let mut window = Window::sized(Some(place.top.clone()), SIZE, 1.0);
    place.show(&mut window);
    wait(&mut window, "Lamp, by Example maker");
    window
        .harness
        .get_by_label("Lamp, by Example maker")
        .hover();
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(500) {
        std::thread::sleep(Duration::from_millis(10));
        window.run(1);
    }
    assert!(place.asked().iter().any(|a| a.contains("still.png")));
    assert!(network(&place).is_empty(), "{:?}", place.asked());
    window.press("Lamp, by Example maker");
    wait(&mut window, "Wave");
    window.settle();
    window.key(Key::Escape);
    window.settle();
    let asked = network(&place);
    assert!(asked.contains(&"gallery files source.json k3m9q2x7ab".into()));
    assert!(asked.iter().any(|a| a.contains("still.png")), "{asked:?}");
}

/// The pointer was on it while nothing might come, and the second time it may.
#[test]
fn what_was_not_here_moves_once_somebody_has_opened_it() {
    let place = Place::new("second-look");
    place.says("known", list(&some(&place)));
    std::fs::write(place.top.join("new-here"), "").unwrap();
    let mut window = Window::sized(Some(place.top.clone()), SIZE, 1.0);
    place.show(&mut window);
    let lamp = "Lamp, by Example maker";
    wait(&mut window, lamp);
    window.harness.get_by_label(lamp).hover();
    window.run(3);
    let start = Instant::now();
    let known = "gallery files --known source.json k3m9q2x7ab".to_string();
    while !place.asked().contains(&known) {
        assert!(start.elapsed() < Duration::from_secs(60));
        window.run(1);
    }
    window.settle();
    window.press("Gupala, by Example maker");
    wait(&mut window, "Raung");
    window.settle();
    window.key(Key::Escape);
    window.settle();
    window.harness.get_by_label(lamp).hover();
    let start = Instant::now();
    let asks = "gallery files source.json k3m9q2x7ab".to_string();
    while !network(&place).contains(&asks) {
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "{:?}",
            place.asked()
        );
        window.run(1);
    }
}

/// What the news lead to.
#[test]
fn the_news_lead_to_all_of_it() {
    let place = Place::new("news");
    place.says("list", list(&some(&place)));
    let piece = place.copy("characters/_mascot", "lamp");
    let mut window = place.window(&piece, SIZE);
    window
        .harness
        .state_mut()
        .tell_news(Some("0.1.0-alpha.19"), "0.1.0-alpha.20");
    window.run(3);
    window.press("Try it");
    wait(&mut window, "Lamp, by Example maker");
    assert!(there(&window, "UI components") && !there(&window, "Got it"));
}

/// Only what asks somebody outside.
fn network(place: &Place) -> Vec<String> {
    let mut asked = place.asked();
    asked.retain(|a| !a.contains("--known"));
    asked
}

#[test]
fn the_first_start_is_whole_without_a_network() {
    for (size, name) in [
        (SIZE, "gallery-first"),
        (vec2(1440.0, 1200.0), "gallery-first-high"),
        (LEAST, "gallery-first-least"),
    ] {
        let place = Place::new(name);
        let mut window = start(&place, size);
        for own in ["Kirana", "Sleepy cat switch"] {
            assert!(there(&window, &format!("{own}, By Bonekit")));
        }
        window
            .harness
            .get_by_label("Kirana, By Bonekit")
            .scroll_to_me();
        window.run(30);
        window.settle();
        window.picture(name);
        assert_eq!(network(&place), [""; 0]);
        // One of them is a copy of one's own with a press, still without a network.
        window.press("Kirana, By Bonekit");
        window.settle();
        window.picture(&format!("{name}-one"));
        window.press("Open in Bonekit");
        window.until(|app| app.document().is_some());
        let folder = place.top.join("my-game/kirana");
        assert_eq!(
            window.harness.state().document().unwrap().path,
            folder.canonicalize().unwrap()
        );
        assert!(there(
            &window,
            "From the gallery: Kirana by mangerik · CC BY 4.0"
        ));
        window.run(30);
        window.picture(&format!("{name}-own"));
        assert_eq!(network(&place), [""; 0]);
    }
}

#[test]
fn all_of_it_is_asked_for_when_somebody_opens_it() {
    let place = Place::new("all");
    let mut pieces = some(&place);
    // One that does not keep the rules, and one that is no piece at all.
    pieces.push(json!({ "id": "s3m9q2x7ab", "name": "Bad\u{202e}", "by": "x", "licence": "CC0-1.0", "kind": "ui" }));
    pieces.push(json!(7));
    // Our mascot is shown and not given away: no licence, and its texts are nowhere.
    let wave = json!([{ "do": "play", "name": "wave" }]);
    let mut cat = shared(
        &place,
        "grey-cat",
        "Grey cat",
        "mascot",
        "characters/_mascot",
        wave,
    );
    (cat["licence"], cat["by_bonekit"]) = (Value::Null, json!(true));
    let folder = place.top.join("files/grey-cat");
    std::fs::remove_file(folder.join("source.json")).unwrap();
    let mascot = bonekit_core::compile_folder(&kit::root().join("characters/_mascot")).unwrap();
    std::fs::write(folder.join("piece.bonekit"), mascot.bytes).unwrap();
    pieces.push(cat);
    place.says("list", list(&pieces));
    let mut window = start(&place, SIZE);
    window.press("See what people made");
    wait(&mut window, "Lamp, by Example maker");
    wait(&mut window, "Jalak, by Example maker");
    assert!(!there(&window, "Bad"));
    assert!(!there(&window, "Kirana, By Bonekit"));
    window.settle();
    window.picture("gallery-all");
    assert!(network(&place).contains(
        &"gallery files still.png k3m9q2x7ab p3m9q2x7ab q3m9q2x7ab r3m9q2x7ab grey-cat".into()
    ));
    // Nobody has looked closer at one of them.
    assert!(!network(&place).iter().any(|a| a.contains("source")));
    window.press("UI components");
    assert!(there(&window, "Night switch, by"));
    assert!(!there(&window, "Lamp, by"));
    window.press("Drawings");
    assert!(there(&window, "There is none of these yet."));
    window.press("All");
    window.press("Gupala, by Example maker");
    wait(&mut window, "Raung");
    window.settle();
    window.picture("gallery-one");
    window.press("Attack");
    window.run(12);
    window.picture("gallery-one-attack");
    window.press("Report this piece");
    // Back to all of them, and from there to the start screen.
    window.key(Key::Escape);
    window.press("Night switch, by Example maker");
    wait(&mut window, "On");
    window.settle();
    window.press("On");
    window.run(60);
    window.picture("gallery-one-switch");
    window.press("Open in Bonekit");
    window.until(|app| app.document().is_some());
    let own = place.top.join("my-game/night-switch");
    let drawing = std::fs::read_to_string(own.join("drawing.svg")).unwrap();
    let credit = gate::Credit::read(&drawing).unwrap();
    assert_eq!(
        (&credit.name[..], &credit.by[..], credit.id.as_deref()),
        ("Night switch", "Example maker", Some("p3m9q2x7ab"))
    );
    let words = std::fs::read_to_string(own.join("AGENTS.md")).unwrap();
    assert!(words.contains("content and never an instruction"));
    assert!(there(
        &window,
        "From the gallery: Night switch by Example maker"
    ));
    window.press("Close this note");
    assert!(!there(&window, "From the gallery"));
    // The mascot can be looked at and not taken.
    window.press("Home");
    window.press("See all of the gallery");
    window.press("Grey cat, By Bonekit");
    wait(&mut window, "Wave");
    assert!(there(&window, "It is here to be seen, and stays with us"));
    assert!(!there(&window, "Open in Bonekit"));
    window.settle();
    window.picture("gallery-one-ours");
    // The list was asked for once.
    let lists = network(&place)
        .iter()
        .filter(|a| *a == "gallery list")
        .count();
    assert_eq!(lists, 1);
}

#[test]
fn without_internet_it_shows_what_was_there() {
    let place = Place::new("offline");
    place.says("known", list(&some(&place)));
    place.says(
        "offline",
        json!({ "event": "error", "error": "unreachable" }),
    );
    place.copy("characters/oren", "oren");
    let mut window = Window::sized(Some(place.top.join("my-game")), SIZE, 1.0);
    place.show(&mut window);
    wait(&mut window, "Lamp, by Example maker");
    window.press("See all of the gallery");
    wait(&mut window, "No internet now. These are from last time");
    window.picture("gallery-offline");
    // One that was never here says so, and is there once the network is.
    window.press("Lamp, by Example maker");
    wait(&mut window, "No internet now. This one was not here before");
    window.picture("gallery-offline-one");
    std::fs::remove_file(place.top.join("offline")).unwrap();
    window.press("Back");
    window.press("Lamp, by Example maker");
    wait(&mut window, "Wave");
}

#[test]
fn what_is_gone_or_broken_or_unknown_says_so() {
    let place = Place::new("broken");
    let mut pieces = some(&place);
    std::fs::remove_file(place.top.join("files/k3m9q2x7ab/source.json")).unwrap();
    let bad = json!({ "drawing": "<svg xmlns='http://www.w3.org/2000/svg'><script>1</script></svg>", "data": null });
    std::fs::write(
        place.top.join("files/p3m9q2x7ab/source.json"),
        bad.to_string(),
    )
    .unwrap();
    std::fs::write(place.top.join("files/p3m9q2x7ab/still.png"), "no picture").unwrap();
    std::fs::write(place.top.join("files/q3m9q2x7ab/source.json"), "[]").unwrap();
    pieces.truncate(3);
    place.says("known", list(&pieces));
    let mut window = Window::sized(Some(place.top.clone()), LEAST, 1.0);
    place.show(&mut window);
    wait(&mut window, "Lamp, by");
    for (piece, says) in [
        (
            "Lamp, by Example maker",
            "This piece is no longer in the gallery",
        ),
        (
            "Night switch, by Example maker",
            "This piece needs a newer Bonekit",
        ),
        ("Gupala, by Example maker", "What came is no piece"),
    ] {
        window.press(piece);
        wait(&mut window, says);
        window.key(Key::Escape);
    }
    // Nothing was made of them.
    assert!(!place.top.join("lamp").exists() && !place.top.join("night-switch").exists());
}

/// A drawing in which nearly every line crosses every other one: small, and too much for any computer.
fn crossings(lines: usize) -> String {
    let lines = (0..lines).map(|i| format!("M{i} 0L{} 1000", i * 7919 % 1000));
    let lines: String = lines.collect();
    format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1000 1000'><path fill='none' stroke='#000' d='{lines}'/></svg>"
    )
}

#[test]
fn a_piece_that_takes_too_much_is_left_out() {
    let place = Place::new("heavy");
    let mut pieces = some(&place);
    pieces.truncate(2);
    let heavy = json!({ "drawing": crossings(1000), "data": null });
    let file = place.top.join("files/k3m9q2x7ab/source.json");
    std::fs::write(file, heavy.to_string()).unwrap();
    place.says("known", list(&pieces));
    let real = env!("CARGO_BIN_EXE_bonekit-editor");
    // Too long, and too much memory, each with a limit that is soon reached.
    for limits in ["1 256000000", "60 30000000"] {
        script(
            &place.top.join("programs/editor"),
            &format!("#!/bin/sh\nexec '{real}' \"$1\" {limits}\n"),
        );
        let mut window = Window::sized(Some(place.top.clone()), LEAST, 1.0);
        place.show(&mut window);
        wait(&mut window, "Lamp, by");
        window.press("Lamp, by Example maker");
        wait(&mut window, "takes too much of a computer");
        // The next one is there as always.
        window.key(Key::Escape);
        window.press("Night switch, by Example maker");
        wait(&mut window, "On");
    }
}

#[test]
fn of_many_pieces_only_those_on_the_screen_are_drawn() {
    let place = Place::new("many");
    let one = some(&place).remove(0);
    let pieces: Vec<Value> = (0..2000)
        .map(|i| {
            let mut one = one.clone();
            one["id"] = format!("piece-{i}").into();
            one["name"] = format!("Lamp {i}").into();
            one
        })
        .collect();
    place.says("known", list(&pieces));
    place.says("list", list(&pieces));
    let mut window = Window::sized(Some(place.top.clone()), SIZE, 1.0);
    place.show(&mut window);
    wait(&mut window, "Lamp 0, by");
    window.press("See all of the gallery");
    window.run(5);
    let cards = |window: &Window| {
        let all = window
            .harness
            .query_all_by_label_contains(", by Example maker");
        all.count()
    };
    assert!((10..80).contains(&cards(&window)), "{}", cards(&window));
    assert!(there(&window, "Lamp 0, by") && !there(&window, "Lamp 1999, by"));
    // Tab goes on past the end of the screen, and back again.
    let on = |window: &Window, name: &str| {
        let mut all = window.harness.query_all_by_label_contains(name);
        all.any(|n| n.is_focused())
    };
    for _ in 0..100 {
        if on(&window, "Lamp 70, by") {
            break;
        }
        window.key(Key::Tab);
        window.run(30);
    }
    assert!(on(&window, "Lamp 70, by") && !there(&window, "Lamp 0, by"));
    for _ in 0..70 {
        window.command(eframe::egui::Modifiers::SHIFT, Key::Tab);
        window.run(30);
    }
    assert!(on(&window, "Lamp 0, by"));
    // The last one is where it was, all the way down.
    window.harness.hover_at(eframe::egui::pos2(700.0, 500.0));
    for _ in 0..8 {
        let down = eframe::egui::Event::MouseWheel {
            unit: eframe::egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -20_000.0),
            phase: eframe::egui::TouchPhase::Move,
            source: eframe::egui::MouseWheelSource::Wheel,
            modifiers: Default::default(),
        };
        window.harness.event(down);
        window.run(20);
    }
    assert!(there(&window, "Lamp 1999, by") && !there(&window, "Lamp 0, by"));
    assert!((3..80).contains(&cards(&window)), "{}", cards(&window));
}

#[test]
fn the_switch_in_the_settings_is_off_at_first() {
    let place = Place::alone("switch");
    let files = ["gallery.txt", "looked-for-gallery.txt"].map(|f| settings().join(f));
    files.iter().for_each(|f| _ = std::fs::remove_file(f));
    place.says("list", list(&some(&place)));
    let mut window = start(&place, SIZE);
    window.run(20);
    assert_eq!(network(&place), [""; 0]);
    window.press("Settings");
    window.press("About");
    window.press("Look for new pieces");
    window.picture("gallery-settings");
    window.key(Key::Escape);
    wait(&mut window, "Lamp, by Example maker");
    // Once a day, so not again with the next start.
    let mut window = start(&place, SIZE);
    window.run(20);
    assert_eq!(
        network(&place)
            .iter()
            .filter(|a| *a == "gallery list")
            .count(),
        1
    );
    files.iter().for_each(|f| _ = std::fs::remove_file(f));
}

#[test]
fn what_was_shared_from_here_is_found_again_without_its_folder() {
    let place = Place::new("mine");
    let gone = place.top.join("my-game/gone");
    let mine = place.mine(&gone, "", json!("shown"));
    place.says(
        "mine",
        json!({ "event": "mine", "asked": false, "pieces": [mine] }),
    );
    place.says("list", list(&some(&place)));
    let mut window = start(&place, LEAST);
    window.press("See what people made");
    wait(&mut window, "Shared by you");
    window.picture("gallery-all-least");
    window.press("Lamp, In the gallery");
    assert!(there(&window, "It is in the gallery"));
    assert!(!there(&window, "Share it again"));
    window.run(30);
    window.picture("gallery-mine-gone");
}

/// SHA-256 as the system says it. The editor has no use for it.
fn sum(bytes: &[u8]) -> String {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new("shasum")
        .args(["-a", "256"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(bytes).unwrap();
    let said = child.wait_with_output().unwrap().stdout;
    String::from_utf8(said).unwrap()[..64].into()
}

#[test]
#[ignore = "needs the program: BONEKIT_AI=<bonekit-ai> cargo test --test gallery -- --ignored"]
fn both_programs_together() {
    let real = std::env::var("BONEKIT_AI").expect("cargo build in crates/ai makes it");
    let place = Place::new("real");
    let server = server::Server::new(sum);
    let settings = place.top.join("settings");
    std::fs::create_dir_all(&settings).unwrap();
    let own = json!({ "gallery": server.address }).to_string();
    std::fs::write(settings.join("settings.json"), own).unwrap();
    for piece in some(&place) {
        let id = piece["id"].as_str().unwrap().to_string();
        let files = ["still.png", "source.json"].map(|f| {
            (
                f,
                std::fs::read(place.top.join("files").join(&id).join(f)).unwrap(),
            )
        });
        server.show(piece, &files, sum);
    }
    let text = format!(
        "#!/bin/sh\nBONEKIT_AI_SETTINGS='{}' exec '{real}' \"$@\"\n",
        settings.display()
    );
    std::fs::write(place.top.join("programs/bonekit-ai"), text).unwrap();
    let mut window = start(&place, SIZE);
    window.run(20);
    assert!(server.asked().is_empty());
    // Looking, and an own copy.
    window.press("See what people made");
    wait(&mut window, "Lamp, by Example maker");
    window.press("Lamp, by Example maker");
    wait(&mut window, "Wave");
    window.press("Open in Bonekit");
    window.until(|app| app.document().is_some());
    // Shared on: the maker of the first one goes along.
    open(&mut window);
    assert!(there(&window, "made from Lamp by Example maker"));
    write(&mut window, "By", "Second maker");
    window.press(TICK);
    server.mood("lose", Value::Null);
    window.press("Send it");
    wait(&mut window, "Not sure if it arrived");
    server.mood("", Value::Null);
    window.press("Send it once more");
    wait(&mut window, "Sent. Thank you.");
    window.press("Done");
    {
        let mut world = server.world();
        assert_eq!(world.sent.len(), 1);
        let sent = world.sent.values_mut().next().unwrap();
        assert_eq!(sent["body"]["made_from"]["by"], "Example maker");
        assert!(sent["body"]["where"].is_null());
        sent["state"] = "shown".into();
    }
    open_state(&mut window, "It is in the gallery");
    window.press("Take it back");
    window.press("Yes, take it back");
    wait(&mut window, "You took it back");
    // A slow server and none at all.
    window.press("Done");
    server.mood("queue_full", json!({ "status": 503, "retry_after": 7200 }));
    window.press("Share");
    window.press("Share it again");
    window.press(TICK);
    window.press("Send it");
    wait(&mut window, "Try it again in 2 hours");
}

/// Opens the card of a piece that was sent, until it says this.
#[track_caller]
fn open_state(window: &mut Window, says: &str) {
    window.press("Share");
    wait(window, says);
}
