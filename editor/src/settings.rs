//! What the editor remembers between two starts: into which folder of a game each character is built, the
//! characters that were opened, how the window looks, and the agent.

use std::collections::BTreeMap;
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::stage::Backdrop;

fn file(name: &str) -> Option<PathBuf> {
    Some(folder()?.join(name))
}

/// Whether this is the program that a person has started, and no test or trial of it.
static OWN: AtomicBool = AtomicBool::new(false);

/// Only `main` calls this. Without it nothing here knows the folder of the person, however a test is started.
pub fn of_this_person() {
    OWN.store(true, Ordering::Relaxed);
}

/// Where all of this is kept.
pub fn folder() -> Option<PathBuf> {
    if let Some(folder) = std::env::var_os("BONEKIT_EDITOR_SETTINGS") {
        #[cfg(test)]
        crate::own::settings(std::path::Path::new(&folder));
        return Some(PathBuf::from(folder));
    }
    if !OWN.load(Ordering::Relaxed) {
        return None;
    }
    let var = |name| std::env::var_os(name).map(PathBuf::from);
    let folder = if cfg!(windows) {
        var("APPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")))
    };
    Some(folder?.join("bonekit-editor"))
}

/// One word in a file of its own.
fn word(name: &str) -> Option<String> {
    let text = std::fs::read_to_string(file(name)?).ok()?;
    Some(text.trim().into())
}

fn set_word(name: &str, word: &str) {
    if let Some(file) = file(name) {
        // Nothing is lost when it cannot be remembered.
        let _ = bonekit_core::replace_file(&file, word.as_bytes());
    }
}

/// How large everything in the window is. 1 is the usual size.
pub fn size() -> f32 {
    let size = word("size.txt").and_then(|w| w.parse().ok());
    // What egui itself allows with the keyboard.
    size.filter(|s| (0.2..=5.0).contains(s)).unwrap_or(1.0)
}

pub fn set_size(size: f32) {
    set_word("size.txt", &size.to_string());
}

/// Whether things in the window move by themselves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion {
    /// As the person has told the system.
    System,
    Full,
    Less,
}

pub fn motion() -> Motion {
    match word("motion.txt").as_deref() {
        Some("full") => Motion::Full,
        Some("less") => Motion::Less,
        _ => Motion::System,
    }
}

pub fn set_motion(motion: Motion) {
    let word = match motion {
        Motion::System => "system",
        Motion::Full => "full",
        Motion::Less => "less",
    };
    set_word("motion.txt", word);
}

/// Whether as little as possible moves by itself.
pub fn calm() -> bool {
    match motion() {
        Motion::System => less_motion(),
        Motion::Full => false,
        Motion::Less => true,
    }
}

/// Whether the welcome was there already. Whoever has opened a character needs none.
pub fn welcomed() -> bool {
    word("welcome.txt").is_some() || !recent().is_empty()
}

pub fn set_welcomed() {
    set_word("welcome.txt", "shown");
}

/// The name and the page of the person as they stood on the last piece that they shared.
pub fn maker() -> [String; 2] {
    let text = word("maker.txt").unwrap_or_default();
    let mut lines = text.lines().map(String::from);
    [0, 1].map(|_| lines.next().unwrap_or_default())
}

pub fn set_maker([by, link]: [&str; 2]) {
    set_word("maker.txt", &format!("{by}\n{link}\n"));
}

/// Whether the editor looks once a day for new pieces in the gallery. Nobody has asked for that before they turn it on.
pub fn gallery() -> bool {
    word("gallery.txt").as_deref() == Some("on")
}

pub fn set_gallery(on: bool) {
    set_word("gallery.txt", if on { "on" } else { "off" });
}

/// When it did so last, in seconds since 1970.
pub fn looked_for_gallery() -> u64 {
    let last = word("looked-for-gallery.txt").and_then(|w| w.parse().ok());
    last.unwrap_or(0)
}

pub fn set_looked_for_gallery(now: u64) {
    set_word("looked-for-gallery.txt", &now.to_string());
}

/// The newest version whose news were told here. An editor before v0.1.0-alpha.19 did not write it down.
pub fn told_version() -> Option<String> {
    word("version.txt")
}

pub fn set_told_version(version: &str) {
    set_word("version.txt", version);
}

