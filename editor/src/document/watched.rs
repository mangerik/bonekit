//! What a person saves while an agent works on the same files. The agent may write a whole file from the copy that it has
//! read before, and then that would be gone. So each file that comes is held against what was saved meanwhile: what the
//! agent has only left out is put back, and where both have changed the same thing the person is asked.

use std::collections::{BTreeMap, BTreeSet};

use bonekit_core::Scene;
use toml::{Table, Value};

use super::Document;
use super::elsewhere::{Inbox, Saved};
use super::request::{free_name, joined};
use crate::colours;
use crate::text::{NAMED, Outline};

/// What character.toml says, by section and name. Spaces, comments and the order say nothing.
pub(super) type Said = BTreeMap<String, BTreeMap<String, Value>>;

/// Since the message was sent.
pub(super) struct Watched {
    /// What the files would say if the person had saved less: first nothing, then one save, and so on. The agent may have
    /// read each of these.
    data: Vec<Said>,
    drawing: Vec<String>,
    /// The files as they were last, with all that was saved in them.
    mine: [String; 2],
    /// The files that the message was sent with.
    sent: [String; 2],
    /// What the work of the agent is measured from: those files, and with them what the person had saved when they took
    /// the file of the agent. None if the two could not be told apart then.
    from: Option<[String; 2]>,
    /// The files as the agent knew them from the message before.
    earlier: [String; 2],
    /// What it has written last.
    knows: [String; 2],
    /// What came last has a mistake, so nobody knows yet what is missing in it.
    broken: [bool; 2],
}

/// What came of a message whose files were watched.
#[derive(Default)]
pub struct Ended {
    /// The files that it was sent with, and in them what the person has saved since. None if the two cannot be told
    /// apart.
    pub before: Option<[String; 2]>,
    /// What the person had saved before the message, and the agent has written over with what it knew from earlier.
    pub gone: Vec<String>,
}

/// What a file that has come does to what the person has saved.
enum Came<B> {
    /// It is all there. With what the file would be if less had been saved, as in `Watched`.
    Whole(B),
    /// It was left out, and here it is again: the file, and the names of what was missing.
    Back(String, Vec<String>, B),
    /// Both have changed these.
    Both(Vec<String>),
    /// It cannot be read.
    Broken,
}

pub(super) fn said(text: &str) -> Option<Said> {
    let mut out = Said::new();
    let mut put = |section: String, value: Value| match value {
        Value::Table(all) => out
            .entry(section)
            .or_default()
            .extend(all.into_iter().map(|(name, value)| (name, plain(value)))),
        other => {
            let top = out.entry(String::new()).or_default();
            top.insert(section, plain(other));
        }
    };
    for (section, value) in toml::from_str::<Table>(text).ok()? {
        match value {
            Value::Table(all) if NAMED.contains(&&section[..]) => {
                for (own, value) in all {
                    put(format!("{section}.{own}"), value);
                }
            }
            other => put(section, other),
        }
    }
    Some(out)
}

/// 44 and 44.0 are the same.
fn plain(value: Value) -> Value {
    match value {
        Value::Integer(n) => Value::Float(n as f64),
        Value::Array(all) => Value::Array(all.into_iter().map(plain).collect()),
        Value::Table(all) => Value::Table(all.into_iter().map(|(k, v)| (k, plain(v))).collect()),
        other => other,
    }
}

/// The lines of a section, from its heading to its last entry.
pub(super) fn block<'t>(text: &'t str, section: &str) -> Option<(usize, &'t str)> {
    let (mut at, mut start, mut end) = (0, None, 0);
    for line in text.split_inclusive('\n') {
        let one = line.trim();
        let heading = one.strip_prefix('[').and_then(|l| l.split_once(']'));
        let name = |c: char| c.is_alphanumeric() || "_-.".contains(c);
        let heading = heading.filter(|(n, rest)| {
            n.chars().all(name) && (rest.trim().is_empty() || rest.trim().starts_with('#'))
        });
        match (heading, start) {
            (Some((n, _)), None) if n == section => (start, end) = (Some(at), at + line.len()),
            (Some(_), Some(_)) => break,
            (None, Some(_)) if !one.is_empty() && !one.starts_with('#') => end = at + line.len(),
            _ => {}
        }
        at += line.len();
    }
    start.map(|start| (start, text[start..end].trim_end()))
}

pub(super) fn append(text: &mut String, block: &str) {
    let line = if text.contains("\r\n") { "\r\n" } else { "\n" };
    *text = format!("{}{line}{line}{block}{line}", text.trim_end());
}

/// `text` with this entry as `mine` has it, or without it if that has none.
pub(super) fn with_entry(text: &str, mine: &str, section: &str, name: &str) -> Option<String> {
    let (now, from) = (Outline::read(text).ok()?, Outline::read(mine).ok()?);
    let find = |outline: &Outline| {
        let all = outline.clip_with_names(section).into_iter();
        let mut own = all.filter(|e| e.0 == name);
        own.next().map(|e| e.1.start..e.2.span().end)
    };
    let own = find(&from).map(|place| &mine[place]);
    let mut out = text.to_string();
    match (find(&now), own) {
        (Some(place), Some(own)) => out.replace_range(place, own),
        (Some(place), None) => {
            let start = text[..place.start].rfind('\n').map_or(0, |n| n + 1);
            let end = text[place.end..].find('\n');
            out.replace_range(start..end.map_or(text.len(), |n| place.end + n + 1), "");
        }
        (None, Some(own)) => {
            let (start, all) = block(text, section)?;
            out.insert_str(start + all.len(), &format!("\n{own}"));
        }
        (None, None) => {}
    }
    Some(out)
}

/// How a person reads it: "nod" for a clip, "the joint head" or "[walk] length" for one entry.
fn shown(section: &str, name: Option<&str>) -> String {
    let own = NAMED.iter().find_map(|n| {
        let rest = section.strip_prefix(n)?;
        rest.strip_prefix('.')
    });
    match (own.unwrap_or(section), name) {
        ("bones", Some(name)) => format!("the joint {name}"),
        (own, Some(name)) => format!("[{own}] {name}"),
        (own, None) => own.into(),
    }
}

