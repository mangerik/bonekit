//! The character that is open: its files, the last good result of compiling them, and what is wrong with them.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant, SystemTime};

use bonekit_play::Character;
use eframe::egui;
use toml::de::DeTable;

use crate::acp;
use crate::agent::Changes;
use crate::text::NAMED;
use crate::{colours, joints, settings};

const FILES: [&str; 2] = ["character.toml", "drawing.svg"];
/// Holds changes that were not saved when the system ended the program.
const LEFT_OVER: [&str; 2] = ["character.unsaved.toml", "drawing.unsaved.svg"];
const LOOK_AGAIN: Duration = Duration::from_millis(250);
/// The same for characters in other folders, which takes a look into each.
const LOOK_AROUND: Duration = Duration::from_secs(2);
/// How far down in the folder of the character.
const DEEP: usize = 3;
const MOST_STEPS: usize = 500;

type Stamp = Option<(SystemTime, u64)>;

/// What a step to undo or to do again brings back.
enum Step {
    /// All of character.toml.
    Data(String),
    /// Only these colours of the drawing, which another program may have changed since.
    Colours(colours::Values),
}

/// A compiled character, ready to draw, and the file it came from.
pub struct Finished {
    pub character: Character,
    pub bytes: Vec<u8>,
    /// The point of the drawing under the character, if it came from a drawing.
    pub origin: [f64; 2],
    /// Clip, channel, and what the file would say if it wrote down what the body type does.
    built_in: Vec<[String; 3]>,
    /// The two files it was made from. Empty for a finished file.
    pub texts: [String; 2],
}

impl Finished {
    fn read(
        bytes: Vec<u8>,
        origin: [f64; 2],
        built_in: Vec<[String; 3]>,
        texts: [String; 2],
    ) -> Result<Finished, Vec<String>> {
        match Character::read(&bytes) {
            Ok(character) => Ok(Finished {
                character,
                bytes,
                origin,
                built_in,
                texts,
            }),
            Err(e) => Err(vec![format!("The character file {e}")]),
        }
    }
}

impl Finished {
    /// Everything built in that a clip does: channel or setting, and how the file would write it.
    pub fn built_in_of(&self, clip: &str) -> impl Iterator<Item = (&str, &str)> {
        let own = self.built_in.iter().filter(move |b| b[0] == clip);
        own.map(|[_, name, text]| (&name[..], &text[..]))
    }

    pub fn built_in(&self, clip: &str, channel: &str) -> Option<&str> {
        let mut all = self.built_in.iter();
        all.find(|[a, b, _]| a == clip && b == channel)
            .map(|[_, _, text]| &text[..])
    }
}

/// Where the character comes from.
enum Origin {
    Folder,
    /// A finished file, which can only be watched.
    File,
}

/// A build that waits for the compiler.
struct Built {
    folder: PathBuf,
    revision: u64,
}

pub struct Document {
    pub path: PathBuf,
    pub name: String,
    origin: Origin,
    /// Of character.toml.
    pub text: String,
    pub drawing: String,
    pub character: Option<Arc<Finished>>,
    /// Counts the characters that were shown, so others notice a new one.
    pub version: u64,
    /// What is wrong, one line each.
    pub problems: Vec<String>,
    /// What can be built and looks like an oversight, as `bonekit check` says it. None while nobody has looked yet.
    pub hints: Option<Vec<String>>,
    written: HashMap<String, Vec<String>>,
    /// Counts the texts, so others notice a new one.
    pub revision: u64,
    /// The text as it is on the disk.
    saved: String,
    saved_drawing: String,
    /// The drawing as it was when it was opened.
    first_drawing: String,
    past: Vec<Step>,
    future: Vec<Step>,
    /// A drag is going on, and its first change is already in the past.
    gesture: bool,
    /// Another text came to the disk while this one has changes of its own.
    pub clash: Option<String>,
    /// A folder of a game, where every save also puts the finished character.
    pub game: Option<PathBuf>,
    /// What the last save says.
    pub notice: Option<String>,
    /// Both files as they were before somebody else changed them.
    before_news: Option<[String; 2]>,
    /// What somebody else changed since the person here last took something in hand.
    pub(crate) news: Changes,
    /// Both files as they were at another time, while somebody looks at that.
    before: Option<[String; 2]>,
    built: Option<Built>,
    seen: [Stamp; 2],
    taken: [Stamp; 2],
    looked: Instant,
    /// Characters in the folders around this one that are known, and when that was looked at.
    around: BTreeSet<PathBuf>,
    looked_around: Instant,
    /// Those of them that nobody has told the person about yet.
    pub strays: Vec<PathBuf>,
    worker: Worker,
}