/// Whether it was not said yet why the window is slow. From then on it was.
pub fn slow_is_news() -> bool {
    let news = word("slow.txt").is_none();
    if news {
        set_word("slow.txt", "said");
    }
    news
}

/// Whether the editor looks for a newer version of itself by itself.
pub fn updates() -> bool {
    word("updates.txt").as_deref() != Some("off")
}

pub fn set_updates(on: bool) {
    set_word("updates.txt", if on { "on" } else { "off" });
}

/// When it did so last, in seconds since 1970.
pub fn looked_for_updates() -> u64 {
    let last = word("looked-for-updates.txt").and_then(|w| w.parse().ok());
    last.unwrap_or(0)
}

pub fn set_looked_for_updates(now: u64) {
    set_word("looked-for-updates.txt", &now.to_string());
}

/// The characters that were opened, the last one first. What is gone is left out.
pub fn recent() -> Vec<PathBuf> {
    paths("recent.txt")
}

/// The folders that were opened, whether a character in them was or not, the last one first.
pub fn folders() -> Vec<PathBuf> {
    paths("folders.txt")
}

fn paths(name: &str) -> Vec<PathBuf> {
    let text = file(name).and_then(|f| std::fs::read_to_string(f).ok());
    let text = text.unwrap_or_default();
    let all = text.lines().map(PathBuf::from);
    all.filter(|p| p.exists()).collect()
}

pub fn set_recent(recent: &[PathBuf]) {
    set_paths("recent.txt", recent);
}

pub fn set_folders(folders: &[PathBuf]) {
    set_paths("folders.txt", folders);
}

fn set_paths(name: &str, paths: &[PathBuf]) {
    let lines = paths.iter().map(|p| format!("{}\n", p.display()));
    set_word(name, &lines.collect::<String>());
}

/// The list of open characters belongs to one editor at a time, for as long as this lives.
pub struct Holds(Option<File>);

/// Gives nothing while another editor has the list. The system lets go of it for an editor that crashes.
pub fn hold_tabs() -> Option<Holds> {
    let file = folder().and_then(|folder| {
        std::fs::create_dir_all(&folder).ok()?;
        File::create(folder.join("tabs.lock")).ok()
    });
    match file.as_ref().map(File::try_lock) {
        Some(Err(TryLockError::WouldBlock)) => None,
        // Where nothing can be locked, each editor is the only one.
        _ => Some(Holds(file)),
    }
}

impl Drop for Holds {
    fn drop(&mut self) {
        // By name, because a program that starts at this moment may still have a copy of the open file.
        let _ = self.0.as_ref().map(File::unlock);
    }
}

/// Which of the editors that have a folder open at the same moment this one is, for as long as it lives. The first one
/// that is free, counted from 0.
pub struct Place {
    pub number: usize,
    holds: Holds,
}

impl Place {
    /// For an editor that writes nothing more here but has not ended yet.
    pub fn let_go(&mut self) {
        self.holds = Holds(None);
    }
}

/// The file whose lock says so. It lies here and not in the folder of the character, which may be somebody's project,
/// and stays, because another editor may be about to lock it. The name has to be the same in every version.
fn lock_of(path: &Path, number: usize) -> Option<PathBuf> {
    let bytes = path.as_os_str().as_encoded_bytes();
    // FNV-1a.
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    });
    file(&format!("open/{hash:016x}-{number}.lock"))
}

/// Gives nothing while another editor has this place. A lock is the system's: it goes with the process that holds it, also
/// in a crash and when the computer is switched off, and no other process ever inherits it with a number.
pub fn hold_place(path: &Path, number: usize) -> Option<Place> {
    let file = lock_of(path, number).and_then(|file| {
        std::fs::create_dir_all(file.parent()?).ok()?;
        let mut open = File::options();
        open.write(true).create(true).truncate(false);
        open.open(file).ok()
    });
    match file.as_ref().map(File::try_lock) {
        Some(Err(TryLockError::WouldBlock)) => None,
        // Where nothing can be locked, each editor is the only one.
        _ => Some(Place {
            number,
            holds: Holds(file),
        }),
    }
}

/// The first free place at a folder.
pub fn hold_folder(path: &Path) -> Place {
    let mut all = (0..).filter_map(|number| hold_place(path, number));
    all.next().expect("only as many are taken as editors run")
}

/// Whether an editor has this folder open, other than the one at this place.
pub fn is_open(path: &Path, but: Option<usize>) -> bool {
    other_places(path, but).any(|number| hold_place(path, number).is_none())
}

