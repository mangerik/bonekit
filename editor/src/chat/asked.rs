//! What a message asks for in the drawing, on the canvas or in the chat, and what came of it. Both places show the same
//! state, which stands here.

use std::sync::Arc;
use std::time::Instant;

use bonekit_core::{Lines, Scene};
use bonekit_play::Character;

use super::{Changed, Chat, Item, Message, State, moments};
use crate::changed;
use crate::document::Document;
use crate::draw::stand::Stand;
use crate::text::Outline;
use crate::thing;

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
    /// It brings the drawing alive, so all of it is the agent's from the beginning.
    pub whole: bool,
}

/// What a character is, which the agent decides and the person may change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Being {
    Game,
    Mascot,
    Component,
}

impl Being {
    pub const ALL: [Being; 3] = [Being::Game, Being::Mascot, Being::Component];
    /// The same in this order, where there is little room.
    pub const SHORT: [&str; 3] = ["Game character", "Mascot", "UI"];

    pub fn of(c: &Character) -> Being {
        match () {
            () if thing::is_ui(c) => Being::Component,
            () if c.is_mascot() => Being::Mascot,
            () => Being::Game,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Being::Game => "Game character",
            Being::Mascot => "Mascot",
            Being::Component => "UI component",
        }
    }

    fn called(self) -> &'static str {
        match self {
            Being::Game => "a game character",
            Being::Mascot => "a mascot",
            Being::Component => "a UI component",
        }
    }

    /// The sentence for the agent when the person wants it to be this instead.
    fn wish(self) -> &'static str {
        match self {
            Being::Game => {
                "Make a game character of it, one that walks and jumps. Keep the drawing as it is."
            }
            Being::Mascot => {
                "Make a mascot of it, which stands in its place and plays its moves. Keep the drawing as it is."
            }
            Being::Component => {
                "Make a UI component of it, which answers the mouse on a page. Keep the drawing as it is."
            }
        }
    }
}

/// What a drawing has become.
pub struct Made {
    pub being: Being,
    /// The movement that was asked for.
    pub clip: String,
    /// How much of the drawing looks different at rest, and where. None until the window has compared the two.
    pub differs: Option<Differs>,
}

/// How far a drawing that stands is from the one that the person has made.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Differs {
    /// Of all that is drawn, from 0 to 1.
    pub part: f64,
    /// Around what differs, in units of the drawing: left, top, right and bottom.
    pub at: [f64; 4],
}

impl Differs {
    /// Soft edges alone never reach it. In the trial it was a third of this at most.
    pub fn matters(self) -> bool {
        self.part > 0.01
    }
}

pub const DIFFERS: &str = "The drawing itself changed too";

