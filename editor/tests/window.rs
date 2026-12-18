//! Uses the real program without a screen, the way a person does, and keeps pictures of it in target/pictures/.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bonekit_editor::App;
use eframe::egui::{Key, Modifiers, Pos2, Rect, Vec2, pos2, vec2};
use eframe::{egui_wgpu, wgpu};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

struct Window {
    harness: Harness<'static, App>,
    device: wgpu::Device,
}

impl Window {
    fn open(path: Option<PathBuf>) -> Window {
        let setup = egui_kittest::wgpu::default_wgpu_setup();
        let options = egui_wgpu::RendererOptions::PREDICTABLE;
        let state = egui_kittest::wgpu::create_render_state(setup, options);
        let device = state.device.clone();
        let painter = egui_kittest::wgpu::WgpuTestRenderer::from_render_state(state);
        let mut harness = Harness::builder()
            .with_size(vec2(1440.0, 900.0))
            .with_pixels_per_point(1.0)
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
