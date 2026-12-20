//! A new character: a folder with the smallest example, which moves already.

use std::path::Path;

/// The smallest example is also the template.
pub const TEMPLATE: [(&str, &str); 2] = [
    (
        "drawing.svg",
        include_str!("../../../characters/_template/drawing.svg"),
    ),
    (
        "character.toml",
        include_str!("../../../characters/_template/character.toml"),
    ),
];

/// The same for `bonekit new --mascot`.
pub const MASCOT: [(&str, &str); 2] = [
    (
        "drawing.svg",
        include_str!("../../../characters/_mascot/drawing.svg"),
    ),
    (
        "character.toml",
        include_str!("../../../characters/_mascot/character.toml"),
    ),
];

/// Goes into every new folder, because agents read a file of this name by themselves. It holds no knowledge, which would
/// grow old when the program is updated.
const POINTER: &str = "\
# A Bonekit character
`drawing.svg` holds its parts, `character.toml` its joints, their order and its movements. `bonekit` makes one file for a game of the two.
Before you change anything here, run `bonekit guide` and follow it: it says how a character is drawn and how it moves.
After each change run `bonekit check` on this folder, then `bonekit look` with `-o <picture>.png`, and look at the picture.
";

const MASCOT_POINTER: &str = "\
This one is a mascot: it stands and plays clips, and has no movements of a game. `bonekit guide mascot` says what that changes.
";

/// Makes the folder of a new character. Its name becomes the name of the character.
pub fn make_folder(folder: &Path, mascot: bool) -> Result<(), String> {
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    let fits = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    if name.is_empty() || !name.chars().all(fits) {
        return Err(format!(
            "\"{name}\": use only letters, digits, _ and - in the name of a character"
        ));
    }
    write_template(folder, mascot).map_err(|e| format!("{}: cannot be made: {e}", folder.display()))
}

fn write_template(folder: &Path, mascot: bool) -> std::io::Result<()> {
    if let Some(parent) = folder.parent() {
        std::fs::create_dir_all(parent)?;
    }
    // Fails when the folder exists, so nobody's drawing is overwritten.
    std::fs::create_dir(folder)?;
    let (files, more) = match mascot {
        true => (MASCOT, MASCOT_POINTER),
        false => (TEMPLATE, ""),
    };
    let pointer = [POINTER, more].concat();
    let files = files.into_iter().chain([("AGENTS.md", &pointer[..])]);
    let mut files = files.map(|(file, text)| std::fs::write(folder.join(file), text));
    files.try_for_each(|written| written)
}
