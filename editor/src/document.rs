//! The character that is open: its files, the last good result of compiling them, and what is wrong with them.

mod fits;
pub mod only;
mod request;
mod watched;

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant, SystemTime};

use bonekit_core::{Lines, Scene};
use bonekit_play::Character;
use eframe::egui;
use toml::de::DeTable;

use crate::acp;
use crate::agent::Changes;
use crate::text::NAMED;
use crate::{colours, settings};
pub use request::Answer;

const FILES: [&str; 2] = ["character.toml", "drawing.svg"];
/// Hold changes that were not saved when the system ended the program. Each editor that has the folder open at the same
/// moment has files of its own, by its [`settings::Place`], and leaves those of the others alone.
fn left_over(number: usize) -> [String; 2] {
    named("unsaved", number)
}

/// Both files as they were when an agent began to work on them. They lie there only while it does.
fn before(number: usize) -> [String; 2] {
    named("before", number)
}

/// `drawing.unsaved.svg` for the first editor, `drawing.unsaved-2.svg` for a second one.
fn named(what: &str, number: usize) -> [String; 2] {
    let more = match number {
        0 => String::new(),
        n => format!("-{}", n + 1),
    };
    [("character", "toml"), ("drawing", "svg")].map(|(a, b)| format!("{a}.{what}{more}.{b}"))
}

/// What the files said when that was changed, so that whatever else came to them since is not written over.
fn base(number: usize) -> [String; 2] {
    named("base", number)
}

/// All that the editor at this place puts beside the files.
fn own_files(number: usize) -> impl Iterator<Item = String> {
    [left_over, before, base]
        .into_iter()
        .flat_map(move |f| f(number))
}

/// The places of the editors that have left such files in this folder, or have them there now.
fn have_left(folder: &Path) -> BTreeSet<usize> {
    let all = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let number = |name: &str| {
        let mut kinds = [".unsaved", ".before", ".base"].into_iter();
        let (_, rest) = kinds.find_map(|kind| name.split_once(kind))?;
        let (more, _) = rest.split_once('.')?;
        let number = match more.strip_prefix('-') {
            Some(n) => n.parse::<usize>().ok()?.checked_sub(1)?,
            None => 0,
        };
        own_files(number).any(|own| own == name).then_some(number)
    };
    all.filter_map(|e| number(&e.file_name().to_string_lossy()))
        .collect()
}
const LOOK_AGAIN: Duration = Duration::from_millis(250);
/// The same for characters in other folders, which takes a look into each.
const LOOK_AROUND: Duration = Duration::from_secs(2);
/// A program empties a file before it fills it. An empty one that is older than this is meant so.
const FILLS: Duration = Duration::from_secs(2);
/// How far down in the folder of the character.
const DEEP: usize = 3;
const MOST_STEPS: usize = 500;
/// How long the hand has to rest until unsaved work is put aside, and how long it may take at most while it goes on.
const PUT_ASIDE: Duration = Duration::from_secs(1);
const PUT_ASIDE_AT_LAST: Duration = Duration::from_secs(5);

type Stamp = Option<(SystemTime, u64)>;

/// What a step to undo or to do again brings back.
enum Step {
    /// All of character.toml.
    Data(String),
    /// One place in the drawing. The steps are undone in their order, so the place is always the one meant.
    Drawing(Patch),
    /// What was done at once, in its order.
    Several(Vec<Step>),
}

/// What makes one text into another one: from `at` on, `was` gives way to `is`.
#[derive(Clone, Debug, PartialEq)]
struct Patch {
    at: usize,
    was: String,
    is: String,
}

impl Patch {
    fn between(old: &str, new: &str) -> Patch {
        let same = |a: &mut dyn Iterator<Item = (char, char)>| -> usize {
            a.take_while(|(a, b)| a == b)
                .map(|(a, _)| a.len_utf8())
                .sum()
        };
        let at = same(&mut old.chars().zip(new.chars()));
        let (rest, now) = (&old[at..], &new[at..]);
        let end = same(&mut rest.chars().rev().zip(now.chars().rev()));
        Patch {
            at,
            was: rest[..rest.len() - end].into(),
            is: now[..now.len() - end].into(),
        }
    }

    fn back(self) -> Patch {
        Patch {
            at: self.at,
            was: self.is,
            is: self.was,
        }
    }

    fn apply(&self, text: &str) -> String {
        let end = self.at + self.was.len();
        debug_assert_eq!(text.get(self.at..end), Some(&self.was[..]));
        format!("{}{}{}", &text[..self.at], self.is, &text[end..])
    }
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
    /// What becomes of these two texts, or nothing if they do not fit together.
    pub fn of(name: &str, texts: [String; 2]) -> Option<Finished> {
        let c = bonekit_core::compile_text(name, &texts[0], &texts[1]).ok()?;
        Finished::read(c.bytes, c.origin, c.built_in, texts).ok()
    }

    /// The same once more, to change something in it.
    pub fn again(&self) -> Finished {
        Finished {
            character: Character::read(&self.bytes).expect("it was read before"),
            bytes: self.bytes.clone(),
            origin: self.origin,
            built_in: self.built_in.clone(),
            texts: self.texts.clone(),
        }
    }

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

/// Two versions of each file that is in question, and the person says which one goes on.
#[derive(Default)]
pub struct Clash {
    pub files: [Option<watched::Sides>; 2],
}

impl Clash {
    /// What only one of the two versions can have, in a few words. Everything else is in both.
    pub fn about(&self) -> String {
        let all = self.files.iter().flatten().filter(|s| !s.names.is_empty());
        let all: Vec<String> = all.map(|s| watched::few(&s.names)).collect();
        all.join(", ")
    }

    /// Whether both versions are whole and only do not go together.
    pub fn is_unfit(&self) -> bool {
        self.files.iter().flatten().any(|s| s.unfit)
    }

