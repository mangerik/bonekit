//! A newer version of the editor: whether there is one, fetching it, and putting it in the place of the old one.
//!
//! What there is stands in one small file at a fixed address, signed with a key of its own: the version, and the size and
//! the SHA-256 of each file. It names no address. The files lie at the releases of Bonekit, and nowhere else. Nothing
//! about the person or their drawings is sent, not even which version they have.
//!
//! Everything that can fail is done while the old editor is still open. Only then is it asked to close, and whatever
//! happens after that, the old or the new version starts.

// The rest of Bonekit starts no programs, see clippy.toml. Here they are those of the system, our installer and the editor.
#![allow(clippy::disallowed_types)]

use std::fs::{File, OpenOptions, create_dir_all, remove_dir_all, remove_file, rename, write};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use aws_lc_rs::digest::{Context, SHA256};
use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};
use serde_json::{Value, json};
use ureq::config::AutoHeaderValue;
use ureq::http::Uri;

use crate::gateway::fail;
use crate::say;

const FORM: &str = "bonekit-update 1";
const OWN: &str = env!("CARGO_PKG_VERSION");

/// Where the description lies, and the folder with the releases. They are fixed when this program is built, so nothing on
/// the computer of a person can change them. Only the tests build it with others, and then `--version` says so.
const FROM: &str = told(
    option_env!("BONEKIT_UPDATE_FROM"),
    "https://bonekit.com/update.txt",
);
const RELEASES: &str = told(
    option_env!("BONEKIT_UPDATE_RELEASES"),
    "https://github.com/mangerik/bonekit/releases/download",
);
/// The public halves of the two keys. One signs, the other lies apart for the day on which the first is lost or stolen.
const KEYS: &str = told(
    option_env!("BONEKIT_UPDATE_KEYS"),
    "b4f7453e4ae333d9e6828a7a0b65869aa155aca559966c246ff4dcaa38493fff 121348295f4c739c70efe5c790c2a5d46061ca2e36d6b01f21da1ba0fd3b9ab2",
);
/// Who has to have signed the app for macOS. "-" only in a build for the tests.
#[cfg(target_os = "macos")]
const TEAM: &str = told(option_env!("BONEKIT_UPDATE_TEAM"), "JULML24AVT");

const fn told(test: Option<&'static str>, own: &'static str) -> &'static str {
    match test {
        Some(test) => test,
        None => own,
    }
}

/// Behind the version, in a program that was built for the tests.
pub fn note() -> String {
    match FROM == "https://bonekit.com/update.txt" {
        true => String::new(),
        false => format!(" (for tests: asks {FROM} for updates)"),
    }
}

/// The description is much shorter, and no file of ours is near this.
const MOST_WORDS: u64 = 64 * 1024;
const MOST_BYTES: u64 = 500_000_000;
/// So long nothing may come before the line counts as cut.
const SILENCE: Duration = Duration::from_secs(20);

/// The files of a release that hold an editor for this computer.
const HERE: &[&str] = match (cfg!(target_os = "macos"), cfg!(windows)) {
    (true, _) if cfg!(target_arch = "aarch64") => &["bonekit-editor-macos-arm64.dmg"],
    (true, _) => &["bonekit-editor-macos-intel.dmg"],
    (_, true) => &["bonekit-editor-windows-x64-setup.exe"],
    _ if cfg!(target_arch = "x86_64") => &[
        "bonekit-editor-linux-x64.deb",
        "bonekit-editor-linux-x64.tar.gz",
    ],
    _ => &[],
};

/// 0.1.0-alpha.16 comes before 0.1.0-alpha.17, and all of them before 0.1.0. Anything else is no version: it becomes a
/// part of an address.
fn order(version: &str) -> Option<([u32; 3], bool, &str, u32)> {
    let number = |n: &str| {
        let plain = n.len() <= 6 && n.bytes().all(|b| b.is_ascii_digit()) && !n.is_empty();
        plain.then(|| n.parse().ok()).flatten()
    };
    let (main, before) = match version.split_once('-') {
        Some((main, before)) => (main, Some(before)),
        None => (version, None),
    };
    let mut parts = main.split('.').map(number);
    let main = [parts.next()??, parts.next()??, parts.next()??];
    if parts.next().is_some() {
        return None;
    }
    let Some(before) = before else {
        return Some((main, true, "", 0));
    };
    let (word, n) = before.split_once('.')?;
    let known = ["alpha", "beta", "rc"].contains(&word);
    Some((main, false, word, number(n).filter(|_| known)?))
}

fn is_newer(version: &str) -> bool {
    order(version).is_some_and(|new| Some(new) > order(OWN))
}

/// What the description says about the file for this copy of the editor.
#[derive(Debug, PartialEq)]
struct Entry {
    file: String,
    bytes: u64,
    sum: String,
}

#[derive(Debug, PartialEq)]
struct News {
    version: String,
    entry: Option<Entry>,
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let pairs = text.as_bytes().chunks(2);
    let byte = |pair: &[u8]| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok();
    (text.len().is_multiple_of(2) && text.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| pairs.map(byte).collect())
        .flatten()
}

