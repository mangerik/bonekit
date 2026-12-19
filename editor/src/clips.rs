//! The clips on the left, each as a small stage with the character in that pose.

use bonekit_play::{Character, Clip};
use eframe::egui::{
    Align2, Color32, CornerRadius, Id, Rect, ScrollArea, Sense, Ui, UiBuilder, pos2, vec2,
};
use eframe::wgpu;

use crate::agent::Changes;
use crate::app::Shown;
use crate::look::{self, BOLD, GRASS, MIST, PIN, TEXT};
use crate::paint::{Canvas, Painter, View};

const CARD: [f32; 2] = [80.0, 76.0];
const DIM: Color32 = Color32::from_rgb(0x9b, 0xb9, 0xc0);
const DIM_GRASS: Color32 = Color32::from_rgb(0x6f, 0x93, 0x6c);

/// Clips in the order in which a character is made, with a heading for each group.
pub fn groups(c: &Character) -> Vec<(&'static str, Vec<usize>)> {
    let known = |names: &[&str]| names.iter().filter_map(|n| c.clip(n)).collect::<Vec<_>>();
    let mut out = vec![
        ("Moves", known(&["idle", "walk", "run", "brake"])),
        ("Jump", known(&["crouch", "rise", "top", "fall", "land"])),
    ];
    let strike = |n: &u32| c.clip(&format!("attack{n}"));
    let mut fights = known(&["attack"]);
    fights.extend((2..).map_while(|n| strike(&n)));
    let others = [
        "attack_run",
        "attack_air",
        "block",
        "stun",
        "hurt",
        "defeated",
        "get_up",
    ];
    fights.extend(known(&others));
    let listed: Vec<usize> = out
        .iter()
        .flat_map(|g| &g.1)
        .chain(&fights)
        .copied()
        .collect();
    let own = (0..c.clips.len()).filter(|i| !listed.contains(i)).collect();
    out.extend([("Fight", fights), ("Its own", own)]);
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

pub enum Pressed {
    Clip(usize),
    /// The button under the last one.
    More,
}

#[derive(Default)]
pub struct Films {
    /// With the version of the character that is on it.
    films: Vec<(u64, Canvas)>,
}

impl Films {
    /// Paints what is missing or old, a few per frame so that the window stays quick. True when all are there.
    pub fn refresh(&mut self, painter: &Painter, shown: &Shown, zoom: f32) -> bool {
        let c = &shown.finished.character;
        // Painted twice as large as shown, because edges are made for larger sizes.
        let zoom = 2.0 * zoom;
        let size = CARD.map(|n| (n * zoom).round() as u32);
        self.films.truncate(c.clips.len());
        let tall = CARD[1] * 0.74 / -c.bounds[0][1];
        let mut painted = 0;
        for (i, clip) in c.clips.iter().enumerate() {
            let old = self.films.get(i);
            if old.is_some_and(|f| f.0 == shown.version && f.1.size() == size) {
                continue;
            }
            if painted == 4 {
                return false;
            }
            let t = telling(c, clip);
            let frame = c.frame(&c.pose(i, t), Some((i, t)));
            // A slash may leave the card, the character itself may not.
            let body = c.frame(&c.pose(i, t), None);
            let xs = || body.vertices.iter().map(|v| v.at[0]);
            let (low, high) = (xs().fold(0.0, f32::min), xs().fold(0.0, f32::max));
            let scale = tall.min(CARD[0] * 0.94 / (high - low)) * zoom;
            let middle = (low + high) / 2.0 * scale;
            let view = View {
                scale: [scale; 2],
                shift: [size[0] as f32 / 2.0 - middle, (CARD[1] - 6.0) * zoom],
            };
            let mut canvas = painter.canvas(size);
            let clear = Some(wgpu::Color::TRANSPARENT);
            painter.draw(&frame, &shown.atlas, &mut canvas, view, clear);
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
        &self,
        ui: &mut Ui,
        r: Rect,
        c: &Character,
        chosen: Option<usize>,
        news: &Changes,
        more: Option<&str>,
    ) -> Option<Pressed> {
        let mut pressed = None;
        let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt("clips"));
        let area = ScrollArea::vertical().auto_shrink(false);
        area.show(&mut inside, |ui| {
            let groups = groups(c);
            let rows = |n: usize| n.div_ceil(2) as f32;
            let high = groups.iter().map(|g| 30.0 + 98.0 * rows(g.1.len()));
            let last = if more.is_some() { 48.0 } else { 0.0 };
            let size = vec2(r.width(), high.sum::<f32>() + 16.0 + last);
            let (whole, _) = ui.allocate_exact_size(size, Sense::hover());
            let mut y = whole.top();
            for (title, clips) in groups {
                let at = pos2(whole.left() + 18.0, y + 8.0);
                look::text(ui.painter(), at, Align2::LEFT_TOP, title, BOLD, 15.0, MIST);
                y += 34.0;
                for (n, i) in clips.iter().enumerate() {
                    let x = whole.left() + 16.0 + 84.0 * (n % 2) as f32;
                    let at = pos2(x, y + 98.0 * (n / 2) as f32);
                    let r = Rect::from_min_size(at, CARD.into());
                    if self.card(ui, r, c, *i, Some(*i) == chosen) {
                        pressed = Some(Pressed::Clip(*i));
                    }
                    if news.clips.contains_key(&c.clips[*i].name) {
                        let at = r.right_top() + vec2(-9.0, 9.0);
                        ui.painter().circle_filled(at, 7.5, Color32::WHITE);
                        ui.painter().circle_filled(at, 5.5, look::NEWS);
                    }
                }
                y += 98.0 * rows(clips.len()) - 4.0;
            }
            if let Some(name) = more {
                let at = pos2(whole.left() + 16.0, y + 8.0);
                let r = Rect::from_min_size(at, vec2(164.0, 34.0));
                let response = look::press(ui, r, name, None);
                let p = ui.painter();
                let light = if response.hovered() { 0.3 } else { 0.14 };
                p.rect_filled(r, 10.0, MIST.gamma_multiply(light));
                let center = Align2::CENTER_CENTER;
                look::text(p, r.center(), center, name, BOLD, 14.5, Color32::WHITE);
                look::focus(p, &response, r, 10.0);
                if response.clicked() {
                    pressed = Some(Pressed::More);
                }
            }
        });
        pressed
    }

    fn card(&self, ui: &mut Ui, r: Rect, c: &Character, i: usize, on: bool) -> bool {
        let name = &c.clips[i].name;
        let response = look::press(ui, r.with_max_y(r.bottom() + 20.0), name, Some(on));
        if on
            && !ui
                .ctx()
                .memory(|m| m.data.get_temp(Id::unique("seen")) == Some(i))
        {
            response.scroll_to_me(None);
            ui.ctx()
                .memory_mut(|m| m.data.insert_temp(Id::unique("seen"), i));
        }
        let p = ui.painter();
        let light = on || response.hovered();
        if on {
            p.rect_filled(r.expand(4.0), 12.0, PIN);
        }
        p.rect_filled(r, 9.0, if light { look::SKY_LOW } else { DIM });
        let round = CornerRadius {
            nw: 0,
            ne: 0,
            sw: 9,
            se: 9,
        };
        let ground = r.with_min_y(r.bottom() - 10.0);
        p.rect_filled(ground, round, if light { GRASS } else { DIM_GRASS });
        if let Some((_, canvas)) = self.films.get(i) {
            p.image(canvas.id, r, look::whole(), Color32::WHITE);
        }
        let (weight, color) = if on {
            (BOLD, PIN)
        } else {
            (TEXT, Color32::WHITE)
        };
        let at = pos2(r.center().x, r.bottom() + 4.0);
        look::text(p, at, Align2::CENTER_TOP, name, weight, 13.5, color);
        look::focus(p, &response, r, 9.0);
        response.clicked()
    }
}
