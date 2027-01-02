//! What an agent was asked for, while it works and afterwards. Until it is done, the window shows only what the hand draws,
//! and the parts that the agent has are lent to it: the hand cannot change them. Then its answer is joined with everything
//! that was drawn meanwhile, as one step.

use bonekit_core::Scene;

use super::{Document, FILES, Step, colours};

/// While the agent works.
pub(super) struct Request {
    /// Both files as the agent has found them.
    base: [String; 2],
    /// The ids of the parts that it has. None if it was asked for something else than a change of a part.
    lent: Vec<String>,
    /// Those parts and the tags around them, as they stand in the drawing. They have to stay there.
    stands: Vec<String>,
    /// It brings the drawing alive, so it has all of it, and `stands` is the whole text.
    whole: bool,
    /// How many steps there were when it began, if the last one only gave the parts their ids.
    named: Option<usize>,
    /// The person wants it saved, which waits until the files are the window's again.
    save: bool,
}

/// What came of it.
pub struct Answer {
    /// Both texts of the window just before, and with the answer in them.
    pub before: [String; 2],
    pub after: [String; 2],
    /// What the hand has changed too, and what the agent has left out although nobody asked for that.
    pub kept: Vec<String>,
    /// It had all of the drawing.
    pub whole: bool,
    /// Why nothing of it was taken, and the files of the agent.
    pub refused: Option<(String, [String; 2])>,
}

/// Joins two changes of a drawing. One rule in `<style>` can hold the colours of both sides.
pub(super) fn joined(
    base: &str,
    mine: &str,
    theirs: &str,
    join: impl Fn(&str, &str, &str) -> Option<(String, Vec<String>)>,
) -> Option<(String, Vec<String>)> {
    let own = colours::between(base, mine);
    let same_base = colours::set(base, &own).0;
    let with_mine = colours::set(theirs, &own).0;
    join(&same_base, mine, &with_mine)
}

/// "nod" if nobody has that name, else "nod_2". "nod_2" becomes "nod_3".
pub(super) fn free_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let stem = match name.rsplit_once('_') {
        Some((stem, n)) if n.bytes().all(|b| b.is_ascii_digit()) => stem,
        _ => name,
    };
    let mut free = name.to_string();
    let mut number = 1;
    while taken(&free) {
        number += 1;
        free = format!("{stem}_{number}");
    }
    free
}

/// Where a ready-made movement writes what it draws, a line for each name.
const DRAWN: [&str; 4] = ["bones", "parts", "face_parts", "rest"];

/// The name of a heading such as [parts].
fn heading(line: &str) -> Option<&str> {
    let name = line.strip_prefix('[')?.split_once(']')?.0.trim();
    let part = |c: char| c.is_alphanumeric() || "_-.".contains(c);
    (name.starts_with(char::is_alphabetic) && name.chars().all(part)).then_some(name)
}

fn key(line: &str) -> Option<&str> {
    line.split_once(" = ").map(|l| l.0.trim())
}

/// Whether a ready-made movement writes such a line for what it draws.
fn drawn(section: &str, line: &str) -> bool {
    let Some((key, value)) = line.split_once(" = ") else {
        return false;
    };
    match section {
        "bones" => value.starts_with('['),
        "parts" | "face_parts" => value.starts_with('{'),
        "rest" => key.ends_with(".show\"") && value == "0",
        _ => false,
    }
}

/// `theirs` with what `mine` has and `base` does not have, as far as a ready-made movement brings it: clips at the end,
/// and lines for what it draws. A clip whose name both have used gets a number. None if `mine` has changed anything else.
fn with_new_clips(base: &str, mine: &str, theirs: &str) -> Option<String> {
    let mut was = base.lines().filter(|l| !l.trim().is_empty()).peekable();
    let (mut section, mut before) = ("", None);
    // The section, the name in front of it there, and the line.
    let mut new: Vec<(&str, Option<&str>, &str)> = vec![];
    let (mut at, mut clips) = (0, mine.len());
    for line in mine.split_inclusive('\n') {
        let here = at;
        at += line.len();
        let line = line.trim_end();
        if line.is_empty() {
            continue;
        }
        let is_old = was.peek().is_some_and(|w| w.trim_end() == line);
        if is_old {
            was.next();
        }
        if let Some(name) = heading(line) {
            (section, before) = (name, None);
            if !is_old && was.peek().is_none() && name.starts_with("clip.") {
                clips = here;
                break;
            }
            if !is_old && !DRAWN.contains(&name) {
                return None;
            }
            continue;
        }
        if !is_old {
            if !drawn(section, line) {
                return None;
            }
            new.push((section, before, line));
        }
        before = key(line).or(before);
    }
    if was.next().is_some() || clips == mine.len() {
        return None;
    }
    let mut out: Vec<String> = theirs.trim_end().lines().map(String::from).collect();
    for (section, before, line) in new {
        let of = |l: &String| heading(l).map(String::from);
        let from = match out.iter().position(|l| of(l).as_deref() == Some(section)) {
            Some(from) => from,
            None => {
                out.extend([String::new(), format!("[{section}]")]);
                out.len() - 1
            }
        };
        let own = out[from + 1..].iter().take_while(|l| of(l).is_none());
        let own: Vec<&String> = own.collect();
        if let Some(same) = own.iter().find(|l| key(l) == key(line)) {
            // Both have made the same movement. Something else under this name is for a person to decide.
            if same.trim_end() != line {
                return None;
            }
            continue;
        }
        let last = own.iter().rposition(|l| !l.trim().is_empty());
        let after = own
            .iter()
            .position(|l| before.is_some() && key(l) == before);
        let place = after.or(last).map_or(from + 1, |n| from + 2 + n);
        out.insert(place, line.into());
    }
    let end = if theirs.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let gap = &mine[mine[..clips].trim_end().len()..clips];
    Some(with_clips(
        base,
        &format!("{gap}{}", &mine[clips..]),
        &out.join(end),
    ))
}

