//! A new character: a folder with the smallest example, which moves already.

use std::path::Path;

use crate::trace::{Pixels, Traced, trace};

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

/// A drawn switch and a loader, `kind = "ui"`, for `bonekit new --switch` and `--loader`.
pub const SWITCH: [(&str, &str); 2] = [
    (
        "drawing.svg",
        include_str!("../../../characters/_switch/drawing.svg"),
    ),
    (
        "character.toml",
        include_str!("../../../characters/_switch/character.toml"),
    ),
];
pub const LOADER: [(&str, &str); 2] = [
    (
        "drawing.svg",
        include_str!("../../../characters/_loader/drawing.svg"),
    ),
    (
        "character.toml",
        include_str!("../../../characters/_loader/character.toml"),
    ),
];

/// What a new folder begins with.
#[derive(Clone, Copy, PartialEq)]
pub enum Begin {
    Game,
    Mascot,
    Switch,
    Loader,
}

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

const UI_POINTER: &str = "\
This one is a drawn thing for a web page, `kind = \"ui\"`: it is still until a clip plays, and has no ground, no shadow and no bones to write. `bonekit guide ui` says how it is made, so skip what the guide says about a body, a face and a walk.
";

const PICTURE_POINTER: &str = "\
It is made after `picture.png`, which decides how it looks. `bonekit guide picture` says how, and `bonekit look --picture` shows both side by side.
";

/// The name under which the picture that a character is made after lies in its folder.
pub const PICTURE: &str = "picture.png";

/// Makes the folder of a mascot that begins as the picture itself, in one part, with no clips yet. `png` is the file of
/// the picture. Says how many shapes it has, or why it cannot be traced, and then makes nothing.
pub fn make_from_picture(folder: &Path, picture: &Pixels, png: &[u8]) -> Result<usize, String> {
    check_name(folder)?;
    let traced = trace(picture).map_err(|e| format!("the picture cannot be traced: {e}"))?;
    let data = data(&traced);
    let pointer = [POINTER, MASCOT_POINTER, PICTURE_POINTER].concat();
    let files = [
        ("drawing.svg", traced.drawing.as_bytes()),
        ("character.toml", data.as_bytes()),
        ("AGENTS.md", pointer.as_bytes()),
        (PICTURE, png),
    ];
    write(folder, &files).map_err(|e| format!("{}: cannot be made: {e}", folder.display()))?;
    Ok(traced.shapes)
}

fn data(traced: &Traced) -> String {
    let [left, top, right, bottom] = traced.bounds;
    let (x, y) = (
        ((left + right) / 2.0).round(),
        ((top + bottom) / 2.0).round(),
    );
    let shadow = ((right - left) * 0.22).round();
    format!(
        "\
# A mascot after picture.png. So far it is the picture itself in one part, which breathes. What comes next: cut it into the
# parts that move, give them bones, and write the clips that suit this character. `bonekit guide picture` says how.
# Points are [x, y] in drawing.svg, y down. An angle above 0 turns clockwise as you look at the picture.

[character]
kind = \"mascot\"
origin = [{x}, 700]          # on the ground, right under the mascot
shadow = [{shadow}, 13]
ink = \"{}\"

# name = [\"parent\", joint]. root stands on the ground, and the first bone on it is the trunk, which breathes in [idle].
[bones]
root = [\"\", [{x}, 700]]
body = [\"root\", [{x}, {y}]]

# From back to front. Each part is a <g id=\"...\"> of the drawing.
[parts]
figure = {{ bone = \"body\" }}
",
        traced.ink
    )
}

/// Makes the folder of a new character. Its name becomes the name of the character.
pub fn make_folder(folder: &Path, begin: Begin) -> Result<(), String> {
    check_name(folder)?;
    let (files, more) = match begin {
        Begin::Game => (TEMPLATE, ""),
        Begin::Mascot => (MASCOT, MASCOT_POINTER),
        Begin::Switch => (SWITCH, UI_POINTER),
        Begin::Loader => (LOADER, UI_POINTER),
    };
    let pointer = [POINTER, more].concat();
    let files = files.into_iter().chain([("AGENTS.md", &pointer[..])]);
    let files: Vec<_> = files.map(|(name, text)| (name, text.as_bytes())).collect();
    write(folder, &files).map_err(|e| format!("{}: cannot be made: {e}", folder.display()))
}

fn check_name(folder: &Path) -> Result<(), String> {
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    let fits = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    if name.is_empty() || !name.chars().all(fits) {
        return Err(format!(
            "\"{name}\": use only letters, digits, _ and - in the name of a character"
        ));
    }
    Ok(())
}

fn write(folder: &Path, files: &[(&str, &[u8])]) -> std::io::Result<()> {
    if let Some(parent) = folder.parent() {
        std::fs::create_dir_all(parent)?;
    }
    // Fails when the folder exists, so nobody's drawing is overwritten.
    std::fs::create_dir(folder)?;
    let mut files = files.iter();
    files.try_for_each(|(name, bytes)| std::fs::write(folder.join(name), bytes))
}
