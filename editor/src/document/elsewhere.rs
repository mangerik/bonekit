//! Two windows, each of a program of its own, may have the same character open. What an agent does in one of them is held
//! against what the person saves there, and a file alone does not say whether the agent has written it or the person has
//! saved it in the other window. So that one says it: each save goes into a folder of the window with the agent first,
//! and into the file after that.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::settings;

/// What a window asks about: the names, by the place of the window where each was saved.
pub(super) type Asks = BTreeMap<usize, Vec<String>>;

/// What the person has saved, here or in another window.
pub(super) struct Saved {
    /// The place of that window.
    pub from: usize,
    /// Which of the two files.
    pub i: usize,
    pub before: String,
    pub now: String,
}

/// Where the other windows put what they save, for as long as an agent works in this one.
pub(super) struct Inbox(PathBuf);

const LEFT: &str = "left";

fn inbox(path: &Path, number: usize) -> Option<PathBuf> {
    settings::beside_lock(path, number, "saves")
}

fn question(path: &Path, number: usize) -> Option<PathBuf> {
    settings::beside_lock(path, number, "asks")
}

/// What this window asks the person about, as the other windows read it.
pub(super) struct Question {
    file: Option<PathBuf>,
    asks: Asks,
}

impl Question {
    /// Takes away what an editor that has crashed at this place has left, its inbox too.
    pub fn open(path: &Path, number: usize) -> Question {
        drop(inbox(path, number).map(Inbox));
        let file = question(path, number);
        file.as_ref().map(std::fs::remove_file);
        Question {
            file,
            asks: Asks::new(),
        }
    }

    /// It asks about saves that an agent has changed, or does so no more.
    pub fn says(&mut self, asks: &Asks) {
        if self.asks == *asks {
            return;
        }
        self.asks.clone_from(asks);
        let Some(file) = &self.file else { return };
        let _ = match asks.is_empty() {
            true => std::fs::remove_file(file),
            false => {
                // With the time, because it may ask about the same once more.
                let text = serde_json::json!([now().to_string(), asks]).to_string();
                bonekit_core::replace_file(file, text.as_bytes())
            }
        };
    }

    /// The next one is another one, also about the same.
    pub fn is_new(&mut self) {
        self.asks.clear();
    }
}

impl Drop for Question {
    fn drop(&mut self) {
        // Also if the same is to be asked anew.
        if let Some(file) = &self.file {
            let _ = std::fs::remove_file(file);
        }
    }
}

impl Inbox {
    /// Without it, where nothing can be written, a save in another window looks like work of the agent.
    pub fn open(path: &Path, number: usize) -> Option<Inbox> {
        let folder = inbox(path, number)?;
        drop(Inbox(folder.clone()));
        std::fs::create_dir_all(&folder).ok()?;
        Some(Inbox(folder))
    }

    /// What has come since the last time, the oldest first.
    pub fn take(&self) -> Vec<Saved> {
        let all = std::fs::read_dir(&self.0).into_iter().flatten().flatten();
        let all = all.map(|e| e.path());
        // Another one is still being written.
        let whole = |p: &PathBuf| p.extension().is_some_and(|e| e == "json");
        let mut all: Vec<PathBuf> = all.filter(whole).collect();
        all.sort();
        let read = |file: PathBuf| {
            let bytes = std::fs::read(&file).ok()?;
            let _ = std::fs::remove_file(&file);
            let (from, i, before, now) = serde_json::from_slice(&bytes).ok()?;
            (i < 2).then_some(Saved {
                from,
                i,
                before,
                now,
            })
        };
        all.into_iter().filter_map(read).collect()
    }

    /// What another window leaves as the agent has it.
    pub fn left(&self) -> Option<Vec<String>> {
        let file = self.0.join(LEFT);
        let names = serde_json::from_slice(&std::fs::read(&file).ok()?).ok();
        let _ = std::fs::remove_file(file);
        names
    }
}

impl Drop for Inbox {
    fn drop(&mut self) {
        // It holds only copies, and nobody but the editors writes there.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The person was asked here and leaves these as the agent has them.
pub(super) fn leave(path: &Path, number: usize, names: &[String]) {
    let text = serde_json::json!(names).to_string();
    for folder in listening(path, number) {
        // If it fails, that window goes on asking.
        let _ = bonekit_core::replace_file(&folder.join(LEFT), text.as_bytes());
    }
}

fn now() -> u128 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.unwrap_or_default().as_nanos()
}

/// The windows in which an agent works on the same folder, except for the one at this place.
fn listening(path: &Path, but: usize) -> impl Iterator<Item = PathBuf> {
    let all = settings::other_places(path, Some(but));
    all.filter_map(|n| inbox(path, n).filter(|f| f.is_dir()))
}

/// Whether there is one.
pub(super) fn is_heard(path: &Path, number: usize) -> bool {
    listening(path, number).next().is_some()
}

/// The person saves this, and every other window in which an agent works on the same folder is told. Gives whether all of
/// them have it, and None if there is none.
pub(super) fn tell(path: &Path, saved: &Saved) -> Option<bool> {
    let text = serde_json::json!([saved.from, saved.i, saved.before, saved.now]).to_string();
    let all = listening(path, saved.from).map(|folder| {
        let file = folder.join(format!("{:039}-{}.json", now(), saved.from));
        bonekit_core::replace_file(&file, text.as_bytes()).is_ok()
    });
    all.reduce(|a, b| a && b)
}

/// What another window asks about that was saved at this place: when it has begun to ask, and the names.
pub(super) fn asked(path: &Path, number: usize) -> Option<(String, Vec<String>)> {
    let others = settings::other_places(path, Some(number));
    let mut all = others.filter_map(|n| {
        let text = std::fs::read(question(path, n)?).ok()?;
        let (since, mut asks): (String, Asks) = serde_json::from_slice(&text).ok()?;
        Some((since, asks.remove(&number)?))
    });
    all.next()
}