/// Whether both files of a character lie in this folder.
pub fn is_character(folder: &Path) -> bool {
    FILES.iter().all(|f| folder.join(f).is_file())
}

/// The folders in this one, without links and without those that a system or a program hides.
fn folders(place: &Path) -> impl Iterator<Item = PathBuf> {
    let all = std::fs::read_dir(place).into_iter().flatten().flatten();
    let all = all.filter(|e| e.file_type().is_ok_and(|t| t.is_dir()));
    let all = all.filter(|e| !e.file_name().to_string_lossy().starts_with('.'));
    all.map(|e| e.path())
}

/// The characters in the folders beside this one.
fn beside(folder: &Path) -> BTreeSet<PathBuf> {
    let all = folder.parent().into_iter().flat_map(folders);
    all.filter(|p| p != folder && is_character(p)).collect()
}

/// Adds the characters in the folder of this one.
fn inside(folder: &Path, deep: usize, out: &mut BTreeSet<PathBuf>) {
    for one in folders(folder) {
        if deep > 1 {
            inside(&one, deep - 1, out);
        }
        if is_character(&one) {
            out.insert(one);
        }
    }
}

impl Document {
    /// The one path of a character, however somebody writes it.
    pub fn place(path: &Path) -> PathBuf {
        let whole = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        // Somebody may hand over one of the two files instead of their folder.
        let inside = FILES
            .iter()
            .any(|f| whole.file_name().is_some_and(|n| n == *f));
        match whole.parent() {
            Some(folder) if inside => folder.to_path_buf(),
            _ => whole,
        }
    }

