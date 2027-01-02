//! How a message ends. Before it counts as done the editor looks at what the agent has left: files that do not build are
//! named to the agent once, which mends them in the same run. What is left unfinished all the same is never shown as a
//! result.

use std::time::{Duration, Instant};

use serde_json::json;

use super::{Asked, Changed, Chat, Item, Message, Phase, State, changed};
use crate::document::Document;

/// Files that do not build are looked at once more after this. Somebody may be writing them in this very moment.
const ONCE_MORE: Duration = Duration::from_millis(300);

/// How every word begins that the editor itself says to the agent. Nobody reads it in an earlier conversation.
pub(super) const FROM_HERE: &str = "[From the Bonekit editor, not from the person: ";

/// What is looked at between the last word of the agent and the end.
#[derive(Default)]
pub(super) struct Judging {
    /// The agent is done, and nobody has looked yet.
    waits: bool,
    /// The files did not build then.
    half: Option<Instant>,
    /// The agent was told what is wrong. That is said once.
    told: bool,
    /// It was told that other clips have changed. That is said once too.
    pub(super) told_others: bool,
    pub(super) looks: Option<super::others::Looks>,
    /// The editor has asked something, and the next words of the agent are the answer.
    pub(super) apart: bool,
}

impl Judging {
    pub(super) fn waits(&self) -> bool {
        self.waits
    }
}

/// Why a character cannot be built from these files, in one line. Just a drawing has nothing to build.
pub(super) fn broken(files: &[String; 2]) -> Option<String> {
    if files[0].trim().is_empty() {
        return None;
    }
    let problems = bonekit_core::compile_text("it", &files[0], &files[1]).err()?;
    Some(problems.first()?.to_string())
}

fn mend(problem: &str) -> String {
    format!(
        "{FROM_HERE}the files do not build now: {problem}. Mend that with one small edit and do not write a whole file \
         again. Call check, and say in one short sentence, in the language of the person, what is done.]"
    )
}

impl Chat {
    /// The agent says that it is done. Gives whether the end has to wait until somebody has looked.
    pub(super) fn holds_the_end(&mut self) -> bool {
        // An answer in the drawing is looked at where it is taken in.
        if self.asking.is_some() {
            return false;
        }
        self.judging.waits = true;
        true
    }

    /// Looks at what the agent has left, tells it once what is wrong, and ends the message otherwise.
    pub(super) fn judge(&mut self, document: &mut Document) {
        let early = |at: Instant| at.elapsed() < ONCE_MORE;
        if !self.judging.waits || self.judging.half.is_some_and(early) {
            return;
        }
        // Somebody looks at the other clips already. To build the character takes too long for every frame.
        if self.judging.looks.is_some() {
            if !self.looks_at_others(document) {
                self.judged();
            }
            return;
        }
        document.look_now();
        let files = document.on_disk().map(String::clone);
        let (stuck, problem) = (self.run_is_stuck(), broken(&files));
        if problem.is_some() && self.judging.half.is_none() {
            self.judging.half = Some(Instant::now());
            return;
        }
        self.judging.half = None;
        let works = self.talk.as_mut().filter(|t| t.phase == Phase::Works);
        if let Some(talk) = works.filter(|t| t.before != files && !stuck && !self.judging.told)
            && let Some(problem) = &problem
        {
            (self.judging.told, self.judging.waits) = (true, false);
            self.judging.apart = true;
            let words = json!([{ "type": "text", "text": mend(problem) }]);
            let params = json!({ "sessionId": talk.session, "prompt": words });
            talk.call(Asked::Prompt, "session/prompt", params);
            return self.note(
                "The character cannot be built like this yet, so the agent was asked to mend it.",
            );
        }
        if problem.is_some() || !self.looks_at_others(document) {
            self.judged();
        }
    }

