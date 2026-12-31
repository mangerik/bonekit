//! Something new while an agent makes it. Its folder begins with the small figure of `bonekit new`, on which the agent
//! builds and for which nobody has asked. As long as the files are still that, nothing of it is shown, and afterwards only
//! what differs from it, until the agent is done.
//!
//! Most agents write the whole drawing first, and character.toml a minute later. Until the two fit together again what is
//! drawn stands there as it is, without moves.
//!
//! A note beside the settings keeps this until then, because the window may be closed in the middle. The pictures that
//! went along lie beside it, for whoever tries again.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use bonekit_core::Scene;
use eframe::egui::{Align2, Color32, Context, Pos2, Rect, Shape, Stroke, Ui, pos2, vec2};
use serde_json::{Value, json};

use crate::acp;
use crate::agent::Changes;
use crate::attach::Picture;
use crate::chat::asked::Being;
use crate::chat::{self, Chat, Message};
use crate::document::{Document, Finished};
use crate::look::{self, BOLD, NEWS, TEXT, Weight};
use crate::text::{Entry, Outline};
use crate::{joints, settings, show};

pub struct First {
    folder: PathBuf,
    pub kind: Being,
    /// What was asked for, to ask for it again.
    message: Message,
    /// The file with the pictures as it was when something was made, for whoever takes that back and tries again.
    went_along: Option<String>,
    /// It began as the picture of the person, which is worth keeping also without the agent.
    traced: bool,
    /// Both files as they began.
    sample: [String; 2],
    /// The agent is at it, and what became of it is not known yet.
    works: bool,
    /// How many messages had gone out when it was last looked at.
    sent: usize,
    /// Something was made, and all of it is shown.
    done: bool,
    /// It stays as it is, although its two files do not fit together. The sample is still not shown for it.
    kept: bool,
    /// The files are no longer the sample, also if nothing of it can be shown.
    written: bool,
    /// The sample was looked at to stand under what does not fit together.
    stood_in: bool,
    /// How the one that is at it is called, because nobody knows it any more when it has died.
    agent: Option<String>,
    /// Why nobody is at it any more, although it is not done.
    ended: Option<String>,
    seen: Option<Seen>,
    sketch: Sketch,
}

/// The drawing alone.
#[derive(Default)]
struct Sketch {
    /// The text of the last one that was begun, and where it comes from.
    of: String,
    inbox: Option<Receiver<Option<Finished>>>,
    /// The last one that could be shown, and which change of the document it was.
    made: Option<(u64, Arc<Finished>)>,
}

/// What is shown of one version of the character.
struct Seen {
    version: u64,
    finished: Arc<Finished>,
    /// Names of the sample, which the lists leave out.
    clips: HashSet<String>,
    bones: HashSet<String>,
    /// Whether any part has been drawn.
    parts: bool,
}

/// What was pressed on the stage.
pub enum Pressed {
    Again,
    /// It stays as the agent has left it.
    Keep,
}

impl First {
    /// The folder of this document has just been made, for an agent that gets this message now.
    pub fn begin(document: &Document, kind: Being, message: Message, traced: bool) -> First {
        let first = First {
            folder: document.path.clone(),
            kind,
            message,
            went_along: None,
            traced,
            sample: [document.text.clone(), document.drawing.clone()],
            works: true,
            sent: 0,
            done: false,
            kept: false,
            written: false,
            stood_in: false,
            agent: None,
            ended: None,
            seen: None,
            sketch: Sketch::default(),
        };
        first.note();
        first.note_pictures();
        first
    }

    /// What was begun in this folder and not finished when the window was closed.
    pub fn of(folder: &Path) -> Option<First> {
        let text = std::fs::read_to_string(note_of(folder)?).ok()?;
        let all: Value = serde_json::from_str(&text).ok()?;
        let word = |name: &str| all[name].as_str().map(String::from);
        (word("folder")? == folder.to_string_lossy()).then_some(())?;
        let kind = word("kind")?;
        let kept = all["kept"] == true;
        Some(First {
            folder: folder.into(),
            kind: Being::ALL.into_iter().find(|b| b.name() == kind)?,
            message: Message {
                text: word("wish")?,
                view: word("view"),
                pictures: vec![],
                film: None,
                asks: None,
            },
            went_along: None,
            traced: all["traced"] == true,
            sample: [word("data")?, word("drawing")?],
            works: false,
            sent: 0,
            done: false,
            kept,
            written: false,
            stood_in: false,
            agent: None,
            ended: (!kept).then(|| "The window was closed before it was done.".into()),
            seen: None,
            sketch: Sketch::default(),
        })
    }

