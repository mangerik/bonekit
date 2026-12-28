//! The mode Draw, used the way a person uses it: with the pointer, the keys, the layers and the numbers. Every test looks
//! at the text of drawing.svg afterwards, because that file is the drawing.

mod kit;

use std::path::{Path, PathBuf};
use std::time::Instant;

use eframe::egui::{Event, Key, Modifiers, Pos2, Rect, Vec2, pos2, vec2};
use egui_kittest::kittest::Queryable;
use kit::{Window, copy_of, own_folder};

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
        std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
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
        std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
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
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn a_new_drawing_gets_its_name_when_it_is_saved() {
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
    std::fs::remove_dir_all(home.parent().unwrap()).unwrap();
}

#[test]
fn an_untouched_canvas_closes_without_a_question_and_a_drawn_one_asks() {
    let home = own_folder("draw-close").join("my-game");
    std::fs::create_dir_all(&home).unwrap();
    let mut window = Window::open(Some(home.clone()));
    for drawn in [false, true] {
        window.press("Start drawing");
        window.settle();
        let draft = window.harness.state().document().unwrap().path.clone();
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
        assert!(!draft.exists(), "nothing is left behind");
    }
    std::fs::remove_dir_all(home.parent().unwrap()).unwrap();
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
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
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
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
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
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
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
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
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
        std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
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
        std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
    }
}
