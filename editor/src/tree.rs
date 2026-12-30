//! The bones on the left, each under the one it hangs on.

use std::collections::HashSet;

use bonekit_play::Character;
use eframe::egui::{Align2, Pos2, Rect, ScrollArea, Sense, Ui, UiBuilder, pos2, vec2};

use crate::agent::Changes;
use crate::icons::icon;
use crate::look::{self, ACCENT_LIGHT, BRIGHT, FAINT, HOVER, MEDIUM, SIZE, SMALL, SOFT, TEXT};

const ROW: f32 = look::ROW;
const STEP: f32 = 14.0;

/// What a bone does by itself.
#[derive(Clone, Copy, PartialEq)]
enum Own {
    Nothing,
    Swings,
    Steps,
}

#[derive(Default)]
pub struct Tree {
    /// Bones that nobody has asked for, by their names, while something new is made.
    pub hidden: HashSet<String>,
    /// Bones whose branch was opened or closed by hand, the other way than it is usually.
    turned: HashSet<String>,
    /// The bone in hand when the tree was shown last.
    seen: Option<Option<usize>>,
    /// Where the mark of each bone is, for who wants to point at it.
    pub places: Vec<(usize, Pos2)>,
}

/// What the tree has to know beside the character.
pub struct Wishes<'a> {
    pub chosen: Option<&'a str>,
    pub news: &'a Changes,
    pub clip: &'a str,
    /// A finished file has bones that can only be looked at.
    pub takes: bool,
}

fn own(c: &Character, bone: usize) -> Own {
    let name = &c.file.head.bones[bone].name;
    if c.file.head.chains.iter().any(|x| x.bones.contains(name)) {
        Own::Swings
    } else if c.legs.iter().any(|l| l.bones.contains(&bone)) {
        Own::Steps
    } else {
        Own::Nothing
    }
}

impl Tree {
    /// Hair, cloth and legs are closed until somebody opens them, because they move by themselves.
    fn open(&self, c: &Character, bone: usize) -> bool {
        let usual = own(c, bone) == Own::Nothing;
        usual != self.turned.contains(&c.file.head.bones[bone].name)
    }

    /// Opens every branch on the way to a bone.
    fn show(&mut self, c: &Character, bone: usize) {
        let mut at = c.parents[bone];
        while let Some(i) = at {
            if !self.open(c, i) {
                self.turn(c, i);
            }
            at = c.parents[i];
        }
    }

    fn turn(&mut self, c: &Character, bone: usize) {
        let name = &c.file.head.bones[bone].name;
        if !self.turned.remove(name) {
            self.turned.insert(name.clone());
        }
    }

    /// The bones that are in view, with their depth.
    fn rows(&self, c: &Character) -> Vec<(usize, usize)> {
        fn add(tree: &Tree, c: &Character, i: usize, deep: usize, out: &mut Vec<(usize, usize)>) {
            if tree.hidden.contains(&c.file.head.bones[i].name) {
                return;
            }
            out.push((i, deep));
            if tree.open(c, i) {
                for k in children(c, i) {
                    add(tree, c, k, deep + 1, out);
                }
            }
        }
        let mut out = vec![];
        for i in (0..c.parents.len()).filter(|i| c.parents[*i].is_none()) {
            add(self, c, i, 0, &mut out);
        }
        out
    }

