//! The ready-made movements: one press on the wall gives a character one, also a drawing that nothing was said about yet,
//! and its arms are shown with one press each.

mod kit;

use std::path::{Path, PathBuf};

use eframe::egui::{Key, Modifiers, Pos2, pos2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use kit::own;
use kit::{Window, copy_of, own_folder, settings, settings_alone};

/// As it may come out of another program: most of it has no name, and the arms lie behind the body in one layer with it.
const LEAF: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 420">
<g id="layer1" transform="translate(0 10)">
<path id="far" d="M96 236L40 292L54 306L112 256Z" fill="#4b8b2b"/>
<path id="near" d="M304 236L360 292L346 306L288 256Z" fill="#4b8b2b"/>
<path d="M200 20L320 210L200 400L80 210Z" fill="#7dbb42"/>
<ellipse cx="200" cy="200" rx="66" ry="54" fill="#fff6dc"/>
<circle cx="176" cy="192" r="9"/>
<circle cx="224" cy="192" r="9"/>
<path d="M186 220Q200 232 214 220" fill="none" stroke="#22301c" stroke-width="6" stroke-linecap="round"/>
</g>
</svg>
"##;

fn leaf(test: &str) -> PathBuf {
    let folder = own_folder(&format!("ready-{test}")).join("leaf");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("drawing.svg"), LEAF).unwrap();
    folder
}

fn gone(folder: &Path) {
    own::remove(folder.parent().unwrap()).unwrap();
}

fn there(window: &Window, name: &str) -> bool {
    window.harness.query_by_label(name).is_some()
}

fn open_wall(window: &mut Window) {
    window.press("Add a movement");
    window.settle();
}

fn files(window: &Window) -> [String; 2] {
    let document = window.harness.state().document().unwrap();
    [document.text.clone(), document.drawing.clone()]
}

fn undo(window: &mut Window) {
    window.command(Modifiers::COMMAND, Key::Z);
}

fn click(window: &mut Window, at: Pos2) {
    window.harness.hover_at(at);
    window.run(1);
    window.harness.drag_at(at);
    window.run(1);
    window.harness.drop_at(at);
    window.run(2);
}

#[test]
fn one_press_gives_a_movement_and_one_step_takes_it_away() {
    let folder = copy_of("_mascot", "ready-one");
    let mut window = Window::open(Some(folder.clone()));
    let before = files(&window);
    open_wall(&mut window);
    window.picture("ready-wall");
    // It has a nod already, which stays, so the new one gets a number.
    window.press("Add Nod");
    window.settle();
    assert_eq!(window.playing().0, "nod_2");
    let with = files(&window);
    assert!(with[0].contains("\n[clip.nod_2]\n") && with[0].starts_with(before[0].trim_end()));
    assert!(
        there(&window, "nod_2 is in _mascot now. Ctrl+Z takes it away")
            || there(&window, "nod_2 is in _mascot now. Cmd+Z takes it away")
    );
    window.picture("ready-came");
    // It can be made larger as long as no key was changed, and each choice is a step as well.
    window.press("Big");
    window.settle();
    let big = files(&window);
    assert!(
        big[0] != with[0] && big[0].matches("[clip.").count() == with[0].matches("[clip.").count()
    );
    undo(&mut window);
    assert_eq!(files(&window), with);
    undo(&mut window);
    assert_eq!(files(&window), before);
    open_wall(&mut window);
    window.press("Add Think");
    window.settle();
    assert_eq!(window.playing().0, "think");
    gone(&folder);
}

/// Measuring a rich character takes seconds on a slow computer. Nobody has to wait for it, and no card moves meanwhile.
#[test]
fn a_card_can_be_pressed_before_all_are_measured() {
    let folder = copy_of("gupala", "ready-early");
    let mut window = Window::open(Some(folder.clone()));
    window.press("Add a movement");
    while !there(&window, "Add Nod") {
        window.run(1);
    }
    let whole = window.harness.state().settled();
    assert!(!whole, "they were all measured at once");
    window.picture("ready-early");
    let cards = ["See Walk", "Add Nod", "Add Wave", "Add Angry", "Add Dizzy"];
    let places = |w: &Window| cards.map(|name| w.harness.get_by_label(name).rect());
    let early = places(&window);
    window.settle();
    assert_eq!(early, places(&window));
    window.picture("ready-late");
    // And once more, pressed at first sight.
    window.key(Key::Escape);
    window.press("Add a movement");
    window.press("Add Angry");
    window.settle();
    assert!(files(&window)[0].contains("[clip.angry]"));
    drop(window);
    own::remove(&folder).unwrap();
}

