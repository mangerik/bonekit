//! A long chat that has rested begins anew with what the person wants, in place of everything that was ever said and
//! looked at. An agent sends the whole chat with every call, and once its maker has dropped it from the cache, the first
//! of them alone can cost more than half of what a message may.

use std::time::{Duration, Instant};

use super::ends::FROM_HERE;
use super::others::is_for_the_editor;
use super::{Chat, Item, State};

/// Makers of models keep a chat in their cache for some minutes to some hours.
const RESTS: Duration = Duration::from_secs(30 * 60);
/// A chat of this many tokens is long. Reading the guide and both files again takes less than half of it.
const LONG: u64 = 30_000;
/// So many things in the chat make it long if the agent does not say how long it is.
const MANY: usize = 30;
/// Letters of all that was said, of one thing that the person said, and of one answer.
const ALL: usize = 8_000;
const ONE: usize = 1_200;
const ANSWER: usize = 240;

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

/// The newest lines that fit, and the first one, which mostly says what it is all about.
fn fitting(lines: &[String]) -> Vec<&str> {
    let Some((first, rest)) = lines.split_first() else {
        return vec![];
    };
    let mut left = ALL.saturating_sub(first.len());
    let newest = rest.iter().rev().take_while(|line| {
        let fits = line.len() <= left;
        left = left.saturating_sub(line.len());
        fits
    });
    let mut out: Vec<&str> = newest.map(|l| &l[..]).collect();
    if out.len() < rest.len() {
        out.push("(some of it is left out here)");
    }
    out.push(first);
    out.reverse();
    out
}

fn recap(earlier: &str, items: &[Item]) -> Option<String> {
    let mut lines: Vec<String> = earlier.lines().map(String::from).collect();
    let mut answer = None;
    for item in items {
        match item {
            Item::Person(message) => {
                lines.extend(answer.take());
                lines.push(format!("Person: {}", short(&message.text, ONE)));
            }
            // Only the last words before the next message. What stands between is about the work.
            Item::Agent { text, .. } if !is_for_the_editor(text) => {
                answer = Some(format!("You: {}", short(text, ANSWER)));
            }
            Item::Changed(c) => {
                lines.extend(answer.take());
                match c.state {
                    State::Back => lines.push("The person took this change back.".into()),
                    _ if c.broken.is_some() => lines.push("This was cut off in the middle.".into()),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    lines.extend(answer);
    let said = fitting(&lines).join("\n");
    (!said.is_empty()).then(|| format!("{FROM_HERE}{HEAD}\n{said}\n{END}"))
}

impl Chat {
    /// What the next message begins with, if the chat is long and nobody has said anything for a while. The conversation
    /// that the agent knows is left then.
    pub(super) fn begins_anew(&mut self) -> Option<String> {
        let known = self.talk.as_ref().is_some_and(|t| t.begun) || self.broken_off.is_some();
        // Of one that was taken up again nobody knows when it was last used.
        let rested = self.last_word.is_none_or(|at| at.elapsed() >= RESTS);
        let long = match self.tokens {
            0 => self.items.len() >= MANY,
            n => n >= LONG,
        };
        if !(known && rested && long) {
            return None;
        }
        let recap = recap(&self.earlier_words, &self.items)?;
        self.tokens = 0;
        self.last_word = Some(Instant::now());
        Some(recap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::Message;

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
    }
}
