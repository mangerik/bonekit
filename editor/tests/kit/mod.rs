//! The window without a screen, used the way a person uses it.
#![allow(dead_code, reason = "each test program uses its part of it")]

pub mod camera;
pub mod close;
pub mod joints;
#[path = "../../../tests/own.rs"]
pub mod own;

use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock, RwLockWriteGuard};
use std::time::{Duration, Instant};

use bonekit_editor::App;
use eframe::egui::{Event, Key, Modifiers, OutputCommand, Pos2, Rect, Vec2, pos2, vec2};
use eframe::{egui_wgpu, wgpu};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// All tests of a program share their settings, and each window reads them when it opens.
static SETTINGS: RwLock<()> = RwLock::new(());

/// Never those of the person who runs the tests, which `cargo` leaves in place if they have named a folder: the tests
/// write there, and take away.
pub fn settings() -> PathBuf {
    let folder = PathBuf::from(std::env::var_os("BONEKIT_EDITOR_SETTINGS").unwrap());
    own::settings(&folder);
    folder
}

/// While a test holds this no window opens, so none begins with what that test has switched off.
pub fn settings_alone() -> RwLockWriteGuard<'static, ()> {
    SETTINGS.write().unwrap_or_else(PoisonError::into_inner)
}

pub struct Window {
    pub harness: Harness<'static, App>,
    device: wgpu::Device,
    pub state: egui_wgpu::RenderState,
}

impl Window {
    pub fn open(path: Option<PathBuf>) -> Window {
        Window::sized(path, vec2(1440.0, 900.0), zoom().unwrap_or(1.0))
    }

    pub fn sized(path: Option<PathBuf>, size: Vec2, zoom: f32) -> Window {
        let reads = SETTINGS.read().unwrap_or_else(PoisonError::into_inner);
        // The welcome has tests of its own.
        std::fs::create_dir_all(settings()).unwrap();
        std::fs::write(settings().join("welcome.txt"), "shown").unwrap();
        // And so has what is new.
        std::fs::write(settings().join("version.txt"), env!("CARGO_PKG_VERSION")).unwrap();
        let window = Window::build(path, size, zoom);
        drop(reads);
        window.settled()
    }

    /// With the settings as they are, so that it may be the first start.
    pub fn started(path: Option<PathBuf>, size: Vec2, zoom: f32) -> Window {
        Window::build(path, size, zoom).settled()
    }

    fn settled(mut self) -> Window {
        self.harness.step();
        self.settle();
        self
    }

    fn build(path: Option<PathBuf>, size: Vec2, zoom: f32) -> Window {
        let mut setup = egui_kittest::wgpu::default_wgpu_setup();
        // The stage is painted into a picture of its own, which is wider than 8192 pixels when one is that close.
        if let egui_wgpu::WgpuSetup::CreateNew(new) = &mut setup {
            new.device_descriptor = std::sync::Arc::new(|_| wgpu::DeviceDescriptor {
                required_limits: wgpu::Limits {
                    max_texture_dimension_2d: 16384,
                    ..Default::default()
                },
                ..Default::default()
            });
        }
        let options = egui_wgpu::RendererOptions::PREDICTABLE;
        let state = egui_kittest::wgpu::create_render_state(setup, options);
        let (device, kept) = (state.device.clone(), state.clone());
        let painter = egui_kittest::wgpu::WgpuTestRenderer::from_render_state(state);
        let harness = Harness::builder()
            .with_size(size)
            .with_pixels_per_point(zoom)
            .with_step_dt(1.0 / 60.0)
            .renderer(painter)
            .build_eframe(|cc| App::new(cc, path).unwrap());
        Window {
            harness,
            device,
            state: kept,
        }
    }

    /// Lets the fonts of this system fill gaps, as a real window does. Where it has none, a box stands there.
    pub fn with_system_fonts(&mut self) {
        let fonts = egui_system_font_provider::SystemFontProvider::new();
        self.harness
            .ctx
            .add_font_provider(std::sync::Arc::new(fonts));
        self.without_fonts();
    }

