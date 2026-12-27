//! Which agents are on this computer. The editor only looks for programs by their names, and asks two of them whether
//! somebody is signed in; it installs none and downloads none.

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
    /// Where its app is in the folder of [`apps`], if that is another program which nobody can talk to.
    app: &'static str,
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
        app: "",
        status: &[],
        sign_in: "opencode auth login",
    },
    Maker {
        id: "antigravity",
        name: "Antigravity",
        program: "agy",
        arguments: &["acp"],
        speaks: Speaks::Acp,
        adapter: None,
        // Both of its maker. The one for Windows works in PowerShell and in the old prompt.
        install: if cfg!(windows) {
            "powershell -c \"irm https://antigravity.google/cli/install.ps1 | iex\""
        } else {
            "curl -fsSL https://antigravity.google/cli/install.sh | bash"
        },
        from: "antigravity.google/cli",
        app: if cfg!(target_os = "macos") {
            "Applications/Antigravity.app"
        } else {
            "Programs/antigravity/Antigravity.exe"
        },
        status: &["login", "--status"],
        sign_in: "agy login",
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
        app: "",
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
        app: "",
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
        app: "",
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
        app: "",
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
        app: "",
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
        // On Windows that of its maker, which needs no Node: who has only the app may not have it.
        install: if cfg!(windows) {
            "powershell -ExecutionPolicy ByPass -c \"irm https://chatgpt.com/codex/install.ps1 | iex\""
        } else {
            "npm install -g @openai/codex"
        },
        from: "developers.openai.com/codex",
        app: "",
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
    /// The makers of whom only the app is here, by their ids, and what helps then.
    pub only_apps: Vec<(&'static str, &'static str)>,
    /// Where programs are, for the agent too: many are scripts that look for node.
    places: Vec<PathBuf>,
}

