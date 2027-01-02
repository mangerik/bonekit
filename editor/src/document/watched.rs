//! What a person saves while an agent works on the same files. The agent may write a whole file from the copy that it has
//! read before, and then that would be gone. So each file that comes is held against what was saved meanwhile: what the
//! agent has only left out is put back, and where both have changed the same thing the person is asked.

use std::collections::{BTreeMap, BTreeSet};

use bonekit_core::Scene;
use toml::{Table, Value};

use super::fits::{self, Files};
use super::request::{free_name, joined};
use super::{Document, FILES};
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
    /// Both have changed the same.
    Both(Parted<B>),
    /// It cannot be read.
    Broken,
}

/// Two versions of a file. Each has all that only one side has changed, so they differ only in what is named.
struct Parted<B> {
    names: Vec<String>,
    mine: String,
    theirs: String,
    /// What `mine` would be if less had been saved.
    less: B,
}

/// The same as the person is asked about it.
pub struct Sides {
    pub(super) names: Vec<String>,
    pub(super) mine: String,
    theirs: String,
    /// What the file says while the person is asked.
    disk: String,
    /// That of the person was saved already, while an agent was at work.
    pub(super) saved: bool,
    /// Each version is whole, and with both changes in it the character could not be built.
    pub(super) unfit: bool,
    less: Less,
}

/// `Watched::data` or `Watched::drawing`.
type Less = (Vec<Said>, Vec<String>);

