//! Which agents are on this computer. The editor only looks for programs by their names; it installs none and downloads
//! none, see docs/agent-chat-design.md.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use eframe::egui::Color32;

/// An agent that speaks the Agent Client Protocol, by itself or through an adapter.
pub struct Maker {
    /// How the settings call it.
    pub id: &'static str,
    pub name: &'static str,
    /// Its letters and their colour on the tile that stands for it. The signs of the makers belong to them, so both are
    /// ours, and no colour is meant to be theirs.
    pub mark: (&'static str, Color32),
    pub program: &'static str,
    arguments: &'static [&'static str],
    /// The agent itself, if `program` is only its adapter.
    behind: Option<&'static str>,
    /// The line that installs what is missing.
    pub install: &'static str,
    /// The command in which a person signs in.
    pub sign_in: &'static str,
}

/// Those that need nothing beside them come first. Their commands are those of the official list of the protocol.
pub const MAKERS: [Maker; 8] = [
    Maker {
        id: "opencode",
        name: "opencode",
        mark: ("op", Color32::from_rgb(0x7f, 0xc4, 0xb8)),
        program: "opencode",
        arguments: &["acp"],
        behind: None,
        install: "npm install -g opencode-ai",
        sign_in: "opencode auth login",
    },
    Maker {
        id: "antigravity",
        name: "Antigravity",
        mark: ("An", Color32::from_rgb(0xb9, 0xa2, 0xe0)),
        program: "antigravity",
        arguments: &["acp"],
        behind: None,
        install: "",
        sign_in: "antigravity",
    },
    Maker {
        id: "copilot",
        name: "GitHub Copilot",
        mark: ("Co", Color32::from_rgb(0xd9, 0x9f, 0xc0)),
        program: "copilot",
        arguments: &["--acp"],
        behind: None,
        install: "npm install -g @github/copilot",
        sign_in: "copilot",
    },
    Maker {
        id: "cursor",
        name: "Cursor",
        mark: ("Cu", Color32::from_rgb(0xc9, 0xc0, 0x8a)),
        program: "cursor-agent",
        arguments: &["acp"],
        behind: None,
        install: "",
        sign_in: "cursor-agent login",
    },
    Maker {
        id: "gemini",
        name: "Gemini CLI",
        mark: ("Ge", Color32::from_rgb(0x9c, 0xc7, 0x8b)),
        program: "gemini",
        arguments: &["--acp"],
        behind: None,
        install: "npm install -g @google/gemini-cli",
        sign_in: "gemini",
    },
    Maker {
        id: "goose",
        name: "goose",
        mark: ("go", Color32::from_rgb(0xd8, 0xae, 0x86)),
        program: "goose",
        arguments: &["acp"],
        behind: None,
        install: "",
        sign_in: "goose configure",
    },
    Maker {
        id: "claude",
        name: "Claude Code",
        mark: ("Cl", Color32::from_rgb(0x8f, 0xb4, 0xe6)),
        program: "claude-agent-acp",
        arguments: &[],
        behind: Some("claude"),
        install: "npm install -g @agentclientprotocol/claude-agent-acp",
        sign_in: "claude",
    },
    Maker {
        id: "codex",
        name: "Codex",
        mark: ("Cx", Color32::from_rgb(0xe0, 0x9b, 0x98)),
        program: "codex-acp",
        arguments: &[],
        behind: Some("codex"),
        install: "npm install -g @agentclientprotocol/codex-acp",
        sign_in: "codex login",
    },
];

/// The id of a program that the person has named.
pub const OWN: &str = "own";

/// An agent that can be started.
#[derive(Clone, Debug, PartialEq)]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub program: PathBuf,
    pub arguments: Vec<String>,
    pub sign_in: String,
}

/// What is on this computer.
#[derive(Clone, Default)]
pub struct Found {
    pub agents: Vec<Agent>,
    /// Those that are here without the adapter that they need.
    pub lacking: Vec<&'static Maker>,
    /// The program `bonekit`, whose tools every agent gets.
    pub bonekit: Option<PathBuf>,
    /// Where programs are, for the agent too: many are scripts that look for node.
    places: Vec<PathBuf>,
}

