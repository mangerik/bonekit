//! Whether two characters look the same in a clip. A wish for one clip stays in that clip, and a picture is the only thing
//! that tells: the same look can be written in many ways, and a colour of the drawing is seen in every clip.

use bonekit_play::{Character, Frame, Pose};

use crate::paint::{Canvas, View};

/// Pixels of each side.
const SIDE: usize = 128;
/// Looks at each clip, from its first moment to its last.
const MOMENTS: usize = 5;
/// A channel of a colour that is this far off is another colour. Less comes from a new place in the atlas.
const OFF: u8 = 24;
/// Squares of two by two pixels that differ. A line of one pixel has none: an edge that fell a little otherwise, or the
/// second drawing below a part, whose colour shines through its soft rim.
const SEEN: usize = 6;

const PAPER: [u8; 4] = [255; 4];

/// The clips and the states, in the order of the file.
fn names(c: &Character) -> impl Iterator<Item = &String> {
    let states = c.states.iter().map(|s| &s.clip.name);
    c.clips.iter().map(|c| &c.name).chain(states)
}

/// Where the clip ends, and how a moment of it looks.
fn length(c: &Character, name: &str) -> Option<f64> {
    let states = c.states.iter().map(|s| &s.clip);
    let mut all = c.clips.iter().chain(states);
    Some(all.find(|one| one.name == name)?.length)
}

fn frame(c: &Character, name: &str, time: f64) -> Option<Frame> {
    let (pose, playing): (Pose, _) = match c.clip(name) {
        Some(clip) => (c.pose(clip, time), Some((clip, time))),
        None => {
            let state = c.states.iter().position(|s| s.clip.name == name)?;
            (c.state_pose(state, time), None)
        }
    };
    Some(c.frame(&pose, playing))
}

/// Whether the clip looks different, or is gone. None if neither character has it.
/// shortcut: without what swings behind, look at a whole run of the clip once somebody misses that.
pub fn differs(a: &Character, b: &Character, name: &str) -> Option<bool> {
    let (long, other) = match (length(a, name), length(b, name)) {
        (None, None) => return None,
        (Some(a), Some(b)) => (a, b),
        _ => return Some(true),
    };
    if (long - other).abs() > 1e-3 {
        return Some(true);
    }
    let moments = (0..MOMENTS).map(|i| long * i as f64 / (MOMENTS - 1) as f64);
    Some(moments.into_iter().any(|time| {
        let frames = [a, b].map(|c| frame(c, name, time));
        let [Some(one), Some(two)] = frames else {
            return true;
        };
        !same((a, &one), (b, &two))
    }))
}

fn same(a: (&Character, &Frame), b: (&Character, &Frame)) -> bool {
    // Nothing to paint, which is what takes the time.
    let drawn = |(c, f): (&Character, &Frame)| c.colors == b.0.colors && f.batches == b.1.batches;
    if drawn(a) && a.1.vertices == b.1.vertices && a.1.indices == b.1.indices {
        return true;
    }
    // Both on the same place of the same paper.
    let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
    for v in a.1.vertices.iter().chain(&b.1.vertices) {
        for i in 0..2 {
            low[i] = low[i].min(v.at[i]);
            high[i] = high[i].max(v.at[i]);
        }
    }
    let long = (high[0] - low[0]).max(high[1] - low[1]);
    if !long.is_finite() || long <= 0.0 {
        return a.1.vertices.len() == b.1.vertices.len();
    }
    let scale = SIDE as f32 / long;
    let view = View {
        scale: [scale; 2],
        shift: [-low[0] * scale, -low[1] * scale],
    };
    let [one, two] = [a, b].map(|(c, frame)| {
        let mut canvas = Canvas::new([SIDE; 2], PAPER);
        canvas.draw(c, frame, view);
        canvas.pixels
    });
    let other = |i: usize| one[i].iter().zip(two[i]).any(|(p, q)| p.abs_diff(q) > OFF);
    let square = |i: &usize| [0, 1, SIDE, SIDE + 1].iter().all(|n| other(i + n));
    let corners = (0..SIDE - 1).flat_map(|y| (0..SIDE - 1).map(move |x| y * SIDE + x));
    corners.filter(square).count() < SEEN
}

/// The clips and states of `before` that look different now, but for those that were meant.
pub fn others(before: &Character, after: &Character, meant: &[String]) -> Vec<String> {
    let all = names(before).filter(|n| !meant.contains(n));
    let changed = all.filter(|n| differs(before, after, n) == Some(true));
    changed.cloned().collect()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use bonekit_core::{Recolor, recolor};

    fn read(text: &str, drawing: &str) -> Character {
        let built = bonekit_core::compile_text("it", text, drawing).unwrap();
        Character::read(&built.bytes).unwrap()
    }

    #[test]
    fn another_colour_shows_only_where_it_was_asked_for() {
        for (id, clip) in [
            ("_mascot", "nod"),
            ("oren", "attack"),
            ("naga", "attack"),
            ("jalak", "attack"),
        ] {
            let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../characters");
            let [text, drawing] = ["character.toml", "drawing.svg"]
                .map(|f| std::fs::read_to_string(folder.join(id).join(f)).unwrap());
            let first = read(&text, &drawing);
            assert!(others(&first, &first, &[]).is_empty());
            let i = first.clip(clip).unwrap();
            let order = Recolor {
                clip,
                length: first.clips[i].length,
                looped: first.clips[i].looped,
                to: "#E03020",
                parts: &[],
                from: None,
                until: None,
                stay: false,
            };
            let new = recolor(&text, &drawing, &order).unwrap();
            let red = read(&new.data, &new.drawing);
            assert_eq!(others(&first, &red, &[]), [clip], "{id}");
            assert!(others(&first, &red, &[clip.into()]).is_empty());
        }
    }
}