    /// Whether this folder holds nothing but the beginning.
    pub fn is_bare(folder: &Path) -> bool {
        First::of(folder).is_some_and(|f| f.on_disk() == Some(f.sample))
    }

    fn on_disk(&self) -> Option<[String; 2]> {
        let read = |name| std::fs::read_to_string(self.folder.join(name)).ok();
        Some([read("character.toml")?, read("drawing.svg")?])
    }

    fn note(&self) {
        let Some(file) = note_of(&self.folder) else {
            return;
        };
        let all = json!({
            "folder": self.folder.to_string_lossy(),
            "kind": self.kind.name(),
            "wish": self.message.text,
            "view": self.message.view,
            "traced": self.traced,
            "kept": self.kept,
            "data": self.sample[0],
            "drawing": self.sample[1],
        });
        // Without it the sample is seen after the next start, and nothing is lost.
        let _ = file.parent().map(std::fs::create_dir_all);
        let _ = bonekit_core::replace_file(&file, all.to_string().as_bytes());
    }

    /// The files of the person are read once and lie anywhere, so what went along is kept as it was sent.
    fn note_pictures(&self) {
        let Some(file) = pictures_of(&self.folder) else {
            return;
        };
        let _ = std::fs::remove_file(&file);
        if self.message.pictures.is_empty() {
            return;
        }
        let pictures = self.message.pictures.iter();
        let pictures = pictures.map(|p| json!({ "name": p.name, "data": acp::base64(&p.bytes) }));
        let all = json!({ "film": self.message.film, "pictures": pictures.collect::<Vec<_>>() });
        let _ = bonekit_core::replace_file(&file, all.to_string().as_bytes());
    }

    /// The character of the sample, once. After the window was closed no other one is known while the files do not fit
    /// together, and all that is shown until then begins with it.
    pub fn stand_in(&mut self, name: &str) -> Option<Arc<Finished>> {
        let again = std::mem::replace(&mut self.stood_in, true);
        let made = (!again).then(|| Finished::of(name, self.sample.clone()));
        made.flatten().map(Arc::new)
    }

    /// The person wants no more of the agent. What does not fit together yet is shown as before, without the sample.
    pub fn keep(&mut self, document: &Document) {
        if fits(document) {
            return self.finish();
        }
        self.kept = true;
        self.ended = None;
        self.note();
    }

    /// Something was made, or it is good as it is.
    pub fn finish(&mut self) {
        self.done = true;
        self.works = false;
        self.ended = None;
        self.seen = None;
        let along = pictures_of(&self.folder).and_then(|f| std::fs::read_to_string(f).ok());
        self.went_along = along.or(self.went_along.take());
        for file in [note_of(&self.folder), pictures_of(&self.folder)] {
            let _ = file.map(std::fs::remove_file);
        }
    }