    /// Whether an agent has changed what was saved here while it worked.
    pub fn is_about_saved(&self) -> bool {
        self.files.iter().flatten().any(|s| s.saved)
    }
}

/// Why a save waits, and what ends that.
const WAITS: &str = "Not saved until the agent in another window is done. Your changes are saved by themselves after that. If that window asks you something, answer there";
/// The agent is done, and has left a drawing that nobody can join with.
const UNREADABLE: &str = "Not saved, because drawing.svg was changed and cannot be read. Save once more to write yours over it";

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
    /// A drawing on the disk that could not be read, and the last one before it that could. What is drawn here was made
    /// from that one.
    unreadable: Option<[String; 2]>,
    /// The drawing as it was when it was opened.
    first_drawing: String,
    past: Vec<Step>,
    future: Vec<Step>,
    /// A drag is going on, and its first change is already in the past.
    gesture: bool,
    /// Something else came to the disk than what the person has here.
    pub clash: Option<Clash>,
    /// A folder of a game, where every save also puts the finished character.
    pub game: Option<PathBuf>,
    /// What the last save says.
    pub notice: Option<String>,
    /// Why the last save did not come to the disk, until it does or the person has read it.
    pub failed: Option<String>,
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
    aside: Aside,
    /// Which files beside the real ones are its own. After `aside`, which still writes them when the window closes.
    place: settings::Place,
    /// An agent works on it, and what it writes waits until it is done.
    request: Option<request::Request>,
    /// An agent works on it, and what it writes is seen at once.
    watched: Option<watched::Watched>,
    /// What the person had saved and an agent has left out, and that is back. The chat says it too.
    pub told: Option<String>,
    /// The files as the agent knows them from the last message.
    agent_knows: Option<[String; 2]>,
    /// How many steps there were when the last one gave parts an id for a request.
    named: Option<usize>,
    /// Says so to the other windows, until it is done and the person has answered what came of it.
    at_work: Option<settings::Holds>,
    /// The person has saved while an agent is at work in another window, and it is done when that is.
    waits: bool,
    /// The hand has reached for a part that the agent has.
    pub refused: bool,
    /// The shapes of the drawing as it is on the stage, once somebody has asked for them.
    scene: Option<(u64, Result<Arc<Scene>, String>)>,
}

/// Files with what goes into them. None takes a file away.
type Files = Vec<(PathBuf, Option<String>)>;

/// Keeps unsaved work in files beside the real ones, so that a crash loses no more than a moment of it.
struct Aside {
    /// None when the window closes. It writes beside the window, so that no stroke waits for the disk.
    jobs: Option<Sender<Files>>,
    hand: Option<std::thread::JoinHandle<()>>,
    /// The revision that was put aside last, and since when a newer one waits, and when the last change came.
    done: u64,
    waits: Option<(Instant, u64, Instant)>,
    /// Whether such files may lie there.
    lies: bool,
}

impl Aside {
    fn new() -> Aside {
        let (jobs, inbox) = channel::<Files>();
        let hand = std::thread::spawn(move || {
            for (file, text) in inbox.into_iter().flatten() {
                // Nobody is there to tell when this fails, and the work is still in the window.
                let _ = match text {
                    Some(text) => bonekit_core::replace_file(&file, text.as_bytes()),
                    None => std::fs::remove_file(&file),
                };
            }
        });
        Aside {
            jobs: Some(jobs),
            hand: Some(hand),
            done: 0,
            waits: None,
            lies: false,
        }
    }

    fn write(&mut self, files: Files) {
        self.lies = files.iter().any(|f| f.1.is_some());
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(files);
        }
    }

    /// Waits until everything is on the disk.
    fn finish(&mut self) {
        self.jobs = None;
        if let Some(hand) = self.hand.take() {
            let _ = hand.join();
        }
    }
}

impl Drop for Aside {
    fn drop(&mut self) {
        self.finish();
    }
}

/// Whether there is a drawing alone in this folder, which nothing moves yet.
pub fn is_drawing(folder: &Path) -> bool {
    folder.join(FILES[1]).is_file() && !folder.join(FILES[0]).exists()
}

