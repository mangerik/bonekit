//! Uses the real program without a screen, the way a person does, and keeps pictures of it in target/pictures/.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bonekit_editor::App;
use eframe::egui::accesskit::Toggled;
use eframe::egui::{Event, Key, Modifiers, OutputCommand, Pos2, Rect, Vec2, pos2, vec2};
use eframe::{egui_wgpu, wgpu};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

struct Window {
    harness: Harness<'static, App>,
    device: wgpu::Device,
}

impl Window {
    fn open(path: Option<PathBuf>) -> Window {
        Window::sized(path, vec2(1440.0, 900.0), 1.0)
    }

    fn sized(path: Option<PathBuf>, size: Vec2, zoom: f32) -> Window {
        let setup = egui_kittest::wgpu::default_wgpu_setup();
        let options = egui_wgpu::RendererOptions::PREDICTABLE;
        let state = egui_kittest::wgpu::create_render_state(setup, options);
        let device = state.device.clone();
        let painter = egui_kittest::wgpu::WgpuTestRenderer::from_render_state(state);
        let mut harness = Harness::builder()
            .with_size(size)
            .with_pixels_per_point(zoom)
            .with_step_dt(1.0 / 60.0)
            .renderer(painter)
            .build_eframe(|cc| App::new(cc, path).unwrap());
        harness.step();
        let mut window = Window { harness, device };
        window.settle();
        window
    }

    /// A screen sets the pace of a window. Here nothing does, and a computer without a graphics card would fall behind
    /// by hundreds of pictures.
    fn run(&mut self, frames: usize) {
        for _ in 0..frames {
            self.harness.step();
            let wait = wgpu::PollType::wait_indefinitely();
            self.device.poll(wait).expect("the pictures get painted");
        }
    }

    /// Runs until the character is compiled and all pictures are painted.
    fn settle(&mut self) {
        let start = Instant::now();
        loop {
            self.run(1);
            if self.harness.state().settled() {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(60), "it never ends");
            std::thread::sleep(Duration::from_millis(5));
        }
        self.run(1);
    }

    fn press(&mut self, name: &str) {
        self.harness.get_by_label(name).scroll_to_me();
        self.run(20);
        self.harness.get_by_label(name).click();
        self.run(3);
    }

    fn key(&mut self, key: Key) {
        self.harness.key_press(key);
        self.run(3);
    }

    fn command(&mut self, modifiers: Modifiers, key: Key) {
        self.harness.key_press_modifiers(modifiers, key);
        self.settle();
    }

    /// Where a point of character.toml is.
    fn spot(&self, joint: &str) -> Pos2 {
        let window = Rect::from_min_size(pos2(0.0, 0.0), vec2(1440.0, 900.0));
        let spot = self.harness.state().spot(joint, window);
        spot.unwrap_or_else(|| panic!("no point {joint}"))
    }

    /// Where a limb can be taken.
    fn limb(&self, name: &str) -> Pos2 {
        let window = Rect::from_min_size(pos2(0.0, 0.0), vec2(1440.0, 900.0));
        let spot = self.harness.state().limb(name, window);
        spot.unwrap_or_else(|| panic!("no limb {name}"))
    }

    /// Takes something with the pointer and moves it, in steps as a hand does, without letting go.
    fn pull(&mut self, from: Pos2, by: Vec2) {
        self.harness.hover_at(from);
        self.run(1);
        self.harness.drag_at(from);
        self.run(1);
        for i in 1..=8 {
            self.harness.hover_at(from + by * i as f32 / 8.0);
            self.run(1);
        }
    }

    fn release(&mut self, at: Pos2) {
        self.harness.drop_at(at);
        self.settle();
    }