#[test]
fn the_choices_go_when_a_key_is_changed_by_hand() {
    let folder = copy_of("_mascot", "ready-hand");
    let mut window = Window::open(Some(folder.clone()));
    open_wall(&mut window);
    window.press("Add Cheer");
    window.settle();
    assert!(there(&window, "Quick"));
    window.press("Save");
    window.settle();
    let file = folder.join("character.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    let at = text.rfind("[clip.cheer]").unwrap();
    let (head, own) = text.split_at(at);
    let changed = own.replacen("length = 1.9", "length = 2.4", 1);
    assert_ne!(own, changed);
    std::fs::write(&file, format!("{head}{changed}")).unwrap();
    window.until(|app| app.document().unwrap().text.contains("length = 2.4"));
    assert!(!there(&window, "Quick"));
    gone(&folder);
}

#[test]
fn a_character_of_a_game_sees_what_it_has() {
    let folder = copy_of("kirana", "ready-game");
    let mut window = Window::open(Some(folder.clone()));
    open_wall(&mut window);
    window.picture("ready-game");
    for name in [
        "Walk",
        "Run",
        "Jump",
        "Strike",
        "Get hurt",
        "Fall and get up",
    ] {
        assert!(there(&window, &format!("See {name}")), "{name}");
    }
    let before = files(&window);
    window.press("See Run");
    window.settle();
    assert_eq!(window.playing().0, "run");
    assert_eq!(files(&window), before);
    gone(&folder);
}

#[test]
fn a_drawing_moves_with_one_press() {
    let folder = leaf("drawing");
    let mut window = Window::open(Some(folder.clone()));
    window.picture("ready-drawing-before");
    open_wall(&mut window);
    window.picture("ready-drawing");
    assert!(there(&window, "Show me the arm") && there(&window, "Point, needs an arm"));
    // It would need a head as well, so an arm is not promised to be enough.
    assert!(!there(&window, "Think, needs an arm"));
    window.press("Add Wobble");
    window.settle();
    assert_eq!(window.playing().0, "wobble");
    let [text, _] = files(&window);
    assert!(
        text.contains("body = [\"root\"") && text.contains("[clip.wobble]"),
        "{text}"
    );
    window.picture("ready-drawing-moves");
    undo(&mut window);
    assert_eq!(files(&window), ["".to_string(), LEAF.to_string()]);
    // And what is saved is a character.
    window.command(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    window.press("Save");
    window.settle();
    assert!(
        bonekit_core::compile_folder(&folder)
            .unwrap()
            .hints
            .is_empty()
    );
    gone(&folder);
}

#[test]
fn an_arm_is_shown_with_one_press() {
    let folder = leaf("arm");
    let mut window = Window::open(Some(folder.clone()));
    open_wall(&mut window);
    window.press("Show me the arm");
    window.run(2);
    let arms = ["near", "far"].map(|n| window.harness.get_by_label(n).rect());
    // The hand, away from the body.
    click(&mut window, arms[0].right_bottom() - vec2(20.0, 20.0));
    window.picture("ready-arm");
    assert!(there(&window, "Done"));
    click(&mut window, arms[1].left_bottom() + vec2(20.0, -20.0));
    window.press("Done");
    window.settle();
    window.picture("ready-arms");
    let [text, drawing] = files(&window);
    let line = |name: &str| {
        text.lines()
            .find(|l| l.starts_with(name))
            .unwrap_or_default()
    };
    for (bone, part, side) in [
        ("arm_l", "\"far\"", 90..115),
        ("arm_r", "\"near\"", 285..310),
    ] {
        assert_eq!(line(part), format!("{part} = {{ bone = \"{bone}\" }}"));
        let at = line(bone).split('[').nth(2).unwrap_or_default();
        let x: i32 = at.split(',').next().unwrap_or_default().parse().unwrap();
        assert!(side.contains(&x), "{bone} turns at {x}: {text}");
    }
    // Everything else is as it was drawn, in one part in front of the arms.
    assert!(
        text.ends_with("\"drawn\" = { bone = \"body\" }\n"),
        "{text}"
    );
    assert_eq!(
        drawing.matches("<path").count(),
        LEAF.matches("<path").count()
    );
    window.press("Add Point");
    window.settle();
    assert_eq!(window.playing().0, "point");
    window.picture("ready-points");
    undo(&mut window);
    undo(&mut window);
    assert_eq!(files(&window), ["".to_string(), LEAF.to_string()]);
    gone(&folder);
}

/// Where a place of the leaf is while something is shown on it.
fn on_leaf(window: &Window, asks: &str, [x, y]: [f32; 2]) -> Pos2 {
    let sheet = window.harness.get_by_label(asks).rect();
    let scale = (sheet.width() * 0.88 / 320.0).min(sheet.height() * 0.88 / 380.0);
    sheet.center() + vec2(x - 200.0, y - 220.0) * scale
}

const EYES: &str = "The drawing. Press the eyes";
const MOUTH: &str = "The drawing. Press the mouth";

#[test]
fn a_face_is_shown_once_and_laughs() {
    let folder = leaf("face");
    let mut window = Window::open(Some(folder.clone()));
    open_wall(&mut window);
    window.picture("ready-face-asks");
    for name in ["Angry", "Laugh", "Sneeze", "Dizzy"] {
        assert!(there(&window, &format!("{name}, needs a face")), "{name}");
    }
    window.press("Show me the face");
    window.run(2);
    // The body is no eye.
    let body = on_leaf(&window, EYES, [200.0, 340.0]);
    click(&mut window, body);
    assert!(!there(&window, "There is only one"));
    let one = on_leaf(&window, EYES, [176.0, 202.0]);
    click(&mut window, one);
    assert!(there(&window, "There is only one"));
    let other = on_leaf(&window, EYES, [224.0, 202.0]);
    click(&mut window, other);
    // Beside the thin line counts as well.
    let mouth = on_leaf(&window, MOUTH, [200.0, 240.0]);
    window.harness.hover_at(mouth);
    window.run(2);
    click(&mut window, mouth);
    window.picture("ready-face");
    window.press("Done");
    window.settle();
    window.picture("ready-face-known");
    let shown = files(&window);
    for part in ["eye_l", "eye_r", "mouth"] {
        let line = format!("\"{part}\" = {{ bone = \"body\" }}");
        assert!(shown[0].contains(&line), "{}", shown[0]);
    }
    assert!(!there(&window, "Show me the face"));
    window.press("Add Laugh");
    window.settle();
    assert_eq!(window.playing().0, "laugh");
    let laughs = files(&window);
    assert!(laughs[0].contains("\"mouth.show\" = [[0.0, 1]"));
    window.picture("ready-laughs");
    // It is asked once, and each press is one step.
    open_wall(&mut window);
    window.press("Add Angry");
    window.settle();
    assert_eq!(window.playing().0, "angry");
    undo(&mut window);
    assert_eq!(files(&window), laughs);
    undo(&mut window);
    assert_eq!(files(&window), shown);
    undo(&mut window);
    assert_eq!(files(&window), ["".to_string(), LEAF.to_string()]);
    gone(&folder);
}

#[test]
fn a_face_without_a_mouth_is_told_where_one_belongs() {
    let folder = leaf("place");
    let bare = LEAF.replace("<path d=\"M186 220Q200 232 214 220\"", "<path d=\"M0 0\"");
    std::fs::write(folder.join("drawing.svg"), &bare).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    open_wall(&mut window);
    window.press("Show me the face");
    window.run(2);
    let eye = on_leaf(&window, EYES, [176.0, 202.0]);
    click(&mut window, eye);
    window.press("There is only one");
    window.run(2);
    let place = on_leaf(&window, MOUTH, [200.0, 232.0]);
    click(&mut window, place);
    window.picture("ready-face-place");
    window.press("Done");
    window.settle();
    let [text, _] = files(&window);
    assert!(text.contains("\nmouth = [\"body\", [200, 23"), "{text}");
    window.press("Add Sneeze");
    window.settle();
    assert_eq!(window.playing().0, "sneeze");
    gone(&folder);
}

/// Without the mouse, and without a mouth.
#[test]
fn a_face_is_shown_with_the_keyboard() {
    let folder = leaf("keys");
    let file = folder.join("drawing.svg");
    let bare = LEAF.lines().filter(|l| !l.contains("Q200 232"));
    std::fs::write(&file, bare.collect::<Vec<_>>().join("\n")).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    open_wall(&mut window);
    window.press("Show me the face");
    window.run(2);
    for (n, want) in ["circle", "circle", "It has no mouth", "Done"]
        .iter()
        .enumerate()
    {
        let has_it = |w: &Window| {
            let mut all = w.harness.query_all_by(|n| n.is_focused());
            all.any(|n| n.accesskit_node().label().as_deref() == Some(want))
        };
        let mut tabs = 0;
        while !has_it(&window) {
            window.key(Key::Tab);
            tabs += 1;
            assert!(tabs < 60, "the keyboard never comes to {want}");
        }
        assert!(n != 1 || tabs < 4, "it begins anew after the first eye");
        window.key(Key::Enter);
        window.run(1);
        window.picture(&format!("ready-keys-{n}"));
    }
    window.settle();
    assert!(files(&window)[0].contains("mouth = ["));
    drop(window);
    gone(&folder);
}

#[test]
fn what_has_no_face_gets_dizzy_all_the_same() {
    let folder = leaf("faceless");
    let mut window = Window::open(Some(folder.clone()));
    open_wall(&mut window);
    window.press("Show me the face");
    window.run(2);
    window.press("It has no face");
    window.settle();
    window.picture("ready-faceless");
    // The way back to showing one stays.
    assert!(there(&window, "Angry, needs a face") && there(&window, "Show me the face"));
    window.press("Add Dizzy");
    window.settle();
    assert_eq!(window.playing().0, "dizzy");
    undo(&mut window);
    assert_eq!(files(&window), ["".to_string(), LEAF.to_string()]);
    gone(&folder);
}

/// The wall takes a moment to try everything on a character that has changed.
#[test]
fn a_press_on_an_older_wall_takes_nothing_away() {
    let folder = copy_of("kirana", "ready-older");
    let mut window = Window::open(Some(folder.clone()));
    open_wall(&mut window);
    let file = folder.join("character.toml");
    let changed = format!("# from elsewhere\n{}", files(&window)[0]);
    std::fs::write(&file, &changed).unwrap();
    window.until(|app| app.document().unwrap().text == changed);
    window.press("Add Nod");
    window.settle();
    window.until(|app| app.document().unwrap().text != changed);
    window.settle();
    let [text, _] = files(&window);
    assert!(text.starts_with(changed.trim_end()) && text.contains("[clip.nod]"));
    assert_eq!(window.playing().0, "nod");
    undo(&mut window);
    assert_eq!(files(&window)[0], changed);
    gone(&folder);
}

/// Another program puts a shape behind the others while the arm is being shown.
#[test]
fn an_arm_is_never_taken_for_another_shape() {
    let folder = leaf("changed");
    let mut window = Window::open(Some(folder.clone()));
    open_wall(&mut window);
    window.press("Show me the arm");
    window.run(2);
    let press = |window: &mut Window| {
        let near = window.harness.get_by_label("near").rect();
        click(window, near.right_bottom() - vec2(20.0, 20.0));
    };
    press(&mut window);
    assert!(there(&window, "Done"));
    let new = "<circle id=\"sun\" cx=\"40\" cy=\"60\" r=\"12\"/>\n<path id=\"far\"";
    let changed = LEAF.replace("<path id=\"far\"", new);
    std::fs::write(folder.join("drawing.svg"), &changed).unwrap();
    window.until(|app| app.document().unwrap().drawing == changed);
    window.run(2);
    assert!(!there(&window, "Done"));
    let mut says = window
        .harness
        .query_all_by_label_contains("The drawing has changed");
    assert!(says.next().is_some());
    drop(says);
    press(&mut window);
    window.press("Done");
    window.settle();
    let [text, _] = files(&window);
    assert!(text.contains("\"near\" = { bone = \"arm_r\" }"), "{text}");
    gone(&folder);
}

/// Back past a save, and the files are again what they were, to the byte.
#[test]
fn undo_goes_back_past_a_save() {
    let folder = leaf("saved");
    let mut window = Window::open(Some(folder.clone()));
    open_wall(&mut window);
    window.press("Add Wobble");
    window.settle();
    window.press("Save");
    window.settle();
    let data = folder.join("character.toml");
    assert!(data.is_file());
    undo(&mut window);
    window.settle();
    assert!(window.harness.state().document().unwrap().unsaved());
    window.press("Save");
    window.settle();
    assert!(!data.exists(), "it had none before");
    let drawing = std::fs::read_to_string(folder.join("drawing.svg")).unwrap();
    assert_eq!(drawing, LEAF);
    gone(&folder);
}

#[test]
fn the_body_is_no_arm_and_the_way_back_changes_nothing() {
    let folder = leaf("back");
    let mut window = Window::open(Some(folder.clone()));
    open_wall(&mut window);
    window.press("Show me the arm");
    window.run(2);
    let far = window.harness.get_by_label("far").rect();
    click(&mut window, far.right_top() + vec2(40.0, 0.0));
    assert!(!there(&window, "Done"));
    window.press("Go back");
    window.settle();
    assert!(there(&window, "Add Wave"));
    window.key(Key::Escape);
    window.settle();
    assert!(!there(&window, "Add Wave"));
    assert_eq!(files(&window), ["".to_string(), LEAF.to_string()]);
    gone(&folder);
}

#[test]
fn the_keyboard_reaches_every_card() {
    let folder = copy_of("_mascot", "ready-keys");
    let mut window = Window::sized(Some(folder.clone()), bonekit_editor::LEAST, 1.0);
    open_wall(&mut window);
    window.picture("ready-least");
    window.harness.get_by_label("Add Wave").focus();
    window.run(2);
    for name in ["Nod", "Shake the head", "Point", "Cheer"] {
        window.key(Key::Tab);
        let label = format!("Add {name}");
        let card = window.harness.get_by_label(&label);
        assert!(card.accesskit_node().is_focused(), "{name}");
    }
    window.key(Key::Enter);
    window.settle();
    assert_eq!(window.playing().0, "cheer_2");
    gone(&folder);
}

/// Somebody who has the editor and nothing else: from the first window to a figure of their own that waves.
#[test]
fn what_was_drawn_a_moment_ago_waves() {
    let home = own_folder("ready-first").join("nothing-yet");
    std::fs::create_dir_all(&home).unwrap();
    let mut window = Window::open(Some(home.clone()));
    window.press("Start drawing");
    window.settle();
    let mut draw = |key: Key, from: Pos2, by| {
        window.key(key);
        window.pull(from, by);
        window.release(from + by);
        window.run(2);
        window.key(Key::Escape);
    };
    draw(Key::O, pos2(620.0, 300.0), vec2(200.0, 260.0));
    draw(Key::R, pos2(800.0, 420.0), vec2(120.0, 28.0));
    window.settle();
    window.picture("ready-first-drawn");
    open_wall(&mut window);
    window.press("Show me the arm");
    window.run(2);
    // Its layer has the same name, in the column at the left.
    let mut all = window.harness.query_all_by_label("rectangle-1");
    let arm = all.find(|n| n.rect().left() > 260.0).unwrap().rect();
    drop(all);
    click(&mut window, arm.center());
    window.press("Done");
    window.settle();
    window.press("Add Wave");
    window.settle();
    window.picture("ready-first-waves");
    assert_eq!(window.playing().0, "wave");
    assert!(files(&window)[0].contains("arm_r = "));
    let path = window.harness.state().document().unwrap().path.clone();
    assert!(path.starts_with(settings()), "{path:?}");
    drop(window);
    own::remove(path).unwrap();
    gone(&home);
}

#[test]
fn with_less_motion_only_the_card_under_the_pointer_plays() {
    let folder = copy_of("_mascot", "ready-calm");
    let mut window = {
        let _alone = settings_alone();
        std::fs::create_dir_all(settings()).unwrap();
        std::fs::write(settings().join("welcome.txt"), "shown").unwrap();
        std::fs::write(settings().join("version.txt"), env!("CARGO_PKG_VERSION")).unwrap();
        std::fs::write(settings().join("motion.txt"), "less").unwrap();
        let window = Window::started(Some(folder.clone()), vec2(1440.0, 900.0), 1.0);
        std::fs::remove_file(settings().join("motion.txt")).unwrap();
        window
    };
    open_wall(&mut window);
    let looks = |window: &mut Window, name: &str| {
        let r = window.harness.get_by_label(name).rect().shrink(4.0);
        let all = window.harness.render().unwrap();
        let part = |x: u32, y: u32| all.get_pixel(r.left() as u32 + x, r.top() as u32 + y).0;
        let wide = r.width() as u32;
        let all = (0..wide * r.height() as u32).map(|n| part(n % wide, n / wide));
        all.collect::<Vec<_>>()
    };
    let cards = ["Add Wave", "Add Cheer"];
    let pointed = window.harness.get_by_label(cards[0]).rect().center();
    window.harness.hover_at(pointed);
    window.run(3);
    let before = cards.map(|c| looks(&mut window, c));
    window.run(12);
    let after = cards.map(|c| looks(&mut window, c));
    assert!(before[0] != after[0] && before[1] == after[1]);
    gone(&folder);
}