    /// Looks what has become of it.
    pub fn follow(&mut self, document: &Document, chat: &Chat) {
        let went = std::mem::replace(&mut self.sent, chat.sent) < chat.sent;
        let Some(finished) = &document.character else {
            return;
        };
        let bare = finished.texts == self.sample;
        self.written = [&document.text, &document.drawing] != self.sample.each_ref();
        if self.done && bare {
            // All of it was taken back.
            self.done = false;
            self.ended = Some("What was made is taken back.".into());
            self.note();
            if let (Some(along), Some(file)) = (&self.went_along, pictures_of(&self.folder)) {
                let _ = bonekit_core::replace_file(&file, along.as_bytes());
            }
        } else if self.done {
            return;
        }
        // A short turn on a slow computer is over before it was seen at work.
        if went {
            self.works = true;
            self.ended = None;
            if std::mem::take(&mut self.kept) {
                self.note();
            }
        }
        if chat.busy() {
            self.works = true;
            self.ended = None;
            self.agent = chat.agent_name().or(self.agent.take());
        } else if self.kept {
            if fits(document) && bare {
                self.kept = false;
                self.ended = Some("What was made is taken back.".into());
                self.note();
            } else if fits(document) {
                self.finish();
            }
        } else if !self.works
            && !bare
            && self.ended.as_deref() == Some("What was made is taken back.")
        {
            self.finish();
        } else if self.works {
            let agent = chat.agent_name().or(self.agent.clone());
            // One that dies at once has not been seen at work.
            let agent = agent.or(chat.agent().map(|a| a.name.clone()));
            let agent = agent.unwrap_or("The agent".into());
            let disk = self.on_disk();
            let texts = [&document.text, &document.drawing];
            let here = disk.as_ref().is_some_and(|d| d.each_ref() == texts);
            let ended = match () {
                () if disk.as_ref() == Some(&self.sample) && chat.failed_last() => {
                    format!("{agent} could not go on. The chat says why.")
                }
                () if disk.as_ref() == Some(&self.sample) => {
                    format!("{agent} has ended before anything was drawn.")
                }
                // The files are still on their way here.
                () if !here => return,
                () if finished.texts.each_ref() == texts => return self.finish(),
                // Until then the mistakes are those of the files before.
                () if !document.current() || document.problems.is_empty() => return,
                // Of what does not fit together the last good version is only the sample, or half of it.
                () => format!("What {agent} has written does not fit together yet."),
            };
            self.works = false;
            self.ended = Some(ended);
        }
    }

    /// Whether some of it is not what the person has asked for, and not shown.
    pub fn hides(&self) -> bool {
        !self.done
    }

    /// What can be shown of the document now, and its number, which is another one for everything else that is shown.
    pub fn now(
        &mut self,
        document: &Document,
        good: &Arc<Finished>,
        ctx: &Context,
    ) -> (u64, Arc<Finished>) {
        // A colour may have been changed in the old drawing before the new one came.
        let halfway = !document.problems.is_empty() && good.texts[0] == self.sample[0];
        let halfway = halfway && ![&good.texts[1], &self.sample[1]].contains(&&document.drawing);
        if !halfway {
            self.sketch = Sketch::default();
        }
        if halfway && let Some((of, sketch)) = self.sketched(document, ctx) {
            let version = u64::MAX - of;
            let names = |bones: bool| match bones {
                true => {
                    let bones = &sketch.character.file.head.bones;
                    bones.iter().map(|b| b.name.clone()).collect()
                }
                false => sketch
                    .character
                    .clips
                    .iter()
                    .map(|c| c.name.clone())
                    .collect(),
            };
            self.seen = Some(Seen {
                version,
                finished: sketch.clone(),
                clips: names(false),
                bones: names(true),
                parts: true,
            });
            return (version, sketch);
        }
        (document.version, self.veil(document.version, good))
    }

    /// The new drawing as it stands in the file. It is made ready beside the window, and the one before stays until then.
    fn sketched(&mut self, document: &Document, ctx: &Context) -> Option<(u64, Arc<Finished>)> {
        if self.sketch.of != document.drawing {
            let (outbox, inbox) = channel();
            let data = still(self.kind, &self.sample, &document.drawing);
            let texts = data.map(|data| [data, document.drawing.clone()]);
            let (name, ctx) = (document.name.clone(), ctx.clone());
            std::thread::spawn(move || {
                let _ = outbox.send(texts.and_then(|t| Finished::of(&name, t)));
                ctx.request_repaint();
            });
            self.sketch.of.clone_from(&document.drawing);
            self.sketch.inbox = Some(inbox);
        }
        let made = self.sketch.inbox.as_ref().and_then(|i| i.try_recv().ok());
        if let Some(made) = made {
            self.sketch.inbox = None;
            if let Some(made) = made {
                self.sketch.made = Some((document.revision, Arc::new(made)));
            }
        }
        self.sketch.made.clone()
    }

