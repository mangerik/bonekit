//! What a person and an agent show each other when both work on one character: a line of text about the thing in view,
//! which the person hands over, and marks on what came from outside.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::joints::{self, Joint, Kind};
use crate::text::{Entry, Outline, SETUP};

/// The line of the text in which a byte stands, counted from 1.
pub fn line_of(text: &str, byte: usize) -> usize {
    text[..byte.min(text.len())].matches('\n').count() + 1
}

/// Where the file says how a clip moves one of these channels, in words.
pub fn place_of(text: &str, section: &str, channels: &[String]) -> String {
    let Ok(outline) = Outline::read(text) else {
        return "character.toml has a mistake".into();
    };
    let entries = outline.clip_with_names(section);
    let mut written = channels
        .iter()
        .filter_map(|c| entries.iter().find(|e| e.0 == *c));
    if let Some((_, name, _)) = written.next() {
        return format!("character.toml line {}", line_of(text, name.start));
    }
    let what = if channels.is_empty() {
        ""
    } else {
        "not written in it yet, "
    };
    match outline.clip_place(section) {
        Some(place) => format!(
            "{what}section in character.toml line {}",
            line_of(text, place.start)
        ),
        None => format!("built in, no section [{section}] in character.toml yet"),
    }
}

/// What differs between two states of the files.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changes {
    /// By their names in `joints`.
    pub joints: BTreeSet<String>,
    /// Parts, with the bones that move them.
    pub parts: BTreeMap<String, Vec<String>>,
    /// Something of the eyes or the other pieces of the face.
    pub face: bool,
    /// Clips by their names in a game, with their channels and settings.
    pub clips: BTreeMap<String, BTreeSet<String>>,
    /// The rest, as a person would write it: "[effects] slash".
    others: BTreeSet<String>,
}

type Texts<'t> = BTreeMap<String, &'t str>;

impl Changes {
    /// `character.toml` and the drawing, before and after. Nothing while one of them cannot be read.
    pub fn between(old: [&str; 2], new: [&str; 2]) -> Changes {
        let mut out = Changes::default();
        let (Ok(before), Ok(after)) = (Outline::read(old[0]), Outline::read(new[0])) else {
            return out;
        };
        out.joints = moved(old[0], new[0]);
        let entries = |o: &Outline, text, name| texts(text, o.section(name));
        for section in SETUP {
            let names = differ(
                &entries(&before, old[0], section),
                &entries(&after, new[0], section),
            );
            for name in names {
                // Of a part of which only the point moved, that is all there is to say.
                let point = section == "parts" && out.joints.contains(&name);
                let rest = |o, text| besides_point(o, text, &name);
                if !point || rest(&before, old[0]) != rest(&after, new[0]) {
                    out.note(section, name);
                }
            }
        }
        let clips = before.clips().into_iter().chain(after.clips());
        for section in clips.collect::<BTreeSet<_>>() {
            let names = differ(
                &texts(old[0], before.clip(&section)),
                &texts(new[0], after.clip(&section)),
            );
            let there = [&before, &after].map(|o| o.clip_place(&section).is_some());
            if !names.is_empty() || there[0] != there[1] {
                let clip = section.trim_start_matches("clip.").to_string();
                out.clips.insert(clip, names);
            }
        }
        if old[1] != new[1] {
            let [Some(before), Some(now)] = [old[1], new[1]].map(bonekit_core::drawings) else {
                return Changes::default();
            };
            out.drawn(&after, &differ(&refs(&before), &refs(&now)));
        }
        // The bones, now that all parts are known. A part that is gone has none.
        let parts = after.section("parts");
        for (name, bones) in &mut out.parts {
            let entry = parts.iter().find(|p| p.0 == *name).map(|p| p.1);
            let one = entry.and_then(|e| e.get("bone")).and_then(Entry::word);
            let more = entry.and_then(|e| e.get("bones")).map(Entry::words);
            *bones = one
                .into_iter()
                .chain(more.unwrap_or_default())
                .map(String::from)
                .collect();
        }
        out
    }

    fn note(&mut self, section: &str, name: String) {
        match section {
            // Points are shown where they are. What else is said of a chain or a leg has no place.
            "bones" => {}
            "legs" | "chains"
                if self
                    .joints
                    .iter()
                    .any(|j| j.split('.').next() == Some(&name)) => {}
            "parts" => {
                self.parts.insert(name, vec![]);
            }
            "face" | "eyes" | "face_parts" => self.face = true,
            _ => {
                self.others.insert(format!("[{section}] {name}"));
            }
        }
    }

