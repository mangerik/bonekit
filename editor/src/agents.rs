//! Which agents are on this computer. The editor only looks for programs by their names, and asks two of them whether
//! somebody is signed in; it installs none and downloads none, see docs/agent-chat-design.md.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::acp;

/// The language of an agent on its stdin and stdout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Speaks {
    /// The Agent Client Protocol.
    Acp,
    /// Its own, which the editor translates, see claude.rs and codex.rs.
    Claude,
    Codex,
}

/// An agent that the editor can talk to as it is installed by its maker.
pub struct Maker {
    /// How the settings call it.
    pub id: &'static str,
    pub name: &'static str,
    pub program: &'static str,
    arguments: &'static [&'static str],
    speaks: Speaks,
    /// A program that puts the Agent Client Protocol before it. Not needed, but used where only that is here: it may
    /// bring its own copy of the agent.
    adapter: Option<&'static str>,
    /// The line that installs it, if there is one for every system.
    pub install: &'static str,
    /// Where its maker says how to get it.
    pub from: &'static str,
    /// The words that ask it whether somebody is signed in, if it has some that start nothing else.
    status: &'static [&'static str],
    /// The command in which a person signs in.
    pub sign_in: &'static str,
}

/// The commands of those that speak the protocol are those of its official list.
pub const MAKERS: [Maker; 8] = [
    Maker {
        id: "opencode",
        name: "opencode",
        program: "opencode",
        arguments: &["acp"],
        speaks: Speaks::Acp,
        adapter: None,
        install: "npm install -g opencode-ai",
        from: "opencode.ai",
        status: &[],
        sign_in: "opencode auth login",
    },
    Maker {
        id: "antigravity",
        name: "Antigravity",
        program: "antigravity",
        arguments: &["acp"],
        speaks: Speaks::Acp,
        adapter: None,
        install: "",
        from: "antigravity.google",
        status: &[],
        sign_in: "antigravity",
    },
    Maker {
        id: "copilot",
        name: "GitHub Copilot",
        program: "copilot",
        arguments: &["--acp"],
        speaks: Speaks::Acp,
        adapter: None,
        install: "npm install -g @github/copilot",
        from: "github.com/github/copilot-cli",
        status: &[],
        sign_in: "copilot",
    },
    Maker {
        id: "cursor",
        name: "Cursor",
        program: "cursor-agent",
        arguments: &["acp"],
        speaks: Speaks::Acp,
        adapter: None,
        install: "",
        from: "cursor.com/cli",
        status: &[],
        sign_in: "cursor-agent login",
    },
    Maker {
        id: "gemini",
        name: "Gemini CLI",
        program: "gemini",
        arguments: &["--acp"],
        speaks: Speaks::Acp,
        adapter: None,
        install: "npm install -g @google/gemini-cli",
        from: "geminicli.com",
        status: &[],
        sign_in: "gemini",
    },
    Maker {
        id: "goose",
        name: "goose",
        program: "goose",
        arguments: &["acp"],
        speaks: Speaks::Acp,
        adapter: None,
        install: "",
        from: "github.com/block/goose",
        status: &[],
        sign_in: "goose configure",
    },
    Maker {
        id: "claude",
        name: "Claude Code",
        program: "claude",
        arguments: &[],
        speaks: Speaks::Claude,
        adapter: Some("claude-agent-acp"),
        install: "npm install -g @anthropic-ai/claude-code",
        from: "claude.com/claude-code",
        status: &["auth", "status"],
        sign_in: "claude auth login",
    },
    Maker {
        id: "codex",
        name: "Codex",
        program: "codex",
        arguments: &["app-server"],
        speaks: Speaks::Codex,
        adapter: Some("codex-acp"),
        install: "npm install -g @openai/codex",
        from: "developers.openai.com/codex",
        status: &["login", "status"],
        sign_in: "codex login",
    },
];

/// The id of a program that the person has named.
pub const OWN: &str = "own";

/// The id of Bonekit AI, whose agent `bonekit-ai` brings and starts a run for, see chat/service.rs.
pub const SERVICE: &str = "bonekit";

/// An agent that can be started.
#[derive(Clone, Debug, PartialEq)]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub program: PathBuf,
    pub arguments: Vec<String>,
    pub speaks: Speaks,
    pub sign_in: String,
    /// It has said that nobody is signed in. Whoever says nothing about it counts as ready.
    pub signed_out: bool,
    /// All of its environment, where another program has set down how it is started. The editor adds nothing to it.
    pub environment: Option<Vec<(String, String)>>,
}

impl Agent {
    /// Whose sign it gets: that of its maker, or the letter of a program of the person.
    pub fn sign(&self) -> &str {
        if self.id == OWN { &self.name } else { &self.id }
    }
}