/// Reads a description that one of these keys has signed. `file` is the one that this copy came from.
fn read(text: &[u8], keys: &str, file: Option<&str>) -> Result<News, Value> {
    let bad = |why: &str| {
        let text = format!("What was said about a new version is not from Bonekit: {why}.");
        fail("not_from_bonekit", &text)
    };
    let text = std::str::from_utf8(text).map_err(|_| bad("it is no text"))?;
    let mut parts = text.splitn(3, '\n');
    let (form, sign, body) = (parts.next(), parts.next(), parts.next());
    if form != Some(FORM) {
        return Err(bad("it has another form"));
    }
    let (sign, body) = sign.zip(body).ok_or_else(|| bad("it is not whole"))?;
    let sign = unhex(sign).ok_or_else(|| bad("its signature is none"))?;
    let signed = format!("{FORM}\n{body}");
    let by = |key: &str| {
        unhex(key).is_some_and(|key| {
            let key = UnparsedPublicKey::new(&ED25519, key);
            key.verify(signed.as_bytes(), &sign).is_ok()
        })
    };
    if !keys.split(' ').any(by) {
        return Err(bad("nobody of us has signed it"));
    }
    let said: Value = serde_json::from_str(body).map_err(|_| bad("it cannot be read"))?;
    let version = said["version"].as_str().filter(|v| order(v).is_some());
    let version = version
        .ok_or_else(|| bad("it names no version"))?
        .to_string();
    let entry = file.and_then(|file| {
        let one = &said["files"][file];
        let sum = one["sha256"].as_str()?.to_string();
        let bytes = one["bytes"].as_u64()?;
        let fine = sum.len() == 64 && (1..MOST_BYTES).contains(&bytes);
        let file = file.to_string();
        fine.then_some(Entry { file, bytes, sum })
    });
    Ok(News { version, entry })
}

/// The copy of the editor that is to be replaced.
struct Place {
    /// The program of the editor itself.
    editor: PathBuf,
    /// The file of the release that it came from. None for one that somebody has built, or a distribution: that one is
    /// not ours to replace.
    file: Option<&'static str>,
}

impl Place {
    fn new(editor: &Path) -> Place {
        let editor = std::fs::canonicalize(editor).unwrap_or(editor.into());
        // tools/pack-editor.sh puts it there.
        let mark = match cfg!(target_os = "macos") {
            true => "../Resources/update.txt",
            false => "update.txt",
        };
        let mark = std::fs::read_to_string(editor.with_file_name(mark)).unwrap_or_default();
        let file = HERE.iter().copied().find(|f| *f == mark.trim());
        Place { editor, file }
    }

    fn folder(&self) -> &Path {
        self.editor.parent().unwrap_or(Path::new("."))
    }

    /// The app of macOS as a whole.
    #[cfg(target_os = "macos")]
    fn app(&self) -> Option<&Path> {
        let app = self.folder().parent()?.parent()?;
        app.extension().is_some_and(|e| e == "app").then_some(app)
    }

    /// Why it cannot be replaced where it lies, and what to do.
    fn trouble(&self) -> Option<String> {
        #[cfg(target_os = "macos")]
        {
            let home = self.app().and_then(Path::parent);
            let path = self.editor.to_string_lossy();
            if path.contains("/AppTranslocation/") {
                return Some("Drag Bonekit Editor into your Applications folder and open it from there. Then it can update itself.".into());
            }
            let Some(home) = home else {
                return Some(
                    "This copy lies in no app. Fetch the new version from bonekit.com.".into(),
                );
            };
            if may_write(home) {
                return None;
            }
            // It lies beside the app in there.
            if home.join("Applications").is_symlink() {
                return Some("This copy runs from the disk image. Drag it into your Applications folder and open it from there. Then it can update itself.".into());
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            if self.is_deb() {
                let asks = Path::new("/usr/bin/pkexec").is_file();
                return (!asks).then(|| "This system has no way to ask for your password. Fetch the .deb from bonekit.com and install it with sudo apt install.".into());
            }
            if may_write(self.folder()) {
                return None;
            }
        }
        Some("Bonekit lies in a folder that you may not change. Fetch the new version from bonekit.com, or ask whoever looks after this computer.".into())
    }

    #[cfg(not(target_os = "macos"))]
    fn is_deb(&self) -> bool {
        self.file.is_some_and(|f| f.ends_with(".deb"))
    }
}

/// Tries it, because no list of rights tells the whole truth.
fn may_write(folder: &Path) -> bool {
    let probe = folder.join(format!(".bonekit-update-{}", std::process::id()));
    std::fs::create_dir(&probe).is_ok() && std::fs::remove_dir(&probe).is_ok()
}

/// What was fetched, and the description that it belongs to.
pub struct Updates {
    folder: PathBuf,
    place: Place,
}

impl Updates {
    pub fn new(folder: PathBuf, editor: &str) -> Updates {
        let place = Place::new(Path::new(editor));
        Updates { folder, place }
    }

    fn description(&self) -> PathBuf {
        self.folder.join("description.txt")
    }

