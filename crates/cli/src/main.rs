use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use bonekit_core::Character;

const HELP: &str = "\
Turns a character folder (drawing.svg and character.toml) into one character file.

  bonekit build <folder>... [-o <place>]   writes <folder name>.bonekit into the folder itself, or into <place>:
                                           another folder, or a file name that ends in .bonekit
  bonekit check <folder>...                only looks for mistakes, writes nothing
  bonekit --version";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(|a| &a[..]).collect();
    match words[..] {
        ["build", ref rest @ ..] => match build_arguments(rest) {
            Some((folders, out)) => each(&folders, |folder| build(folder, out)),
            None => usage(),
        },
        ["check", ref folders @ ..] if are_folders(folders) => each(folders, check),
        ["--version" | "-V"] => {
            println!("bonekit {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        ["--help" | "-h" | "help"] => {
            println!("{HELP}");
            ExitCode::SUCCESS
        }
        _ => usage(),
    }
}

fn usage() -> ExitCode {
    eprintln!("{HELP}");
    ExitCode::from(2)
}

fn are_folders(words: &[&str]) -> bool {
    !words.is_empty() && words.iter().all(|w| !w.starts_with('-'))
}

/// The folders, and what follows `-o`.
fn build_arguments<'a>(words: &[&'a str]) -> Option<(Vec<&'a str>, Option<&'a Path>)> {
    let mut folders = words.to_vec();
    let mut out = None;
    if let Some(i) = words.iter().position(|w| ["-o", "--output"].contains(w)) {
        out = Some(Path::new(*words.get(i + 1)?));
        folders.drain(i..i + 2);
    }
    let one_file = out.is_some_and(is_character_file);
    (are_folders(&folders) && (folders.len() == 1 || !one_file)).then_some((folders, out))
}

fn is_character_file(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "bonekit")
}

/// Goes on after a folder that fails, so one run shows every mistake.
fn each(folders: &[&str], step: impl Fn(&Path) -> bool) -> ExitCode {
    let failed = folders.iter().filter(|f| !step(Path::new(f))).count();
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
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

fn check(folder: &Path) -> bool {
    let Some(c) = compile(folder) else {
        return false;
    };
    println!(
        "{} is fine: {} bones, {} triangles",
        folder.display(),
        c.bones,
        c.triangles
    );
    true
}

fn build(folder: &Path, out: Option<&Path>) -> bool {
    let start = Instant::now();
    let Some(c) = compile(folder) else {
        return false;
    };
    let out = target(folder, out);
    if let Err(e) = replace(&out, &c.bytes) {
        eprintln!("error: {}: cannot be written: {e}", out.display());
        return false;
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
    true
}

/// Where the character file of a folder goes.
fn target(folder: &Path, out: Option<&Path>) -> PathBuf {
    if let Some(file) = out.filter(|o| is_character_file(o)) {
        return file.into();
    }
    let whole = folder.canonicalize().unwrap_or_default();
    let name = whole.file_name().unwrap_or_default().to_string_lossy();
    out.unwrap_or(folder).join(format!("{name}.bonekit"))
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