    /// What the last frame put on the clipboard.
    fn copied(&self) -> Option<String> {
        let commands = &self.harness.output().platform_output.commands;
        commands.iter().find_map(|c| match c {
            OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
    }

    /// Presses the keys for it and gives the line.
    fn for_agent(&mut self) -> String {
        // Only the press, because letting go is a frame of its own, with an empty clipboard.
        self.harness.event(Event::Key {
            key: Key::C,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND | Modifiers::SHIFT,
        });
        self.run(1);
        self.copied().expect("the line is on the clipboard")
    }

    /// Runs until something is so, because files are looked at only now and then.
    #[track_caller]
    fn until(&mut self, done: impl Fn(&App) -> bool) {
        let start = Instant::now();
        while !done(self.harness.state()) {
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "it was not noticed"
            );
            std::thread::sleep(Duration::from_millis(20));
            self.run(1);
        }
        self.settle();
    }

    fn text(&self) -> String {
        self.harness.state().document().unwrap().text.clone()
    }

    fn playing(&self) -> (String, f64) {
        let (name, second) = self.harness.state().playing().unwrap();
        (name.to_string(), second)
    }

    fn picture(&mut self, name: &str) {
        let folder = root().join("editor/target/pictures");
        std::fs::create_dir_all(&folder).unwrap();
        let picture = self.harness.render().unwrap();
        picture.save(folder.join(format!("{name}.png"))).unwrap();
    }
}

/// A folder of its own for a test that changes files.
fn copy_of(id: &str, test: &str) -> PathBuf {
    let folder = format!("bonekit-editor-{}-{test}", std::process::id());
    let folder = std::env::temp_dir().join(folder).join(id);
    std::fs::create_dir_all(&folder).unwrap();
    for file in ["character.toml", "drawing.svg"] {
        let from = root().join("characters").join(id).join(file);
        std::fs::copy(from, folder.join(file)).unwrap();
    }
    folder
}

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
    window.pull(elbow, vec2(-12.0, 9.0) * scale);
    window.run(20);
    window.picture("joints-drag");
    window.release(elbow + vec2(-12.0, 9.0) * scale);
    assert_eq!(
        new_lines(&text, &window.text()),
        [r#"an_l = ["an_u", [378, 487]]"#]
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
        [r#"an_l = ["an_u", [379, 477]]"#]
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
    window.key(Key::Num2);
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
    window.key(Key::Num3);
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
fn moves_keys_in_the_earth() {
    let folder = copy_of("kirana", "time");
    let text = std::fs::read_to_string(folder.join("character.toml")).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    window.press("Pose");
    window.press("attack");
    window.run(3);
    window.picture("timeline-clip");
    // The ruler goes from 0 to the length of 0.62 seconds, between the names and the margin.
    let x = |second: f64| 489.0 + (1089.0 - 489.0) * (second / 0.62) as f32;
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
    window.pull(hits.center(), vec2(19.0, 0.0));
    window.release(hits.center() + vec2(19.0, 0.0));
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
    window.pull(end, vec2(-116.0, 0.0));
    window.picture("timeline-stretch");
    window.release(end - vec2(116.0, 0.0));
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
    window.press("Sky and grass");
    window.run(3);
    window.picture("look-sky");
    window.press("Sky and grass");
    window.press("Pose");
    window.run(3);
    window.picture("look-small-pose");
}

#[test]
fn takes_a_bone_from_the_tree() {
    let mut window = Window::open(Some(root().join("characters/kirana")));
    // Hair is closed, and opens with the arrow in front of it.
    assert!(window.harness.query_by_label("bone pt3").is_none());
    window.press("Open pt1");
    window.press("Open pt2");
    window.press("bone pt3");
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
    assert!(window.for_agent().starts_with("kirana, an_l at [390, 478]"));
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
    let at = number(&window, "Place across");
    window.pull(at, vec2(10.0, 0.0));
    window.release(at + vec2(10.0, 0.0));
    assert_eq!(
        added(&text, &window.text()),
        [r#"an_u = ["chest", [400, 420]]"#]
    );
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
    let x = |second: f64| 489.0 + (1089.0 - 489.0) * (second / 0.62) as f32;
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
    window.press("Body");
    window.press("Bones");
    window.picture("boxes");
    // Off again, and a clip without a hit has no switch for it.
    window.press("Hit box");
    window.press("Body");
    window.press("walk");
    window.run(2);
    assert!(window.harness.query_by_label("Hit box").is_none());
    window.press("Fold the list");
    window.press("Shown on the stage");
    window.press("Larger");
    window.press("All of it");
    window.picture("boxes-off");
}

/// For docs/media/, which takes them as .webp files, and large ones to hold beside a design.
#[test]
#[ignore = "only paints"]
fn paints_the_pictures_of_the_documents() {
    let kirana = root().join("characters/kirana");
    let open = |folder: &Path| Window::sized(Some(folder.into()), vec2(1440.0, 900.0), 1.5);
    // Only characters that everybody may show.
    let game = std::env::temp_dir().join("bonekit-pictures/my-game/characters");
    for id in ["kirana", "oren", "gupala", "jalak", "naga"] {
        std::fs::create_dir_all(game.join(id)).unwrap();
        for file in ["character.toml", "drawing.svg"] {
            let from = root().join("characters").join(id).join(file);
            std::fs::copy(from, game.join(id).join(file)).unwrap();
        }
    }
    let mut window = open(&game.join("kirana"));
    window.press("All characters");
    window.settle();
    window.picture("doc-editor-start");
    let mut window = open(&kirana);
    window.press("walk");
    window.run(30);
    window.picture("doc-editor");
    window.press("Joints");
    let elbow = window.spot("an_l");
    window.pull(elbow, vec2(-12.0, 9.0));
    window.run(20);
    window.picture("doc-editor-joints");
    let mut window = open(&kirana);
    window.press("Pose");
    window.press("attack");
    window.press("an_u");
    window.harness.state_mut().seek(0.25);
    window.run(2);
    let arm = window.limb("an_u");
    window.pull(arm, vec2(6.0, -14.0));
    window.run(8);
    window.picture("doc-editor-pose");
    let mut window = open(&kirana);
    window.press("Pose");
    window.press("attack");
    window.press("chest");
    window.harness.state_mut().seek(0.22);
    window.run(3);
    window.press("starts slowly");
    window.picture("doc-editor-timeline");
    let mut window = open(&kirana);
    window.press("Pose");
    window.press("attack");
    window.press("an_u");
    window.harness.state_mut().seek(0.25);
    window.press("Curves");
    window.run(3);
    window.picture("doc-editor-curves");
    let folder = copy_of("kirana", "pictures");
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
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();

    let mut window = Window::sized(Some(game.clone()), vec2(1600.0, 1000.0), 2.0);
    window.picture("large-start");
    let mut window = Window::sized(Some(kirana), vec2(1600.0, 1000.0), 2.0);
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
    std::fs::remove_dir_all(game.parent().unwrap().parent().unwrap()).unwrap();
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
    // Back, but not over a change that is not saved.
    window.press("Joints");
    window.press("head");
    window.key(Key::ArrowUp);
    window.press("All characters");
    window.press("Go back");
    assert!(window.harness.state().document().is_some());
    window.press("All characters");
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
    window.harness.get_by_label("Copy for the agent").click();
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
