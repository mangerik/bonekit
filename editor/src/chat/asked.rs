//! What a message asks for in the drawing, on the canvas or in the chat, and what came of it. Both places show the same
//! state, which stands here.

use std::sync::Arc;
use std::time::Instant;

use bonekit_core::{Lines, Scene};

use super::{Changed, Chat, Item, State};
use crate::changed;
use crate::document::Document;

/// What a message is about.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asks {
    /// The numbers of the parts that it is about. None for something new, or for all of the drawing.
    pub which: Vec<usize>,
    /// Their ids, which they get when it is sent.
    pub parts: Vec<String>,
    /// How a person reads their names.
    pub names: Vec<String>,
    /// The last answer was taken back for it.
    pub again: bool,
}

impl Asks {
    /// Finds the parts again by their ids, for asking once more.
    pub fn again(&self, scene: &Scene) -> Asks {
        let find = |id: &String| {
            scene
                .elements
                .iter()
                .position(|e| e.id.as_ref() == Some(id))
        };
        let found = self.parts.iter().zip(&self.names);
        let found = found.filter_map(|(id, name)| Some((find(id)?, name.clone())));
        let (which, names) = found.unzip();
        Asks {
            which,
            names,
            ..Asks::default()
        }
    }
}

/// What the agent is at.
pub(super) struct Asking {
    pub asks: Asks,
    words: String,
    since: Instant,
}

/// Said and drawn on the card, here and on the canvas.
pub struct Asked {
    pub asks: Asks,
    /// Of the person.
    pub words: String,
    pub came: Came,
    /// What else looks different than before.
    pub others: Vec<String>,
    /// What stayed as the hand has it.
    pub kept: Vec<String>,
    /// The drawing before and after, and the numbers of what looks different in each.
    pub scenes: Option<[Arc<Scene>; 2]>,
    pub changed: [Vec<usize>; 2],
}

pub enum Came {
    Fine,
    /// Nothing that can be seen has changed.
    Same,
    /// Why nothing of it was taken, and the files as the agent left them.
    Refused(String, [String; 2]),
}

/// "tail", or "tail and 2 more".
pub fn few(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [one, two] => format!("{one} and {two}"),
        [one, rest @ ..] => format!("{one} and {} more", rest.len()),
    }
}

impl Asked {
    /// What else there is to say about it, one sentence for each thing.
    pub fn says(&self) -> Vec<String> {
        let mut out = vec![];
        match &self.came {
            Came::Refused(why, _) => out.push(format!(
                "Your drawing is as it was, because the answer cannot be used: {why}"
            )),
            Came::Same => out.push("Nothing that can be seen has changed".into()),
            Came::Fine => {}
        }
        if !self.others.is_empty() {
            out.push(format!("Also changed: {}", few(&self.others)));
        }
        if !self.kept.is_empty() {
            out.push(format!("Stayed as you have it: {}", few(&self.kept)));
        }
        out
    }
}

/// What the agent hears about the parts in hand: where each stands, and that it changes only them.
fn about(document: &mut Document, asks: &Asks) -> Option<String> {
    const LOOK: &str =
        "Look at it with look, and with part if it is small, before you say that you are done.";
    let parts = &asks.parts;
    let again = match asks.again {
        true => {
            " The person has taken your last answer to this back and asks once more: do it in another way."
        }
        false => "",
    };
    let scene = document.scene().ok()?;
    let one = |id: &String| {
        let i = scene
            .elements
            .iter()
            .position(|e| e.id.as_ref() == Some(id))?;
        let e = &scene.elements[i];
        let line = document.drawing[..e.range.start].matches('\n').count() + 1;
        let shapes = scene
            .whole(i)
            .filter(|k| !scene.elements[*k].path.is_empty());
        let mut says = match shapes.count() {
            0 | 1 => format!("\"{id}\", drawing.svg line {line}, one shape"),
            n => format!("\"{id}\", drawing.svg line {line}, a group of {n} shapes"),
        };
        if !e.is_group() {
            says += &format!(", fill {}", e.fill.text);
            if !e.stroke.is_none() {
                says += &format!(", line {} of {}", e.stroke.text, e.width);
            }
        }
        if let Some(r) = e.bounds.map(|b| e.to().transform_rect_bbox(b)) {
            let [x0, x1, y0, y1] = [r.x0, r.x1, r.y0, r.y1].map(f64::round);
            says += &format!(", x {x0} to {x1}, y {y0} to {y1}");
        }
        Some(says)
    };
    let all: Vec<String> = parts.iter().filter_map(one).collect();
    let (which, id) = match all.len() {
        0 => {
            return Some(format!(
                "Nothing is chosen. If this asks for something new, draw it as one new <g> in drawing.svg with an id that says \
                 what it is, where it belongs and in the style of the rest, and change no other shape. The person goes on \
                 drawing meanwhile. {LOOK}{again}"
            ));
        }
        1 => ("this one", "its id"),
        _ => ("these", "their ids"),
    };
    let bones = document.bones_of(parts);
    let bones = match bones.is_empty() {
        true => String::new(),
        false => format!(
            " It moves on the bones {}: keep every joint inside of its shape.",
            bones.join(", ")
        ),
    };
    Some(format!(
        "In hand: {}. Change only {which} and keep {id}. If one becomes several shapes, put them into one <g> with that id, \
         in the same place.{bones} The person is drawing on the others right now. {LOOK}{again}",
        all.join("; ")
    ))
}

