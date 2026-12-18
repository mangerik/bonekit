use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use bonekit_core::Character;

const HELP: &str = "\
Turns a character folder (drawing.svg and character.toml) into one character file.

  bonekit build <folder> [-o <file>]   writes <folder>/<folder name>.bonekit, or <file>
  bonekit check <folder>               only looks for mistakes, writes nothing
  bonekit --version";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(|a| &a[..]).collect();
    match words[..] {
        ["build", folder] => build(Path::new(folder), None),
        ["build", folder, "-o" | "--output", file] | ["build", "-o" | "--output", file, folder] => {
            build(Path::new(folder), Some(file.into()))
        }
        ["check", folder] => check(Path::new(folder)),
        ["--version" | "-V"] => {
            println!("bonekit {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        ["--help" | "-h" | "help"] => {
            println!("{HELP}");
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("{HELP}");
            ExitCode::from(2)
        }
    }
}

fn compile(folder: &Path) -> Option<Character> {
    bonekit_core::compile_folder(folder)
        .map_err(|problems| {
            for p in &problems {
                eprintln!("error: {p}");
            }
            eprintln!("{} problem(s), nothing was written", problems.len());
        })
        .ok()
}

fn check(folder: &Path) -> ExitCode {
    let Some(c) = compile(folder) else {
        return ExitCode::FAILURE;
    };
    println!(
        "{} is fine: {} bones, {} triangles",
        folder.display(),
        c.bones,
        c.triangles
    );
    ExitCode::SUCCESS
}

fn build(folder: &Path, out: Option<PathBuf>) -> ExitCode {
    let start = Instant::now();
    let Some(c) = compile(folder) else {
        return ExitCode::FAILURE;
    };
    let out = out.unwrap_or_else(|| {
        let whole = folder.canonicalize().unwrap_or_default();
        folder.join(format!(
            "{}.bonekit",
            whole.file_name().unwrap_or_default().to_string_lossy()
        ))
    });
    if let Err(e) = replace(&out, &c.bytes) {
        eprintln!("error: {}: cannot be written: {e}", out.display());
        return ExitCode::FAILURE;
    }
    println!(
        "built {}: {} bones, {} meshes, {} triangles, {} KB, {} ms",
        out.display(),
        c.bones,
        c.meshes,
        c.triangles,
        c.bytes.len() / 1024,
        start.elapsed().as_millis()
    );
    ExitCode::SUCCESS
}

/// Writes beside the target and swaps it in, so a failed write never leaves half a file.
fn replace(out: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = out.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut draft = out.as_os_str().to_owned();
    draft.push(".draft");
    let result = std::fs::write(&draft, bytes).and_then(|()| std::fs::rename(&draft, out));
    if result.is_err() {
        let _ = std::fs::remove_file(&draft);
    }
    result
}
