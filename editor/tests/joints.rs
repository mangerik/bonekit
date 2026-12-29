//! The points of Joints over every kind of drawing: the finished UI components, a mascot and the example characters. What
//! has begun on the canvas is in alive.rs.

mod kit;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bonekit_editor::clicks;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, Vec2, pos2, vec2};
use kit::joints::{Dots, dotted, files, go_by_hand, joints, lie_on_the_drawing};
use kit::{Window, copy_of, own_folder, root};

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

const ARROWS: [(Key, Vec2); 4] = [
    (Key::ArrowRight, vec2(1.0, 0.0)),
    (Key::ArrowLeft, vec2(-1.0, 0.0)),
    (Key::ArrowUp, vec2(0.0, -1.0)),
    (Key::ArrowDown, vec2(0.0, 1.0)),
];
const STEPS: [(Modifiers, f32); 2] = [(Modifiers::NONE, 1.0), (Modifiers::SHIFT, 10.0)];

/// What was drawn facing left and began to move stands in a mirror, and what faces right does not.
fn drawn(name: &str, test: &str) -> PathBuf {
    let from = root().join("editor/tests/alive");
    let folder = own_folder(test).join("my-game").join(name);
    std::fs::create_dir_all(&folder).unwrap();
    for (file, to) in [("-moves.svg", "drawing.svg"), (".toml", "character.toml")] {
        std::fs::copy(from.join(format!("{name}{file}")), folder.join(to)).unwrap();
    }
    folder
}

fn remove(folder: &Path) {
    std::fs::remove_dir_all(folder.ancestors().nth(2).unwrap()).unwrap();
}

#[test]
fn an_arrow_key_moves_a_joint_the_way_it_points() {
    for (name, mirror, joint, other) in [
        ("dog", -1.0, "ear_b", "neck"),
        ("bird", 1.0, "wing", "body"),
    ] {
        let folder = drawn(name, "joints-arrows");
        let mut window = Window::open(Some(folder.clone()));
        window.press("Joints");
        window.settle();
        let text = window.text();
        let place = |window: &Window| {
            let all = joints(&files(window));
            all.into_iter().find(|j| j.0 == joint).unwrap().1
        };
        // Against another joint, because the whole drawing may find another place.
        let seen = |window: &Window| window.spot(joint) - window.spot(other);
        kit::joints::choose(&mut window, joint);
        for (keys, by) in STEPS {
            for (key, way) in ARROWS {
                let (old, was) = (place(&window), seen(&window));
                window.command(keys, key);
                let (new, is) = (place(&window), seen(&window));
                let units = [way.x * by * mirror, way.y * by].map(f64::from);
                assert_eq!([new[0] - old[0], new[1] - old[1]], units, "{name} {key:?}");
                assert!(
                    (is - was).dot(way) > 0.2 * by,
                    "{name} {key:?}: {was} to {is}"
                );
                window.command(Modifiers::COMMAND, Key::Z);
                assert_eq!(window.text(), text, "{name} {key:?} goes back");
            }
        }
        window.command(Modifiers::SHIFT, Key::ArrowRight);
        let new = files(&window);
        window.command(Modifiers::COMMAND, Key::S);
        drop(window);
        let saved = std::fs::read_to_string(folder.join("character.toml")).unwrap();
        assert_eq!(saved, new[0]);
        let mut window = Window::open(Some(folder.clone()));
        window.press("Joints");
        assert_eq!(files(&window), new);
        drop(window);
        remove(&folder);
    }
}

#[test]
fn a_click_chooses_a_joint_and_one_beside_it_lets_go() {
    let folder = drawn("bird", "joints-click");
    let mut window = Window::open(Some(folder.clone()));
    window.press("Joints");
    window.settle();
    let click = |window: &mut Window, at: Pos2| {
        window.harness.hover_at(at);
        window.run(2);
        window.harness.drag_at(at);
        window.run(2);
        window.harness.drop_at(at);
        window.run(2);
    };
    let place = |window: &Window| {
        let all = joints(&files(window));
        all.into_iter().find(|j| j.0 == "wing").unwrap().1
    };
    let at = window.spot("wing");
    click(&mut window, at);
    let old = place(&window);
    window.command(Modifiers::NONE, Key::ArrowRight);
    assert_eq!(place(&window), [old[0] + 1.0, old[1]]);
    click(
        &mut window,
        kit::joints::STAGE.left_bottom() + vec2(40.0, -40.0),
    );
    window.command(Modifiers::NONE, Key::ArrowRight);
    assert_eq!(place(&window), [old[0] + 1.0, old[1]], "let go");
    drop(window);
    remove(&folder);
}

