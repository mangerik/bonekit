//! A long chat that has rested begins anew with what the person wants, in place of everything that was ever said and
//! looked at. An agent sends the whole chat with every call, and once its maker has dropped it from the cache, the first
//! of them alone can cost more than half of what a message may.

use super::ends::FROM_HERE;
use super::others::is_for_the_editor;
use super::{Chat, Item, Message, State};
use crate::acp;
use crate::document::Document;
use crate::settings;

/// Makers of models keep a chat in their cache for some minutes to some hours. In seconds.
const RESTS: u64 = 30 * 60;
/// A chat of this many tokens is long. Reading the guide and both files again takes less than half of it.
const LONG: u64 = 30_000;
/// Letters of all that was said, of one thing that the person said, and of one answer. The newest words of the person go
/// in whole.
const ALL: usize = 8_000;
const ONE: usize = 1_200;
const ANSWER: usize = 240;
/// And of what was in view.
const VIEW: usize = 200;

const HEAD: &str =
    "this chat was long and has rested, so it begins anew. What was said in it, the oldest first:";
const END: &str = "That was said before, and the person still counts on it. Do not do it again. Both files are as they are \
                   now, so read what you need of them.]";

/// The beginning of a text, in one line.
fn short(text: &str, most: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match text.char_indices().nth(most) {
        Some((end, _)) => format!("{} …", &text[..end]),
        None => text,
    }
}

/// What a recap says was said, for the next one, and what stands behind it.
pub(super) fn split(text: &str) -> Option<(&str, &str)> {
    let all = text.strip_prefix(FROM_HERE)?.strip_prefix(HEAD)?;
    let (said, rest) = all.split_once(END)?;
    Some((said.trim(), rest.trim_start()))
}

/// What the person has said, with what else went along.
fn said(message: &Message, most: usize) -> String {
    let pictures = match message.pictures.len() {
        0 => None,
        1 => Some("a picture went along".into()),
        n => Some(format!("{n} pictures went along")),
    };
    let about = message.view.iter().chain(&message.film).chain(&pictures);
    let about: Vec<String> = about.map(|a| short(a, VIEW)).collect();
    let text = short(&message.text, most);
    match about.is_empty() {
        true => format!("Person: {text}"),
        false => format!("Person: {text} [{}]", about.join("; ")),
    }
}

/// The newest lines that fit, and the first one, which mostly says what it is all about. The one that stays `whole` takes
/// no place of the others.
fn fitting(lines: &[String], whole: Option<usize>) -> Vec<&str> {
    let Some((first, rest)) = lines.split_first() else {
        return vec![];
    };
    let long = |i: usize| match whole == Some(i) {
        true => 0,
        false => lines[i].len(),
    };
    let mut left = ALL.saturating_sub(long(0));
    let newest = (1..lines.len()).rev().take_while(|i| {
        let fits = long(*i) <= left;
        left = left.saturating_sub(long(*i));
        fits
    });
    let mut out: Vec<&str> = newest.map(|i| &lines[i][..]).collect();
    if out.len() < rest.len() {
        out.push("(some of it is left out here)");
    }
    out.push(first);
    out.reverse();
    out
}