    /// What was said last, with its signature looked at once more.
    fn last(&self) -> Option<News> {
        let text = std::fs::read(self.description()).ok()?;
        let news = read(&text, KEYS, self.place.file).ok()?;
        is_newer(&news.version).then_some(news)
    }

    fn target(&self, news: &News, entry: &Entry) -> PathBuf {
        self.folder.join(format!("{}-{}", news.version, entry.file))
    }

    fn is_here(&self, news: &News, entry: &Entry) -> bool {
        let file = self.target(news, entry);
        let size = std::fs::metadata(&file).map(|m| m.len()).ok();
        size == Some(entry.bytes) && sum_of(&file).is_ok_and(|sum| sum == entry.sum)
    }

    /// Asks the address, or with `known` only what was said last, without the network.
    pub fn look(&self, known: bool) -> Result<(), Value> {
        if !known {
            let text = words(FROM)?;
            let news = read(&text, KEYS, self.place.file)?;
            if is_newer(&news.version) {
                create_dir_all(&self.folder).map_err(|_| cannot_keep())?;
                let new = self.folder.join("description.new");
                write(&new, &text).map_err(cannot_write)?;
                rename(&new, self.description()).map_err(cannot_write)?;
            } else {
                let _ = remove_file(self.description());
            }
        }
        let Some(news) = self.last() else {
            // The one that was fetched is the one that runs by now.
            let _ = remove_dir_all(&self.folder);
            say("no_news", json!({}));
            return Ok(());
        };
        self.tidy(&news);
        // One that is not ours is only told of the news, and so is one for which there is no file this time.
        let ours = news.entry.as_ref();
        say(
            "news",
            json!({
                "version": news.version,
                "bytes": ours.map(|e| e.bytes),
                "here": ours.is_some_and(|e| self.is_here(&news, e)),
                "trouble": ours.and_then(|_| self.place.trouble()),
            }),
        );
        Ok(())
    }

    /// Files of a version that nobody wants any more.
    fn tidy(&self, news: &News) {
        for old in std::fs::read_dir(&self.folder)
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = old.file_name();
            let name = name.to_string_lossy();
            let version = HERE.iter().find_map(|f| {
                let name = name.strip_suffix(".part").unwrap_or(&name);
                name.strip_suffix(f)?.strip_suffix('-')
            });
            if version.is_some_and(|v| v != news.version) {
                let _ = remove_file(old.path());
            }
        }
    }

    /// Goes on where an earlier one has stopped.
    pub fn fetch(&self) -> Result<(), Value> {
        let news = self.last().ok_or_else(no_news)?;
        let entry = news.entry.as_ref().ok_or_else(no_news)?;
        let lock = File::create(self.folder.join("fetching.lock")).map_err(cannot_write)?;
        if lock.try_lock().is_err() {
            let text = "Another window of Bonekit is fetching it already.";
            return Err(fail("already_fetching", text));
        }
        if !self.is_here(&news, entry) {
            let target = self.target(&news, entry);
            let part = self
                .folder
                .join(format!("{}-{}.part", news.version, entry.file));
            let address = format!("{RELEASES}/v{}/{}", news.version, entry.file);
            download(&address, &part, entry.bytes)?;
            if sum_of(&part).map_err(cannot_write)? != entry.sum {
                let _ = remove_file(&part);
                let text = "What was fetched is not what Bonekit has published. It was thrown away, and nothing was changed.";
                return Err(fail("wrong_file", text));
            }
            rename(&part, &target).map_err(cannot_write)?;
        }
        say("fetched", json!({ "version": news.version }));
        Ok(())
    }

    /// Gets everything ready, says `ready`, and waits for `{"go": true}` and then for the end of the input, which is the
    /// end of the editor. Then it puts the new one in its place and starts it. What came of it goes into `tell`.
    pub fn install(&self, tell: &Path) -> Result<(), Value> {
        let news = self.last().ok_or_else(no_news)?;
        let entry = news.entry.as_ref().ok_or_else(no_news)?;
        if let Some(text) = self.place.trouble() {
            return Err(fail("cannot_replace", &text));
        }
        // Once more, at the last moment: it has lain on the disk since.
        if !self.is_here(&news, entry) {
            let _ = remove_file(self.target(&news, entry));
            let text = "The file of the new version is damaged. Fetch it again.";
            return Err(fail("wrong_file", text));
        }
        let ready = self.prepare(&self.target(&news, entry), &news.version)?;
        say("ready", json!({ "version": news.version }));
        let goes = std::io::stdin()
            .lines()
            .map_while(Result::ok)
            .filter_map(|line| serde_json::from_str::<Value>(&line).ok())
            .fold(false, |_, said| said["go"] == true);
        if !goes {
            ready.leave();
            return Ok(());
        }
        let done = ready
            .replace()
            .and_then(|()| match version_of(&self.place.editor) {
                Some(version) if version == news.version => Ok(()),
                _ => Err("The new version did not take its place.".to_string()),
            });
        let words = match &done {
            Ok(()) => format!("done\n{}\n", news.version),
            Err(why) => format!("failed\n{}\n{why}\n", news.version),
        };
        let _ = write(tell, words);
        self.start_editor();
        if done.is_ok() {
            let _ = remove_dir_all(&self.folder);
        }
        done.map_err(|why| fail("not_replaced", &why))
    }