impl Found {
    /// `own` is the line of a program that the person has named. Looks only in the folders of `only`, if it names some,
    /// and for apps then only in the folder `apps` beside the first one.
    pub fn look(own: &str, only: Option<&[PathBuf]>) -> Found {
        // Tests must never find an agent of the person who runs them.
        let named = std::env::var_os("BONEKIT_EDITOR_PROGRAMS");
        let (places, apps) = match (only, named) {
            (Some(only), _) => (
                only.to_vec(),
                only.first().map(|p| Apps {
                    folder: p.with_file_name("apps"),
                    codex: None,
                }),
            ),
            (_, Some(only)) => (std::env::split_paths(&only).collect(), None),
            _ => (places(), apps()),
        };
        let mut out = Found {
            bonekit: find("bonekit", &places),
            ..Default::default()
        };
        out.places = places;
        let path = out.path();
        for maker in &MAKERS {
            let itself = find(maker.program, &out.places);
            let adapter = || find(maker.adapter?, &out.places);
            let mut sign_in = maker.sign_in.to_string();
            let (program, speaks) = match itself {
                Some(program) => (program, maker.speaks),
                None => match adapter() {
                    Some(program) => (program, Speaks::Acp),
                    // Last, because one that the person has installed themselves comes first.
                    None => match in_app(maker, apps.as_ref(), acp::starts) {
                        InApp::Program(program) => {
                            sign_in = line_of(&program, "login");
                            (program, maker.speaks)
                        }
                        InApp::Help(help) => {
                            out.only_apps.push((maker.id, help));
                            continue;
                        }
                        InApp::Nothing => continue,
                    },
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
                sign_in,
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

    /// What helps where only the app of this maker is here.
    pub fn only_app(&self, id: &str) -> Option<&'static str> {
        self.only_apps.iter().find(|a| a.0 == id).map(|a| a.1)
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

/// What the app of a maker brings.
#[derive(Debug, PartialEq)]
enum InApp {
    Nothing,
    /// The agent itself, with the sign-in of the app.
    Program(PathBuf),
    /// Nothing that can be used, and what helps.
    Help(&'static str),
}

/// Where the apps of a computer lie that are looked at.
struct Apps {
    /// %LOCALAPPDATA% on Windows, and the root on a Mac.
    folder: PathBuf,
    /// The Codex in the package of its app on Windows.
    codex: Option<PathBuf>,
}

fn apps() -> Option<Apps> {
    let folder = match std::env::consts::OS {
        "windows" => PathBuf::from(std::env::var_os("LOCALAPPDATA")?),
        "macos" => "/".into(),
        _ => return None,
    };
    #[cfg(windows)]
    let codex = package(CODEX_APP).map(|p| inside(&p, "app/resources/codex.exe"));
    #[cfg(not(windows))]
    let codex = None;
    Some(Apps { folder, codex })
}

/// The app of Codex for Windows, which is called ChatGPT today: the name of its package, which never changes.
const CODEX_APP: &str = "OpenAI.Codex_2p2nqsd0c76g0";

/// Where Windows has put a package, if this person has it.
#[cfg(windows)]
fn package(family: &str) -> Option<PathBuf> {
    use windows_sys::Win32::Storage::Packaging::Appx::{
        GetPackagePathByFullName, GetPackagesByPackageFamily,
    };
    let family: Vec<u16> = family.encode_utf16().chain([0]).collect();
    // One is there at a time. The names are pointers into the text.
    let (mut count, mut names) = (8, [std::ptr::null_mut(); 8]);
    let (mut size, mut text) = (4096, [0u16; 4096]);
    let (mut long, mut path) = (1024, [0u16; 1024]);
    // SAFETY: the name ends with a zero, and each number is the size of what stands behind it.
    let failed = unsafe {
        let family = family.as_ptr();
        let (names, text) = (names.as_mut_ptr(), text.as_mut_ptr());
        GetPackagesByPackageFamily(family, &mut count, names, &mut size, text)
    };
    if failed != 0 || count == 0 {
        return None;
    }
    // SAFETY: Windows has just written this name, and `text` is still there.
    let failed = unsafe { GetPackagePathByFullName(names[0], &mut long, path.as_mut_ptr()) };
    let path = path.split(|c| *c == 0).next()?;
    (failed == 0).then(|| String::from_utf16_lossy(path).into())
}

/// Looks at the app of a maker of whom there is no program. On a Mac the Codex in the app of ChatGPT is one, see
/// [`places`].
fn in_app(maker: &Maker, apps: Option<&Apps>, starts: impl Fn(&Path) -> bool) -> InApp {
    let Some(apps) = apps else {
        return InApp::Nothing;
    };
    if maker.speaks == Speaks::Codex {
        return codex_in_app(apps, starts);
    }
    match !maker.app.is_empty() && inside(&apps.folder, maker.app).exists() {
        true => InApp::Help("Only its app is here. Bonekit needs the command line version too:"),
        false => InApp::Nothing,
    }
}

/// The app starts the Codex in its package, which Windows does not let everybody do on every computer. Many versions of
/// it therefore put a copy into a folder of the person, each version in a folder of its own. One that begins with a dot
/// is not finished.
fn codex_in_app(apps: &Apps, starts: impl Fn(&Path) -> bool) -> InApp {
    let copies = std::fs::read_dir(inside(&apps.folder, "OpenAI/Codex/bin"));
    let mut copies: Vec<_> = copies
        .into_iter()
        .flatten()
        .flatten()
        .filter(|f| !f.file_name().to_string_lossy().starts_with('.'))
        .map(|f| f.path().join("codex.exe"))
        .filter_map(|f| {
            let about = std::fs::metadata(&f).ok().filter(|about| about.is_file())?;
            // When it was put there. The date of its last change is that of its maker.
            Some((about.created().or(about.modified()).ok()?, f))
        })
        .collect();
    copies.sort();
    let copies = copies.into_iter().rev().map(|(_, f)| f);
    let mut all = apps.codex.clone().into_iter().chain(copies);
    if let Some(program) = all.find(|f| starts(f)) {
        return InApp::Program(program);
    }
    // Windows makes this folder for the app and takes it away with it.
    match inside(&apps.folder, "Packages").join(CODEX_APP).is_dir() {
        true => InApp::Help("Windows blocks the Codex of its app. Install another one:"),
        false => InApp::Nothing,
    }
}

/// A line for a terminal that starts this program. PowerShell needs the sign before a name in quotes.
fn line_of(program: &Path, word: &str) -> String {
    let program = program.display().to_string();
    match program.contains(' ') {
        true => format!("& \"{program}\" {word}"),
        false => format!("{program} {word}"),
    }
}

/// A place in a folder, with the separators of this system.
fn inside(folder: &Path, place: &str) -> PathBuf {
    place.split('/').fold(folder.into(), |p, name| p.join(name))
}

/// Where the installers and the package managers of Windows put programs, as they say themselves. Most of them are in the
/// search path too, but not all of them always.
fn places_of_windows(var: impl Fn(&str) -> Option<PathBuf>) -> Vec<PathBuf> {
    let all = [
        // Codex, Antigravity and Cursor.
        ("LOCALAPPDATA", "Programs/OpenAI/Codex/bin"),
        ("LOCALAPPDATA", "agy/bin"),
        ("LOCALAPPDATA", "cursor-agent"),
        ("LOCALAPPDATA", "Microsoft/WinGet/Links"),
        ("ProgramFiles", "WinGet/Links"),
        ("USERPROFILE", "scoop/shims"),
        ("ProgramData", "scoop/shims"),
        ("ProgramData", "chocolatey/bin"),
        ("APPDATA", "npm"),
        ("LOCALAPPDATA", "pnpm/bin"),
        ("LOCALAPPDATA", "pnpm"),
        ("LOCALAPPDATA", "Volta/bin"),
        ("APPDATA", "fnm/aliases/default"),
        ("ProgramFiles", "nodejs"),
    ];
    all.into_iter()
        .filter_map(|(folder, place)| Some(inside(&var(folder)?, place)))
        .collect()
}

/// Puts the values of variables into `%NAME%`, as Windows does. What nobody knows stays as it is.
#[cfg_attr(not(windows), allow(dead_code))]
fn expand(line: &str, var: impl Fn(&str) -> Option<String>) -> String {
    let (mut out, mut rest) = (String::new(), line);
    while let Some((before, after)) = rest.split_once('%') {
        out += before;
        let known = after
            .split_once('%')
            .and_then(|(name, after)| Some((var(name)?, after)));
        match known {
            Some((value, after)) => {
                out += &value;
                rest = after;
            }
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out + rest
}

/// The search path as Windows would give it to a program that starts now. The editor has the one from its own start, and
/// an installer may have come after that.
#[cfg(windows)]
fn path_now() -> Vec<PathBuf> {
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_NOEXPAND, RRF_RT_REG_EXPAND_SZ,
        RRF_RT_REG_SZ, RegGetValueW,
    };
    let read = |root: HKEY, key: &str, name: &str| -> Option<String> {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (key, name) = (wide(key), wide(name));
        // No variable of Windows is longer.
        let mut text = vec![0u16; 32768];
        let mut size = (text.len() * 2) as u32;
        let kinds = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND;
        // SAFETY: both names end with a zero, and `size` is that of `text` in bytes.
        let failed = unsafe {
            RegGetValueW(
                root,
                key.as_ptr(),
                name.as_ptr(),
                kinds,
                std::ptr::null_mut(),
                text.as_mut_ptr().cast(),
                &mut size,
            )
        };
        let text = text.split(|c| *c == 0).next().unwrap_or_default();
        (failed == 0).then(|| String::from_utf16_lossy(text))
    };
    let all = r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment";
    let keys = [
        (HKEY_LOCAL_MACHINE, all),
        (HKEY_CURRENT_USER, "Environment"),
    ];
    let value = |name: &str| {
        keys.iter()
            .rev()
            .find_map(|(root, key)| read(*root, key, name))
    };
    // A variable may be as new as the path, and name another one.
    let known = |name: &str| std::env::var(name).ok();
    let var = |name: &str| {
        value(name)
            .map(|v| expand(&v, known))
            .or_else(|| known(name))
    };
    keys.iter()
        .filter_map(|(root, key)| read(*root, key, "Path"))
        .flat_map(|path| std::env::split_paths(&expand(&path, var)).collect::<Vec<_>>())
        .collect()
}

/// The search path, and where installers put programs. A program that was started from the Dock of a Mac does not get
/// the search path of the terminal.
fn places() -> Vec<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    let own = std::env::current_exe().ok();
    let mut all: Vec<PathBuf> = own
        .iter()
        .filter_map(|p| p.parent())
        .map(Into::into)
        .collect();
    all.extend(var("PATH").iter().flat_map(std::env::split_paths));
    #[cfg(windows)]
    all.extend(path_now());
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
        true => all.extend(places_of_windows(|name| var(name).map(PathBuf::from))),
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

    /// A folder for one test, with a space and a letter that is not in ASCII.
    fn folder_of(test: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("bonekit é {test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn put(folder: &Path, place: &str) -> PathBuf {
        let file = inside(folder, place);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "").unwrap();
        #[cfg(unix)]
        std::fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        file
    }

    #[test]
    fn looks_where_the_installers_of_windows_put_programs() {
        let folder = folder_of("installers");
        let var = |name: &str| (name != "ProgramData").then(|| folder.join(name));
        let places = places_of_windows(var);
        assert!(places.iter().all(|p| p.starts_with(&folder)));
        let end = if cfg!(windows) { ".exe" } else { "" };
        for (place, name) in [
            ("LOCALAPPDATA/Programs/OpenAI/Codex/bin", "codex"),
            ("LOCALAPPDATA/agy/bin", "agy"),
            ("LOCALAPPDATA/cursor-agent", "cursor-agent"),
            ("LOCALAPPDATA/Microsoft/WinGet/Links", "copilot"),
            ("USERPROFILE/scoop/shims", "opencode"),
            ("APPDATA/npm", "gemini"),
        ] {
            assert_eq!(find(name, &places), None);
            let file = put(&folder, &format!("{place}/{name}{end}"));
            assert_eq!(find(name, &places), Some(file));
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn takes_the_codex_of_the_app_that_starts() {
        let folder = folder_of("app");
        let mut apps = Apps {
            folder: folder.clone(),
            codex: None,
        };
        assert_eq!(codex_in_app(&apps, |_| true), InApp::Nothing);
        // By their time and not by their names. The last ones are not finished.
        let all = ["ff00", "1a2b", ".staging-77-x"].map(|name| {
            std::thread::sleep(std::time::Duration::from_millis(30));
            put(&folder, &format!("OpenAI/Codex/bin/{name}/codex.exe"))
        });
        std::fs::create_dir_all(inside(&folder, "OpenAI/Codex/bin/99")).unwrap();
        let program = |file: &PathBuf| InApp::Program(file.clone());
        assert_eq!(codex_in_app(&apps, |_| true), program(&all[1]));
        assert_eq!(codex_in_app(&apps, |f| f != all[1]), program(&all[0]));
        // The one in the package is as new as the app.
        let own = put(&folder, "package/codex.exe");
        apps.codex = Some(own.clone());
        assert_eq!(codex_in_app(&apps, |_| true), program(&own));
        assert_eq!(codex_in_app(&apps, |f| f != own), program(&all[1]));
        assert_eq!(codex_in_app(&apps, |_| false), InApp::Nothing, "it is gone");
        std::fs::create_dir_all(inside(&folder, "Packages").join(CODEX_APP)).unwrap();
        assert!(matches!(codex_in_app(&apps, |_| false), InApp::Help(_)));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn puts_variables_into_a_search_path() {
        let var = |name: &str| (name == "NVM_SYMLINK").then(|| r"C:\nvm4w\nodejs".to_string());
        let path = expand(r"C:\a;%NVM_SYMLINK%;%nobody%\b;100%", var);
        assert_eq!(path, r"C:\a;C:\nvm4w\nodejs;%nobody%\b;100%");
    }

    /// Only where somebody has installed these for it, see tests/agents-on-windows.ps1. Nobody is signed in there, and no
    /// model gets a message.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn finds_what_is_really_installed() {
        let wanted =
            std::env::var("BONEKIT_WANTED").expect("a name and a part of the path of each");
        // editor/.cargo/config.toml keeps the tests away from what is installed.
        // SAFETY: this test runs alone.
        unsafe { std::env::remove_var("BONEKIT_EDITOR_PROGRAMS") };
        let look = || Found::look("", None);
        look();
        std::thread::sleep(std::time::Duration::from_secs(20));
        let found = look();
        for wanted in wanted.split(';') {
            let (id, place) = wanted.split_once('=').unwrap();
            if let Some((_, help)) = found.only_apps.iter().find(|a| a.0 == id) {
                println!("{id}: {help}");
                assert_eq!(place, "app");
                continue;
            }
            let agent = found.agents.iter().find(|a| a.id == id);
            let agent = agent.unwrap_or_else(|| panic!("{id} is not found"));
            let program = agent.program.display().to_string();
            println!(
                "{id}: {program}, signed out: {}, {}",
                agent.signed_out, agent.sign_in
            );
            assert!(program.contains(place), "{program}");
            assert!(agent.signed_out, "{id} says that nobody is signed in");
            // The first words of a conversation, before any account or model has a part in it.
            let folder = folder_of("talk");
            let ctx = eframe::egui::Context::default();
            let mut wire = acp::Wire::start(agent, &folder, found.path(), false, &ctx).unwrap();
            wire.send(
                serde_json::json!({ "id": 1, "method": "initialize", "params": acp::hello() }),
            );
            let begun = std::time::Instant::now();
            let answer = loop {
                match wire.next() {
                    Some(acp::Got::Message(answer)) => break answer,
                    Some(acp::Got::Over) => panic!("{id} ends: {}", wire.last_words()),
                    None => assert!(begun.elapsed().as_secs() < 60, "{id} says nothing"),
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            };
            assert!(answer["result"]["protocolVersion"] == 1, "{answer}");
        }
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
