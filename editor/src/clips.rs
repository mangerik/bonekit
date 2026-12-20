//! The clips on the left, one row each, in groups that fold. And the moment that shows best what a clip is.

use std::collections::HashSet;

use bonekit_play::{Character, Clip};
use eframe::egui::{Align2, Id, Pos2, Rect, ScrollArea, Sense, Ui, UiBuilder, pos2, vec2};
use eframe::wgpu;

use crate::agent::Changes;
use crate::look::{self, BRIGHT, HOVER, MEDIUM, SIZE, SOFT, TEXT};
use crate::paint::{Atlas, Canvas, Painter, View};

const ROW: f32 = look::ROW;
const GROUP: f32 = look::LANE;

/// Clips in the order in which a character is made, with a heading for each group.
pub fn groups(c: &Character) -> Vec<(&'static str, Vec<usize>)> {
    if c.is_mascot() {
        let own = (0..c.clips.len()).filter(|i| c.clips[*i].action.is_some());
        return vec![
            ("Standing", c.clip("idle").into_iter().collect()),
            ("Clips", own.collect()),
        ];
    }
    let known = |names: &[&str]| names.iter().filter_map(|n| c.clip(n)).collect::<Vec<_>>();
    let strike = |n: &u32| c.clip(&format!("attack{n}"));
    let mut fights = known(&["attack"]);
    fights.extend((2..).map_while(|n| strike(&n)));
    fights.extend(known(&["attack_run", "attack_air", "block"]));
    let mut out = vec![
        ("Ground", known(&["idle", "walk", "run", "brake", "crouch"])),
        ("Air", known(&["rise", "top", "fall", "land"])),
        ("Fight", fights),
        ("Hurt", known(&["hurt", "stun", "defeated", "get_up"])),
    ];
    let listed: Vec<usize> = out.iter().flat_map(|g| &g.1).copied().collect();
    let own = (0..c.clips.len()).filter(|i| !listed.contains(i)).collect();
    out.push(("Its own", own));
    out.retain(|g| !g.1.is_empty());
    out
}

/// The second that shows best what a clip is.
pub fn telling(c: &Character, clip: &Clip) -> f64 {
    if let Some((cycle, _)) = c.gait(&clip.name) {
        return 0.3 * cycle;
    }
    let action = clip.action.as_ref();
    match action.and_then(|a| a.active) {
        Some([start, end]) => 0.6 * start + 0.4 * end,
        None if action.is_some_and(|a| a.hold) || clip.name == "block" => clip.length,
        None => 0.35 * clip.length,
    }
}

/// The character in the moment that shows a clip best, in a square of so many pixels.
pub fn portrait(painter: &Painter, atlas: &Atlas, c: &Character, clip: usize, side: u32) -> Canvas {
    let t = telling(c, &c.clips[clip]);
    let frame = c.frame(&c.pose(clip, t), Some((clip, t)));
    // A slash may leave the picture, the character itself may not.
    let body = c.frame(&c.pose(clip, t), None);
    let xs = || body.vertices.iter().map(|v| v.at[0]);
    let (low, high) = (xs().fold(0.0, f32::min), xs().fold(0.0, f32::max));
    let size = side as f32;
    let tall = size * 0.84 / -c.bounds[0][1];
    let scale = tall.min(size * 0.96 / (high - low));
    let view = View {
        scale: [scale; 2],
        shift: [size / 2.0 - (low + high) / 2.0 * scale, size * 0.92],
    };
    let mut canvas = painter.canvas([side; 2]);
    let clear = Some(wgpu::Color::TRANSPARENT);
    painter.draw(&frame, atlas, &mut canvas, view, clear);
    canvas
}

/// The list of clips.
#[derive(Default)]
pub struct Moves {
    /// Groups that are folded.
    closed: HashSet<&'static str>,
    /// Where the mark of each clip is, for who wants to point at it.
    pub places: Vec<(usize, Pos2)>,
}

impl Moves {
    /// How high the list is with what is open in it.
    pub fn high(&self, c: &Character) -> f32 {
        let one = |g: &(&str, Vec<usize>)| match self.closed.contains(g.0) {
            true => GROUP,
            false => GROUP + ROW * g.1.len() as f32,
        };
        groups(c).iter().map(one).sum::<f32>() + 6.0
    }