impl Found {
    /// `own` is the line of a program that the person has named. Looks only in the folders of `only`, if it names some.
    pub fn look(own: &str, only: Option<&[PathBuf]>) -> Found {
        let places = only.map_or_else(places, <[PathBuf]>::to_vec);
        let mut out = Found {
            bonekit: find("bonekit", &places),
            ..Default::default()
        };
        for maker in &MAKERS {
            match find(maker.program, &places) {
                Some(program) => out.agents.push(Agent {
                    id: maker.id.into(),
                    name: maker.name.into(),
                    program,
                    arguments: maker.arguments.iter().map(|a| a.to_string()).collect(),
                    sign_in: maker.sign_in.into(),
                }),
                None if maker.behind.is_some_and(|b| find(b, &places).is_some()) => {
                    out.lacking.push(maker);
                }
                None => {}
            }
        }
        let mut words = words(own).into_iter();
        if let Some(first) = words.next() {
            let program = match Path::new(&first).components().count() {
                1 => find(&first, &places).unwrap_or(first.into()),
                _ => PathBuf::from(first),
            };
            let name = program.file_stem().unwrap_or_default().to_string_lossy();
            out.agents.push(Agent {
                id: OWN.into(),
                name: name.into(),
                program,
                arguments: words.collect(),
                sign_in: String::new(),
            });
        }
        out.places = places;
        out
    }

    /// The search path for a program that is started.
    pub fn path(&self) -> OsString {
        std::env::join_paths(&self.places).unwrap_or_default()
    }
}

/// A line as a terminal splits it: at spaces, but not inside quotes.
pub fn words(line: &str) -> Vec<String> {
    let (mut out, mut word, mut quoted) = (vec![], None::<String>, false);
    for c in line.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                word.get_or_insert_default();
            }
            c if c.is_whitespace() && !quoted => out.extend(word.take()),
            c => word.get_or_insert_default().push(c),
        }
    }
    out.extend(word);
    out
}

/// The search path, and where installers put programs. A program that was started from the Dock of a Mac does not get
/// the search path of the terminal.
fn places() -> Vec<PathBuf> {
    // Tests must never find an agent of the person who runs them.
    if let Some(only) = std::env::var_os("BONEKIT_EDITOR_PROGRAMS") {
        return std::env::split_paths(&only).collect();
    }
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    let own = std::env::current_exe().ok();
    let mut all: Vec<PathBuf> = own
        .iter()
        .filter_map(|p| p.parent())
        .map(Into::into)
        .collect();
    all.extend(var("PATH").iter().flat_map(std::env::split_paths));
    let home = var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    if let Some(home) = &home {
        let inside = [
            ".local/bin",
            ".opencode/bin",
            ".npm-global/bin",
            ".volta/bin",
            ".bun/bin",
            ".cargo/bin",
            ".asdf/shims",
            ".local/share/mise/shims",
            ".local/share/fnm/aliases/default/bin",
        ];
        all.extend(inside.iter().map(|p| home.join(p)));
        let versions = std::fs::read_dir(home.join(".nvm/versions/node"));
        let mut versions: Vec<PathBuf> = versions
            .into_iter()
            .flatten()
            .flatten()
            .map(|v| v.path().join("bin"))
            .collect();
        versions.sort();
        all.extend(versions.into_iter().rev());
    }
    match cfg!(windows) {
        true => {
            all.extend(var("APPDATA").map(|p| PathBuf::from(p).join("npm")));
            all.extend(var("ProgramFiles").map(|p| PathBuf::from(p).join("nodejs")));
        }
        false => all.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from)),
    }
    let mut out: Vec<PathBuf> = vec![];
    for place in all {
        if place.is_dir() && !out.contains(&place) {
            out.push(place);
        }
    }
    out
}

fn find(name: &str, places: &[PathBuf]) -> Option<PathBuf> {
    let ends: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd", ".bat"]
    } else {
        &[""]
    };
    let files = places
        .iter()
        .flat_map(|p| ends.iter().map(move |end| p.join(format!("{name}{end}"))));
    files.into_iter().find(|f| can_start(f))
}

fn can_start(file: &Path) -> bool {
    let Ok(about) = std::fs::metadata(file) else {
        return false;
    };
    #[cfg(unix)]
    let allowed = std::os::unix::fs::PermissionsExt::mode(&about.permissions()) & 0o111 != 0;
    #[cfg(not(unix))]
    let allowed = true;
    about.is_file() && allowed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_a_line_as_a_terminal_does() {
        assert_eq!(
            words("  node  \"/a b/x.js\" acp "),
            ["node", "/a b/x.js", "acp"]
        );
        assert_eq!(words("\"\" a"), ["", "a"]);
        assert!(words(" ").is_empty());
    }

    #[test]
    fn finds_programs_and_nothing_else() {
        let folder = std::env::temp_dir().join(format!("bonekit-find-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("goose")).unwrap();
        let places = [folder.clone()];
        let end = if cfg!(windows) { ".cmd" } else { "" };
        let file = folder.join(format!("claude{end}"));
        std::fs::write(&file, "").unwrap();
        #[cfg(unix)]
        {
            assert_eq!(find("claude", &places), None, "nobody may start it");
            let rights = std::os::unix::fs::PermissionsExt::from_mode(0o755);
            std::fs::set_permissions(&file, rights).unwrap();
        }
        assert_eq!(find("claude", &places), Some(file));
        assert_eq!(find("goose", &places), None, "a folder");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
