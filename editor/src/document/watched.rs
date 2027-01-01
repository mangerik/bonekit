//! What a person saves while an agent works on the same files. The agent may write a whole file from the copy that it has
//! read before, and then that would be gone. So each file that comes is held against what was saved meanwhile: what the
//! agent has only left out is put back, and where both have changed the same thing the person is asked.

use std::collections::{BTreeMap, BTreeSet};

use bonekit_core::Scene;
use toml::{Table, Value};

use super::request::{free_name, joined};
use super::{Clash, Document};
use crate::colours;
use crate::text::{NAMED, Outline};

/// What character.toml says, by section and name. Spaces, comments and the order say nothing.
type Said = BTreeMap<String, BTreeMap<String, Value>>;

/// Since the message was sent.
pub(super) struct Watched {
    /// What the files would say without what the person has saved since.
    data: Said,
    drawing: String,
    /// The files as they were last, with all of that in them.
    mine: [String; 2],
    /// What came last has a mistake, so nobody knows yet what is missing in it.
    broken: [bool; 2],
}

/// What a file that has come does to what the person has saved.
enum Came<B> {
    /// It is all there. With what the file would be without it.
    Whole(B),
    /// It was left out, and here it is again: the file, and the names of what was missing.
    Back(String, Vec<String>, B),
    /// Both have changed these.
    Both(Vec<String>),
    /// It cannot be read.
    Broken,
}

