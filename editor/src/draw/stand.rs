//! How a character stands, out of the groups of its drawing: which lies in front of which, what is drawn once and used
//! twice, what is drawn beside it and belongs to another place, and what is not seen while it stands, such as closed
//! eyelids, another mouth or the pictures of a slash.

use std::collections::HashSet;

use bonekit_core::Scene;
use bonekit_play::{Character, Layer, Shape};
use kurbo::{Affine, Vec2};

use super::layers::Order;
use super::name_of;
use crate::text::{Entry, Outline};

/// One use of a group.
struct Use {
    /// The name of the group.
    art: String,
    /// The dark line around it, and not what is inside.
    line: bool,
    /// From the drawing to where it stands.
    by: Affine,
    tint: [f64; 4],
    layer: Layer,
}

/// Read from character.toml, from back to front.
#[derive(Default)]
pub struct Stand {
    uses: Vec<Use>,
    aside: HashSet<String>,
    /// It is shown the way it was drawn, also if its file holds it in a mirror.
    turns: bool,
}

/// One thing to paint: the triangles of an element, at a place.
#[derive(Clone, Debug)]
pub struct Step {
    pub element: usize,
    pub line: bool,
    /// From the place of the element in the scene to where this one is seen. None for the element itself, which can be
    /// taken in hand.
    pub again: Option<Affine>,
    pub tint: [f64; 4],
    pub layer: Layer,
}

/// Numbers that stand for "at its own place", because a pull or a rounded number is never as small.
fn same(a: Affine, b: Affine) -> bool {
    let (a, b) = (a.as_coeffs(), b.as_coeffs());
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6)
}

/// How far from its place in the drawing something is used, in units. Its size counts as much as its place does.
fn far(by: Affine) -> f64 {
    let [a, b, c, d, e, f] = by.as_coeffs();
    Vec2::new(e, f).hypot() + 100.0 * ((a - 1.0).abs() + b.abs() + c.abs() + (d - 1.0).abs())
}

impl Stand {
    /// `text` is that of character.toml, and `origin` the point under the character.
    pub fn of(c: &Character, text: &str, origin: [f64; 2]) -> Stand {
        let Ok(outline) = Outline::read(text) else {
            return Stand::default();
        };
        let numbers = |e: Option<Entry>| -> Vec<f64> {
            let list = e.map(Entry::items).unwrap_or_default();
            list.into_iter().filter_map(Entry::number).collect()
        };
        let parts = outline.section("parts");
        let part = |name: &str| {
            let entry = parts.iter().find(|p| p.0 == name).map(|p| p.1);
            let get = |what: &str| entry.and_then(|e| e.get(what));
            let art = get("art").and_then(Entry::word).unwrap_or(name).to_string();
            let shift = match numbers(get("shift"))[..] {
                [x, y] => Vec2::new(x, y),
                _ => Vec2::ZERO,
            };
            let tint = <[f64; 4]>::try_from(numbers(get("tint"))).unwrap_or([1.0; 4]);
            (art, Affine::translate(shift), tint)
        };
        // The finished file counts from the point on the ground below the character.
        let whole = outline.section("character");
        let of_whole = |name: &str| whole.iter().find(|e| e.0 == name).map(|e| e.1);
        let origin = Vec2::from((origin[0], origin[1]));
        let (there, back) = (Affine::translate(origin), Affine::translate(-origin));
        // Every bone straight, as it is drawn, and in view what is in view while it stands.
        let mut pose = c.drawn();
        for (shown, rest) in pose.shown.iter_mut().zip(c.rest().shown) {
            *shown &= rest;
        }
        let head = &c.file.head;
        let mut uses = vec![];
        for piece in c.pieces(&pose, (Affine::IDENTITY, 1.0), &[]) {
            match piece.shape {
                Shape::Shadow => {}
                Shape::Skin(n) => {
                    for p in &head.skins[n].parts {
                        let (art, by, tint) = part(&p.name);
                        // The lines around a part come before the part itself.
                        uses.push((p.name.clone(), art, by, tint, piece.layer));
                    }
                }
                Shape::Picture(n) => {
                    let name = &c.pictures[n].0;
                    // An open lid hangs above the eye. The mask is the first shape of the white, which cuts nothing off
                    // that a hand would look for.
                    if name.ends_with("/lid") {
                        continue;
                    }
                    let art = name.trim_end_matches("/mask").to_string();
                    let by = there * piece.by * back;
                    uses.push((format!("{n}"), art, by, [1.0; 4], piece.layer));
                }
            }
        }
        let last = |i: usize, name: &str| !uses[i + 1..].iter().any(|u| u.0 == name);
        let lines: Vec<bool> = uses
            .iter()
            .enumerate()
            .map(|(i, u)| u.4 == Layer::Body && !last(i, &u.0))
            .collect();
        let uses: Vec<Use> = uses
            .into_iter()
            .zip(lines)
            .map(|((_, art, by, tint, layer), line)| Use {
                art,
                line,
                by,
                tint,
                layer,
            })
            .collect();

        let mut aside: HashSet<String> = parts.iter().map(|p| part(&p.0).0).collect();
        let group = |name: &str| name.split('/').next().unwrap_or(name).to_string();
        aside.extend(c.pictures.iter().map(|p| group(&p.0)));
        let dust = of_whole("dust").and_then(Entry::word);
        aside.extend(dust.map(String::from));
        for used in &uses {
            aside.remove(&used.art);
        }
        Stand {
            uses,
            aside,
            turns: !c.is_mascot(),
        }
    }