/// `theirs` with these clips at its end.
fn with_clips(base: &str, new: &str, theirs: &str) -> String {
    let clip = |line: &str| Some(line.strip_prefix("[clip.")?.split_once(']')?.0.to_string());
    let mut taken: Vec<String> = theirs
        .lines()
        .chain(base.lines())
        .filter_map(clip)
        .collect();
    let own: Vec<String> = new.lines().filter_map(clip).collect();
    let mut out = theirs.to_string();
    for line in new.split_inclusive('\n') {
        let Some(name) = clip(line) else {
            out += line;
            continue;
        };
        let known = |n: &str| {
            let n = n.to_string();
            taken.contains(&n) || n != name && own.contains(&n)
        };
        let free = free_name(&name, known);
        let end = line.split_once(']').map_or("", |l| l.1);
        out += &format!("[clip.{free}]{end}");
        taken.push(free);
    }
    out
}

/// The first tag of an element, with its end, or it would be found in one that says more.
fn tag(text: &str) -> &str {
    let mut quote = None;
    let end = text.char_indices().find(|(_, c)| {
        match quote {
            Some(q) if q == *c => quote = None,
            None if ['"', '\''].contains(c) => quote = Some(*c),
            _ => {}
        }
        quote.is_none() && *c == '>'
    });
    &text[..end.map_or(text.len(), |e| e.0 + 1)]
}

impl Document {
    /// Gives ids to these elements of the drawing, by which an agent and this window can speak of them.
    pub fn name_parts(&mut self, which: &[usize]) -> Result<Vec<String>, String> {
        let (new, ids) = bonekit_core::edit::named(&self.drawing, which)?;
        self.end_gesture();
        if new != self.drawing {
            self.draw(new);
            self.named = Some(self.past.len());
        }
        self.end_gesture();
        Ok(ids)
    }

    /// An agent begins to work in the folder, on these parts or on none in particular. Everything is saved by now. From
    /// now on nothing of the disk comes into the window, until `take_answer`.
    pub fn lend(&mut self, parts: Vec<String>) {
        self.says_it_works();
        // What another window has saved a moment ago is not its work.
        self.look_now();
        let mut stands = vec![];
        if let Ok(scene) = self.scene() {
            for id in &parts {
                let one = scene
                    .elements
                    .iter()
                    .position(|e| e.id.as_ref() == Some(id));
                let Some(mut at) = one else { continue };
                stands.push(self.drawing[scene.elements[at].range.clone()].to_string());
                while at != 0 {
                    at = scene.elements[at].up;
                    let around = &self.drawing[scene.elements[at].range.clone()];
                    stands.push(tag(around).to_string());
                }
            }
        }
        self.watched = None;
        self.end_gesture();
        let base = [self.text.clone(), self.drawing.clone()];
        // At once and not with the next idle moment: the agent may write as soon as it has the message.
        for (name, text) in super::before(self.place.number).iter().zip(&base) {
            let file = self.path.join(name);
            // Without it only a crash would show the half work of the agent, and the window has everything.
            let _ = match text.is_empty() {
                true => std::fs::remove_file(file),
                false => bonekit_core::replace_file(&file, text.as_bytes()),
            };
        }
        self.request = Some(Request {
            base,
            lent: parts,
            stands,
            whole: false,
            named: self.named.take(),
            save: false,
        });
    }

    /// The agent makes something of the drawing that moves, so from now on it has all of it, as it is now. What the hand
    /// has drawn since the message is joined with the answer.
    pub fn lend_all(&mut self) {
        self.end_gesture();
        if let Some(request) = &mut self.request {
            request.whole = true;
            request.stands = vec![self.drawing.clone()];
        }
    }

    /// Whether the agent has all of the drawing.
    pub fn is_all_lent(&self) -> bool {
        self.request.as_ref().is_some_and(|r| r.whole)
    }

    /// Whether the agent has begun to make something of the drawing that moves. Then there is a character.toml.
    pub fn comes_alive(&self) -> bool {
        self.is_drawing() && self.is_lent() && self.path.join(FILES[0]).is_file()
    }

    /// Puts what is not saved beside the files, while an agent still has them.
    pub fn keep_beside(&mut self) {
        let files = self.to_put_aside();
        self.aside.write(files);
    }

    /// The bones on which these parts of the drawing hang, with all in them and around them.
    pub fn bones_of(&self, parts: &[String]) -> Vec<String> {
        let built = bonekit_core::compile_text(&self.name, &self.text, &self.drawing);
        let (Ok(built), Ok(scene)) = (built, Scene::read(&self.drawing, None)) else {
            return vec![];
        };
        let find = |id: &str| {
            let mut all = scene.elements.iter();
            all.position(|e| e.id.as_deref() == Some(id) || e.name == id)
        };
        let which: Vec<usize> = parts.iter().filter_map(|id| find(id)).collect();
        let near = |art: &str| {
            let art = find(art);
            art.is_some_and(|a| {
                which
                    .iter()
                    .any(|w| scene.within(a, *w) || scene.within(*w, a))
            })
        };
        let parts = built.parts.into_iter().filter(|p| near(&p.art));
        let mut bones: Vec<String> = parts.flat_map(|p| p.bones).collect();
        bones.sort();
        bones.dedup();
        bones
    }