/// What the agent has started from, as far as its file shows it: where that says what one of the `older` ones said, the
/// agent has changed nothing, and elsewhere one counts that `own` has changed.
fn started_from(older: &[Said], own: &Said, now: &Said) -> Said {
    let all: BTreeSet<&String> = older.iter().flat_map(|o| o.keys()).collect();
    let of = |section: &String| {
        let each = || older.iter().map(|o| o.get(section));
        let known = || each().rev().flatten();
        let (is, has) = (own.get(section), now.get(section));
        if let Some(same) = known().find(|o| Some(*o) == has) {
            return Some(same.clone());
        }
        let new = match has {
            None => each().any(|o| o.is_none()),
            Some(_) => each().next()?.is_none(),
        };
        let Some(is) = is else {
            return known().next().cloned();
        };
        if new {
            return None;
        }
        let names: BTreeSet<&String> = known().flat_map(|o| o.keys()).chain(is.keys()).collect();
        let value = |name: &String| {
            let (is, has) = (is.get(name), has.and_then(|h| h.get(name)));
            let same = known().map(|o| o.get(name)).find(|v| *v == has);
            let other = || known().map(|o| o.get(name)).find(|v| *v != is);
            same.or_else(other).unwrap_or(is).cloned()
        };
        let values = names
            .into_iter()
            .filter_map(|n| Some((n.clone(), value(n)?)));
        Some(values.collect())
    };
    all.into_iter()
        .filter_map(|s| Some((s.clone(), of(s)?)))
        .collect()
}

/// `text` if what makes `own` of `older` had not been done. Some clips of `own` have got another name in it.
fn without(text: &Said, own: &Said, older: &Said, renamed: &BTreeMap<String, String>) -> Said {
    let mut out = text.clone();
    for section in own.keys().chain(older.keys()).collect::<BTreeSet<_>>() {
        let name = renamed.get(section).unwrap_or(section);
        match (own.get(section), older.get(section)) {
            (Some(_), None) => _ = out.remove(name),
            (None, Some(was)) => _ = out.insert(name.clone(), was.clone()),
            (Some(is), Some(was)) => {
                let Some(all) = out.get_mut(name) else {
                    continue;
                };
                all.retain(|k, _| was.contains_key(k) || !is.contains_key(k));
                let changed = was.iter().filter(|(k, v)| is.get(*k) != Some(*v));
                all.extend(changed.map(|(k, v)| (k.clone(), v.clone())));
            }
            (None, None) => {}
        }
    }
    out
}

/// `older` is what the file would say if less had been saved, and `mine` has all of it.
fn data_came(older: &[Said], mine: &str, theirs: &str) -> Came<Vec<Said>> {
    let (Some(own), Some(now)) = (said(mine), said(theirs)) else {
        return Came::Broken;
    };
    let base = &started_from(older, &own, &now);
    let (mut want, mut renamed) = (now.clone(), BTreeMap::new());
    let mut out = theirs.to_string();
    let (mut missing, mut both) = (vec![], vec![]);
    let all: BTreeSet<&String> = base.keys().chain(own.keys()).collect();
    for section in all {
        let [was, is, has] = [base, &own, &now].map(|s| s.get(section));
        if was == is {
            continue;
        }
        match (was, is, has) {
            (None, Some(is), has) => {
                let whole = has.is_some_and(|has| is.iter().all(|(k, v)| has.get(k) == Some(v)));
                if whole {
                    continue;
                }
                let clip = section.strip_prefix("clip.");
                let (name, says) = match (has, clip) {
                    (None, _) => (section.clone(), shown(section, None)),
                    (Some(_), Some(clip)) => {
                        // The one of the agent has the name now, and the other gets one of its own.
                        let known = |n: &str| {
                            let n = format!("clip.{n}");
                            want.contains_key(&n) || n != *section && own.contains_key(&n)
                        };
                        let free = free_name(clip, known);
                        let says = format!("{clip} as {free}");
                        let free = format!("clip.{free}");
                        renamed.insert(section.clone(), free.clone());
                        (free, says)
                    }
                    _ => {
                        both.push(shown(section, None));
                        continue;
                    }
                };
                let Some((_, lines)) = block(mine, section) else {
                    both.push(shown(section, None));
                    continue;
                };
                let heading = format!("[{section}]");
                append(&mut out, &lines.replacen(&heading, &format!("[{name}]"), 1));
                want.insert(name, is.clone());
                missing.push(says);
            }
            (Some(was), None, has) => {
                let Some(has) = has else { continue };
                match block(&out, section).filter(|_| has == was) {
                    Some((start, lines)) => {
                        out.replace_range(start..start + lines.len(), "");
                        want.remove(section);
                        missing.push(format!("{} deleted", shown(section, None)));
                    }
                    None => both.push(shown(section, None)),
                }
            }
            (Some(was), Some(is), has) => {
                let names: BTreeSet<&String> = was.keys().chain(is.keys()).collect();
                for name in names.into_iter().filter(|n| was.get(*n) != is.get(*n)) {
                    let (before, mine_is) = (was.get(name), is.get(name));
                    let Some(has) = has else {
                        both.push(shown(section, Some(name)));
                        continue;
                    };
                    let now = has.get(name);
                    if now == mine_is {
                        continue;
                    }
                    let new = with_entry(&out, mine, section, name).filter(|_| now == before);
                    let Some(new) = new else {
                        both.push(shown(section, Some(name)));
                        continue;
                    };
                    out = new;
                    let all = want.entry(section.clone()).or_default();
                    match mine_is {
                        Some(v) => all.insert(name.clone(), v.clone()),
                        None => all.remove(name),
                    };
                    missing.push(shown(section, Some(name)));
                }
            }
            (None, None, _) => {}
        }
    }
    let less = || {
        let all = older.iter().map(|o| without(&want, &own, o, &renamed));
        all.collect()
    };
    match () {
        () if !both.is_empty() => Came::Both(both),
        () if missing.is_empty() => Came::Whole(less()),
        // TOML has many ways to write a thing. Where the lines did not become what they should, a person decides.
        () if said(&out).as_ref() != Some(&want) => Came::Both(missing),
        () => Came::Back(out, missing, less()),
    }
}