    /// Whether this group is not seen while the character stands.
    pub fn is_aside(&self, name: &str) -> bool {
        self.aside.contains(name)
    }

    pub fn is_empty(&self) -> bool {
        self.uses.is_empty()
    }

    /// Whether this element is what a part of the character is made of, or one of its pictures.
    pub fn is_part(&self, scene: &Scene, i: usize) -> bool {
        let e = &scene.elements[i];
        let mut names = e.id.iter().chain([&e.name]);
        i != 0 && names.any(|name| self.is_aside(name) || self.uses.iter().any(|u| u.art == *name))
    }

    /// What lies in front of what, for the list of the layers.
    pub fn order(&self, scene: &Scene, steps: &[Step]) -> Order {
        let count = scene.elements.len();
        let mut rank = vec![0; count];
        for (n, step) in steps.iter().enumerate() {
            let e = &scene.elements[step.element];
            let empty = scene.whole(step.element).len() == 1;
            if step.again.is_some() || step.line || (e.is_group() && !empty) {
                continue;
            }
            // A group lies where its foremost shape does.
            let mut at = step.element;
            while at != 0 {
                rank[at] = rank[at].max(n);
                at = scene.elements[at].up;
            }
        }
        let aside = |i: usize| {
            let id = scene.elements[i].id.as_ref();
            i != 0 && id.is_some_and(|id| self.is_aside(id))
        };
        // Only the outer one of two in each other.
        let outer = |i: usize| {
            let mut at = scene.elements[i].up;
            while at != 0 && !aside(at) {
                at = scene.elements[at].up;
            }
            at == 0
        };
        Order {
            rank,
            away: (0..count).map(|i| aside(i) && outer(i)).collect(),
        }
    }

    /// What can be seen in the drawing and lies in no part of the character, so that it is not there when that moves: the
    /// outermost element of each.
    pub fn left_out(&self, scene: &Scene) -> Vec<usize> {
        let known = |i: usize| self.is_part(scene, i);
        let mut out: Vec<usize> = vec![];
        for leaf in 1..scene.elements.len() {
            let e = &scene.elements[leaf];
            if e.path.is_empty() || e.bounds.is_none() || scene.is(leaf, |e| e.hidden) {
                continue;
            }
            let mut at = leaf;
            while at != 0 && !known(at) {
                at = scene.elements[at].up;
            }
            if at != 0 {
                continue;
            }
            let mut top = leaf;
            loop {
                let up = scene.elements[top].up;
                if up == 0 || scene.whole(up).any(known) {
                    break;
                }
                top = up;
            }
            if out.last() != Some(&top) {
                out.push(top);
            }
        }
        out
    }

