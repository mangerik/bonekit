//! The points of character.toml that can be dragged over the drawing: joints, the points where feet rest, the tips of
//! what swings, and the heights at which a limb bends.

use std::ops::Range;

use crate::text::{Entry, Outline, put};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Bone,
    /// Where a foot rests on the ground.
    Ball,
    Tip,
    /// Only a height.
    Bend,
}

#[derive(Clone, Debug)]
pub struct Joint {
    pub kind: Kind,
    pub name: String,
    /// In the drawing.
    pub at: [f64; 2],
    /// The bone it hangs on, for a bone.
    pub parent: Option<String>,
    /// The bone that shows whether the point lies right, when it turns.
    pub bone: String,
    /// Bones this point belongs to.
    pub near: Vec<String>,
    /// What it does, in words.
    pub about: String,
    /// Where x and y are written. A bend has only y. Points that have to lie on each other are written together.
    x: Vec<Range<usize>>,
    y: Vec<Range<usize>>,
    /// A bend is written before its part is shifted.
    shift: f64,
}

/// Pairs of points that a character needs at the same place.
const TOGETHER: [(&str, &str); 2] = [("root", "origin"), ("chest", "ribs")];

fn point(entry: Entry) -> Option<([f64; 2], [Range<usize>; 2])> {
    match entry.items()[..] {
        [x, y] => Some(([x.number()?, y.number()?], [x.span(), y.span()])),
        _ => None,
    }
}

/// The point under the character.
pub fn origin(text: &str) -> [f64; 2] {
    let outline = Outline::read(text);
    let entries = outline.iter().flat_map(|o| o.section("character"));
    let mut found = entries.filter(|(name, _)| name == "origin");
    let found = found.find_map(|(_, e)| point(e));
    found.map_or([0.0; 2], |p| p.0)
}

/// Every point of the file, or nothing while the text cannot be read.
pub fn read(text: &str) -> Vec<Joint> {
    let Ok(outline) = Outline::read(text) else {
        return vec![];
    };
    let parts = outline.section("parts");
    let list = |e: Entry, name: &str| -> Vec<String> {
        let words = e.get(name).map(Entry::words).unwrap_or_default();
        words.into_iter().map(String::from).collect()
    };
    let mut out: Vec<Joint> = vec![];
    let bones = outline.section("bones");
    for (name, entry) in &bones {
        let items = entry.items();
        let (Some(parent), Some((at, [x, y]))) = (
            items.first().and_then(|e| e.word()),
            items.get(1).and_then(|e| point(*e)),
        ) else {
            continue;
        };
        let moves = parts.iter().filter(|(_, p)| {
            let one = p.get("bone").and_then(Entry::word);
            one == Some(name) || list(*p, "bones").contains(name)
        });
        let moves: Vec<&str> = moves.map(|(n, _)| &n[..]).collect();
        let about = match (parent, &moves[..]) {
            ("", _) => "the ground under the character".into(),
            (p, []) => format!("hangs on {p}"),
            (p, m) => format!("hangs on {p}, moves {}", m.join(", ")),
        };
        out.push(Joint {
            kind: Kind::Bone,
            name: name.clone(),
            at,
            parent: (!parent.is_empty()).then(|| parent.to_string()),
            bone: name.clone(),
            near: vec![name.clone()],
            about,
            x: vec![x],
            y: vec![y],
            shift: 0.0,
        });
    }
    let origin = outline.section("character").into_iter();
    let origin = origin
        .filter(|(n, _)| n == "origin")
        .find_map(|(_, e)| point(e));
    if let (Some((_, [x, y])), Some(root)) = (origin, out.iter_mut().find(|j| j.name == "root")) {
        root.x.push(x);
        root.y.push(y);
    }
    // The other one follows as long as both lie on one point.
    let [_, (chest, ribs)] = TOGETHER;
    let find = |out: &[Joint], name: &str| out.iter().position(|j| j.name == name);
    if let (Some(a), Some(b)) = (find(&out, chest), find(&out, ribs))
        && out[a].at == out[b].at
    {
        let (ax, ay) = (out[a].x.clone(), out[a].y.clone());
        let (bx, by) = (out[b].x.clone(), out[b].y.clone());
        out[a].x.extend(bx);
        out[a].y.extend(by);
        out[b].x.extend(ax);
        out[b].y.extend(ay);
    }
    for (name, leg) in outline.section("legs") {
        let near = list(leg, "bones");
        if let (Some((at, [x, y])), Some(bone)) = (leg.get("ball").and_then(point), near.last()) {
            out.push(Joint {
                kind: Kind::Ball,
                about: format!("where the foot of {name} rests"),
                name: format!("{name}.ball"),
                at,
                parent: None,
                bone: bone.clone(),
                near: near.clone(),
                x: vec![x],
                y: vec![y],
                shift: 0.0,
            });
        }
    }
    let chains = outline.section("chains");
    let tips = chains.iter().map(|c| (c, "swings to here"));
    let tips = tips.chain(parts.iter().map(|p| (p, "bends to here")));
    for ((name, entry), about) in tips {
        let near = list(*entry, "bones");
        if let (Some((at, [x, y])), Some(bone)) = (entry.get("tip").and_then(point), near.last()) {
            let swings = about.starts_with("swings");
            let both = chains.iter().any(|c| c.0 == *name) && parts.iter().any(|p| p.0 == *name);
            out.push(Joint {
                kind: Kind::Tip,
                about: format!("{name} {about}"),
                name: match both && !swings {
                    true => format!("{name}.tip, drawing"),
                    false => format!("{name}.tip"),
                },
                at,
                parent: None,
                bone: bone.clone(),
                near: near.clone(),
                x: vec![x],
                y: vec![y],
                shift: 0.0,
            });
        }
    }
    for (name, part) in &parts {
        let near = list(*part, "bones");
        let shift = part.get("shift").and_then(point).map_or([0.0; 2], |p| p.0);
        let bends = part.get("bends").map(Entry::items).unwrap_or_default();
        for (entry, bone) in bends.into_iter().zip(near.iter().skip(1)) {
            let Some(y) = entry.number() else { continue };
            let x = out
                .iter()
                .find(|j| j.name == *bone)
                .map_or(0.0, |j| j.at[0]);
            out.push(Joint {
                kind: Kind::Bend,
                about: format!("{name} bends at this height, for {bone}"),
                name: format!("{name} at {bone}"),
                at: [x, y + shift[1]],
                parent: None,
                bone: bone.clone(),
                near: near.clone(),
                x: vec![],
                y: vec![entry.span()],
                shift: shift[1],
            });
        }
    }
    out
}