/// The same for the drawing, shape by shape.
fn drawing_came(older: &[String], mine: &str, theirs: &str) -> Came<Vec<String>> {
    let join = |a: &str, b: &str, c: &str| joined(a, b, c, bonekit_core::merge);
    let Ok(now) = Scene::read(theirs, None) else {
        return Came::Broken;
    };
    let (mut new, mut both) = (theirs.to_string(), BTreeSet::new());
    // What the agent has started from is one of these, and the changes since each of them come into its file. The newest
    // goes first, or a shape that was added and then changed would be there twice.
    for base in older.iter().rev().filter(|o| *o != mine) {
        let (Some((next, _)), Some((_, kept)), Some((_, more))) = (
            join(base, mine, &new),
            join(base, mine, theirs),
            join(base, theirs, mine),
        ) else {
            return Came::Broken;
        };
        new = next;
        both.extend(kept.into_iter().chain(more));
        let [own, other] = [mine, theirs].map(|to| colours::between(base, to));
        let own = own.into_iter();
        let clash = own.filter(|(name, v)| other.iter().any(|o| o.0 == *name && o.1 != *v));
        let clash = clash.map(|c| c.0);
        both.extend(clash.filter(|name| {
            let has = |o: &String| colours::between(o, theirs).iter().all(|c| c.0 != *name);
            !older.iter().any(has)
        }));
    }
    // A shape that looks as in one of the older ones was not changed by the agent.
    let shapes = |text: &str| bonekit_core::drawings(text).unwrap_or_default();
    let old: Vec<_> = older.iter().map(|o| shapes(o)).collect();
    let has = shapes(theirs);
    let known = |id: &String| {
        let named = has.contains_key(id) || old.iter().any(|o| o.contains_key(id));
        named && old.iter().any(|o| o.get(id) == has.get(id))
    };
    both.retain(|name| !known(name));
    if !both.is_empty() {
        return Came::Both(both.into_iter().collect());
    }
    let Ok(scene) = Scene::read(&new, None) else {
        return Came::Both(vec!["the drawing".into()]);
    };
    let [back, gone] = bonekit_core::changes((&new, &scene), (theirs, &now));
    let whole = back.is_empty() && gone.is_empty();
    let text = if whole { theirs } else { &new };
    let less = older.iter().map(|o| match join(mine, o, text) {
        Some((text, _)) => text,
        None => o.clone(),
    });
    let less = less.collect();
    if whole {
        return Came::Whole(less);
    }
    let back = back.iter().map(|i| &scene.elements[*i]);
    let gone = gone.iter().map(|i| &now.elements[*i]);
    // A shape that is new on both sides and looks different on each has nothing that both started from.
    let other = |id: &String| gone.clone().any(|e| e.id.as_ref() == Some(id));
    let new_ids = back.clone().filter_map(|e| e.id.clone());
    let both: Vec<String> = new_ids
        .filter(|id| !old.iter().all(|o| o.contains_key(id)) && other(id) && !known(id))
        .collect();
    if !both.is_empty() {
        return Came::Both(both);
    }
    let names: BTreeSet<String> = back.chain(gone).map(|e| e.name.clone()).collect();
    Came::Back(new, names.into_iter().collect(), less)
}

/// The files that an agent `knows`, with what makes `now` of `was`.
fn changed_along(knows: &[String; 2], was: &[String; 2], now: &[String; 2]) -> [String; 2] {
    let data = || {
        let mut text = knows[0].clone();
        let [has, old, new] = [knows, was, now].map(|f| said(&f[0]));
        let (has, old, new) = (has?, old?, new?);
        for section in old.keys().chain(new.keys()).collect::<BTreeSet<_>>() {
            match [&old, &new, &has].map(|s| s.get(section)) {
                [was, is, _] if was == is => {}
                [_, Some(_), None] => append(&mut text, block(&now[0], section)?.1),
                [_, None, Some(_)] => {
                    let (start, lines) = block(&text, section)?;
                    text.replace_range(start..start + lines.len(), "");
                }
                [was, Some(is), Some(_)] => {
                    let was = was.into_iter().flatten();
                    let names: BTreeSet<&String> = was.chain(is).map(|e| e.0).collect();
                    let old = old.get(section);
                    for name in names {
                        if old.and_then(|o| o.get(name)) != is.get(name) {
                            text = with_entry(&text, &now[0], section, name)?;
                        }
                    }
                }
                _ => {}
            }
        }
        Some(text)
    };
    let drawing = || Some(joined(&was[1], &now[1], &knows[1], bonekit_core::merge)?.0);
    let one = |i: usize, other: &dyn Fn() -> Option<String>| match knows[i] == was[i] {
        true => now[i].clone(),
        false => other().unwrap_or_else(|| now[i].clone()),
    };
    [one(0, &data), one(1, &drawing)]
}

/// One of the files with what makes `now` of `was`.
pub(super) fn along(i: usize, file: &str, was: &str, now: &str) -> String {
    let only = |text: &str| {
        let mut files = [String::new(), String::new()];
        files[i] = text.into();
        files
    };
    let [data, drawing] = changed_along(&only(file), &only(was), &only(now));
    if i == 0 { data } else { drawing }
}

/// How a person reads what makes `now` of `was`.
fn changed_names(i: usize, was: &str, now: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    if i == 1 {
        let [old, new] = [was, now].map(|t| bonekit_core::drawings(t).unwrap_or_default());
        let all = old.keys().chain(new.keys());
        out.extend(all.filter(|id| old.get(*id) != new.get(*id)).cloned());
        out.extend(colours::between(was, now).into_iter().map(|c| c.0));
        return out;
    }
    let [old, new] = [was, now].map(|t| said(t).unwrap_or_default());
    for section in old.keys().chain(new.keys()).collect::<BTreeSet<_>>() {
        let (old, new) = (old.get(section), new.get(section));
        if old == new {
            continue;
        }
        if old.is_none() || new.is_none() {
            out.insert(shown(section, None));
        }
        let [old, new] = [old, new].map(|s| s.cloned().unwrap_or_default());
        let names: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
        let names = names.into_iter().filter(|n| old.get(*n) != new.get(*n));
        out.extend(names.map(|n| shown(section, Some(n))));
    }
    out
}

impl Saved {
    /// Whether it has changed what is called so in a question.
    pub(super) fn touches(&self, name: &str) -> bool {
        changed_names(self.i, &self.before, &self.now)
            .iter()
            .any(|own| {
                let rest = name.strip_prefix(&own[..]);
                rest.is_some_and(|r| r.is_empty() || r == " deleted" || r.starts_with(" as "))
            })
    }
}

/// What was saved between two messages and is gone: what `sent` has otherwise than `knows`, and `now` as that again.
fn data_gone(knows: &str, sent: &str, now: &Said) -> Vec<String> {
    let (Some(knows), Some(sent)) = (said(knows), said(sent)) else {
        return vec![];
    };
    let mut out = vec![];
    for section in knows.keys().chain(sent.keys()).collect::<BTreeSet<_>>() {
        match [&knows, &sent, now].map(|s| s.get(section)) {
            [was, is, _] if was == is => {}
            [_, Some(_), None] => out.push(shown(section, None)),
            [Some(was), None, Some(has)] if was == has => {
                out.push(format!("{} deleted", shown(section, None)));
            }
            [Some(was), Some(is), Some(has)] => {
                let names: BTreeSet<&String> = was.keys().chain(is.keys()).collect();
                let gone = |n: &&String| was.get(*n) != is.get(*n) && was.get(*n) == has.get(*n);
                let gone = names.into_iter().filter(gone);
                out.extend(gone.map(|n| shown(section, Some(n))));
            }
            _ => {}
        }
    }
    out
}