    fn start_editor(&self) {
        #[cfg(target_os = "macos")]
        if let Some(app) = self.place.app() {
            let mut open = Command::new("/usr/bin/open");
            open.arg("-n");
            // Else it would forget where a test keeps its settings.
            for (name, value) in std::env::vars().filter(|(n, _)| n.starts_with("BONEKIT_")) {
                open.arg("--env").arg(format!("{name}={value}"));
            }
            if quietly(open.arg(app)).status().is_ok_and(|s| s.success()) {
                return;
            }
        }
        let mut editor = Command::new(&self.place.editor);
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut editor, 0);
        if let Some(home) = std::env::home_dir() {
            editor.current_dir(home);
        }
        let _ = quietly(&mut editor).spawn();
    }
}

fn no_news() -> Value {
    fail("no_news", "There is no new version to fetch.")
}

fn cannot_keep() -> Value {
    let text = "The new version cannot be written down on this computer.";
    fail("cannot_keep", text)
}

fn cannot_write(why: std::io::Error) -> Value {
    match why.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => {
            let text = "The disk is full. Make some room and try again.";
            fail("disk_full", text)
        }
        _ => cannot_keep(),
    }
}

fn unreachable() -> Value {
    fail(
        "unreachable",
        "No internet. Bonekit goes on where it stopped.",
    )
}

fn sum_of(file: &Path) -> std::io::Result<String> {
    let (mut file, mut sum) = (File::open(file)?, Context::new(&SHA256));
    let mut piece = vec![0; 256 * 1024];
    loop {
        let n = file.read(&mut piece)?;
        if n == 0 {
            break;
        }
        sum.update(&piece[..n]);
    }
    let sum = sum.finish();
    Ok(sum.as_ref().iter().map(|b| format!("{b:02x}")).collect())
}

/// Only our own places, and those to which GitHub sends on for its files.
fn is_ours(address: &str) -> bool {
    let Ok(uri) = address.parse::<Uri>() else {
        return false;
    };
    // Before an @ there could be another name than the one that is asked.
    let plain = uri.authority().is_some_and(|a| !a.as_str().contains('@'));
    let same = |own: &str| {
        own.parse::<Uri>()
            .is_ok_and(|own| own.authority() == uri.authority() && own.scheme() == uri.scheme())
    };
    let host = uri.host().unwrap_or_default();
    let files = uri.scheme_str() == Some("https")
        && uri.port().is_none()
        && host.ends_with(".githubusercontent.com");
    plain && (same(FROM) || same(RELEASES) || files && RELEASES.starts_with("https://github.com/"))
}

/// Asks for it, from this byte on, and goes along when it lies somewhere else. Nothing about this computer is said.
fn get(address: &str, from: u64) -> Result<ureq::http::Response<ureq::Body>, Value> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(SILENCE))
        .user_agent(AutoHeaderValue::None)
        .accept(AutoHeaderValue::None)
        .accept_encoding(AutoHeaderValue::None)
        .build()
        .into();
    let mut address = address.to_string();
    for _ in 0..5 {
        if !is_ours(&address) {
            let text = "The new version lies at an address that is not one of Bonekit's. Nothing was fetched.";
            return Err(fail("wrong_address", text));
        }
        let mut request = agent.get(&address);
        if from > 0 {
            request = request.header("Range", format!("bytes={from}-"));
        }
        let answer = request.call().map_err(|_| unreachable())?;
        if !answer.status().is_redirection() {
            return Ok(answer);
        }
        let to = answer
            .headers()
            .get("location")
            .and_then(|to| to.to_str().ok());
        address = to.ok_or_else(unreachable)?.to_string();
    }
    Err(unreachable())
}

/// The description, as it came.
fn words(address: &str) -> Result<Vec<u8>, Value> {
    let silent = || {
        let text = "bonekit.com does not answer. Is there internet?";
        fail("unreachable", text)
    };
    let answer = get(address, 0).map_err(|why| match why["error"] == "unreachable" {
        true => silent(),
        false => why,
    })?;
    if answer.status() != 200 {
        return Err(silent());
    }
    let mut text = vec![];
    // A line that is cut without a word would keep this waiting for ever.
    let heard = watch();
    let mut from = answer.into_body().into_reader().take(MOST_WORDS + 1);
    from.read_to_end(&mut text).map_err(|_| silent())?;
    heard.store(u64::MAX, Ordering::Relaxed);
    match text.len() as u64 > MOST_WORDS {
        true => Err(fail(
            "not_from_bonekit",
            "What was said about a new version is too long.",
        )),
        false => Ok(text),
    }
}

/// Ends this program when nothing has come for a while: a line that is cut says nothing. The number has to change until
/// it is the largest one. What has come so far stays.
fn watch() -> Arc<AtomicU64> {
    let heard = Arc::new(AtomicU64::new(0));
    let number = heard.clone();
    std::thread::spawn(move || {
        let (mut last, mut since) = (0, Instant::now());
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let now = number.load(Ordering::Relaxed);
            if now == u64::MAX {
                return;
            }
            if now != last {
                (last, since) = (now, Instant::now());
            } else if since.elapsed() > SILENCE {
                say("error", unreachable());
                std::process::exit(1);
            }
        }
    });
    heard
}