    /// Gives the bone that was pressed.
    pub fn ui(&mut self, ui: &mut Ui, r: Rect, c: &Character, wishes: &Wishes) -> Option<String> {
        let chosen = wishes.chosen.and_then(|name| c.bone(name));
        // A bone that was taken somewhere else comes into view, once.
        let new = self.seen != Some(chosen);
        if new {
            self.seen = Some(chosen);
            if let Some(i) = chosen {
                self.show(c, i);
            }
        }
        let rows = self.rows(c);
        self.places.clear();
        let mut pressed = None;
        let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt("tree"));
        inside.shrink_clip_rect(r);
        let area = ScrollArea::vertical().auto_shrink(false);
        let shown = area.show(&mut inside, |ui| {
            let size = vec2(r.width(), ROW * rows.len() as f32 + 6.0);
            let (whole, _) = ui.allocate_exact_size(size, Sense::hover());
            for (n, (i, deep)) in rows.into_iter().enumerate() {
                let y = whole.top() + ROW * n as f32;
                let row = Rect::from_min_size(pos2(whole.left(), y), vec2(r.width(), ROW));
                let row = row.shrink2(vec2(6.0, 0.0));
                if r.contains(row.center()) {
                    self.places.push((i, row.right_center() - vec2(11.0, 0.0)));
                }
                let on = chosen == Some(i);
                if on && new {
                    look::into_view(ui, row);
                }
                if self.row(ui, row, c, i, deep, on, wishes) {
                    pressed = Some(c.file.head.bones[i].name.clone());
                }
            }
        });
        look::fade(inside.painter(), &shown, look::PANEL);
        pressed
    }

    #[allow(clippy::too_many_arguments)]
    fn row(
        &mut self,
        ui: &Ui,
        r: Rect,
        c: &Character,
        i: usize,
        deep: usize,
        on: bool,
        wishes: &Wishes,
    ) -> bool {
        let name = &c.file.head.bones[i].name;
        let p = ui.painter();
        let mut x = r.left() + 8.0 + STEP * deep as f32;
        let mut clicked = false;
        // The bone itself first, so that the arrow in front of it is above it.
        let mut light = false;
        let mut focus = None;
        if wishes.takes {
            let response = look::press(ui, r, &format!("bone {name}"), Some(on));
            light = response.hovered();
            clicked = response.clicked();
            focus = Some(response);
        }
        if on || light {
            p.rect_filled(r, 6.0, HOVER);
        }
        let y = r.center().y;
        let inner = children(c, i).count();
        if inner > 0 {
            let open = self.open(c, i);
            let place = Rect::from_center_size(pos2(x + 6.0, y), vec2(16.0, ROW));
            let what = if open { "Close" } else { "Open" };
            let response = look::press(ui, place, &format!("{what} {name}"), None);
            let picture = if open {
                "chevron-down"
            } else {
                "chevron-right"
            };
            let color = match (on, response.hovered()) {
                (_, true) => BRIGHT,
                (true, _) => ACCENT_LIGHT,
                _ => FAINT,
            };
            icon(p, place.center(), picture, 11.0, color);
            look::focus(p, &response, place, 3.0);
            if response.clicked() {
                self.turn(c, i);
                clicked = false;
            }
        }
        x += 20.0;
        let does = own(c, i);
        let picture = match does {
            Own::Nothing => "bone",
            Own::Swings => "waves",
            Own::Steps => "footprints",
        };
        let color = if on { ACCENT_LIGHT } else { FAINT };
        icon(p, pos2(x + 6.5, y), picture, 13.0, color);
        let (weight, color) = match (on, light) {
            (true, _) => (MEDIUM, BRIGHT),
            (_, true) => (TEXT, BRIGHT),
            _ => (TEXT, SOFT),
        };
        let at = pos2(x + 21.0, y);
        let end = look::text(p, at, Align2::LEFT_CENTER, name, weight, SIZE, color);
        let mut right = r.right() - 8.0;
        let news = wishes.news;
        let moved = news.clips.get(wishes.clip).is_some_and(|layers| {
            let of = |layer: &String| layer.split('.').next() == Some(&name[..]);
            layers.iter().any(of)
        });
        if moved || news.joints.contains(name) {
            p.circle_filled(pos2(right - 3.0, y), 3.0, look::NEWS);
            right -= 14.0;
        }
        // Said once, where it begins.
        let first = c.parents[i].is_none_or(|k| own(c, k) != does);
        let says = match does {
            Own::Swings if first => "swings".into(),
            Own::Steps if first => "steps".into(),
            Own::Nothing if inner > 0 && !self.open(c, i) => format!("{}", below(c, i)),
            _ => String::new(),
        };
        if right - end.right() > 46.0 {
            let at = pos2(right, y);
            look::text(
                p,
                at,
                Align2::RIGHT_CENTER,
                &says,
                TEXT,
                SMALL,
                if on { SOFT } else { FAINT },
            );
        }
        if let Some(response) = focus {
            look::focus(p, &response, r, 6.0);
        }
        clicked
    }
}

fn children(c: &Character, bone: usize) -> impl Iterator<Item = usize> + '_ {
    (0..c.parents.len()).filter(move |i| c.parents[*i] == Some(bone))
}

/// How many bones hang on this one, and on those.
fn below(c: &Character, bone: usize) -> usize {
    children(c, bone).map(|i| 1 + below(c, i)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_the_way_to_a_bone() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../godot/characters");
        let bytes = std::fs::read(root.join("kirana.bonekit")).unwrap();
        let c = Character::read(&bytes).unwrap();
        let mut tree = Tree::default();
        let has = |tree: &Tree, name: &str| {
            let i = c.bone(name).unwrap();
            tree.rows(&c).iter().any(|row| row.0 == i)
        };
        // Arms are open, hair and legs are not.
        assert!(has(&tree, "staff") && has(&tree, "pt1"));
        assert!(!has(&tree, "pt2") && !has(&tree, "ln_l"));
        tree.show(&c, c.bone("pt4").unwrap());
        assert!(has(&tree, "pt4") && !has(&tree, "ln_l"));
        let hips = c.bone("hips").unwrap();
        tree.turn(&c, hips);
        assert_eq!(tree.rows(&c).len(), 2);
        assert_eq!(below(&c, hips), c.parents.len() - 2);
    }
}
