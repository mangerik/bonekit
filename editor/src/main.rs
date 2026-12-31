// No console window beside the editor on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use bonekit_editor::backend::first_that_opens;
use bonekit_editor::{apart, report};
use eframe::egui_wgpu::WgpuSetup;

#[global_allocator]
static MEMORY: apart::Memory = apart::Memory;

const HELP: &str = "\
Opens a window in which a character is drawn and plays its movements, and in which its joints, its poses and their timing
are set by dragging. It shows every change that another program makes in the files, with a mark on what has changed.

  bonekit-editor [<folder>]           a folder with drawing.svg, and character.toml if it is a character. Nothing is
                                      saved before you say so
  bonekit-editor <file.svg>           a copy of this drawing, to go on with it
  bonekit-editor <file.bonekit>       a finished character file, only to watch
  bonekit-editor <folder of folders>  the characters in it, to choose from
  bonekit-editor --version

Without a name it opens the characters that were open last, or shows those of the folder that was used last. Each has a tab
of its own. Folders or a file can be dropped on the window.

At the right you can talk with an AI agent that is installed on this computer, such as Claude Code. It starts with your
first message, works in the folder of the character, and what it changes can be taken back.

  1, 2, 3                             Watch, Joints, Pose. With a drawing for a web page 1 is Try, and 2, 3, 4 are these
  Space, arrow keys                   plays and stops, one frame on or back, another clip. In Joints they move the point
  Ctrl+S, Ctrl+Z, Ctrl+Shift+Z        saves, takes back, does again. On a Mac with Cmd in place of Ctrl, here and below
  Ctrl+Tab, Ctrl+1 to Ctrl+9, Ctrl+W  the next tab, one of the first nine, closes one
  Ctrl+,                              the settings: your agents, the size of everything, folders, and all keys
  Ctrl+Shift+C                        copies what is in view and in hand as one line of text for an AI agent

The guide describes everything else: https://github.com/mangerik/bonekit/blob/main/docs/guide.md#the-editor";

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let path = match &words.iter().map(|w| &w[..]).collect::<Vec<_>>()[..] {
        [] => None,
        ["--version" | "-V"] => {
            println!("bonekit-editor {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        ["--help" | "-h" | "help"] => {
            println!("{HELP}");
            return ExitCode::SUCCESS;
        }
        [apart::ORDER, seconds, bytes] => return apart::child(seconds, bytes),
        [path] if !path.starts_with('-') => Some(PathBuf::from(path)),
        _ => {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        }
    };
    bonekit_editor::of_this_person();
    report::notice_crashes();
    // For the tests. No released program has it.
    #[cfg(debug_assertions)]
    if let Ok(why) = std::env::var("BONEKIT_EDITOR_CRASH") {
        panic!("{why}");
    }
    // A Mac wants room around the square, the others none.
    #[cfg(target_os = "macos")]
    let icon = include_bytes!("../icon/icon.png");
    #[cfg(not(target_os = "macos"))]
    let icon = include_bytes!("../icon/window.png");
    let icon = eframe::icon_data::from_png_bytes(icon);
    let window = eframe::egui::ViewportBuilder::default()
        .with_title("Bonekit")
        .with_icon(icon.expect("the icon is part of the program"))
        .with_inner_size([1440.0, 900.0])
        .with_min_inner_size(bonekit_editor::LEAST)
        // On a Mac the tabs lie in the title bar.
        .with_fullsize_content_view(true)
        .with_titlebar_shown(false)
        .with_title_shown(false)
        .with_drag_and_drop(true);
    let options = eframe::NativeOptions {
        viewport: window,
        ..Default::default()
    };
    let WgpuSetup::CreateNew(setup) = &options.wgpu_options.wgpu_setup else {
        unreachable!("the window library makes a new one unless it is given one");
    };
    let there = Arc::new(AtomicBool::new(false));
    let open = |backends| {
        // The one that is at work, until the window is there. What fails later has the person's work in it, and is not
        // begun again.
        let at_work = Arc::new(Mutex::new(None));
        let mut options = options.clone();
        #[cfg(windows)]
        bonekit_editor::clicks::listen(&mut options);
        if let WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
            setup.instance_descriptor.backends = backends;
            let (about, at_work) = (setup.device_descriptor.clone(), at_work.clone());
            setup.device_descriptor = Arc::new(move |adapter| {
                *at_work.lock().unwrap() = Some(adapter.get_info().backend);
                about(adapter)
            });
        }
        let (path, begun, there) = (path.clone(), at_work.clone(), there.clone());
        let start = move |cc: &eframe::CreationContext| -> Result<Box<dyn eframe::App>, _> {
            *begun.lock().unwrap() = None;
            let mut app = bonekit_editor::App::new(cc, path)?;
            app.remember_tabs(&cc.egui_ctx);
            there.store(true, Ordering::Relaxed);
            Ok(Box::new(app))
        };
        eframe::run_native("bonekit-editor", options, Box::new(start))
            .map_err(|why| (why, *at_work.lock().unwrap()))
    };
    let first = setup.instance_descriptor.backends;
    match catch_unwind(AssertUnwindSafe(|| first_that_opens(first, open))) {
        Ok(Ok(())) => ExitCode::SUCCESS,
        Ok(Err(e)) => {
            report::cannot_open(&e);
            ExitCode::FAILURE
        }
        Err(panic) => {
            // With a window the next start says it. Without one there may never be a next start that can.
            if !there.load(Ordering::Relaxed) {
                let text = panic.downcast_ref::<String>().map(String::as_str);
                let text = text.or_else(|| panic.downcast_ref::<&str>().copied());
                report::crashed_before_it_opened(text.unwrap_or_default());
            }
            resume_unwind(panic)
        }
    }
}