    /// Which parts use these groups of the drawing.
    fn drawn(&mut self, outline: &Outline, arts: &BTreeSet<String>) {
        for (name, part) in outline.section("parts") {
            let art = part.get("art").and_then(Entry::word).unwrap_or(&name);
            if arts.contains(art) {
                self.parts.insert(name, vec![]);
            }
        }
        let eyes = outline
            .section("eyes")
            .into_iter()
            .flat_map(|e| e.1.entries());
        let mut eyes = eyes.filter_map(|(_, e)| e.word());
        let pieces = outline.section("face_parts");
        self.face |= eyes.any(|a| arts.contains(a)) || pieces.iter().any(|p| arts.contains(&p.0));
        for (name, effect) in outline.section("effects") {
            let frames = effect.get("frames").map(Entry::words).unwrap_or_default();
            if frames.iter().any(|f| arts.contains(*f)) {
                self.others.insert(format!("[effects] {name}"));
            }
        }
    }

    /// What has no place on the stage, as a person would write it.
    pub fn others(&self) -> &BTreeSet<String> {
        &self.others
    }

    pub fn is_empty(&self) -> bool {
        *self == Changes::default()
    }

    /// What changed, in a few words: names while they are few, and how many when they are more.
    pub fn words(&self) -> String {
        let mut out = vec![];
        let mut some = |names: Vec<&String>, kinds: &str| match names.len() {
            0 => {}
            1..=3 => out.extend(names.into_iter().cloned()),
            n => out.push(format!("{n} {kinds}")),
        };
        some(self.joints.iter().collect(), "points");
        some(self.parts.keys().collect(), "parts");
        some(self.others.iter().collect(), "settings");
        if self.face {
            out.push("the face".into());
        }
        match self.clips.len() {
            n @ 5.. => out.push(format!("{n} clips")),
            n => out.extend(self.clips.iter().map(|(clip, layers)| {
                // Layers may lie further down than the window shows.
                let few = n <= 2 && (1..=3).contains(&layers.len());
                let names: Vec<&str> = layers.iter().filter(|_| few).map(|l| &l[..]).collect();
                format!("[{clip}] {}", names.join(" ")).trim_end().into()
            })),
        }
        out.join(", ")
    }
}

/// What the file says of a part, without its point. None if it has no such part.
fn besides_point<'t>(outline: &Outline, text: &'t str, part: &str) -> Option<Texts<'t>> {
    let part = outline.section("parts").into_iter().find(|p| p.0 == part)?;
    let entries = part.1.entries().into_iter();
    Some(texts(text, entries.filter(|e| e.0 != "at").collect()))
}

/// Points that are new or lie somewhere else. A bend is only a height, and goes along with its joint to the side. The
/// point of a new part is not told beside the part.
fn moved(old: &str, new: &str) -> BTreeSet<String> {
    let at = |j: &Joint| [if j.kind == Kind::Bend { 0.0 } else { j.at[0] }, j.at[1]];
    let old = joints::read(old);
    let old: HashMap<_, _> = old.iter().map(|j| (&j.name, at(j))).collect();
    let new = joints::read(new).into_iter();
    new.filter(|j| j.kind != Kind::Part || old.contains_key(&j.name))
        .filter(|j| old.get(&j.name) != Some(&at(j)))
        .map(|j| j.name)
        .collect()
}

/// Each entry as it is written.
fn texts<'t>(text: &'t str, entries: Vec<(String, Entry)>) -> Texts<'t> {
    entries
        .into_iter()
        .map(|(name, e)| (name, &text[e.span()]))
        .collect()
}

fn refs(map: &HashMap<String, String>) -> Texts<'_> {
    map.iter().map(|(k, v)| (k.clone(), &v[..])).collect()
}