    /// Whether somebody has mended by now what an agent has left unfinished. Looks only when the files are others.
    pub(super) fn sees_mends(&mut self, document: &Document) {
        let open = |i: &Item| matches!(i, Item::Changed(c) if c.broken.is_some() && c.state == State::Open);
        let here = document.on_disk();
        if self.busy() || self.seen_files.each_ref() == here || !self.items.iter().any(open) {
            return;
        }
        self.seen_files = here.map(String::clone);
        let mended = broken(&self.seen_files).is_none();
        let cards = self.items.iter_mut().rev().filter_map(|i| match i {
            Item::Changed(c) if c.broken.is_some() => Some(c),
            _ => None,
        });
        // What breaks after a later message is not the work of this one.
        for (i, c) in cards.enumerate() {
            c.mended = mended || i > 0 && c.mended;
        }
    }

    /// Everything was looked at.
    fn judged(&mut self) {
        self.judging.waits = false;
        if self.run_is_stuck() || !self.tells_of_others() {
            self.ends(None);
        }
    }

    /// The card of a message that goes on with what was left unfinished tells and takes back both.
    pub(super) fn take_over(&mut self) {
        let card = |i: &Item| matches!(i, Item::Changed(c) if c.asked.is_none());
        let person = |i: &Item| matches!(i, Item::Person(_));
        let Some(here) = self.items.iter().rposition(person) else {
            return;
        };
        let new = self.items[here..].iter().position(card).map(|n| here + n);
        let old = self.items[..here].iter().rposition(card);
        let Some((old, new)) = old.zip(new) else {
            return;
        };
        let (left, right) = self.items.split_at_mut(new);
        let (Item::Changed(was), Item::Changed(now)) = (&left[old], &mut right[0]) else {
            return;
        };
        let goes_on = was.is_unfinished() && was.state == State::Open && was.after == now.before;
        if !goes_on || now.mixed {
            return;
        }
        now.before.clone_from(&was.before);
        now.worked = now.worked.take().or_else(|| was.worked.clone());
        now.told = changed::tell(&now.before, &now.after);
        let nothing = now.before == now.after;
        self.brought = changed::new_move(&now.before, &now.after);
        if nothing {
            self.items.remove(new);
        }
        self.items.remove(old);
    }

    /// Goes back to the last files of this message that build. The card is about those then.
    pub fn use_what_worked(&mut self, item: usize, document: &mut Document) {
        let Some(Item::Changed(c)) = self.items.get_mut(item) else {
            return;
        };
        document.look_now();
        let Some(files) = c.what_worked(document).cloned() else {
            return;
        };
        if let Err(text) = document.restore(&files) {
            return self.fault(text, None);
        }
        (c.broken, c.worked) = (None, None);
        c.told = changed::tell(&c.before, &files);
        c.after.clone_from(&files);
        self.brought = changed::new_move(&c.before, &files);
        self.left = Some(files);
    }

    /// Lets the agent go on where it was cut off.
    pub fn let_it_finish(
        &mut self,
        item: usize,
        document: &mut Document,
        ctx: &eframe::egui::Context,
    ) {
        let Some(Item::Changed(c)) = self.items.get(item) else {
            return;
        };
        let now = document.on_disk().map(String::clone);
        let text = match broken(&now).or(c.broken.clone()) {
            Some(problem) => {
                format!("Finish what you have begun. It cannot be built yet: {problem}")
            }
            None => "Finish what you have begun.".into(),
        };
        let message = Message {
            text,
            view: None,
            pictures: vec![],
            film: None,
            asks: None,
        };
        // It is about the same clips, whatever the mistake names.
        let later = |i: &Item| matches!(i, Item::Person(_));
        let meant = match self.items[item..].iter().any(later) {
            true => vec![],
            false => self.meant.clone(),
        };
        if self.busy() {
            return;
        }
        self.send(message, document, ctx);
        if self.busy() {
            self.meant = meant;
        }
        self.to_end = true;
    }
}

impl Changed {
    /// Whether this is no result, because nothing can be built from it. Not any more once somebody has mended the files.
    pub fn is_unfinished(&self) -> bool {
        self.broken.is_some() && !self.mended
    }

    /// The last files that build, as long as nobody has changed anything since the agent was done.
    pub fn what_worked(&self, document: &Document) -> Option<&[String; 2]> {
        let as_left = document.on_disk() == self.after.each_ref() && !document.unsaved();
        let worked = self.worked.as_ref().filter(|_| as_left && !self.mixed);
        worked.filter(|_| self.is_unfinished() && self.state == State::Open)
    }
}