/// The places that an editor has had at this folder at some time, without this one.
fn other_places(path: &Path, but: Option<usize>) -> impl Iterator<Item = usize> {
    // The first free place is taken each time, so the files have no gap.
    let known = (0..).take_while(|n| lock_of(path, *n).is_some_and(|file| file.exists()));
    known.filter(move |n| Some(*n) != but)
}

/// The second lock of an editor at a folder, which it has while an agent works on the files there.
fn work_of(path: &Path, number: usize) -> Option<PathBuf> {
    lock_of(path, number).map(|file| file.with_extension("works"))
}

/// Says to the other editors at this folder that an agent works on it, for as long as this lives.
pub fn hold_work(path: &Path, number: usize) -> Holds {
    let file = work_of(path, number).and_then(|file| File::create(file).ok());
    // Another editor that only looks has it for a moment.
    Holds(file.filter(|f| f.lock().is_ok()))
}

/// Whether an agent works on this folder in another editor than the one at this place.
pub fn is_worked_on(path: &Path, but: usize) -> bool {
    other_places(path, Some(but)).any(|number| {
        let file = work_of(path, number).and_then(|file| File::open(file).ok());
        // The lock goes with the file at the end of this.
        file.is_some_and(|f| matches!(f.try_lock(), Err(TryLockError::WouldBlock)))
    })
}

/// The characters that were open when the editor ended, in the order of their tabs, and which of them was in view.
pub fn tabs() -> (Vec<PathBuf>, Option<PathBuf>) {
    let text = file("tabs.txt").and_then(|f| std::fs::read_to_string(f).ok());
    let text = text.unwrap_or_default();
    let all = |kind: &str| -> Vec<PathBuf> {
        let lines = text.lines().filter_map(|l| l.split_once('\t'));
        let lines = lines.filter(|l| l.0 == kind).map(|l| PathBuf::from(l.1));
        lines.filter(|p| p.exists()).collect()
    };
    (all("open"), all("view").pop())
}

pub fn set_tabs(open: &[&Path], view: Option<&Path>) {
    let line = |kind: &str, path: &Path| format!("{kind}\t{}\n", path.display());
    let mut text: String = open.iter().map(|p| line("open", p)).collect();
    text.extend(view.map(|p| line("view", p)));
    set_word("tabs.txt", &text);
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

/// Whether the pointers of an agent at work are shown. None if nobody has said so.
pub fn agent() -> Option<bool> {
    let text = std::fs::read_to_string(file("agent-at-work.txt")?).ok()?;
    Some(text.trim() != "hidden")
}

pub fn set_agent(shown: bool) {
    let text = if shown { "shown" } else { "hidden" };
    if let Some(file) = file("agent-at-work.txt") {
        // Nothing is lost when it cannot be remembered.
        let _ = bonekit_core::replace_file(&file, text.as_bytes());
    }
}

/// Whether each move in the list has its small picture.
pub fn moves() -> bool {
    let text = file("pictures-of-moves.txt").and_then(|f| std::fs::read_to_string(f).ok());
    text.as_deref().map(str::trim) != Some("hidden")
}

pub fn set_moves(shown: bool) {
    let text = if shown { "shown" } else { "hidden" };
    if let Some(file) = file("pictures-of-moves.txt") {
        // Nothing is lost when it cannot be remembered.
        let _ = bonekit_core::replace_file(&file, text.as_bytes());
    }
}

/// Whether the person has asked the system for less motion. What the system said holds for a second, because windows ask
/// in every frame and on Linux the answer is in files.
pub fn less_motion() -> bool {
    static SAID: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    let mut said = SAID.lock().expect("nobody fails while holding it");
    for_a_second(&mut said, Instant::now(), system_has_less_motion)
}

fn for_a_second(
    said: &mut Option<(Instant, bool)>,
    now: Instant,
    ask: impl FnOnce() -> bool,
) -> bool {
    match *said {
        Some((at, less)) if now.duration_since(at) < Duration::from_secs(1) => less,
        _ => said.insert((now, ask())).1,
    }
}

fn system_has_less_motion() -> bool {
    #[cfg(target_os = "macos")]
    {
        let space = objc2_app_kit::NSWorkspace::sharedWorkspace();
        space.accessibilityDisplayShouldReduceMotion()
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
        };
        let mut moves: i32 = 1;
        // SAFETY: this question writes one BOOL, for which there is room.
        let told = unsafe {
            SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut moves).cast(), 0)
        };
        told != 0 && moves == 0
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let var = |name| std::env::var_os(name).map(PathBuf::from);
        let folder = var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")));
        let says = |version: &str| {
            let file = folder.as_ref()?.join(version).join("settings.ini");
            Some(no_animations(&std::fs::read_to_string(file).ok()?))
        };
        ["gtk-4.0", "gtk-3.0"]
            .into_iter()
            .filter_map(says)
            .any(|n| n)
    }
}

