//! The marks of the agents, from Lobe Icons (MIT, see fonts/LOBE-ICONS.txt). They are trademarks of their owners and
//! stand here only to name the agent that a person connects to. A program of one's own has a plain letter.

use eframe::egui::{Align2, Color32, CornerRadius, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};

use crate::agents::SERVICE;
use crate::icons::icon;
use crate::look::{self, BOLD};

/// The agent, and the file of its mark: filled paths of one colour in a square of 24.
const MARKS: [(&str, &str); 8] = [
    ("claude", include_str!("../brands/claude.svg")),
    ("codex", include_str!("../brands/codex.svg")),
    ("copilot", include_str!("../brands/githubcopilot.svg")),
    ("gemini", include_str!("../brands/gemini.svg")),
    ("antigravity", include_str!("../brands/antigravity.svg")),
    ("opencode", include_str!("../brands/opencode.svg")),
    ("cursor", include_str!("../brands/cursor.svg")),
    ("goose", include_str!("../brands/goose.svg")),
];

/// The outlines of the mark of this agent, as one path.
pub fn path(id: &str) -> Option<String> {
    let (_, file) = MARKS.iter().find(|m| m.0 == id)?;
    let all = file
        .split(" d=\"")
        .skip(1)
        .filter_map(|d| d.split('"').next());
    Some(all.collect::<Vec<_>>().join(" "))
}

/// The plain sign of one without a mark: the first letter of its name.
pub fn letter(p: &Painter, middle: Pos2, name: &str, size: f32, color: Color32) {
    let r = Rect::from_center_size(middle, Vec2::splat(size));
    let edge = Stroke::new(1.0, color.gamma_multiply(0.55));
    let round = CornerRadius::same((0.24 * size) as u8);
    p.rect_stroke(r, round, edge, StrokeKind::Inside);
    let first: String = name.chars().take(1).collect();
    let size = (0.64 * size).round();
    look::text(
        p,
        middle,
        Align2::CENTER_CENTER,
        &first.to_uppercase(),
        BOLD,
        size,
        color,
    );
}

/// The tile that stands for an agent, quieter for one that is not here.
pub fn tile(p: &Painter, r: Rect, id: &str, here: bool) {
    let round = 0.27 * r.width();
    p.rect_filled(r, round, look::WELL);
    let edge = Stroke::new(1.0, if here { look::EDGE } else { look::LINE });
    p.rect_stroke(r, round, edge, StrokeKind::Inside);
    let color = if here { look::BRIGHT } else { look::MUTED };
    let size = (0.52 * r.width()).round();
    match path(id).is_some() || id == SERVICE {
        true => icon(p, r.center(), &format!("@{id}"), size, color),
        false => {
            let first: String = id.chars().take(1).collect();
            let size = (0.42 * r.width()).round();
            let first = first.to_uppercase();
            look::text(
                p,
                r.center(),
                Align2::CENTER_CENTER,
                &first,
                BOLD,
                size,
                color,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::MAKERS;

    #[test]
    fn every_agent_has_a_mark_that_can_be_read() {
        assert_eq!(MARKS.len(), MAKERS.len());
        for id in MAKERS.iter().map(|m| m.id) {
            let path = path(id).expect(id);
            assert!(
                kurbo::BezPath::from_svg(&path).is_ok_and(|p| p.elements().len() > 4),
                "{id}"
            );
        }
    }
}
