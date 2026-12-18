// No console window beside the editor on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::process::ExitCode;

const HELP: &str = "\
Shows a character and plays its movements.

  bonekit-editor [<folder>]           a character folder with drawing.svg and character.toml
  bonekit-editor <file.bonekit>       a finished character file
  bonekit-editor --version";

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
        [path] if !path.starts_with('-') => Some(PathBuf::from(path)),
        _ => {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        }
    };
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../icon/icon.png"));
    let window = eframe::egui::ViewportBuilder::default()
        .with_title("Bonekit")
        .with_icon(icon.expect("the icon is part of the program"))
        .with_inner_size([1440.0, 900.0])
        .with_min_inner_size([960.0, 600.0])
        .with_drag_and_drop(true);
    let options = eframe::NativeOptions {
        viewport: window,
        ..Default::default()
    };
    let start = |cc: &eframe::CreationContext| -> Result<Box<dyn eframe::App>, _> {
        Ok(Box::new(bonekit_editor::App::new(cc, path)?))
    };
    match eframe::run_native("bonekit-editor", options, Box::new(start)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: the window cannot be opened: {e}");
            ExitCode::FAILURE
        }
    }
}