impl Chat {
    /// Nothing of the disk comes into the window from now on, and the parts are lent to the agent. Gives what it hears
    /// about them.
    pub(super) fn lend(
        &mut self,
        asks: &Asks,
        words: &str,
        document: &mut Document,
    ) -> Option<String> {
        let line = about(document, asks);
        document.lend(asks.parts.clone());
        self.asking = Some(Asking {
            asks: asks.clone(),
            words: words.trim().into(),
            since: Instant::now(),
        });
        line
    }

    /// What the agent is at in the drawing, with the seconds since it began.
    pub fn asking(&self) -> Option<(&Asks, &str, u64)> {
        let asking = self.asking.as_ref()?;
        let seconds = self.seconds.unwrap_or(asking.since.elapsed().as_secs());
        Some((&asking.asks, &asking.words, seconds))
    }

    /// The last card about the drawing, if nothing was asked since, with its number.
    pub fn answered_last(&self) -> Option<(usize, &Changed, &Asked)> {
        let person = self
            .items
            .iter()
            .rposition(|i| matches!(i, Item::Person(_)));
        let from = person.map_or(0, |p| p + 1);
        let mut all = self.items.iter().enumerate().skip(from);
        all.find_map(|(i, item)| match item {
            Item::Changed(c) => Some((i, c, c.asked.as_ref()?)),
            _ => None,
        })
    }

    /// What was said last after the last message, by the agent or about it.
    pub fn last_words(&self) -> Option<&str> {
        let mut all = self.items.iter().rev();
        all.find_map(|i| match i {
            Item::Agent { text, .. } | Item::Note { text, .. } => Some(Some(&text[..])),
            Item::Person(_) => Some(None),
            _ => None,
        })?
    }

    /// What the last message about the drawing got for an answer if it changed nothing: its number, the words, and
    /// whether something went wrong.
    pub fn only_said(&self) -> Option<(usize, &str, bool)> {
        let at = self
            .items
            .iter()
            .rposition(|i| matches!(i, Item::Person(m) if m.asks.is_some()))?;
        let bad = self.items[at + 1..].iter().find_map(|i| match i {
            Item::Note {
                text, bad: true, ..
            } => Some(&text[..]),
            _ => None,
        });
        match bad {
            Some(why) => Some((at, why, true)),
            None => Some((at, self.last_words()?, false)),
        }
    }

    /// The words of the last message.
    pub fn last_wish(&self) -> Option<&str> {
        self.items.iter().rev().find_map(|i| match i {
            Item::Person(message) => Some(&message.text[..]),
            _ => None,
        })
    }

    /// Takes the answer into the drawing as soon as the agent is done, was stopped or is gone.
    pub fn settle(&mut self, document: &mut Document) {
        if document.is_lent() && !self.busy() {
            self.take_answer(document);
        }
        if self.settled != document.revision {
            self.settled = document.revision;
            self.follow_steps(document);
        }
    }