/// The moves that every game character has and that nobody has made or looked at for this one.
fn unseen(c: &Character, own: &[String], looked: &[String]) -> Option<String> {
    if c.is_mascot() {
        return None;
    }
    let all = [
        ("run", &["run"][..]),
        ("jump", &["rise", "top", "fall", "land"]),
        ("crouch", &["crouch"]),
        ("strike", &["attack"]),
        ("get hurt", &["hurt"]),
    ];
    let new = |n: &&str| {
        let is = |all: &[String]| all.iter().any(|o| o == *n);
        c.clip(n).is_some() && !is(own) && !is(looked)
    };
    let all: Vec<&str> = all
        .iter()
        .filter(|(_, clips)| clips.iter().any(new))
        .map(|(can, _)| *can)
        .collect();
    let says = match &all[..] {
        [] => return None,
        [one] => one.to_string(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    };
    Some(format!("It can also {says}. Those are not looked at yet."))
}

/// The movement that was asked for: the one whose name stands in the words, or the one that the agent has looked at
/// most, or the first that it has made.
fn asked_for(c: &Character, words: &str, own: &[String], looked: &[String]) -> String {
    let words = words.to_lowercase();
    let mut words = words.split(|c: char| !c.is_alphanumeric());
    let named = words.find(|w| c.clip(w).is_some());
    let moves = |name: &&String| *name != "idle" && c.clip(name).is_some();
    let count = |name: &String| looked.iter().filter(|l| *l == name).count();
    let mut all: Vec<&String> = own.iter().filter(moves).collect();
    // Of several that were looked at equally often, the first.
    all.reverse();
    let most = all.into_iter().max_by_key(|name| count(name));
    let known = ["walk", "idle"].into_iter().find(|n| c.clip(n).is_some());
    let known = known.map(String::from);
    let found = named.map(String::from).or(most.cloned()).or(known);
    found.unwrap_or_default()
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
    /// Set if the drawing began to move with it.
    pub made: Option<Made>,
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
        let differs = self.made.as_ref().and_then(|m| m.differs);
        if differs.is_some_and(Differs::matters) {
            out.push(DIFFERS.into());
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
    const ALIVE: &str = "If the person asks for movement, or for a character, a mascot or a thing of a page, in whatever \
        words, then it is about all of the drawing: call guide with the topic alive first and follow it.";
    const LOOK: &str =
        "Look at it with look, and with part if it is small, before you say that you are done.";
    const PLAIN: &str = "The person goes on with it by hand: round corners are rx of a <rect>, and a path only where the \
        corners differ, dashes are stroke-dasharray with two lengths, a gradient is a <linearGradient> or <radialGradient> \
        that no other shape uses, opacity stands at the shape or its group. Words are written and changed with the tool text (bonekit text), never \
        drawn letter by letter, so that the person can type them again.";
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
            let alive = match document.is_drawing() {
                true => format!(" {ALIVE}"),
                false => String::new(),
            };
            return Some(format!(
                "Nothing is chosen.{alive} If this asks for something new, draw it as one new <g> in drawing.svg with an id that says \
                 what it is, where it belongs and in the style of the rest, and change no other shape. The person goes on \
                 drawing meanwhile. {PLAIN} {LOOK}{again}"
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
    let alive = match document.is_drawing() {
        true => format!(" {ALIVE} If not:"),
        false => String::new(),
    };
    Some(format!(
        "In hand: {}.{alive} Change only {which} and keep {id}. If one becomes several shapes, put them into one <g> with that id, \
         in the same place.{bones} The person is drawing on the others right now. {PLAIN} {LOOK}{again}",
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
        if asks.whole {
            document.lend_all();
        }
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
            Item::Changed(c) => Some((i, &**c, c.asked.as_ref()?)),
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
        if document.is_drawing()
            && document.is_lent()
            && !document.is_all_lent()
            && (document.comes_alive() || self.reads_alive())
        {
            document.lend_all();
            if let Some(asking) = &mut self.asking {
                asking.asks = Asks {
                    whole: true,
                    ..Asks::default()
                };
            }
        }
        self.judge(document);
        if document.is_watched() && !self.busy() {
            let ended = document.watch_ends();
            self.keep_apart(ended.before, document);
            self.take_over();
            self.names_others();
            if !ended.gone.is_empty() {
                self.note(format!(
                    "What you had saved before this message is gone: {}. Undo brings it back.",
                    few(&ended.gone)
                ));
            }
        }
        self.takes_found();
        self.sees_mends(document);
        if let Some(names) = document.told.take() {
            self.note(format!(
                "The agent wrote over what you had saved, and it is back: {names}"
            ));
        }
        if document.is_lent() && !self.busy() {
            self.take_answer(document);
        }
        if self.settled != document.revision {
            self.settled = document.revision;
            self.follow_steps(document);
        }
    }

    /// The card of a message tells and takes back only what the agent has done, and not what the person has saved
    /// meanwhile, which is in `before`.
    fn keep_apart(&mut self, before: Option<[String; 2]>, document: &Document) {
        let new = self.items.iter_mut().enumerate().rev();
        let mut new = new.take_while(|(_, i)| !matches!(i, Item::Person(_)));
        let card = new.find_map(|(at, i)| match i {
            Item::Changed(c) if c.asked.is_none() => Some((at, c)),
            _ => None,
        });
        let Some((at, c)) = card else { return };
        let Some(before) = before else {
            c.mixed = true;
            return;
        };
        if before == c.before {
            return;
        }
        let after = document.on_disk().map(String::clone);
        self.left = Some(after.clone());
        self.brought = changed::new_move(&before, &after);
        if before == after {
            self.items.remove(at);
            return;
        }
        c.told = changed::tell(&before, &after);
        c.broken = super::ends::broken(&after);
        // What the person has saved may not be in it.
        c.worked = None;
        (c.before, c.after) = (before, after);
    }

    /// The steps since the last message.
    fn steps(&self) -> impl Iterator<Item = &super::Step> {
        let new = self.items.iter().rev();
        let new = new.take_while(|i| !matches!(i, Item::Person(_)));
        new.filter_map(|i| match i {
            Item::Step(step) => Some(step),
            _ => None,
        })
    }

    /// Whether the agent has asked how a drawing comes alive. It says so in every language that a person may write in.
    fn reads_alive(&self) -> bool {
        self.steps().any(|s| {
            s.tool.own() == Some("guide") && s.tool.input.get("topic").is_some_and(|t| t == "alive")
        })
    }

    /// Asks the agent to make something else of it.
    pub fn become_another(
        &mut self,
        being: Being,
        document: &mut Document,
        ctx: &eframe::egui::Context,
    ) {
        let message = Message {
            text: being.wish().into(),
            view: None,
            pictures: vec![],
            film: None,
            asks: None,
        };
        self.send(message, document, ctx);
        self.to_end = true;
    }

    /// The card of the drawing that has begun to move and is still to be kept or taken back.
    pub fn made_last(&self) -> Option<(usize, &Changed, &Made)> {
        let (i, c, asked) = self.answered_last()?;
        Some((i, c, asked.made.as_ref()?))
    }

    /// What the window has found when it compared the drawing with the one before.
    pub fn compared(&mut self, item: usize, differs: Differs) {
        if let Some(Item::Changed(c)) = self.items.get_mut(item)
            && let Some(made) = c.asked.as_mut().and_then(|a| a.made.as_mut())
        {
            made.differs = Some(differs);
            if differs.matters() {
                c.told.rows.push(changed::said(DIFFERS));
            }
        }
    }

    /// What has become of a drawing, and how the card tells it.
    fn made(
        &self,
        document: &Document,
        files: &[String; 2],
        words: &str,
    ) -> Option<(Made, changed::Told)> {
        let built = bonekit_core::compile_text(&document.name, &files[0], &files[1]).ok()?;
        let c = Character::read(&built.bytes).ok()?;
        let own = Outline::read(&files[0]).ok()?.clips();
        let own: Vec<String> = own
            .iter()
            .map(|n| n.trim_start_matches("clip.").into())
            .collect();
        // A sheet of everything has one small picture of each move, which is no look at how it moves.
        let looked = |s: &super::Step| {
            let all: Vec<String> = moments(&s.tool).into_iter().map(|m| m.0).collect();
            let count = |name: &String| all.iter().filter(|n| *n == name).count();
            all.iter()
                .filter(|n| count(n) > 2)
                .cloned()
                .collect::<Vec<_>>()
        };
        let looked: Vec<String> = self.steps().flat_map(looked).collect();
        let being = Being::of(&c);
        let made = Made {
            being,
            clip: asked_for(&c, words, &own, &looked),
            differs: None,
        };
        let mut told = changed::made(&document.name, files, true);
        told.title = match self.broken {
            true => format!("{} is not finished", document.name),
            false => format!("{} is {} now", document.name, being.called()),
        };
        if self.broken {
            told.rows.insert(
                0,
                changed::said(
                    "It was stopped before it was done. Keep what is there, or take it back",
                ),
            );
        }
        // Drawn after the message, or forgotten.
        let left_out = Scene::read(&files[1], None).ok().map(|scene| {
            let all = Stand::of(&c, &files[0], built.origin).left_out(&scene);
            let names = all.iter().map(|i| crate::draw::name_of(&scene, *i));
            names.collect::<Vec<_>>()
        });
        if let Some(names) = left_out.filter(|n| !n.is_empty()) {
            let (lies, seen, it) = match names.len() {
                1 => ("lies", "it is", "it"),
                _ => ("lie", "they are", "them"),
            };
            told.rows.push(changed::said(&format!(
                "{} {lies} in no part yet, so {seen} seen only in Draw. Ask for {it} too",
                few(&names)
            )));
        }
        told.rows
            .extend(unseen(&c, &own, &looked).map(|s| changed::said(&s)));
        Some((made, told))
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
        let made = answer.before[0].is_empty() && !answer.after[0].is_empty();
        let made = made.then(|| self.made(document, &answer.after, &asking.words));
        let (made, news) = made.flatten().unzip();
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
        if let Some(news) = news {
            told = news;
        }
        self.became = made.as_ref().map(|m| m.clip.clone());
        self.left = Some(answer.after.clone());
        let asked = Asked {
            asks: asking.asks,
            words: asking.words,
            came,
            others,
            kept: answer.kept,
            scenes,
            changed,
            made,
        };
        told.rows
            .extend(asked.says().iter().map(|s| changed::said(s)));
        if asked.made.is_none() {
            self.brought = changed::new_move(&answer.before, &answer.after);
        }
        self.items.push(Item::Changed(Box::new(Changed {
            before: answer.before,
            after: answer.after,
            told,
            state: State::Open,
            mixed: false,
            broken: None,
            worked: None,
            mended: false,
            also: None,
            asked: Some(asked),
        })));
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
                let made = c.asked.as_ref().and_then(|a| a.made.as_ref());
                self.became = made.filter(|_| !back).map(|m| m.clip.clone());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_movement_that_was_asked_for() {
        let read = |name: &str| std::fs::read_to_string(format!("tests/alive/{name}")).unwrap();
        let build = |name: &str| {
            let files = [
                read(&format!("{name}.toml")),
                read(&format!("{name}-moves.svg")),
            ];
            let built = bonekit_core::compile_text(name, &files[0], &files[1]).unwrap();
            Character::read(&built.bytes).unwrap()
        };
        let [dog, button] = ["dog", "button"].map(build);
        let all = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        let own = all(&["walk", "idle"]);
        assert_eq!(asked_for(&dog, "Make it RUN, please", &own, &[]), "run");
        // In a language that no clip is named in: what the agent has looked at, else what it has made.
        let looked = all(&["idle", "run", "run", "walk"]);
        let own_run = all(&["run", "walk"]);
        assert_eq!(asked_for(&dog, "bikin dia lari", &own_run, &looked), "run");
        assert_eq!(asked_for(&dog, "bikin dia jalan", &own, &[]), "walk");
        assert_eq!(asked_for(&dog, "gerakkan", &[], &[]), "walk");
        assert_eq!(
            asked_for(&button, "gerakkan", &all(&["idle", "ring"]), &[]),
            "ring"
        );
        let says = unseen(&dog, &own, &all(&["run"])).unwrap();
        assert!(says.starts_with("It can also jump, crouch"), "{says}");
        assert_eq!(unseen(&button, &[], &[]), None);
    }
}