impl<B> Came<B> {
    fn map<C>(self, less: impl FnOnce(B) -> C) -> Came<C> {
        match self {
            Came::Whole(b) => Came::Whole(less(b)),
            Came::Back(text, names, b) => Came::Back(text, names, less(b)),
            Came::Both(p) => Came::Both(Parted {
                names: p.names,
                mine: p.mine,
                theirs: p.theirs,
                less: less(p.less),
            }),
            Came::Broken => Came::Broken,
        }
    }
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

/// `text` with this entry, or this whole section, as `mine` has it.
pub(super) fn with_own(
    text: &str,
    mine: &str,
    section: &str,
    name: Option<&str>,
) -> Option<String> {
    let (there, own) = (block(text, section), block(mine, section));
    if let (Some(_), Some(_), Some(name)) = (there, own, name) {
        return with_entry(text, mine, section, name);
    }
    let mut out = text.to_string();
    let own = own.map(|(_, lines)| lines);
    match (there, own) {
        (Some((start, lines)), _) => {
            out.replace_range(start..start + lines.len(), own.unwrap_or_default());
        }
        (None, Some(own)) => append(&mut out, own),
        (None, None) => {}
    }
    Some(out)
}

/// All that differs between two versions of a file, as a person reads it.
fn differ(i: usize, one: &str, other: &str) -> Vec<String> {
    let mut out = BTreeSet::new();
    if i == 1 {
        let [a, b] = [one, other].map(|t| bonekit_core::drawings(t).unwrap_or_default());
        let all = a.keys().chain(b.keys());
        out.extend(all.filter(|id| a.get(*id) != b.get(*id)).cloned());
        out.extend(colours::between(one, other).into_iter().map(|c| c.0));
    } else {
        let [a, b] = [one, other].map(|t| said(t).unwrap_or_default());
        for section in a.keys().chain(b.keys()) {
            match (a.get(section), b.get(section)) {
                (Some(a), Some(b)) => {
                    let all = a.keys().chain(b.keys());
                    let all = all.filter(|n| a.get(*n) != b.get(*n));
                    out.extend(all.map(|n| shown(section, Some(n))));
                }
                _ => _ = out.insert(shown(section, None)),
            }
        }
    }
    if out.is_empty() {
        out.insert("the whole file".into());
    }
    out.into_iter().collect()
}

/// Two versions that nobody could join.
fn apart<B>(i: usize, mine: &str, theirs: &str, less: B) -> Parted<B> {
    Parted {
        names: differ(i, mine, theirs),
        mine: mine.into(),
        theirs: theirs.into(),
        less,
    }
}

/// character.toml with what was changed in it since `base` and with what has come, or the two versions of it.
pub(super) fn beside(base: &str, mine: &str, theirs: &str) -> Result<String, Box<Sides>> {
    let [old, own, now] = [base, mine, theirs].map(said);
    let parted = match old {
        // They differ only in what says nothing to the editor.
        _ if own.is_some() && own == now => apart(0, mine, theirs, vec![]),
        Some(old) => match data_came(&[old], mine, theirs) {
            Came::Whole(_) => return Ok(theirs.into()),
            Came::Back(text, ..) => return Ok(text),
            Came::Both(parted) => parted,
            Came::Broken => apart(0, mine, theirs, vec![]),
        },
        None => apart(0, mine, theirs, vec![]),
    };
    Err(Box::new(Sides {
        names: parted.names,
        mine: parted.mine,
        theirs: parted.theirs,
        disk: theirs.into(),
        saved: false,
        unfit: false,
        less: Default::default(),
    }))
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
    let mut missing = vec![];
    // By section, and by name if the rest of it is joined.
    let mut both: Vec<(&String, Option<&String>)> = vec![];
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
                        both.push((section, None));
                        continue;
                    }
                };
                let Some((_, lines)) = block(mine, section) else {
                    both.push((section, None));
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
                    None => both.push((section, None)),
                }
            }
            (Some(was), Some(is), has) => {
                let names: BTreeSet<&String> = was.keys().chain(is.keys()).collect();
                for name in names.into_iter().filter(|n| was.get(*n) != is.get(*n)) {
                    let (before, mine_is) = (was.get(name), is.get(name));
                    let Some(has) = has else {
                        both.push((section, Some(name)));
                        continue;
                    };
                    let now = has.get(name);
                    if now == mine_is {
                        continue;
                    }
                    let new = with_entry(&out, mine, section, name).filter(|_| now == before);
                    let Some(new) = new else {
                        both.push((section, Some(name)));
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
    let less = |want: &Said| -> Vec<Said> {
        let all = older.iter().map(|o| without(want, &own, o, &renamed));
        all.collect()
    };
    // TOML has many ways to write a thing. Where the lines did not become what they should, a person decides about all.
    let whole = || Came::Both(apart(0, mine, theirs, older.to_vec()));
    if both.is_empty() && missing.is_empty() {
        return Came::Whole(less(&want));
    }
    // Of a file without anything in it nobody has made a part.
    if now.is_empty() && !base.is_empty() || said(&out).as_ref() != Some(&want) {
        return whole();
    }
    if both.is_empty() {
        return Came::Back(out, missing, less(&want));
    }
    let mut with_mine = out.clone();
    for (section, name) in &both {
        let name = name.filter(|_| want.contains_key(*section));
        let Some(new) = with_own(&with_mine, mine, section, name.map(|n| &n[..])) else {
            return whole();
        };
        with_mine = new;
        let is = own.get(*section);
        match (want.get_mut(*section), name) {
            (Some(all), Some(name)) => match is.and_then(|is| is.get(name)) {
                Some(v) => _ = all.insert(name.clone(), v.clone()),
                None => _ = all.remove(name),
            },
            _ => match is {
                Some(is) => _ = want.insert((*section).clone(), is.clone()),
                None => _ = want.remove(*section),
            },
        }
    }
    if said(&with_mine).as_ref() != Some(&want) {
        return whole();
    }
    let names = both.iter().map(|(s, n)| shown(s, n.map(|n| &n[..])));
    Came::Both(Parted {
        names: names.collect(),
        mine: with_mine,
        theirs: out,
        less: less(&want),
    })
}

/// The same for the drawing, shape by shape.
fn drawing_came(older: &[String], mine: &str, theirs: &str) -> Came<Vec<String>> {
    let join = |a: &str, b: &str, c: &str| joined(a, b, c, bonekit_core::merge);
    let Ok(now) = Scene::read(theirs, None) else {
        return Came::Broken;
    };
    let (mut new, mut both) = (theirs.to_string(), BTreeSet::new());
    // The same, but what both have changed is as in `theirs`.
    let mut other = theirs.to_string();
    // What the agent has started from is one of these, and the changes since each of them come into its file. The newest
    // goes first, or a shape that was added and then changed would be there twice.
    for base in older.iter().rev().filter(|o| *o != mine) {
        let (Some((next, _)), Some((next_other, _)), Some((_, kept)), Some((_, more))) = (
            join(base, mine, &new),
            join(base, &other, mine),
            join(base, mine, theirs),
            join(base, theirs, mine),
        ) else {
            return Came::Broken;
        };
        (new, other) = (next, next_other);
        both.extend(kept.into_iter().chain(more));
        let [own, others] = [mine, theirs].map(|to| colours::between(base, to));
        let own = own.into_iter();
        let clash = own.filter(|(name, v)| others.iter().any(|o| o.0 == *name && o.1 != *v));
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
    let less = |text: &str| -> Vec<String> {
        let all = older.iter().map(|o| match join(mine, o, text) {
            Some((text, _)) => text,
            None => o.clone(),
        });
        all.collect()
    };
    let (Ok(scene), Ok(_)) = (Scene::read(&new, None), Scene::read(&other, None)) else {
        return Came::Both(apart(1, mine, theirs, older.to_vec()));
    };
    let parted = |names: Vec<String>| Parted {
        names,
        mine: new.clone(),
        theirs: other.clone(),
        less: less(&new),
    };
    if !both.is_empty() {
        return Came::Both(parted(both.into_iter().collect()));
    }
    let [back, gone] = bonekit_core::changes((&new, &scene), (theirs, &now));
    let whole = back.is_empty() && gone.is_empty();
    let text = if whole { theirs } else { &new };
    if whole {
        return Came::Whole(less(text));
    }
    let back = back.iter().map(|i| &scene.elements[*i]);
    let gone = gone.iter().map(|i| &now.elements[*i]);
    // A shape that is new on both sides and looks different on each has nothing that both started from.
    let differs = |id: &String| gone.clone().any(|e| e.id.as_ref() == Some(id));
    let new_ids = back.clone().filter_map(|e| e.id.clone());
    let both: Vec<String> = new_ids
        .filter(|id| !old.iter().all(|o| o.contains_key(id)) && differs(id) && !known(id))
        .collect();
    if !both.is_empty() {
        return Came::Both(parted(both));
    }
    let names: BTreeSet<String> = back.chain(gone).map(|e| e.name.clone()).collect();
    let less = less(&new);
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
    fn new(files: [&String; 2], knows: Option<[String; 2]>) -> Watched {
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

    /// The person has saved this, and the agent may still have the one before.
    pub(super) fn saved(&mut self, i: usize, text: &str) {
        let old = std::mem::replace(&mut self.mine[i], text.into());
        self.broken[i] = false;
        match i {
            0 => {
                let new = said(&old).filter(|old| !self.data.contains(old));
                self.data.extend(new);
            }
            _ if !self.drawing.contains(&old) => self.drawing.push(old),
            _ => {}
        }
    }

    /// What this file does to what the person has saved, and to `text` if that is in the window and not saved yet.
    fn came(&self, i: usize, text: &str, theirs: &str) -> Came<Less> {
        let mine = &self.mine[i];
        if i == 0 {
            let mut older = self.data.clone();
            older.extend(said(mine).filter(|_| mine != text));
            return data_came(&older, text, theirs).map(|data| (data, vec![]));
        }
        let mut older = self.drawing.clone();
        older.extend((mine != text).then(|| mine.clone()));
        drawing_came(&older, text, theirs).map(|drawing| (vec![], drawing))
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

    /// The person has this from now on, with less in it than was saved. What is left of that may still be missed.
    fn refused(&mut self, i: usize, text: &str) {
        let own = &self.mine[i];
        if i == 0 {
            let [now, own] = [text, own].map(|t| said(t).unwrap_or_default());
            for older in &mut self.data {
                *older = without(&now, &own, older, &BTreeMap::new());
            }
            return;
        }
        for older in &mut self.drawing {
            if let Some((less, _)) = joined(own, older, text, bonekit_core::merge) {
                *older = less;
            }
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
            let files = [text, shapes];
            fits::holds(&files, [&self.mine, from]).then_some(files)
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
        self.says_it_works();
        // What another window has saved a moment ago is not its work.
        // shortcut: a save there that is being written in these milliseconds is taken for its work. If that is ever seen,
        // each save has to hold a lock too.
        self.look_now();
        let knows = self.agent_knows.take();
        self.watched = Some(Watched::new(self.on_disk(), knows));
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
        let emptied = self.is_being_filled();
        let Some(watched) = &mut self.watched else {
            return Some(theirs);
        };
        let mine = watched.mine[i].clone();
        watched.knows[i].clone_from(&theirs);
        // It was emptied just now to be filled, and that has not come.
        if theirs.is_empty() && emptied {
            watched.broken[i] = true;
            return Some(theirs);
        }
        let (text, names, without) = match watched.came(i, &mine, &theirs) {
            Came::Broken => {
                watched.broken[i] = true;
                return Some(theirs);
            }
            Came::Both(parted) => {
                // What is not saved yet is in both versions too.
                let shown = [&self.text, &self.drawing][i];
                // And what has come since the person was asked about that.
                let asked = self.clash.as_ref().and_then(|c| c.files[i].as_ref());
                let shown = asked.filter(|s| !s.saved).map_or(shown, |s| &s.mine);
                let parted = match watched.came(i, shown, &theirs) {
                    _ if *shown == mine => parted,
                    Came::Both(more) => more,
                    Came::Back(text, _, less) => Parted {
                        mine: text.clone(),
                        theirs: text,
                        less,
                        ..parted
                    },
                    Came::Whole(_) | Came::Broken => parted,
                };
                self.ask_about(i, theirs, parted);
                return None;
            }
            Came::Whole(without) => (theirs, vec![], without),
            Came::Back(text, names, without) => {
                // Whoever has written once more in this moment is heard with the next look.
                let same = std::fs::read(&self.files()[i]).is_ok_and(|b| b == theirs.as_bytes());
                if !same || self.write(i, &text).is_err() {
                    let parted = Parted {
                        names,
                        mine: text,
                        theirs: theirs.clone(),
                        less: without,
                    };
                    self.ask_about(i, theirs, parted);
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
        let asked = self.clash.as_ref().and_then(|c| c.files[i].as_ref());
        if asked.is_some_and(|sides| sides.saved) {
            // The question was about an older file, and this one answers it.
            match i {
                0 => self.saved = mine,
                _ => self.saved_drawing = mine,
            }
            self.asks_no_more(i);
        }
        if !names.is_empty() {
            let old = self.told.take().map(|t| t + ", ").unwrap_or_default();
            self.told = Some(old + &few(&names));
        }
        Some(text)
    }

    /// These files have come, and nothing has become of them yet. Where they go with what the person has changed, entry
    /// by entry, but not as a whole, the person is asked. Gives for each file whether it is in that question.
    pub(super) fn asks_if_unfit(&mut self, disk: &Files) -> [bool; 2] {
        let saves = |w: &&Watched| w.changed() != [false; 2];
        let watched = self.watched.as_ref().filter(saves);
        let here = [&self.text, &self.drawing];
        if watched.is_none() && (here == self.on_disk() || here == disk.each_ref()) {
            return [false; 2];
        }
        // What was asked about has more in it than the window: what had come by then.
        let asked = |i: usize| self.clash.as_ref()?.files[i].as_ref();
        let window = [0, 1].map(|i| match (watched, asked(i)) {
            (Some(_), Some(sides)) if !sides.saved => sides.mine.clone(),
            _ => here[i].clone(),
        });
        // While a question about one file stands, the other one in the window is further on, and only what was asked about
        // goes with it.
        let whole = [0, 1].map(|i| match asked(i) {
            Some(sides) if !sides.saved => sides.mine.clone(),
            _ => window[i].clone(),
        });
        // What is there as the person has saved it is not what the agent has: that may still count on something else.
        let theirs = [0, 1].map(|i| match watched {
            Some(w) if disk[i] == w.mine[i] => w.knows[i].clone(),
            _ => disk[i].clone(),
        });
        let base = [&self.saved, self.drawn_from()];
        // With that of the person where both have changed the same, and with the other one. A drawing that cannot be read
        // is left to what comes after this.
        let mut readable = true;
        let mut both = |own: &Files| -> Option<[Files; 2]> {
            let mut out = [own.clone(), own.clone()];
            for i in 0..2 {
                let came = match watched {
                    Some(w) if disk[i] == w.mine[i] => continue,
                    _ if theirs[i] == own[i] => continue,
                    Some(w) => match w.came(i, &own[i], &theirs[i]) {
                        Came::Whole(_) => Some([&theirs[i], &theirs[i]].map(String::clone)),
                        Came::Back(text, ..) => Some([text.clone(), text]),
                        Came::Both(p) => Some([p.mine, p.theirs]),
                        Came::Broken => None,
                    },
                    None if own[i] == *base[i] => Some([&theirs[i], &theirs[i]].map(String::clone)),
                    None if i == 0 => Some(match beside(base[0], &own[0], &theirs[0]) {
                        Ok(text) => [text.clone(), text],
                        Err(sides) => [sides.mine, sides.theirs],
                    }),
                    None => {
                        let join = |a, b| joined(base[1], a, b, bonekit_core::merge);
                        let ways = join(&own[1], &theirs[1]).zip(join(&theirs[1], &own[1]));
                        ways.map(|((mine, _), (theirs, _))| [mine, theirs])
                    }
                };
                match came {
                    Some([a, b]) => (out[0][i], out[1][i]) = (a, b),
                    None if i == 1 => readable = false,
                    None => return None,
                }
            }
            Some(out)
        };
        let Some(ways) = both(&window) else {
            return [false; 2];
        };
        let split = |own: &Files, [a, b]: &[Files; 2]| {
            let mut theirs = theirs.clone();
            if Scene::read(&theirs[1], None).is_err() {
                theirs[1].clone_from(&own[1]);
            }
            fits::apart(own, &theirs, [a, b])
        };
        let found = split(&whole, &ways).or_else(|| {
            // What is not saved yet may hide it, and the files get only what is saved.
            let saved = &watched.filter(|w| w.mine != window)?.mine;
            let [_, other] = split(saved, &both(saved)?)?;
            Some([ways[0].clone(), other])
        });
        let Some([mine, other]) = found else {
            return [false; 2];
        };
        let saved = watched.is_some();
        let own = said(&window[0]).unwrap_or_default();
        let less = |w: &Watched| -> Less {
            let now = said(&mine[0]).unwrap_or_default();
            let data = w.data.iter();
            let data = data.map(|o| without(&now, &own, o, &BTreeMap::new()));
            let drawing = w.drawing.iter().map(|o| {
                let text = joined(&window[1], o, &mine[1], bonekit_core::merge);
                text.map_or_else(|| o.clone(), |t| t.0)
            });
            (data.collect(), drawing.collect())
        };
        let less = watched.map(less).unwrap_or_default();
        let asks = [0, 1].map(|i| {
            let all = [here[i], &mine[i], &other[i]];
            (i == 0 || readable) && all.iter().any(|t| **t != disk[i])
        });
        for i in (0..FILES.len()).filter(|i| asks[*i]) {
            let names = match i {
                _ if mine[i] == other[i] => vec![],
                0 => fits::names(&mine[0], &other[0], shown),
                _ => differ(1, &mine[1], &other[1]),
            };
            self.clash.get_or_insert_default().files[i] = Some(Sides {
                names,
                mine: mine[i].clone(),
                theirs: other[i].clone(),
                disk: disk[i].clone(),
                saved,
                unfit: true,
                less: less.clone(),
            });
            if saved {
                match i {
                    0 => self.saved.clone_from(&disk[0]),
                    _ => self.saved_drawing.clone_from(&disk[1]),
                }
            }
            if let Some(watched) = &mut self.watched {
                if disk[i] != watched.mine[i] {
                    watched.knows[i].clone_from(&disk[i]);
                }
                if !saved {
                    watched.agreed(i, &disk[i]);
                }
            }
        }
        let aside = self.to_put_aside();
        self.aside.write(aside);
        asks
    }

    /// The agent has ended, its question still stands, and a file has changed once more. Both answers get what has come.
    /// Where that does not go, the window goes on with that of the person, not saved, and it meets what has come like any
    /// other change. Gives whether the question still stands.
    pub(super) fn asks_on(&mut self, disk: &Files) -> bool {
        let asked = self.clash.as_ref().filter(|c| c.is_about_saved());
        let Some(clash) =
            asked.filter(|_| self.watched.is_none() && self.on_disk() != disk.each_ref())
        else {
            return false;
        };
        let here = [&self.text, &self.drawing];
        // What is not saved yet is joined, and asked about, as it always is.
        let saved = |i: usize| clash.files[i].as_ref().filter(|sides| sides.saved);
        let [mine, theirs] = [true, false].map(|own| {
            [0, 1].map(|i| match saved(i) {
                Some(sides) if own => sides.mine.clone(),
                Some(sides) => sides.theirs.clone(),
                None => here[i].clone(),
            })
        });
        let base = [&self.saved, self.drawn_from()];
        let mut new = [mine.clone(), theirs.clone()];
        let mut names = [vec![], vec![]];
        let goes = (0..2).all(|i| {
            if disk[i] == *base[i] {
                return true;
            }
            let (own, other) = if i == 0 {
                let [own, other] = [&mine[0], &theirs[0]].map(|t| beside(base[0], t, &disk[0]));
                let own = own.unwrap_or_else(|sides| {
                    names[0] = sides.names;
                    sides.mine
                });
                (own, other.unwrap_or_else(|sides| sides.theirs))
            } else {
                let join = |a, b| joined(base[1], a, b, bonekit_core::merge);
                let ways = join(&mine[1], &disk[1]).zip(join(&disk[1], &theirs[1]));
                let Some(((own, kept), (other, _))) = ways else {
                    return false;
                };
                names[1] = kept;
                let other = saved(1).map_or_else(|| own.clone(), |_| other);
                (own, other)
            };
            (new[0][i], new[1][i]) = (own, other);
            true
        });
        if goes && new.iter().all(|files| fits::holds(files, [&mine, disk])) {
            let [mine, theirs] = new;
            let all = mine.into_iter().zip(theirs).zip(names).enumerate();
            for (i, ((mine, theirs), names)) in all {
                let sides = self.clash.as_mut().and_then(|c| c.files[i].as_mut());
                let Some(sides) = sides.filter(|sides| sides.saved) else {
                    continue;
                };
                let more = names.into_iter().filter(|n| !sides.names.contains(n));
                let more: Vec<String> = more.collect();
                sides.names.extend(more);
                (sides.mine, sides.theirs) = (mine, theirs);
                sides.disk.clone_from(&disk[i]);
                match i {
                    0 => self.saved.clone_from(&disk[0]),
                    _ => self.saved_drawing.clone_from(&disk[1]),
                }
            }
            return true;
        }
        self.clash = None;
        self.turn_into(mine);
        false
    }

    /// A question about files that did not go together is about both, so it is asked as a whole or not at all. Gives for
    /// each file whether that of the agent still has to come in, now that it is in no question.
    pub(super) fn no_more_unfit(&mut self, disk: &Files, asks: [bool; 2]) -> [bool; 2] {
        [0, 1].map(|i| {
            let sides = self.clash.as_ref().and_then(|c| c.files[i].as_ref());
            if asks[i] || !sides.is_some_and(|s| s.unfit && s.saved) {
                return false;
            }
            let Some(watched) = &self.watched else {
                return false;
            };
            let due = disk[i] != watched.mine[i];
            if !due {
                self.asks_no_more(i);
            }
            due
        })
    }

    /// The window keeps what the person has, and the disk has the other one.
    fn ask_about(&mut self, i: usize, theirs: String, parted: Parted<Less>) {
        self.clash.get_or_insert_default().files[i] = Some(Sides {
            names: parted.names,
            mine: parted.mine,
            theirs: parted.theirs,
            disk: theirs.clone(),
            saved: true,
            unfit: false,
            less: parted.less,
        });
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
        // Who emptied it has gone, and nobody fills it any more.
        if self.watched.is_some() && self.is_being_filled() {
            self.read_as_it_is();
        }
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
                    let parted = Parted {
                        names: vec!["everything, and its file has a mistake".into()],
                        mine: [&self.text, &self.drawing][i].clone(),
                        theirs: text.clone(),
                        less: (vec![said(&text).unwrap_or_default()], vec![text.clone()]),
                    };
                    self.ask_about(i, text, parted);
                }
            }
        }
        ended
    }

    /// Answers a clash: `mine` keeps what the person has of what is in question, otherwise that is as on the disk.
    pub fn settle_clash(&mut self, mine: bool) {
        let Some(clash) = self.clash.take() else {
            return;
        };
        let saves = clash.is_about_saved();
        let before = [self.text.clone(), self.drawing.clone()];
        let mut new = before.clone();
        if let Some(watched) = self.watched.as_mut().filter(|_| saves && !mine) {
            // Taking back the work of the agent later does not take what was saved up to here.
            watched.from = watched.ended().before;
        }
        for (i, sides) in clash.files.into_iter().enumerate() {
            let Some(sides) = sides else { continue };
            if let Some(watched) = self.watched.as_mut().filter(|_| sides.saved) {
                if mine {
                    watched.mine[i].clone_from(&sides.mine);
                    watched.broken[i] = false;
                    match i {
                        0 => watched.data = sides.less.0,
                        _ => watched.drawing = sides.less.1,
                    }
                } else if sides.unfit && sides.disk == watched.mine[i] {
                    // The agent has not written this file, and may still write it without what was saved.
                    watched.refused(i, &sides.theirs);
                } else {
                    watched.agreed(i, &sides.disk);
                }
            }
            new[i] = if mine { sides.mine } else { sides.theirs };
            match i {
                0 => self.saved = sides.disk,
                _ => self.saved_drawing = sides.disk,
            }
        }
        self.turn_into(new);
        if !mine {
            self.tell(before);
        }
        if saves && self.unsaved() {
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
            Came::Both(parted) => parted.names,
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
            saved.iter().for_each(|text| watched.saved(0, text));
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
        assert!(matches!(came, Came::Both(p) if p.names == ["the joint arm"]));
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
        // Of an emptied file everything is in question.
        assert_eq!(both(&mine, ""), ["bones", "walk", "wave"]);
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
            assert!(matches!(came, Came::Both(p) if p.names.len() == 1));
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
            matches!(drawing_came(std::slice::from_ref(&base), &mine, &other), Came::Both(p) if p.names == ["star"])
        );
        assert!(matches!(
            drawing_came(std::slice::from_ref(&base), &mine, "<svg"),
            Came::Broken
        ));
    }
}

#[cfg(test)]
mod windows;