/// Adds to `part` what is missing of so many bytes.
fn download(address: &str, part: &Path, all: u64) -> Result<(), Value> {
    let mut has = std::fs::metadata(part).map_or(0, |m| m.len());
    if has > all {
        let _ = remove_file(part);
        has = 0;
    }
    say("fetching", json!({ "bytes": has, "of": all }));
    if has == all {
        return Ok(());
    }
    let answer = get(address, has)?;
    match answer.status().as_u16() {
        // The rest, as it was asked for.
        206 => {}
        // All of it from the beginning.
        200 => has = 0,
        _ => {
            // Whatever lies here may be why.
            let _ = remove_file(part);
            return Err(unreachable());
        }
    }
    let mut options = OpenOptions::new();
    options
        .create(true)
        .write(true)
        .append(has > 0)
        .truncate(has == 0);
    let mut file = options.open(part).map_err(cannot_write)?;
    let heard = watch();
    let mut from = answer.into_body().into_reader();
    let (mut piece, mut told) = (vec![0; 64 * 1024], Instant::now());
    while has < all {
        let n = from.read(&mut piece).map_err(|_| unreachable())?;
        if n == 0 {
            return Err(unreachable());
        }
        if has + n as u64 > all {
            drop(file);
            let _ = remove_file(part);
            let text = "What was fetched is longer than what Bonekit has published. It was thrown away, and nothing was changed.";
            return Err(fail("wrong_file", text));
        }
        file.write_all(&piece[..n]).map_err(cannot_write)?;
        has += n as u64;
        heard.store(has, Ordering::Relaxed);
        if told.elapsed() > Duration::from_millis(200) || has == all {
            told = Instant::now();
            if !say("fetching", json!({ "bytes": has, "of": all })) {
                // The editor has ended. The next one goes on from here, and must not find this one at work.
                std::process::exit(1);
            }
        }
    }
    heard.store(u64::MAX, Ordering::Relaxed);
    file.sync_all().map_err(cannot_write)
}

fn quietly(command: &mut Command) -> &mut Command {
    // No console flashes up.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(command, 0x0800_0000);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
}

/// What the program says that it is. One that does not start here says nothing.
fn version_of(editor: &Path) -> Option<String> {
    let mut asks = Command::new(editor);
    let said = quietly(asks.arg("--version"))
        .stdout(Stdio::piped())
        .output()
        .ok()?;
    let said = String::from_utf8(said.stdout).ok()?;
    said.trim().strip_prefix("bonekit-editor ").map(Into::into)
}

#[cfg(target_os = "macos")]
mod mac {
    use super::*;

    /// The new app, looked at and tried, beside the old one.
    pub struct Ready {
        new: PathBuf,
        app: PathBuf,
    }

    fn run(program: &str, words: &[&std::ffi::OsStr]) -> bool {
        quietly(Command::new(program).args(words))
            .status()
            .is_ok_and(|s| s.success())
    }

    /// From us, by the certificate of Apple, and looked at by Apple.
    fn is_signed(app: &Path, team: &str) -> bool {
        let mut wanted = "identifier \"io.github.mangerik.bonekit-editor\"".to_string();
        if team != "-" {
            wanted += &format!(
                " and anchor apple generic and certificate leaf[subject.OU] = \"{team}\" and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and notarized"
            );
        }
        let rule = format!("-R={wanted}");
        let words = ["--verify", "--deep", "--strict", &rule].map(std::ffi::OsStr::new);
        run(
            "/usr/bin/codesign",
            &[&words[..], &[app.as_os_str()]].concat(),
        )
    }

    impl Updates {
        pub(super) fn prepare(&self, image: &Path, version: &str) -> Result<Ready, Value> {
            let app = self.place.app().ok_or_else(cannot_keep)?.to_path_buf();
            // In the same folder, so that both can change places in one step.
            let new = app.with_file_name(".Bonekit Editor.new.app");
            // What an earlier one that was broken off has left there.
            let _ = remove_dir_all(&new);
            let mount = self.folder.join("image");
            let _ = std::fs::create_dir(&mount);
            let o = std::ffi::OsStr::new;
            let words = [
                "attach",
                "-nobrowse",
                "-readonly",
                "-noautoopen",
                "-mountpoint",
            ]
            .map(o);
            let opened = run(
                "/usr/bin/hdiutil",
                &[&words[..], &[mount.as_os_str(), image.as_os_str()]].concat(),
            );
            let inside = mount.join("Bonekit Editor.app");
            let copied = opened && run("/usr/bin/ditto", &[inside.as_os_str(), new.as_os_str()]);
            // macOS knows an app as notarized only when it has met its ticket. The app and the image carry one each.
            // Here it meets that of the image; whether the app is good is asked below.
            let words = ["--verify", "-R=notarized"].map(o);
            let _ = run(
                "/usr/bin/codesign",
                &[&words[..], &[image.as_os_str()]].concat(),
            );
            let words = [o("detach"), mount.as_os_str(), o("-force")];
            let _ = opened && run("/usr/bin/hdiutil", &words);
            let _ = std::fs::remove_dir(&mount);
            let ready = Ready { new, app };
            let refuse = |error: &str, text: &str| {
                let _ = remove_dir_all(&ready.new);
                Err(fail(error, text))
            };
            if !copied {
                let text = "The new version cannot be unpacked. Is there enough room on the disk?";
                return refuse("cannot_keep", text);
            }
            if !is_signed(&ready.new, TEAM) {
                let text =
                    "The new version is not signed by Bonekit and Apple. Nothing was changed.";
                return refuse("not_from_bonekit", text);
            }
            if version_of(&ready.new.join("Contents/MacOS/bonekit-editor")).as_deref()
                != Some(version)
            {
                let text = "The new version does not start on this Mac. Nothing was changed.";
                return refuse("does_not_start", text);
            }
            Ok(ready)
        }
    }