/// The same for the drawing.
fn drawing_gone(knows: &str, sent: &str, now: &str) -> Vec<String> {
    let back = joined(knows, sent, now, bonekit_core::merge);
    let Some((text, kept)) = back.filter(|b| b.0 != now) else {
        return vec![];
    };
    let (Ok(new), Ok(old)) = (Scene::read(&text, None), Scene::read(now, None)) else {
        return vec![];
    };
    let [back, gone] = bonekit_core::changes((&text, &new), (now, &old));
    let back = back.iter().map(|i| &new.elements[*i].name);
    let names = back.chain(gone.iter().map(|i| &old.elements[*i].name));
    let names: BTreeSet<&String> = names.filter(|n| !kept.contains(n)).collect();
    names.into_iter().cloned().collect()
}

/// "a", "a and b" or "a, b and 3 more".
pub(super) fn few(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [one, two] => format!("{one} and {two}"),
        [one, two, rest @ ..] => format!("{one}, {two} and {} more", rest.len()),
    }
}

impl Watched {
    pub(super) fn new(files: [&String; 2], knows: Option<[String; 2]>) -> Watched {
        let sent = files.map(String::clone);
        let knows = knows.unwrap_or_else(|| sent.clone());
        Watched {
            data: vec![said(&sent[0]).unwrap_or_default()],
            drawing: vec![sent[1].clone()],
            mine: sent.clone(),
            earlier: knows.clone(),
            knows,
            from: Some(sent.clone()),
            sent,
            broken: [false; 2],
        }
    }

    /// The person has saved this at this place, and the agent may still have the one before. Gives it if it is another
    /// one.
    pub(super) fn saved(&mut self, i: usize, text: &str, from: usize) -> Option<Saved> {
        let old = std::mem::replace(&mut self.mine[i], text.into());
        self.broken[i] = false;
        match i {
            0 => {
                let new = said(&old).filter(|old| !self.data.contains(old));
                self.data.extend(new);
            }
            _ if !self.drawing.contains(&old) => self.drawing.push(old.clone()),
            _ => {}
        }
        (old != text).then(|| Saved {
            from,
            i,
            before: old,
            now: text.into(),
        })
    }

    /// What this file does to what the person has saved. As one kind, with what is the file without that.
    #[allow(clippy::type_complexity)]
    fn came(&self, i: usize, theirs: &str) -> Came<(Vec<Said>, Vec<String>)> {
        let mine = &self.mine[i];
        match i {
            0 => match data_came(&self.data, mine, theirs) {
                Came::Whole(data) => Came::Whole((data, vec![])),
                Came::Back(new, names, data) => Came::Back(new, names, (data, vec![])),
                Came::Both(names) => Came::Both(names),
                Came::Broken => Came::Broken,
            },
            _ => match drawing_came(&self.drawing, mine, theirs) {
                Came::Whole(drawing) => Came::Whole((vec![], drawing)),
                Came::Back(new, names, d) => Came::Back(new, names, (vec![], d)),
                Came::Both(names) => Came::Both(names),
                Came::Broken => Came::Broken,
            },
        }
    }

    /// Whether nothing was saved since.
    pub(super) fn is_as(&self, files: &[String; 2]) -> bool {
        self.mine == *files
    }

    /// Both files with all that the person has saved, and those of the agent with that too. Otherwise the names of what
    /// both have changed.
    pub(super) fn beside(
        &self,
        theirs: [String; 2],
    ) -> ([String; 2], Result<[String; 2], Vec<String>>) {
        let (mut out, mut both) = (theirs, vec![]);
        for (i, text) in out.iter_mut().enumerate() {
            match self.came(i, text) {
                Came::Back(new, ..) => *text = new,
                Came::Both(names) => both.extend(names),
                Came::Whole(_) | Came::Broken => {}
            }
        }
        let out = if both.is_empty() { Ok(out) } else { Err(both) };
        (self.mine.clone(), out)
    }

    /// The person has saved this in another window, and the agent may still have the one before. Gives what it makes of
    /// the file here, which may not have all yet that was in the other one.
    fn saved_elsewhere(&mut self, saved: &Saved) -> String {
        let text = along(saved.i, &self.mine[saved.i], &saved.before, &saved.now);
        self.saved(saved.i, &text, saved.from);
        text
    }

    /// From now on this is what both know.
    fn agreed(&mut self, i: usize, text: &str) {
        self.mine[i] = text.into();
        self.broken[i] = false;
        match i {
            0 => self.data = vec![said(text).unwrap_or_default()],
            _ => self.drawing = vec![text.into()],
        }
    }

    /// Whether the person has saved a change of each file.
    fn changed(&self) -> [bool; 2] {
        let data = said(&self.mine[0]);
        [
            data.is_some_and(|own| self.data.iter().any(|o| *o != own)),
            self.drawing.iter().any(|o| *o != self.mine[1]),
        ]
    }

    fn ended(&self) -> Ended {
        let [data, drawing] = self.changed();
        let before = || {
            let from = self.from.as_ref()?;
            let text = match data.then(|| data_came(&self.data, &self.mine[0], &from[0])) {
                None | Some(Came::Whole(_)) => from[0].clone(),
                Some(Came::Back(text, ..)) => text,
                Some(_) => return None,
            };
            let all = &self.drawing;
            let shapes = match drawing.then(|| drawing_came(all, &self.mine[1], &from[1])) {
                None | Some(Came::Whole(_)) => from[1].clone(),
                Some(Came::Back(text, ..)) => text,
                Some(_) => return None,
            };
            Some([text, shapes])
        };
        // What the person has put back or taken out during the message is not the agent's.
        let [old, sent] = [&self.earlier, &self.sent];
        let of = |data: &Said, drawing: &str| {
            let mut all = data_gone(&old[0], &sent[0], data);
            all.extend(drawing_gone(&old[1], &sent[1], drawing));
            all
        };
        let now = of(&said(&self.mine[0]).unwrap_or_default(), &self.mine[1]);
        let mut gone = of(&self.data[0], &self.drawing[0]);
        gone.retain(|name| now.contains(name));
        Ended {
            before: before(),
            gone,
        }
    }
}

