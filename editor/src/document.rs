//! The character that is open: its files, the last good result of compiling them, and what is wrong with them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime};

use bonekit_play::Character;
use eframe::egui;
use toml::de::DeTable;

const FILES: [&str; 2] = ["character.toml", "drawing.svg"];
const LOOK_AGAIN: Duration = Duration::from_millis(250);

type Stamp = Option<(SystemTime, u64)>;

/// Where the character comes from.
enum Origin {
    Folder,
    /// A finished file, which can only be watched.
    File,
}

pub struct Document {
    pub path: PathBuf,
    pub name: String,
    origin: Origin,
    /// Of character.toml.
    pub text: String,
    drawing: String,
    pub character: Option<Arc<Character>>,
    /// Counts the characters that were shown, so others notice a new one.
    pub version: u64,
    /// What is wrong, one line each.
    pub problems: Vec<String>,
    written: HashMap<String, Vec<String>>,
    seen: [Stamp; 2],
    taken: [Stamp; 2],
    looked: Instant,
    worker: Worker,
}

impl Document {
    pub fn open(path: &Path, ctx: &egui::Context) -> Document {
        let whole = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        // Somebody may hand over one of the two files instead of their folder.
        let inside = FILES
            .iter()
            .any(|f| whole.file_name().is_some_and(|n| n == *f));
        let whole = match whole.parent() {
            Some(folder) if inside => folder.to_path_buf(),
            _ => whole,
        };
        let origin = match whole.extension().is_some_and(|e| e == "bonekit") {
            true => Origin::File,
            false => Origin::Folder,
        };
        let mut document = Document {
            name: whole
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into(),
            path: whole,
            origin,
            text: String::new(),
            drawing: String::new(),
            character: None,
            version: 0,
            problems: vec![],
            written: HashMap::new(),
            seen: [None; 2],
            taken: [None; 2],
            looked: Instant::now(),
            worker: Worker::new(ctx.clone()),
        };
        document.seen = document.stamps();
        document.read();
        document
    }

    fn files(&self) -> Vec<PathBuf> {
        match self.origin {
            Origin::Folder => FILES.iter().map(|f| self.path.join(f)).collect(),
            Origin::File => vec![self.path.clone()],
        }
    }

    /// When the files were last written, and how long they are.
    fn stamps(&self) -> [Stamp; 2] {
        let mut out = [None; 2];
        for (stamp, file) in out.iter_mut().zip(self.files()) {
            let about = std::fs::metadata(file).ok();
            *stamp = about.and_then(|a| Some((a.modified().ok()?, a.len())));
        }
        out
    }

    fn read(&mut self) {
        self.taken = self.seen;
        let mut read = vec![];
        for file in self.files() {
            match std::fs::read(&file) {
                Ok(bytes) => read.push(bytes),
                Err(e) => {
                    self.problems = vec![format!("{} cannot be read: {e}", file.display())];
                    return;
                }
            }
        }
        if let Origin::File = self.origin {
            self.take(Character::read(&read[0]).map_err(|e| vec![format!("The file {e}")]));
            return;
        }
        let [text, drawing] = [0, 1].map(|i| String::from_utf8(std::mem::take(&mut read[i])));
        let (Ok(text), Ok(drawing)) = (text, drawing) else {
            self.problems = vec!["The files have to be written in UTF-8".into()];
            return;
        };
        self.text = text;
        self.drawing = drawing;
        self.worker.compile(&self.name, &self.text, &self.drawing);
    }

    /// Takes what the worker has finished, and looks now and then whether the files have changed.
    pub fn refresh(&mut self, ctx: &egui::Context) {
        while let Some(result) = self.worker.finished() {
            self.take(result);
        }
        if self.looked.elapsed() >= LOOK_AGAIN {
            self.looked = Instant::now();
            let now = self.stamps();
            // Waits until two looks agree, because a drawing program may still be writing.
            if now == self.seen && now != self.taken {
                self.read();
            }
            self.seen = now;
        }
        ctx.request_repaint_after(LOOK_AGAIN);
    }

    fn take(&mut self, result: Result<Character, Vec<String>>) {
        match result {
            Ok(character) => {
                self.character = Some(Arc::new(character));
                self.version += 1;
                self.problems.clear();
                self.written = written(&self.text);
            }
            // The last good character stays in view.
            Err(problems) => self.problems = problems,
        }
    }

    pub fn is_folder(&self) -> bool {
        matches!(self.origin, Origin::Folder)
    }

    /// Whether character.toml itself says how a clip moves this channel, or leaves it to the built-in poses.
    pub fn writes(&self, clip: &str, channel: &str) -> bool {
        let sections = [clip.to_string(), format!("clip.{clip}")];
        let mut found = sections.iter().filter_map(|s| self.written.get(s));
        found.any(|s| s.iter().any(|c| c == channel))
    }

    /// Whether a change is still on its way to the stage.
    pub fn busy(&self) -> bool {
        self.worker.waiting > 0 || self.seen != self.taken
    }
}

/// The names in every section of a character.toml.
fn written(text: &str) -> HashMap<String, Vec<String>> {
    let mut out = HashMap::new();
    let Ok(table) = DeTable::parse(text) else {
        return out;
    };
    let names = |t: &DeTable| t.iter().map(|(k, _)| k.get_ref().to_string()).collect();
    for (section, value) in table.get_ref() {
        let Some(entries) = value.get_ref().as_table() else {
            continue;
        };
        for (own, value) in entries.iter().filter(|_| section.get_ref() == "clip") {
            if let Some(entries) = value.get_ref().as_table() {
                out.insert(format!("clip.{}", own.get_ref()), names(entries));
            }
        }
        out.insert(section.get_ref().to_string(), names(entries));
    }
    out
}

/// Compiles beside the window. Of texts that come faster than it can work, only the newest counts.
struct Worker {
    jobs: Sender<[String; 3]>,
    results: Receiver<(usize, Result<Character, Vec<String>>)>,
    waiting: usize,
}

impl Worker {
    fn new(ctx: egui::Context) -> Worker {
        let (jobs, inbox) = channel::<[String; 3]>();
        let (outbox, results) = channel();
        std::thread::spawn(move || {
            while let Ok(first) = inbox.recv() {
                let mut done = 1;
                let mut job = first;
                while let Ok(newer) = inbox.try_recv() {
                    job = newer;
                    done += 1;
                }
                let [name, data, drawing] = &job;
                let result = bonekit_core::compile_text(name, data, drawing)
                    .map_err(|p| p.iter().map(ToString::to_string).collect())
                    .and_then(|c| Character::read(&c.bytes).map_err(|e| vec![e]));
                if outbox.send((done, result)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
        Worker {
            jobs,
            results,
            waiting: 0,
        }
    }

    fn compile(&mut self, name: &str, data: &str, drawing: &str) {
        let job = [name, data, drawing].map(String::from);
        self.waiting += 1;
        self.jobs
            .send(job)
            .expect("the worker lives as long as the document");
    }

    fn finished(&mut self) -> Option<Result<Character, Vec<String>>> {
        let (done, result) = self.results.try_recv().ok()?;
        self.waiting -= done;
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_a_clip_writes_itself() {
        let found = written("[idle]\nhead = 1\n[clip.wave]\nlength = 1\n\"hips.pos\" = [0, 1]");
        assert_eq!(found["idle"], ["head"]);
        assert_eq!(found["clip.wave"], ["length", "hips.pos"]);
    }
}