    /// Gives the clip that was pressed.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        c: &Character,
        chosen: Option<usize>,
        news: &Changes,
    ) -> Option<usize> {
        // A clip that was chosen somewhere else must not hide in a closed group.
        let seen = Id::unique("seen");
        let groups = groups(c);
        if let Some(i) = chosen.filter(|i| ui.ctx().memory(|m| m.data.get_temp(seen) != Some(*i)))
            && let Some(group) = groups.iter().find(|g| g.1.contains(&i))
        {
            self.closed.remove(group.0);
        }
        let mut pressed = None;
        self.places.clear();
        let size = vec2(r.width(), self.high(c));
        let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt("clips"));
        inside.shrink_clip_rect(r);
        let area = ScrollArea::vertical().auto_shrink(false);
        let shown = area.show(&mut inside, |ui| {
            let (whole, _) = ui.allocate_exact_size(size, Sense::hover());
            let mut y = whole.top();
            for (title, clips) in groups {
                let open = !self.closed.contains(title);
                let row = Rect::from_min_size(pos2(whole.left(), y), vec2(r.width(), GROUP));
                let row = row.shrink2(vec2(look::RIM, 0.0));
                let count = clips.len();
                if look::fold(ui, row, title, count, open) && !self.closed.remove(title) {
                    self.closed.insert(title);
                }
                y += GROUP;
                if !open {
                    continue;
                }
                for i in clips {
                    let row = Rect::from_min_size(pos2(whole.left(), y), vec2(r.width(), ROW));
                    if r.contains(row.center()) {
                        self.places.push((i, row.right_center() - vec2(17.0, 0.0)));
                    }
                    let news = news.clips.contains_key(&c.clips[i].name);
                    if self::row(ui, row, c, i, Some(i) == chosen, news) {
                        pressed = Some(i);
                    }
                    y += ROW;
                }
            }
        });
        look::fade(inside.painter(), &shown, look::PANEL);
        pressed
    }
}

fn row(ui: &Ui, r: Rect, c: &Character, i: usize, on: bool, news: bool) -> bool {
    let clip = &c.clips[i];
    let r = r.shrink2(vec2(6.0, 0.0));
    let response = look::press(ui, r, &clip.name, Some(on));
    let seen = Id::unique("seen");
    if on && ui.ctx().memory(|m| m.data.get_temp(seen) != Some(i)) {
        look::into_view(ui, r);
        ui.ctx().memory_mut(|m| m.data.insert_temp(seen, i));
    }
    let p = ui.painter();
    if on || response.hovered() {
        p.rect_filled(r, 6.0, HOVER);
    }
    let at = r.left_center() + vec2(26.0, 0.0);
    let (weight, color) = match (on, response.hovered()) {
        (true, _) => (MEDIUM, BRIGHT),
        (_, true) => (TEXT, BRIGHT),
        _ => (TEXT, SOFT),
    };
    look::text(p, at, Align2::LEFT_CENTER, &clip.name, weight, SIZE, color);
    if news {
        let at = r.right_center() - vec2(11.0, 0.0);
        p.circle_filled(at, 3.0, look::NEWS);
    }
    look::focus(p, &response, r, 6.0);
    let length = format!("{:.2} s", clip.length);
    response.on_hover_text(length).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headings(id: &str) -> Vec<String> {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../characters");
        let built = bonekit_core::compile_folder(&folder.join(id)).ok().unwrap();
        let c = Character::read(&built.bytes).unwrap();
        let name = |i: &usize| c.clips[*i].name.clone();
        let one = |(title, clips): (&str, Vec<usize>)| {
            let clips: Vec<String> = clips.iter().map(name).collect();
            format!("{title}: {}", clips.join(" "))
        };
        groups(&c).into_iter().map(one).collect()
    }

    #[test]
    fn the_headings_fit_the_kind_of_character() {
        let mascot = ["Standing: idle", "Clips: wave cheer nod talk"];
        assert_eq!(headings("_mascot"), mascot);
        let game = [
            "Ground: idle walk run brake crouch",
            "Air: rise top fall land",
            "Fight: attack attack_air block",
            "Hurt: hurt stun defeated get_up",
        ];
        assert_eq!(headings("_template"), game);
    }
}