impl Document {
    /// An agent begins to work in the folder, and what it writes is seen at once. Everything is saved by now.
    pub fn watch(&mut self) {
        // What another window has saved a moment ago is not its work.
        self.look_now();
        let knows = self.agent_knows.take();
        self.watched = Some(Watched::new(self.on_disk(), knows));
        self.opens_inbox();
    }

    /// From now on the other windows say here what the person saves in them.
    pub(super) fn opens_inbox(&mut self) {
        // The old one goes first, because both are the same folder.
        self.inbox = None;
        self.saves.clear();
        self.inbox = Inbox::open(&self.path, self.place.number);
        let but = Some(self.place.number);
        if self.inbox.is_none()
            && crate::settings::other_places(&self.path, but)
                .next()
                .is_some()
        {
            self.notice = Some("Another window cannot say what you save in it. Save only here until the agent is done".into());
        }
    }

    /// What is saved elsewhere counts until the person has answered, also if the agent is done.
    pub(super) fn hears_no_more(&mut self) {
        if self.watched.is_none() && self.request.is_none() && self.clash.is_none() {
            self.inbox = None;
            self.saves.clear();
        }
    }

    /// Whether the person is asked about what an agent has changed in this file.
    fn asks_about(&self, i: usize) -> bool {
        self.clash.as_ref().is_some_and(|c| !c.names[i].is_empty())
    }

    /// The question about this file is gone, and it is as the person had saved it.
    fn asks_no_more(&mut self, i: usize) {
        let Some(clash) = &mut self.clash else { return };
        let was = std::mem::take(&mut clash.was[i]);
        (clash.files[i], clash.names[i]) = (None, vec![]);
        match i {
            0 => self.saved = was,
            _ => self.saved_drawing = was,
        }
        self.clash.take_if(|c| c.files.iter().all(Option::is_none));
    }

    /// What the person has saved in other windows since the last look is theirs here too, also if the agent has written
    /// over it already.
    pub(super) fn take_saves(&mut self) {
        let all = self.inbox.as_ref().map(Inbox::take).unwrap_or_default();
        for saved in all {
            let i = saved.i;
            if let Some(watched) = &mut self.watched {
                let text = watched.saved_elsewhere(&saved);
                // The file on the disk asks again if this is not the answer.
                if self.asks_about(i) {
                    self.asks_no_more(i);
                }
                match i {
                    0 => self.take_text_beside(text, &saved),
                    _ => self.take_drawing(text, false),
                }
            } else {
                self.take_answer_beside(&saved);
            }
            self.saves.push(saved);
        }
    }

    /// The other window has saved this, and here something may not be saved yet.
    fn take_text_beside(&mut self, text: String, saved: &Saved) {
        let own = changed_names(0, &self.saved, &self.text);
        if self.clash.is_some() || own.is_empty() || own.iter().any(|name| saved.touches(name)) {
            return self.take_text(text, false);
        }
        let mine = along(0, &self.text, &saved.before, &saved.now);
        self.saved = text;
        self.change(mine);
    }

    /// The agent is done, and the person is still asked. What was saved in another window by now is in both versions, and
    /// if it is about what is asked, it is the answer.
    fn take_answer_beside(&mut self, saved: &Saved) {
        let i = saved.i;
        let Some(clash) = self.clash.as_mut().filter(|c| !c.names[i].is_empty()) else {
            return;
        };
        let with = |text: &str| along(i, text, &saved.before, &saved.now);
        clash.names[i].retain(|name| !saved.touches(name));
        let theirs = clash.files[i].as_deref().map(with).unwrap_or_default();
        clash.files[i] = Some(theirs.clone());
        clash.was[i] = with(&clash.was[i]);
        let is_answered = clash.names[i].is_empty();
        let mut files = [self.text.clone(), self.drawing.clone()];
        files[i] = with(&files[i]);
        match i {
            0 => self.saved = theirs,
            _ => self.saved_drawing = theirs,
        }
        if is_answered {
            self.asks_no_more(i);
        } else {
            self.tell_whom();
        }
        self.turn_into(files);
    }

    /// Finds the windows where the person has saved what is asked about.
    fn tell_whom(&mut self) {
        let Some(clash) = &mut self.clash else { return };
        let mut asks = super::elsewhere::Asks::new();
        for (i, names) in clash.names.iter().enumerate() {
            let of = |s: &&Saved| s.i == i;
            for name in names {
                let all = || self.saves.iter().rev().filter(of);
                let last = all().find(|s| s.touches(name)).or(all().next());
                if let Some(s) = last.filter(|s| s.from != self.place.number) {
                    asks.entry(s.from).or_default().push(name.clone());
                }
            }
        }
        clash.asks = asks;
    }

    /// The files that the agent was given, with all that the person has saved since. None if the two cannot be told apart.
    pub fn before_agent(&self) -> Option<[String; 2]> {
        self.watched.as_ref()?.ended().before
    }

    pub fn is_watched(&self) -> bool {
        self.watched.is_some()
    }

    /// The person wants these two files and nothing else, in place of those that were on the disk before. An agent at
    /// work goes on from them. That is no save of the person, so what the agent knew counts as changed along with it, and
    /// what it did not know is still missed when it goes.
    pub(super) fn agree(&mut self, was: &[String; 2]) {
        let now = self.on_disk().map(String::clone);
        let knows = match &self.watched {
            Some(watched) => Some(&watched.knows),
            None => self.agent_knows.as_ref(),
        };
        let knows = knows.map(|k| changed_along(k, was, &now));
        match &mut self.watched {
            Some(watched) => *watched = Watched::new(now.each_ref(), knows),
            None => self.agent_knows = knows,
        }
    }

    /// This file has come. Gives it with all that the person has saved meanwhile, and None if the person has to decide.
    pub(super) fn with_saved(&mut self, i: usize, theirs: String) -> Option<String> {
        let Some(watched) = &mut self.watched else {
            return Some(theirs);
        };
        watched.knows[i].clone_from(&theirs);
        let (text, names, without) = match watched.came(i, &theirs) {
            Came::Broken => {
                watched.broken[i] = true;
                return Some(theirs);
            }
            Came::Both(names) => {
                self.ask_about(i, theirs, names);
                return None;
            }
            Came::Whole(without) => (theirs, vec![], without),
            Came::Back(text, names, without) => {
                // Whoever has written once more in this moment is heard with the next look.
                let same = std::fs::read(&self.files()[i]).is_ok_and(|b| b == theirs.as_bytes());
                if !same || self.write(i, &text).is_err() {
                    self.ask_about(i, theirs, names);
                    return None;
                }
                // This change of the file is not news.
                let now = self.stamps()[i];
                (self.seen[i], self.taken[i]) = (now, now);
                (text, names, without)
            }
        };
        let watched = self.watched.as_mut()?;
        watched.mine[i].clone_from(&text);
        watched.broken[i] = false;
        match i {
            0 => watched.data = without.0,
            _ => watched.drawing = without.1,
        }
        // The question was about an older file, and this one answers it.
        if self.asks_about(i) {
            self.asks_no_more(i);
        }
        if !names.is_empty() {
            let old = self.told.take().map(|t| t + ", ").unwrap_or_default();
            self.told = Some(old + &few(&names));
        }
        Some(text)
    }

