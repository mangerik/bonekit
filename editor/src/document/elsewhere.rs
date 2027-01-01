//! Two windows, each of a program of its own, may have the same character open. What an agent does in one of them is held
//! against what the person saves there, and a file alone does not say whether the agent has written it or the person has
//! saved it in the other window. So that one says it: each save goes into a folder of the window with the agent first,
//! and into the file after that.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::settings;

/// What the person has saved in another window.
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

fn inbox(path: &Path, number: usize) -> Option<PathBuf> {
    settings::beside_lock(path, number, "saves")
}

fn question(path: &Path, number: usize) -> Option<PathBuf> {
    settings::beside_lock(path, number, "asks")
}

/// What this window asks the person about, as the other windows read it.
pub(super) struct Question {
    file: Option<PathBuf>,
    asks: Option<String>,
}

impl Question {
    /// Takes away what an editor that has crashed at this place has left, its inbox too.
    pub fn open(path: &Path, number: usize) -> Question {
        drop(inbox(path, number).map(Inbox));
        let file = question(path, number);
        file.as_ref().map(std::fs::remove_file);
        Question { file, asks: None }
    }

    /// It asks about a save that an agent has changed, or does so no more. With the place of the window where that was
    /// saved.
    pub fn says(&mut self, about: Option<(usize, &str)>) {
        if self.asks.as_deref() == about.map(|a| a.1) {
            return;
        }
        self.asks = about.map(|a| a.1.into());
        let Some(file) = &self.file else { return };
        let _ = match about {
            // With the time, because it may ask about the same once more.
            Some((from, about)) => {
                let text = format!("{from} {} {about}", now());
                bonekit_core::replace_file(file, text.as_bytes())
            }
            None => std::fs::remove_file(file),
        };
    }

    /// The next one is another one, also about the same.
    pub fn is_new(&mut self) {
        self.asks = Some(String::new());
    }
}

impl Drop for Question {
    fn drop(&mut self) {
        self.says(None);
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
}

impl Drop for Inbox {
    fn drop(&mut self) {
        // It holds only copies, and nobody but the editors writes there.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn now() -> u128 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.unwrap_or_default().as_nanos()
}

/// The person saves this. Every other window in which an agent works on the same folder is told. Gives whether there is
/// one.
pub(super) fn tell(path: &Path, saved: &Saved) -> bool {
    let mut any = false;
    for other in settings::other_places(path, Some(saved.from)) {
        let Some(folder) = inbox(path, other).filter(|f| f.is_dir()) else {
            continue;
        };
        any = true;
        let text = serde_json::json!([saved.from, saved.i, saved.before, saved.now]).to_string();
        // The save itself does not wait for this.
        let file = folder.join(format!("{:039}-{}.json", now(), saved.from));
        let _ = bonekit_core::replace_file(&file, text.as_bytes());
    }
    any
}

/// What another window asks about that was saved at this place: when it has begun to ask, and the names.
pub(super) fn asked(path: &Path, number: usize) -> Option<(String, String)> {
    let others = settings::other_places(path, Some(number));
    let all = others.filter_map(|n| std::fs::read_to_string(question(path, n)?).ok());
    let mut all = all.filter_map(|text| {
        let (from, rest) = text.split_once(' ')?;
        let (since, about) = rest.split_once(' ')?;
        (from == number.to_string()).then(|| (since.into(), about.into()))
    });
    all.next()
}