    /// The drawing of the window with what the agent has written so far. None if nobody could join the two.
    pub fn with_answer(&self, theirs: &str) -> Option<String> {
        let request = self.request.as_ref()?;
        let base = &request.base[1];
        if request.whole && self.drawing == *base {
            return Some(theirs.into());
        }
        let lent: &[String] = if request.whole { &[] } else { &request.lent };
        let join = |a: &str, b: &str, c: &str| bonekit_core::join(a, b, c, lent);
        joined(base, &self.drawing, theirs, join).map(|j| j.0)
    }

    /// Whether an agent works on it, and its answer is still to come.
    pub fn is_lent(&self) -> bool {
        self.request.is_some()
    }

    /// The parts that the agent has.
    pub fn lent(&self) -> &[String] {
        self.request.as_ref().map_or(&[], |r| &r.lent)
    }

    /// Whether the parts that an agent has are in this drawing as they were.
    pub(super) fn spares(&self, drawing: &str) -> bool {
        let mut stands = self.request.iter().flat_map(|r| &r.stands);
        match self.is_all_lent() {
            true => stands.all(|s| s == drawing),
            false => stands.all(|s| drawing.contains(&s[..])),
        }
    }

    /// Whether the person wants it saved while the agent has the files. It is done with the answer.
    pub(super) fn saves_later(&mut self) -> bool {
        let Some(request) = &mut self.request else {
            return false;
        };
        request.save = true;
        self.notice = Some("It is saved as soon as the agent is done".into());
        true
    }