    /// The window keeps what the person has, and the disk has the other one.
    fn ask_about(&mut self, i: usize, theirs: String, mut names: Vec<String>) {
        let mut was = self.on_disk()[i].clone();
        // It was asked already about what was saved in another window, and that has to be in one of the two versions.
        let asked = self.clash.as_mut().filter(|c| c.names[i].is_empty());
        if let Some(saved) = asked.and_then(|c| c.files[i].take()) {
            let more = changed_names(i, &was, &saved);
            let more: Vec<String> = more.into_iter().filter(|n| !names.contains(n)).collect();
            names.extend(more);
            self.change(along(i, &saved, &was, &self.text));
            was = saved;
        }
        let clash = self.clash.get_or_insert_default();
        if clash.files[i].replace(theirs.clone()).is_none() {
            clash.was[i] = was;
        }
        clash.names[i] = names;
        self.tell_whom();
        // The other windows hear of it also if this one has asked about the same before.
        self.question.is_new();
        match i {
            0 => self.saved = theirs,
            _ => self.saved_drawing = theirs,
        }
        // A crash while the question stands there takes neither of the two.
        let aside = self.to_put_aside();
        self.aside.write(aside);
    }

    /// The agent is done, was stopped or is gone.
    pub fn watch_ends(&mut self) -> Ended {
        self.look_now();
        let Some(watched) = self.watched.take() else {
            return Ended::default();
        };
        let (ended, changed) = (watched.ended(), watched.changed());
        self.agent_knows = Some(watched.knows);
        let broken = watched.broken;
        let [data, drawing] = watched.mine;
        // It may have left a file that cannot be read, in place of one that the person has saved.
        let theirs = self.on_disk().map(String::clone);
        let mut new = [self.text.clone(), self.drawing.clone()];
        let [a, b] = [0, 1].map(|i| broken[i] && changed[i] && new[i] == theirs[i]);
        if a {
            new[0] = data;
        }
        if b {
            new[1] = drawing;
        }
        if a || b {
            self.turn_into(new);
            for (i, text) in theirs.into_iter().enumerate() {
                if [a, b][i] {
                    self.ask_about(
                        i,
                        text,
                        vec!["everything, and its file has a mistake".into()],
                    );
                }
            }
        }
        self.hears_no_more();
        ended
    }

