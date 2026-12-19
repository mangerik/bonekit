//! What the editor remembers between two starts: into which folder of a game each character is built, the
//! characters that were opened, the backdrop, and the agent.

use std::path::{Path, PathBuf};

use crate::stage::Backdrop;

fn file(name: &str) -> Option<PathBuf> {
    if let Some(folder) = std::env::var_os("BONEKIT_EDITOR_SETTINGS") {
        return Some(PathBuf::from(folder).join(name));
    }
    let var = |name| std::env::var_os(name).map(PathBuf::from);
    let folder = if cfg!(windows) {
        var("APPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")))
    };
    Some(folder?.join("bonekit-editor").join(name))
}

/// The characters that were opened, the last one first. What is gone is left out.
pub fn recent() -> Vec<PathBuf> {
    let text = file("recent.txt").and_then(|f| std::fs::read_to_string(f).ok());
    let text = text.unwrap_or_default();
    let all = text.lines().map(PathBuf::from);
    all.filter(|p| p.exists()).collect()
}

pub fn set_recent(recent: &[PathBuf]) {
    let lines = recent.iter().map(|p| format!("{}\n", p.display()));
    if let Some(file) = file("recent.txt") {
        // Nothing is lost when it cannot be remembered.
        let _ = bonekit_core::replace_file(&file, lines.collect::<String>().as_bytes());
    }
}

pub fn backdrop() -> Backdrop {
    let text = file("backdrop.txt").and_then(|f| std::fs::read_to_string(f).ok());
    match text.as_deref().map(str::trim) {
        Some("sky") => Backdrop::Sky,
        _ => Backdrop::Plain,
    }
}

pub fn set_backdrop(backdrop: Backdrop) {
    let text = if backdrop == Backdrop::Sky {
        "sky"
    } else {
        "plain"
    };
    if let Some(file) = file("backdrop.txt") {
        // Nothing is lost when it cannot be remembered.
        let _ = bonekit_core::replace_file(&file, text.as_bytes());
    }
}

/// About the chat. Nothing of what is said in it, and nothing about an account.
#[derive(Clone, Default, PartialEq)]
pub struct Chat {
    /// The agent that was used last, by its id.
    pub agent: String,
    /// The line of a program that the person has named.
    pub own: String,
    /// Commands of the agent: asked about each time, or refused.
    pub commands: bool,
    /// Agents of which the person has read where their words go.
    pub told: Vec<String>,
}

/// One line each: a word, a tab, its value.
pub fn chat() -> Chat {
    let text = file("chat.txt").and_then(|f| std::fs::read_to_string(f).ok());
    let mut out = Chat::default();
    for (name, value) in text
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once('\t'))
    {
        match name {
            "agent" => out.agent = value.into(),
            "own" => out.own = value.into(),
            "commands" => out.commands = value == "ask",
            "told" => out.told.push(value.into()),
            _ => {}
        }
    }
    out
}

pub fn set_chat(chat: &Chat) {
    let commands = if chat.commands { "ask" } else { "refuse" };
    let mut text = format!(
        "agent\t{}\nown\t{}\ncommands\t{commands}\n",
        chat.agent, chat.own
    );
    text.extend(chat.told.iter().map(|id| format!("told\t{id}\n")));
    if let Some(file) = file("chat.txt") {
        // Nothing is lost when it cannot be remembered.
        let _ = bonekit_core::replace_file(&file, text.as_bytes());
    }
}

/// One line each: the folder of the character, a tab, the folder in the game.
fn read() -> Vec<(String, String)> {
    let text = file("games.txt").and_then(|f| std::fs::read_to_string(f).ok());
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
    let Some(file) = file("games.txt") else {
        return Ok(());
    };
    bonekit_core::replace_file(&file, lines.collect::<String>().as_bytes())
}