fn said(text: &str) -> Option<Said> {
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
fn block<'t>(text: &'t str, section: &str) -> Option<(usize, &'t str)> {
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

fn append(text: &mut String, block: &str) {
    let line = if text.contains("\r\n") { "\r\n" } else { "\n" };
    *text = format!("{}{line}{line}{block}{line}", text.trim_end());
}

/// `text` with this entry as `mine` has it, or without it if that has none.
fn with_entry(text: &str, mine: &str, section: &str, name: &str) -> Option<String> {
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

/// How a person reads it: "nod" for a clip, "[bones] head" for one entry.
fn shown(section: &str, name: Option<&str>) -> String {
    let own = NAMED.iter().find_map(|n| {
        let rest = section.strip_prefix(n)?;
        rest.strip_prefix('.')
    });
    match (own.unwrap_or(section), name) {
        (own, Some(name)) => format!("[{own}] {name}"),
        (own, None) => own.into(),
    }
}

/// `base` is what the file would say without what the person has saved, which `mine` has.
fn data_came(base: &Said, mine: &str, theirs: &str) -> Came<Said> {
    let (Some(own), Some(now)) = (said(mine), said(theirs)) else {
        return Came::Broken;
    };
    let (mut want, mut without) = (now.clone(), now.clone());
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
                without.remove(section);
                let whole = has.is_some_and(|has| is.iter().all(|(k, v)| has.get(k) == Some(v)));
                if whole {
                    continue;
                }
                let clip = section.strip_prefix("clip.");
                let (name, says) = match (has, clip) {
                    (None, _) => (section.clone(), shown(section, None)),
                    (Some(has), Some(clip)) => {
                        // The one of the agent has the name now, and the other gets one of its own.
                        without.insert(section.clone(), has.clone());
                        let known = |n: &str| {
                            let n = format!("clip.{n}");
                            want.contains_key(&n) || n != *section && own.contains_key(&n)
                        };
                        let free = free_name(clip, known);
                        let says = format!("{clip} as {free}");
                        (format!("clip.{free}"), says)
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
                without.insert(section.clone(), was.clone());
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
                    if let Some(all) = without.get_mut(section) {
                        match before {
                            Some(v) => all.insert(name.clone(), v.clone()),
                            None => all.remove(name),
                        };
                    }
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
    match () {
        () if !both.is_empty() => Came::Both(both),
        () if missing.is_empty() => Came::Whole(without),
        // TOML has many ways to write a thing. Where the lines did not become what they should, a person decides.
        () if said(&out).as_ref() != Some(&want) => Came::Both(missing),
        () => Came::Back(out, missing, without),
    }
}

/// The same for the drawing, shape by shape.
fn drawing_came(base: &str, mine: &str, theirs: &str) -> Came<String> {
    let join = |a: &str, b: &str, c: &str| joined(a, b, c, bonekit_core::merge);
    let Ok(now) = Scene::read(theirs, None) else {
        return Came::Broken;
    };
    let (Some((new, mut both)), Some((_, more))) =
        (join(base, mine, theirs), join(base, theirs, mine))
    else {
        return Came::Broken;
    };
    both.extend(more);
    let [own, other] = [mine, theirs].map(|to| colours::between(base, to));
    let colours = own
        .iter()
        .filter(|(name, v)| other.iter().any(|o| o.0 == *name && o.1 != *v));
    both.extend(colours.map(|c| c.0.clone()));
    both.sort();
    both.dedup();
    if !both.is_empty() {
        return Came::Both(both);
    }
    let Ok(scene) = Scene::read(&new, None) else {
        return Came::Both(vec!["the drawing".into()]);
    };
    let [back, gone] = bonekit_core::changes((&new, &scene), (theirs, &now));
    let whole = back.is_empty() && gone.is_empty();
    let has = if whole { theirs } else { &new };
    let without = join(mine, base, has).map_or_else(|| base.into(), |j| j.0);
    if whole {
        return Came::Whole(without);
    }
    let back = back.iter().map(|i| &scene.elements[*i]);
    let gone = gone.iter().map(|i| &now.elements[*i]);
    // A shape that is new on both sides and looks different on each has nothing that both started from.
    let old = bonekit_core::drawings(base).unwrap_or_default();
    let other = |id: &String| gone.clone().any(|e| e.id.as_ref() == Some(id));
    let new_ids = back.clone().filter_map(|e| e.id.clone());
    let both: Vec<String> = new_ids
        .filter(|id| !old.contains_key(id) && other(id))
        .collect();
    if !both.is_empty() {
        return Came::Both(both);
    }
    let names: BTreeSet<String> = back.chain(gone).map(|e| e.name.clone()).collect();
    Came::Back(new, names.into_iter().collect(), without)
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
    fn new([data, drawing]: [&String; 2]) -> Watched {
        Watched {
            data: said(data).unwrap_or_default(),
            drawing: drawing.clone(),
            mine: [data.clone(), drawing.clone()],
            broken: [false; 2],
        }
    }

    pub(super) fn saved(&mut self, i: usize, text: &str) {
        self.mine[i] = text.into();
        self.broken[i] = false;
    }

    /// From now on this is what both know.
    fn agreed(&mut self, i: usize, text: &str) {
        self.saved(i, text);
        match i {
            0 => self.data = said(text).unwrap_or_default(),
            _ => self.drawing = text.into(),
        }
    }
}

impl Document {
    /// An agent begins to work in the folder, and what it writes is seen at once. Everything is saved by now.
    pub fn watch(&mut self) {
        self.watched = Some(Watched::new(self.on_disk()));
    }

    pub fn is_watched(&self) -> bool {
        self.watched.is_some()
    }

    /// The person wants these two files and nothing else.
    pub(super) fn agree(&mut self) {
        if self.is_watched() {
            self.watch();
        }
    }

    /// This file has come. Gives it with all that the person has saved meanwhile, and None if the person has to decide.
    pub(super) fn with_saved(&mut self, i: usize, theirs: String) -> Option<String> {
        let Some(watched) = &mut self.watched else {
            return Some(theirs);
        };
        let mine = watched.mine[i].clone();
        // As one kind, with what is the file without the changes of the person.
        let came = match i {
            0 => match data_came(&watched.data, &mine, &theirs) {
                Came::Whole(data) => Came::Whole((data, String::new())),
                Came::Back(new, names, data) => Came::Back(new, names, (data, String::new())),
                Came::Both(names) => Came::Both(names),
                Came::Broken => Came::Broken,
            },
            _ => match drawing_came(&watched.drawing, &mine, &theirs) {
                Came::Whole(drawing) => Came::Whole((Said::new(), drawing)),
                Came::Back(new, names, d) => Came::Back(new, names, (Said::new(), d)),
                Came::Both(names) => Came::Both(names),
                Came::Broken => Came::Broken,
            },
        };
        let (text, names, without) = match came {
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
        watched.saved(i, &text);
        match i {
            0 => watched.data = without.0,
            _ => watched.drawing = without.1,
        }
        if let Some(clash) = &mut self.clash
            && clash.files[i].take().is_some()
        {
            // The question was about an older file, and this one answers it.
            let saved = [&mut self.saved, &mut self.saved_drawing];
            *saved.into_iter().nth(i)? = mine;
        }
        self.clash.take_if(|c| c.files.iter().all(Option::is_none));
        if !names.is_empty() {
            let old = self.told.take().map(|t| t + ", ").unwrap_or_default();
            self.told = Some(old + &few(&names));
        }
        Some(text)
    }

    /// The window keeps what the person has, and the disk has the other one.
    fn ask_about(&mut self, i: usize, theirs: String, names: Vec<String>) {
        let clash = self.clash.get_or_insert_default();
        let old = clash.about.take().unwrap_or_default();
        clash.about = Some(match old.is_empty() || clash.files[i].is_some() {
            true => few(&names),
            false => format!("{old}, {}", few(&names)),
        });
        clash.files[i] = Some(theirs.clone());
        match i {
            0 => self.saved = theirs,
            _ => self.saved_drawing = theirs,
        }
        // A crash while the question stands there takes neither of the two.
        let aside = self.to_put_aside();
        self.aside.write(aside);
    }

    /// The agent is done, was stopped or is gone.
    pub fn watch_ends(&mut self) {
        self.look_now();
        let Some(watched) = self.watched.take() else {
            return;
        };
        let broken = watched.broken;
        let [data, drawing] = watched.mine;
        if broken == [false; 2] {
            return;
        }
        // It has left a file that cannot be read, in place of one that the person has saved.
        let changed = [
            said(&data).is_some_and(|own| own != watched.data),
            drawing != watched.drawing,
        ];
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
    }

    /// Answers a clash: `mine` keeps what is in the window, otherwise the files on the disk are taken.
    pub fn settle_clash(&mut self, mine: bool) {
        let Some(Clash { files, about }) = self.clash.take() else {
            return;
        };
        let [data, drawing] = files;
        if let Some(text) = &data {
            self.saved.clone_from(text);
        }
        if !mine {
            let before = [self.text.clone(), self.drawing.clone()];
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

    fn came(mine: &str, theirs: &str) -> Came<Said> {
        data_came(&said(DATA).unwrap(), mine, theirs)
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
        assert_eq!(names, ["[bones] arm"]);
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
        assert_eq!(both(&mine, &other), ["[bones] arm"]);
        let none = DATA.replace("arm = [\"body\", [10, 20]]\n", "");
        assert_eq!(both(&mine, &none), ["[bones] arm"]);
        assert_eq!(both(&none, &other), ["[bones] arm"]);
        assert_eq!(both(&mine, ""), ["[bones] arm"]);
        let longer = DATA.replace("length = 1.0", "length = 2.0");
        let gone = DATA.replace("[clip.wave]\nlength = 1.0\n", "");
        assert_eq!(both(&gone, &longer), ["wave"]);
        assert_eq!(both(&longer, &gone), ["[wave] length"]);
        // Written in a way that lines do not help with.
        let inline = "bones = { arm = [\"body\", [10, 20]], head = [\"body\", [10, 5]] }\nwalk = { length = 1 }\nclip = { wave = { length = 1.0 } }\n";
        let added = DATA.replace("[10, 5]]\n", "[10, 5]]\nleg = [\"body\", [1, 1]]\n");
        assert_eq!(both(&added, inline), ["[bones] leg"]);
        assert!(matches!(came(&mine, "[bones"), Came::Broken));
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
            drawing_came(&base, &mine, &blue(&mine)),
            Came::Whole(w) if w == blue(&base)
        ));
        let Came::Back(text, names, without) = drawing_came(&base, &mine, &blue(&base)) else {
            panic!("nothing was missing");
        };
        assert_eq!((text, names.len()), (blue(&mine), 2));
        assert_eq!(without, blue(&base));
        // A shape that was deleted stays away.
        let none = mine.replace("<rect id=\"box\" width=\"9\" height=\"9\"/>", "");
        let dot = base.replace("</svg>", "<path id=\"dot\" d=\"M5 5h9v9z\"/></svg>");
        let Came::Back(text, ..) = drawing_came(&base, &none, &dot) else {
            panic!("nothing was missing");
        };
        assert!(!text.contains("box") && text.contains("dot") && text.contains("star"));
        // The same shape, the same colour, and a shape that is gone here and another one there.
        for (mine, theirs) in [
            (&mine, draw("#ff0000", "3", "")),
            (&draw("#00ff00", "1", ""), draw("#0000ff", "1", "")),
            (&none, blue(&base)),
        ] {
            let came = drawing_came(&base, mine, &theirs);
            assert!(matches!(came, Came::Both(names) if names.len() == 1));
        }
        let other = draw("#ff0000", "1", &star.replace("h9", "h5"));
        assert!(matches!(drawing_came(&base, &mine, &other), Came::Both(n) if n == ["star"]));
        assert!(matches!(drawing_came(&base, &mine, "<svg"), Came::Broken));
    }
}