/// What is on this computer.
#[derive(Clone, Default)]
pub struct Found {
    pub agents: Vec<Agent>,
    /// The program `bonekit`, whose tools every agent gets.
    pub bonekit: Option<PathBuf>,
    /// Bonekit AI, if its program is here. That alone does not say that it is on offer, so it is none of `agents`.
    pub service: Option<Agent>,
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
        out.places = places;
        let path = out.path();
        for maker in &MAKERS {
            let itself = find(maker.program, &out.places);
            let adapter = || find(maker.adapter?, &out.places);
            let (program, speaks) = match itself {
                Some(program) => (program, maker.speaks),
                None => match adapter() {
                    Some(program) => (program, Speaks::Acp),
                    None => continue,
                },
            };
            let native = speaks == maker.speaks;
            let arguments = if native { maker.arguments } else { &[] };
            // The adapter knows no such words.
            let status = if native { maker.status } else { &[] };
            out.agents.push(Agent {
                id: maker.id.into(),
                name: maker.name.into(),
                signed_out: acp::signed_out(&program, status, &path),
                program,
                arguments: arguments.iter().map(|a| a.to_string()).collect(),
                speaks,
                sign_in: maker.sign_in.into(),
                environment: None,
            });
        }
        let mut words = words(own).into_iter();
        if let Some(first) = words.next() {
            let program = match Path::new(&first).components().count() {
                1 => find(&first, &out.places).unwrap_or(first.into()),
                _ => PathBuf::from(first),
            };
            let name = program.file_stem().unwrap_or_default().to_string_lossy();
            out.agents.push(Agent {
                id: OWN.into(),
                name: name.into(),
                program,
                arguments: words.collect(),
                speaks: Speaks::Acp,
                sign_in: String::new(),
                signed_out: false,
                environment: None,
            });
        }
        out.service = find("bonekit-ai", &out.places).map(|program| Agent {
            id: SERVICE.into(),
            name: "Bonekit AI".into(),
            program,
            arguments: vec![],
            speaks: Speaks::Acp,
            sign_in: String::new(),
            signed_out: false,
            environment: Some(vec![]),
        });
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
    // The app of ChatGPT brings a whole Codex with it, with the same sign-in. Last, because one that the person has
    // installed themselves comes first.
    if cfg!(target_os = "macos") {
        let inside = "Applications/ChatGPT.app/Contents/Resources/codex-cli/bin";
        all.push(Path::new("/").join(inside));
        all.extend(home.map(|home| home.join(inside)));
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

    /// Installed, installed but not signed in, too old to be asked, only its adapter, and not installed.
    #[cfg(unix)]
    #[test]
    fn knows_who_is_here_and_who_is_signed_in() {
        let folder = std::env::temp_dir().join(format!("bonekit-signed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let program = |place: &str, name: &str, script: &str| {
            let place = folder.join(place);
            std::fs::create_dir_all(&place).unwrap();
            let file = place.join(name);
            std::fs::write(&file, format!("#!/bin/sh\n{script}\n")).unwrap();
            let rights = std::os::unix::fs::PermissionsExt::from_mode(0o755);
            std::fs::set_permissions(&file, rights).unwrap();
        };
        let says = |word: &str, answer: &str| {
            format!("case \"$*\" in *help) echo 'Usage: it {word}';; *) {answer};; esac")
        };
        program("in", "claude", &says("auth", "echo '{\"loggedIn\": true}'"));
        program("in", "codex", &says("login", "echo Logged in >&2"));
        program(
            "out",
            "claude",
            &says("auth", "echo '{ \"loggedIn\" : false }'; exit 1"),
        );
        program(
            "out",
            "codex",
            &says("login", "echo Not logged in >&2; exit 1"),
        );
        // This one would take the words for a message to its model.
        let trap = format!(
            "echo \"$*\" >>'{}'; echo Not logged in",
            folder.join("heard").display()
        );
        program("old", "codex", &trap);
        program("adapter", "claude-agent-acp", &trap);
        let look = |place: &str| {
            let look = || Found::look("", Some(&[folder.join(place)])).agents;
            look();
            // The programs are asked beside this one.
            std::thread::sleep(std::time::Duration::from_millis(1500));
            let all = look().into_iter();
            all.map(|a| (a.id, a.signed_out, a.speaks))
                .collect::<Vec<_>>()
        };
        let both = |out| {
            [
                ("claude".to_string(), out, Speaks::Claude),
                ("codex".to_string(), out, Speaks::Codex),
            ]
        };
        assert_eq!(look("in"), both(false));
        assert_eq!(look("out"), both(true));
        assert_eq!(look("old"), [("codex".into(), false, Speaks::Codex)]);
        assert_eq!(look("adapter"), [("claude".into(), false, Speaks::Acp)]);
        assert_eq!(look("none"), []);
        let heard = std::fs::read_to_string(folder.join("heard")).unwrap();
        assert_eq!(heard, "login --help\n");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
