//! A wish for one clip stays in that clip. When a clip was named, the others are held against what they were: the agent
//! hears once that they look different, and after that the person does, with one press that keeps only what was meant.

use std::sync::mpsc::{Receiver, TryRecvError, channel};

use bonekit_play::Character;
use eframe::egui;
use serde_json::json;

use super::ends::FROM_HERE;
use super::{Asked, Chat, Item, Message, Phase, State, asked::few, changed, read_files};
use crate::document::{Document, only};
use crate::text::{NAMED, Outline};

/// What an agent answers when the whole character was meant. Nobody reads it.
const EVERYWHERE: &str = "EVERYWHERE";

/// Clips and states whose names mean something else in most sentences. They count only in view.
const USUAL: [&str; 18] = [
    "rise", "top", "fall", "land", "on", "off", "look", "turn", "take", "open", "close", "press",
    "done", "test", "copy", "send", "play", "show",
];

/// The other clips that a message has changed.
pub struct Also {
    pub names: Vec<String>,
    pub meant: Vec<String>,
    /// The files with only what was meant, if that can be told apart without the agent.
    pub only: Option<[String; 2]>,
}

/// What was looked at, and what came of it.
pub(super) struct Found {
    before: [String; 2],
    after: [String; 2],
    also: Option<Also>,
}

pub(super) type Looks = Receiver<Found>;

/// Whether this is the word that is meant for the editor, or the beginning of it.
pub fn is_for_the_editor(text: &str) -> bool {
    let text = text.trim().trim_end_matches('.');
    text.len() > 2 && EVERYWHERE.starts_with(text)
}

/// The clips and states that a wish is about: those that it names, or else the one in view. None of them if idle is one,
/// because every other clip begins with how that one stands.
pub(super) fn meant(message: &Message, data: &str) -> Vec<String> {
    let Ok(outline) = Outline::read(data) else {
        return vec![];
    };
    let all = outline.clips().into_iter().map(|c| {
        let own = NAMED
            .iter()
            .find_map(|n| c.strip_prefix(n)?.strip_prefix('.'));
        own.unwrap_or(&c).to_string()
    });
    let words = |text: &str| -> String {
        let words = text
            .to_lowercase()
            .replace(|c: char| !c.is_alphanumeric(), " ");
        let words: Vec<&str> = words.split_whitespace().collect();
        format!(" {} ", words.join(" "))
    };
    let mut wish = words(&message.text);
    let all: Vec<String> = all.collect();
    let mut named: Vec<String> = all.clone();
    named.retain(|n| !USUAL.contains(&&n[..]) && wish.contains(&words(n)));
    // Whoever writes of `attack_air` has not named `attack`.
    named.sort_by_key(|n| std::cmp::Reverse(words(n).len()));
    named.retain(|n| {
        let (name, is_there) = (words(n), wish.contains(&words(n)));
        while wish.contains(&name) {
            wish = wish.replace(&name, " . ");
        }
        is_there
    });
    if named.is_empty() {
        let view = message.view.as_deref().unwrap_or_default();
        let seen = |n: &&String| {
            only::sections(std::slice::from_ref(n)).any(|s| view.contains(&format!("[{s}]")))
        };
        named = all.iter().filter(seen).take(1).cloned().collect();
    }
    if named.iter().any(|n| n == "idle") {
        return vec![];
    }
    named
}

fn read(files: &[String; 2]) -> Option<Character> {
    let built = bonekit_core::compile_text("it", &files[0], &files[1]).ok()?;
    Character::read(&built.bytes).ok()
}

fn look(before: &[String; 2], after: &[String; 2], meant: &[String]) -> Option<Also> {
    let (was, is) = (read(before)?, read(after)?);
    let names = bonekit_hints::others(&was, &is, meant);
    if names.is_empty() {
        return None;
    }
    let only = only::only(before, after, meant).filter(|files| {
        let Some(new) = read(files) else { return false };
        let kept = |n: &String| bonekit_hints::differs(&is, &new, n) != Some(true);
        bonekit_hints::others(&was, &new, meant).is_empty() && meant.iter().all(kept)
    });
    Some(Also {
        names,
        meant: meant.into(),
        only,
    })
}

/// Looks at both beside the window, because a large character takes some seconds.
pub(super) fn begin(
    before: [String; 2],
    after: [String; 2],
    meant: Vec<String>,
    ctx: Option<egui::Context>,
) -> Looks {
    let (say, hears) = channel();
    std::thread::spawn(move || {
        let also = look(&before, &after, &meant);
        let _ = say.send(Found {
            before,
            after,
            also,
        });
        if let Some(ctx) = ctx {
            ctx.request_repaint();
        }
    });
    hears
}

