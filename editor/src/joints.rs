//! The points of character.toml that can be dragged over the drawing: joints, the points where feet rest, the tips of
//! what swings, and the heights at which a limb bends.

use std::ops::Range;

use crate::text::{Entry, Outline, put};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Bone,
    /// The point `at` of a part that has no bone in the file and gets one of its own, in a UI component.
    Part,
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

/// The bone that a part hangs on. One without a point goes along with what it hangs on itself.
fn carrier(outline: &Outline, name: &str) -> String {
    let (parts, bones) = (outline.section("parts"), outline.section("bones"));
    let mut name = name;
    // No longer than there are parts, in case they hang on each other in a circle.
    for _ in 0..=parts.len() {
        let part = parts.iter().find(|p| p.0 == name).map(|p| p.1);
        let Some(part) = part.filter(|p| p.get("at").is_none()) else {
            break;
        };
        if bones.iter().any(|b| b.0 == name) {
            break;
        }
        let on = part.get("on").and_then(Entry::word);
        name = on.filter(|on| !on.is_empty()).unwrap_or("root");
    }
    name.to_string()
}

/// Every part, with the bones that move it.
fn movers(outline: &Outline) -> Vec<(String, Vec<String>)> {
    outline
        .section("parts")
        .iter()
        .map(|(name, part)| {
            let by = part.get("bones").map(Entry::words).unwrap_or_default();
            let by = by.into_iter().chain(part.get("bone").and_then(Entry::word));
            let mut by: Vec<String> = by.map(String::from).collect();
            if by.is_empty() {
                by.push(carrier(outline, name));
            }
            (name.to_string(), by)
        })
        .collect()
}

/// The parts that a bone moves.
pub fn carried(text: &str, bone: &str) -> Vec<String> {
    let outline = Outline::read(text);
    let all = outline.map(|o| movers(&o)).unwrap_or_default();
    let own = all
        .into_iter()
        .filter(|(_, by)| by.iter().any(|b| b == bone));
    own.map(|m| m.0).collect()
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
    let movers = movers(&outline);
    let about = |name: &str, parent: &str| {
        let moves = movers.iter().filter(|(_, by)| by.iter().any(|b| b == name));
        let moves: Vec<&str> = moves.map(|m| &m.0[..]).collect();
        match (parent, &moves[..]) {
            ("", _) => "the ground under the character".into(),
            (p, []) => format!("hangs on {p}"),
            (p, m) => format!("hangs on {p}, moves {}", m.join(", ")),
        }
    };
    for (name, entry) in &bones {
        let items = entry.items();
        let (Some(parent), Some((at, [x, y]))) = (
            items.first().and_then(|e| e.word()),
            items.get(1).and_then(|e| point(*e)),
        ) else {
            continue;
        };
        let parent = match parent {
            "" if name != "root" => "root".into(),
            "" => String::new(),
            _ => carrier(&outline, parent),
        };
        out.push(Joint {
            kind: Kind::Bone,
            name: name.clone(),
            at,
            about: about(name, &parent),
            parent: Some(parent).filter(|p| !p.is_empty()),
            bone: name.clone(),
            near: vec![name.clone()],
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
    for (name, part) in &parts {
        let bends = part.get("bone").is_some() || !list(*part, "bones").is_empty();
        let Some((at, [x, y])) = part.get("at").and_then(point).filter(|_| !bends) else {
            continue;
        };
        let on = part.get("on").and_then(Entry::word);
        let parent = carrier(&outline, on.filter(|on| !on.is_empty()).unwrap_or("root"));
        out.push(Joint {
            kind: Kind::Part,
            name: name.clone(),
            at,
            about: about(name, &parent),
            parent: Some(parent),
            bone: name.clone(),
            near: vec![name.clone()],
            x: vec![x],
            y: vec![y],
            shift: 0.0,
        });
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

    /// The names of everything here that is no character for a game.
    fn others() -> Vec<String> {
        let own = ["_loader", "_mascot", "_switch"].map(String::from);
        let finished = bonekit_core::FINISHED.iter();
        let finished = finished.map(|c| format!("../components/{}", c.name));
        own.into_iter().chain(finished).collect()
    }

    /// The lines that differ, old and new.
    fn changed<'t>(old: &'t str, new: &'t str) -> Vec<(&'t str, &'t str)> {
        assert_eq!(old.split('\n').count(), new.split('\n').count());
        let lines = old.split('\n').zip(new.split('\n'));
        lines.filter(|(a, b)| a != b).collect()
    }

    #[test]
    fn every_point_of_every_example_moves_alone() {
        let game = [
            "_template",
            "gupala",
            "jalak",
            "kirana",
            "naga",
            "oren",
            "raka",
        ];
        let others = others();
        assert!(others.len() >= 22);
        for id in game.into_iter().chain(others.iter().map(|o| &o[..])) {
            for text in [example(id), example(id).replace('\n', "\r\n")] {
                let joints = read(&text);
                assert!(
                    joints.len() > if game.contains(&id) { 8 } else { 2 },
                    "{id}"
                );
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
    fn the_points_of_a_component_hang_on_each_other() {
        let text = example("../components/slider");
        let joints = read(&text);
        let find = |name: &str| joints.iter().find(|j| j.name == name).unwrap();
        let about = |name: &str| find(name).about.clone();
        assert_eq!(about("tail"), "hangs on root, moves tail");
        // A bone on a part, and parts that have no point and go along.
        assert_eq!(find("awake").parent.as_deref(), Some("head"));
        assert_eq!(about("awake"), "hangs on head, moves nose");
        assert_eq!(find("eyes").kind, Kind::Part);
        // A part without a point has none here either, and what hangs on it hangs on what carries it.
        let text = "[parts]\na = { at = [1, 2] }\nb = { on = \"a\" }\nc = { at = [3, 4], on = \"b\" }\n\
                    x = { on = \"y\" }\ny = { on = \"x\" }\nz = { at = [5, 6], on = \"x\", bones = [] }\n";
        let joints = read(text);
        let names: Vec<&str> = joints.iter().map(|j| &j.name[..]).collect();
        assert_eq!(names, ["a", "c", "z"]);
        assert_eq!(joints[0].about, "hangs on root, moves a, b");
        assert_eq!(joints[1].parent.as_deref(), Some("a"));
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