/// In the settings of GTK, where desktops on Linux write it down.
#[cfg(any(test, not(any(target_os = "macos", windows))))]
fn no_animations(text: &str) -> bool {
    let mut lines = text.lines().filter_map(|l| l.split_once('='));
    lines.any(|(name, value)| {
        name.trim() == "gtk-enable-animations" && ["false", "0"].contains(&value.trim())
    })
}

/// Whether the chat is in view.
pub fn dock() -> bool {
    let text = file("dock.txt").and_then(|f| std::fs::read_to_string(f).ok());
    text.as_deref().map(str::trim) != Some("hidden")
}

pub fn set_dock(shown: bool) {
    let text = if shown { "shown" } else { "hidden" };
    if let Some(file) = file("dock.txt") {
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
    /// The model that was chosen, for each agent that had a choice.
    pub models: BTreeMap<String, String>,
    /// The last conversation about each character with each agent: the agent, the name that it gave to the conversation,
    /// and the folder. The agent keeps what was said. After the name of Bonekit AI stands a word for the account,
    /// which says nothing about the person.
    pub talks: Vec<[String; 3]>,
    /// When the last message of each of these has ended: the agent, the second, and the folder.
    pub lasts: Vec<[String; 3]>,
}

/// More would make the file long for nothing.
const MOST_TALKS: usize = 100;

impl Chat {
    pub fn talk(&self, agent: &str, folder: &str) -> Option<&str> {
        let mut all = self.talks.iter();
        all.find(|t| t[0] == agent && t[2] == folder)
            .map(|t| &t[1][..])
    }

    /// When its last message has ended, in seconds since 1970. None if nobody knows.
    pub fn last(&self, agent: &str, folder: &str) -> Option<u64> {
        let mut all = self.lasts.iter();
        let one = all.find(|t| t[0] == agent && t[2] == folder)?;
        one[1].parse().ok()
    }

    /// Takes the newest one, or forgets it with None.
    pub fn set_talk(&mut self, agent: &str, folder: &str, talk: Option<&str>) {
        let other = |t: &[String; 3]| t[0] != agent || t[2] != folder;
        self.talks.retain(other);
        self.lasts.retain(other);
        if let Some(talk) = talk {
            self.talks
                .insert(0, [agent, talk, folder].map(String::from));
            self.talks.truncate(MOST_TALKS);
            self.lasts
                .insert(0, [agent, &now().to_string(), folder].map(String::from));
            self.lasts.truncate(MOST_TALKS);
        }
    }
}

/// In seconds since 1970.
pub fn now() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.map_or(0, |d| d.as_secs())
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
            "model" => out
                .models
                .extend(value.split_once('\t').map(|(a, m)| (a.into(), m.into()))),
            "talk" | "last" => {
                let parts: Vec<String> = value.splitn(3, '\t').map(String::from).collect();
                let all = match name {
                    "talk" => &mut out.talks,
                    _ => &mut out.lasts,
                };
                all.extend(<[String; 3]>::try_from(parts).ok());
            }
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
    text.extend(
        chat.models
            .iter()
            .map(|(a, m)| format!("model\t{a}\t{m}\n")),
    );
    text.extend(
        chat.talks
            .iter()
            .map(|t| format!("talk\t{}\n", t.join("\t"))),
    );
    text.extend(
        chat.lasts
            .iter()
            .map(|t| format!("last\t{}\n", t.join("\t"))),
    );
    if let Some(file) = file("chat.txt") {
        // Nothing is lost when it cannot be remembered.
        let _ = bonekit_core::replace_file(&file, text.as_bytes());
    }
}