/// Removes the folder of a drawing without a name, with the files that the editor at this place has put there. If there is
/// anything else in it, or another editor has it open, it stays.
fn forget(draft: &Path, number: usize) {
    if !settings::is_draft(draft) {
        return;
    }
    for name in own_files(number) {
        let _ = std::fs::remove_file(draft.join(name));
    }
    if have_left(draft).is_empty() && !settings::is_open(draft, Some(number)) {
        let _ = std::fs::remove_file(draft.join(FILES[1]));
        let _ = std::fs::remove_dir(draft);
    }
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
        let place = settings::hold_folder(&whole);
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
            unreadable: None,
            first_drawing: String::new(),
            past: vec![],
            future: vec![],
            gesture: false,
            clash: None,
            game: None,
            notice: None,
            failed: None,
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
            aside: Aside::new(),
            place,
            request: None,
            watched: None,
            told: None,
            agent_knows: None,
            at_work: None,
            waits: false,
            refused: false,
            named: None,
            scene: None,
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
    pub fn keep_changes(&mut self) {
        if self.unsaved() || self.aside.lies {
            let files = self.to_put_aside();
            self.aside.write(files);
        }
        self.aside.finish();
        // The next start may come while an agent of this one still ends.
        self.place.let_go();
    }

    /// The same while the window stays open. Gives whether everything lies there, read again from the disk.
    pub fn is_kept(&mut self) -> bool {
        self.end_gesture();
        if !self.unsaved() && !self.aside.lies {
            return true;
        }
        let files = self.to_put_aside();
        self.aside.write(files.clone());
        let lies = self.aside.lies;
        self.aside.finish();
        self.aside = Aside::new();
        (self.aside.lies, self.aside.done) = (lies, self.revision);
        let there = |(file, text): &(PathBuf, Option<String>)| {
            std::fs::read_to_string(file).ok().as_ref() == text.as_ref()
        };
        files.iter().all(there)
    }

    /// The person has said that unsaved changes are not wanted.
    pub fn throw_away(&mut self) {
        let number = self.place.number;
        let files = own_files(number)
            .map(|name| (self.path.join(name), None))
            .collect();
        self.aside.write(files);
        self.aside.finish();
        self.forget_draft();
    }

    /// What differs from the disk with its text, and with what it was made of. What does not differ without one.
    fn to_put_aside(&self) -> Files {
        let mut texts = [&self.text, &self.drawing];
        for (text, sides) in texts
            .iter_mut()
            .zip(self.clash.iter().flat_map(|c| &c.files))
        {
            // With what came meanwhile and is not in question.
            if let Some(sides) = sides.as_ref().filter(|s| s.saved) {
                *text = &sides.mine;
            }
        }
        let number = self.place.number;
        // What is changed in one file may need what the other one said then.
        let any = texts != self.on_disk();
        let names = left_over(number).into_iter().zip(base(number));
        let from = [&self.saved, self.drawn_from()];
        let all = names.zip(texts.into_iter().zip(self.on_disk().into_iter().zip(from)));
        let all = all.flat_map(|((new, old), (text, (saved, from)))| {
            let put = |name: String, text: &String| {
                (self.path.join(name), (text != saved).then(|| text.clone()))
            };
            let was = (self.path.join(old), any.then(|| from.clone()));
            [was, put(new, text)]
        });
        all.collect()
    }

    /// Writes unsaved work beside the files a moment after the last change, and while somebody goes on without a rest
    /// every few seconds. A crash asks nobody first.
    fn put_aside(&mut self) {
        // A save is no new revision, and what lies there is not wanted any more after it.
        let saved = self.aside.lies && !self.unsaved();
        if !self.is_folder() || (self.revision == self.aside.done && !saved) {
            return;
        }
        let now = Instant::now();
        let (since, seen, last) = self.aside.waits.unwrap_or((now, self.revision, now));
        let last = if seen == self.revision { last } else { now };
        self.aside.waits = Some((since, self.revision, last));
        // Where nothing is left to lose, nothing is left lying either.
        let waits = self.unsaved() || !self.aside.lies;
        if waits && last.elapsed() < PUT_ASIDE && since.elapsed() < PUT_ASIDE_AT_LAST {
            return;
        }
        if self.unsaved() || self.aside.lies {
            let files = self.to_put_aside();
            self.aside.write(files);
        }
        self.aside.done = self.revision;
        self.aside.waits = None;
    }

    /// Takes such changes up again, as steps that can be undone. The files stay until the work is saved: the next crash
    /// may come before that.
    fn bring_back(&mut self) {
        if !self.is_folder() || self.revision == 0 {
            return;
        }
        self.take_over();
        if self.after_a_crash() {
            self.notice = Some("The editor closed while the AI was at work. This is your drawing without its half work, and nothing is saved yet".into());
            return;
        }
        let read = |name| std::fs::read_to_string(self.path.join(name)).ok();
        let [text, drawing] = left_over(self.place.number).map(read);
        let [old_text, old_drawing] = base(self.place.number).map(read);
        self.aside.lies = text.is_some() || drawing.is_some();
        let before = self.revision;
        let now = self.on_disk().map(String::clone);
        // The files may be others since, such as from an agent that went on in another window.
        let drawing = drawing.or_else(|| old_drawing.clone().filter(|_| self.aside.lies));
        let text = text.or_else(|| old_text.clone().filter(|_| self.aside.lies));
        if let Some(drawing) = drawing {
            self.draw(drawing);
            self.end_gesture();
            self.saved_drawing = old_drawing.unwrap_or_else(|| now[1].clone());
        }
        if let Some(text) = text {
            self.edit(text);
            self.end_gesture();
            self.saved = old_text.unwrap_or_else(|| now[0].clone());
        }
        let asks = self.asks_if_unfit(&now);
        let [text, drawing] = now;
        if !asks[1] && drawing != self.saved_drawing {
            self.take_drawing(drawing, false);
        }
        if !asks[0] && text != self.saved {
            self.take_text(text);
        }
        if self.revision != before {
            // What was joined with them is not on the stage yet.
            self.compile();
            let more = self.notice.take().map(|n| format!(". {n}"));
            let more = more.unwrap_or_default();
            self.notice = Some(format!("These changes were not saved last time{more}"));
        }
    }

    /// Two editors may have ended without a word, and only one of them starts again. What the other one has left becomes
    /// this one's, if it has nothing of its own there. Otherwise it waits for the next time.
    fn take_over(&mut self) {
        let mine = self.place.number;
        let left = have_left(&self.path);
        if left.contains(&mine) {
            return;
        }
        for other in left {
            // Whoever is there still needs its files.
            let Some(_held) = settings::hold_place(&self.path, other) else {
                continue;
            };
            for (from, to) in own_files(other).zip(own_files(mine)) {
                let _ = std::fs::rename(self.path.join(from), self.path.join(to));
            }
            return;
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

    /// Whether a program has emptied one of the files just now. What is put there before it is filled takes its place,
    /// and what the program writes is gone.
    fn is_being_filled(&self) -> bool {
        let known = self.on_disk().map(|text| !text.is_empty());
        self.seen.iter().zip(known).any(|(stamp, known)| {
            let empty = stamp.filter(|(_, long)| known && *long == 0);
            empty.is_some_and(|(at, _)| at.elapsed().is_ok_and(|e| e < FILLS))
        })
    }

    fn read(&mut self) {
        if !self.is_being_filled() {
            self.read_as_it_is();
        }
    }

    fn read_as_it_is(&mut self) {
        self.taken = self.seen;
        let mut read = vec![];
        for (i, file) in self.files().into_iter().enumerate() {
            match std::fs::read(&file) {
                Ok(bytes) => read.push(bytes),
                // A drawing that is not a character yet, or no longer.
                Err(e)
                    if e.kind() == std::io::ErrorKind::NotFound && i == 0 && self.is_folder() =>
                {
                    read.push(vec![])
                }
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
        let now = [text.clone(), drawing.clone()];
        let asks = match first {
            true => [false; 2],
            false => {
                self.goes_on_with_mine(&now);
                self.asks_if_unfit(&now)
            }
        };
        let due = self.no_more_unfit(&now, asks);
        // An agent may have written a file without what the person has saved meanwhile.
        let drawing = match asks[1] || drawing == self.saved_drawing && !due[1] {
            true => None,
            false => self.with_saved(1, drawing),
        };
        let asked = |d: &Document, i: usize| {
            let sides = d.clash.as_ref().and_then(|c| c.files[i].as_ref());
            !asks[i] && sides.is_some_and(|sides| !sides.saved)
        };
        // What is still in question is asked again with what has come.
        if asked(self, 1) {
            self.asks_no_more(1);
        }
        if let Some(drawing) = drawing {
            self.take_drawing(drawing, first);
        }
        let text = match asks[0] || text == self.saved && !due[0] {
            true => None,
            false => self.with_saved(0, text),
        };
        if asked(self, 0) {
            self.asks_no_more(0);
        }
        match text {
            Some(text) if first => {
                self.saved.clone_from(&text);
                self.text = text;
            }
            Some(text) => self.take_text(text),
            None => {}
        }
        if !first {
            self.tell(before);
        }
        if let Some(names) = &self.told {
            self.notice = Some(format!("Yours is kept: {names}"));
        }
        self.compile();
    }

    /// character.toml on the disk is another one. What was changed here and not saved stays, entry by entry, and where
    /// both have changed the same the person is asked.
    fn take_text(&mut self, theirs: String) {
        let joined = match self.text == self.saved || self.text == theirs {
            true => Ok(theirs.clone()),
            false => watched::beside(&self.saved, &self.text, &theirs),
        };
        match joined {
            Ok(text) => {
                self.asks_no_more(0);
                self.saved = theirs;
                // Undo also takes back what came from outside.
                if text != self.text {
                    // What it says about the drawing is still true.
                    let notice = self.notice.take();
                    self.change(text);
                    self.notice = notice;
                }
            }
            Err(sides) => self.clash.get_or_insert_default().files[0] = Some(*sides),
        }
    }

    /// The question about this file is gone.
    fn asks_no_more(&mut self, i: usize) {
        if let Some(clash) = &mut self.clash {
            clash.files[i] = None;
        }
        self.clash.take_if(|c| c.files.iter().all(Option::is_none));
    }

    /// The drawing on the disk is another one. What the hand has changed and not saved stays, shape by shape.
    fn take_drawing(&mut self, theirs: String, first: bool) {
        let base = self.drawn_from().clone();
        let before = std::mem::replace(&mut self.saved_drawing, theirs.clone());
        if first {
            self.drawing = theirs;
            return;
        }
        let new = match request::joined(&base, &self.drawing, &theirs, bonekit_core::merge) {
            Some((new, kept)) => {
                self.kept_mine(&kept);
                new
            }
            None if self.drawing == before => {
                self.unreadable = Some([theirs.clone(), base]);
                theirs
            }
            // Cannot be read, so there is nothing to join. It stays on the disk until the next save.
            None => {
                self.unreadable = Some([theirs, base]);
                self.notice =
                    Some("drawing.svg was changed and cannot be read. Yours is still here".into());
                return;
            }
        };
        let notice = self.notice.take();
        self.end_gesture();
        self.redraw(new);
        self.notice = notice;
    }

    /// Whether the drawing on the disk could not be read.
    fn is_unreadable(&self) -> bool {
        matches!(&self.unreadable, Some([now, _]) if *now == self.saved_drawing)
    }

    /// The last drawing on the disk that could be read.
    fn drawn_from(&self) -> &String {
        match &self.unreadable {
            Some([_, last]) if self.is_unreadable() => last,
            _ => &self.saved_drawing,
        }
    }

    /// Both sides have changed the same shapes, and those of the hand are kept.
    fn kept_mine(&mut self, names: &[String]) {
        let names = match names {
            [] => return,
            [one] => format!("\"{one}\""),
            [one, two] => format!("\"{one}\" and \"{two}\""),
            [one, rest @ ..] => format!("\"{one}\" and {} more", rest.len()),
        };
        self.notice = Some(format!("You changed {names} meanwhile, so yours stayed"));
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
        if text.is_empty() {
            // Nothing moves yet, so there is nothing to build. The drawing itself is on the stage.
            self.character = None;
            self.hints = Some(vec![]);
            self.problems = match self.scene() {
                Ok(_) => vec![],
                Err(why) => vec![format!("drawing.svg: {why}")],
            };
            return;
        }
        self.worker.compile(&self.path, &self.name, text, drawing);
    }

    /// Whether this is just a drawing: there is no character.toml, so nothing moves yet.
    pub fn is_drawing(&self) -> bool {
        self.is_folder() && self.shown()[0].is_empty()
    }

    /// Both texts as the stage shows them.
    fn shown(&self) -> [&String; 2] {
        match &self.before {
            Some(before) => before.each_ref(),
            None => [&self.text, &self.drawing],
        }
    }

    /// The drawing in view, which may be the one before a change.
    pub fn shown_drawing(&self) -> &str {
        self.shown()[1]
    }

    /// The shapes of the drawing, read once for each change.
    pub fn scene(&mut self) -> Result<Arc<Scene>, String> {
        if let Some((_, scene)) = self.scene.as_ref().filter(|s| s.0 == self.revision) {
            return scene.clone();
        }
        let [text, drawing] = self.shown();
        let lines = (!text.is_empty()).then(|| Lines::of(text));
        let scene = Scene::read(drawing, lines.as_ref()).map(Arc::new);
        self.scene = Some((self.revision, scene.clone()));
        scene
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
        if settings::is_worked_on(&self.path, self.place.number) {
            return Err("An agent works on this character in another window, so nothing was changed. Press it once more when that agent is done".into());
        }
        let was = self.on_disk().map(String::clone);
        for (i, text) in files.iter().enumerate().rev() {
            self.write(i, text)?;
        }
        self.end_gesture();
        self.forget_news();
        let [text, drawing] = files.clone();
        self.clash = None;
        self.saved_drawing.clone_from(&drawing);
        self.redraw(drawing);
        self.saved = text.clone();
        if text != self.text {
            self.change(text);
        }
        // These changes of the files are not news.
        self.seen = self.stamps();
        self.taken = self.seen;
        self.before = None;
        self.agree(&was);
        self.compile();
        Ok(())
    }

    /// Writes one of the two files. An empty character.toml means that there is none.
    fn write(&self, i: usize, text: &str) -> Result<(), String> {
        let file = self.path.join(FILES[i]);
        let done = match (i, text.is_empty()) {
            (0, true) => match std::fs::remove_file(&file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            },
            _ => bonekit_core::replace_file(&file, text.as_bytes()),
        };
        done.map_err(|e| format!("{} cannot be saved: {e}", FILES[i]))
    }

    /// Whether there are changes that the disk does not have.
    pub fn unsaved(&self) -> bool {
        self.is_folder() && self.revision > 0 && self.on_disk() != [&self.text, &self.drawing]
    }

    pub fn on_disk(&self) -> [&String; 2] {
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

    /// Takes both files as one step to undo.
    pub fn turn_into(&mut self, [text, drawing]: [String; 2]) {
        self.end_gesture();
        self.forget_news();
        self.before = None;
        let mut steps = vec![];
        if drawing != self.drawing {
            let patch = Patch::between(&self.drawing, &drawing);
            self.drawing = drawing;
            steps.push(Step::Drawing(patch));
        }
        if text != self.text {
            steps.push(Step::Data(std::mem::replace(&mut self.text, text)));
        }
        if !steps.is_empty() {
            self.step(Step::Several(steps));
            self.compile();
        }
    }

    /// Gives the drawing these colours. All until the next `end_gesture` is one step.
    pub fn paint(&mut self, values: &[(String, String)]) {
        self.draw(colours::set(&self.drawing, values).0);
    }

    /// Takes a new drawing. All until the next `end_gesture` is one step.
    pub fn draw(&mut self, drawing: String) {
        if drawing == self.drawing {
            return;
        }
        if !self.spares(&drawing) {
            self.refused = true;
            return;
        }
        self.forget_news();
        self.before = None;
        if let Some(Step::Drawing(patch)) = self.past.last_mut().filter(|_| self.gesture) {
            let first = patch.clone().back().apply(&self.drawing);
            *patch = Patch::between(&first, &drawing);
            self.drawing = drawing;
        } else {
            self.redraw(drawing);
            self.gesture = true;
        }
        self.compile();
    }

    /// The drawing as it was when the drag began.
    pub fn drawing_before_gesture(&self) -> String {
        match self.past.last().filter(|_| self.gesture) {
            Some(Step::Drawing(patch)) => patch.clone().back().apply(&self.drawing),
            _ => self.drawing.clone(),
        }
    }

    /// Another drawing as a step of its own.
    fn redraw(&mut self, drawing: String) {
        if drawing != self.drawing {
            let patch = Patch::between(&self.drawing, &drawing);
            self.drawing = drawing;
            self.step(Step::Drawing(patch));
        }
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
            Step::Drawing(patch) => {
                let back = patch.back();
                self.drawing = back.apply(&self.drawing);
                Step::Drawing(back)
            }
            Step::Several(all) => {
                let back = all.into_iter().rev().map(|step| self.swap(step));
                Step::Several(back.collect())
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
            if !self.spares(&self.drawing) {
                self.refused = true;
                let again = self.swap(back);
                return self.past.push(again);
            }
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
            if !self.spares(&self.drawing) {
                self.refused = true;
                let again = self.swap(back);
                return self.future.push(again);
            }
            self.past.push(back);
            self.compile();
        }
    }

    /// Takes what is on the disk at once, before a save that must not write over what an agent has written just now.
    pub fn look_now(&mut self) {
        if self.is_lent() {
            return;
        }
        self.seen = self.stamps();
        if self.seen != self.taken || self.is_other_text() {
            self.read();
        }
    }

    /// Whether the files say something else than what was read or written here last. Two writes within a few
    /// milliseconds may have the same time, and the same length too.
    fn is_other_text(&self) -> bool {
        let text = |file| std::fs::read(file).unwrap_or_default();
        let mut all = self.files().into_iter().zip(self.on_disk());
        self.is_folder() && all.any(|(file, known)| text(file) != known.as_bytes())
    }

    /// Whether it lies beside the settings, because it has no name yet.
    pub fn is_draft(&self) -> bool {
        settings::is_draft(&self.path)
    }

    /// Gives a drawing without a name its folder, and saves it there. What was done can still be undone.
    pub fn settle(&mut self, folder: &Path) -> Result<(), String> {
        let trouble = |e| format!("{} cannot be made: {e}", acp::shown(folder));
        if let Some(home) = folder.parent() {
            std::fs::create_dir_all(home).map_err(trouble)?;
        }
        // Never into one that is there: something of somebody may lie in it.
        std::fs::create_dir(folder).map_err(trouble)?;
        let folder = folder.canonicalize().map_err(trouble)?;
        // Waits for what is still written into the old folder. The new one needs somebody who writes as well.
        let lies = self.aside.lies;
        self.aside = Aside::new();
        self.aside.lies = lies;
        let name = folder.file_name().unwrap_or_default();
        let name = name.to_string_lossy().into_owned();
        let place = settings::hold_folder(&folder);
        let old_place = std::mem::replace(&mut self.place, place);
        let old = std::mem::replace(&mut self.path, folder);
        let old_work = self.at_work.take();
        if old_work.is_some() {
            self.says_it_works();
        }
        let saved = [&mut self.saved, &mut self.saved_drawing].map(std::mem::take);
        self.write_down();
        if self.saved_drawing != self.drawing {
            // It stays where it was, with everything in it.
            self.at_work = old_work;
            self.place = old_place;
            let new = std::mem::replace(&mut self.path, old);
            [self.saved, self.saved_drawing] = saved;
            // Only the empty folder from above.
            let _ = std::fs::remove_dir(new);
            return Err(self.notice.take().unwrap_or_default());
        }
        self.name = name;
        self.around = beside(&self.path);
        self.aside.lies = false;
        forget(&old, old_place.number);
        Ok(())
    }

    /// Takes away the folder of a drawing that never got a name and that nobody wants.
    pub fn forget_draft(&mut self) {
        if self.is_draft() {
            self.aside.finish();
            forget(&self.path, self.place.number);
        }
    }

    pub fn save(&mut self) {
        if !self.is_folder() || self.clash.is_some() || self.saves_later() {
            return;
        }
        // Another editor or program may have saved since the last look, and a window in the background looks seldom.
        self.end_gesture();
        let waited = self.waits;
        // Whose shape stayed was said while it waited, and maybe nobody has looked.
        let stayed = self.notice.take();
        let stayed = stayed.filter(|n| waited && n.starts_with("You changed"));
        self.failed = None;
        // The agent there may have read the files already, and would write over what comes now.
        self.waits = self.unsaved() && settings::is_worked_on(&self.path, self.place.number);
        if self.waits {
            return;
        }
        let old = self.saved_drawing.clone();
        self.look_now();
        if waited && self.is_being_filled() {
            self.waits = true;
            return;
        }
        let cannot = self.saved_drawing != old && Scene::read(&self.saved_drawing, None).is_err();
        if self.clash.is_some() || cannot {
            // The person decides first.
            self.waits = waited;
            self.failed = self.notice.clone().filter(|_| cannot);
            return;
        }
        let told = self.notice.take().or(stayed);
        self.write_down();
        if let (Some(told), Some("Saved")) = (told, self.notice.as_deref()) {
            self.notice = Some(format!("Saved. {told}"));
        }
    }

    /// From now on the other windows with this character wait with what the person saves there.
    fn says_it_works(&mut self) {
        // The old one goes first, because both may be the same file.
        self.at_work = None;
        self.at_work = Some(settings::hold_work(&self.path, self.place.number));
    }

    /// Why what the person has saved here is not on the disk yet.
    pub fn why_it_waits(&self) -> Option<&'static str> {
        if !self.waits || !self.unsaved() || self.clash.is_some() {
            return None;
        }
        let done = || !settings::is_worked_on(&self.path, self.place.number);
        Some(match self.is_unreadable() && done() {
            true => UNREADABLE,
            false => WAITS,
        })
    }

    fn write_down(&mut self) {
        let texts = [self.text.clone(), self.drawing.clone()];
        for (i, text) in texts.into_iter().enumerate() {
            if text == *self.on_disk()[i] {
                continue;
            }
            if let Err(e) = self.write(i, &text) {
                self.failed = Some(e.clone());
                self.notice = Some(e);
                return;
            }
            if let Some(watched) = &mut self.watched {
                watched.saved(i, &text);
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
        self.built = self
            .game
            .clone()
            .filter(|_| !self.is_drawing())
            .map(|folder| Built {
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
        self.put_aside();
        if !self.is_lent() && !self.is_watched() && self.clash.is_none() {
            self.at_work = None;
        }
        // Only the person writes over what cannot be read.
        let may = self.waits && !self.gesture && !self.is_unreadable();
        if may && !settings::is_worked_on(&self.path, self.place.number) {
            self.save();
        }
        if self.looked.elapsed() >= LOOK_AGAIN {
            self.looked = Instant::now();
            let now = self.stamps();
            // Waits until two looks agree, because a drawing program may still be writing.
            if now == self.seen && now != self.taken && !self.is_lent() {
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
        if self.is_drawing() {
            // It was built from a character.toml that is gone meanwhile.
            return;
        }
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
        self.worker.waiting > 0
            || looking
            || (self.seen != self.taken && !self.is_lent())
            || self.built.is_some()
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
                        let texts = [job.data.clone(), job.drawing.clone()];
                        Finished::read(c.bytes.clone(), c.origin, c.built_in.clone(), texts)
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
        crate::own::remove(&folder).unwrap();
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
        crate::own::remove(&folder).unwrap();
        assert_eq!(saved, format!("{before}\n[clip.nod]\nlength = 1.0\n"));
        let built = bonekit_core::compile_text("_switch", &saved, &drawing).unwrap();
        let built = bonekit_play::Character::read(&built.bytes).unwrap();
        let names: Vec<_> = built.states.iter().map(|s| &s.clip.name[..]).collect();
        assert_eq!(names, ["on", "hover", "press"]);
    }

    #[test]
    fn a_patch_goes_there_and_back() {
        for (a, b) in [
            ("", "a"),
            ("aaa", "aa"),
            ("abc", "abc"),
            ("a é b", "a è b"),
            ("<a/><a/>", "<a/><a/><a/>"),
            ("one two", ""),
        ] {
            let patch = Patch::between(a, b);
            assert_eq!(patch.apply(a), b);
            assert_eq!(patch.back().apply(b), a);
        }
    }

    const PLAIN: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\">\n<path id=\"a\" d=\"M0 0h9v9z\"/>\n<path id=\"b\" d=\"M0 0h9v9z\"/>\n</svg>\n";

    fn folder(name: &str, drawing: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("bonekit-{name}-{}", std::process::id()));
        let _ = crate::own::remove(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(FILES[1]), drawing).unwrap();
        folder.canonicalize().unwrap()
    }

    #[test]
    fn a_drawing_alone_opens_saves_and_becomes_a_character_and_a_drawing_again() {
        let folder = folder("alone", PLAIN);
        let ctx = egui::Context::default();
        let mut document = Document::open(&folder, &ctx);
        assert!(document.is_drawing() && document.problems.is_empty() && !document.unsaved());
        assert_eq!(document.scene().unwrap().elements.len(), 3);
        document.draw(PLAIN.replace("h9", "h8"));
        document.end_gesture();
        assert!(document.unsaved());
        document.save();
        assert!(!document.unsaved() && !folder.join(FILES[0]).exists());
        assert_eq!(
            std::fs::read_to_string(folder.join(FILES[1])).unwrap(),
            PLAIN.replace("h9", "h8")
        );
        // Somebody writes a character.toml.
        std::fs::write(folder.join(FILES[0]), "[character]\n").unwrap();
        document.look_now();
        assert!(!document.is_drawing() && !document.unsaved());
        // To take that back is to have just a drawing again, also on the disk.
        document.undo();
        assert!(document.is_drawing() && document.unsaved());
        document.save();
        assert!(!folder.join(FILES[0]).exists() && !document.unsaved());
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        crate::own::remove(&folder).unwrap();
    }

    #[test]
    fn what_the_hand_and_another_program_change_at_once_is_both_there() {
        let folder = folder("both", PLAIN);
        let mut document = Document::open(&folder, &egui::Context::default());
        let mine = PLAIN.replace("id=\"a\" d=\"M0", "id=\"a\" d=\"M5");
        document.draw(mine.clone());
        document.end_gesture();
        let theirs = PLAIN.replace("id=\"b\" d=\"M0", "id=\"b\" d=\"M7");
        std::fs::write(folder.join(FILES[1]), &theirs).unwrap();
        document.look_now();
        assert!(document.drawing.contains("M5") && document.drawing.contains("M7"));
        // One history: the last one first, whoever it was.
        document.undo();
        assert_eq!(document.drawing, mine);
        document.undo();
        assert_eq!(document.drawing, PLAIN);
        document.redo();
        document.redo();
        assert!(document.drawing.contains("M5") && document.drawing.contains("M7"));
        // What cannot be read takes nothing away.
        let both = document.drawing.clone();
        std::fs::write(folder.join(FILES[1]), "<svg><g").unwrap();
        document.look_now();
        assert_eq!(document.drawing, both);
        assert!(document.notice.as_ref().unwrap().contains("still here"));
        crate::own::remove(&folder).unwrap();
    }

    /// A process of its own that draws without a rest in this folder until it is killed, or this process if it is that one.
    #[allow(clippy::disallowed_types)]
    fn draws_elsewhere(folder: &Path, test: &str) -> std::process::Child {
        const DRAWS: &str = "BONEKIT_TEST_DRAWS_TOO";
        if let Some(folder) = std::env::var_os(DRAWS) {
            let ctx = egui::Context::default();
            let mut document = Document::open(Path::new(&folder), &ctx);
            for n in 0..3000 {
                document.draw(PLAIN.replace("M0", &format!("M{n}")));
                document.refresh(&ctx);
                std::thread::sleep(Duration::from_millis(20));
            }
            std::process::exit(0);
        }
        std::process::Command::new(std::env::current_exe().unwrap())
            .args([&format!("document::tests::{test}"), "--exact"])
            .env(DRAWS, folder)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap()
    }

    fn wait_for(file: &Path) {
        let since = Instant::now();
        while !file.exists() {
            assert!(since.elapsed() < Duration::from_secs(30), "{file:?}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// What one editor has put aside is its own for as long as it runs, and is there for the next one after a crash.
    #[test]
    fn two_editors_leave_each_other_what_is_not_saved() {
        let ctx = egui::Context::default();
        let draft = settings::new_draft("two-editors", PLAIN).unwrap();
        // As the editor knows them: on Windows the whole path is written in another way.
        let places = [folder("two-editors", PLAIN), draft].map(|p| p.canonicalize().unwrap());
        for place in places {
            let test = "two_editors_leave_each_other_what_is_not_saved";
            let mut first = draws_elsewhere(&place, test);
            let aside = place.join(&left_over(0)[1]);
            wait_for(&aside);
            // The second one shows what is saved, and has a place of its own for what it does.
            let mut second = Document::open(&place, &ctx);
            assert!(!second.unsaved() && second.drawing == PLAIN, "{place:?}");
            let mine = PLAIN.replace("M0", "M-7");
            second.draw(mine.clone());
            second.keep_beside();
            wait_for(&place.join(&left_over(1)[1]));
            second.throw_away();
            drop(second);
            assert!(!place.join(&left_over(1)[1]).exists());
            assert!(aside.exists() && place.join(FILES[1]).exists());
            // Untouched it goes as quietly.
            Document::open(&place, &ctx).forget_draft();
            assert!(aside.exists() && place.join(FILES[1]).exists());
            // Both end without a word: the second one here only lets go, the first one is killed.
            let mut second = Document::open(&place, &ctx);
            second.draw(mine.clone());
            second.keep_changes();
            drop(second);
            first.kill().unwrap();
            first.wait().unwrap();
            let mut next = Document::open(&place, &ctx);
            assert!(next.unsaved() && next.drawing != mine);
            assert!(next.drawing != PLAIN);
            next.save();
            next.keep_changes();
            drop(next);
            // Then the turn of the other one comes. Nobody has said that it is not wanted.
            let mut last = Document::open(&place, &ctx);
            assert!(last.unsaved() && last.drawing == mine);
            last.throw_away();
            drop(last);
            match settings::is_draft(&place) {
                true => assert!(!place.exists(), "nobody has it any more"),
                false => crate::own::remove(&place).unwrap(),
            }
        }
    }

    /// What lies beside a saved drawing would come back at the next start, also over what has been changed since then.
    #[test]
    fn a_save_takes_away_what_was_put_aside() {
        let folder = folder("saved-aside", PLAIN);
        let ctx = egui::Context::default();
        let aside = folder.join(&left_over(0)[1]);
        let mut document = Document::open(&folder, &ctx);
        document.draw(PLAIN.replace("M0", "M-7"));
        let since = Instant::now();
        for saved in [false, true] {
            if saved {
                document.save();
            }
            while aside.exists() == saved {
                assert!(since.elapsed() < Duration::from_secs(30), "{saved}");
                document.refresh(&ctx);
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        crate::own::remove(&folder).unwrap();
    }

    /// Whoever saves second has not seen yet what the first one has saved.
    #[test]
    fn saving_in_two_editors_keeps_the_work_of_both() {
        let two = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 9 9\"><path id=\"a\" d=\"M0 0h1v1z\"/><path id=\"b\" d=\"M5 5h1v1z\"/></svg>";
        let folder = folder("two-save", two);
        let ctx = egui::Context::default();
        let [mut first, mut second] = [(); 2].map(|()| Document::open(&folder, &ctx));
        let on_disk = || std::fs::read_to_string(folder.join(FILES[1])).unwrap();
        first.draw(two.replace("M0 0", "M1 1"));
        second.draw(two.replace("M5 5", "M6 6"));
        first.save();
        // As if both had saved in the same moment. The length is the same anyway.
        let file = std::fs::File::options()
            .write(true)
            .open(folder.join(FILES[1]));
        let [_, Some((then, _))] = second.taken else {
            panic!("it was read");
        };
        file.unwrap().set_modified(then).unwrap();
        second.save();
        assert!(on_disk().contains("M1 1") && on_disk().contains("M6 6"));
        assert!(!second.unsaved());
        // The same shape in both: the one of the hand here stays, and it is said.
        first.look_now();
        first.draw(first.drawing.replace("M1 1", "M2 2"));
        second.draw(second.drawing.replace("M1 1", "M3 3"));
        first.save();
        second.save();
        assert!(on_disk().contains("M3 3"));
        let said = second.notice.clone().unwrap();
        assert!(said.starts_with("Saved. You changed \"a\""), "{said}");
        // What cannot be read is not written over at once.
        std::fs::write(folder.join(FILES[1]), "<svg><g").unwrap();
        second.draw(second.drawing.replace("M3 3", "M4 4"));
        second.save();
        assert_eq!(on_disk(), "<svg><g");
        assert!(second.unsaved() && second.notice.is_some());
        second.save();
        assert!(on_disk().contains("M4 4"));
        // character.toml is a question.
        std::fs::write(folder.join(FILES[0]), "# theirs").unwrap();
        second.edit("# mine".into());
        second.save();
        assert!(second.clash.is_some());
        crate::own::remove(&folder).unwrap();
    }

    /// The real thing: a process of its own draws and is killed in the middle of a stroke. No window is closed, and
    /// nothing gets a word of goodbye.
    #[test]
    #[allow(clippy::disallowed_types)]
    fn a_crash_in_the_middle_of_a_stroke_loses_at_most_a_moment() {
        const DRAWS: &str = "BONEKIT_TEST_DRAWS";
        if let Some(folder) = std::env::var_os(DRAWS) {
            let ctx = egui::Context::default();
            let mut document = Document::open(Path::new(&folder), &ctx);
            // Never rests, and never ends the gesture. What it draws says when, however slow the computer is.
            // It ends by itself if nobody kills it.
            let since = Instant::now();
            while since.elapsed() < Duration::from_secs(60) {
                let now = since.elapsed().as_millis();
                document.draw(PLAIN.replace("M0", &format!("M{now}")));
                document.refresh(&ctx);
                println!("{now}");
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        let folder = folder("crash", PLAIN);
        let itself = "document::tests::a_crash_in_the_middle_of_a_stroke_loses_at_most_a_moment";
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([itself, "--exact", "--nocapture"])
            .env(DRAWS, &folder)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let left = folder.join(&left_over(0)[1]);
        let since = Instant::now();
        while !left.exists() && since.elapsed() < Duration::from_secs(30) {
            std::thread::sleep(Duration::from_millis(50));
        }
        // SIGKILL here, TerminateProcess on Windows.
        child.kill().unwrap();
        child.wait().unwrap();
        assert_eq!(
            std::fs::read_to_string(folder.join(FILES[1])).unwrap(),
            PLAIN
        );
        let ctx = egui::Context::default();
        let mut document = Document::open(&folder, &ctx);
        let number = |text: &str| -> usize {
            let at = text.find("d=\"M").unwrap() + 4;
            text[at..at + text[at..].find(' ').unwrap()]
                .parse()
                .unwrap()
        };
        let half = PUT_ASIDE_AT_LAST.as_millis() / 2;
        assert!(
            number(&document.drawing) as u128 > half,
            "{}",
            document.drawing
        );
        assert!(document.scene().is_ok() && document.unsaved());
        assert_eq!(
            document.notice.as_deref(),
            Some("These changes were not saved last time")
        );
        // It stays until it is saved, for the next crash may come first.
        assert!(left.exists());
        let brought = document.drawing.clone();
        document.undo();
        assert_eq!(document.drawing, PLAIN);
        document.redo();
        document.save();
        document.keep_changes();
        assert_eq!(
            std::fs::read_to_string(folder.join(FILES[1])).unwrap(),
            brought
        );
        assert!(!left.exists());
        crate::own::remove(&folder).unwrap();
    }
}