    /// Letters that no font has are boxes, as in a real window. Elsewhere the tests fail on them.
    pub fn without_fonts(&mut self) {
        let boxes = eframe::egui::MissingGlyphPolicy::Tofu;
        self.harness.ctx.set_missing_glyph_policy(boxes);
        self.run(2);
    }

    /// A screen sets the pace of a window. Here nothing does, and a computer without a graphics card would fall behind
    /// by hundreds of pictures.
    pub fn run(&mut self, frames: usize) {
        for _ in 0..frames {
            self.harness.step();
            let wait = wgpu::PollType::wait_indefinitely();
            self.device.poll(wait).expect("the pictures get painted");
        }
    }

    /// Runs until the character is compiled and all pictures are painted.
    pub fn settle(&mut self) {
        let start = Instant::now();
        loop {
            self.run(1);
            if self.harness.state().settled() {
                break;
            }
            // Long, because Windows is slow to paint without a graphics card.
            assert!(start.elapsed() < Duration::from_secs(240), "it never ends");
            std::thread::sleep(Duration::from_millis(5));
        }
        self.run(1);
    }

    pub fn press(&mut self, name: &str) {
        self.harness.get_by_label(name).scroll_to_me();
        self.run(20);
        self.harness.get_by_label(name).click();
        self.run(3);
    }

    pub fn key(&mut self, key: Key) {
        self.harness.key_press(key);
        self.run(3);
    }

    pub fn command(&mut self, modifiers: Modifiers, key: Key) {
        self.harness.key_press_modifiers(modifiers, key);
        self.settle();
    }

    /// Where a point of character.toml is.
    pub fn spot(&self, joint: &str) -> Pos2 {
        let window = Rect::from_min_size(pos2(0.0, 0.0), vec2(1440.0, 900.0));
        let spot = self.harness.state().spot(joint, window);
        spot.unwrap_or_else(|| panic!("no point {joint}"))
    }

    /// Where a limb can be taken.
    pub fn limb(&self, name: &str) -> Pos2 {
        let window = Rect::from_min_size(pos2(0.0, 0.0), vec2(1440.0, 900.0));
        let spot = self.harness.state().limb(name, window);
        spot.unwrap_or_else(|| panic!("no limb {name}"))
    }

    /// Takes something with the pointer and moves it, in steps as a hand does, without letting go.
    pub fn pull(&mut self, from: Pos2, by: Vec2) {
        self.harness.hover_at(from);
        self.run(1);
        self.harness.drag_at(from);
        self.run(1);
        for i in 1..=8 {
            self.harness.hover_at(from + by * i as f32 / 8.0);
            self.run(1);
        }
    }

    pub fn release(&mut self, at: Pos2) {
        self.harness.drop_at(at);
        self.settle();
    }