    /// Answers a clash: `mine` keeps what is in the window, otherwise the files on the disk are taken.
    pub fn settle_clash(&mut self, mine: bool) {
        let Some(clash) = self.clash.take() else {
            return;
        };
        let (files, about) = (clash.files.clone(), clash.about());
        let [data, drawing] = files;
        if let Some(text) = &data {
            self.saved.clone_from(text);
        }
        if !mine {
            let before = [self.text.clone(), self.drawing.clone()];
            if let Some(watched) = &mut self.watched {
                // Taking back the work of the agent later does not take what was saved up to here.
                watched.from = watched.ended().before;
            }
            for (i, text) in [&data, &drawing].into_iter().enumerate() {
                if let (Some(watched), Some(text)) = (&mut self.watched, text) {
                    watched.agreed(i, text);
                }
            }
            self.turn_into([
                data.unwrap_or_else(|| before[0].clone()),
                drawing.unwrap_or_else(|| before[1].clone()),
            ]);
            self.tell(before);
        } else if about.is_some() {
            // It was saved already.
            self.save();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: &str = "[bones]\narm = [\"body\", [10, 20]]\nhead = [\"body\", [10, 5]]\n\n[walk]\nlength = 1\n\n[clip.wave]\nlength = 1.0\n";
    const NOD: &str = "\n[clip.nod]\nlength = 1\nhead = [[0, 0], [1, 4]]\n";

    fn came(mine: &str, theirs: &str) -> Came<Vec<Said>> {
        data_came(&[said(DATA).unwrap()], mine, theirs)
    }

    /// The file with what was missing, and what that was.
    fn back(mine: &str, theirs: &str) -> (String, Vec<String>) {
        let Came::Back(text, names, without) = came(mine, theirs) else {
            panic!("nothing was missing");
        };
        // The same old file once more is mended in the same way.
        let Came::Back(again, ..) = data_came(&without, &text, theirs) else {
            panic!("nothing was missing the second time");
        };
        assert_eq!(said(&again), said(&text));
        assert!(matches!(
            data_came(&without, &text, &text),
            Came::Whole(w) if w == without
        ));
        (text, names)
    }

    fn both(mine: &str, theirs: &str) -> Vec<String> {
        match came(mine, theirs) {
            Came::Both(names) => names,
            _ => panic!("nobody was asked"),
        }
    }

    #[test]
    fn what_an_older_file_leaves_out_is_put_back() {
        let theirs = DATA.replace("[10, 5]", "[10, 6]");
        // A clip, with its comments, also where the lines end as on Windows.
        let mine = format!("{DATA}{}", NOD.replace("\nlength", "\n# mine\nlength"));
        let (text, names) = back(&mine, &theirs);
        assert_eq!(text, mine.replace("[10, 5]", "[10, 6]"));
        assert_eq!(names, ["nod"]);
        let (text, _) = back(&mine, &theirs.replace('\n', "\r\n"));
        assert!(text.contains("[10, 6]") && text.contains("\r\n\r\n[clip.nod]"));
        // Two with one name.
        let other = format!("{theirs}{}", NOD.replace("[1, 4]", "[1, 9]"));
        let (text, names) = back(&mine, &other);
        assert!(text.starts_with(&other) && text.contains("\n[clip.nod_2]\n# mine\n"));
        assert_eq!(names, ["nod as nod_2"]);
        // One value, a new one, and one that went.
        let (text, names) = back(&DATA.replace("[10, 20]", "[11, 20]"), &theirs);
        assert_eq!(text, theirs.replace("[10, 20]", "[11, 20]"));
        assert_eq!(names, ["the joint arm"]);
        let (text, _) = back(
            &DATA.replace("length = 1\n", "length = 1\nhead = 3\n"),
            &theirs,
        );
        assert_eq!(
            text,
            theirs.replace("length = 1\n", "length = 1\nhead = 3\n")
        );
        let gone = DATA.replace("arm = [\"body\", [10, 20]]\n", "");
        let (text, _) = back(&gone, &theirs);
        assert_eq!(text, gone.replace("[10, 5]", "[10, 6]"));
        let (text, names) = back(&DATA.replace("[clip.wave]\nlength = 1.0\n", ""), &theirs);
        assert!(!text.contains("wave") && text.contains("[10, 6]"));
        assert_eq!(names, ["wave deleted"]);
    }

    /// The person saves more than once, and the agent has read the file after one of those.
    #[test]
    fn what_was_saved_last_counts_whichever_file_the_agent_has_read() {
        let moved = |to: &str| DATA.replace("[10, 20]", to);
        let nod = format!("{DATA}{NOD}");
        let none = DATA.replace("[clip.wave]\nlength = 1.0\n", "");
        let agent = |text: &str| text.replace("[10, 5]", "[10, 6]");
        for (saved, name) in [
            // Changed and back, and changed twice.
            ([&moved("[11, 20]"), DATA], "the joint arm"),
            ([&moved("[11, 20]"), &moved("[12, 20]")], "the joint arm"),
            // Added and taken out, added and changed, taken out and put back.
            ([&nod, DATA], "nod deleted"),
            ([&nod, &nod.replace("[1, 4]", "[1, 9]")], "[nod] head"),
            ([&none, DATA], "wave"),
        ] {
            let mut watched = Watched::new([&DATA.into(), &String::new()], None);
            for text in saved {
                watched.saved(0, text, 0);
            }
            let [first, last] = saved;
            let Came::Back(text, names, less) = data_came(&watched.data, last, &agent(first))
            else {
                panic!("{name} was not missing");
            };
            assert_eq!(said(&text), said(&agent(last)), "{name}");
            assert_eq!(names, [name]);
            assert!(less.contains(&said(&agent(DATA)).unwrap()));
            assert!(less.contains(&said(&agent(first)).unwrap()));
            let now = agent(last);
            assert!(matches!(
                data_came(&watched.data, last, &now),
                Came::Whole(_)
            ));
        }
        // A third place for the same joint is for the person to decide, also if theirs is where it was at first.
        let older = [DATA, &moved("[11, 20]")].map(|t| said(t).unwrap());
        let came = data_came(&older, DATA, &moved("[15, 20]"));
        assert!(matches!(came, Came::Both(names) if names == ["the joint arm"]));
        // The one of the agent has the name, and that of the person was saved twice.
        let other = nod.replace("[1, 4]", "[1, 9]");
        let older = [DATA, &nod].map(|t| said(t).unwrap());
        let theirs = nod.replace("[1, 4]", "[1, 7]");
        let Came::Back(text, _, less) = data_came(&older, &other, &theirs) else {
            panic!("nothing was missing");
        };
        assert!(text.starts_with(&theirs) && text.contains("[clip.nod_2]"));
        assert_eq!(less[0], said(&theirs).unwrap());
    }

    #[test]
    fn what_went_with_the_next_message_has_a_name() {
        let sent = format!("{DATA}{NOD}").replace("[10, 20]", "[11, 20]");
        let gone = |now: &str| data_gone(DATA, &sent, &said(now).unwrap());
        assert_eq!(gone(DATA), ["the joint arm", "nod"]);
        // Another place, and another nod, are work on what was there.
        let other = sent.replace("[11, 20]", "[12, 20]");
        assert!(gone(&other.replace("[1, 4]", "[1, 9]")).is_empty());
        let sun = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 90 90\"><path id=\"sun\" d=\"M1 1h9v9z\"/></svg>";
        let star = sun.replace("</svg>", "<path id=\"star\" d=\"M5 5h9v9z\"/></svg>");
        assert_eq!(drawing_gone(sun, &star, sun), ["star"]);
        assert!(drawing_gone(sun, &star, &star.replace("M1 1", "M2 2")).is_empty());
        assert!(drawing_gone(&star, &star, sun).is_empty());
    }

    #[test]
    fn what_is_still_there_makes_no_noise() {
        let mine = format!("{DATA}{NOD}").replace("[10, 20]", "[11, 20]");
        for theirs in [
            // Something else, in other spaces, in another order, and with numbers in another form.
            mine.replace("[10, 5]", "[10, 6]"),
            mine.replace(" = ", "=").replace("[11, 20]", "[11.0, 20.0]"),
            format!("{NOD}{}", mine.replace(NOD, "")),
            // The person has not touched this.
            mine.replace("[clip.wave]\nlength = 1.0\n", ""),
            format!("{mine}body = 1\n"),
        ] {
            assert!(matches!(came(&mine, &theirs), Came::Whole(_)), "{theirs}");
        }
    }

    #[test]
    fn a_person_decides_where_both_have_changed_the_same() {
        let mine = DATA.replace("[10, 20]", "[11, 20]");
        let other = DATA.replace("[10, 20]", "[12, 20]");
        assert_eq!(both(&mine, &other), ["the joint arm"]);
        let none = DATA.replace("arm = [\"body\", [10, 20]]\n", "");
        assert_eq!(both(&mine, &none), ["the joint arm"]);
        assert_eq!(both(&none, &other), ["the joint arm"]);
        assert_eq!(both(&mine, ""), ["the joint arm"]);
        let longer = DATA.replace("length = 1.0", "length = 2.0");
        let gone = DATA.replace("[clip.wave]\nlength = 1.0\n", "");
        assert_eq!(both(&gone, &longer), ["wave"]);
        assert_eq!(both(&longer, &gone), ["[wave] length"]);
        // Written in a way that lines do not help with.
        let inline = "bones = { arm = [\"body\", [10, 20]], head = [\"body\", [10, 5]] }\nwalk = { length = 1 }\nclip = { wave = { length = 1.0 } }\n";
        let added = DATA.replace("[10, 5]]\n", "[10, 5]]\nleg = [\"body\", [1, 1]]\n");
        assert_eq!(both(&added, inline), ["the joint leg"]);
        assert!(matches!(came(&mine, "[bones"), Came::Broken));
    }

    #[test]
    fn a_file_that_an_agent_still_fills_is_left_to_it() {
        use std::io::Write;
        let folder = format!("bonekit-fills-{}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        let _ = crate::own::remove(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let place = folder.join("character.toml");
        std::fs::write(&place, DATA).unwrap();
        std::fs::write(folder.join("drawing.svg"), "<svg/>").unwrap();
        let mut document = Document::open(&folder, &eframe::egui::Context::default());
        document.watch();
        document.edit(format!("{DATA}{NOD}"));
        document.save();
        let mut file = std::fs::File::create(&place).unwrap();
        document.look_now();
        let theirs = DATA.replace("length = 1\n", "length = 2\n");
        file.write_all(theirs.as_bytes()).unwrap();
        drop(file);
        document.look_now();
        document.watch_ends();
        let now = std::fs::read_to_string(&place).unwrap();
        assert_eq!(said(&now), said(&format!("{theirs}{NOD}")), "{now}");
        assert!(document.text == now && document.clash.is_none());
        crate::own::remove(&folder).unwrap();
    }

    /// The window with the agent looks seldom when it is behind others, so several things have come when it does.
    #[test]
    fn saves_of_another_window_are_told_from_the_work_of_the_agent() {
        let folder = format!("bonekit-saves-{}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        let _ = crate::own::remove(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let place = folder.join("character.toml");
        std::fs::write(&place, DATA).unwrap();
        std::fs::write(folder.join("drawing.svg"), "<svg/>").unwrap();
        let ctx = eframe::egui::Context::default();
        let [mut first, mut second] = [(); 2].map(|()| Document::open(&folder, &ctx));
        first.watch();
        first.edit(format!("{DATA}{NOD}"));
        first.save();
        // The agent works on, the person saves twice on top of that in the other window, and the agent writes the file
        // that it knows.
        let agent = |text: &str| text.replace("length = 1.0", "length = 3.0");
        std::fs::write(&place, agent(&format!("{DATA}{NOD}"))).unwrap();
        second.look_now();
        for to in ["[11, 20]", "[12, 20]"] {
            let text = std::fs::read_to_string(&place).unwrap();
            second.edit(text.replace("[10, 20]", to).replace("[11, 20]", to));
            second.save();
        }
        std::fs::write(&place, agent(DATA).replace("[10, 5]", "[10, 6]")).unwrap();
        let ended = first.watch_ends();
        let want = format!("{DATA}{NOD}").replace("[10, 20]", "[12, 20]");
        let now = std::fs::read_to_string(&place).unwrap();
        assert_eq!(
            said(&now),
            said(&agent(&want).replace("[10, 5]", "[10, 6]"))
        );
        assert!(first.text == now && first.clash.is_none());
        // What goes back with the work of the agent is only that.
        assert_eq!(said(&ended.before.unwrap()[0]), said(&want));
        // Nobody writes there any more, and nothing is left.
        second.look_now();
        second.edit(now.replace("[12, 20]", "[10, 20]"));
        second.save();
        let left = crate::settings::beside_lock(&first.path, 0, "saves").unwrap();
        assert!(!left.exists());
        crate::own::remove(&folder).unwrap();
    }

    #[test]
    fn a_drawing_goes_shape_by_shape() {
        let draw = |a: &str, b: &str, more: &str| {
            format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 90 90\">\n<style>.skin {{ fill: {a}; }}</style>\n<circle id=\"sun\" class=\"skin\" r=\"9\" cx=\"{b}\"/>\n<rect id=\"box\" width=\"9\" height=\"9\"/>{more}\n</svg>\n"
            )
        };
        let base = draw("#ff0000", "1", "");
        let star = "\n<path id=\"star\" d=\"M1 1h9v9z\"/>";
        let mine = draw("#ff0000", "2", star);
        let blue = |text: &str| text.replace("<rect", "<rect fill=\"#0000ff\"");
        // From the file as it is now, and from an older one.
        assert!(matches!(
            drawing_came(std::slice::from_ref(&base), &mine, &blue(&mine)),
            Came::Whole(w) if w == [blue(&base)]
        ));
        let Came::Back(text, names, without) =
            drawing_came(std::slice::from_ref(&base), &mine, &blue(&base))
        else {
            panic!("nothing was missing");
        };
        assert_eq!((text, names.len()), (blue(&mine), 2));
        assert_eq!(without, [blue(&base)]);
        // A shape that was deleted stays away.
        let none = mine.replace("<rect id=\"box\" width=\"9\" height=\"9\"/>", "");
        let dot = base.replace("</svg>", "<path id=\"dot\" d=\"M5 5h9v9z\"/></svg>");
        let Came::Back(text, ..) = drawing_came(std::slice::from_ref(&base), &none, &dot) else {
            panic!("nothing was missing");
        };
        assert!(!text.contains("box") && text.contains("dot") && text.contains("star"));
        // The same shape, the same colour, and a shape that is gone here and another one there.
        for (mine, theirs) in [
            (&mine, draw("#ff0000", "3", "")),
            (&draw("#00ff00", "1", ""), draw("#0000ff", "1", "")),
            (&none, blue(&base)),
        ] {
            let came = drawing_came(std::slice::from_ref(&base), mine, &theirs);
            assert!(matches!(came, Came::Both(names) if names.len() == 1));
        }
        // Saved more than once: the star was there for a while or has changed, and the sun and its colour were elsewhere.
        for (first, last) in [
            (&mine, &base),
            (&mine, &draw("#ff0000", "3", &star.replace("h9", "h5"))),
            (&draw("#00ff00", "1", ""), &base),
            (&draw("#00ff00", "1", ""), &draw("#0000ff", "1", "")),
        ] {
            let older = [base.clone(), first.clone()];
            let Came::Back(text, ..) = drawing_came(&older, last, &blue(first)) else {
                panic!("nothing was missing");
            };
            let (text, want) = (text, blue(last));
            let [a, b] = [&text, &want].map(|t| Scene::read(t, None).unwrap());
            let changed = bonekit_core::changes((&text, &a), (&want, &b));
            assert!(changed.iter().all(Vec::is_empty));
            assert!(colours::between(&text, &want).is_empty());
            let third = draw("#123456", "7", "");
            assert!(matches!(drawing_came(&older, last, &third), Came::Both(_)));
        }
        let other = draw("#ff0000", "1", &star.replace("h9", "h5"));
        assert!(
            matches!(drawing_came(std::slice::from_ref(&base), &mine, &other), Came::Both(n) if n == ["star"])
        );
        assert!(matches!(
            drawing_came(std::slice::from_ref(&base), &mine, "<svg"),
            Came::Broken
        ));
    }
}

#[cfg(test)]
mod two_windows;
