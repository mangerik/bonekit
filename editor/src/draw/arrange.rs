//! Several shapes in one line, or with the same gaps between them.

use bonekit_core::edit;
use eframe::egui::{Rect, Ui, pos2, vec2};
use kurbo::{Affine, Vec2};

use super::{Draw, hold_of};
use crate::document::Document;
use crate::look;
use crate::paint::Painter;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Way {
    /// To one side of all of them: -1 for the left or the top, 0 for the middle, 1 for the right or the bottom.
    Side(i8),
    Gaps,
}

/// With the icon, the name, and whether it goes down instead of across.
const WAYS: [(&str, &str, Way, bool); 8] = [
    ("align-left", "Align left", Way::Side(-1), false),
    ("align-middle", "Align in the middle", Way::Side(0), false),
    ("align-right", "Align right", Way::Side(1), false),
    ("align-top", "Align at the top", Way::Side(-1), true),
    ("align-centre", "Align at half height", Way::Side(0), true),
    ("align-bottom", "Align at the bottom", Way::Side(1), true),
    ("gaps-across", "Even gaps across", Way::Gaps, false),
    ("gaps-down", "Even gaps down", Way::Gaps, true),
];

/// How far each has to go. They are given by where they begin and end.
fn moves(all: &[[f64; 2]], way: Way) -> Vec<f64> {
    let low = all.iter().map(|b| b[0]).fold(f64::MAX, f64::min);
    let high = all.iter().map(|b| b[1]).fold(f64::MIN, f64::max);
    match way {
        Way::Side(-1) => all.iter().map(|b| low - b[0]).collect(),
        Way::Side(0) => {
            let middle = |b: &[f64; 2]| (low + high - b[0] - b[1]) / 2.0;
            all.iter().map(middle).collect()
        }
        Way::Side(_) => all.iter().map(|b| high - b[1]).collect(),
        Way::Gaps => {
            // The first and the last one stay.
            let mut order: Vec<usize> = (0..all.len()).collect();
            order.sort_by(|a, b| (all[*a][0] + all[*a][1]).total_cmp(&(all[*b][0] + all[*b][1])));
            let [first, last] = [order[0], order[order.len() - 1]].map(|i| all[i]);
            let long = |b: &[f64; 2]| b[1] - b[0];
            let between: f64 = order[1..order.len() - 1]
                .iter()
                .map(|i| long(&all[*i]))
                .sum();
            let gap = (last[0] - first[1] - between) / (all.len() - 1) as f64;
            let mut out = vec![0.0; all.len()];
            let mut at = first[1];
            for i in &order[1..order.len() - 1] {
                out[*i] = at + gap - all[*i][0];
                at += gap + long(&all[*i]);
            }
            out
        }
    }
}

impl Draw {
    pub(super) fn arrange(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        y: &mut f32,
        document: &mut Document,
        painter: &Painter,
        now: f64,
    ) {
        let p = ui.painter().with_clip_rect(r);
        look::section(&p, r, y, "Arrange", "", "");
        let mut pressed = None;
        for (n, (picture, name, way, down)) in WAYS.into_iter().enumerate() {
            let gap = 12.0 * [n > 2, n > 5].into_iter().filter(|g| *g).count() as f32;
            let at = pos2(r.left() + look::RIM - 6.0 + 32.0 * n as f32 + gap, *y);
            let place = Rect::from_min_size(at, vec2(28.0, 28.0));
            if way == Way::Gaps && self.chosen.len() < 3 {
                look::idle_tool(ui, place, picture, name, "Needs three shapes or more");
            } else if look::tool(ui, place, picture, name, "", None).clicked() {
                pressed = Some((way, down));
            }
        }
        *y += 28.0;
        look::section_ends(&p, r, y);
        self.unites(ui, r, y, document, painter, now);
        if let Some((way, down)) = pressed {
            self.arrange_to(document, way, down, now);
        }
    }

    fn arrange_to(&mut self, document: &mut Document, way: Way, down: bool, now: f64) {
        let Some(scene) = self.scene.clone() else {
            return;
        };
        let holds = self.chosen.iter();
        let holds = holds.filter_map(|i| Some((*i, hold_of(&scene, *i)?.upright())));
        let holds: Vec<_> = holds.collect();
        let ends = |b: &kurbo::Rect| if down { [b.y0, b.y1] } else { [b.x0, b.x1] };
        let ends: Vec<_> = holds.iter().map(|h| ends(&h.1)).collect();
        if ends.len() < if way == Way::Gaps { 3 } else { 2 } {
            return self.say("Too few of these cover a place that could be measured", now);
        }
        let by = moves(&ends, way);
        let moves = holds.iter().zip(by).filter(|(_, by)| by.abs() > 1e-6);
        let moves: Vec<_> = moves
            .map(|((i, _), by)| {
                let by = if down {
                    Vec2::new(0.0, by)
                } else {
                    Vec2::new(by, 0.0)
                };
                (*i, self.in_file(*i, Affine::translate(by)))
            })
            .collect();
        document.end_gesture();
        self.put(document, edit::place(&document.drawing, &moves), None, now);
        document.end_gesture();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_go_to_one_line_and_get_even_gaps() {
        let all = [[10.0, 30.0], [100.0, 110.0], [40.0, 80.0]];
        assert_eq!(moves(&all, Way::Side(-1)), [0.0, -90.0, -30.0]);
        assert_eq!(moves(&all, Way::Side(0)), [40.0, -45.0, 0.0]);
        assert_eq!(moves(&all, Way::Side(1)), [80.0, 0.0, 30.0]);
        // 70 units between the outer ones, of which the one in the middle takes 40.
        assert_eq!(moves(&all, Way::Gaps), [0.0, 0.0, 5.0]);
        // The order in the file does not matter, and neither do shapes that lie over each other.
        let over = [[0.0, 50.0], [10.0, 40.0], [30.0, 60.0]];
        let new = moves(&over, Way::Gaps);
        assert_eq!([new[0], new[2]], [0.0, 0.0]);
        let gaps = [10.0 + new[1] - 50.0, 30.0 - 40.0 - new[1]];
        assert_eq!(gaps[0], gaps[1]);
    }
}