fn put_back(also: &Also) -> String {
    let (names, meant) = (also.names.join(", "), also.meant.join(", "));
    format!(
        "{FROM_HERE}these clips look different now too: {names}. The wish seems to be about {meant}. If the person wants the whole \
         character changed, change nothing more and answer only with the word {EVERYWHERE}. Otherwise mend it now, so that they \
         look as before and {meant} keeps what is new: put back what you changed in the drawing, [rest] and other clips. Another \
         colour in one clip is made with the tool recolor. A new part that only {meant} shows needs \"name.opacity\" = 0 in \
         [rest]. Then call check, and say in one short sentence, in the language of the person, what is done.]"
    )
}

impl Chat {
    /// Holds the other clips against what they were. Gives whether somebody still looks.
    pub(super) fn looks_at_others(&mut self, document: &Document) -> bool {
        let said = self.items.iter().rev().find_map(|i| match i {
            Item::Agent { text, .. } => Some(text.trim().trim_end_matches('.') == EVERYWHERE),
            _ => None,
        });
        if self.judging.told_others && said == Some(true) {
            (self.meant, self.found_others) = (vec![], None);
            return false;
        }
        if self.judging.looks.is_none() {
            let after = document.on_disk().map(String::clone);
            let before = document.before_agent().filter(|b| *b != after);
            let Some(before) = before.filter(|_| !self.meant.is_empty()) else {
                return false;
            };
            let looks = begin(before, after, self.meant.clone(), self.ctx.clone());
            self.judging.looks = Some(looks);
        }
        match self.judging.looks.as_ref().map(Receiver::try_recv) {
            Some(Err(TryRecvError::Empty)) => return true,
            Some(Ok(found)) => self.found_others = Some(found),
            _ => {}
        }
        self.judging.looks = None;
        false
    }

    /// Tells the agent once that other clips have changed. Gives whether it was told.
    pub(super) fn tells_of_others(&mut self) -> bool {
        let found = self.found_others.as_ref().and_then(|f| f.also.as_ref());
        let works = self.talk.as_mut().filter(|t| t.phase == Phase::Works);
        let (Some(also), Some(talk), false) = (found, works, self.judging.told_others) else {
            return false;
        };
        (self.judging.told_others, self.judging.apart) = (true, true);
        let words = json!([{ "type": "text", "text": put_back(also) }]);
        let params = json!({ "sessionId": talk.session, "prompt": words });
        talk.call(Asked::Prompt, "session/prompt", params);
        true
    }

    /// The message is over, and its card says which other clips it has changed, whatever has ended it.
    pub(super) fn names_others(&mut self) {
        // A message that has changed nothing has no card, and the one before belongs to another wish.
        let new = self.items.iter().rev();
        let mut new = new.take_while(|i| !matches!(i, Item::Person(_)));
        let card = new.find_map(|i| match i {
            Item::Changed(c) if c.asked.is_none() => Some(c),
            _ => None,
        });
        let Some(c) = card.filter(|c| c.broken.is_none() && !c.mixed) else {
            return;
        };
        let files = (&c.before, &c.after);
        let same = |f: &Found| files == (&f.before, &f.after);
        if self.meant.is_empty() || self.found_others.as_ref().is_some_and(same) {
            return;
        }
        let meant = self.meant.clone();
        let looks = begin(c.before.clone(), c.after.clone(), meant, self.ctx.clone());
        self.looks_after.push(looks);
    }

    /// Puts what was found on the card that it is about.
    pub(super) fn takes_found(&mut self) {
        let busy = self.busy();
        let items = &mut self.items;
        let mut put = |found: &mut Found| {
            for item in items.iter_mut().rev() {
                if let Item::Changed(c) = item
                    && (&c.before, &c.after) == (&found.before, &found.after)
                    && let Some(also) = found.also.take()
                {
                    c.also = Some(also);
                    break;
                }
            }
        };
        // The next message may be at work already.
        self.looks_after.retain(|looks| match looks.try_recv() {
            Ok(mut found) => {
                put(&mut found);
                false
            }
            Err(e) => e == TryRecvError::Empty,
        });
        if let Some(found) = self.found_others.as_mut().filter(|_| !busy) {
            put(found);
        }
    }