    pub fn open(path: &Path, ctx: &egui::Context) -> Document {
        let whole = Document::place(path);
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
            hints: None,
            written: HashMap::new(),
            revision: 0,
            saved: String::new(),
            saved_drawing: String::new(),
            first_drawing: String::new(),
            past: vec![],
            future: vec![],
            gesture: false,
            clash: None,
            game: None,
            notice: None,
            before_news: None,
            news: Changes::default(),
            before: None,
            built: None,
            seen: [None; 2],
            taken: [None; 2],
            looked: Instant::now(),
            around: BTreeSet::new(),
            looked_around: Instant::now(),
            strays: vec![],
            worker: Worker::new(ctx.clone()),
        };
        document.game = settings::game_of(&document.path);
        document.seen = document.stamps();
        document.read();
        document.bring_back();
        if document.is_folder() {
            // Those beside it were there before. One inside of it is always worth a word.
            document.around = beside(&document.path);
            document.look_around();
        }
        document
    }

    /// Some ways to end a program leave no time for a question, such as Cmd+Q on a Mac or turning the computer off.
    pub fn keep_changes(&self) {
        if self.unsaved() {
            // Nobody is left to tell when this fails.
            let texts = [&self.text, &self.drawing];
            for ((name, text), saved) in LEFT_OVER.iter().zip(texts).zip(self.on_disk()) {
                if text != saved {
                    let _ = std::fs::write(self.path.join(name), text);
                }
            }
        }
    }

    /// Takes such changes up again, as a step that can be undone.
    fn bring_back(&mut self) {
        let [file, drawn] = LEFT_OVER.map(|name| self.path.join(name));
        if !self.is_folder() || self.revision == 0 {
            return;
        }
        if let Ok(drawing) = std::fs::read_to_string(&drawn) {
            let values = colours::between(&self.drawing, &drawing);
            if !values.is_empty() {
                self.paint(&values);
                self.end_gesture();
                self.notice = Some("These changes were not saved last time".into());
            }
            let _ = std::fs::remove_file(drawn);
        }
        if let Ok(text) = std::fs::read_to_string(&file) {
            if text != self.text {
                self.edit(text);
                self.notice = Some("These changes were not saved last time".into());
            }
            let _ = std::fs::remove_file(file);
        }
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
                    self.problems = vec![format!("{} cannot be read: {e}", acp::shown(&file))];
                    return;
                }
            }
        }
        if let Origin::File = self.origin {
            self.take(Finished::read(
                read.remove(0),
                [0.0; 2],
                vec![],
                Default::default(),
            ));
            return;
        }
        let [text, drawing] = [0, 1].map(|i| String::from_utf8(std::mem::take(&mut read[i])));
        let (Ok(text), Ok(drawing)) = (text, drawing) else {
            self.problems = vec!["The files have to be written in UTF-8".into()];
            return;
        };
        let first = self.revision == 0;
        if first {
            self.first_drawing.clone_from(&drawing);
        }
        let before = [self.text.clone(), self.drawing.clone()];
        if drawing != self.saved_drawing {
            // Colours that were chosen here and not saved stay chosen, and are no news of somebody else.
            let mine = colours::between(&self.saved_drawing, &self.drawing);
            self.drawing = colours::set(&drawing, &mine).0;
            self.saved_drawing = drawing;
        }
        if text != self.saved && self.unsaved() && text != self.text {
            self.clash = Some(text);
        } else if text != self.saved {
            self.saved = text.clone();
            match first {
                true => self.text = text,
                // Undo also takes back what came from outside.
                false => self.change(text),
            }
        }
        if !first {
            self.tell(before);
        }
        self.compile();
    }

    /// Somebody else changed the files. Several changes in a row count as one, also when the files had a mistake between.
    fn tell(&mut self, before: [String; 2]) {
        let [data, drawing] = self.before_news.get_or_insert(before);
        self.news = Changes::between([data, drawing], [&self.text, &self.drawing]);
    }

    /// What somebody else changed, in a few words. Empty if there is nothing new.
    pub fn news_in_words(&self) -> String {
        self.news.words()
    }

    /// Whether somebody else has changed the files since the person took something in hand, also if it is as before now.
    pub fn has_news(&self) -> bool {
        self.before_news.is_some()
    }

    /// The person has seen it, or goes on alone.
    pub fn forget_news(&mut self) {
        self.before_news = None;
        self.news = Changes::default();
    }

    fn compile(&mut self) {
        self.revision += 1;
        let [text, drawing] = match &self.before {
            Some(before) => before.each_ref(),
            None => [&self.text, &self.drawing],
        };
        self.worker.compile(&self.path, &self.name, text, drawing);
    }

    /// Shows the character as it was with these two files, and with None as it is. Nothing changes by it.
    pub fn look_back(&mut self, files: Option<[String; 2]>) {
        if self.before != files {
            self.before = files;
            self.compile();
        }
    }

    pub fn looks_back(&self) -> bool {
        self.before.is_some()
    }

    /// Writes both files, for taking back what an agent has done. The text before it is one step to undo.
    pub fn restore(&mut self, files: &[String; 2]) -> Result<(), String> {
        for (name, text) in FILES.iter().zip(files).rev() {
            bonekit_core::replace_file(&self.path.join(name), text.as_bytes())
                .map_err(|e| format!("{name} cannot be written: {e}"))?;
        }
        self.end_gesture();
        self.forget_news();
        let [text, drawing] = files.clone();
        self.clash = None;
        self.saved_drawing.clone_from(&drawing);
        self.drawing = drawing;
        self.saved = text.clone();
        if text != self.text {
            self.change(text);
        }
        // These changes of the files are not news.
        self.seen = self.stamps();
        self.taken = self.seen;
        self.before = None;
        self.compile();
        Ok(())
    }

    /// Whether there are changes that the disk does not have.
    pub fn unsaved(&self) -> bool {
        self.is_folder() && self.revision > 0 && self.on_disk() != [&self.text, &self.drawing]
    }

    fn on_disk(&self) -> [&String; 2] {
        [&self.saved, &self.saved_drawing]
    }

    /// All changes until the next call are one step to undo.
    pub fn end_gesture(&mut self) {
        self.gesture = false;
    }

    pub fn in_gesture(&self) -> bool {
        self.gesture
    }

    /// The text as it was when the drag began, so that each step of a drag starts from there and none adds up.
    pub fn before_gesture(&self) -> &str {
        match self.past.last().filter(|_| self.gesture) {
            Some(Step::Data(text)) => text,
            _ => &self.text,
        }
    }

    /// Whether the character on the stage is made from the text as it is now.
    pub fn current(&self) -> bool {
        self.worker.waiting == 0 && !self.looks_back()
    }

    /// The names that the section of a clip has in the file.
    pub fn clip_lines(&self, section: &str) -> Vec<String> {
        self.written.get(section).cloned().unwrap_or_default()
    }

    /// The section of the file for a clip: own ones have "clip." before their name.
    pub fn section_of(&self, clip: &str) -> String {
        let own = format!("clip.{clip}");
        match self.written.contains_key(&own) {
            true => own,
            false => clip.into(),
        }
    }

    /// Takes a new text during a drag.
    pub fn drag(&mut self, text: String) {
        if text == self.text {
            return;
        }
        self.forget_news();
        self.before = None;
        if self.gesture {
            self.text = text;
        } else {
            self.change(text);
            self.gesture = true;
        }
        self.compile();
    }

    /// Takes a new text as one step.
    pub fn edit(&mut self, text: String) {
        self.end_gesture();
        self.drag(text);
        self.end_gesture();
    }

    /// Gives the drawing these colours. All until the next `end_gesture` is one step.
    pub fn paint(&mut self, values: &[(String, String)]) {
        let (drawing, before) = colours::set(&self.drawing, values);
        if drawing == self.drawing {
            return;
        }
        self.forget_news();
        self.before = None;
        self.drawing = drawing;
        if !self.gesture {
            self.step(Step::Colours(before));
            self.gesture = true;
        }
        self.compile();
    }

    /// The colours that are others than in the beginning: than those of the finished component that this drawing still is
    /// but for its colours, also days later, and else than when it was opened.
    pub fn original_colours(&self) -> colours::Values {
        let ways = bonekit_core::FINISHED.iter().find_map(|one| {
            let back = colours::between(&self.drawing, one.files[0].1);
            (colours::set(&self.drawing, &back).0 == one.files[0].1).then_some(back)
        });
        ways.unwrap_or_else(|| colours::between(&self.drawing, &self.first_drawing))
    }

    fn change(&mut self, text: String) {
        let before = std::mem::replace(&mut self.text, text);
        self.step(Step::Data(before));
    }

    fn step(&mut self, before: Step) {
        self.past.push(before);
        if self.past.len() > MOST_STEPS {
            self.past.remove(0);
        }
        self.future.clear();
        self.notice = None;
    }

    /// Brings back what a step holds, and gives the one that takes this back.
    fn swap(&mut self, step: Step) -> Step {
        self.notice = None;
        match step {
            Step::Data(text) => Step::Data(std::mem::replace(&mut self.text, text)),
            Step::Colours(values) => {
                let (drawing, before) = colours::set(&self.drawing, &values);
                self.drawing = drawing;
                Step::Colours(before)
            }
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn undo(&mut self) {
        self.end_gesture();
        self.forget_news();
        self.before = None;
        if let Some(step) = self.past.pop() {
            let back = self.swap(step);
            self.future.push(back);
            self.compile();
        }
    }

    pub fn redo(&mut self) {
        self.end_gesture();
        self.forget_news();
        self.before = None;
        if let Some(step) = self.future.pop() {
            let back = self.swap(step);
            self.past.push(back);
            self.compile();
        }
    }

    /// Answers a clash: `mine` keeps the text in the window, otherwise the one on the disk is taken.
    pub fn settle_clash(&mut self, mine: bool) {
        if let Some(text) = self.clash.take() {
            self.saved = text.clone();
            if !mine {
                let before = [self.text.clone(), self.drawing.clone()];
                self.edit(text);
                self.tell(before);
            }
        }
    }

    /// Takes what is on the disk at once, before a save that must not write over what an agent has written just now.
    pub fn look_now(&mut self) {
        self.seen = self.stamps();
        if self.seen != self.taken {
            self.read();
        }
    }

    pub fn save(&mut self) {
        if !self.is_folder() || self.clash.is_some() {
            return;
        }
        self.end_gesture();
        let texts = [self.text.clone(), self.drawing.clone()];
        for (i, text) in texts.into_iter().enumerate() {
            if text == *self.on_disk()[i] {
                continue;
            }
            let file = self.path.join(FILES[i]);
            if let Err(e) = bonekit_core::replace_file(&file, text.as_bytes()) {
                self.notice = Some(format!("{} cannot be saved: {e}", FILES[i]));
                return;
            }
            match i {
                0 => self.saved = text,
                _ => self.saved_drawing = text,
            }
            // This change of the file is not news.
            let now = self.stamps();
            self.taken[i] = now[i];
            self.seen[i] = now[i];
        }
        self.built = self.game.clone().map(|folder| Built {
            folder,
            revision: self.revision,
        });
        self.notice = Some("Saved".into());
        self.build();
    }

    /// Sets or forgets the folder in the game, and builds there at once.
    pub fn set_game(&mut self, folder: Option<PathBuf>) {
        self.game = folder;
        // What was built last is no longer true of the next save.
        self.notice = None;
        if let Err(e) = settings::set_game_of(&self.path, self.game.as_deref()) {
            self.notice = Some(format!("The folder cannot be remembered: {e}"));
        }
        if self.game.is_some() {
            self.save();
        }
    }

    /// Puts the character into the game as soon as the saved text is compiled.
    fn build(&mut self) {
        let Some(built) = &self.built else { return };
        if self.worker.waiting > 0 {
            return;
        }
        let fresh = built.revision == self.revision && self.problems.is_empty();
        let name = format!("{}.bonekit", self.name);
        self.notice = Some(match (fresh, &self.character) {
            (true, Some(c)) => {
                match bonekit_core::replace_file(&built.folder.join(&name), &c.bytes) {
                    Ok(()) if c.character.is_mascot() => format!("Saved, and {name} is built"),
                    Ok(()) => format!("Saved, and {name} is in the game"),
                    Err(e) => format!("Saved, but {name} cannot be written: {e}"),
                }
            }
            _ => "Saved, but not built because of the mistakes".into(),
        });
        self.built = None;
    }

    /// Takes what the worker has finished, and looks now and then whether the files have changed.
    pub fn refresh(&mut self, ctx: &egui::Context) {
        while let Some(found) = self.worker.finished() {
            match found {
                Found::Character(result) => {
                    self.take(*result);
                    self.build();
                }
                // About an older text if another one waits.
                Found::Hints(hints) if self.worker.waiting == 0 => self.hints = Some(hints),
                Found::Hints(_) => {}
            }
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
        if self.is_folder() && self.looked_around.elapsed() >= LOOK_AROUND {
            self.look_around();
        }
        ctx.request_repaint_after(LOOK_AGAIN);
    }

    /// An agent, or a script of the person, may make a character where this window does not look.
    fn look_around(&mut self) {
        self.looked_around = Instant::now();
        let mut now = beside(&self.path);
        inside(&self.path, DEEP, &mut now);
        self.strays.extend(now.difference(&self.around).cloned());
        self.around = now;
    }

    fn take(&mut self, result: Result<Finished, Vec<String>>) {
        match result {
            Ok(character) => {
                self.character = Some(Arc::new(character));
                self.version += 1;
                self.hints = None;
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
        let looking = self.is_folder() && self.hints.is_none() && self.problems.is_empty();
        self.worker.waiting > 0 || looking || self.seen != self.taken || self.built.is_some()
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
        for (own, value) in entries
            .iter()
            .filter(|_| NAMED.contains(&&section.get_ref()[..]))
        {
            if let Some(entries) = value.get_ref().as_table() {
                out.insert(
                    format!("{}.{}", section.get_ref(), own.get_ref()),
                    names(entries),
                );
            }
        }
        out.insert(section.get_ref().to_string(), names(entries));
    }
    out
}

/// What the worker sends back.
enum Found {
    Character(Box<Result<Finished, Vec<String>>>),
    Hints(Vec<String>),
}

struct Job {
    folder: PathBuf,
    name: String,
    data: String,
    drawing: String,
}

/// Compiles beside the window. Of texts that come faster than it can work, only the newest counts.
struct Worker {
    jobs: Sender<Job>,
    /// With the number of jobs that are done by it.
    results: Receiver<(usize, Found)>,
    waiting: usize,
}

/// Looking for hints takes ten times as long as compiling, so it waits until the hand rests.
const REST: Duration = Duration::from_millis(400);

impl Worker {
    fn new(ctx: egui::Context) -> Worker {
        let (jobs, inbox) = channel::<Job>();
        let (outbox, results) = channel();
        std::thread::spawn(move || {
            let mut next = inbox.recv().ok();
            while let Some(first) = next.take() {
                let mut done = 1;
                let mut job = first;
                while let Ok(newer) = inbox.try_recv() {
                    job = newer;
                    done += 1;
                }
                let built = bonekit_core::compile_text(&job.name, &job.data, &job.drawing);
                let result = match &built {
                    Ok(c) => {
                        let origin = joints::origin(&job.data);
                        let texts = [job.data.clone(), job.drawing.clone()];
                        Finished::read(c.bytes.clone(), origin, c.built_in.clone(), texts)
                    }
                    Err(problems) => Err(problems.iter().map(ToString::to_string).collect()),
                };
                if outbox
                    .send((done, Found::Character(Box::new(result))))
                    .is_err()
                {
                    return;
                }
                ctx.request_repaint();
                next = match inbox.recv_timeout(REST) {
                    Ok(newer) => Some(newer),
                    Err(RecvTimeoutError::Disconnected) => return,
                    Err(RecvTimeoutError::Timeout) => {
                        if let Ok(built) = built {
                            let hints = hints(&job, &built);
                            if outbox.send((0, Found::Hints(hints))).is_err() {
                                return;
                            }
                            ctx.request_repaint();
                        }
                        inbox.recv().ok()
                    }
                };
            }
        });
        Worker {
            jobs,
            results,
            waiting: 0,
        }
    }

    fn compile(&mut self, folder: &Path, name: &str, data: &str, drawing: &str) {
        let [name, data, drawing] = [name, data, drawing].map(String::from);
        let folder = folder.to_path_buf();
        self.waiting += 1;
        self.jobs
            .send(Job {
                folder,
                name,
                data,
                drawing,
            })
            .expect("the worker lives as long as the document");
    }

    fn finished(&mut self) -> Option<Found> {
        let (done, found) = self.results.try_recv().ok()?;
        self.waiting -= done;
        Some(found)
    }
}

/// Without the folder in front of the file, because only one is open.
fn hints(job: &Job, built: &bonekit_core::Character) -> Vec<String> {
    let Ok(c) = Character::read(&built.bytes) else {
        return vec![];
    };
    let found = bonekit_hints::find(&job.folder, &job.drawing, built, &c);
    let short = |mut hint: bonekit_core::Problem| {
        let file = Path::new(&hint.file).file_name();
        if let Some(file) = file.map(|f| f.to_string_lossy().into_owned()) {
            hint.file = file;
        }
        hint.to_string()
    };
    found.into_iter().map(short).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_a_clip_writes_itself() {
        let found = written("[idle]\nhead = 1\n[clip.wave]\nlength = 1\n\"hips.pos\" = [0, 1]");
        assert_eq!(found["idle"], ["head"]);
        assert_eq!(found["clip.wave"], ["length", "hips.pos"]);
        let found = written("[state.on]\nfade = 0.4\nknob = 9");
        assert_eq!(found["state.on"], ["fade", "knob"]);
    }

    /// The editor cannot change a state yet. It must not lose one either.
    #[test]
    fn reactions_marks_and_following_outlive_opening_changing_and_saving() {
        let mascot = Path::new(env!("CARGO_MANIFEST_DIR")).join("../characters/_mascot");
        let folder = std::env::temp_dir().join(format!("bonekit-on-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let text = std::fs::read_to_string(mascot.join(FILES[0])).unwrap();
        let marks = "[clip.nod]\nmarks = [[0.34, \"low\"], [1.0, \"end\"]]\n";
        let on = "\n[on]\nclick = [\"nod\", \"cheer\"]\nseen = { clip = \"wave\", again = true }\n\n[follow]\neyes = 0.9\nbody = { most = 3, delay = 0.7 }\n\n[value.scroll]\nclip = \"cheer\"\nstill = 0.7\n";
        let text = text.replacen("[clip.nod]\n", marks, 1) + on;
        std::fs::write(folder.join(FILES[0]), &text).unwrap();
        std::fs::copy(mascot.join(FILES[1]), folder.join(FILES[1])).unwrap();
        let mut document = Document::open(&folder, &egui::Context::default());
        // Not a clip: it is in no list of them.
        assert!(
            !crate::text::Outline::read(&text)
                .unwrap()
                .clips()
                .iter()
                .any(|clip| ["on", "follow", "value", "value.scroll"].contains(&&clip[..]))
        );
        // A clip that is made longer takes its marks along.
        let longer = crate::motion::stretch(&document.text, "clip.nod", 1.0, 2.0, &[]).unwrap();
        document.edit(crate::motion::new_clip(&longer, "bow").unwrap());
        document.save();
        let saved = std::fs::read_to_string(folder.join(FILES[0])).unwrap();
        let drawing = std::fs::read_to_string(folder.join(FILES[1])).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(saved.contains(on), "{saved}");
        let built = bonekit_core::compile_text("_mascot", &saved, &drawing).unwrap();
        let built = bonekit_play::Character::read(&built.bytes).unwrap();
        let head = &built.file.head;
        let answers: Vec<_> = head.on.iter().map(|[e, c]| (&e[..], &c[..])).collect();
        let wanted = [("click", "nod"), ("click", "cheer"), ("seen", "wave")];
        assert_eq!((answers, head.seen_again), (wanted.to_vec(), true));
        let follow = head.follow.as_ref().unwrap();
        let follow = follow.moves.iter().map(|m| (&m.channel[..], m.most[0]));
        let follow: Vec<_> = follow.filter(|m| m.0 != "head.pos").collect();
        assert_eq!(follow, [("look", 0.9), ("head", 6.0), ("body", 3.0)]);
        let value = &built.values[0];
        let clip = &built.clips[value.clip].name;
        assert_eq!((&clip[..], value.still), ("cheer", Some(0.7)));
        let nod = &built.clips[built.clip("nod").unwrap()];
        assert_eq!(nod.marks, [(0.68, "low".into()), (2.0, "end".into())]);
    }

    #[test]
    fn a_state_outlives_opening_changing_and_saving() {
        let switch = Path::new(env!("CARGO_MANIFEST_DIR")).join("../characters/_switch");
        let folder = std::env::temp_dir().join(format!("bonekit-states-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for file in FILES {
            std::fs::copy(switch.join(file), folder.join(file)).unwrap();
        }
        let mut document = Document::open(&folder, &egui::Context::default());
        let before = document.text.clone();
        document.edit(crate::motion::new_clip(&before, "nod").unwrap());
        document.save();
        let saved = std::fs::read_to_string(folder.join(FILES[0])).unwrap();
        let drawing = std::fs::read_to_string(folder.join(FILES[1])).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(saved, format!("{before}\n[clip.nod]\nlength = 1.0\n"));
        let built = bonekit_core::compile_text("_switch", &saved, &drawing).unwrap();
        let built = bonekit_play::Character::read(&built.bytes).unwrap();
        let names: Vec<_> = built.states.iter().map(|s| &s.clip.name[..]).collect();
        assert_eq!(names, ["on", "hover", "press"]);
    }
}