/// Names that are in one only, or say something else there.
fn differ(old: &Texts, new: &Texts) -> BTreeSet<String> {
    let names = old.keys().chain(new.keys());
    names
        .filter(|n| old.get(*n) != new.get(*n))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example(id: &str) -> [String; 2] {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../characters");
        ["character.toml", "drawing.svg"]
            .map(|f| std::fs::read_to_string(root.join(id).join(f)).unwrap())
    }

    fn change(id: &str, file: usize, from: &str, to: &str) -> Changes {
        let old = example(id);
        let mut new = old.clone();
        assert!(old[file].contains(from), "no {from}");
        new[file] = old[file].replacen(from, to, 1);
        let texts = |t: &[String; 2]| [t[0].clone(), t[1].clone()];
        let (a, b) = (texts(&old), texts(&new));
        Changes::between([&a[0], &a[1]], [&b[0], &b[1]])
    }

    #[test]
    fn names_what_was_touched_and_nothing_else() {
        let joint = change(
            "kirana",
            0,
            "an_l = [\"an_u\", [390, 478]]",
            "an_l = [\"an_u\", [380, 478]]",
        );
        assert_eq!(joint.words(), "an_l");
        assert!(joint.joints.contains("an_l") && joint.parts.is_empty() && joint.clips.is_empty());
        // A colour of the sash, and one of a gradient that only the sash uses.
        let sash = change(
            "kirana",
            1,
            "<g id=\"sash\"",
            "<g opacity=\"0.9\" id=\"sash\"",
        );
        assert_eq!((&sash.words()[..], sash.parts["sash"].len()), ("sash", 1));
        let tenun = change("kirana", 1, "#1F8A8C", "#1F8A8D");
        assert!(
            tenun.parts.contains_key("sash") && !tenun.parts.contains_key("head"),
            "{tenun:?}"
        );
        // The near arm and the far one share a drawing.
        let arm = change(
            "_template",
            1,
            "<g id=\"arm\" data-line=\"6\">",
            "<g id=\"arm\" data-line=\"5\">",
        );
        assert_eq!(arm.words(), "arm_far, arm_near");
        let clip = change("kirana", 0, "[clip.wave]\n", "[clip.wave]\nneck = 3.0\n");
        assert_eq!(clip.words(), "[wave] neck");
        assert_eq!(clip.clips["wave"].iter().collect::<Vec<_>>(), ["neck"]);
        let new = change("_template", 0, "[parts]", "[hurt]\nhead = 3.0\n[parts]");
        assert_eq!(new.words(), "[hurt] head");
        let swing = change(
            "_template",
            0,
            "tip = [52, 268]",
            "tip = [52, 268], drag = 0.2",
        );
        assert_eq!(swing.words(), "[chains] hair");
        // In a UI component the points stand in [parts].
        let pivot = |to| change("_switch", 0, "knob = { at = [64, 64]", to);
        let moved = pivot("knob = { at = [60, 64]");
        assert_eq!(moved.words(), "knob");
        assert!(moved.joints.contains("knob") && moved.parts.is_empty());
        let both = pivot("knob = { at = [60, 64], art = \"lit\"");
        assert!(both.joints.contains("knob") && both.parts.contains_key("knob"));
        let new = change(
            "_switch",
            0,
            "[parts]",
            "[parts]\nmore = { at = [1, 2], art = \"lit\" }",
        );
        assert!(new.joints.is_empty() && new.parts.contains_key("more"));
        // A bone that becomes a part of the same name is a new part, wherever its point lies.
        let bone = "[bones]\nknob = [\"root\", [1, 2]]\n[parts]\n";
        let part = "[bones]\n[parts]\nknob = { at = [3, 4] }\n";
        for [old, new] in [[bone, part], [part, bone]] {
            let changes = Changes::between([old, "<svg/>"], [new, "<svg/>"]);
            assert!(changes.parts.contains_key("knob"), "{changes:?}");
        }
        // A comment and a mistake are no change of the character.
        assert!(change("kirana", 0, "[parts]", "# new\n[parts]").is_empty());
        assert!(change("kirana", 0, "[parts]", "[parts").is_empty());
        assert!(change("kirana", 1, "<g id=\"sash\"", "<g id=\"sash").is_empty());
    }

    #[test]
    fn says_where_a_channel_is_written() {
        let text = "[attack]\nlength = 0.5\nan_l = 3\n\n[clip.nod]\nhead = 1\n";
        let place = |section, channel: &str| place_of(text, section, &[channel.to_string()]);
        assert_eq!(place("attack", "an_l"), "character.toml line 3");
        assert_eq!(place("clip.nod", "head"), "character.toml line 6");
        assert_eq!(
            place("attack", "head"),
            "not written in it yet, section in character.toml line 1"
        );
        assert_eq!(
            place("walk", "head"),
            "built in, no section [walk] in character.toml yet"
        );
        assert_eq!(
            place_of(text, "clip.nod", &[]),
            "section in character.toml line 5"
        );
    }
}