    /// The character without what is only the sample.
    fn veil(&mut self, version: u64, finished: &Arc<Finished>) -> Arc<Finished> {
        if let Some(seen) = self.seen.as_ref().filter(|s| s.version == version) {
            return seen.finished.clone();
        }
        let texts = |t: &[String; 2]| -> [String; 2] { t.clone() };
        let (old, new) = (texts(&self.sample), texts(&finished.texts));
        let changes = Changes::between([&old[0], &old[1]], [&new[0], &new[1]]);
        let mut out = finished.again();
        let c = &mut out.character;
        for (skin, names) in c.skins.iter_mut().zip(show::part_names(&finished.bytes)) {
            for (name, [from, count]) in names {
                if !changes.parts.contains_key(&name) {
                    // Triangles without a surface: they keep their place in the file and nobody sees them.
                    let all = &mut skin.mesh.triangles[from..from + count];
                    all.fill(all.first().copied().unwrap_or_default());
                }
            }
        }
        // The pictures of a slash or a flash come one by one, and those of the face together.
        let mut flashes: HashMap<String, bool> = HashMap::new();
        if let Ok(outline) = Outline::read(&new[0]) {
            for (name, effect) in outline.section("effects") {
                let is_new = changes.others().contains(&format!("[effects] {name}"));
                for frame in effect.get("frames").map(Entry::words).unwrap_or_default() {
                    *flashes.entry(frame.into()).or_default() |= is_new;
                }
            }
        }
        for (name, mesh) in &mut c.pictures {
            let shown = *flashes.get(name).unwrap_or(&changes.face);
            if !shown {
                let first = mesh.triangles.first().copied().unwrap_or_default();
                mesh.triangles.fill(first);
            }
        }
        let clips = c.clips.iter().map(|c| c.name.clone());
        let clips = clips.filter(|n| !changes.clips.contains_key(n)).collect();
        // A bone is there with the first part on it, and so are those that it hangs on.
        let known: HashSet<String> = joints::read(&old[0]).into_iter().map(|j| j.bone).collect();
        let bones = &c.file.head.bones;
        let mut there: Vec<bool> = bones
            .iter()
            .map(|b| {
                !known.contains(&b.name)
                    || changes.parts.contains_key(&b.name)
                    || changes.parts.values().any(|own| own.contains(&b.name))
            })
            .collect();
        for i in (0..there.len()).rev() {
            if let Some(up) = c.parents[i].filter(|_| there[i]) {
                there[up] = true;
            }
        }
        let parts = !changes.parts.is_empty() || changes.face || flashes.values().any(|new| *new);
        let bones = bones.iter().zip(&there);
        let bones = bones.filter(|(_, there)| !**there || !parts);
        let bones = bones.map(|(b, _)| b.name.clone()).collect();
        let finished = Arc::new(out);
        self.seen = Some(Seen {
            version,
            finished: finished.clone(),
            clips,
            bones,
            parts,
        });
        finished
    }

    /// Clips and bones that the lists leave out.
    pub fn hidden(&self) -> [HashSet<String>; 2] {
        let seen = self.seen.as_ref();
        seen.map(|s| [s.clips.clone(), s.bones.clone()])
            .unwrap_or_default()
    }

    /// Whether any part of it can be seen.
    pub fn has_parts(&self) -> bool {
        self.seen.as_ref().is_some_and(|s| s.parts)
    }

    /// Whether there is a move, by its name.
    pub fn has_clip(&self, name: &str) -> bool {
        self.seen.as_ref().is_some_and(|s| !s.clips.contains(name))
    }

    /// What was asked for, with everything that went along, and whether some of that cannot be read any more.
    pub fn message(&self, ctx: &Context) -> (Message, bool) {
        let mut message = self.message.clone();
        let file = pictures_of(&self.folder).filter(|f| message.pictures.is_empty() && f.exists());
        let Some(file) = file else {
            return (message, false);
        };
        let text = std::fs::read_to_string(file).unwrap_or_default();
        let all: Value = serde_json::from_str(&text).unwrap_or_default();
        let one = |p: &Value| {
            let bytes = chat::decode(p["data"].as_str()?)?;
            Picture::sent(p["name"].as_str()?, bytes, ctx).map(Arc::new)
        };
        let pictures = all["pictures"].as_array().into_iter().flatten().map(one);
        let pictures: Vec<_> = pictures.collect();
        // The last one is the sheet of the film.
        let sheet = pictures.last().is_some_and(Option::is_some);
        let film = all["film"].as_str().filter(|_| sheet);
        message.film = film.map(String::from);
        let lost = pictures.is_empty() || pictures.iter().any(Option::is_none);
        message.pictures = pictures.into_iter().flatten().collect();
        (message, lost)
    }