    impl Ready {
        pub fn leave(self) {
            let _ = remove_dir_all(&self.new);
        }

        pub fn replace(self) -> Result<(), String> {
            use rustix::fs::{CWD, RenameFlags, renameat_with};
            let whole = renameat_with(CWD, &self.new, CWD, &self.app, RenameFlags::EXCHANGE);
            if whole.is_err() {
                // A disk that cannot exchange two folders, such as an old one.
                let old = self.app.with_file_name(".Bonekit Editor.old.app");
                let _ = remove_dir_all(&old);
                let done = rename(&self.app, &old).and_then(|()| {
                    rename(&self.new, &self.app).inspect_err(|_| {
                        let _ = rename(&old, &self.app);
                    })
                });
                if let Err(e) = done {
                    let _ = remove_dir_all(&self.new);
                    let why = match e.kind() {
                        // It guards the apps that are installed.
                        ErrorKind::PermissionDenied => {
                            "macOS did not allow Bonekit to replace the app.".into()
                        }
                        _ => format!("The app could not be replaced ({e})."),
                    };
                    return Err(format!("{why} The old version is still there."));
                }
                let _ = remove_dir_all(&old);
            }
            // It holds the old one by now.
            let _ = remove_dir_all(&self.new);
            Ok(())
        }
    }

    #[test]
    fn an_app_that_is_not_ours_is_refused() {
        let _alone = crate::fence::PORTS.lock();
        // Signed by Apple, and by nobody we are.
        let app = Path::new("/System/Applications/Calculator.app");
        assert!(!is_signed(app, "JULML24AVT") && !is_signed(app, "-"));
    }

    #[test]
    fn an_app_with_our_name_is_refused_without_apple_and_when_it_was_changed() {
        let _alone = crate::fence::PORTS.lock();
        let top = std::env::temp_dir().join(format!("bonekit-signed-{}", std::process::id()));
        let app = top.join("Bonekit Editor.app");
        let inside = app.join("Contents");
        create_dir_all(inside.join("MacOS")).unwrap();
        create_dir_all(inside.join("Resources")).unwrap();
        let about = "<plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>io.github.mangerik.bonekit-editor</string><key>CFBundleExecutable</key><string>bonekit-editor</string></dict></plist>";
        write(inside.join("Info.plist"), about).unwrap();
        std::fs::copy("/bin/echo", inside.join("MacOS/bonekit-editor")).unwrap();
        write(inside.join("Resources/update.txt"), "one").unwrap();
        let words = ["--force", "--sign", "-"].map(std::ffi::OsStr::new);
        let signed = run(
            "/usr/bin/codesign",
            &[&words[..], &[app.as_os_str()]].concat(),
        );
        // Whole, but nobody has signed it, and Apple has not looked at it.
        let whole = [is_signed(&app, "-"), is_signed(&app, "JULML24AVT")];
        write(inside.join("Resources/update.txt"), "two").unwrap();
        let changed = is_signed(&app, "-");
        crate::own::remove(&top).unwrap();
        assert!(signed);
        assert_eq!((whole, changed), ([true, false], false));
    }

    #[test]
    fn where_macos_refuses_the_old_app_stays_and_nothing_else() {
        let _alone = crate::fence::PORTS.lock();
        let top = std::env::temp_dir().join(format!("bonekit-refused-{}", std::process::id()));
        let app = top.join("Bonekit Editor.app");
        let new = top.join(".Bonekit Editor.new.app");
        for (folder, version) in [(&app, "old"), (&new, "new")] {
            create_dir_all(folder).unwrap();
            write(folder.join("version"), version).unwrap();
        }
        // The same answer as from the guard of macOS: the app may not be changed, but the folder around it may.
        let flag = |flag: &str| run("/usr/bin/chflags", &[flag.as_ref(), app.as_os_str()]);
        assert!(flag("uchg"));
        let ready = Ready {
            new,
            app: app.clone(),
        };
        let why = ready.replace();
        assert!(flag("nouchg"));
        let left = std::fs::read_dir(&top).unwrap().count();
        let version = std::fs::read_to_string(app.join("version")).unwrap();
        crate::own::remove(&top).unwrap();
        let said =
            "macOS did not allow Bonekit to replace the app. The old version is still there.";
        assert_eq!(why.unwrap_err(), said);
        assert_eq!((left, version.as_str()), (1, "old"));
    }
}