    /// The agent is done, was stopped or is gone. Joins what it has written with what was drawn meanwhile. None if
    /// nobody has asked it for anything.
    pub fn take_answer(&mut self) -> Option<Answer> {
        let Request {
            base,
            mut lent,
            whole,
            named,
            save,
            ..
        } = self.request.take()?;
        if whole {
            // It may cut and group every shape, so none stands in for what the agent has left out.
            lent.clear();
        }
        self.end_gesture();
        self.before = None;
        let read = |i: usize| std::fs::read(self.path.join(FILES[i]));
        let data = match read(0) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
            other => other,
        };
        let files =
            [data, read(1)].map(|bytes| bytes.ok().and_then(|bytes| String::from_utf8(bytes).ok()));
        let theirs = files.clone().map(Option::unwrap_or_default);
        self.agent_knows = Some(theirs.clone());
        let mine = [self.text.clone(), self.drawing.clone()];
        let result = match files.iter().any(Option::is_none) {
            true => Err("its drawing cannot be read".into()),
            false => self.answered(&base, &mine, &theirs, &lent, whole),
        };
        let mut answer = Answer {
            before: mine.clone(),
            after: mine.clone(),
            kept: vec![],
            whole,
            refused: None,
        };
        // What the files are without the changes that nobody has saved.
        let mut disk = base.clone();
        match result {
            Err(why) => answer.refused = Some((why, theirs.clone())),
            Ok((new, on_disk, kept)) => {
                disk = on_disk;
                answer.kept = kept;
                answer.after = new;
            }
        }
        for i in [1, 0] {
            if files[i].as_ref() != Some(&disk[i])
                && let Err(e) = self.write(i, &disk[i])
            {
                // The next save says it again, and the window has everything.
                self.failed = Some(e.clone());
                self.notice = Some(e);
                disk[i].clone_from(&theirs[i]);
            }
        }
        [self.saved, self.saved_drawing] = disk;
        self.seen = self.stamps();
        self.taken = self.seen;
        let named = named.filter(|n| *n == self.past.len() && answer.after != mine);
        let named = named.and_then(|_| self.past.pop());
        self.put(&answer.after, named);
        self.forget_news();
        self.compile();
        if save {
            self.save();
        }
        // First what is not saved, then the files as they were: at every moment one of them has everything.
        let mut aside = self.to_put_aside();
        let before = super::before(self.place.number);
        aside.extend(before.map(|name| (self.path.join(name), None)));
        self.aside.write(aside);
        self.aside.done = self.revision;
        self.aside.waits = None;
        Some(answer)
    }

    /// Both texts with the answer in them, both files with it, and what was kept.
    #[allow(clippy::type_complexity)]
    fn answered(
        &self,
        base: &[String; 2],
        mine: &[String; 2],
        theirs: &[String; 2],
        lent: &[String],
        whole: bool,
    ) -> Result<([String; 2], [String; 2], Vec<String>), String> {
        if theirs == base {
            return Ok((mine.clone(), base.clone(), vec![]));
        }
        // Of files that had a mistake before, nobody can ask more.
        let was_whole = self.whole(base).is_ok();
        let check = |files: &[String; 2]| match self.whole(files) {
            Err(why) if was_whole => Err(why),
            _ => Ok(()),
        };
        let join = |a: &str, b: &str, c: &str| bonekit_core::join(a, b, c, lent);
        let cannot = || {
            let why = Scene::read(&theirs[1], None).err();
            why.map_or("it does not fit to what was there".to_string(), |why| {
                format!("drawing.svg: {why}")
            })
        };
        // What has become a character is taken as the agent has written it, if the hand has drawn nothing meanwhile.
        let join = |mine: &str| match whole && mine == base[1] {
            true => Some((theirs[1].clone(), vec![])),
            false => joined(&base[1], mine, &theirs[1], join),
        };
        let (drawing, mut kept) = join(&mine[1]).ok_or_else(cannot)?;
        let (on_disk, left_out) = join(&base[1]).ok_or_else(cannot)?;
        kept.extend(left_out);
        kept.sort();
        kept.dedup();
        let data = match () {
            () if mine[0] == base[0] => theirs[0].clone(),
            () if theirs[0] == base[0] || theirs[0] == mine[0] => mine[0].clone(),
            () => with_new_clips(&base[0], &mine[0], &theirs[0])
                .ok_or("you and the agent have both changed character.toml")?,
        };
        let disk = [theirs[0].clone(), on_disk];
        check(&disk)?;
        let new = [data, drawing];
        check(&new)?;
        Ok((new, disk, kept))
    }

    /// Whether the drawing can be read, and built if something moves it.
    fn whole(&self, [data, drawing]: &[String; 2]) -> Result<(), String> {
        if data.is_empty() {
            return Scene::read(drawing, None)
                .map(drop)
                .map_err(|why| format!("drawing.svg: {why}"));
        }
        let built = bonekit_core::compile_text(&self.name, data, drawing);
        built.map(drop).map_err(|problems| {
            let first = problems.first();
            first.map_or("it cannot be built".into(), ToString::to_string)
        })
    }

    /// Takes both texts as one step, together with this one before it.
    fn put(&mut self, [data, drawing]: &[String; 2], with: Option<Step>) {
        let steps = self.past.len();
        self.end_gesture();
        self.redraw(drawing.clone());
        if *data != self.text {
            self.change(data.clone());
        }
        let own = self.past.split_off(steps.min(self.past.len()));
        let mut own: Vec<Step> = with.into_iter().chain(own).collect();
        match own.len() {
            0 => {}
            1 => self.past.extend(own.pop()),
            _ => self.past.push(Step::Several(own)),
        }
    }

    /// Both texts as they are now, with only this answer taken out of the drawing, and what the hand has changed too.
    pub fn without(
        &self,
        from: &[String; 2],
        to: &[String; 2],
    ) -> Option<([String; 2], Vec<String>)> {
        let join = |a: &str, b: &str, c: &str| bonekit_core::join(a, b, c, &[]);
        // Nothing was drawn since, so it is again what it was, to the byte.
        let (drawing, kept) = match self.drawing == from[1] {
            true => (to[1].clone(), vec![]),
            false => joined(&from[1], &self.drawing, &to[1], join)?,
        };
        let data = if self.text == from[0] {
            &to[0]
        } else {
            &self.text
        };
        Some(([data.clone(), drawing], kept))
    }

    /// Takes an answer out of the drawing again, or puts it back in: `from` is how both texts were with it, and `to`
    /// without. What was drawn since stays. Gives the names of what the hand has changed too, or None if character.toml
    /// has changed since and somebody has to say whether that may go.
    pub fn turn_back(
        &mut self,
        from: &[String; 2],
        to: &[String; 2],
        sure: bool,
    ) -> Result<Option<Vec<String>>, String> {
        let saved = !self.unsaved();
        let data = match () {
            () if from[0] == to[0] => self.text.clone(),
            () if self.text == from[0] || sure => to[0].clone(),
            () if self.text == to[0] => self.text.clone(),
            () => return Ok(None),
        };
        let without = self.without(from, to);
        let ([_, drawing], kept) =
            without.ok_or("This cannot be taken out of the drawing any more")?;
        let new = [data, drawing];
        if self
            .whole(&[self.text.clone(), self.drawing.clone()])
            .is_ok()
        {
            self.whole(&new)
                .map_err(|why| format!("Without it the character cannot be built: {why}"))?;
        }
        self.before = None;
        self.put(&new, None);
        self.forget_news();
        self.compile();
        if saved {
            self.save();
        }
        Ok(Some(kept))
    }

    /// The editor or the computer went down while an agent worked. Shows the drawing with what was drawn by hand and
    /// without the half work of the agent, which one step back would show. Says whether that was so.
    pub(super) fn after_a_crash(&mut self) -> bool {
        let read = |name: String| std::fs::read_to_string(self.path.join(name)).ok();
        let [data, drawing] = super::before(self.place.number).map(read);
        let Some(drawing) = drawing else { return false };
        let left = super::left_over(self.place.number).map(read);
        let [data_now, drawing_now] = left;
        // Without a file of its own there was no character.toml when the agent began.
        let data = data_now.or(data).unwrap_or_default();
        self.put(&[data, drawing_now.unwrap_or(drawing)], None);
        self.compile();
        let mut aside = self.to_put_aside();
        let before = super::before(self.place.number);
        aside.extend(before.map(|name| (self.path.join(name), None)));
        self.aside.write(aside);
        self.aside.done = self.revision;
        true
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use eframe::egui;

    const LEFT_OVER: [&str; 2] = ["character.unsaved.toml", "drawing.unsaved.svg"];
    const BEFORE: [&str; 2] = ["character.before.toml", "drawing.before.svg"];
    use super::*;

    const DOG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 200 100\">\n  <!-- my dog -->\n  <path id=\"tail\" d=\"M10 10h20v20z\" fill=\"#d98a45\"/>\n  <g id=\"head\">\n    <path id=\"ear\" d=\"M60 10h20v20z\"/>\n    <path d=\"M90 10h20v20z\"/>\n  </g>\n  <circle id=\"ball\" cx=\"150\" cy=\"50\" r=\"9\"/>\n</svg>\n";

    fn folder(name: &str) -> PathBuf {
        let name = format!("bonekit-lent-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = crate::own::remove(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(FILES[1]), DOG).unwrap();
        folder.canonicalize().unwrap()
    }

    /// It once stopped putting work aside as soon as a new drawing had its name.
    #[test]
    fn a_drawing_with_a_new_name_is_kept_safe_too() {
        let (old, mut document) = open("named");
        let new = old.with_file_name(format!("bonekit-lent-new-name-{}", std::process::id()));
        let _ = crate::own::remove(&new);
        document.settle(&new).unwrap();
        document.lend(vec![]);
        assert!(new.join(BEFORE[1]).exists());
        document.take_answer().unwrap();
        document.draw(DOG.replace("150", "151"));
        document.end_gesture();
        document.keep_beside();
        drop(document);
        assert!(!new.join(BEFORE[1]).exists(), "the agent is done");
        assert!(new.join(LEFT_OVER[1]).exists(), "nobody has saved it");
        for folder in [old, new] {
            crate::own::remove(folder).unwrap();
        }
    }

    fn open(name: &str) -> (PathBuf, Document) {
        let folder = folder(name);
        let document = Document::open(&folder, &egui::Context::default());
        (folder, document)
    }

    /// Its files may still be on their way to the disk.
    fn end(document: Document, folder: &Path) {
        drop(document);
        crate::own::remove(folder).unwrap();
    }

    fn lend(document: &mut Document, part: &str) {
        document.lend(vec![part.into()]);
    }

    fn on_disk(folder: &Path) -> String {
        std::fs::read_to_string(folder.join(FILES[1])).unwrap()
    }

    /// The drawing as an agent likes to write it: other spaces, no comment, and another tail.
    fn anew() -> String {
        DOG.replace("\n    ", "")
            .replace("  <!-- my dog -->\n", "")
            .replace("M10 10h20v20z", "M 10,10 h 40 v 40 z")
    }

    #[test]
    fn the_hand_draws_while_the_agent_writes_the_whole_file_anew() {
        let (folder, mut document) = open("anew");
        lend(&mut document, "tail");
        document.draw(DOG.replace("M60 10", "M61 11"));
        document.end_gesture();
        std::fs::write(folder.join(FILES[1]), anew()).unwrap();
        document.looked = Instant::now() - Duration::from_secs(1);
        document.refresh(&egui::Context::default());
        document.look_now();
        // Nothing of it comes into the window before it is done, and no save writes over it.
        assert!(!document.drawing.contains("h 40"));
        document.save();
        assert_eq!(on_disk(&folder), anew());
        let steps = document.past.len();
        let answer = document.take_answer().unwrap();
        assert!(answer.refused.is_none() && answer.kept.is_empty());
        let both = DOG
            .replace("M60 10", "M61 11")
            .replace("M10 10h20v20z", "M 10,10 h 40 v 40 z");
        assert_eq!(document.drawing, both);
        // The save that was asked for meanwhile is done now.
        assert_eq!(on_disk(&folder), both);
        assert!(!document.unsaved() && !document.is_lent());
        // One step back takes all of the answer and nothing else.
        assert_eq!(document.past.len(), steps + 1);
        document.undo();
        assert_eq!(document.drawing, DOG.replace("M60 10", "M61 11"));
        document.keep_changes();
        assert!(!folder.join(BEFORE[1]).exists());
        end(document, &folder);
    }

    /// A ready-made movement comes with one press, also while an agent writes the same file.
    #[test]
    fn a_movement_that_was_added_meanwhile_stays_beside_the_answer() {
        let folder = folder("movement");
        let base = "[character]\nkind = \"mascot\"\norigin = [100, 90]\n\n[bones]\nroot = [\"\", [100, 90]]\nbody = [\"root\", [100, 90]]\n\n[parts]\ntail = { bone = \"body\" }\nhead = { bone = \"body\" }\nball = { bone = \"body\" }\n";
        let clip = |name: &str, to: u8| {
            format!("\n[clip.{name}]\nlength = 1\nbody = [[0, 0], [0.5, {to}], [1, 0]]\n")
        };
        std::fs::write(folder.join(FILES[0]), base).unwrap();
        let mut document = Document::open(&folder, &egui::Context::default());
        document.lend(vec![]);
        let mine = format!("{base}{}{}", clip("wobble", 3), clip("nod", 4));
        document.edit(mine.clone());
        // The agent changes a line and makes a clip that has the same name.
        let agent = base.replace("[100, 90]]\n\n", "[100, 88]]\n\n");
        let agent = format!("{agent}{}", clip("nod", 9));
        std::fs::write(folder.join(FILES[0]), &agent).unwrap();
        let answer = document.take_answer().unwrap();
        assert!(answer.refused.is_none(), "{:?}", answer.refused);
        let both = format!("{agent}{}{}", clip("wobble", 3), clip("nod_2", 4));
        assert_eq!(document.text, both);
        let disk = || std::fs::read_to_string(folder.join(FILES[0])).unwrap();
        // Only what the agent has written is on the disk until somebody saves.
        assert!(disk() == agent && document.unsaved());
        document.save();
        assert_eq!(disk(), both);
        document.undo();
        assert_eq!(document.text, mine);
        // What both have changed in another way is still for a person to decide.
        assert_eq!(
            with_new_clips(base, &base.replace("100", "99"), &agent),
            None
        );
        let more = format!("{}x = 1\n{}", base, clip("nod", 4));
        assert_eq!(with_new_clips(base, &more, &agent), None);
        end(document, &folder);
    }

    /// A laugh is drawn as well, so it changes more than the end of both files.
    #[test]
    fn a_laugh_that_was_added_meanwhile_stays_with_its_mouth() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../characters/_mascot");
        let read = |f: &str| std::fs::read_to_string(root.join(f)).unwrap();
        let base = FILES.map(read);
        let add = |texts: &[String; 2], name: &str| {
            let built = bonekit_core::compile_text("pip", &texts[0], &texts[1]);
            let bytes = built.map_err(|p| p[0].to_string()).unwrap().bytes;
            let c = bonekit_play::Character::read(&bytes).unwrap();
            let both = [&texts[0][..], &texts[1]];
            let body = bonekit_moves::Body::of(&c, both);
            let movement = bonekit_moves::named(name).unwrap();
            bonekit_moves::add(both, &body, movement, Default::default())
                .unwrap()
                .0
        };
        for agents in ["nothing", "laugh", "angry"] {
            let folder = folder(&format!("laugh-{agents}"));
            for (file, text) in FILES.iter().zip(&base) {
                std::fs::write(folder.join(file), text).unwrap();
            }
            let mut document = Document::open(&folder, &egui::Context::default());
            document.lend(vec![]);
            let mine = add(&add(&base, "laugh"), "dizzy");
            document.turn_into(mine.clone());
            // The agent nods in another way, and makes a movement too, or none.
            let mut theirs = base.clone();
            theirs[0] = theirs[0].replacen("length = 1.8", "length = 1.85", 1);
            assert_ne!(theirs[0], base[0]);
            if agents != "nothing" {
                theirs = add(&theirs, agents);
            }
            for (file, text) in FILES.iter().zip(&theirs) {
                std::fs::write(folder.join(file), text).unwrap();
            }
            let answer = document.take_answer().unwrap();
            assert!(answer.refused.is_none(), "{agents}: {:?}", answer.refused);
            let has = |words: &str| document.text.contains(words);
            assert!(
                has("length = 1.85") && has("[clip.dizzy]") && has("\"dizzy_star_a.show\" = 0")
            );
            assert_eq!(has("[clip.laugh_2]"), agents == "laugh");
            assert_eq!(document.drawing.matches("id=\"mouth_laugh\"").count(), 1);
            assert!(document.drawing.contains("id=\"dizzy_star_c\""));
            document.undo();
            assert_eq!([&document.text, &document.drawing], [&mine[0], &mine[1]]);
            end(document, &folder);
        }
    }

    #[test]
    fn what_nobody_has_saved_is_not_on_the_disk_with_the_answer() {
        let (folder, mut document) = open("unsaved");
        lend(&mut document, "tail");
        document.draw(DOG.replace("M60 10", "M61 11"));
        std::fs::write(folder.join(FILES[1]), anew()).unwrap();
        document.take_answer().unwrap();
        assert!(document.unsaved());
        // The disk has the answer, in the words of the person's file and without what waits to be saved.
        let answer = DOG.replace("M10 10h20v20z", "M 10,10 h 40 v 40 z");
        assert_eq!(on_disk(&folder), answer);
        document.keep_changes();
        let left = std::fs::read_to_string(folder.join(LEFT_OVER[1])).unwrap();
        assert_eq!(left, document.drawing);
        end(document, &folder);
    }

    #[test]
    fn a_part_that_the_agent_was_not_given_is_not_lost() {
        let (folder, mut document) = open("others");
        lend(&mut document, "tail");
        document.draw(DOG.replace("M60 10", "M61 11"));
        // It changes the ear, on which the hand works too, and leaves the ball out.
        let theirs = anew()
            .replace("M60 10", "M0 0")
            .replace("<circle id=\"ball\" cx=\"150\" cy=\"50\" r=\"9\"/>", "");
        std::fs::write(folder.join(FILES[1]), theirs).unwrap();
        let answer = document.take_answer().unwrap();
        assert_eq!(answer.kept, ["ball", "ear"]);
        assert!(document.drawing.contains("M61 11") && document.drawing.contains("ball"));
        assert!(document.drawing.contains("h 40"));
        end(document, &folder);
    }

    #[test]
    fn a_broken_answer_changes_nothing() {
        for broken in ["<svg><g", "", "\u{0}", "<html/>"] {
            let (folder, mut document) = open("broken");
            lend(&mut document, "tail");
            let mine = DOG.replace("M60 10", "M61 11");
            document.draw(mine.clone());
            std::fs::write(folder.join(FILES[1]), broken).unwrap();
            let answer = document.take_answer().unwrap();
            let (_, theirs) = answer.refused.unwrap();
            assert_eq!(theirs[1], broken);
            assert_eq!(document.drawing, mine);
            // The file is again what the person has saved last, and what is not saved can still be saved.
            assert_eq!(on_disk(&folder), DOG);
            document.save();
            assert_eq!(on_disk(&folder), mine);
            end(document, &folder);
        }
        // Even the file itself can be gone.
        let (folder, mut document) = open("gone");
        lend(&mut document, "tail");
        std::fs::remove_file(folder.join(FILES[1])).unwrap();
        assert!(document.take_answer().unwrap().refused.is_some());
        assert_eq!(on_disk(&folder), DOG);
        end(document, &folder);
    }

    #[test]
    fn an_agent_that_did_nothing_leaves_everything_as_it_was() {
        let (folder, mut document) = open("nothing");
        let ids = document.name_parts(&[4]).unwrap();
        assert_eq!(ids, ["shape"]);
        document.save();
        document.lend(ids);
        let answer = document.take_answer().unwrap();
        assert_eq!(answer.before, answer.after);
        assert!(!document.unsaved());
        document.undo();
        assert_eq!(document.drawing, DOG);
        end(document, &folder);
    }

    #[test]
    fn the_id_that_a_part_got_for_it_is_no_step_of_its_own() {
        let (folder, mut document) = open("id");
        let ids = document.name_parts(&[4]).unwrap();
        document.save();
        document.lend(ids);
        let theirs = document.drawing.replace("M90 10", "M95 15");
        std::fs::write(folder.join(FILES[1]), theirs).unwrap();
        document.take_answer().unwrap();
        assert!(document.drawing.contains("M95 15"));
        document.undo();
        assert_eq!(document.drawing, DOG);
        document.redo();
        assert!(document.drawing.contains("M95 15"));
        end(document, &folder);
    }

    #[test]
    fn the_hand_cannot_change_what_is_lent() {
        let (folder, mut document) = open("lent");
        document.draw(DOG.replace("M60 10", "M62 12"));
        document.end_gesture();
        document.save();
        lend(&mut document, "ear");
        let now = document.drawing.clone();
        let refuses = |document: &mut Document| {
            assert_eq!(document.drawing, now);
            std::mem::take(&mut document.refused)
        };
        document.draw(now.replace("M62 12", "M0 0"));
        assert!(refuses(&mut document));
        // The group around it cannot be moved as a whole, nor taken away.
        document.draw(now.replace(
            "<g id=\"head\"",
            "<g id=\"head\" transform=\"translate(9)\"",
        ));
        assert!(refuses(&mut document));
        // The step before was about this part, so it cannot be taken back now.
        document.undo();
        assert!(refuses(&mut document));
        // Its neighbour in the group is free.
        document.draw(now.replace("M90 10", "M91 11"));
        assert!(!document.refused && document.drawing.contains("M91 11"));
        document.take_answer();
        document.undo();
        document.undo();
        assert_eq!(document.drawing, DOG);
        end(document, &folder);
    }

    #[test]
    fn an_answer_goes_back_also_after_more_was_drawn() {
        let (folder, mut document) = open("back");
        lend(&mut document, "tail");
        let theirs = anew().replace("</svg>", "<path id=\"tip\" d=\"M1 1h5v5z\"/></svg>");
        std::fs::write(folder.join(FILES[1]), theirs).unwrap();
        let answer = document.take_answer().unwrap();
        document.draw(
            document
                .drawing
                .replace("M60 10", "M61 11")
                .replace("M1 1h5", "M2 2h5"),
        );
        document.end_gesture();
        let more = document.drawing.clone();
        let kept = document.turn_back(&answer.after, &answer.before, false);
        // The hand has gone on with the tip, so that one stays and is named.
        assert_eq!(kept, Ok(Some(vec!["tip".into()])));
        assert!(document.drawing.contains("M10 10h20v20z") && document.drawing.contains("M61 11"));
        assert!(document.drawing.contains("M2 2h5"));
        document.undo();
        assert_eq!(document.drawing, more);
        document.redo();
        let kept = document.turn_back(&answer.before, &answer.after, false);
        assert!(kept.unwrap().is_some() && document.drawing.contains("h 40"));
        end(document, &folder);
    }

    #[test]
    fn a_character_that_an_answer_has_made_goes_with_it() {
        let (folder, mut document) = open("made");
        document.lend(vec![]);
        let data = "[character]\nkind = \"ui\"\nbox = [0, 0, 200, 100]\n[parts]\ntail = { at = [10, 10] }\n[idle]\ntail = 0\n";
        std::fs::write(folder.join(FILES[0]), data).unwrap();
        std::fs::write(folder.join(FILES[1]), anew()).unwrap();
        let answer = document.take_answer().unwrap();
        assert!(answer.refused.is_none(), "{:?}", answer.refused);
        assert!(!document.is_drawing());
        let mut other = document.text.clone();
        other.push_str("ball = 0\n");
        document.edit(other.replace("tail = { at", "tail = {  at"));
        assert_eq!(
            document.turn_back(&answer.after, &answer.before, false),
            Ok(None)
        );
        document.save();
        let sure = document.turn_back(&answer.after, &answer.before, true);
        assert_eq!(sure, Ok(Some(vec![])));
        assert!(document.is_drawing() && !folder.join(FILES[0]).exists());
        assert_eq!(on_disk(&folder), DOG);
        end(document, &folder);
    }

    const LEGS: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 200 100\">\n  <g id=\"dog\"><path id=\"tail\" d=\"M10 10h20v20z\" fill=\"#d98a45\"/><g id=\"head\"><path id=\"ear\" d=\"M60 10h20v20z\"/><path d=\"M90 10h20v20z\"/></g></g>\n  <circle id=\"ball\" cx=\"150\" cy=\"50\" r=\"9\"/>\n</svg>\n";
    const MOVES: &str = "[character]\nkind = \"ui\"\nbox = [0, 0, 200, 100]\n[parts]\ndog = { at = [40, 40] }\n[idle]\ndog = 0\n";

    #[test]
    fn all_of_a_drawing_that_comes_alive_is_locked_and_comes_back_to_the_byte() {
        let (folder, mut document) = open("alive");
        lend(&mut document, "tail");
        assert!(!document.comes_alive());
        // Before the agent has begun with it, the hand goes on.
        let more = DOG.replace("</svg>", "  <path id=\"grass\" d=\"M0 90h200\"/>\n</svg>");
        document.draw(more.clone());
        std::fs::write(folder.join(FILES[0]), MOVES).unwrap();
        assert!(document.comes_alive());
        document.lend_all();
        document.draw(more.replace("M60 10", "M61 11"));
        assert!(std::mem::take(&mut document.refused) && document.drawing == more);
        document.undo();
        assert!(std::mem::take(&mut document.refused) && document.drawing == more);
        std::fs::write(folder.join(FILES[1]), LEGS).unwrap();
        let answer = document.take_answer().unwrap();
        assert!(
            answer.whole && answer.refused.is_none(),
            "{:?}",
            answer.refused
        );
        assert!(document.drawing.contains("id=\"dog\"") && document.drawing.contains("grass"));
        assert!(!document.is_drawing());
        document.save();
        // One more stroke, which stays when the answer goes.
        let line = "  <path id=\"sun\" d=\"M0 0h9v9z\"/>\n</svg>";
        document.draw(document.drawing.replace("</svg>", line));
        document.end_gesture();
        let kept = document.turn_back(&answer.after, &answer.before, false);
        assert_eq!(kept, Ok(Some(vec![])));
        // Only the comment, which the agent has left out, may stand in another line.
        let plain = |s: &str| s.replace("  <!-- my dog -->\n", "");
        assert!(document.drawing.contains("<!-- my dog -->"));
        assert_eq!(
            plain(&document.drawing),
            plain(&more.replace("</svg>", line))
        );
        document.undo();
        document.undo();
        assert!(
            document
                .turn_back(&answer.after, &answer.before, false)
                .unwrap()
                .is_some()
        );
        assert!(document.is_drawing());
        assert_eq!(document.drawing, more);
        document.save();
        assert_eq!(on_disk(&folder), more);
        assert!(!folder.join(FILES[0]).exists());
        end(document, &folder);
    }

    #[test]
    fn a_character_that_cannot_be_built_leaves_only_the_drawing() {
        let (folder, mut document) = open("half");
        document.lend(vec![]);
        document.lend_all();
        std::fs::write(
            folder.join(FILES[0]),
            "[character]\nkind = \"mascot\"\n[parts]\nnose = ",
        )
        .unwrap();
        std::fs::write(folder.join(FILES[1]), LEGS).unwrap();
        assert!(document.take_answer().unwrap().refused.is_some());
        assert!(document.is_drawing() && !folder.join(FILES[0]).exists());
        assert_eq!([&document.drawing, &on_disk(&folder)], [DOG, DOG]);
        end(document, &folder);
    }

    /// A process of its own lends a part, draws, and is killed while an agent has written half of its answer.
    #[test]
    #[allow(clippy::disallowed_types)]
    fn a_crash_in_the_middle_of_a_request_keeps_the_drawing_of_the_hand() {
        const DRAWS: &str = "BONEKIT_TEST_LENT";
        if let Some(folder) = std::env::var_os(DRAWS) {
            let ctx = egui::Context::default();
            let mut document = Document::open(Path::new(&folder), &ctx);
            lend(&mut document, "tail");
            for n in 0..3000 {
                if n > 100 {
                    document.draw(DOG.replace("M60", &format!("M{n}")));
                }
                document.refresh(&ctx);
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        let itself = "document::request::tests::a_crash_in_the_middle_of_a_request_keeps_the_drawing_of_the_hand";
        // Once before the hand has drawn anything, and once after.
        for drawn in [false, true] {
            let folder = folder("crash");
            let mut child = std::process::Command::new(std::env::current_exe().unwrap())
                .args([itself, "--exact", "--nocapture"])
                .env(DRAWS, &folder)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .unwrap();
            let waits = folder.join(if drawn { LEFT_OVER[1] } else { BEFORE[1] });
            let since = Instant::now();
            while !waits.exists() && since.elapsed() < Duration::from_secs(30) {
                std::thread::sleep(Duration::from_millis(20));
            }
            std::fs::write(folder.join(FILES[1]), anew()).unwrap();
            std::fs::write(folder.join(FILES[0]), "[character]\nkind = ").unwrap();
            child.kill().unwrap();
            child.wait().unwrap();
            assert!(folder.join(BEFORE[1]).exists());
            for again in [false, true] {
                let mut document = Document::open(&folder, &egui::Context::default());
                assert!(!document.drawing.contains("h 40"), "{}", document.drawing);
                assert_eq!(document.drawing == DOG, !drawn);
                assert!(document.is_drawing() && document.scene().is_ok());
                assert!(document.unsaved());
                // Another crash right after it takes nothing either.
                document.keep_changes();
                assert!(!folder.join(BEFORE[1]).exists());
                assert!(folder.join(LEFT_OVER[1]).exists(), "{again}");
            }
            let mut document = Document::open(&folder, &egui::Context::default());
            document.save();
            assert!(!folder.join(FILES[0]).exists());
            assert_eq!(on_disk(&folder), document.drawing);
            document.keep_changes();
            assert!(!folder.join(LEFT_OVER[1]).exists());
            end(document, &folder);
        }
    }
}
