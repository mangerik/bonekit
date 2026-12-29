//! Uses the real program without a screen, the way a person does, and keeps pictures of it in target/pictures/.

mod kit;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bonekit_editor::App;
use eframe::egui::accesskit::Toggled;
use eframe::egui::{Key, Modifiers, Rect, pos2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use kit::{Window, copy_of, programs, root};

#[test]
fn plays_every_clip_of_a_folder() {
    let mut window = Window::open(Some(root().join("characters/kirana")));
    assert_eq!(window.playing().0, "idle");
    for clip in ["walk", "run", "attack2", "stun", "get_up", "wave"] {
        window.press(clip);
        let (name, before) = window.playing();
        assert_eq!(name, clip);
        window.run(10);
        assert!(window.playing().1 > before, "{clip} does not play");
    }
    window.press("walk");
    window.run(30);
    window.picture("viewer-walk");
    // Frame by frame, and to a second of the timeline.
    window.press("attack");
    window.key(Key::Space);
    let (_, before) = window.playing();
    window.key(Key::ArrowRight);
    let (_, after) = window.playing();
    assert!(
        (after - before - 1.0 / 60.0).abs() < 1e-6,
        "{before} {after}"
    );
    window.press("Bones");
    for _ in 0..9 {
        window.key(Key::ArrowRight);
    }
    window.picture("viewer-bones");
}

#[test]
fn opens_a_finished_file_and_faces_left() {
    let mut window = Window::open(Some(root().join("godot/characters/naga.bonekit")));
    window.press("hiss");
    window.press("Facing left");
    window.press("On the move");
    window.run(24);
    window.picture("viewer-naga");
    let document = window.harness.state().document().unwrap();
    assert_eq!((&document.name[..], document.problems.len()), ("naga", 0));
}

#[test]
fn shows_a_change_in_the_files_without_a_restart() {
    let folder = copy_of("jalak", "reload");
    let data = folder.join("character.toml");
    let text = std::fs::read_to_string(&data).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    window.press("sing");
    let version = |w: &Window| w.harness.state().document().unwrap().version;
    let problems = |w: &Window| w.harness.state().document().unwrap().problems.clone();
    let until = |w: &mut Window, done: &dyn Fn(&Window) -> bool| {
        let start = Instant::now();
        while !done(w) {
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "it was not noticed"
            );
            std::thread::sleep(Duration::from_millis(20));
            w.run(1);
        }
        w.settle();
    };
    let first = version(&window);
    // A mistake: the last good character stays, and the line is named.
    let broken = text.replace("wing_n1 = 8\n", "wing_n1 = 8\nwing_n9 = 8\n");
    std::fs::write(&data, broken).unwrap();
    until(&mut window, &|w| !problems(w).is_empty());
    let found = problems(&window);
    let place = text.lines().position(|l| l == "wing_n1 = 8").unwrap() + 2;
    assert!(
        found[0].starts_with(&format!("character.toml:{place}: [rest] wing_n9")),
        "{found:?}"
    );
    assert_eq!(version(&window), first);
    window.picture("viewer-mistake");
    // Corrected, with another length: shown at once, and the same clip goes on.
    std::fs::write(&data, text.replace("length = 1.6", "length = 2.6")).unwrap();
    until(&mut window, &|w| version(w) > first);
    assert!(problems(&window).is_empty());
    assert_eq!(window.playing().0, "sing");
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

/// The lines that differ, as they are now.
fn new_lines(old: &str, new: &str) -> Vec<String> {
    assert_eq!(old.lines().count(), new.lines().count());
    let lines = old.lines().zip(new.lines());
    lines.filter(|(a, b)| a != b).map(|l| l.1.into()).collect()
}

#[test]
fn drags_a_joint_and_saves_only_that() {
    let folder = copy_of("kirana", "joints");
    let file = folder.join("character.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    window.press("Joints");
    let elbow = window.spot("an_l");
    // The scale of the drawing, from two points that are far apart.
    let (hips, head) = (window.spot("hips"), window.spot("head"));
    let scale = (head.y - hips.y) / (362.0 - 526.0);
    window.pull(elbow, vec2(-24.0, 18.0) * scale);
    window.run(20);
    window.picture("joints-drag");
    window.release(elbow + vec2(-24.0, 18.0) * scale);
    assert_eq!(
        new_lines(&text, &window.text()),
        [r#"an_l = ["an_u", [366, 496]]"#]
    );
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        text,
        "not saved yet"
    );
    // One drag is one step.
    window.command(Modifiers::COMMAND, Key::Z);
    assert_eq!(window.text(), text);
    window.command(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    // By the arrows, with one step each.
    window
        .harness
        .key_press_modifiers(Modifiers::SHIFT, Key::ArrowUp);
    window.run(1);
    window.key(Key::ArrowRight);
    assert_eq!(
        new_lines(&text, &window.text()),
        [r#"an_l = ["an_u", [367, 486]]"#]
    );
    window.settle();
    window.picture("joints-chosen");
    window.command(Modifiers::COMMAND, Key::S);
    let saved = std::fs::read_to_string(&file).unwrap();
    assert_eq!(saved, window.text());
    assert!(!window.harness.state().document().unwrap().unsaved());
    assert!(bonekit_core::compile_folder(&folder).is_ok());
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn shows_tips_and_bends_of_the_limb_in_hand() {
    let folder = copy_of("naga", "tips");
    let text = std::fs::read_to_string(folder.join("character.toml")).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    window.key(Key::Num3);
    window.press("tail3");
    let tip = window.spot("tail.tip");
    window.pull(tip, vec2(-20.0, -30.0));
    window.picture("joints-naga");
    window.release(tip + vec2(-20.0, -30.0));
    let lines = new_lines(&text, &window.text());
    assert!(
        lines.len() == 1 && lines[0].starts_with("tail = { bones"),
        "{lines:?}"
    );
    // Root and origin are one point.
    let root = window.spot("root");
    window.pull(root, vec2(30.0, 0.0));
    window.release(root + vec2(30.0, 0.0));
    let lines = new_lines(&text, &window.text());
    assert!(lines[0].starts_with("origin = ") && lines[1].starts_with("root = "));
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

/// The lines that only the new text has.
fn added(old: &str, new: &str) -> Vec<String> {
    let old: Vec<&str> = old.lines().collect();
    let lines = new.lines().filter(|l| !old.contains(l));
    lines.map(String::from).collect()
}

#[test]
fn poses_a_strike_by_hand() {
    let folder = copy_of("kirana", "pose");
    let text = std::fs::read_to_string(folder.join("character.toml")).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    window.press("Pose");
    window.press("attack");
    // On a key of the near arm: its value changes, and its easing stays.
    window.press("an_u");
    window.harness.state_mut().seek(0.21);
    window.run(2);
    let arm = window.limb("an_u");
    window.pull(arm, vec2(30.0, -60.0));
    window.run(8);
    window.picture("pose-drag");
    window.release(arm + vec2(30.0, -60.0));
    let lines = added(&text, &window.text());
    assert_eq!(lines.len(), 1, "{lines:?}");
    let old = text.lines().filter(|l| l.starts_with("an_u = [[0.0"));
    let old = old.filter(|l| l.contains("[0.21, -98.0")).count();
    assert_eq!(old, 1, "the example has changed");
    assert!(lines[0].starts_with("an_u = [[0.0, ") && lines[0].contains("[0.21, "));
    assert!(!lines[0].contains("[0.21, -98.0") && lines[0].contains(", 1.4], [0.25, -72.0, 0.5]"));
    window.command(Modifiers::COMMAND, Key::Z);
    assert_eq!(window.text(), text);
    // Between keys a new one is made. The foot goes where it is put, the knee follows.
    window.harness.state_mut().seek(0.1);
    window.run(2);
    let foot = window.limb("lf");
    window.pull(foot, vec2(-40.0, -50.0));
    window.picture("pose-foot");
    window.release(foot + vec2(-40.0, -50.0));
    let lines = added(&text, &window.text());
    assert!(
        lines.len() == 1 && lines[0].starts_with("\"lf.foot\" = ["),
        "{lines:?}"
    );
    assert!(lines[0].contains("[0.1, ["), "{lines:?}");
    assert!(
        window
            .harness
            .state()
            .document()
            .unwrap()
            .problems
            .is_empty()
    );
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn turns_what_a_body_type_moves_into_lines_of_the_file() {
    let folder = copy_of("_template", "builtin");
    let text = std::fs::read_to_string(folder.join("character.toml")).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    window.key(Key::Num4);
    window.press("idle");
    // A wave of the body type: it shifts and goes on swinging.
    let arm = window.limb("an_l");
    window.pull(arm, vec2(40.0, 0.0));
    window.release(arm + vec2(40.0, 0.0));
    let lines = added(&text, &window.text());
    assert_eq!(lines[0], "[idle]");
    assert!(
        lines.len() == 2 && lines[1].starts_with("an_l = { base = -"),
        "{lines:?}"
    );
    assert!(lines[1].contains("sin = [[3.0, 2, 0.2]]"), "{lines:?}");
    // Keys of the body type come along with all their neighbours.
    window.press("hurt");
    window.press("chest");
    window.harness.state_mut().seek(0.0);
    window.run(2);
    let chest = window.limb("chest");
    window.pull(chest, vec2(-30.0, 0.0));
    window.release(chest + vec2(-30.0, 0.0));
    let lines = added(&text, &window.text());
    assert!(
        lines.len() == 4 && lines[3].starts_with("chest = [[0.0, -"),
        "{lines:?}"
    );
    assert!(
        window
            .harness
            .state()
            .document()
            .unwrap()
            .problems
            .is_empty()
    );
    window.picture("pose-builtin");
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn sets_the_face_on_its_card() {
    let folder = copy_of("jalak", "face");
    let text = std::fs::read_to_string(folder.join("character.toml")).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    window.press("Pose");
    window.press("sing");
    window.harness.state_mut().seek(0.7);
    window.run(2);
    window.press("Face");
    let brow = window.harness.get_by_label("Eyebrows").rect();
    window.pull(brow.center(), vec2(-40.0, 0.0));
    window.picture("pose-face");
    window.release(brow.center() - vec2(40.0, 0.0));
    let lines = added(&text, &window.text());
    assert!(
        lines.len() == 1 && lines[0].starts_with("brow = ["),
        "{lines:?}"
    );
    assert!(lines[0].contains("[0.7, -0."), "{lines:?}");
    window.press("Remove key");
    let left = added(&text, &window.text());
    assert!(
        left.len() == 1 && left[0].starts_with("mouth = "),
        "{left:?}"
    );
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn lets_a_bone_and_a_part_of_the_face_fade_by_hand() {
    let folder = copy_of("jalak", "fade");
    let text = std::fs::read_to_string(folder.join("character.toml")).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    window.press("Pose");
    window.press("sing");
    window.harness.state_mut().seek(0.7);
    window.run(2);
    window.press("bone head");
    let whole = window.harness.render().unwrap();
    // It goes from 1 at the right end of its line.
    let faded = |window: &mut Window, to: f32| {
        window.harness.get_by_label("Opacity").scroll_to_me();
        window.run(20);
        let line = window.harness.get_by_label("Opacity").rect();
        let from = line.right_center() - vec2(8.0, 0.0);
        let by = vec2((line.width() - 16.0) * (to - 1.0), 0.0);
        window.pull(from, by);
        window.release(from + by);
    };
    faded(&mut window, 0.4);
    window.picture("fade-head");
    let lines = added(&text, &window.text());
    assert!(
        lines.len() == 1 && lines[0].starts_with("\"head.opacity\" = [[0.0, 1"),
        "{lines:?}"
    );
    assert!(lines[0].contains("[0.7, 0.4"), "{lines:?}");
    // On the stage too, and not only in the panel at the right.
    let now = window.harness.render().unwrap();
    let stage = |x: &u32| (400..1000).contains(x);
    let differ = whole.enumerate_pixels().filter(|(x, _, _)| stage(x));
    let differ = differ.filter(|(x, y, p)| now.get_pixel(*x, *y) != *p);
    assert!(differ.count() > 1000);
    // A row of the timeline takes it in hand again, and undo takes it away.
    window.press("head.opacity");
    window.harness.get_by_label("Opacity");
    window.command(Modifiers::COMMAND, Key::Z);
    assert_eq!(window.text(), text);
    // A part of the face has a row on its card.
    window.press("Face");
    window.press("part beak");
    faded(&mut window, 0.2);
    window.picture("fade-beak");
    let lines = added(&text, &window.text());
    assert!(
        lines.len() == 1 && lines[0].starts_with("\"beak.opacity\" = ["),
        "{lines:?}"
    );
    let problems = &window.harness.state().document().unwrap().problems;
    assert!(problems.is_empty(), "{problems:?}");
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn moves_keys_in_the_earth() {
    let folder = copy_of("kirana", "time");
    let text = std::fs::read_to_string(folder.join("character.toml")).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    window.press("Pose");
    window.press("attack");
    window.run(3);
    window.picture("timeline-clip");
    // The ruler goes from 0 to the length of 0.62 seconds, between the names and the margin.
    let x = |second: f64| 262.0 + (1070.0 - 262.0) * (second / 0.62) as f32;
    let row = window.harness.get_by_label("chest").rect();
    let old = text
        .lines()
        .find(|l| l.starts_with("chest = [[0.0, 0.0], [0.14"));
    let old = old.or_else(|| {
        let mut lines = text.split("[attack]\n").nth(1).unwrap().lines();
        lines.find(|l| l.starts_with("chest = "))
    });
    let old = old.unwrap();
    assert!(old.contains("[0.22, "), "the example has changed: {old}");
    let key = pos2(x(0.22), row.center().y);
    window.pull(key, vec2(x(0.28) - x(0.22), 0.0));
    window.picture("timeline-key");
    window.release(pos2(x(0.28), row.center().y));
    let lines = added(&text, &window.text());
    assert_eq!(lines, [old.replace("[0.22, ", "[0.28, ")]);
    assert_eq!(window.playing().1, 0.28);
    // Its way there: another shape, then bent by hand.
    window.press("starts slowly");
    window.settle();
    assert!(added(&text, &window.text())[0].contains(", 2.4]"));
    let shape = window.harness.get_by_label("starts slowly").rect().center();
    window.pull(shape, vec2(0.0, 30.0));
    window.picture("timeline-easing");
    window.release(shape + vec2(0.0, 30.0));
    let line = &added(&text, &window.text())[0];
    assert!(
        line.contains("[0.28, ") && line.contains(", 3.95]"),
        "{line}"
    );
    // Gone, and back with undo.
    window.key(Key::Delete);
    window.settle();
    assert!(!window.text().contains("3.95"));
    window.command(Modifiers::COMMAND, Key::Z);
    assert!(window.text().contains("3.95"));
    // A copy of the key later in the clip.
    window.harness.event(eframe::egui::Event::Copy);
    window.run(2);
    window.harness.state_mut().seek(0.5);
    window.run(2);
    window
        .harness
        .event(eframe::egui::Event::Paste(String::new()));
    window.settle();
    let line = added(&text, &window.text())[0].clone();
    assert!(
        line.contains("[0.5, ") && line.matches(", 3.95]").count() == 2,
        "{line}"
    );
    assert!(
        window
            .harness
            .state()
            .document()
            .unwrap()
            .problems
            .is_empty()
    );
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn moves_the_end_of_a_clip_and_the_time_it_hits() {
    let folder = copy_of("kirana", "spans");
    let text = std::fs::read_to_string(folder.join("character.toml")).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    window.press("Pose");
    window.press("attack");
    window.run(3);
    let hits = window.harness.get_by_label("active").rect();
    window.pull(hits.center(), vec2(26.0, 0.0));
    window.release(hits.center() + vec2(26.0, 0.0));
    assert_eq!(added(&text, &window.text()), ["active = [0.22, 0.34]"]);
    // Longer, and then shorter with everything in it.
    let length = window.harness.get_by_label("Length").rect().center();
    window.pull(length, vec2(18.0, 0.0));
    window.release(length + vec2(18.0, 0.0));
    let longer = added(&text, &window.text());
    assert!(longer[0].starts_with("length = 0."), "{longer:?}");
    window.command(Modifiers::COMMAND, Key::Z);
    let end = window
        .harness
        .get_by_label("End of the clip")
        .rect()
        .center();
    let alt = |m| eframe::egui::Event::ModifiersChanged(m);
    window.harness.event(alt(Modifiers::ALT));
    window.pull(end, vec2(-156.0, 0.0));
    window.picture("timeline-stretch");
    window.release(end - vec2(156.0, 0.0));
    window.harness.event(alt(Modifiers::NONE));
    let new = window.text();
    let length = new.split("[attack]\n").nth(1).unwrap();
    assert!(length.contains("length = 0.5\n"), "{length}");
    let problems = window.harness.state().document().unwrap().problems.clone();
    assert!(problems.is_empty(), "{problems:?}");
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn makes_a_clip_of_its_own() {
    let folder = copy_of("_template", "clip");
    let text = std::fs::read_to_string(folder.join("character.toml")).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    window.press("New clip");
    window
        .harness
        .event(eframe::egui::Event::Text("nod".into()));
    window.run(3);
    window.picture("timeline-name");
    window.press("Make it");
    window.settle();
    window.run(3);
    assert_eq!(window.playing(), ("nod".to_string(), 0.5));
    let head = window.limb("head");
    window.pull(head, vec2(40.0, 10.0));
    window.release(head + vec2(40.0, 10.0));
    let lines = added(&text, &window.text());
    assert_eq!(lines[..2], ["[clip.nod]", "length = 1.0"]);
    assert!(
        lines[2].starts_with("head = [[0.0, ") && lines[2].contains("[0.5, "),
        "{lines:?}"
    );
    // A wave of the body type as keys.
    window.press("idle");
    window.press("an_l");
    window.press("Turn into keys");
    window.settle();
    let line = added(&text, &window.text()).pop().unwrap();
    assert!(
        line.starts_with("an_l = [[0.0, ") && line.contains(", -1.8], "),
        "{line}"
    );
    window.command(Modifiers::COMMAND, Key::S);
    assert!(bonekit_core::compile_folder(&folder).is_ok());
    window.picture("timeline-own");
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn every_save_puts_the_character_into_the_game() {
    let folder = copy_of("_template", "game");
    let game = folder.parent().unwrap().join("game");
    std::fs::create_dir_all(&game).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    window.harness.state_mut().set_game(Some(game.clone()));
    window.settle();
    let built = || std::fs::read(game.join("_template.bonekit")).unwrap();
    let same = || bonekit_core::compile_folder(&folder).ok().unwrap().bytes;
    assert!(built() == same());
    let first = built();
    window.press("Joints");
    window.press("head");
    window.key(Key::ArrowLeft);
    window.command(Modifiers::COMMAND, Key::S);
    assert!(built() == same() && built() != first);
    window.picture("joints-saved");
    // The next start remembers it.
    let again = Window::open(Some(folder.clone()));
    let document = again.harness.state().document().unwrap();
    assert_eq!(document.game.as_ref(), Some(&game));
    // In the settings it can be stopped.
    window.command(Modifiers::COMMAND, Key::Comma);
    window.press("Files");
    let name = folder.parent().unwrap().file_name().unwrap();
    let stop = format!("Stop building {}/_template", name.display());
    window.press(&stop);
    assert!(window.harness.query_by_label(&stop).is_none());
    assert_eq!(window.harness.state().document().unwrap().game, None);
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn never_loses_a_change_without_asking() {
    let folder = copy_of("oren", "clash");
    let file = folder.join("character.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    window.press("Joints");
    window.press("head");
    window.key(Key::ArrowDown);
    let mine = window.text();
    // Closing waits for an answer.
    let close = eframe::egui::ViewportEvent::Close;
    let input = window.harness.input_mut();
    let root = eframe::egui::ViewportId::ROOT;
    input.viewports.entry(root).or_default().events.push(close);
    window.run(3);
    window.picture("question-close");
    window.press("Go back");
    assert_eq!(window.text(), mine);
    // Another program saves in between.
    let other = text.replace("size = ", "size  = ");
    std::fs::write(&file, &other).unwrap();
    let start = Instant::now();
    while window.harness.state().document().unwrap().clash.is_none() {
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(20));
        window.run(1);
    }
    window.run(3);
    window.press("Take the file");
    window.settle();
    assert_eq!(window.text(), other);
    window.command(Modifiers::COMMAND, Key::Z);
    assert_eq!(window.text(), mine);
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn brings_back_what_was_not_saved_when_the_system_ended_it() {
    let folder = copy_of("naga", "exit");
    let file = folder.join("character.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    window.press("Joints");
    window.press("head");
    window.key(Key::ArrowUp);
    let mine = window.text();
    eframe::App::on_exit(window.harness.state_mut());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    let mut again = Window::open(Some(folder.clone()));
    assert_eq!(again.text(), mine);
    assert!(again.harness.state().document().unwrap().unsaved());
    again.command(Modifiers::COMMAND, Key::Z);
    assert_eq!(again.text(), text);
    // Only once.
    let third = Window::open(Some(folder.clone()));
    assert_eq!(third.text(), text);
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn says_what_bonekit_check_says() {
    for id in ["kirana", "oren", "gupala", "jalak", "naga"] {
        let window = Window::open(Some(root().join("characters").join(id)));
        let document = window.harness.state().document().unwrap();
        assert_eq!(document.hints, Some(vec![]), "{id}");
        window.harness.get_by_label("idle");
    }
    // Under another name it is a copy, and that is worth a hint.
    let folder = copy_of("kirana", "hints");
    let copy = folder.with_file_name("ayu");
    std::fs::rename(&folder, &copy).unwrap();
    let mut window = Window::open(Some(copy.clone()));
    window.press("1 hint");
    let hints = window.harness.state().document().unwrap().hints.clone();
    let hint = hints.unwrap().remove(0);
    assert!(
        hint.starts_with("drawing.svg:") && hint.contains("the example kirana"),
        "{hint}"
    );
    window.harness.get_by_label(&hint);
    window.picture("look-hints");
    window.press("Close");
    assert!(window.harness.query_by_label(&hint).is_none());
    std::fs::remove_dir_all(copy.parent().unwrap()).unwrap();
}

#[test]
fn stands_on_a_plain_sheet_or_under_a_sky() {
    let mut window = Window::sized(
        Some(root().join("characters/oren")),
        vec2(960.0, 600.0),
        1.0,
    );
    window.press("walk");
    window.run(20);
    window.picture("look-small");
    window.press("Shown on the stage");
    let alone = kit::settings_alone();
    window.press("Sky and grass");
    window.run(3);
    window.picture("look-sky");
    window.press("Sky and grass");
    drop(alone);
    window.press("Shown on the stage");
    window.press("Pose");
    window.run(3);
    window.picture("look-small-pose");
}

#[test]
fn hides_the_chat_and_opens_another_character_from_the_bar() {
    let mut window = Window::open(Some(root().join("characters/kirana")));
    window.press("Pose");
    let stage = |w: &Window| w.harness.get_by_label("Larger").rect().right();
    let before = stage(&window);
    let alone = kit::settings_alone();
    window.press("Hide the right column");
    assert!(
        window
            .harness
            .query_by_label("Say what should change")
            .is_none()
    );
    assert!((stage(&window) - before - 348.0).abs() < 1.0);
    window.picture("bar-no-chat");
    window.press("Show the right column");
    drop(alone);
    window.harness.get_by_label("Say what should change");
    // The list at the name. A press beside it closes it and does nothing else.
    window.press("Open");
    window.harness.get_by_label("Open a folder");
    window.picture("bar-list");
    window.harness.hover_at(pos2(700.0, 500.0));
    window.harness.drag_at(pos2(700.0, 500.0));
    window.release(pos2(700.0, 500.0));
    assert!(window.harness.query_by_label("Open a folder").is_none());
    window.press("Open");
    let all = window.harness.get_all_by_label("Start screen");
    all.last().unwrap().click();
    window.run(3);
    window.settle();
    assert!(window.harness.state().document().is_none());
}

/// The one button that matters is filled with the accent, and a stage is chosen by its picture.
#[test]
fn shows_what_matters_and_what_is_chosen_in_the_accent() {
    const ACCENT: [u8; 3] = [0xc5, 0x41, 0x1f];
    let mut window = Window::open(Some(root().join("characters")));
    let has = |window: &mut Window, r: Rect| {
        let picture = window.harness.render().unwrap();
        let [x, y] =
            [r.left()..r.right(), r.top()..r.bottom()].map(|s| s.start as u32..s.end as u32);
        y.flat_map(|y| x.clone().map(move |x| (x, y)))
            .any(|(x, y)| picture.get_pixel(x, y).0[..3] == ACCENT)
    };
    let button = window.harness.get_by_label("Start drawing").rect();
    assert!(has(&mut window, button));
    window.press("Settings");
    window.press("Editor");
    for (name, on) in [("Plain", true), ("Sky and grass", false)] {
        window.harness.get_by_label(name).scroll_to_me();
        window.run(20);
        let tile = window.harness.get_by_label(name).rect();
        assert_eq!(has(&mut window, tile), on, "{name}");
    }
    // The keys are drawn, and still said in words.
    window.press("Shortcuts");
    let undo = if cfg!(target_os = "macos") {
        "Undo: Cmd+Z"
    } else {
        "Undo: Ctrl+Z"
    };
    window.harness.get_by_label(undo);
}

#[test]
fn remembers_what_the_settings_say() {
    let mut window = Window::open(Some(root().join("characters/kirana")));
    let folder = PathBuf::from(std::env::var_os("BONEKIT_EDITOR_SETTINGS").unwrap());
    let word = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
    let alone = kit::settings_alone();
    window.press("Open");
    window.press("Settings");
    for page in ["Agents", "Files", "Shortcuts", "About", "Editor"] {
        window.press(page);
        window.picture(&format!("settings-{}", page.to_lowercase()));
    }
    window.press("Less");
    window.press("Sky and grass");
    window.press("Pictures of moves");
    window.press("Right column");
    window.press("125%");
    window.picture("settings-changed");
    assert_eq!(word("motion.txt"), "less");
    assert_eq!(word("backdrop.txt"), "sky");
    assert_eq!(word("pictures-of-moves.txt"), "hidden");
    assert_eq!(word("dock.txt"), "hidden");
    assert_eq!(word("size.txt"), "1.25");
    // The character is as it was, and what was set holds for it.
    window.key(Key::Escape);
    window.settle();
    assert_eq!(window.harness.state().document().unwrap().name, "kirana");
    assert!(window.harness.state().pictured().is_empty());
    let chat = "Say what should change";
    assert!(window.harness.query_by_label(chat).is_none());
    window.command(Modifiers::COMMAND, Key::Comma);
    window.press("Editor");
    let all = [
        "100%",
        "As the system",
        "Plain",
        "Pictures of moves",
        "Right column",
    ];
    all.iter().for_each(|name| window.press(name));
    assert_eq!(word("size.txt"), "1");
    for name in ["motion", "backdrop", "pictures-of-moves", "dock", "size"] {
        std::fs::remove_file(folder.join(format!("{name}.txt"))).unwrap();
    }
    drop(alone);
    window.press("Back to kirana");
    window.harness.get_by_label(chat);
}

/// How the start screen and the settings look in windows of other sizes. Nobody compares these pictures.
#[test]
fn paints_the_start_and_the_settings() {
    for (name, size, zoom) in [
        ("small", vec2(960.0, 600.0), 1.0),
        ("usual", vec2(1600.0, 1000.0), 2.0),
        ("large", vec2(2200.0, 1200.0), 1.0),
    ] {
        let mut window = Window::sized(Some(root().join("characters")), size, zoom);
        window.picture(&format!("look-start-{name}"));
        let at = window.harness.get_by_label("Open naga").rect().center();
        window.harness.hover_at(at);
        window.run(40);
        window.picture(&format!("look-start-{name}-hover"));
        window.press("Settings");
        window.picture(&format!("look-settings-{name}"));
    }
}

#[test]
fn takes_a_bone_from_the_tree() {
    let mut window = Window::open(Some(root().join("characters/kirana")));
    // Hair is closed, and opens with the arrow in front of it.
    assert!(window.harness.query_by_label("bone pt3").is_none());
    window.press("Open pt1");
    window.press("Open pt2");
    // At its name: so deep in the tree the arrow stands in the middle of the row.
    let row = window.harness.get_by_label("bone pt3").rect();
    let name = row.right_center() - vec2(80.0, 0.0);
    window.harness.hover_at(name);
    window.run(1);
    window.harness.drag_at(name);
    window.run(1);
    window.release(name);
    let line = window.for_agent();
    assert!(
        line.contains(", bone pt3 of the chain ponytail: "),
        "{line}"
    );
    // What is taken on the stage or in the timeline comes into view in the tree, and its group in the timeline.
    window.press("attack");
    window.press("Near arm, 4");
    assert!(window.harness.query_by_label("an_h").is_none());
    window.press("bone an_h");
    window.harness.get_by_label("an_h");
    window.press("chest");
    let on = window.harness.get_by_label("bone chest");
    assert_eq!(on.accesskit_node().toggled(), Some(Toggled::True));
    // In Joints it is the joint.
    window.press("Joints");
    window.press("bone an_l");
    let line = window.for_agent();
    assert!(line.starts_with("kirana, an_l at [390, 478]"), "{line}");
    // Groups of clips fold too, and open for the clip that is chosen by the keys.
    window.press("Watch");
    window.press("brake");
    window.press("Air, 4");
    assert!(window.harness.query_by_label("rise").is_none());
    window.key(Key::ArrowDown);
    window.key(Key::ArrowDown);
    assert_eq!(window.playing().0, "rise");
    window.harness.get_by_label("rise");
}

#[test]
fn changes_a_key_and_a_joint_by_their_numbers() {
    let folder = copy_of("kirana", "numbers");
    let text = std::fs::read_to_string(folder.join("character.toml")).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    window.press("Pose");
    window.press("attack");
    window.press("bone an_u");
    window.harness.state_mut().seek(0.27);
    window.settle();
    window.run(3);
    assert!(text.contains("[0.21, -98.0, 1.4], [0.25, -72.0, 0.5], [0.36, -68.0"));
    let number = |window: &Window, name: &str| window.harness.get_by_label(name).rect().center();
    // It is a drag from the first step on that is farther than 6 pixels from the press.
    // The key before the moment in view, without going there.
    let at = number(&window, "Turn at the key");
    window.pull(at, vec2(-10.0, 0.0));
    window.release(at - vec2(10.0, 0.0));
    let line = &added(&text, &window.text())[0];
    assert!(line.contains("1.4], [0.25, -77.0, 0.5], "), "{line}");
    assert!((window.playing().1 - 0.27).abs() < 1e-9);
    window.command(Modifiers::COMMAND, Key::Z);
    assert_eq!(window.text(), text);
    let at = number(&window, "Time");
    window.pull(at, vec2(-9.0, 0.0));
    window.release(at - vec2(9.0, 0.0));
    let line = &added(&text, &window.text())[0];
    assert!(line.contains("[0.22, -72.0, 0.5]"), "{line}");
    window.command(Modifiers::COMMAND, Key::Z);
    assert_eq!(window.text(), text);
    // To the key after it, and back.
    window.press("Key after");
    assert!((window.playing().1 - 0.36).abs() < 1e-6);
    window.press("Key before");
    assert!((window.playing().1 - 0.25).abs() < 1e-6);
    // The joint is a line of its own. A pulled number goes to the roundest one within reach, here from 399.
    let at = number(&window, "Joint X");
    window.pull(at, vec2(10.0, 0.0));
    window.release(at + vec2(10.0, 0.0));
    assert_eq!(
        added(&text, &window.text()),
        [r#"an_u = ["chest", [400, 420]]"#]
    );
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn changes_what_an_attack_hits_by_its_numbers() {
    let folder = copy_of("naga", "hit");
    let text = std::fs::read_to_string(folder.join("character.toml")).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    window.press("Pose");
    window.press("attack");
    let at = window
        .harness
        .get_by_label("Hit area width")
        .rect()
        .center();
    window.pull(at, vec2(12.0, 0.0));
    window.release(at + vec2(12.0, 0.0));
    // It goes to the roundest number within reach.
    let lines = added(&text, &window.text());
    assert_eq!(lines, ["hit = [565, 386, 385, 133]"]);
    window.command(Modifiers::COMMAND, Key::Z);
    assert_eq!(window.text(), text);
    // The bones can be hidden while it is posed, and a limb can still be taken.
    window.press("Bones");
    window.picture("pose-no-bones");
    window.press("head");
    window.harness.get_by_label("Joint X");
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn pulls_a_key_on_its_curve() {
    let folder = copy_of("kirana", "curves");
    let text = std::fs::read_to_string(folder.join("character.toml")).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    window.press("Pose");
    window.press("attack");
    window.press("an_u");
    window.press("Curves");
    window.run(3);
    let field = window.harness.get_by_label("Values over the clip").rect();
    let x = |second: f64| 262.0 + (1070.0 - 262.0) * (second / 0.62) as f32;
    // With another layer in hand, down the line of the key at 0.36 until a press takes the arm.
    let find = |window: &mut Window| {
        window.press("an_l");
        let mut y = field.top();
        loop {
            assert!(y < field.bottom(), "no key on the curve");
            let (at, before) = (pos2(x(0.36), y), window.text());
            window.harness.hover_at(at);
            window.run(1);
            window.harness.drag_at(at);
            window.run(1);
            window.harness.drop_at(at);
            window.settle();
            assert_eq!(window.text(), before, "a press alone changes nothing");
            if window.for_agent().contains("bone an_u: -68 degrees") {
                return at;
            }
            y += 6.0;
        }
    };
    let key = find(&mut window);
    window.pull(key, vec2(0.0, 24.0));
    window.picture("curves-pull");
    window.release(key + vec2(0.0, 24.0));
    let line = &added(&text, &window.text())[0];
    assert!(line.contains("[0.25, -72.0, 0.5], [0.36, -") && !line.contains("[0.36, -68.0"));
    let problems = window.harness.state().document().unwrap().problems.clone();
    assert!(problems.is_empty(), "{problems:?}");
    window.command(Modifiers::COMMAND, Key::Z);
    assert_eq!(window.text(), text);
    // Sideways it is another second.
    let key = find(&mut window);
    window.pull(key, vec2(x(0.42) - x(0.36), 0.0));
    window.release(pos2(x(0.42), key.y));
    let line = &added(&text, &window.text())[0];
    assert!(line.contains("[0.42, -68.0"), "{line}");
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn shows_the_boxes_of_the_game() {
    let mut window = Window::open(Some(root().join("characters/jalak")));
    window.press("attack");
    window.harness.state_mut().seek(0.22);
    window.run(3);
    window.press("Shown on the stage");
    window.press("Body");
    window.press("Bones");
    window.picture("boxes");
    // Off again, and a clip without a hit has no switch for it.
    window.press("Hit area");
    window.press("Body");
    window.press("walk");
    window.run(2);
    let hit = window.harness.get_by_label("Hit area");
    assert!(hit.accesskit_node().is_disabled());
    window.press("Rulers");
    window.press("Grid");
    window.press("Shown on the stage");
    assert!(window.harness.query_by_label("Rulers").is_none());
    window.press("Larger");
    window.press("All of it");
    window.picture("boxes-off");
}

#[test]
fn small_pictures_follow_the_moves() {
    let folder = copy_of("kirana", "moves");
    let data = folder.join("character.toml");
    let text = std::fs::read_to_string(&data).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    let first = window.harness.state().pictured();
    let clips = |app: &App| {
        let shown = app.document().unwrap().character.clone().unwrap();
        shown.character.clips.len()
    };
    assert_eq!(first.len(), clips(window.harness.state()));
    // Only what looks different is painted again, whoever has changed it.
    let harder = text.replacen("[0.21, -98.0", "[0.21, -140.0", 1);
    assert!(harder != text, "the example has changed");
    std::fs::write(&data, &harder).unwrap();
    window.until(|app| app.document().unwrap().version == 2);
    let changed = |a: &BTreeMap<_, _>, b: &BTreeMap<String, _>| {
        let new = b.iter().filter(|(name, id)| a.get(*name) != Some(*id));
        new.map(|(name, _)| name.clone()).collect::<Vec<_>>()
    };
    let second = window.harness.state().pictured();
    assert_eq!(changed(&first, &second), ["attack"]);
    window.command(Modifiers::COMMAND, Key::Z);
    let third = window.harness.state().pictured();
    assert_eq!(changed(&second, &third), ["attack"]);
    // Another drawing is in all of them, and a new move gets one too.
    let drawing = folder.join("drawing.svg");
    let art = std::fs::read_to_string(&drawing).unwrap();
    let art = art.replacen("<g id=\"sash\"", "<g opacity=\"0.5\" id=\"sash\"", 1);
    std::fs::write(&drawing, art).unwrap();
    window.until(|app| app.document().unwrap().version == 4);
    let fourth = window.harness.state().pictured();
    assert_eq!(changed(&third, &fourth).len(), first.len());
    // Switched off, and that is remembered.
    window.press("Shown on the stage");
    let alone = kit::settings_alone();
    window.press("Pictures of moves");
    assert!(window.harness.state().pictured().is_empty());
    let settings = PathBuf::from(std::env::var_os("BONEKIT_EDITOR_SETTINGS").unwrap());
    let file = settings.join("pictures-of-moves.txt");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "hidden");
    window.picture("moves-hidden");
    window.press("Pictures of moves");
    window.settle();
    assert_eq!(window.harness.state().pictured().len(), first.len());
    std::fs::remove_file(file).unwrap();
    drop(alone);
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

/// Nothing on the screen offers a mascot what only a character for a game can do.
#[test]
fn follows_the_kind_of_the_character() {
    let mut window = Window::open(Some(root().join("characters/_mascot")));
    window.settle();
    let there = |window: &Window, name: &str| window.harness.query_by_label(name).is_some();
    let heading = |window: &Window, name: &str| {
        let begin = format!("{name}, ");
        let all = window.harness.query_all_by_label_contains(&begin);
        all.count() > 0
    };
    window.press("cheer");
    window.run(30);
    let of_a_game = [
        "walk",
        "attack",
        "On the move",
        "Hit area",
        "Build for the game",
    ];
    for name in of_a_game {
        assert!(!there(&window, name), "{name}");
    }
    for name in ["Ground", "Air", "Fight", "Hurt"] {
        assert!(!heading(&window, name), "{name}");
    }
    assert!(heading(&window, "Standing") && heading(&window, "Clips"));
    for name in ["idle", "wave", "talk", "Facing left", "Build for the page"] {
        assert!(there(&window, name), "{name}");
    }
    window.press("Shown on the stage");
    assert!(there(&window, "Rulers") && !there(&window, "Body"));
    window.picture("mascot-list");
    window.press("Shown on the stage");
    // It plays a clip over its idle, also after the key that lets a character for a game walk.
    window.key(Key::M);
    window.harness.state_mut().seek(0.6);
    window.run(3);
    assert_eq!(window.playing().0, "cheer");
    window.picture("mascot-watch");
    window.press("Pose");
    window.press("wave");
    window.press("arm_r1");
    window.harness.state_mut().seek(0.5);
    window.run(3);
    window.picture("mascot-pose");
    window.press("Joints");
    window.run(3);
    window.picture("mascot-joints");
    // The names of a game stay free of clips of its own.
    window.press("Watch");
    window.press("New clip");
    window.run(2);
    window
        .harness
        .event(eframe::egui::Event::Text("walk".into()));
    window.run(2);
    window.press("Make it");
    assert!(!window.text().contains("[clip.walk]"));
    window.press("Go back");

    let mut window = Window::open(Some(root().join("characters/kirana")));
    window.settle();
    for name in ["Ground", "Air", "Fight", "Hurt"] {
        assert!(heading(&window, name), "{name}");
    }
    window.press("attack");
    window.run(2);
    for name in ["On the move", "Hit area", "Build for the game"] {
        assert!(there(&window, name), "{name}");
    }
    window.press("Shown on the stage");
    assert!(there(&window, "Body") && !heading(&window, "Standing"));
}

/// For docs/media/, which takes them as .webp files, and large ones to hold beside a design.
#[test]
fn paints_the_pictures_of_the_documents() {
    let top = kit::own_folder("pictures");
    // A new copy for each window. What is changed and not saved is put aside in the folder, and the next window, also one
    // of another test, would bring it back.
    let copies = std::cell::Cell::new(0);
    let kirana = || {
        copies.set(copies.get() + 1);
        let folder = top.join(copies.get().to_string()).join("characters/kirana");
        std::fs::create_dir_all(&folder).unwrap();
        for file in ["character.toml", "drawing.svg"] {
            let from = root().join("characters/kirana").join(file);
            std::fs::copy(from, folder.join(file)).unwrap();
        }
        folder
    };
    let folder_of_programs = top.join("any");
    let sized = |folder: &Path, size, zoom| {
        let mut window = Window::sized(Some(folder.into()), size, zoom);
        // So that the panel looks as it does with an agent.
        let place = programs(&folder_of_programs, &["claude-agent-acp", "bonekit"]);
        window.harness.state_mut().look_for_agents_in(place);
        window.run(3);
        window
    };
    let open = |folder: &Path| sized(folder, vec2(1440.0, 900.0), 1.5);
    let mut window = open(&kirana());
    window.press("walk");
    window.run(30);
    window.picture("doc-editor");
    window.press("Joints");
    let elbow = window.spot("an_l");
    window.pull(elbow, vec2(-12.0, 9.0));
    window.run(20);
    window.picture("doc-editor-joints");
    let mut window = open(&kirana());
    window.press("Pose");
    window.press("attack");
    window.press("an_u");
    window.harness.state_mut().seek(0.25);
    window.run(2);
    let arm = window.limb("an_u");
    window.pull(arm, vec2(6.0, -14.0));
    window.run(8);
    window.picture("doc-editor-pose");
    let mut window = open(&kirana());
    window.press("Pose");
    window.press("attack");
    window.press("chest");
    window.harness.state_mut().seek(0.22);
    window.run(3);
    window.press("starts slowly");
    window.picture("doc-editor-timeline");
    let mut window = open(&kirana());
    window.press("Pose");
    window.press("attack");
    window.press("an_u");
    window.harness.state_mut().seek(0.25);
    window.press("Curves");
    window.run(3);
    window.picture("doc-editor-curves");
    let folder = kirana();
    let mut window = open(&folder);
    let data = folder.join("character.toml");
    let text = std::fs::read_to_string(&data).unwrap();
    let text = text.replacen("[390, 478]]", "[384, 480]]", 1).replacen(
        "chest = [[0.0, 0.0], [0.14, -22.0",
        "chest = [[0.0, 0.0], [0.14, -26.0",
        1,
    );
    std::fs::write(&data, text).unwrap();
    window.until(|app| !app.document().unwrap().news_in_words().is_empty());
    window.press("attack");
    window.key(Key::Space);
    window.picture("doc-editor-agent");

    let mut window = sized(&kirana(), vec2(1600.0, 1000.0), 2.0);
    window.press("walk");
    window.run(30);
    window.picture("large-watch");
    window.press("Joints");
    window.press("an_l");
    window.run(120);
    window.picture("large-joints");
    window.press("Pose");
    window.press("attack");
    window.press("an_u");
    window.harness.state_mut().seek(0.27);
    window.run(3);
    window.picture("large-pose");
    window.press("Curves");
    window.run(3);
    window.picture("large-curves");
    std::fs::remove_dir_all(&top).unwrap();
}

#[test]
fn begins_with_the_characters_of_a_folder() {
    let top = copy_of("kirana", "start").parent().unwrap().to_path_buf();
    for id in ["oren", "jalak"] {
        let from = root().join("characters").join(id);
        std::fs::create_dir_all(top.join(id)).unwrap();
        for file in ["character.toml", "drawing.svg"] {
            std::fs::copy(from.join(file), top.join(id).join(file)).unwrap();
        }
    }
    std::fs::create_dir_all(top.join("notes")).unwrap();
    let mut window = Window::open(Some(top.clone()));
    assert!(window.harness.query_by_label("Open notes").is_none());
    window.press("Open jalak");
    window.settle();
    assert_eq!(window.harness.state().document().unwrap().name, "jalak");
    // Closing it, but not over a change that is not saved.
    window.press("Joints");
    window.press("head");
    window.key(Key::ArrowUp);
    window.press("Close jalak");
    window.press("Go back");
    assert!(window.harness.state().document().is_some());
    window.press("Close jalak");
    window.press("Throw away");
    window.settle();
    assert!(window.harness.state().document().is_none());
    // The one that was opened last comes first.
    let left = |name: &str| window.harness.get_by_label(name).rect().left();
    assert!(left("Open jalak") < left("Open kirana") && left("Open kirana") < left("Open oren"));
    // One that comes while it is open is seen, and so is a mistake.
    std::fs::create_dir_all(top.join("naga")).unwrap();
    for file in ["drawing.svg", "character.toml"] {
        let from = root().join("characters/naga").join(file);
        std::fs::copy(from, top.join("naga").join(file)).unwrap();
    }
    let file = top.join("oren/character.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replacen("[parts]", "[parts", 1)).unwrap();
    let start = Instant::now();
    while window.harness.query_by_label("Open naga").is_none() {
        assert!(start.elapsed() < Duration::from_secs(20), "it was not seen");
        std::thread::sleep(Duration::from_millis(50));
        window.run(1);
    }
    window.settle();
    window.picture("start-changed");
    window.press("Open oren");
    window.settle();
    assert_eq!(window.harness.state().document().unwrap().problems.len(), 1);
    std::fs::remove_dir_all(top).unwrap();
}

#[test]
fn says_what_to_do_when_nothing_is_open() {
    let mut window = Window::open(None);
    window.harness.get_by_label("Open a folder");
    window.picture("viewer-empty");
    let mut window = Window::open(Some(root().join("no/such/folder")));
    let document = window.harness.state().document().unwrap();
    assert!(document.problems[0].contains("cannot be read"));
    window.picture("viewer-missing");
}

#[test]
#[ignore = "only measures"]
fn how_long_a_frame_takes() {
    let mut window = Window::open(Some(root().join("characters/kirana")));
    for clip in ["idle", "walk", "attack"] {
        window.press(clip);
        let start = Instant::now();
        window.harness.run_steps(600);
        let each = start.elapsed().as_secs_f64() * 1000.0 / 600.0;
        println!("{clip}: {each:.2} ms a frame, without painting the window itself");
    }
}

/// The list of moves at the size of a real screen, and in a window that is high enough for all of it.
#[test]
fn paints_the_lists_of_moves() {
    for id in [
        "kirana", "naga", "gupala", "_mascot", "_switch", "oren", "jalak", "raka",
    ] {
        for (name, high) in [("moves", 900.0), ("moves-all", 1700.0)] {
            let folder = root().join("characters").join(id);
            let mut window = Window::sized(Some(folder), vec2(1440.0, high), 2.0);
            window.press("idle");
            window.run(30);
            window.picture(&format!("{name}-{id}"));
        }
    }
    let size = vec2(960.0, 640.0);
    let mut window = Window::sized(Some(root().join("characters/kirana")), size, 2.0);
    window.run(30);
    window.picture("moves-narrow");
}

/// Opens characters and changes one move of them, and says how long the window needs for it.
#[test]
#[ignore = "only measures"]
fn how_long_a_character_takes() {
    for id in ["kirana", "gupala"] {
        let (mut opening, mut changing) = (vec![], vec![]);
        for _ in 0..7 {
            let folder = copy_of(id, "speed");
            let mut window = Window::open(None);
            kit::drop_files(&mut window, &[&folder]);
            opening.push(frames(&mut window, |app| {
                app.document().is_some_and(|d| d.version == 1)
            }));
            let data = folder.join("character.toml");
            let text = std::fs::read_to_string(&data).unwrap();
            // A strike that hits later, so its telling moment is another one.
            let attack = text.find("[attack]").unwrap();
            let active = "active = [0.";
            let digit = attack + text[attack..].find(active).unwrap() + active.len();
            let later = text[digit..=digit].parse::<u8>().unwrap() + 1;
            let text = format!("{}{later}{}", &text[..digit], &text[digit + 1..]);
            std::fs::write(&data, text).unwrap();
            changing.push(frames(&mut window, |app| {
                app.document().unwrap().version == 2
            }));
            std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
        }
        for (what, mut all) in [("opened", opening), ("changed", changing)] {
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (sum, longest) = all[all.len() / 2];
            println!("{id} {what}: {sum:.1} ms for 60 frames, the longest {longest:.1} ms");
        }
    }
}

/// How long the frame that shows something and the 59 after it take, and the longest of them, in ms.
fn frames(window: &mut Window, there: impl Fn(&App) -> bool) -> (f64, f64) {
    let start = Instant::now();
    let mut all = vec![];
    while all.len() < 60 {
        assert!(start.elapsed() < Duration::from_secs(20), "it never came");
        let one = Instant::now();
        window.run(1);
        let took = one.elapsed().as_secs_f64() * 1000.0;
        if there(window.harness.state()) {
            all.push(took);
        } else {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    let longest = all.iter().copied().fold(0.0, f64::max);
    (all.iter().sum(), longest)
}

/// The line of character.toml in which something stands, counted from 1.
fn line_of(text: &str, what: &str) -> usize {
    text[..text.find(what).unwrap()].matches('\n').count() + 1
}

#[test]
fn gives_an_agent_one_line_about_what_is_in_hand() {
    let folder = copy_of("kirana", "agent");
    let text = std::fs::read_to_string(folder.join("character.toml")).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    // A clip that is only built in, and one of the file.
    window.press("stun");
    window.key(Key::Space);
    let line = window.for_agent();
    assert!(
        line.starts_with("kirana, [stun] at ")
            && line.ends_with(" s, built in, no section [stun] in character.toml yet"),
        "{line}"
    );
    window.press("Pose");
    window.press("attack");
    window.harness.state_mut().seek(0.22);
    window.run(2);
    let section = line_of(&text, "[attack]");
    let line = window.for_agent();
    assert!(
        line.starts_with("kirana, [attack] at 0.22 s, section in character.toml line "),
        "{line}"
    );
    assert_eq!(
        line.rsplit(' ').next().unwrap().parse::<usize>().unwrap(),
        section
    );
    // A limb by the hand.
    let arm = window.limb("an_l");
    window.harness.hover_at(arm);
    window.run(1);
    window.harness.drag_at(arm);
    window.run(1);
    window.release(arm);
    let line = window.for_agent();
    let written = text[text.find("[attack]").unwrap()..]
        .find("\nan_l = ")
        .unwrap();
    let written = text[..text.find("[attack]").unwrap() + written + 1]
        .matches('\n')
        .count()
        + 1;
    assert!(
        line.starts_with("kirana, [attack] at 0.22 s, bone an_l: "),
        "{line}"
    );
    assert!(
        line.ends_with(&format!(" degrees, character.toml line {written}")),
        "{line}"
    );
    window.picture("agent-copied");
    // Plain copying still takes the key and not this line.
    window.press("wave");
    // A point of the drawing, by the button.
    window.press("Joints");
    window.press("an_l");
    window.harness.get_by_label("Copy for agent").click();
    window.run(1);
    let mut line = window.copied();
    for _ in 0..3 {
        window.run(1);
        line = line.or(window.copied());
    }
    let wanted = format!(
        "kirana, an_l at [390, 478] in drawing.svg, hangs on an_u, moves arm_near, character.toml line {}",
        line_of(&text, "an_l = [\"an_u\"")
    );
    assert_eq!(line.unwrap(), wanted);
    // What the disk does not have yet is said, because the agent would look in vain.
    window.key(Key::ArrowLeft);
    window.settle();
    assert!(
        window
            .for_agent()
            .ends_with(", changed here and not saved yet")
    );
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn marks_what_another_program_has_changed() {
    let folder = copy_of("kirana", "news");
    let [data, drawing] = ["character.toml", "drawing.svg"].map(|f| folder.join(f));
    let text = std::fs::read_to_string(&data).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    let news = |app: &App| app.document().unwrap().news_in_words();
    assert_eq!(news(window.harness.state()), "");
    // First the drawing, then the data with a mistake, then both are right. All of it counts as one change.
    let art = std::fs::read_to_string(&drawing).unwrap();
    std::fs::write(
        &drawing,
        art.replacen("<g id=\"sash\"", "<g opacity=\"0.95\" id=\"sash\"", 1),
    )
    .unwrap();
    window.until(|app| !news(app).is_empty());
    assert_eq!(news(window.harness.state()), "sash");
    let mistake = text.replacen("[parts]", "[parts", 1);
    std::fs::write(&data, mistake).unwrap();
    window.until(|app| !app.document().unwrap().problems.is_empty());
    let right = text
        .replacen(
            "an_l = [\"an_u\", [390, 478]]",
            "an_l = [\"an_u\", [384, 480]]",
            1,
        )
        .replacen(
            "chest = [[0.0, 0.0], [0.14, -22.0",
            "chest = [[0.0, 0.0], [0.14, -26.0",
            1,
        );
    assert!(right.contains("chest = [[0.0, 0.0], [0.14, -26.0") && right.contains("[384, 480]"));
    std::fs::write(&data, right).unwrap();
    window.until(|app| news(app).contains("[attack]"));
    assert_eq!(news(window.harness.state()), "an_l, sash, [attack] chest");
    window
        .harness
        .get_by_label("Changed by another program: an_l, sash, [attack] chest");
    // Reading about it does not say that it was seen on the stage.
    window.press("Changed by another program: an_l, sash, [attack] chest");
    assert_eq!(news(window.harness.state()), "an_l, sash, [attack] chest");
    // Going to the clip that has a mark keeps the marks, or nobody would see the layers.
    window.press("attack");
    window.key(Key::Space);
    window.picture("agent-news");
    window.press("Joints");
    window.picture("agent-news-joints");
    assert_eq!(news(window.harness.state()), "an_l, sash, [attack] chest");
    // Taking something in hand says that it was seen.
    let hips = window.spot("hips");
    window.harness.hover_at(hips);
    window.run(1);
    window.harness.drag_at(hips);
    window.run(1);
    window.release(hips);
    assert_eq!(news(window.harness.state()), "");
    // What is saved here is no news, and neither is a step back.
    window.key(Key::ArrowLeft);
    window.command(Modifiers::COMMAND, Key::S);
    window.run(40);
    assert_eq!(news(window.harness.state()), "");
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}