    /// Lays the elements of a drawing where they stand, and says how each was moved for it and what is painted, from
    /// back to front. What belongs to no part lies in front, or it would be hidden.
    pub fn lay(&self, scene: &mut Scene) -> (Vec<Affine>, Vec<Step>) {
        let mut moved = vec![Affine::IDENTITY; scene.elements.len()];
        let mirror = crate::alive::mirrored(scene).filter(|_| self.turns);
        if let Some((group, back)) = mirror {
            scene.stand(&[(group, back)]);
            scene.whole(group).for_each(|i| moved[i] = back);
        }
        // The same move, seen in the mirror.
        let seen = |root: usize, by: Affine| match mirror {
            Some((group, back)) if scene.within(root, group) => back * by * back.inverse(),
            _ => by,
        };
        let named = |art: &str| {
            (1..scene.elements.len()).find(|i| {
                let e = &scene.elements[*i];
                e.id.as_deref() == Some(art) || name_of(scene, *i) == art
            })
        };
        // Which use is the one that is in hand: the one closest to where it is drawn.
        let mut own: Vec<(usize, Affine)> = vec![];
        let mut found: Vec<(usize, &Use, Affine)> = vec![];
        for used in &self.uses {
            let Some(root) = named(&used.art) else {
                continue;
            };
            let by = seen(root, used.by);
            found.push((root, used, by));
            match own.iter_mut().find(|o| o.0 == root) {
                Some(o) if far(by) < far(o.1) => o.1 = by,
                Some(_) => {}
                None => own.push((root, by)),
            }
        }
        own.retain(|(_, by)| by.determinant().abs() > 1e-9);
        // A group in another one that is moved already goes along with that.
        let roots: Vec<usize> = own.iter().map(|o| o.0).collect();
        let outer = |i: usize| !roots.iter().any(|r| *r != i && scene.within(i, *r));
        let far_ones: Vec<(usize, Affine)> = own
            .iter()
            .copied()
            .filter(|(i, by)| !same(*by, Affine::IDENTITY) && outer(*i))
            .collect();
        for (one, by) in &far_ones {
            scene.whole(*one).for_each(|i| moved[i] = *by * moved[i]);
        }
        scene.stand(&far_ones);

        let mut steps = vec![];
        let mut done = HashSet::new();
        let step = |element, line| Step {
            element,
            line,
            again: None,
            tint: [1.0; 4],
            layer: Layer::Body,
        };
        for (root, used, stands) in found {
            let Some((_, by)) = own.iter().find(|o| o.0 == root) else {
                continue;
            };
            let again = (!same(*by, stands)).then(|| stands * by.inverse());
            let mask = matches!(used.layer, Layer::Mask(_));
            let mut leaves = scene.whole(root).collect::<Vec<_>>();
            if mask {
                leaves.retain(|i| !scene.elements[*i].mesh.triangles.is_empty());
                leaves.truncate(1);
            }
            for i in leaves {
                // Only the root has a line around all in it.
                let there = match used.line {
                    true => scene.elements[i].line.is_some(),
                    false => !scene.elements[i].mesh.triangles.is_empty(),
                };
                if there && (again.is_some() || mask || done.insert((i, used.line))) {
                    steps.push(Step {
                        again,
                        tint: used.tint,
                        layer: used.layer,
                        ..step(i, used.line)
                    });
                }
            }
        }
        for i in 0..scene.elements.len() {
            for line in [true, false] {
                if !done.contains(&(i, line)) {
                    steps.push(step(i, line));
                }
            }
        }
        (moved, steps)
    }
}