    /// Takes back what a message has changed in clips that were not meant, or lets the agent do it where the two cannot
    /// be told apart.
    pub fn keep_only(&mut self, item: usize, document: &mut Document, ctx: &egui::Context) {
        let Some(Item::Changed(c)) = self.items.get_mut(item) else {
            return;
        };
        let Some(also) = &c.also else { return };
        let same = read_files(&document.path).is_some_and(|now| now == c.after);
        if let Some(files) = also.only.clone().filter(|_| same && !document.unsaved()) {
            if let Err(text) = document.restore(&files) {
                return self.fault(text, None);
            }
            c.also = None;
            c.told = changed::tell(&c.before, &files);
            c.after.clone_from(&files);
            c.state = State::Open;
            self.left = Some(files);
            return;
        }
        let (names, meant) = (few(&also.names), few(&also.meant));
        if self.busy() {
            return self.note("The agent is still at work. Press it once more when it is done.");
        }
        let message = Message {
            text: format!("Only {meant} was meant to change. Make {names} look as before again."),
            view: None,
            pictures: vec![],
            film: None,
            asks: None,
        };
        self.send(message, document, ctx);
        // These are meant to change now.
        if self.busy() {
            self.meant.clear();
            if let Some(Item::Changed(c)) = self.items.get_mut(item) {
                c.also = None;
            }
        }
        self.to_end = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Her staff lies in front or behind in many clips, and its second drawing does the same there.
    #[test]
    fn what_recolor_writes_can_be_told_from_the_rest() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../characters/kirana");
        let before = ["character.toml", "drawing.svg"]
            .map(|f| std::fs::read_to_string(folder.join(f)).unwrap());
        // One part, and all of her.
        for parts in [&["staff".to_string()][..], &[]] {
            let order = bonekit_core::Recolor {
                clip: "attack",
                length: 0.62,
                looped: false,
                to: "#E03020",
                parts,
                from: None,
                until: None,
                stay: false,
            };
            let new = bonekit_core::recolor(&before[0], &before[1], &order).unwrap();
            assert!(new.data.matches("\"staff_attack.show\"").count() > 2);
            let hurt = ["[0.26, [50, 6,", "[0.26, [-90, 6,"];
            let also = new.data.replacen(hurt[0], hurt[1], 1);
            assert_ne!(also, new.data);
            let found = look(&before, &[also, new.drawing.clone()], &["attack".into()]).unwrap();
            assert_eq!(found.names, ["hurt"]);
            let only = found.only.expect("nobody has to be asked");
            let said = |text: &str| text.parse::<toml::Table>().unwrap();
            assert_eq!(said(&only[0]), said(&new.data));
        }
    }

    #[test]
    fn knows_which_clips_a_wish_is_about() {
        let data = "[clip.idle]\na = 1\n[clip.angry]\na = 1\n[get_up]\na = 1\n[state.hover]\na = 1\n[state.on]\na = 1\n[clip.turn]\na = 1\n[clip.attack]\na = 1\n[clip.attack_air]\na = 1\n";
        let of = |text: &str, view: &str| {
            let message = Message {
                text: text.into(),
                view: Some(view.into()),
                pictures: vec![],
                film: None,
                asks: None,
            };
            meant(&message, data).join(",")
        };
        let idle = "hero, [clip.idle] at 0.50 s";
        assert_eq!(of("red when ANGRY, please", idle), "angry");
        assert_eq!(of("make get up slower", idle), "get_up");
        assert_eq!(
            of("merah waktu marah", "hero, [clip.angry] at 0.50 s"),
            "angry"
        );
        assert_eq!(of("a hat", idle), "");
        assert_eq!(of("darker on hover", idle), "hover");
        assert_eq!(of("more hair on top", "hero, [get_up] at 0.50 s"), "get_up");
        assert_eq!(of("idle like angry", idle), "");
        assert_eq!(of("a slower attack_air", idle), "attack_air");
        assert_eq!(
            of("attack_air and attack air like attack", idle),
            "attack_air,attack"
        );
        assert_eq!(of("turn her hair red, on her head", idle), "");
        assert_eq!(of("make it red", "hero, [state.on] at 0.50 s"), "on");
    }

    #[test]
    fn hides_only_its_own_word() {
        assert!(is_for_the_editor("EVERYWHERE.") && is_for_the_editor("EVERYW"));
        assert!(!is_for_the_editor("EVERYWHERE he is red") && !is_for_the_editor("Everywhere"));
    }
}