    fn take_answer(&mut self, document: &mut Document) {
        let asking = self.asking.take();
        let Some((answer, asking)) = document.take_answer().zip(asking) else {
            return;
        };
        let written = answer.before != answer.after;
        if !written && answer.refused.is_none() && asking.asks.parts.is_empty() {
            // It was only a word about the drawing, and the agent has answered it.
            return;
        }
        let read = |files: &[String; 2]| {
            let lines = (!files[0].is_empty()).then(|| Lines::of(&files[0]));
            Scene::read(&files[1], lines.as_ref()).ok().map(Arc::new)
        };
        let scenes = read(&answer.before).zip(read(&answer.after));
        let scenes = scenes.map(|(a, b)| [a, b]);
        let changed = scenes.as_ref().map(|[a, b]| {
            bonekit_core::changes((&answer.before[1], &**a), (&answer.after[1], &**b))
        });
        let changed = changed.unwrap_or_default();
        let mut others: Vec<String> = vec![];
        if let Some([_, scene]) = scenes.as_ref().filter(|_| !asking.asks.parts.is_empty()) {
            let given = |mut at: usize| loop {
                let id = scene.elements[at].id.as_ref();
                if id.is_some_and(|id| asking.asks.parts.contains(id)) {
                    return true;
                }
                if at == 0 {
                    return false;
                }
                at = scene.elements[at].up;
            };
            for i in changed[1].iter().filter(|i| !given(**i)) {
                // A copy looks different because its original does.
                let name = crate::draw::name_of(scene, *i);
                if scene.elements[*i].kind != "use" && !others.contains(&name) {
                    others.push(name);
                }
            }
        }
        let moves = answer.before[0] != answer.after[0];
        let came = match answer.refused {
            Some((why, files)) => Came::Refused(why, files),
            None if changed.iter().all(Vec::is_empty) && !moves => Came::Same,
            None => Came::Fine,
        };
        let mut told = changed::tell(&answer.before, &answer.after);
        if !moves {
            // The pictures say it.
            told.rows.clear();
        }
        // With nothing chosen the card names what the agent has drawn, by the outermost shape of each.
        let mut drawn: Vec<String> = vec![];
        if let Some([old, new]) = scenes.as_ref().filter(|_| asking.asks.parts.is_empty()) {
            for i in &changed[1] {
                let mut top = *i;
                while new.elements[top].up != 0 {
                    top = new.elements[top].up;
                }
                let id = &new.elements[top].id;
                let is_new = id.is_some() && old.elements.iter().all(|e| e.id != *id);
                let name = crate::draw::name_of(new, top);
                if is_new && !drawn.contains(&name) {
                    drawn.push(name);
                }
            }
        }
        let names = few(&asking.asks.names);
        told.title = match (&came, &names[..]) {
            (Came::Refused(..), _) => "Not used".into(),
            (Came::Same, _) => "Nothing has changed".into(),
            (_, _) if moves => told.title,
            (_, "") if !drawn.is_empty() => format!("Drew {}", few(&drawn)),
            (_, "") => "Changed in the drawing".into(),
            (_, names) => format!("Changed {names}"),
        };
        self.left = Some(answer.after.clone());
        let asked = Asked {
            asks: asking.asks,
            words: asking.words,
            came,
            others,
            kept: answer.kept,
            scenes,
            changed,
        };
        told.rows
            .extend(asked.says().into_iter().map(|after| changed::Row {
                name: String::new(),
                before: None,
                after,
                clip: None,
            }));
        self.items.push(Item::Changed(Changed {
            before: answer.before,
            after: answer.after,
            told,
            state: State::Open,
            asked: Some(asked),
        }));
        self.to_end = true;
    }

    /// Undo and its opposite go past an answer too, and then its card says so.
    fn follow_steps(&mut self, document: &Document) {
        let now = [&document.text, &document.drawing];
        let last = self.items.iter_mut().rev().find_map(|i| match i {
            Item::Changed(c) if c.asked.is_some() => Some(c),
            _ => None,
        });
        let Some(c) = last.filter(|c| c.before != c.after) else {
            return;
        };
        c.state = match c.state {
            State::Open | State::Asks if c.before.each_ref() == now => State::Back,
            State::Back if c.after.each_ref() == now => State::Open,
            state => state,
        };
    }

    /// Takes only this answer out of the drawing, or puts it back in. What was drawn since stays.
    pub(super) fn turn(&mut self, item: usize, back: bool, sure: bool, document: &mut Document) {
        let Some(Item::Changed(c)) = self.items.get_mut(item) else {
            return;
        };
        let (from, to) = match back {
            true => (&c.after, &c.before),
            false => (&c.before, &c.after),
        };
        match document.turn_back(from, to, sure) {
            Ok(None) => c.state = State::Asks,
            Ok(Some(kept)) => {
                c.state = if back { State::Back } else { State::Open };
                if !kept.is_empty() {
                    document.notice = Some(format!(
                        "You have changed {} since, so that stayed",
                        few(&kept)
                    ));
                }
            }
            Err(text) => self.fault(text, None),
        }
    }
}
