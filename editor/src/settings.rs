//! What the editor remembers between two starts: into which folder of a game each character is built.

use std::path::{Path, PathBuf};

fn file() -> Option<PathBuf> {
    if let Some(folder) = std::env::var_os("BONEKIT_EDITOR_SETTINGS") {
        return Some(PathBuf::from(folder).join("games.txt"));
    }
    let var = |name| std::env::var_os(name).map(PathBuf::from);
    let folder = if cfg!(windows) {
        var("APPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")))
    };
    Some(folder?.join("bonekit-editor/games.txt"))
}

/// One line each: the folder of the character, a tab, the folder in the game.
fn read() -> Vec<(String, String)> {
    let text = file().and_then(|f| std::fs::read_to_string(f).ok());
    let text = text.unwrap_or_default();
    let pair = |line: &str| {
        let (a, b) = line.split_once('\t')?;
        Some((a.to_string(), b.to_string()))
    };
    text.lines().filter_map(pair).collect()
}

pub fn game_of(character: &Path) -> Option<PathBuf> {
    let character = character.to_string_lossy();
    let mut known = read().into_iter().filter(|(c, _)| *c == character);
    // A folder that is gone must not come back by itself.
    known
        .next()
        .map(|(_, g)| PathBuf::from(g))
        .filter(|g| g.is_dir())
}

pub fn set_game_of(character: &Path, game: Option<&Path>) -> std::io::Result<()> {
    let character = character.to_string_lossy().to_string();
    let mut all = read();
    all.retain(|(c, _)| *c != character);
    all.extend(game.map(|g| (character, g.to_string_lossy().to_string())));
    let lines = all.iter().map(|(c, g)| format!("{c}\t{g}\n"));
    let Some(file) = file() else { return Ok(()) };
    bonekit_core::replace_file(&file, lines.collect::<String>().as_bytes())
}