impl Joint {
    /// Where it is written in the text.
    pub fn written(&self) -> usize {
        self.y.first().map_or(0, |r| r.start)
    }

    /// The text with this point somewhere else.
    pub fn moved(&self, text: &str, to: [f64; 2]) -> String {
        let x = self.x.iter().map(|r| (r.clone(), to[0]));
        let y = self.y.iter().map(|r| (r.clone(), to[1] - self.shift));
        put(text, &x.chain(y).collect::<Vec<_>>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example(id: &str) -> String {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../characters");
        std::fs::read_to_string(root.join(id).join("character.toml")).unwrap()
    }

    /// The lines that differ, old and new.
    fn changed<'t>(old: &'t str, new: &'t str) -> Vec<(&'t str, &'t str)> {
        assert_eq!(old.split('\n').count(), new.split('\n').count());
        let lines = old.split('\n').zip(new.split('\n'));
        lines.filter(|(a, b)| a != b).collect()
    }

    #[test]
    fn every_point_of_every_example_moves_alone() {
        for id in [
            "_template",
            "gupala",
            "jalak",
            "kirana",
            "naga",
            "oren",
            "raka",
        ] {
            for text in [example(id), example(id).replace('\n', "\r\n")] {
                let joints = read(&text);
                assert!(joints.len() > 8, "{id}");
                for (i, joint) in joints.iter().enumerate() {
                    let to = [joint.at[0] + 13.0, joint.at[1] - 7.0];
                    let new = joint.moved(&text, to);
                    let lines = changed(&text, &new);
                    let together = ["root", "chest", "ribs"].contains(&&joint.name[..]);
                    assert!(
                        lines.len() == 1 || together && lines.len() == 2,
                        "{lines:?}"
                    );
                    let again = &read(&new)[i];
                    let to = if joint.kind == Kind::Bend {
                        [joint.at[0], to[1]]
                    } else {
                        to
                    };
                    assert_eq!((&again.name, again.at), (&joint.name, to), "{id}");
                    // And back: not a byte is different.
                    assert_eq!(again.moved(&new, joint.at), text, "{id} {}", joint.name);
                }
            }
        }
    }

    #[test]
    fn points_that_belong_together_stay_together() {
        let text = example("oren");
        let joints = read(&text);
        let find = |name: &str| joints.iter().find(|j| j.name == name).unwrap();
        let new = read(&find("chest").moved(&text, [1.0, 2.0]));
        for name in ["chest", "ribs"] {
            assert_eq!(new.iter().find(|j| j.name == name).unwrap().at, [1.0, 2.0]);
        }
        let new = find("root").moved(&text, [3.0, 4.0]);
        assert!(new.contains("origin = [3, 4]") && new.contains("root = [\"\", [3, 4]]"));
    }

    #[test]
    fn a_bend_is_shown_where_its_shifted_part_is_drawn() {
        let text = example("kirana");
        let joints = read(&text);
        let bend = joints.iter().find(|j| j.name == "arm_far at af_l").unwrap();
        // Written 478 for a drawing that is used 4 units higher.
        assert_eq!(bend.at, [468.0, 474.0]);
    }
}
