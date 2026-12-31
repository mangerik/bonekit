//! The mode Draw, used the way a person uses it: with the pointer, the keys, the layers and the numbers. Every test looks
//! at the text of drawing.svg afterwards, because that file is the drawing.

mod kit;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use eframe::egui::{
    Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, Rect, TouchPhase,
    Vec2, pos2, vec2,
};
use egui_kittest::kittest::{NodeT as _, Queryable};
use kit::own;
use kit::{Window, copy_of, own_folder, root};

const SIZE: Vec2 = vec2(1440.0, 900.0);

/// Somebody as a person would draw it, with a colour that has a name, a group and a comment.
const NUBI: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 480 480" width="480" height="480">
  <style>
    .skin { fill: #635BFF }
    .dark { fill: #4A40D8 }
  </style>
  <!-- behind everything -->
  <path id="leg-2" class="dark" d="M330 330h24v56h18a10 10 0 0 1 0 20h-42z"/>
  <path id="leg" class="skin" d="M284 330h24v56h18a10 10 0 0 1 0 20h-42z"/>
  <ellipse id="ear" class="dark" cx="322" cy="120" rx="38" ry="82" transform="rotate(-8 322 120)"/>
  <ellipse id="body" class="skin" cx="314" cy="260" rx="98" ry="112"/>
  <path id="belly" fill="#A9A2FF" d="M330 372C332 300 360 282 408 290C404 330 380 366 330 372Z"/>
  <g id="eyes">
    <circle id="eye" cx="312" cy="218" r="22" fill="#FFFFFF"/>
    <circle cx="318" cy="219" r="11" fill="#17181B"/>
    <circle cx="364" cy="218" r="20" fill="#FFFFFF"/>
    <circle cx="370" cy="219" r="10" fill="#17181B"/>
  </g>
  <path id="tail" class="skin" d="M242 330C214 320 190 300 192 264C194 240 212 226 200 204C188 184 150 200 146 250C142 300 170 330 200 344C224 352 236 344 242 330Z" data-mine="kept"/>
</svg>
"##;

fn drawing(test: &str, text: &str) -> PathBuf {
    let folder = own_folder(&format!("draw-{test}")).join("my-game/nubi");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("drawing.svg"), text).unwrap();
    folder
}

/// Only for a folder of [`drawing`]: one of `copy_of` lies less deep.
fn gone(folder: &Path) {
    own::remove(folder.ancestors().nth(2).unwrap()).unwrap();
}

fn text(window: &Window) -> String {
    window.harness.state().document().unwrap().drawing.clone()
}

/// The lines that are others now.
fn new_lines(old: &str, new: &str) -> Vec<String> {
    let new = new.lines().filter(|l| !old.lines().any(|o| o == *l));
    new.map(|l| l.trim().to_string()).collect()
}

fn at(window: &Window, name: &str) -> Pos2 {
    let whole = Rect::from_min_size(pos2(0.0, 0.0), SIZE);
    let found = window.harness.state().shape(name, whole);
    found.unwrap_or_else(|| panic!("no shape {name}"))
}

/// Px of the window for one unit of the drawing.
fn scale(window: &Window) -> f32 {
    (at(window, "body") - at(window, "eye")).y / 42.0
}

fn chosen(window: &Window) -> Vec<String> {
    window.harness.state().chosen_shapes()
}

fn click(window: &mut Window, at: Pos2) {
    window.harness.hover_at(at);
    window.run(1);
    window.harness.drag_at(at);
    window.run(1);
    window.harness.drop_at(at);
    window.run(2);
}

fn undo(window: &mut Window) {
    window.command(Modifiers::COMMAND, Key::Z);
}

#[test]
fn looks_like_the_plan() {
    let folder = drawing("looks", NUBI);
    let mut window = Window::open(Some(folder.clone()));
    let tail = at(&window, "tail") - vec2(28.0, 0.0) * scale(&window);
    click(&mut window, tail);
    assert_eq!(chosen(&window), ["tail"]);
    window.picture("draw-1440");
    window.document("editor-draw");
    window.press("Choose the fill");
    window.picture("draw-1440-colour");
    let mut small = Window::sized(Some(folder.clone()), vec2(1100.0, 700.0), 1.0);
    small.press("eyes");
    small.picture("draw-1100");
    gone(&folder);
}

/// Pulls from one place to the other with these keys held.
fn pull(window: &mut Window, from: Pos2, by: Vec2, keys: Modifiers) {
    window.harness.event(Event::ModifiersChanged(keys));
    window.pull(from, by);
    window.release(from + by);
    window
        .harness
        .event(Event::ModifiersChanged(Modifiers::NONE));
    window.run(2);
}

/// A number in the column at the right, typed.
fn type_in(window: &mut Window, field: &str, says: &str) {
    window.press(field);
    window.command(Modifiers::COMMAND, Key::A);
    window.harness.event(Event::Text(says.into()));
    window.run(2);
    window.command(Modifiers::NONE, Key::Enter);
}

#[test]
fn a_pull_moves_one_shape_and_changes_only_its_line() {
    let folder = drawing("move", NUBI);
    let mut window = Window::open(Some(folder.clone()));
    let body = at(&window, "body");
    let unit = scale(&window);
    pull(&mut window, body, vec2(40.0, -20.0) * unit, Modifiers::NONE);
    assert_eq!(chosen(&window), ["body"]);
    assert_eq!(
        new_lines(NUBI, &text(&window)),
        [r##"<ellipse id="body" class="skin" cx="354" cy="240" rx="98" ry="112"/>"##]
    );
    // One pull is one step back, however many pictures it took.
    undo(&mut window);
    assert_eq!(text(&window), NUBI);
    window.command(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    assert!(text(&window).contains(r##"cx="354" cy="240""##));
    undo(&mut window);
    // Held with Shift it goes straight.
    let body = at(&window, "body");
    pull(&mut window, body, vec2(30.0, 8.0) * unit, Modifiers::SHIFT);
    assert!(text(&window).contains(r##"cx="344" cy="260""##));
    undo(&mut window);
    // Escape lets go of it where it was.
    window.pull(at(&window, "body"), vec2(50.0, 50.0));
    window.key(Key::Escape);
    window.release(body);
    assert_eq!(text(&window), NUBI);
    gone(&folder);
}

#[test]
fn shapes_are_sized_and_turned_by_hand_and_by_number() {
    let folder = drawing("size", NUBI);
    let mut window = Window::open(Some(folder.clone()));
    let unit = scale(&window);
    let body = at(&window, "body");
    click(&mut window, body);
    // The corner at the bottom right, with the opposite one staying.
    let corner = body + vec2(98.0, 112.0) * unit;
    pull(
        &mut window,
        corner,
        vec2(20.0, 40.0) * unit,
        Modifiers::NONE,
    );
    let new = new_lines(NUBI, &text(&window));
    assert_eq!(
        new,
        [r##"<ellipse id="body" class="skin" cx="324" cy="280" rx="108" ry="132"/>"##]
    );
    undo(&mut window);
    // With Shift the proportion stays.
    pull(
        &mut window,
        corner,
        vec2(98.0, 10.0) * unit,
        Modifiers::SHIFT,
    );
    let line = new_lines(NUBI, &text(&window)).pop().unwrap();
    let read = |name: &str| -> f64 {
        let from = line.split(&format!(" {name}=\"")).nth(1).unwrap();
        from.split('"').next().unwrap().parse().unwrap()
    };
    assert!(
        (read("rx") / read("ry") - 98.0 / 112.0).abs() < 0.01,
        "{line}"
    );
    undo(&mut window);
    for (field, says, line) in [
        ("X", "200", r#"cx="298" cy="260" rx="98" ry="112""#),
        ("Width", "100", r#"cx="266" cy="260" rx="50" ry="112""#),
        ("Turn", "30", r#"transform="rotate(30 314 260)""#),
    ] {
        type_in(&mut window, field, says);
        let new = text(&window);
        assert!(new.contains(line), "{field}: {:?}", new_lines(NUBI, &new));
        assert_eq!(new_lines(NUBI, &new).len(), 1);
        undo(&mut window);
        assert_eq!(text(&window), NUBI, "{field}");
    }
    // The round handle above the frame turns it. Straight to the right is a quarter.
    let round = body - vec2(0.0, 112.0 * unit + 24.0);
    let right = body + vec2(112.0 * unit + 24.0, 0.0);
    pull(&mut window, round, right - round, Modifiers::NONE);
    assert!(text(&window).contains(r#"transform="rotate(90 314 260)""#));
    gone(&folder);
}

#[test]
fn several_are_chosen_with_shift_and_with_a_frame() {
    let folder = drawing("several", NUBI);
    let mut window = Window::open(Some(folder.clone()));
    let unit = scale(&window);
    let body = at(&window, "body");
    let ear = at(&window, "ear") - vec2(0.0, 40.0) * unit;
    click(&mut window, body);
    window
        .harness
        .event(Event::ModifiersChanged(Modifiers::SHIFT));
    click(&mut window, ear);
    window
        .harness
        .event(Event::ModifiersChanged(Modifiers::NONE));
    assert_eq!(chosen(&window), ["ear", "body"]);
    window.key(Key::ArrowRight);
    window.settle();
    assert_eq!(new_lines(NUBI, &text(&window)).len(), 2);
    assert!(text(&window).contains(r#"cx="315""#));
    undo(&mut window);
    // From an empty place around the two legs.
    let from = body + vec2(-60.0, 165.0) * unit;
    pull(
        &mut window,
        from,
        vec2(150.0, -30.0) * unit,
        Modifiers::NONE,
    );
    assert_eq!(chosen(&window), ["leg-2", "leg"]);
    // A press beside everything lets go.
    click(&mut window, from);
    assert!(chosen(&window).is_empty());
    gone(&folder);
}

#[test]
fn a_double_click_goes_into_the_group() {
    let folder = drawing("group", NUBI);
    let mut window = Window::open(Some(folder.clone()));
    let eye = at(&window, "eye") - vec2(14.0, 0.0) * scale(&window);
    click(&mut window, eye);
    assert_eq!(chosen(&window), ["eyes"]);
    // Time passes, or the next press would count as the second one of a double click.
    window.run(40);
    click(&mut window, eye);
    click(&mut window, eye);
    assert_eq!(chosen(&window), ["eye"]);
    window
        .harness
        .key_press_modifiers(Modifiers::SHIFT, Key::ArrowUp);
    window.settle();
    assert!(text(&window).contains(r#"<circle id="eye" cx="312" cy="208""#));
    window.key(Key::Escape);
    assert_eq!(chosen(&window), ["eyes"]);
    window.key(Key::Escape);
    assert!(chosen(&window).is_empty());
    gone(&folder);
}

#[test]
fn copies_deletions_and_the_order() {
    let folder = drawing("order", NUBI);
    let mut window = Window::open(Some(folder.clone()));
    let body = at(&window, "body");
    click(&mut window, body);
    window.command(Modifiers::COMMAND, Key::D);
    let new = text(&window);
    let twin = new_lines(NUBI, &new);
    assert_eq!(twin.len(), 1);
    assert!(twin[0].contains(r#"cx="324" cy="270""#), "{twin:?}");
    assert_eq!(
        NUBI.lines().filter(|l| new.contains(l)).count(),
        NUBI.lines().count()
    );
    undo(&mut window);
    assert_eq!(text(&window), NUBI);

    click(&mut window, body);
    window.harness.event(Event::Copy);
    window.run(1);
    let copied = window.copied().expect("it is on the clipboard");
    assert!(
        copied.starts_with("<svg") && copied.contains("ellipse"),
        "{copied}"
    );
    window.harness.event(Event::Paste(copied));
    window.settle();
    assert_eq!(text(&window).matches(r#"rx="98""#).count(), 2);
    undo(&mut window);

    click(&mut window, body);
    window.key(Key::Delete);
    window.settle();
    assert!(!text(&window).contains(r#"id="body""#));
    let left: Vec<&str> = NUBI
        .lines()
        .filter(|l| !l.contains(r#"id="body""#))
        .collect();
    assert_eq!(text(&window).lines().collect::<Vec<_>>(), left);
    undo(&mut window);
    assert_eq!(text(&window), NUBI);

    click(&mut window, body);
    window.key(Key::CloseBracket);
    window.settle();
    let new = text(&window);
    assert!(new.find(r#"id="body""#) > new.find(r#"id="tail""#));
    assert_eq!(chosen(&window), ["body"]);
    window.key(Key::OpenBracket);
    window.settle();
    let new = text(&window);
    assert!(new.find(r#"id="body""#) < new.find(r#"id="leg-2""#));
    window.command(Modifiers::COMMAND, Key::CloseBracket);
    let new = text(&window);
    assert!(new.find(r#"id="body""#) > new.find(r#"id="leg-2""#));
    assert!(new.find(r#"id="body""#) < new.find(r#"id="leg""#));
    gone(&folder);
}

#[test]
fn the_layers_choose_hide_hold_and_name() {
    let folder = drawing("layers", NUBI);
    let mut window = Window::open(Some(folder.clone()));
    window.press("belly");
    assert_eq!(chosen(&window), ["belly"]);
    window.press("Hide belly");
    window.settle();
    let hidden = new_lines(NUBI, &text(&window));
    assert_eq!(hidden.len(), 1);
    assert!(hidden[0].contains(r#"display="none""#), "{hidden:?}");
    window.press("Show belly");
    window.settle();
    assert_eq!(text(&window), NUBI);

    window.press("Lock body");
    window.settle();
    let body = at(&window, "body") - vec2(60.0, 0.0) * scale(&window);
    window.press("belly");
    click(&mut window, body);
    assert!(chosen(&window).is_empty(), "it is held in place");
    window.press("Unlock body");
    window.settle();
    assert_eq!(text(&window), NUBI);

    window.press("tail");
    window.key(Key::F2);
    window.command(Modifiers::COMMAND, Key::A);
    window.harness.event(Event::Text("long-tail".into()));
    window.run(2);
    window.command(Modifiers::NONE, Key::Enter);
    let new = text(&window);
    assert!(new.contains(r#"<path id="long-tail" class="skin""#));
    assert_eq!(new_lines(NUBI, &new).len(), 1);
    assert_eq!(chosen(&window), ["long-tail"]);
    undo(&mut window);

    // The leg at the very back is pulled in front of everything.
    let row = |window: &Window, name: &str| window.harness.get_by_label(name).rect().center();
    let (from, to) = (
        row(&window, "leg-2"),
        row(&window, "tail") - vec2(0.0, 14.0),
    );
    pull(&mut window, from, to - from, Modifiers::NONE);
    let new = text(&window);
    assert!(new.find(r#"id="leg-2""#) > new.find(r#"id="tail""#));
    gone(&folder);
}

#[test]
fn shapes_go_into_a_group_and_out_again() {
    let folder = drawing("into-group", NUBI);
    let mut window = Window::open(Some(folder.clone()));
    window.press("leg");
    let body = at(&window, "body") - vec2(60.0, 0.0) * scale(&window);
    pull(&mut window, body, Vec2::ZERO, Modifiers::SHIFT);
    assert_eq!(chosen(&window), ["leg", "body"]);
    window.command(Modifiers::COMMAND, Key::G);
    window.settle();
    assert_eq!(chosen(&window), ["group-1"]);
    let one = text(&window);
    // Every shape is still there as it was written, and the group lies where the body was.
    let lines = |text: &str| -> Vec<String> {
        let mut all: Vec<String> = text.lines().map(|l| l.trim().to_string()).collect();
        all.sort();
        all
    };
    let (old, new) = (lines(NUBI), lines(&one));
    assert!(old.iter().all(|l| new.contains(l)), "{one}");
    let place = |name: &str| one.find(&format!("id=\"{name}\"")).unwrap();
    assert!(place("ear") < place("group-1") && place("group-1") < place("leg"));
    assert!(place("leg") < place("body") && place("body") < place("belly"));
    // Out again, both in hand.
    window.command(Modifiers::COMMAND | Modifiers::SHIFT, Key::G);
    window.settle();
    assert_eq!(chosen(&window), ["leg", "body"]);
    assert_eq!(lines(&text(&window)), old);
    undo(&mut window);
    assert_eq!(text(&window), one);
    undo(&mut window);
    assert_eq!(text(&window), NUBI);
    gone(&folder);
}

#[test]
fn colours_by_code_by_dot_and_by_name() {
    let folder = drawing("colours", NUBI);
    let mut window = Window::open(Some(folder.clone()));
    // A colour of its own.
    window.press("belly");
    type_in(&mut window, "Fill as text", "#12AB34");
    let new = new_lines(NUBI, &text(&window));
    assert_eq!(new.len(), 1);
    assert!(new[0].contains(r##"fill="#12AB34""##), "{new:?}");
    undo(&mut window);
    // One with a name changes at the top of the file, for all that have it.
    window.press("tail");
    type_in(&mut window, "Fill as text", "#FF0000");
    assert_eq!(new_lines(NUBI, &text(&window)), [".skin { fill: #FF0000 }"]);
    undo(&mut window);
    window.press("Change it only here");
    window.settle();
    let new = new_lines(NUBI, &text(&window));
    assert_eq!(new.len(), 1);
    assert!(
        new[0].contains("tail") && new[0].contains("#635BFF"),
        "{new:?}"
    );
    undo(&mut window);
    // The dot of a colour with a name gives the name.
    window.press("belly");
    window.press("Take dark   #4A40D8");
    window.settle();
    let new = new_lines(NUBI, &text(&window));
    assert_eq!(new.len(), 1);
    assert!(new[0].contains(r#"class="dark""#), "{new:?}");
    undo(&mut window);
    window.press("Add a stroke");
    window.settle();
    assert!(new_lines(NUBI, &text(&window))[0].contains("stroke="));
    type_in(&mut window, "Width of the stroke", "6");
    assert!(new_lines(NUBI, &text(&window))[0].contains(r#"stroke-width="6""#));
    window.press("Take the stroke away");
    window.settle();
    undo(&mut window);
    undo(&mut window);
    undo(&mut window);
    assert_eq!(text(&window), NUBI);
    gone(&folder);
}

/// A screen as a person or an agent draws it.
const CARD: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 480 480">
  <rect id="card" x="40" y="60" width="400" height="360" rx="24" fill="#FFFFFF" stroke="#DADCE4" stroke-width="2"/>
  <g id="badge">
    <rect id="plate" x="80" y="100" width="120" height="120" fill="#635BFF"/>
    <circle id="dot" cx="200" cy="160" r="40" fill="#17181B"/>
  </g>
  <rect id="button" x="80" y="300" width="160" height="64" rx="12" fill="#635BFF"/>
  <rect id="second" x="270" y="310" width="100" height="64" rx="20" fill="#E6E7EE"/>
  <path id="tick" d="M260 160L300 200L380 110" fill="none" stroke="#17181B" stroke-width="16"/>
  <polygon id="star" points="300,240 340,290 260,290" fill="#F5A623"/>
</svg>
"##;

/// Chooses several in the layers.
fn choose(window: &mut Window, names: &[&str]) {
    window.press(names[0]);
    let shift = Modifiers::SHIFT;
    window.harness.event(Event::ModifiersChanged(shift));
    for name in &names[1..] {
        window.press(name);
    }
    let none = Modifiers::NONE;
    window.harness.event(Event::ModifiersChanged(none));
    window.run(2);
}

/// The line of the file with this shape.
fn said(window: &Window, name: &str) -> String {
    let all = text(window);
    let mut lines = all.lines();
    let id = format!("id=\"{name}\"");
    lines.find(|l| l.contains(&id)).unwrap().trim().to_string()
}

#[test]
fn corners_are_round_by_number_and_by_hand() {
    let folder = drawing("corners", CARD);
    let mut window = Window::open(Some(folder.clone()));
    window.press("button");
    type_in(&mut window, "How round the corners are", "20");
    assert!(said(&window, "button").contains(r#"rx="20""#));
    undo(&mut window);
    // No more than half of the shorter side.
    type_in(&mut window, "How round the corners are", "100");
    assert!(said(&window, "button").contains(r#"rx="32""#));
    undo(&mut window);
    assert_eq!(text(&window), CARD);
    // On the stage: the handle at the top left, 12 units in from both sides, or 14 px.
    let middle = at(&window, "button");
    let unit = (at(&window, "second") - middle).x / 160.0;
    let half = vec2(80.0, 32.0) * unit;
    let far = (12.0 * unit).max(14.0);
    let handle = middle - half + vec2(far, far);
    window.harness.hover_at(middle);
    window.run(2);
    window.pull(handle, vec2(8.0, 8.0) * unit);
    window.picture("draw-corner");
    assert_eq!(text(&window), CARD, "it is written when the hand lets go");
    window.release(handle + vec2(8.0, 8.0) * unit);
    window.run(2);
    assert!(
        said(&window, "button").contains(r#"rx="20""#),
        "{}",
        said(&window, "button")
    );
    assert_eq!(new_lines(CARD, &text(&window)).len(), 1);
    undo(&mut window);
    assert_eq!(text(&window), CARD);
    // Escape lets go of it as it was, and no pull goes further than half of the shorter side.
    window.pull(handle, vec2(8.0, 8.0) * unit);
    window.key(Key::Escape);
    window.release(handle);
    assert_eq!(text(&window), CARD);
    pull(
        &mut window,
        handle,
        vec2(90.0, 90.0) * unit,
        Modifiers::NONE,
    );
    assert!(
        said(&window, "button").contains(r#"rx="32""#),
        "{}",
        said(&window, "button")
    );
    undo(&mut window);
    // Several at once, and a shape that has none says so.
    choose(&mut window, &["button", "second"]);
    assert_eq!(chosen(&window), ["button", "second"]);
    window.picture("draw-mixed");
    type_in(&mut window, "How round the corners are", "12");
    for name in ["button", "second"] {
        assert!(said(&window, name).contains(r#"rx="12""#));
    }
    undo(&mut window);
    assert_eq!(text(&window), CARD);
    window.press("star");
    let none = "How round the corners are";
    assert!(window.harness.query_by_label(none).is_none());
    window.picture("draw-no-corners");
    gone(&folder);
}

#[test]
fn each_corner_is_round_by_itself() {
    let folder = drawing("each", CARD);
    let mut window = Window::open(Some(folder.clone()));
    let radii = |window: &Window| {
        let scene = bonekit_core::Scene::read(&text(window), None).unwrap();
        let all = scene.elements.iter().find(|e| e.name == "button").unwrap();
        all.round.unwrap().map(|k| k.x.round())
    };
    window.press("button");
    window.press("Each corner by itself");
    window.settle();
    type_in(&mut window, "Corner at the top right", "30");
    assert_eq!(radii(&window), [12.0, 30.0, 12.0, 12.0]);
    assert!(
        said(&window, "button").starts_with("<path"),
        "{}",
        said(&window, "button")
    );
    assert_eq!(new_lines(CARD, &text(&window)).len(), 1);
    // Only as far as the neighbours leave room.
    type_in(&mut window, "Corner at the bottom right", "90");
    assert_eq!(radii(&window), [12.0, 30.0, 34.0, 12.0]);
    window.picture("draw-each-corner");
    // Where they differ, a handle changes only its own corner.
    let (unit, middle) = {
        let (a, b) = (at(&window, "button"), at(&window, "second"));
        ((b - a).x / 160.0, a)
    };
    let far = (12.0 * unit).max(14.0);
    let handle = middle - vec2(80.0, 32.0) * unit + vec2(far, far);
    let by = vec2(8.0, 8.0) * unit;
    pull(&mut window, handle, by, Modifiers::NONE);
    assert_eq!(radii(&window), [20.0, 30.0, 34.0, 12.0]);
    undo(&mut window);
    assert_eq!(radii(&window), [12.0, 30.0, 34.0, 12.0]);
    // One number for all of them, on what is a path by now, and still a handle.
    window.press("Each corner by itself");
    window.settle();
    window.picture("draw-corners-mixed");
    type_in(&mut window, "How round the corners are", "12");
    assert_eq!(radii(&window), [12.0; 4]);
    assert!(
        window
            .harness
            .query_by_label("Corner at the top left")
            .is_none()
    );
    pull(&mut window, handle, by, Modifiers::NONE);
    assert_eq!(radii(&window), [20.0; 4]);
    for _ in 0..4 {
        undo(&mut window);
    }
    assert_eq!(text(&window), CARD);
    // Alt takes one of them out of the rest.
    pull(&mut window, handle, by, Modifiers::ALT);
    assert_eq!(radii(&window), [20.0, 12.0, 12.0, 12.0]);
    window.picture("draw-one-corner");
    undo(&mut window);
    assert_eq!(text(&window), CARD);
    gone(&folder);
}

/// A corner that is wider than high keeps that while another one gets a number.
#[test]
fn an_oval_corner_stays_when_another_one_changes() {
    let old = CARD.replace("rx=\"12\"", "rx=\"20\" ry=\"5\"");
    assert_ne!(old, CARD);
    let folder = drawing("oval", &old);
    let mut window = Window::open(Some(folder.clone()));
    let radii = |window: &Window| {
        let scene = bonekit_core::Scene::read(&text(window), None).unwrap();
        let all = scene.elements.iter().find(|e| e.name == "button").unwrap();
        all.round
            .unwrap()
            .map(|k| [k.x, k.y].map(|n| (n * 10.0).round() / 10.0))
    };
    window.press("button");
    window.press("Each corner by itself");
    window.settle();
    type_in(&mut window, "Corner at the top right", "10");
    let oval = [20.0, 5.0];
    assert_eq!(radii(&window), [oval, [10.0, 10.0], oval, oval]);
    // It leaves the one above it as much of the side as that one is high.
    type_in(&mut window, "Corner at the bottom left", "90");
    assert_eq!(radii(&window), [oval, [10.0, 10.0], oval, [59.0, 59.0]]);
    undo(&mut window);
    undo(&mut window);
    assert_eq!(text(&window), old);
    gone(&folder);
}

/// What is stretched far one way has short dashes in the window and long ones in its own numbers.
#[test]
fn dashes_of_a_stretched_line_are_never_too_many() {
    let line = "<path id=\"long\" d=\"M0 0H4M0 0V10000\" transform=\"scale(100 0.04)\" fill=\"none\" stroke=\"#17181B\" stroke-width=\"1\"/>";
    let old = CARD.replace("</svg>", &format!("  {line}\n</svg>"));
    let folder = drawing("many", &old);
    let mut window = Window::open(Some(folder.clone()));
    window.press("long");
    type_in(&mut window, "Length of the dashes", "0.1");
    let scene = bonekit_core::Scene::read(&text(&window), None).unwrap();
    let one = scene.elements.iter().find(|e| e.name == "long").unwrap();
    let whole: f64 = one.dashes.iter().sum();
    assert!(10004.0 / whole <= 2000.0, "{:?}", one.dashes);
    undo(&mut window);
    assert_eq!(text(&window), old);
    gone(&folder);
}

/// A colour of the bar takes the arrows, Delete and Escape. The other keys go on doing what they do.
#[test]
fn a_colour_in_hand_leaves_the_other_keys_alone() {
    let folder = drawing("stop-keys", CARD);
    let mut window = Window::open(Some(folder.clone()));
    window.press("button");
    window.press("Straight");
    window.settle();
    let made = text(&window);
    window.press("Colour 1 of 2");
    window.command(Modifiers::COMMAND, Key::D);
    window.settle();
    assert!(
        text(&window).contains("id=\"button-2\""),
        "{}",
        text(&window)
    );
    undo(&mut window);
    assert_eq!(text(&window), made);
    // Escape lets go of the colour first.
    window.press("button");
    window.press("Colour 1 of 2");
    window.key(Key::Escape);
    assert_eq!(chosen(&window), ["button"]);
    window.key(Key::Escape);
    assert!(chosen(&window).is_empty());
    gone(&folder);
}

#[test]
fn a_line_is_cut_into_dashes() {
    let folder = drawing("dashes", CARD);
    let mut window = Window::open(Some(folder.clone()));
    window.press("card");
    type_in(&mut window, "Length of the dashes", "14");
    assert!(said(&window, "card").contains(r#"stroke-dasharray="14 14""#));
    type_in(&mut window, "Gap between the dashes", "8.5");
    assert!(said(&window, "card").contains(r#"stroke-dasharray="14 8.5""#));
    // Now it has ends, and dashes of no length are dots.
    window.press("Round ends");
    window.settle();
    window.picture("draw-dashes");
    type_in(&mut window, "Length of the dashes", "0");
    assert!(said(&window, "card").contains(r#"stroke-dasharray="0 8.5""#));
    window.picture("draw-dots");
    type_in(&mut window, "Gap between the dashes", "0.1");
    assert!(said(&window, "card").contains(r#"stroke-dasharray="0 1""#));
    type_in(&mut window, "Gap between the dashes", "0");
    assert!(!text(&window).contains("dasharray"));
    for _ in 0..6 {
        undo(&mut window);
    }
    assert_eq!(text(&window), CARD);
    gone(&folder);
}

/// Everything that one shape can have at once, in the window as it comes and in the smallest one.
#[test]
fn a_shape_with_everything_fits_the_panel() {
    let folder = drawing("everything", CARD);
    let mut window = Window::open(Some(folder.clone()));
    window.press("button");
    window.press("Each corner by itself");
    window.settle();
    type_in(&mut window, "Corner at the bottom left", "0");
    window.press("Straight");
    window.settle();
    window.press("Add a stroke");
    window.settle();
    type_in(&mut window, "Width of the stroke", "4");
    type_in(&mut window, "Length of the dashes", "14");
    type_in(&mut window, "Gap between the dashes", "11");
    window.press("Round ends");
    window.settle();
    window.picture("draw-everything");
    std::fs::write(folder.join("drawing.svg"), text(&window)).unwrap();
    drop(window);
    let mut small = Window::sized(Some(folder.clone()), vec2(1100.0, 700.0), 1.0);
    small.press("button");
    small.picture("draw-everything-1100");
    let first = "Corner at the bottom left";
    assert!(
        small.harness.query_by_label(first).is_some(),
        "it is one again"
    );
    // The last rows lie below the end of the panel. The wheel brings them up, and so does the keyboard.
    let last = "Gap between the dashes";
    let far = small.harness.get_by_label(last).rect();
    let over = small.harness.get_by_label("Opacity").rect().center();
    small.harness.hover_at(over);
    small.harness.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, -2000.0),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    small.run(40);
    small.picture("draw-everything-1100-scrolled");
    let near = small.harness.get_by_label(last).rect();
    assert!(near.top() < far.top() - 20.0, "{far} is now at {near}");
    assert!(near.top() > over.y, "no further than its end: {near}");
    type_in(&mut small, last, "7");
    assert!(text(&small).contains("14 7"), "{}", text(&small));
    let first = |w: &Window| w.harness.get_by_label("Corner at the top left").rect();
    let hidden = first(&small);
    small.harness.get_by_label("Corner at the top left").focus();
    small.run(40);
    let shown = first(&small);
    assert!(shown.top() > hidden.top() + 20.0, "{hidden}, then {shown}");
    gone(&folder);
}

#[test]
fn a_group_is_faded_as_one_and_a_line_gets_its_ends() {
    let folder = drawing("faded", CARD);
    let mut window = Window::open(Some(folder.clone()));
    window.press("badge");
    type_in(&mut window, "Opacity", "50");
    assert_eq!(
        new_lines(CARD, &text(&window)),
        [r#"<g id="badge" opacity="0.5">"#]
    );
    window.picture("draw-faded");
    type_in(&mut window, "Opacity", "100");
    assert_eq!(text(&window), CARD, "it leaves no trace");
    window.press("tick");
    window.press("Round ends");
    window.settle();
    window.press("Round corners");
    window.settle();
    let line = said(&window, "tick");
    let new = r#"stroke-linecap="round" stroke-linejoin="round""#;
    assert!(line.contains(new), "{line}");
    window.picture("draw-line");
    undo(&mut window);
    undo(&mut window);
    assert_eq!(text(&window), CARD);
    // A closed shape has corners in its line, but no ends.
    window.press("card");
    assert!(window.harness.query_by_label("Round ends").is_none());
    assert!(window.harness.query_by_label("Cut corners").is_some());
    gone(&folder);
}

#[test]
fn a_gradient_is_made_and_changed_by_hand() {
    let folder = drawing("gradient", CARD);
    let mut window = Window::open(Some(folder.clone()));
    window.press("button");
    window.press("Straight");
    window.settle();
    let made = text(&window);
    let line = said(&window, "gradient-1");
    let first = r##"<stop offset="0" stop-color="#635BFF"/><stop offset="1" stop-color="#"##;
    assert!(
        line.starts_with("<defs><linearGradient") && line.contains(first),
        "{line}"
    );
    assert!(said(&window, "button").contains("url(#gradient-1)"));
    assert_eq!(new_lines(CARD, &made).len(), 2);
    window.picture("draw-gradient");
    // The far end on the stage, whose handle lies beside the one that sizes the shape.
    let middle = at(&window, "button");
    let unit = (at(&window, "second") - middle).x / 160.0;
    let end = middle + vec2(80.0 * unit - 20.0, 0.0);
    window.pull(end, vec2(-40.0, 40.0) * unit);
    window.picture("draw-gradient-pulled");
    assert_eq!(text(&window), made, "it is written when the hand lets go");
    window.release(end + vec2(-40.0, 40.0) * unit);
    window.run(2);
    // From (80, 332) to (200, 372), with bands that are square to that line though the shape is not.
    let line = said(&window, "gradient-1");
    assert!(
        line.contains(r#"y1="0.5""#) && !line.contains(r#"y2="0.5""#),
        "{line}"
    );
    let [a, b] = window.harness.state().gradient_ends().unwrap();
    assert!(
        (a.x - 80.0).abs() < 0.1 && (a.y - 332.0).abs() < 0.1,
        "{a:?}"
    );
    assert!(
        (b.x - 200.0).abs() < 1.1 && (b.y - 372.0).abs() < 1.1,
        "{b:?}"
    );
    undo(&mut window);
    assert_eq!(text(&window), made);

    // Its colours and its angle at the right.
    type_in(&mut window, "To as text", "#FF0000");
    assert!(said(&window, "gradient-1").contains(r##"offset="1" stop-color="#FF0000"/>"##));
    type_in(&mut window, "Opacity of To", "40");
    assert!(said(&window, "gradient-1").contains(r#"stop-opacity="0.4""#));
    type_in(&mut window, "Angle of the gradient", "90");
    let [a, b] = window.harness.state().gradient_ends().unwrap();
    assert!(
        (a.x - 160.0).abs() < 0.1 && (b.y - 364.0).abs() < 0.1,
        "{a:?} {b:?}"
    );
    window.press("Add a colour");
    window.settle();
    assert_eq!(said(&window, "gradient-1").matches("<stop").count(), 3);
    window.picture("draw-gradient-three");
    type_in(&mut window, "Place of the colour", "30");
    assert!(said(&window, "gradient-1").contains(r#"offset="0.3""#));
    // With the keyboard: the handle of a colour goes along the bar, and Delete takes only that.
    window.press("Colour 2 of 3");
    window.key(Key::ArrowRight);
    window.settle();
    assert!(
        said(&window, "gradient-1").contains(r#"offset="0.31""#),
        "{}",
        said(&window, "gradient-1")
    );
    window.key(Key::Delete);
    window.settle();
    assert_eq!(said(&window, "gradient-1").matches("<stop").count(), 2);
    assert_eq!(chosen(&window), ["button"]);
    window.press("Round");
    window.settle();
    assert!(said(&window, "gradient-1").contains("<radialGradient"));
    window.picture("draw-gradient-round");
    window.press("Flat");
    window.settle();
    assert_eq!(text(&window), CARD, "nothing of it is left");
    gone(&folder);
}

#[test]
fn a_gradient_that_two_shapes_share_changes_in_one() {
    let shared = CARD
        .replace("<rect id=\"card\"", "<radialGradient id=\"glow\"><stop stop-color=\"#FFFFFF\"/><stop offset=\"1\" stop-color=\"#F5A623\"/></radialGradient>\n  <rect id=\"card\"")
        .replace("fill=\"#635BFF\"", "fill=\"url(#glow)\"");
    let folder = drawing("shared", &shared);
    let mut window = Window::open(Some(folder.clone()));
    window.press("button");
    type_in(&mut window, "From as text", "#00FF00");
    assert!(said(&window, "button").contains("url(#gradient-1)"));
    assert!(said(&window, "plate").contains("url(#glow)"));
    assert!(said(&window, "glow").contains("#FFFFFF"));
    window.picture("draw-gradient-shared");
    undo(&mut window);
    assert_eq!(text(&window), shared);
    gone(&folder);
}

/// The colours of one are not those of the other, though both have the same rows.
#[test]
fn a_fill_and_a_stroke_have_a_gradient_each() {
    let stops: String = (0..5)
        .map(|n| {
            format!(
                "<stop offset=\"{}\" stop-color=\"#00000{n}\"/>",
                f64::from(n) / 4.0
            )
        })
        .collect();
    let both = CARD.replace(
        "<rect id=\"card\"",
        &format!("<linearGradient id=\"five\">{stops}</linearGradient>\n  <rect id=\"card\""),
    );
    let button = both.lines().find(|l| l.contains("id=\"button\"")).unwrap();
    let new = button.replace(
        "fill=\"#635BFF\"",
        "fill=\"url(#five)\" stroke=\"#FF0000\" stroke-width=\"8\"",
    );
    assert_ne!(button, new);
    let both = both.replace(button, &new);
    let folder = drawing("both", &both);
    let mut window = Window::open(Some(folder.clone()));
    window.press("button");
    window.press("Straight stroke");
    window.settle();
    assert!(said(&window, "button").contains("stroke=\"url(#gradient-1)\""));
    window.picture("draw-gradient-both");
    // The handles on the stage are those of the one in hand.
    let ends = |w: &Window| w.harness.state().gradient_ends().unwrap();
    let of_the_stroke = ends(&window);
    window.press("Colour 4 of 5");
    window.settle();
    assert_ne!(ends(&window), of_the_stroke);
    window.key(Key::ArrowRight);
    window.settle();
    let line = said(&window, "five");
    assert!(
        line.contains("offset=\"0.76\"") && line.contains("offset=\"0.25\""),
        "{line}"
    );
    window.press("Colour 1 of 2 of the stroke");
    window.settle();
    assert_eq!(ends(&window), of_the_stroke);
    // What was typed is not lost when the next field is taken at once.
    let field = |w: &mut Window, name: &str| {
        w.harness.get_by_label(name).click();
        w.run(2);
    };
    field(&mut window, "From of the stroke as text");
    window
        .harness
        .key_press_modifiers(Modifiers::COMMAND, Key::A);
    window.run(1);
    window.harness.event(Event::Text("#ABC".into()));
    window.run(2);
    field(&mut window, "From as text");
    window.settle();
    assert!(
        said(&window, "gradient-1").contains("#AABBCC"),
        "{}",
        said(&window, "gradient-1")
    );
    gone(&folder);
}

/// The angle belongs to one shape. A group of several has none, and one alone in its group has its own.
#[test]
fn a_group_with_a_gradient_has_no_angle_of_its_own() {
    let shared = CARD
        .replace("<rect id=\"card\"", "<linearGradient id=\"sky\"><stop stop-color=\"#FFFFFF\"/><stop offset=\"1\" stop-color=\"#F5A623\"/></linearGradient>\n  <rect id=\"card\"")
        .replace("<g id=\"badge\">", "<g id=\"alone\"><path d=\"M0 0H90V40H0Z\" fill=\"url(#sky)\"/></g>\n  <g id=\"badge\">");
    let folder = drawing("angle", &shared);
    let mut window = Window::open(Some(folder.clone()));
    window.press("alone");
    window.settle();
    type_in(&mut window, "Angle of the gradient", "90");
    assert_ne!(text(&window), shared);
    window.press("badge");
    window.settle();
    assert!(
        window
            .harness
            .query_by_label("Angle of the gradient")
            .is_none()
    );
    gone(&folder);
}

#[test]
fn several_are_brought_into_one_line() {
    let folder = drawing("arrange", CARD);
    let mut window = Window::open(Some(folder.clone()));
    choose(&mut window, &["button", "second"]);
    assert_eq!(chosen(&window), ["button", "second"]);
    window.press("Align at the top");
    window.settle();
    let line = said(&window, "second");
    assert!(line.contains(r#"y="300""#), "{line}");
    assert_eq!(new_lines(CARD, &text(&window)).len(), 1);
    undo(&mut window);
    assert_eq!(text(&window), CARD);
    choose(&mut window, &["button", "second", "star"]);
    window.press("Even gaps down");
    window.settle();
    assert_ne!(text(&window), CARD);
    window.picture("draw-several");
    undo(&mut window);
    assert_eq!(text(&window), CARD);
    let mut small = Window::sized(Some(folder.clone()), vec2(1100.0, 700.0), 1.0);
    choose(&mut small, &["button", "second", "star"]);
    small.picture("draw-several-1100");
    gone(&folder);
}

/// How many points the line of a path goes to.
fn points_of(line: &str) -> usize {
    line.matches(['L', 'C']).count()
}

/// How large a shape of this drawing is.
fn area(text: &str, name: &str) -> f64 {
    let scene = bonekit_core::Scene::read(text, None).unwrap();
    let one = scene.elements.iter().find(|e| e.name == name).unwrap();
    kurbo::Shape::area(&one.path).abs()
}

#[test]
fn shapes_become_one() {
    let folder = drawing("unite", CARD);
    let mut window = Window::open(Some(folder.clone()));
    window.press("Open badge");
    choose(&mut window, &["plate", "dot"]);
    window.picture("draw-join-before");
    window.press("Join");
    window.settle();
    // The one in front stays, with its name and its colour.
    assert!(!text(&window).contains("plate"));
    let line = said(&window, "dot");
    assert!(line.contains(r##"fill="#17181B""##), "{line}");
    assert!(line.starts_with("<path") && points_of(&line) < 10, "{line}");
    assert_eq!(chosen(&window), ["dot"]);
    window.picture("draw-joined");
    undo(&mut window);
    assert_eq!(text(&window), CARD, "it is one step");

    choose(&mut window, &["plate", "dot"]);
    window.press("Subtract");
    window.settle();
    assert!(!text(&window).contains("\"dot\""));
    let line = said(&window, "plate");
    assert!(
        line.contains("#635BFF") && line.starts_with("<path"),
        "{line}"
    );
    window.picture("draw-subtracted");
    undo(&mut window);
    choose(&mut window, &["plate", "dot"]);
    window.press("Intersect");
    window.settle();
    let whole = |name| area(CARD, name);
    let both = area(&text(&window), "dot");
    assert!(
        0.0 < both && both < whole("plate").min(whole("dot")),
        "{both}"
    );
    assert_eq!(text(&window).matches("id=\"dot\"").count(), 1);
    assert!(!text(&window).contains("plate"));
    window.picture("draw-intersected");
    undo(&mut window);
    assert_eq!(text(&window), CARD);

    // What cannot be done says why, before or after the press, and changes nothing.
    choose(&mut window, &["button", "second"]);
    for name in ["Subtract", "Intersect"] {
        window.press(name);
        window.settle();
        assert_eq!(text(&window), CARD);
    }
    window.picture("draw-join-nothing");
    choose(&mut window, &["button", "tick"]);
    window.press("Join");
    window.settle();
    assert_eq!(text(&window), CARD);
    window.picture("draw-join-line");
    choose(&mut window, &["button", "badge"]);
    window.press("Join");
    window.settle();
    assert_eq!(text(&window), CARD);
    let mut small = Window::sized(Some(folder.clone()), vec2(1100.0, 700.0), 1.0);
    choose(&mut small, &["button", "badge"]);
    small.picture("draw-join-1100");
    gone(&folder);
}

/// The numbers of the one that stays may be tiny one way, where its transform makes them large again.
#[test]
fn a_stretched_shape_keeps_its_form_when_it_is_joined() {
    let two = "<rect id=\"back\" x=\"100\" y=\"100\" width=\"100\" height=\"100\"/>\n  <rect id=\"front\" width=\"0.002\" height=\"100\" transform=\"translate(150 150) scale(50000 1)\"/>";
    let old = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 400 400\">\n  {two}\n</svg>\n"
    );
    let folder = drawing("stretched", &old);
    let mut window = Window::open(Some(folder.clone()));
    choose(&mut window, &["back", "front"]);
    window.press("Join");
    window.settle();
    let size = |window: &Window| area(&text(window), "front");
    assert!((size(&window) - 17500.0).abs() < 1.0, "{}", text(&window));
    undo(&mut window);
    assert_eq!(text(&window), old);
    gone(&folder);
}

/// The window stands still while shapes are joined, so that may only be for a moment: either there is one shape by then,
/// and a right one, or nothing has changed. How long that is comes from here, and not from the computer.
#[test]
fn hundreds_become_one_or_stay_as_they_are() {
    let circle = |i: usize| {
        let (x, y) = (60 + i % 12 * 30, 60 + i / 12 * 30);
        format!("  <circle id=\"c{i}\" cx=\"{x}\" cy=\"{y}\" r=\"18\"/>\n")
    };
    let all: String = (0..700).map(circle).collect();
    let old = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 480 480\">\n{all}</svg>\n"
    );
    let folder = drawing("hundreds", &old);
    let mut window = Window::open(Some(folder.clone()));
    window.command(Modifiers::COMMAND, Key::A);
    window.harness.state_mut().wait_to_join(Duration::ZERO);
    window.press("Join");
    window.settle();
    assert_eq!(text(&window), old);
    assert_eq!(chosen(&window).len(), 700);
    let too_many = "These are too many shapes to join at once. Take fewer of them";
    let shapes = &window.harness.output().shapes;
    let mut texts = shapes.iter().filter_map(|s| match &s.shape {
        eframe::egui::Shape::Text(t) => Some(t.galley.text()),
        _ => None,
    });
    assert!(texts.any(|t| t == too_many));
    let hour = Duration::from_secs(3600);
    window.harness.state_mut().wait_to_join(hour);
    window.press("Join");
    window.settle();
    let new = text(&window);
    assert_eq!(new.matches("id=\"c").count(), 1);
    // As large as all of them, less what two that touch have in common: 641 beside and 688 below each other.
    let two =
        2.0 * 18.0 * 18.0 * libm::acos(15.0 / 18.0) - 30.0 * libm::sqrt(18.0 * 18.0 - 15.0 * 15.0);
    let whole = 700.0 * std::f64::consts::PI * 18.0 * 18.0 - (641.0 + 688.0) * two;
    let size = area(&new, "c699");
    assert!((size / whole - 1.0).abs() < 2e-3, "{size}, not {whole}");
    undo(&mut window);
    assert_eq!(text(&window), old);
    gone(&folder);
}

#[test]
fn what_a_character_moves_is_not_joined_away() {
    let folder = copy_of("kirana", "draw-unite");
    let mut window = Window::open(Some(folder.clone()));
    window.press("Draw");
    window.settle();
    let before = text(&window);
    choose(&mut window, &["head", "ear"]);
    window.press("Join");
    window.settle();
    assert_eq!(text(&window), before);
    window.picture("draw-join-parts");
    // Two shapes of one part become one, and it goes on moving.
    window.press("head");
    let head = at(&window, "head");
    for x in [0.0, 20.0] {
        window.press("head");
        window.key(Key::O);
        pull(
            &mut window,
            head + vec2(x, 0.0),
            vec2(30.0, 30.0),
            Modifiers::NONE,
        );
    }
    let both = text(&window);
    choose(&mut window, &["ellipse-1", "ellipse-2"]);
    window.press("Join");
    window.settle();
    let one = text(&window);
    assert!(one != both && !one.contains("ellipse-1"));
    let place = |s: &str| one.find(s).unwrap();
    assert!(place("<g id=\"head\"") < place("id=\"ellipse-2\""));
    assert!(place("id=\"ellipse-2\"") < place("<g id=\"ear\""));
    window.picture("draw-join-in-part");
    own::remove(folder.parent().unwrap()).unwrap();
}

#[test]
fn every_tool_draws_its_shape() {
    let folder = drawing("tools", NUBI);
    let mut window = Window::open(Some(folder.clone()));
    let unit = scale(&window);
    let corner = at(&window, "body") + vec2(-300.0, -240.0) * unit;
    for (key, by, line) in [
        (
            Key::R,
            vec2(60.0, 40.0),
            r##"<rect id="rectangle-1" x="14" y="20" width="60" height="40" fill="#635BFF"/>"##,
        ),
        (
            Key::O,
            vec2(60.0, 40.0),
            r##"<ellipse id="ellipse-1" cx="44" cy="40" rx="30" ry="20" fill="#635BFF"/>"##,
        ),
        (
            Key::L,
            vec2(60.0, 40.0),
            r##"<line id="line-1" x1="14" y1="20" x2="74" y2="60" stroke="#635BFF""##,
        ),
        (
            Key::G,
            vec2(60.0, 40.0),
            r##"<polygon id="polygon-1" points=""##,
        ),
    ] {
        window.key(key);
        pull(&mut window, corner, by * unit, Modifiers::NONE);
        let new = new_lines(NUBI, &text(&window));
        assert_eq!(new.len(), 1);
        assert!(new[0].starts_with(line), "{new:?}");
        assert_eq!(chosen(&window).len(), 1, "the new one is in hand");
        undo(&mut window);
        assert_eq!(text(&window), NUBI);
    }
    gone(&folder);
}

/// Without a graphics card one picture may take longer than a whole stroke. All of it then comes at once, or in a few
/// pieces, together with the click on the tool before it.
#[test]
fn a_stroke_counts_however_few_pictures_there_are() {
    let folder = drawing("slow", NUBI);
    let mut window = Window::open(Some(folder.clone()));
    let unit = scale(&window);
    let corner = at(&window, "body") + vec2(-300.0, -240.0) * unit;
    let tool = |name| window.harness.get_by_label(name).rect().center();
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let mut hand = vec![];
    for (name, from) in [
        ("Rectangle", corner),
        ("Ellipse", corner + vec2(0.0, 60.0) * unit),
    ] {
        let tool = tool(name);
        hand.extend([Event::PointerMoved(tool), button(tool, true)]);
        hand.extend([button(tool, false), Event::PointerMoved(from)]);
        hand.push(button(from, true));
        let to = |i: i32| from + vec2(60.0, 40.0) * unit * i as f32 / 8.0;
        hand.extend((1..=8).map(|i| Event::PointerMoved(to(i))));
        hand.extend([button(to(8), false), Event::PointerMoved(pos2(5.0, 500.0))]);
    }
    for piece in 1..=hand.len() {
        for events in hand.chunks(piece) {
            window.harness.input_mut().events.extend_from_slice(events);
            window.run(1);
        }
        window.run(12);
        let new = new_lines(NUBI, &text(&window));
        let lines = [
            r##"<rect id="rectangle-1" x="14" y="20" width="60" height="40" fill="#635BFF"/>"##,
            r##"<ellipse id="ellipse-1" cx="44" cy="100" rx="30" ry="20" fill="#635BFF"/>"##,
        ];
        assert_eq!(new, lines, "{piece} at once");
        undo(&mut window);
        undo(&mut window);
        assert_eq!(text(&window), NUBI);
    }
    gone(&folder);
}

/// A line is held at its two ends, and Shift keeps it straight.
#[test]
fn a_line_is_pulled_at_its_ends() {
    let line =
        r##"<line id="wire" x1="20" y1="20" x2="120" y2="60" stroke="#17181B" stroke-width="8"/>"##;
    let old = NUBI.replace("  <g id=\"eyes\">", &format!("  {line}\n  <g id=\"eyes\">"));
    let folder = drawing("line", &old);
    let mut window = Window::open(Some(folder.clone()));
    let unit = scale(&window);
    let middle = at(&window, "wire");
    click(&mut window, middle);
    assert_eq!(chosen(&window), ["wire"]);
    let end = middle + vec2(50.0, 20.0) * unit;
    pull(&mut window, end, vec2(10.0, 30.0) * unit, Modifiers::NONE);
    let new = new_lines(&old, &text(&window));
    assert_eq!(new, [line.replace("120", "130").replace("60", "90")]);
    undo(&mut window);
    pull(&mut window, end, vec2(10.0, -36.0) * unit, Modifiers::SHIFT);
    let new = new_lines(&old, &text(&window));
    assert!(
        new[0].contains(r#"y1="20""#) && new[0].contains(r#"y2="20""#),
        "{new:?}"
    );
    gone(&folder);
}

/// What Bonekit cannot show stands in the layers with its reason, and stays in the file when the shape is moved.
#[test]
fn says_what_it_cannot_show_and_keeps_it() {
    let old = NUBI
        .replace(
            "  <!-- behind",
            "  <filter id=\"soft\"><feGaussianBlur stdDeviation=\"4\"/></filter>\n  <!-- behind",
        )
        .replace(
            "<ellipse id=\"body\"",
            "<ellipse id=\"body\" filter=\"url(#soft)\"",
        );
    let folder = drawing("blur", &old);
    let mut window = Window::open(Some(folder.clone()));
    let says = |w: &Window| {
        w.harness
            .query_all_by_label_contains("Stays in the file as it is")
            .count()
    };
    assert_eq!(says(&window), 1, "at the shape in the layers");
    window.press("body");
    window.run(2);
    window.picture("draw-cannot-show");
    window.key(Key::ArrowRight);
    let new = new_lines(&old, &text(&window));
    assert_eq!(new.len(), 1);
    assert!(
        new[0].contains("cx=\"315\"") && new[0].contains("filter=\"url(#soft)\""),
        "{new:?}"
    );
    gone(&folder);
}

const CHARACTERS: [&str; 9] = [
    "kirana",
    "oren",
    "gupala",
    "jalak",
    "naga",
    "raka",
    "_mascot",
    "_switch",
    "_template",
];

/// The two files of a folder, byte for byte.
fn files(folder: &Path) -> [Vec<u8>; 2] {
    ["character.toml", "drawing.svg"].map(|f| std::fs::read(folder.join(f)).unwrap())
}

#[test]
fn looking_at_a_character_and_saving_it_alters_no_byte() {
    for id in CHARACTERS {
        let folder = copy_of(id, "draw-bytes");
        let before = files(&folder);
        let mut window = Window::open(Some(folder.clone()));
        window.press("Draw");
        window.settle();
        // Everything is taken in hand once, and back again.
        window.command(Modifiers::COMMAND, Key::A);
        assert!(!chosen(&window).is_empty(), "{id}");
        if id == "naga" || id == "kirana" {
            window.picture(&format!("draw-{id}"));
        }
        window.key(Key::Escape);
        window.command(Modifiers::COMMAND, Key::S);
        assert!(files(&folder) == before, "{id}");
        own::remove(folder.parent().unwrap()).unwrap();
    }
}

#[test]
fn a_part_with_bones_is_moved_and_the_character_still_builds() {
    for (id, part) in [("kirana", "head"), ("naga", "head"), ("_switch", "knob")] {
        let folder = copy_of(id, "draw-part");
        let [data, old] = files(&folder);
        let old = String::from_utf8(old).unwrap();
        let mut window = Window::open(Some(folder.clone()));
        window.press("Draw");
        window.settle();
        window.press(part);
        assert_eq!(chosen(&window), [part]);
        window.key(Key::ArrowRight);
        window.settle();
        let document = window.harness.state().document().unwrap();
        assert!(
            document.problems.is_empty(),
            "{id}: {:?}",
            document.problems
        );
        assert_eq!(new_lines(&old, &document.drawing).len(), 1, "{id}");
        window.command(Modifiers::COMMAND, Key::S);
        let [data_now, new] = files(&folder);
        assert!(data_now == data && new != old.as_bytes(), "{id}");
        assert!(bonekit_core::compile_folder(&folder).is_ok(), "{id}");
        undo(&mut window);
        assert_eq!(text(&window), old, "{id}");
        own::remove(folder.parent().unwrap()).unwrap();
    }
}

#[test]
fn says_what_cannot_hold_before_it_breaks() {
    let folder = copy_of("kirana", "draw-holds");
    let mut window = Window::open(Some(folder.clone()));
    window.press("Draw");
    window.settle();
    let before = text(&window);
    window.press("head");
    window.key(Key::Delete);
    window.settle();
    assert_eq!(text(&window), before, "it is a part that moves");
    let says = window
        .harness
        .query_by_label_contains("this layer has to stay and keep its name");
    assert!(says.is_some());
    window.picture("draw-refused");
    // Something new lies in the part that is in hand, so that it moves with it.
    let head = at(&window, "head");
    window.key(Key::O);
    pull(&mut window, head, vec2(30.0, 30.0), Modifiers::NONE);
    let new = text(&window);
    let [group, shape, next] = ["<g id=\"head\"", "id=\"ellipse-1\"", "<g id=\"ear\""]
        .map(|s| new.find(s).unwrap_or_else(|| panic!("no {s}")));
    assert!(group < shape && shape < next);
    // With nothing in hand it lies in no part, and that is said.
    window.key(Key::Escape);
    window.key(Key::Escape);
    window.key(Key::Escape);
    window.key(Key::R);
    pull(&mut window, head, vec2(30.0, 30.0), Modifiers::NONE);
    let says = window
        .harness
        .query_by_label_contains("This lies in no part of the character yet");
    assert!(says.is_some());
    own::remove(folder.parent().unwrap()).unwrap();
}

#[test]
fn a_new_drawing_gets_its_name_when_it_is_saved() {
    let _alone = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    let home = own_folder("draw-name").join("my-game");
    std::fs::create_dir_all(home.join("taken")).unwrap();
    let mut window = Window::open(Some(home.clone()));
    window.press("Start drawing");
    window.settle();
    let draft = window.harness.state().document().unwrap().path.clone();
    window.key(Key::R);
    pull(
        &mut window,
        pos2(560.0, 380.0),
        vec2(200.0, 140.0),
        Modifiers::NONE,
    );
    window.command(Modifiers::COMMAND, Key::S);
    window.picture("draw-name");
    window.harness.get_by_label("Name of the drawing");
    // One that is there already is not written over.
    window.harness.event(Event::Text("taken".into()));
    window.run(2);
    window.key(Key::Enter);
    window.settle();
    assert!(draft.exists() && !home.join("taken/drawing.svg").exists());
    window.command(Modifiers::COMMAND, Key::A);
    window.harness.event(Event::Text("robot".into()));
    window.run(2);
    window.key(Key::Enter);
    window.settle();
    let drawing = std::fs::read_to_string(home.join("robot/drawing.svg")).unwrap();
    assert!(drawing.contains("rectangle-1") && !home.join("robot/character.toml").exists());
    assert!(!draft.exists(), "nothing is left behind");
    let document = window.harness.state().document().unwrap();
    assert!(document.name == "robot" && !document.unsaved());
    // It goes on as before, and the next save asks nothing.
    window.key(Key::ArrowDown);
    window.command(Modifiers::COMMAND, Key::S);
    let next = std::fs::read_to_string(home.join("robot/drawing.svg")).unwrap();
    assert!(next != drawing && next == text(&window));
    own::remove(home.parent().unwrap()).unwrap();
}

/// Two tests at once may get the same name for a new drawing, one after the other.
static NAMES: Mutex<()> = Mutex::new(());

fn start_drawing(window: &mut Window) {
    let _alone = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    window.press("Start drawing");
    window.settle();
}

#[test]
fn an_untouched_canvas_closes_without_a_question_and_a_drawn_one_asks() {
    let _alone = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    let home = own_folder("draw-close").join("my-game");
    std::fs::create_dir_all(&home).unwrap();
    let mut window = Window::open(Some(home.clone()));
    for drawn in [false, true] {
        window.press("Start drawing");
        window.settle();
        let draft = window.harness.state().document().unwrap().path.clone();
        assert!(draft.is_dir());
        if drawn {
            window.key(Key::O);
            pull(
                &mut window,
                pos2(560.0, 380.0),
                vec2(200.0, 140.0),
                Modifiers::NONE,
            );
        }
        window.command(Modifiers::COMMAND, Key::W);
        window.run(3);
        let open = window.harness.state().document().is_some();
        assert_eq!(open, drawn);
        if drawn {
            window.press("Throw away");
            window.settle();
            assert!(window.harness.state().document().is_none());
        }
        assert!(!draft.exists(), "nothing is left behind, drawn: {drawn}");
    }
    own::remove(home.parent().unwrap()).unwrap();
}

/// The eyelids lie over the open eyes in the file, and a slash over the whole character.
#[test]
fn what_is_not_seen_while_it_stands_stays_aside_until_it_is_taken() {
    let folder = copy_of("kirana", "draw-aside");
    let mut window = Window::open(Some(folder.clone()));
    window.press("Draw");
    window.settle();
    window.picture("draw-kirana");
    let eye = at(&window, "eye_near");
    click(&mut window, eye);
    let taken = chosen(&window);
    assert!(
        ["glint", "pupil", "iris", "eye_near"].contains(&&taken[0][..]),
        "{taken:?}"
    );
    window.command(Modifiers::COMMAND, Key::A);
    let all = chosen(&window);
    assert!(all.contains(&"head".into()) && !all.contains(&"slash1".into()));
    assert!(!all.contains(&"lid".into()) && !all.contains(&"mouth_ouch".into()));
    assert!(
        window.harness.query_by_label("lid").is_none(),
        "in the group at the end"
    );
    window.press("Open Not shown now");
    window.press("lid");
    assert_eq!(chosen(&window), ["lid"]);
    window.run(3);
    window.picture("draw-kirana-lid");
    // While it is in hand it can be pressed as everything else.
    let lid = at(&window, "lid");
    click(&mut window, lid);
    assert_eq!(chosen(&window), ["lid"]);
    own::remove(folder.parent().unwrap()).unwrap();
}

const EMPTY: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\" width=\"512\" height=\"512\">\n</svg>\n";

/// A place of the drawing in the window.
fn there(window: &Window, x: f64, y: f64) -> Pos2 {
    let whole = Rect::from_min_size(pos2(0.0, 0.0), SIZE);
    window.harness.state().place_of_drawing([x, y], whole)
}

/// A point of the shape in hand.
fn point(window: &Window, n: usize) -> Pos2 {
    let whole = Rect::from_min_size(pos2(0.0, 0.0), SIZE);
    let found = window.harness.state().point_of_shape(n, whole);
    found.unwrap_or_else(|| panic!("no point {n}"))
}

/// Sets a corner with the pen.
fn corner(window: &mut Window, x: f64, y: f64) {
    let at = there(window, x, y);
    click(window, at);
}

/// Sets a point with the pen and pulls its handle to there.
fn curve(window: &mut Window, x: f64, y: f64, to: [f64; 2]) {
    let (from, to) = (there(window, x, y), there(window, to[0], to[1]));
    pull(window, from, to - from, Modifiers::NONE);
}

/// The line of a shape in the file.
fn line_of(window: &Window, name: &str) -> String {
    let text = text(window);
    let from = text
        .find(&format!("id=\"{name}\""))
        .unwrap_or_else(|| panic!("no {name}: {text}"));
    let from = from + text[from..].find(" d=\"").unwrap() + 4;
    text[from..from + text[from..].find('"').unwrap()].to_string()
}

#[test]
fn the_pen_sets_one_point_after_the_other_and_each_is_one_undo() {
    let folder = drawing("pen", EMPTY);
    let mut window = Window::open(Some(folder.clone()));
    window.key(Key::P);
    corner(&mut window, 100.0, 100.0);
    assert_eq!(text(&window), EMPTY, "one point is no line");
    corner(&mut window, 200.0, 100.0);
    let two = text(&window);
    assert_eq!(line_of(&window, "path-1"), "M100 100 L200 100");
    assert!(
        two.contains("fill=\"none\" stroke=\"#635BFF\" stroke-width=\"8\""),
        "{two}"
    );
    curve(&mut window, 300.0, 200.0, [300.0, 240.0]);
    let three = text(&window);
    assert_eq!(
        line_of(&window, "path-1"),
        "M100 100 L200 100 C200 100 300 160 300 200"
    );
    let near = there(&window, 250.0, 300.0);
    window.harness.hover_at(near);
    window.run(2);
    window.picture("pen-open");
    corner(&mut window, 200.0, 300.0);
    assert!(line_of(&window, "path-1").ends_with(" C300 240 200 300 200 300"));
    // Back point by point, and on again with another one.
    undo(&mut window);
    assert_eq!(text(&window), three);
    undo(&mut window);
    assert_eq!(text(&window), two);
    corner(&mut window, 220.0, 220.0);
    assert_eq!(line_of(&window, "path-1"), "M100 100 L200 100 L220 220");
    // On the first point it is closed, and takes the colour inside.
    corner(&mut window, 101.0, 99.0);
    let closed = text(&window);
    assert_eq!(line_of(&window, "path-1"), "M100 100 L200 100 L220 220 Z");
    assert!(
        closed.contains("fill=\"#635BFF\"/>") && !closed.contains("stroke"),
        "{closed}"
    );
    // The next press begins another one, and Enter leaves it open.
    corner(&mut window, 400.0, 100.0);
    corner(&mut window, 400.0, 200.0);
    window.key(Key::Enter);
    corner(&mut window, 50.0, 50.0);
    assert!(text(&window).contains("id=\"path-2\" d=\"M400 100 L400 200\""));
    // A first point alone is taken back without anything else.
    let before = text(&window);
    undo(&mut window);
    assert_eq!(text(&window), before);
    undo(&mut window);
    assert_eq!(text(&window), closed);
    undo(&mut window);
    undo(&mut window);
    undo(&mut window);
    assert_eq!(text(&window), EMPTY);
    gone(&folder);
}

#[test]
fn the_pen_goes_on_and_takes_a_point_away() {
    let folder = drawing("pen-on", EMPTY);
    let mut window = Window::open(Some(folder.clone()));
    window.key(Key::P);
    for at in [[100.0, 100.0], [200.0, 100.0], [200.0, 200.0]] {
        corner(&mut window, at[0], at[1]);
    }
    window.key(Key::Backspace);
    assert_eq!(line_of(&window, "path-1"), "M100 100 L200 100");
    window.key(Key::Escape);
    // Later on again from its end.
    corner(&mut window, 200.0, 100.0);
    corner(&mut window, 300.0, 150.0);
    assert_eq!(line_of(&window, "path-1"), "M100 100 L200 100 L300 150");
    window.key(Key::Backspace);
    window.key(Key::Backspace);
    assert_eq!(text(&window), EMPTY);
    window.key(Key::Backspace);
    // With Shift straight across, and a press on the last point takes its handle away.
    corner(&mut window, 100.0, 300.0);
    curve(&mut window, 200.0, 300.0, [230.0, 330.0]);
    corner(&mut window, 200.0, 300.0);
    let at = there(&window, 300.0, 310.0);
    window
        .harness
        .event(Event::ModifiersChanged(Modifiers::SHIFT));
    click(&mut window, at);
    window
        .harness
        .event(Event::ModifiersChanged(Modifiers::NONE));
    let line = line_of(&window, "path-1");
    assert!(
        line.starts_with("M100 300 C100 300 170 270 200 300 L300."),
        "{line}"
    );
    assert!(line.ends_with(" 300"), "{line}");
    gone(&folder);
}

/// A stroke of the pencil through these places of the drawing, with a picture between any two.
fn stroke(window: &mut Window, places: &[[f64; 2]]) {
    let at: Vec<Pos2> = places.iter().map(|p| there(window, p[0], p[1])).collect();
    window.harness.hover_at(at[0]);
    window.run(1);
    window.harness.drag_at(at[0]);
    window.run(1);
    for at in &at[1..] {
        window.harness.hover_at(*at);
        window.run(1);
    }
    window.harness.drop_at(at[at.len() - 1]);
    window.run(2);
}

#[test]
fn the_pencil_makes_few_points_at_every_zoom() {
    let folder = drawing("pencil", EMPTY);
    let mut window = Window::open(Some(folder.clone()));
    window.key(Key::N);
    let wave = |much: f64| -> Vec<[f64; 2]> {
        let one = |i: usize| {
            let t = i as f64 / 90.0;
            let off = [libm::sin(i as f64 * 2.4), libm::cos(i as f64 * 3.7)].map(|n| n * much);
            [
                80.0 + 350.0 * t + off[0],
                250.0 + 90.0 * libm::sin(t * 9.0) + off[1],
            ]
        };
        (0..=90).map(one).collect()
    };
    let points = |line: &str| line.matches(['M', 'L', 'C']).count();
    stroke(&mut window, &wave(1.5));
    let line = line_of(&window, "path-1");
    assert!((4..=12).contains(&points(&line)), "{line}");
    window.picture("pencil-wobbly");
    // Quick: the hand is seen at five places only.
    stroke(
        &mut window,
        &[
            [100.0, 400.0],
            [170.0, 360.0],
            [260.0, 420.0],
            [350.0, 370.0],
            [420.0, 400.0],
        ],
    );
    assert!(points(&line_of(&window, "path-2")) <= 7);
    // A press alone is a dot.
    corner(&mut window, 60.0, 60.0);
    assert_eq!(points(&line_of(&window, "path-3")), 2);
    window.picture("pencil-three");
    // Far away the same stroke has fewer points, and near by the hand counts more finely.
    window.key(Key::Minus);
    window.key(Key::Minus);
    window.key(Key::Minus);
    window.key(Key::Minus);
    stroke(&mut window, &wave(1.5));
    let far = points(&line_of(&window, "path-4"));
    assert!((3..=12).contains(&far), "{far}");
    window.key(Key::Num0);
    for _ in 0..8 {
        window.key(Key::Plus);
    }
    let small: Vec<[f64; 2]> = (0..40)
        .map(|i| {
            let t = f64::from(i) / 40.0;
            [240.0 + 30.0 * t, 256.0 + 6.0 * libm::sin(t * 6.0)]
        })
        .collect();
    stroke(&mut window, &small);
    let near = line_of(&window, "path-5");
    assert!((3..=8).contains(&points(&near)), "{near}");
    window.picture("pencil-near");
    let before = text(&window);
    undo(&mut window);
    assert_ne!(text(&window), before);
    assert!(!text(&window).contains("path-5"));
    gone(&folder);
}

#[test]
fn points_are_moved_added_removed_and_made_smooth() {
    let folder = drawing("points", NUBI);
    let mut window = Window::open(Some(folder.clone()));
    let tail = at(&window, "tail") - vec2(28.0, 0.0) * scale(&window);
    click(&mut window, tail);
    window.key(Key::A);
    window.run(1);
    window.picture("points-tail");
    let unit = scale(&window);
    let first = point(&window, 1);
    pull(&mut window, first, vec2(-10.0, 4.0) * unit, Modifiers::NONE);
    let new = new_lines(NUBI, &text(&window));
    assert_eq!(new.len(), 1, "{new:?}");
    assert!(new[0].starts_with("<path id=\"tail\" class=\"skin\" d=\"M242 330 C"));
    assert!(
        new[0].contains(" 182 268 C") && new[0].ends_with("data-mine=\"kept\"/>"),
        "{new:?}"
    );
    window.picture("points-moved");
    undo(&mut window);
    assert_eq!(text(&window), NUBI);
    // Two at once, with the arrows.
    let [a, b] = [point(&window, 0), point(&window, 3)];
    click(&mut window, a);
    window
        .harness
        .event(Event::ModifiersChanged(Modifiers::SHIFT));
    click(&mut window, b);
    window
        .harness
        .event(Event::ModifiersChanged(Modifiers::NONE));
    window.picture("points-two");
    window.key(Key::ArrowRight);
    let line = line_of(&window, "tail");
    assert!(
        line.starts_with("M243 330 ") && line.contains(" 147 250 "),
        "{line}"
    );
    assert!(window.harness.query_by_label_contains("Smooth").is_some());
    undo(&mut window);
    window.run(40);
    // A double click makes a corner of it, and the button makes it smooth again.
    click(&mut window, b);
    click(&mut window, b);
    window.picture("points-sharp");
    let sharp = line_of(&window, "tail");
    assert!(
        sharp.contains("188 184 146 250 146 250 C146 250 170 330 200 344"),
        "{sharp}"
    );
    window.press("Smooth");
    assert!(!line_of(&window, "tail").contains("146 250 146 250"));
    undo(&mut window);
    undo(&mut window);
    assert_eq!(text(&window), NUBI);
    // A press on the line sets one there, Delete takes it out.
    let count = |window: &Window| line_of(window, "tail").matches('C').count();
    assert_eq!(count(&window), 5);
    window.run(40);
    let e = there(&window, 154.6, 210.6);
    let on = (0..40).map(|i| e + vec2(i as f32 - 20.0, 0.0) * 0.5);
    let on: Vec<Pos2> = on.collect();
    for at in on {
        click(&mut window, at);
        if count(&window) == 6 {
            break;
        }
        // A press beside the line lets go of the shape.
        click(&mut window, tail);
    }
    assert_eq!(count(&window), 6);
    window.key(Key::Delete);
    assert_eq!(count(&window), 5);
    // All of them, and the shape is gone.
    window.command(Modifiers::COMMAND, Key::A);
    window.key(Key::Delete);
    assert!(!text(&window).contains("id=\"tail\""));
    gone(&folder);
}

#[test]
fn a_frame_takes_several_points_and_they_move_together() {
    let folder = drawing("points-frame", NUBI);
    let mut window = Window::open(Some(folder.clone()));
    window.press("tail");
    window.key(Key::A);
    window.run(2);
    let all: Vec<Pos2> = (0..5).map(|n| point(&window, n)).collect();
    let r = Rect::from_points(&all).expand(12.0);
    // From outside of the shape, over the upper three of its points.
    let low = (r.top() + 12.0 + r.bottom()) / 2.0;
    let inside: Vec<usize> = (0..5).filter(|n| all[*n].y < low).collect();
    let to = pos2(r.right(), low);
    pull(&mut window, r.min, to - r.min, Modifiers::NONE);
    assert_eq!(text(&window), NUBI, "a frame changes nothing");
    let first = all[inside[0]];
    pull(&mut window, first, vec2(-30.0, 0.0), Modifiers::NONE);
    for (n, was) in all.iter().enumerate() {
        let far = if inside.contains(&n) { -30.0 } else { 0.0 };
        let is = point(&window, n);
        assert!((is - *was - vec2(far, 0.0)).length() < 0.6, "{n}");
    }
    assert!(inside.len() > 1 && inside.len() < 5);
    undo(&mut window);
    assert_eq!(text(&window), NUBI);
    gone(&folder);
}

/// What a crash leaves is what lies on the disk: every point of the pen, while its line has no end yet.
#[test]
fn an_unfinished_line_of_the_pen_is_on_the_disk() {
    let home = own_folder("draw-pen-kept").join("my-game");
    std::fs::create_dir_all(&home).unwrap();
    let mut window = Window::open(Some(home.clone()));
    start_drawing(&mut window);
    window.key(Key::P);
    corner(&mut window, 100.0, 100.0);
    corner(&mut window, 200.0, 100.0);
    corner(&mut window, 200.0, 300.0);
    // Longer than the second after which it is written.
    std::thread::sleep(std::time::Duration::from_millis(1200));
    window.run(2);
    let kept = window.harness.state().document().unwrap().path.clone();
    let kept = kept.join("drawing.unsaved.svg");
    // Another thread writes it, and a slow disk may take longer than two pictures.
    let start = std::time::Instant::now();
    let kept = loop {
        let text = std::fs::read_to_string(&kept).unwrap_or_default();
        if text.contains("M100 100 L200 100 L200 300") || start.elapsed().as_secs() >= 30 {
            break text;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    assert!(kept.contains("M100 100 L200 100 L200 300"), "{kept}");
    // Its last point is still in the hand, and the line goes on.
    corner(&mut window, 100.0, 300.0);
    assert_eq!(text(&window).matches("<path").count(), 1);
    own::remove(home.parent().unwrap()).unwrap();
}

#[test]
fn a_round_shape_becomes_free_when_its_points_are_pulled_and_says_so_once() {
    let folder = drawing("free", NUBI);
    let mut window = Window::open(Some(folder.clone()));
    let body = at(&window, "body") + vec2(0.0, 60.0) * scale(&window);
    click(&mut window, body);
    window.key(Key::Enter);
    let unit = scale(&window);
    let right = point(&window, 0);
    pull(&mut window, right, vec2(20.0, 0.0) * unit, Modifiers::NONE);
    let new = new_lines(NUBI, &text(&window));
    assert_eq!(new.len(), 1);
    assert!(
        new[0].starts_with("<path id=\"body\" class=\"skin\" d=\"M432 260 C"),
        "{new:?}"
    );
    let said = |window: &Window| {
        window
            .harness
            .query_by_label_contains("free shape")
            .is_some()
    };
    assert!(said(&window));
    window.picture("points-free");
    window.run(3);
    // The ear is turned, and its points follow the hand all the same.
    let ear = at(&window, "ear") - vec2(0.0, 40.0) * unit;
    click(&mut window, ear);
    assert_eq!(chosen(&window), ["ear"]);
    let top = point(&window, 3);
    pull(&mut window, top, vec2(0.0, -20.0) * unit, Modifiers::NONE);
    assert!((point(&window, 3) - top - vec2(0.0, -20.0) * unit).length() < 0.6);
    assert!(text(&window).contains("transform=\"rotate(-8 322 120)\""));
    assert!(!said(&window), "that is known by now");
    gone(&folder);
}

#[test]
fn points_from_other_programs_and_in_characters_are_pulled() {
    let programs = root().join("tests/drawings");
    for program in ["inkscape", "figma", "affinity"] {
        let was = std::fs::read_to_string(programs.join(program).with_extension("svg")).unwrap();
        let folder = drawing(program, &was);
        let mut window = Window::open(Some(folder.clone()));
        let scene = bonekit_core::Scene::read(&was, None).unwrap();
        let paths = scene
            .elements
            .iter()
            .enumerate()
            .filter(|(_, e)| e.kind == "path");
        let mut tried = 0;
        for (i, e) in paths {
            // Taken in the layers, because one may lie over the other.
            if e.name.is_empty() || scene.elements.iter().filter(|o| o.name == e.name).count() > 1 {
                continue;
            }
            let mut around = vec![];
            let mut up = e.up;
            while up != 0 {
                let name = &scene.elements[up].name;
                around.push(if name.is_empty() { "group" } else { name }.to_string());
                up = scene.elements[up].up;
            }
            for name in around.iter().rev() {
                let label = format!("Open {name}");
                if window.harness.query_all_by_label(&label).count() == 1 {
                    window.press(&label);
                }
            }
            window.key(Key::V);
            if window.harness.query_by_label(&e.name).is_none() {
                continue;
            }
            window.press(&e.name);
            window.key(Key::A);
            window.run(1);
            let from = point(&window, 0);
            pull(&mut window, from, vec2(24.0, 12.0), Modifiers::NONE);
            let to = point(&window, 0);
            window.picture("points-program");
            assert!(
                (to - from - vec2(24.0, 12.0)).length() < 0.6,
                "{program} {}: {from} {to}",
                e.name
            );
            let new = text(&window);
            let after = bonekit_core::Scene::read(&new, None).unwrap();
            assert_eq!(&was[..e.range.start], &new[..e.range.start], "{program}");
            assert!(new.ends_with(&was[e.range.end..]), "{program}");
            for (k, (a, b)) in scene.elements.iter().zip(&after.elements).enumerate() {
                assert!(
                    k == i || a.looks == b.looks || a.kind == "use",
                    "{program}: {}",
                    a.name
                );
            }
            undo(&mut window);
            assert_eq!(text(&window), was);
            tried += 1;
        }
        println!("{program}: {tried} shapes");
        assert!(tried > 1, "{program}: {tried}");
        gone(&folder);
    }
    for (id, part) in [("naga", "head"), ("gupala", "kepala"), ("kirana", "leg")] {
        let folder = copy_of(id, "draw-points");
        let mut window = Window::open(Some(folder.clone()));
        window.press("Draw");
        window.settle();
        let was = text(&window);
        window.key(Key::A);
        let middle = at(&window, part);
        // Whatever lies there, until it is something of this drawing with points.
        click(&mut window, middle);
        let from = point(&window, 1);
        pull(&mut window, from, vec2(9.0, -7.0), Modifiers::NONE);
        window.picture(&format!("points-{id}"));
        assert_eq!(new_lines(&was, &text(&window)).len(), 1, "{id}");
        window.settle();
        let document = window.harness.state().document().unwrap();
        assert!(
            document.problems.is_empty(),
            "{id}: {:?}",
            document.problems
        );
        undo(&mut window);
        assert_eq!(text(&window), was);
        own::remove(folder.parent().unwrap()).unwrap();
    }
}

/// The px of the window for one unit in the drawing of a character, from two things in it that lie over each other.
fn scale_of(window: &Window, low: &str, high: &str) -> f32 {
    let scene = bonekit_core::Scene::read(&text(window), None).unwrap();
    let middle = |name: &str| {
        let e = scene
            .elements
            .iter()
            .find(|e| e.id.as_deref() == Some(name));
        e.unwrap().bounds.unwrap().center().y as f32
    };
    (at(window, low) - at(window, high)).y / (middle(low) - middle(high))
}

#[test]
fn what_is_drawn_once_and_used_twice_is_seen_twice() {
    let folder = copy_of("kirana", "draw-twice");
    let mut window = Window::open(Some(folder.clone()));
    window.press("Draw");
    window.settle();
    let before = text(&window);
    let unit = scale_of(&window, "leg", "head");
    // The shoe of the far leg, which looks out beside the near one.
    let scene = bonekit_core::Scene::read(&before, None).unwrap();
    let leg = scene
        .elements
        .iter()
        .find(|e| e.id.as_deref() == Some("leg"));
    let size = leg.unwrap().bounds.unwrap().size() / 2.0;
    let toe = vec2(
        size.width as f32 + 38.0 - 14.0,
        size.height as f32 - 6.0 - 20.0,
    );
    let far = at(&window, "leg") + toe * unit;
    click(&mut window, far);
    assert_eq!(chosen(&window), ["leg"], "the one that is drawn");
    let said = |window: &Window| {
        let says = window
            .harness
            .query_by_label_contains("Drawn once, used twice");
        says.is_some()
    };
    assert!(said(&window));
    window.picture("draw-twice");
    pull(&mut window, far, vec2(60.0, 0.0), Modifiers::NONE);
    assert_eq!(text(&window), before, "it is not in the hand");
    let near = at(&window, "leg") + vec2(0.0, 40.0) * unit;
    pull(&mut window, near, vec2(20.0, 0.0) * unit, Modifiers::NONE);
    let new = new_lines(&before, &text(&window));
    assert!(
        new.len() == 1 && new[0].contains("translate(20 0)"),
        "{new:?}"
    );
    window.picture("draw-twice-moved");
    own::remove(folder.parent().unwrap()).unwrap();
}

/// Raka has a bell that is drawn beside him and hangs in his hand.
#[test]
fn what_is_drawn_beside_a_character_is_moved_where_it_stands() {
    let folder = copy_of("raka", "draw-stands");
    let mut window = Window::open(Some(folder.clone()));
    window.press("Draw");
    window.settle();
    let before = text(&window);
    window.press("bell");
    let from = at(&window, "bell");
    let unit = scale_of(&window, "leg", "head");
    let hand = from + vec2(0.0, 12.0) * unit;
    pull(&mut window, hand, vec2(10.0, 0.0) * unit, Modifiers::NONE);
    assert!((at(&window, "bell") - from).x / unit > 9.0);
    let new = new_lines(&before, &text(&window));
    assert!(
        new.len() == 1 && new[0].contains("translate(10 0)"),
        "{new:?}"
    );
    own::remove(folder.parent().unwrap()).unwrap();
}

#[test]
fn the_layers_begin_with_what_stands_on_the_canvas() {
    let folder = copy_of("kirana", "draw-layers");
    let mut window = Window::open(Some(folder.clone()));
    window.press("Draw");
    window.settle();
    let there =
        |window: &Window, name: &str| window.harness.query_by_label(name).map(|n| n.rect().top());
    let brow = there(&window, "brow_far").unwrap();
    let end = there(&window, "Open Not shown now").unwrap();
    // As they are stacked, and not as the file lists them.
    assert!(brow < there(&window, "head").unwrap());
    assert!(there(&window, "head") < there(&window, "torso"));
    assert!(there(&window, "daze1").is_none() && there(&window, "torso").unwrap() < end);
    let before = text(&window);
    window.press("torso");
    window.command(Modifiers::COMMAND, Key::CloseBracket);
    assert_eq!(text(&window), before);
    let says = window
        .harness
        .query_by_label_contains("Ask for it in the chat");
    assert!(says.is_some());
    window.press("Open Not shown now");
    assert!(there(&window, "daze1").is_some());
    window.picture("draw-layers-end");
    own::remove(folder.parent().unwrap()).unwrap();
}

/// The colour of what is drawn next, typed into the card behind the button of the tools.
fn next_colour(window: &mut Window, says: &str) {
    window.press("Colour of new shapes");
    window.run(2);
    type_in(window, "Colour as text", says);
    window.press("Colour of new shapes");
    window.run(2);
}

/// Gives the shape in hand its name, in the layers.
fn call(window: &mut Window, name: &str) {
    window.key(Key::F2);
    window.command(Modifiers::COMMAND, Key::A);
    window.harness.event(Event::Text(name.into()));
    window.run(2);
    window.command(Modifiers::NONE, Key::Enter);
    window.settle();
    assert_eq!(chosen(window), [name]);
}

/// Pulls an ellipse from corner to corner, in points of the window.
fn round(window: &mut Window, middle: Pos2, half: Vec2) {
    window.key(Key::O);
    pull(window, middle - half, half * 2.0, Modifiers::NONE);
}

/// The creature of the plan for the canvas, from the blank canvas of the start screen to its last point, with nothing but
/// what a hand has: the pointer and the keys. The numbers are places in the window, as in the picture of the plan.
#[test]
fn a_creature_is_drawn_from_the_blank_canvas_by_hand() {
    let home = own_folder("draw-creature").join("my-game");
    std::fs::create_dir_all(&home).unwrap();
    let mut window = Window::open(Some(home.clone()));
    start_drawing(&mut window);
    // Nearer with two fingers, and the paper a little to the side with the space key.
    let middle = there(&window, 256.0, 256.0);
    window.harness.hover_at(middle);
    window.run(1);
    let now = there(&window, 257.0, 256.0).x - middle.x;
    window.harness.event(Event::Zoom(2.0 / now));
    window.settle();
    window.harness.key_down(Key::Space);
    window.run(1);
    let by = pos2(726.0, 475.0) - there(&window, 256.0, 256.0);
    window.pull(middle, by);
    window.release(middle + by);
    window.harness.key_up(Key::Space);
    window.run(2);
    assert!((there(&window, 256.0, 256.0) - pos2(726.0, 475.0)).length() < 0.6);
    assert!((there(&window, 356.0, 256.0).x - 926.0).abs() < 0.6);

    // Points of the pen: the place, and where the handle is pulled to, or the place again for a corner.
    let pen = |window: &mut Window, points: &[[f32; 4]]| {
        window.key(Key::P);
        window.run(40);
        for [x, y, to_x, to_y] in points {
            let from = pos2(*x, *y);
            pull(window, from, pos2(*to_x, *to_y) - from, Modifiers::NONE);
        }
        click(window, pos2(points[0][0], points[0][1]));
    };
    next_colour(&mut window, "#4A40D8");
    // The leg behind, and the one in front as its copy, pulled to its place.
    let leg = [
        [776.0, 650.0, 776.0, 650.0],
        [776.0, 690.0, 776.0, 702.0],
        [767.0, 732.0, 767.0, 744.0],
        [787.0, 753.0, 797.0, 753.0],
        [820.0, 753.0, 831.0, 753.0],
        [839.0, 734.0, 839.0, 724.0],
        [824.0, 715.0, 814.0, 715.0],
        [812.0, 714.0, 812.0, 714.0],
        [814.0, 685.0, 814.0, 675.0],
        [814.0, 650.0, 814.0, 650.0],
    ];
    pen(&mut window, &leg);
    call(&mut window, "leg-2");
    window.key(Key::V);
    window.command(Modifiers::COMMAND, Key::D);
    call(&mut window, "leg");
    let foot = at(&window, "leg");
    let by = at(&window, "leg-2") + vec2(-68.0, 0.0) - foot;
    pull(&mut window, foot, by, Modifiers::NONE);
    type_in(&mut window, "Fill as text", "#635BFF");
    // The ear is turned with its number, and the round body gets a point pulled down.
    window.key(Key::O);
    next_colour(&mut window, "#4A40D8");
    round(&mut window, pos2(782.0, 280.0), vec2(62.0, 132.0));
    window.key(Key::V);
    type_in(&mut window, "Turn", "-8");
    call(&mut window, "ear");
    window.key(Key::Escape);
    window.key(Key::O);
    next_colour(&mut window, "#635BFF");
    round(&mut window, pos2(742.0, 512.0), vec2(152.0, 172.0));
    call(&mut window, "body");
    window.key(Key::A);
    window.run(40);
    let left = (0..4)
        .map(|n| point(&window, n))
        .min_by(|a, b| a.x.total_cmp(&b.x))
        .unwrap();
    click(&mut window, left);
    window.run(40);
    pull(&mut window, left, vec2(0.0, 14.0), Modifiers::SHIFT);
    window.key(Key::Escape);
    window.key(Key::Escape);
    window.key(Key::P);
    next_colour(&mut window, "#A9A2FF");
    let belly = [
        [768.0, 682.0, 768.0, 682.0],
        [758.0, 625.0, 758.0, 574.0],
        [838.0, 536.0, 880.0, 536.0],
        [890.0, 551.0, 890.0, 551.0],
        [860.0, 621.0, 829.0, 664.0],
    ];
    pen(&mut window, &belly);
    call(&mut window, "belly");
    for (colour, x, half) in [
        ("#FFFFFF", 758.0, 34.0),
        ("#FFFFFF", 838.0, 30.0),
        ("#17181B", 770.0, 17.0),
        ("#17181B", 850.0, 15.0),
    ] {
        window.key(Key::O);
        next_colour(&mut window, colour);
        let y = if colour == "#FFFFFF" { 468.0 } else { 470.0 };
        round(&mut window, pos2(x, y), vec2(half, half));
    }
    // The four are one thing.
    window.key(Key::V);
    window.key(Key::Escape);
    for at in [
        pos2(735.0, 468.0),
        pos2(816.0, 468.0),
        pos2(770.0, 470.0),
        pos2(850.0, 470.0),
    ] {
        window.run(40);
        pull(&mut window, at, Vec2::ZERO, Modifiers::SHIFT);
    }
    assert_eq!(chosen(&window).len(), 4);
    window.press("Group");
    window.settle();
    call(&mut window, "eyes");
    window.key(Key::Escape);
    window.key(Key::P);
    next_colour(&mut window, "#635BFF");
    let tail = [
        [638.0, 628.0, 606.0, 668.0],
        [502.0, 660.0, 450.0, 632.0],
        [398.0, 508.0, 398.0, 460.0],
        [474.0, 400.0, 502.0, 403.0],
        [498.0, 456.0, 478.0, 488.0],
    ];
    window.run(40);
    for [x, y, to_x, to_y] in tail {
        let from = pos2(x, y);
        pull(&mut window, from, pos2(to_x, to_y) - from, Modifiers::NONE);
    }
    // The last point while its handle is still in the hand: the moment of the picture.
    window.pull(pos2(490.0, 544.0), vec2(28.0, 40.0));
    window.picture("creature-pen");
    window.release(pos2(518.0, 584.0));
    window.run(40);
    click(&mut window, pos2(638.0, 628.0));
    call(&mut window, "tail");
    window.key(Key::A);
    window.run(40);
    // The handle over the body goes to the other side alone, with Alt.
    click(&mut window, pos2(638.0, 628.0));
    window.run(40);
    pull(
        &mut window,
        pos2(670.0, 588.0),
        vec2(-70.0, 22.0),
        Modifiers::ALT,
    );
    window.run(40);
    click(&mut window, pos2(490.0, 544.0));
    window.picture("creature");
    window.key(Key::V);
    window.key(Key::Escape);
    window.key(Key::Escape);
    window.picture("creature-done");

    let drawn = text(&window);
    println!("{drawn}");
    // From the back to the front, as the layers of the plan.
    let mut last = 0;
    for name in ["leg-2", "leg", "ear", "body", "belly", "eyes", "tail"] {
        let here = drawn.find(&format!("id=\"{name}\"")).expect(name);
        assert!(here > last, "{name} lies too far behind: {drawn}");
        last = here;
    }
    assert_eq!(line_of(&window, "tail").matches('C').count(), 6);
    own::remove(home.parent().unwrap()).unwrap();
}

/// A drawing of the size of Naga, and one of the characters with the most in it: every picture while a part is pulled, and
/// the moment in which it is let go.
#[test]
#[ignore = "only measures"]
fn how_long_a_frame_of_a_pull_takes() {
    for (id, head) in [("naga", "head"), ("gupala", "kepala"), ("kirana", "head")] {
        let folder = copy_of(id, "draw-speed");
        let mut window = Window::open(Some(folder.clone()));
        window.press("Draw");
        window.settle();
        let still = Instant::now();
        window.run(200);
        let still = still.elapsed().as_secs_f64() * 1e3 / 200.0;
        window.press(head);
        let from = at(&window, head);
        window.harness.hover_at(from);
        window.run(1);
        window.harness.drag_at(from);
        window.run(1);
        let mut each = vec![];
        for i in 0..200 {
            let far = 60.0 * libm::sinf(i as f32 / 12.0);
            window.harness.hover_at(from + vec2(far, far / 2.0));
            let start = Instant::now();
            window.run(1);
            each.push(start.elapsed().as_secs_f64() * 1e3);
        }
        each.sort_by(f64::total_cmp);
        let start = Instant::now();
        window.harness.drop_at(from + vec2(20.0, 10.0));
        window.run(1);
        let go = start.elapsed().as_secs_f64() * 1e3;
        println!(
            "{id}, {} KB: {still:.2} ms a frame at rest; pulled {:.2} ms in the middle, {:.2} ms at 99%; let go {go:.1} ms",
            std::fs::metadata(folder.join("drawing.svg")).unwrap().len() / 1024,
            each[100],
            each[197],
        );
        // A point of the same part, with the dark line of the whole part around it.
        window.run(40);
        window.key(Key::Escape);
        window.key(Key::Escape);
        window.press(head);
        window.key(Key::A);
        window.run(2);
        let whole = Rect::from_min_size(pos2(0.0, 0.0), SIZE);
        if window.harness.state().point_of_shape(0, whole).is_none() {
            // A part of several shapes: a press on one of them takes that one.
            let from = at(&window, head);
            click(&mut window, from);
        }
        let from = point(&window, 0);
        click(&mut window, from);
        window.run(40);
        window.harness.hover_at(from);
        window.run(1);
        window.harness.drag_at(from);
        window.run(1);
        let mut each = vec![];
        for i in 0..200 {
            let far = 60.0 * libm::sinf(i as f32 / 12.0);
            window.harness.hover_at(from + vec2(far, far / 2.0));
            let start = Instant::now();
            window.run(1);
            each.push(start.elapsed().as_secs_f64() * 1e3);
        }
        each.sort_by(f64::total_cmp);
        let before = text(&window);
        let start = Instant::now();
        window.harness.drop_at(from + vec2(4.0, 3.0));
        window.run(1);
        let go = start.elapsed().as_secs_f64() * 1e3;
        println!(
            "{id}, a point of {:?}: pulled {:.2} ms in the middle, {:.2} ms at 99%; let go {go:.1} ms, written: {}",
            chosen(&window),
            each[100],
            each[197],
            before != text(&window),
        );
        own::remove(folder.parent().unwrap()).unwrap();
    }
}

/// Every character in Draw and in Watch, for the eye of a person: nothing may be missing or lie at another place.
#[test]
#[ignore = "only makes pictures"]
fn a_character_looks_the_same_in_draw_and_in_watch() {
    for id in [
        "kirana",
        "naga",
        "oren",
        "gupala",
        "jalak",
        "_mascot",
        "raka",
        "_template",
    ] {
        let folder = copy_of(id, "draw-beside");
        let mut window = Window::open(Some(folder.clone()));
        window.press("Watch");
        window.settle();
        window.picture(&format!("beside-{id}-watch"));
        window.press("Draw");
        window.settle();
        window.picture(&format!("beside-{id}-draw"));
        own::remove(folder.parent().unwrap()).unwrap();
    }
}

/// One of every kind that the column at the right knows, and what of it is chosen.
const KINDS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 400">
  <defs><linearGradient id="sky"><stop stop-color="#5B5BFF"/><stop offset="0.5" stop-color="#FF0000"/><stop offset="1" stop-color="#A86BFF"/></linearGradient></defs>
  <style>.skin-of-the-very-large-animal { fill: #635BFF }</style>
  <rect id="plate" x="10" y="10" width="90" height="60" rx="8" fill="url(#sky)" stroke="#000000" stroke-width="3" stroke-dasharray="4 2 1 2"/>
  <path id="corners" d="M120 10H200V60H128A8 8 0 0 1 120 52Z" fill="#00FF00"/>
  <circle id="round" cx="50" cy="120" r="30" class="skin-of-the-very-large-animal"/>
  <ellipse id="egg" cx="150" cy="120" rx="40" ry="20" stroke="url(#sky)" stroke-width="12345.678"/>
  <line id="line" x1="220" y1="20" x2="300" y2="60" stroke="#000000" stroke-width="4"/>
  <polyline id="bent" points="220,90 260,120 300,90" fill="none" stroke="#000000"/>
  <polygon id="three" points="220,150 260,190 300,150"/>
  <path id="wave" d="M20 200C40 160 60 240 90 200S140 180 160 200" fill="none" stroke="#FF0000" stroke-width="5"/>
  <g id="both" opacity="0.5"><rect id="in-1" x="20" y="240" width="40" height="40"/><rect id="in-2" x="70" y="240" width="40" height="40" fill="#FFFFFF"/></g>
  <use id="copy" href="#round" x="200" y="120"/>
</svg>
"##;

/// Everything in the column at the right that can be pressed or typed in has its own place, however wide the window is.
fn apart(window: &Window, what: &str) {
    let edge = window.harness.get_by_label("Delete").rect().left() - 180.0;
    // The chat stands below, and covers what does not fit.
    let chat = window
        .harness
        .get_by_label("Say what should change")
        .rect()
        .top()
        - 40.0;
    let root = window.harness.root();
    let all: Vec<(String, Rect)> = root
        .children_recursive()
        .filter(|n| {
            use eframe::egui::accesskit::Role::{Button, SpinButton, TextInput};
            let node = n.accesskit_node();
            let kind = [Button, SpinButton, TextInput].contains(&node.role());
            let in_view = |r: Rect| r.left() >= edge && r.top() > 80.0 && r.bottom() < chat;
            kind && in_view(n.rect())
        })
        .map(|n| {
            let name = n.accesskit_node().label().unwrap_or_default();
            (name, n.rect().shrink(1.0))
        })
        .collect();
    assert!(all.len() > 8, "{what}: {all:?}");
    for (i, (name, r)) in all.iter().enumerate() {
        assert!(
            r.right() <= window.harness.ctx.content_rect().right(),
            "{what}: {name} is cut"
        );
        for (other, s) in &all[i + 1..] {
            // The colours of a gradient stand on the bar that takes another one.
            if name.starts_with("Add a colour") && other.starts_with("Colour ") {
                continue;
            }
            let both = r.intersect(*s);
            assert!(
                !both.is_positive(),
                "{what}: {name} {r} lies on {other} {s}"
            );
        }
    }
}

#[test]
fn nothing_in_the_design_column_lies_on_something_else() {
    let folder = drawing("kinds", KINDS);
    let mut window = Window::open(Some(folder.clone()));
    window.key(Key::T);
    let whole = Rect::from_min_size(pos2(0.0, 0.0), SIZE);
    let place = window
        .harness
        .state()
        .place_of_drawing([200.0, 340.0], whole);
    click(&mut window, place);
    window.harness.event(Event::Text("Words".into()));
    window.run(3);
    window.key(Key::Escape);
    window.settle();
    let names = [
        "plate", "corners", "round", "egg", "line", "bent", "three", "wave", "both", "copy",
        "Words",
    ];
    for wide in [1100.0, 1120.0, 1280.0, 1440.0] {
        // So high that all rows are in view.
        let size = vec2(wide, 1300.0);
        window.harness.set_size(size);
        window.run(3);
        for name in names {
            window.press(name);
            window.run(2);
            apart(&window, &format!("{name}, {wide} wide"));
            if wide == 1120.0 {
                window.picture(&format!("draw-kinds-{name}"));
            }
        }
        window.command(Modifiers::COMMAND, Key::A);
        window.run(2);
        apart(&window, &format!("all, {wide} wide"));
        window.picture(&format!("draw-kinds-all-{wide}"));
    }
    drop(window);
    gone(&folder);
}

/// In a part that is made very much smaller, a dash that is far too short was set, and no build takes that.
#[test]
fn dashes_in_a_very_small_scale_are_long_enough() {
    let small = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 400"><g id="part" transform="scale(0.0000005)"><line id="line" x1="1e8" y1="1e8" x2="6e8" y2="1e8" stroke="#000000" stroke-width="8000000"/></g></svg>"##;
    let folder = drawing("small-dashes", small);
    let mut window = Window::open(Some(folder.clone()));
    window.press("Open part");
    window.press("line");
    type_in(&mut window, "Length of the dashes", "3");
    let new = text(&window);
    let scene = bonekit_core::Scene::read(&new, None).unwrap();
    let line = scene.elements.iter().find(|e| e.kind == "line").unwrap();
    assert!(
        !line.dashes.is_empty() && line.why.is_none(),
        "{new} {:?}",
        line.why
    );
    drop(window);
    gone(&folder);
}

/// Every shape of a large drawing in hand must not make each picture of the window dear.
#[test]
fn many_chosen_shapes_do_not_make_the_window_slow() {
    let top = own_folder("many-chosen");
    let folder = top.join("many");
    std::fs::create_dir_all(&folder).unwrap();
    let mut text =
        String::from("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 480 480\">\n");
    for i in 0..3000 {
        let (x, y) = (40 + i * 7919 % 400, 40 + i * 104729 % 400);
        text += &format!("  <circle id=\"c{i}\" cx=\"{x}\" cy=\"{y}\" r=\"18\"/>\n");
    }
    std::fs::write(folder.join("drawing.svg"), text + "</svg>\n").unwrap();
    let mut window = Window::open(Some(folder));
    window.settle();
    // The quickest of a few says what it costs, whatever else the computer does.
    let picture = |window: &mut Window| {
        let one = |_| {
            let start = Instant::now();
            window.harness.step();
            start.elapsed()
        };
        (0..8).map(one).min().unwrap()
    };
    let none = picture(&mut window);
    window.command(Modifiers::COMMAND, Key::A);
    assert_eq!(window.harness.state().chosen_shapes().len(), 3000);
    let line = window.for_agent();
    assert!(line.contains("\"c0\" (drawing.svg line 2), \"c1\" (drawing.svg line 3)"));
    assert!(line.contains("\"c7\" (drawing.svg line 9)") && !line.contains("\"c8\""));
    let all = picture(&mut window);
    assert!(
        all < none * 8,
        "{all:?} with all chosen, {none:?} with none"
    );
    drop(window);
    own::remove(&top).unwrap();
}