/// Draw shows the drawing itself, also what lies in a mirror in it.
#[test]
fn an_arrow_key_moves_a_shape_and_its_points_the_way_it_points() {
    let whole = Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 900.0));
    // The ear of the dog, and the line of a leg.
    for (name, at) in [("dog", [307.0, 190.0]), ("bird", [264.0, 483.6])] {
        let folder = drawn(name, "draw-arrows");
        let mut window = Window::open(Some(folder.clone()));
        window.press("Draw");
        window.settle();
        window.run(40);
        let drawing = files(&window)[1].clone();
        let app = window.harness.state();
        let unit =
            app.place_of_drawing([1.0, 0.0], whole) - app.place_of_drawing([0.0, 0.0], whole);
        let at = app.place_of_drawing(at, whole);
        window.harness.hover_at(at);
        window.harness.drag_at(at);
        window.run(1);
        window.harness.drop_at(at);
        window.run(40);
        let chosen = window.harness.state().chosen_shapes();
        assert_eq!(chosen.len(), 1, "{name}");
        for points in [false, true] {
            if points {
                window.key(Key::A);
                window.run(40);
                let at = window.harness.state().point_of_shape(0, whole).unwrap();
                window.harness.hover_at(at);
                window.harness.drag_at(at);
                window.run(1);
                window.harness.drop_at(at);
                window.run(40);
            }
            let seen = |window: &Window| match points {
                true => window.harness.state().point_of_shape(0, whole).unwrap(),
                false => window.harness.state().shape(&chosen[0], whole).unwrap(),
            };
            for (keys, by) in STEPS {
                for (key, way) in &ARROWS[..2] {
                    let was = seen(&window);
                    window.command(keys, *key);
                    let went = seen(&window) - was;
                    let wanted = *way * by * unit.x;
                    assert!(
                        (went - wanted).length() < 0.1,
                        "{name} {points} {key:?}: {went}, not {wanted}"
                    );
                    window.command(Modifiers::COMMAND, Key::Z);
                    assert_eq!(files(&window)[1], drawing, "{name} {key:?} goes back");
                }
            }
        }
        drop(window);
        remove(&folder);
    }
}

/// Presses and lets go at these places, all of it while one picture is painted. As on Windows the window library has seen
/// the mouse only at the first place, and the system knows the others.
fn within_one_picture(window: &mut Window, does: &[(Duration, bool, Pos2)]) {
    window.harness.hover_at(does[0].2);
    window.run(1);
    // The system counts in pixels.
    let scale = window.harness.ctx.pixels_per_point();
    for (ago, pressed, at) in does {
        let when = Instant::now().checked_sub(*ago).unwrap();
        clicks::tell(PointerButton::Primary, *pressed, (*at * scale).into(), when);
        let event = Event::PointerButton {
            pos: does[0].2,
            button: PointerButton::Primary,
            pressed: *pressed,
            modifiers: Modifiers::NONE,
        };
        window.harness.input_mut().events.push(event);
    }
    let now = window.harness.ctx.input(|i| i.time);
    window.harness.input_mut().time = Some(now + 1.5);
    window.run(1);
    // Every picture takes that long.
    for _ in 0..4 {
        let now = window.harness.ctx.input(|i| i.time);
        window.harness.input_mut().time = Some(now + 1.5);
        window.run(1);
    }
    window.settle();
}

/// Without a graphics card one picture can take longer than all of a quick pull.
#[test]
fn a_joint_is_pulled_and_the_stage_double_clicked_while_one_picture_is_painted() {
    let folder = copy_of("kirana", "slow");
    let mut window = Window::open(Some(folder.clone()));
    window.press("Joints");
    window.settle();
    let ago = Duration::from_millis;
    let (text, from) = (window.text(), window.spot("pt4"));
    let to = from + vec2(40.0, -24.0);
    let does = [(ago(400), true, from), (ago(150), false, to)];
    within_one_picture(&mut window, &does);
    assert_ne!(window.text(), text, "the joint was only chosen");
    let there = window.spot("pt4");
    assert!(there.distance(to) < 1.0, "{there:?} and not {to:?}");

    window.press("Larger");
    let large = window.spot("pt4");
    assert!(large.distance(there) > 1.0);
    let free = pos2(330.0, 560.0);
    let does = [(400, true), (340, false), (240, true), (180, false)];
    let does = does.map(|(at, pressed)| (ago(at), pressed, free));
    within_one_picture(&mut window, &does);
    let back = window.spot("pt4");
    assert!(back.distance(there) < 0.5, "{back:?} and not {there:?}");
    drop(window);
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}