    /// In the middle of the empty stage: that it is being made, or why it is not. Above what is there already only the
    /// second. `sheets` are the light sheet as it lies when nobody has moved it, and as it lies now.
    pub fn ui(
        &self,
        ui: &Ui,
        sheets: [Rect; 2],
        chat: &Chat,
        name: &str,
        calm: bool,
    ) -> Option<Pressed> {
        let [sheet, now] = sheets;
        let p = ui.painter();
        let center = Align2::CENTER_CENTER;
        let bare = !self.has_parts();
        let x = sheet.center().x;
        // In the smallest window a figure begins right below the words and the buttons.
        let tight = !bare && sheet.height() < 320.0;
        // Above the ground, with room for the buttons if it needs them.
        let low = sheet.top() + sheet.height() * 0.785;
        let y = match (bare, self.ended.is_some()) {
            (true, false) => low,
            (true, true) => low.min(sheet.top() + sheet.height() * 0.91 - 76.0),
            _ if tight => sheet.top() + 13.0,
            _ => sheet.top() + 30.0,
        };
        let (below, gap) = if tight { (17.0, 4.0) } else { (21.0, 10.0) };
        let (title, says) = match &self.ended {
            Some(why) if bare && !self.written => ("Nothing is drawn yet".to_string(), why.clone()),
            Some(why) => ("It is not finished".to_string(), why.clone()),
            None if !bare => return None,
            None if self.kept => {
                let says = "Its two files do not fit together yet.";
                ("It cannot be shown yet".to_string(), says.to_string())
            }
            None => {
                let agent = chat.doing();
                let says = agent.map(|(name, does)| format!("{name} {does}"));
                (format!("Making {name}"), says.unwrap_or_default())
            }
        };
        if bare {
            let over = self.ended.is_some() || self.kept;
            let seconds = if calm || over {
                None
            } else {
                ui.ctx().request_repaint();
                Some(ui.input(|i| i.time))
            };
            line(p, sheet, seconds, over);
        }
        let ground = p.add(Shape::Noop);
        let large = look::text(p, pos2(x, y), center, &title, BOLD, 14.5, look::INK);
        let small = look::text(
            p,
            pos2(x, y + below),
            center,
            &says,
            TEXT,
            look::SIZE,
            QUIET,
        );
        // The sheet may have been pulled away from under the words, which are dark.
        let under = |r: Rect| {
            if !now.contains_rect(r) {
                p.set(ground, Shape::rect_filled(r, 10.0, look::SHEET));
            }
        };
        let words = large.union(small).expand2(vec2(18.0, 12.0));
        if self.ended.is_none() {
            under(words);
            return None;
        }
        let names = [
            ("Try again", Weight::Solid),
            ("Keep it as it is", Weight::Ghost),
        ];
        let names = &names[..if bare && !self.traced && !self.written {
            1
        } else {
            2
        }];
        let wide = |n: &str| look::button_width(p, n, false);
        let all: f32 = names.iter().map(|n| wide(n.0) + 8.0).sum::<f32>() - 8.0;
        let mut at = pos2(x - all / 2.0, small.bottom() + gap);
        let buttons = Rect::from_min_size(at, vec2(all, look::BUTTON));
        under(words.union(buttons.expand2(vec2(18.0, 12.0))));
        let mut pressed = None;
        for (n, (name, weight)) in names.iter().enumerate() {
            let r = Rect::from_min_size(at, vec2(wide(name), look::BUTTON));
            if look::button(ui, r, None, name, *weight).clicked() {
                pressed = Some(if n == 0 {
                    Pressed::Again
                } else {
                    Pressed::Keep
                });
            }
            at.x = r.right() + 8.0;
        }
        pressed
    }
}

