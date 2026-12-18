//! Uses the real program without a screen, the way a person does, and keeps pictures of it in target/pictures/.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bonekit_editor::App;
use eframe::egui::{Key, vec2};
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