/// Every character that is built into a game, with the folder there. One line each, with a tab between them.
pub fn games() -> Vec<(String, String)> {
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
    let mut known = games().into_iter().filter(|(c, _)| *c == character);
    // A folder that is gone must not come back by itself.
    known
        .next()
        .map(|(_, g)| PathBuf::from(g))
        .filter(|g| g.is_dir())
}

pub fn set_game_of(character: &Path, game: Option<&Path>) -> std::io::Result<()> {
    let character = character.to_string_lossy().to_string();
    // Two that change the list at once would each write it without the other's line.
    let lock = folder().and_then(|folder| {
        std::fs::create_dir_all(&folder).ok()?;
        File::create(folder.join("games.lock")).ok()
    });
    let _ = lock.as_ref().map(File::lock);
    let mut all = games();
    all.retain(|(c, _)| *c != character);
    all.extend(game.map(|g| (character, g.to_string_lossy().to_string())));
    let lines = all.iter().map(|(c, g)| format!("{c}\t{g}\n"));
    let Some(file) = file("games.txt") else {
        return Ok(());
    };
    bonekit_core::replace_file(&file, lines.collect::<String>().as_bytes())
}

/// Where drawings lie that have no name yet, each in a folder of its own.
fn drafts_folder() -> Option<PathBuf> {
    Some(folder()?.join("drawings"))
}

/// Whether a drawing has no name yet.
pub fn is_draft(path: &Path) -> bool {
    let home = drafts_folder().map(|f| f.canonicalize().unwrap_or(f));
    path.parent().is_some() && path.parent() == home.as_deref()
}

/// Such drawings that are still there.
pub fn drafts() -> Vec<PathBuf> {
    let home = drafts_folder().map(|f| f.canonicalize().unwrap_or(f));
    let all = home.and_then(|f| std::fs::read_dir(f).ok());
    let all = all.into_iter().flatten().flatten().map(|e| e.path());
    let mut all: Vec<PathBuf> = all.filter(|p| p.join("drawing.svg").is_file()).collect();
    all.sort();
    all
}

/// Makes the folder for a new one with this in it. It is called so, or with a number behind it.
pub fn new_draft(first: &str, drawing: &str) -> Result<PathBuf, String> {
    let home = drafts_folder()
        .ok_or("There is no folder for the settings, where a drawing without a name lies")?;
    let trouble =
        |e: std::io::Error| format!("A new drawing cannot be made in {}: {e}", home.display());
    std::fs::create_dir_all(&home).map_err(trouble)?;
    let more = (2..).map(|n| format!("{first}-{n}"));
    for name in std::iter::once(first.to_string()).chain(more) {
        let folder = home.join(name);
        // Another window may take the same name in this moment.
        match std::fs::create_dir(&folder) {
            Ok(()) => {
                std::fs::write(folder.join("drawing.svg"), drawing).map_err(trouble)?;
                return Ok(folder);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(trouble(e)),
        }
    }
    unreachable!("there is always another number")
}

#[cfg(test)]
mod game_tests {
    use std::path::PathBuf;

    #[test]
    fn two_at_once_both_stay_in_the_list() {
        let names: Vec<String> = (0..64).map(|i| format!("/at-once/{i}")).collect();
        std::thread::scope(|all| {
            for some in names.chunks(8) {
                all.spawn(move || {
                    for name in some {
                        super::set_game_of(&PathBuf::from(name), Some("/game".as_ref())).unwrap();
                    }
                });
            }
        });
        let known = super::games();
        for name in &names {
            assert!(known.iter().any(|(c, _)| c == name), "{name} was lost");
            super::set_game_of(&PathBuf::from(name), None).unwrap();
        }
    }
}

#[cfg(test)]
mod motion_tests {
    use super::{Duration, Instant};

    #[test]
    fn asks_the_system_once_in_a_second() {
        let (start, mut said, mut asked) = (Instant::now(), None, 0);
        for frame in 0..180 {
            let now = start + Duration::from_millis(16) * frame;
            assert!(super::for_a_second(&mut said, now, || {
                asked += 1;
                true
            }));
        }
        assert_eq!(asked, 3);
    }

    #[test]
    fn reads_whether_a_desktop_moves_less() {
        let reads = super::no_animations;
        assert!(reads("[Settings]\ngtk-enable-animations=false\n"));
        assert!(reads("gtk-enable-animations = 0"));
        assert!(!reads(
            "[Settings]\ngtk-enable-animations=true\ngtk-theme-name=0"
        ));
        assert!(!reads(""));
    }
}