/// A character.toml under which a new drawing stands as it is: each new group is a part, and nothing moves. A lid and an
/// open mouth are left out, because they lie over the rest until it is said when they are seen, and so is what is drawn
/// for one eye and used for both. Agents keep the names of the sample for those. None for what is no figure: a control
/// has parts on each other of which only some are seen at a time.
fn still(kind: Being, sample: &[String; 2], drawing: &str) -> Option<String> {
    if !matches!(kind, Being::Game | Being::Mascot) {
        return None;
    }
    let table: toml::Table = toml::from_str(&sample[0]).ok()?;
    let named =
        |section: &str, name: &str| Some(table.get(section)?.get(name)?.as_str()?.to_string());
    let mut out: Vec<String> = named("face", "mouth_open").into_iter().collect();
    for (_, eye) in table
        .get("eyes")
        .and_then(|e| e.as_table())
        .into_iter()
        .flatten()
    {
        let pieces = ["iris", "pupil", "glint", "lid", "lid_low"];
        out.extend(
            pieces
                .iter()
                .filter_map(|p| Some(eye.get(p)?.as_str()?.to_string())),
        );
    }
    let old = Scene::read(&sample[1], None).ok()?;
    let new = Scene::read(drawing, None).ok()?;
    let [_, changed] = bonekit_core::changes((&sample[1], &old), (drawing, &new));
    let parts = new.kids(0).filter(|i| {
        let mut own = changed.iter();
        new.elements[*i].is_group() && own.any(|c| new.within(*c, *i) || new.within(*i, *c))
    });
    let parts = parts.filter_map(|i| new.elements[i].id.clone());
    let parts: Vec<String> = parts.filter(|id| !out.contains(id)).collect();
    let (is, was) = (new.frame?, old.frame?);
    // On the ground, which most agents leave where it is.
    let own = table.get("character")?.get("origin")?.as_array()?;
    let ground = own.get(1)?.as_integer()? as f64;
    let ground = is.y0 + (ground - was.y0) * is.height() / was.height();
    let at = format!("[{}, {ground}]", is.center().x);
    let line = |id: &String| format!("{id:?} = {{ bone = \"body\" }}\n");
    (!parts.is_empty()).then(|| {
        format!(
            "[character]\nkind = \"mascot\"\norigin = {at}\nshadow = [0, 0]\n[bones]\nroot = [\"\", {at}]\nbody = [\"root\", {at}]\n[parts]\n{}",
            parts.iter().map(line).collect::<String>()
        )
    })
}

/// Words on the light sheet that matter less.
const QUIET: Color32 = Color32::from_rgb(0x5B, 0x60, 0x68);
/// Seconds until the line comes by the same place, and how much of its way it is long.
const ROUND: f64 = 5.2;
const LONG: f64 = 0.42;

/// The line that looks for a beginning: a point that draws, and what it has drawn fades behind it.
fn line(p: &eframe::egui::Painter, sheet: Rect, seconds: Option<f64>, over: bool) {
    let middle = pos2(sheet.center().x, sheet.top() + sheet.height() * 0.53);
    let size = sheet.height() * 0.17;
    let at = |t: f64| -> Pos2 {
        let a = std::f64::consts::TAU * t;
        let x = 1.25 * (a.sin() + 0.22 * (3.0 * a).cos());
        let y = 0.72 * (2.0 * a + 0.6).sin() + 0.3 * (a + 1.0).cos();
        middle + vec2(x as f32, y as f32) * size
    };
    let now = seconds.map_or(0.36, |s| s / ROUND);
    const PIECES: i32 = 64;
    let color = if over {
        QUIET.gamma_multiply(0.45)
    } else {
        NEWS
    };
    let points = (0..=PIECES).map(|n| at(now - LONG * f64::from(n) / f64::from(PIECES)));
    let points: Vec<Pos2> = points.collect();
    for (n, ends) in points.array_windows::<2>().enumerate() {
        let left = 1.0 - n as f32 / PIECES as f32;
        let stroke = Stroke::new(0.8 + 3.6 * left, color.gamma_multiply(left.powf(1.4)));
        p.add(Shape::line_segment(*ends, stroke));
    }
    p.circle_filled(points[0], 6.0, color);
}

/// Whether the character is what these two files say.
fn fits(document: &Document) -> bool {
    let made = document.character.as_ref();
    let texts = [&document.text, &document.drawing];
    document.problems.is_empty() && made.is_some_and(|m| m.texts.each_ref() == texts)
}

/// Where the pictures lie that went along.
fn pictures_of(folder: &Path) -> Option<PathBuf> {
    Some(note_of(folder)?.with_extension("pictures"))
}

/// Where the note of this folder lies.
pub fn note_of(folder: &Path) -> Option<PathBuf> {
    // The same in every version of the program, which that of the standard library is not.
    let name = folder.to_string_lossy();
    let sum = name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |sum, b| {
        (sum ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    Some(
        settings::folder()?
            .join("made")
            .join(format!("{sum:016x}.json")),
    )
}