fn recap(earlier: &str, items: &[Item]) -> Option<String> {
    // What was the newest then is an older one now.
    let mut lines: Vec<String> = earlier.lines().map(|l| short(l, ONE + VIEW)).collect();
    let person = |i: &Item| matches!(i, Item::Person(_));
    let newest = items.iter().rposition(person);
    let (mut answer, mut whole) = (None, None);
    for (i, item) in items.iter().enumerate() {
        match item {
            Item::Person(message) => {
                lines.extend(answer.take());
                let last = newest == Some(i);
                whole = last.then_some(lines.len());
                lines.push(said(message, if last { usize::MAX } else { ONE }));
            }
            // Only the last words before the next message. What stands between is about the work.
            Item::Agent { text, .. } if !is_for_the_editor(text) => {
                answer = Some(format!("You: {}", short(text, ANSWER)));
            }
            Item::Changed(c) => {
                lines.extend(answer.take());
                match c.state {
                    State::Back => lines.push("The person took this change back.".into()),
                    _ if c.broken.is_some() && !c.mended => {
                        lines.push("No character could be built after this.".into())
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    lines.extend(answer);
    let said = fitting(&lines, whole).join("\n");
    (!said.is_empty()).then(|| format!("{FROM_HERE}{HEAD}\n{said}\n{END}"))
}

impl Chat {
    /// What the next message begins with, if the chat is long and nobody has said anything for a while. The conversation
    /// that the agent knows is left then. Where nobody knows how long it is or when it was last used, it goes on.
    pub(super) fn begins_anew(&mut self, document: &Document) -> Option<String> {
        let known = self.talk.as_ref().is_some_and(|t| t.begun) || self.broken_off.is_some();
        let last = self.last_word.or_else(|| {
            let folder = acp::plain(&document.path).display().to_string();
            let name = self.talks_with(&self.agent()?.id)?;
            self.settings.last(&name, &folder)
        });
        let rested = last.is_some_and(|at| settings::now().saturating_sub(at) >= RESTS);
        if !(known && rested && self.tokens >= LONG) {
            return None;
        }
        let recap = recap(&self.earlier_words, &self.items)?;
        self.tokens = 0;
        self.last_word = Some(settings::now());
        Some(recap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn person(text: &str) -> Item {
        Item::Person(Message {
            text: text.into(),
            view: None,
            pictures: vec![],
            film: None,
            asks: None,
        })
    }

    fn agent(text: &str) -> Item {
        Item::Agent {
            id: None,
            text: text.into(),
        }
    }

    #[test]
    fn keeps_what_the_person_wants() {
        let chat = [
            person("Her scarf is always green.\nNever change it."),
            agent("I look at the files."),
            agent("It is green."),
            person("Now a wave"),
            agent("EVERYWHERE"),
        ];
        let first = recap("", &chat).unwrap();
        let said = "Person: Her scarf is always green. Never change it.\nYou: It is green.\nPerson: Now a wave";
        assert_eq!(split(&format!("{first}\nGo on")), Some((said, "Go on")));
        assert_eq!(
            crate::chat::own_words(&format!("{first}\nGo on\n\n[hero]")),
            "Go on"
        );
        // The next one still has it.
        let next = recap(split(&first).unwrap().0, &[person("Slower")]).unwrap();
        assert_eq!(split(&next).unwrap().0, format!("{said}\nPerson: Slower"));

        // Whatever is left out, the first wish and the newest ones stay.
        let many: Vec<Item> = (0..60)
            .map(|n| person(&format!("wish {n} {}", "word ".repeat(60))))
            .collect();
        let long = recap("", &many).unwrap();
        assert!(long.len() < ALL + 800, "{}", long.len());
        assert!(long.contains("wish 0 ") && long.contains("wish 59 ") && !long.contains("wish 5 "));
        assert!(long.contains("left out"));
        assert!(recap("", &[]).is_none());

        // The newest words stay whole, however long they are, and are shortened once others are newer.
        let brief = format!("{}and never touch the hat", "word ".repeat(4000));
        let mut chat = vec![person("first"), person(&brief), agent("Done.")];
        if let Item::Person(message) = &mut chat[0] {
            message.view = Some("hero, [clip.idle], bone arm_l".into());
            message.film = Some("moments of a film".into());
        }
        let whole = recap("", &chat).unwrap();
        assert!(whole.contains("never touch the hat\nYou: Done."));
        assert!(
            whole.contains("Person: first [hero, [clip.idle], bone arm_l; moments of a film]\n")
        );
        let next = recap(split(&whole).unwrap().0, &[person("Slower")]).unwrap();
        assert!(next.len() < 3000 && next.contains("Person: first [hero"));
    }
}
