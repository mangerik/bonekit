//! The mode Draw, used the way a person uses it: with the pointer, the keys, the layers and the numbers. Every test looks
//! at the text of drawing.svg afterwards, because that file is the drawing.

mod kit;

use std::path::{Path, PathBuf};

use eframe::egui::{Event, Key, Modifiers, Pos2, Rect, Vec2, pos2, vec2};
use egui_kittest::kittest::Queryable;
use kit::{Window, own_folder};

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

fn gone(folder: &Path) {
    std::fs::remove_dir_all(folder.ancestors().nth(2).unwrap()).unwrap();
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
            Key::P,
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