#[cfg(windows)]
mod windows {
    use super::*;

    pub struct Ready {
        setup: PathBuf,
        folder: PathBuf,
    }

    impl Updates {
        pub(super) fn prepare(&self, setup: &Path, _: &str) -> Result<Ready, Value> {
            Ok(Ready {
                setup: setup.into(),
                folder: self.place.folder().into(),
            })
        }
    }

    impl Ready {
        pub fn leave(self) {}

        /// Our own installer, without questions, into the same folder. It unpacks first and then changes the files.
        pub fn replace(self) -> Result<(), String> {
            use std::os::windows::process::CommandExt;
            let folder = self.folder.to_string_lossy();
            // The installer does not know the long form of a path.
            let folder = folder.strip_prefix(r"\\?\").unwrap_or(&folder);
            let mut setup = Command::new(&self.setup);
            // The folder is the last word and has no quotation marks, also with a space in it: so NSIS wants it.
            setup.arg("/S").raw_arg(format!("/D={folder}"));
            let done = quietly(&mut setup).status();
            match done {
                Ok(done) if done.success() => Ok(()),
                Ok(_) => Err(
                    "The installer could not change the files. The old version is still there."
                        .into(),
                ),
                Err(e) => Err(format!(
                    "Windows did not start the installer ({e}). The old version is still there."
                )),
            }
        }
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod linux {
    use super::*;

    pub enum Ready {
        /// The system has put it there already.
        Done,
        /// The unpacked archive, and the folder of the editor.
        Archive(PathBuf, PathBuf),
    }

    impl Updates {
        pub(super) fn prepare(&self, file: &Path, version: &str) -> Result<Ready, Value> {
            if self.place.is_deb() {
                // The system asks for the password in a window of its own. The editor stays open until it is given.
                let mut asks = Command::new("/usr/bin/pkexec");
                let done = quietly(
                    asks.args(["/usr/bin/apt-get", "install", "-y", "-q"])
                        .arg(file),
                );
                let code = done.status().ok().and_then(|s| s.code());
                return match code {
                    Some(0) => Ok(Ready::Done),
                    Some(126 | 127) => {
                        let text = "Nothing was changed, because the password was not given.";
                        Err(fail("not_allowed", text))
                    }
                    _ => {
                        let text = format!(
                            "The system could not install it. Try it in a terminal: sudo apt install {}",
                            file.display()
                        );
                        Err(fail("not_replaced", &text))
                    }
                };
            }
            let to = self.folder.join("unpacked");
            let _ = remove_dir_all(&to);
            create_dir_all(&to).map_err(cannot_write)?;
            let mut tar = Command::new("tar");
            let opened = quietly(tar.arg("-xzf").arg(file).arg("-C").arg(&to));
            let inside = to.join("bonekit-editor-linux-x64");
            let refuse = |error: &str, text: &str| {
                let _ = remove_dir_all(&to);
                Err(fail(error, text))
            };
            if !opened.status().is_ok_and(|s| s.success()) {
                let text = "The new version cannot be unpacked. Is there enough room on the disk?";
                return refuse("cannot_keep", text);
            }
            if version_of(&inside.join("bonekit-editor")).as_deref() != Some(version) {
                let text = "The new version does not start on this system. Nothing was changed.";
                return refuse("does_not_start", text);
            }
            Ok(Ready::Archive(inside, self.place.folder().into()))
        }
    }

    impl Ready {
        pub fn leave(self) {
            if let Ready::Archive(new, _) = self {
                let _ = remove_dir_all(new);
            }
        }

        pub fn replace(self) -> Result<(), String> {
            let Ready::Archive(new, folder) = self else {
                return Ok(());
            };
            // Installed with install.sh, which knows about the menu and its icons too.
            let done = if folder.join("installed.txt").is_file() {
                let mut script = Command::new("sh");
                quietly(script.arg(new.join("install.sh")))
                    .status()
                    .is_ok_and(|s| s.success())
            } else {
                over(&new, &folder).is_ok()
            };
            match done {
                true => Ok(()),
                false => {
                    Err("The files could not be replaced. The old version is still there.".into())
                }
            }
        }
    }

    /// Every file of `new` over the one of the same name, each in one step, and the editor itself last.
    fn over(new: &Path, folder: &Path) -> std::io::Result<()> {
        create_dir_all(folder)?;
        let mut all: Vec<_> = std::fs::read_dir(new)?.collect::<Result<_, _>>()?;
        all.sort_by_key(|e| e.file_name() == "bonekit-editor");
        for one in all {
            let to = folder.join(one.file_name());
            if one.file_type()?.is_dir() {
                over(&one.path(), &to)?;
                continue;
            }
            let beside = folder.join(format!(".{}.new", one.file_name().to_string_lossy()));
            std::fs::copy(one.path(), &beside)?;
            File::open(&beside)?.sync_all()?;
            rename(&beside, &to)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    fn signed(key: &Ed25519KeyPair, body: &str) -> String {
        let sign = key.sign(format!("{FORM}\n{body}").as_bytes());
        format!("{FORM}\n{}\n{body}", hex(sign.as_ref()))
    }

    #[test]
    fn only_what_one_of_our_keys_has_signed_is_read() {
        let [ours, spare, other] =
            [1, 2, 3].map(|n| Ed25519KeyPair::from_seed_unchecked(&[n; 32]).unwrap());
        let keys = [&ours, &spare]
            .map(|k| hex(k.public_key().as_ref()))
            .join(" ");
        let sum = "ab".repeat(32);
        let body = format!(
            r#"{{"version":"0.1.0-alpha.99","files":{{"a.dmg":{{"bytes":5,"sha256":"{sum}"}}}}}}"#
        );
        let read = |text: &str| read(text.as_bytes(), &keys, Some("a.dmg"));
        let entry = Entry {
            file: "a.dmg".into(),
            bytes: 5,
            sum,
        };
        let news = News {
            version: "0.1.0-alpha.99".into(),
            entry: Some(entry),
        };
        let text = signed(&ours, &body);
        assert_eq!(read(&text).as_ref(), Ok(&news));
        assert_eq!(read(&signed(&spare, &body)).as_ref(), Ok(&news));
        let (head, _) = text.split_at(text.len() - body.len());
        for wrong in [
            signed(&other, &body),
            text.replace("alpha.99", "alpha.98"),
            text.replace("\"bytes\":5", "\"bytes\":6"),
            text.replace(FORM, "bonekit-update 2"),
            format!("{head} {body}"),
            head.to_string(),
            body.clone(),
            String::new(),
            "<!doctype html><title>Sign in to this network</title>".into(),
        ] {
            assert_eq!(
                read(&wrong).unwrap_err()["error"],
                "not_from_bonekit",
                "{wrong}"
            );
        }
        // Signed, but no version of ours: it would become a part of an address.
        for version in [
            "",
            "1",
            "0.1.0-alpha.1/../x",
            "0.1.0-gamma.1",
            "0.1.0-alpha",
            "v0.1.0",
            "0.1.0.0",
        ] {
            let text = signed(&ours, &format!(r#"{{"version":"{version}","files":{{}}}}"#));
            assert!(read(&text).is_err(), "{version}");
        }
        // Without a file for this system it is only news.
        let text = signed(
            &ours,
            r#"{"version":"0.1.0-alpha.99","files":{"a.dmg":{"bytes":0,"sha256":"ab"}}}"#,
        );
        assert_eq!(read(&text).unwrap().entry, None);
    }

    #[test]
    fn versions_stand_in_their_order() {
        let all = [
            "0.1.0-alpha.9",
            "0.1.0-alpha.16",
            "0.1.0-beta.1",
            "0.1.0-rc.1",
            "0.1.0",
            "0.1.1-alpha.1",
            "0.2.0",
            "1.0.0",
        ];
        for two in all.windows(2) {
            assert!(order(two[0]).unwrap() < order(two[1]).unwrap(), "{two:?}");
        }
        assert!(!is_newer(OWN) && !is_newer("0.0.9") && is_newer("9.0.0") && !is_newer("9.0"));
    }

    #[test]
    fn only_our_addresses_are_asked() {
        for good in [
            FROM,
            "https://github.com/mangerik/bonekit/releases/download/v1/x",
            "https://release-assets.githubusercontent.com/x?y=1",
        ] {
            assert!(is_ours(good), "{good}");
        }
        for bad in [
            "http://bonekit.com/update.txt",
            "https://bonekit.com.example/update.txt",
            "https://bonekit.com@example.com/update.txt",
            "https://example.com/?.githubusercontent.com",
            "https://githubusercontent.com.example/x",
            "http://release-assets.githubusercontent.com/x",
            "https://release-assets.githubusercontent.com:444/x",
            "file:///etc/passwd",
            "",
        ] {
            assert!(!is_ours(bad), "{bad}");
        }
    }

    #[test]
    fn a_copy_without_the_mark_is_not_ours_to_replace() {
        let folder = std::env::temp_dir().join(format!("bonekit-place-{}", std::process::id()));
        let (programs, mark) = match cfg!(target_os = "macos") {
            true => (
                folder.join("A.app/Contents/MacOS"),
                folder.join("A.app/Contents/Resources/update.txt"),
            ),
            false => (folder.clone(), folder.join("update.txt")),
        };
        create_dir_all(&programs).unwrap();
        create_dir_all(mark.parent().unwrap()).unwrap();
        let editor = programs.join("bonekit-editor");
        write(&editor, "").unwrap();
        assert_eq!(Place::new(&editor).file, None);
        // Nor is one for another system.
        write(&mark, "bonekit-editor-amiga.lha\n").unwrap();
        assert_eq!(Place::new(&editor).file, None);
        if let Some(file) = HERE.last() {
            write(&mark, format!("{file}\n")).unwrap();
            let place = Place::new(&editor);
            assert_eq!((place.file, place.trouble()), (Some(*file), None));
        }
        crate::own::remove(folder).unwrap();
    }
}