    /// What the last frame put on the clipboard.
    pub fn copied(&self) -> Option<String> {
        let commands = &self.harness.output().platform_output.commands;
        commands.iter().find_map(|c| match c {
            OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
    }

    /// Presses the keys for it and gives the line.
    pub fn for_agent(&mut self) -> String {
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
    pub fn until(&mut self, done: impl Fn(&App) -> bool) {
        let start = Instant::now();
        while !done(self.harness.state()) {
            assert!(
                start.elapsed() < Duration::from_secs(60),
                "it was not noticed"
            );
            std::thread::sleep(Duration::from_millis(20));
            self.run(1);
        }
        self.settle();
    }

    pub fn text(&self) -> String {
        self.harness.state().document().unwrap().text.clone()
    }

    pub fn playing(&self) -> (String, f64) {
        let (name, second) = self.harness.state().playing().unwrap();
        (name.to_string(), second)
    }

    /// For docs/media/, which takes it as a .webp file. Only when it is asked for, see [`zoom`].
    pub fn document(&mut self, name: &str) {
        if zoom().is_some() {
            self.picture(&format!("doc-{name}"));
        }
    }

    pub fn picture(&mut self, name: &str) {
        let folder = root().join("editor/target/pictures");
        std::fs::create_dir_all(&folder).unwrap();
        if name.starts_with("doc-") {
            // No gap where a window on a Mac has its buttons, which nobody paints here.
            let views = &mut self.harness.input_mut().viewports;
            views.entry(Default::default()).or_default().fullscreen = Some(true);
            self.run(1);
        }
        let picture = self.harness.render().unwrap();
        picture.save(folder.join(format!("{name}.png"))).unwrap();
    }
}

/// BONEKIT_PICTURE_ZOOM=1.5 makes the windows of the tests as sharp as the pictures in docs/media/.
fn zoom() -> Option<f32> {
    std::env::var("BONEKIT_PICTURE_ZOOM").ok()?.parse().ok()
}

/// A folder that no other run of the tests uses at the same time.
pub fn own_folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("bonekit-{name}-{}", std::process::id()))
}

/// A folder of its own for a test that changes files.
pub fn copy_of(id: &str, test: &str) -> PathBuf {
    let folder = format!("bonekit-editor-{}-{test}", std::process::id());
    let folder = std::env::temp_dir().join(folder).join(id);
    std::fs::create_dir_all(&folder).unwrap();
    for file in ["character.toml", "drawing.svg"] {
        let from = root().join("characters").join(id).join(file);
        std::fs::copy(from, folder.join(file)).unwrap();
    }
    folder
}

/// The stand-in, which `cargo test` builds beside the tests.
pub fn stand_in() -> PathBuf {
    let own = std::env::current_exe().unwrap();
    let name = format!("stand_in{}", std::env::consts::EXE_SUFFIX);
    let mut files = own.ancestors().map(|a| a.join("examples").join(&name));
    let file = files.find(|f| f.is_file());
    file.expect("cargo build --examples makes the stand-in")
}

/// A folder with programs of these names, all of them the stand-in.
pub fn programs(folder: &Path, names: &[&str]) -> Vec<PathBuf> {
    let place = folder.parent().unwrap().join("programs");
    std::fs::create_dir_all(&place).unwrap();
    for name in names {
        let program = place.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        // Linux does not write over one that still runs, from a window that was just closed.
        if !program.exists() {
            std::fs::copy(stand_in(), program).unwrap();
        }
    }
    vec![place]
}

/// Files as a person drops them on the window.
pub fn drop_files(window: &mut Window, files: &[&Path]) {
    #[derive(Debug)]
    struct Dropped(std::path::PathBuf);
    impl eframe::egui::DroppedFile for Dropped {
        fn path(&self) -> &Path {
            &self.0
        }
        fn bytes(&self) -> Result<Vec<u8>, String> {
            std::fs::read(&self.0).map_err(|e| e.to_string())
        }
    }
    for file in files {
        let file = std::sync::Arc::new(Dropped(file.to_path_buf()));
        window.harness.input_mut().dropped_files.push(file);
    }
    window.run(2);
}

/// As long as this lives, the file cannot be saved. On Windows somebody else reads it and lets nobody replace it.
/// Elsewhere a folder lies where a save writes first.
pub struct Held {
    #[cfg(windows)]
    _reader: std::fs::File,
    #[cfg(not(windows))]
    folder: PathBuf,
}

pub fn hold(file: &Path) -> Held {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let mut open = std::fs::OpenOptions::new();
        let _reader = open.read(true).share_mode(1 | 2).open(file).unwrap();
        Held { _reader }
    }
    #[cfg(not(windows))]
    {
        let name = file.file_name().unwrap().to_str().unwrap();
        let folder = file.with_file_name(format!("{name}.draft"));
        std::fs::create_dir(&folder).unwrap();
        Held { folder }
    }
}

#[cfg(not(windows))]
impl Drop for Held {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir(&self.folder);
    }
}
