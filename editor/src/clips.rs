//! The clips on the left, one row each, with a small picture of the character in that pose and the length.

use std::collections::HashSet;

use bonekit_play::{Character, Clip};
use eframe::egui::{Align2, Color32, Id, Rect, ScrollArea, Sense, Ui, UiBuilder, pos2, vec2};
use eframe::wgpu;

use crate::agent::Changes;
use crate::app::Shown;
use crate::look::{self, BRIGHT, FAINT, GOLD, GOLDEN, MEDIUM, RAISED, SHEET, TEXT};
use crate::paint::{Atlas, Canvas, Painter, View};

/// Px of a small picture.
const FILM: f32 = 24.0;
const ROW: f32 = 30.0;
const GROUP: f32 = 24.0;

/// Clips in the order in which a character is made, with a heading for each group.
pub fn groups(c: &Character) -> Vec<(&'static str, Vec<usize>)> {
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

#[derive(Default)]
pub struct Films {
    /// Groups of the list that are folded.
    closed: HashSet<&'static str>,
    /// With the version of the character that is on it.
    films: Vec<(u64, Canvas)>,
}

impl Films {
    /// Paints what is missing or old, a few per frame so that the window stays quick. True when all are there.
    pub fn refresh(&mut self, painter: &Painter, shown: &Shown, zoom: f32) -> bool {
        let c = &shown.finished.character;
        // Painted twice as large as shown, because edges are made for larger sizes.
        let zoom = 2.0 * zoom;
        let side = (FILM * zoom).round() as u32;
        self.films.truncate(c.clips.len());
        let mut painted = 0;
        for i in 0..c.clips.len() {
            let old = self.films.get(i);
            if old.is_some_and(|f| f.0 == shown.version && f.1.size() == [side; 2]) {
                continue;
            }
            if painted == 4 {
                return false;
            }
            let canvas = portrait(painter, &shown.atlas, c, i, side);
            let film = (shown.version, canvas);
            match self.films.get_mut(i) {
                Some(old) => *old = film,
                None => self.films.push(film),
            }
            painted += 1;
        }
        true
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
        let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt("clips"));
        inside.shrink_clip_rect(r);
        let area = ScrollArea::vertical().auto_shrink(false);
        area.show(&mut inside, |ui| {
            let open = |s: &Films, g: &str| !s.closed.contains(g);
            let high = groups.iter().map(|g| match open(self, g.0) {
                true => GROUP + ROW * g.1.len() as f32,
                false => GROUP,
            });
            let size = vec2(r.width(), high.sum::<f32>() + 8.0);
            let (whole, _) = ui.allocate_exact_size(size, Sense::hover());
            let mut y = whole.top();
            for (title, clips) in groups {
                let row = Rect::from_min_size(pos2(whole.left(), y), vec2(r.width(), GROUP));
                let count = clips.len();
                if look::fold(ui, row, title, count, open(self, title))
                    && !self.closed.remove(title)
                {
                    self.closed.insert(title);
                }
                y += GROUP;
                if !open(self, title) {
                    continue;
                }
                for i in clips {
                    let row = Rect::from_min_size(pos2(whole.left(), y), vec2(r.width(), ROW));
                    let name = &c.clips[i].name;
                    if self.row(
                        ui,
                        row,
                        c,
                        i,
                        Some(i) == chosen,
                        news.clips.contains_key(name),
                    ) {
                        pressed = Some(i);
                    }
                    y += ROW;
                }
            }
        });
        pressed
    }

    fn row(&self, ui: &Ui, r: Rect, c: &Character, i: usize, on: bool, news: bool) -> bool {
        let clip = &c.clips[i];
        let response = look::press(ui, r, &clip.name, Some(on));
        let seen = Id::unique("seen");
        if on && ui.ctx().memory(|m| m.data.get_temp(seen) != Some(i)) {
            response.scroll_to_me(None);
            ui.ctx().memory_mut(|m| m.data.insert_temp(seen, i));
        }
        let p = ui.painter();
        if on || response.hovered() {
            p.rect_filled(r, 0.0, if on { GOLDEN } else { RAISED });
        }
        let film = Rect::from_center_size(r.left_center() + vec2(24.0, 0.0), [FILM; 2].into());
        p.rect_filled(film, 4.0, SHEET);
        if let Some((_, canvas)) = self.films.get(i) {
            p.image(canvas.id, film, look::whole(), Color32::WHITE);
        }
        let at = r.left_center() + vec2(46.0, 0.0);
        let weight = if on { MEDIUM } else { TEXT };
        look::text(p, at, Align2::LEFT_CENTER, &clip.name, weight, 12.0, BRIGHT);
        let at = r.right_center() - vec2(12.0, 0.0);
        let color = if on { GOLD } else { FAINT };
        let length = format!("{:.2}", clip.length);
        let end = look::text(p, at, Align2::RIGHT_CENTER, &length, TEXT, 11.0, color);
        if news {
            let at = pos2(end.left() - 10.0, r.center().y);
            p.circle_filled(at, 3.0, look::NEWS);
        }
        look::focus(p, &response, r, 0.0);
        response.clicked()
    }
}
