//! The marks of the agents, from Lobe Icons (MIT, see fonts/LOBE-ICONS.txt). They belong to their makers, so an agent
//! whose maker allows its mark only with a permission stands here with a plain letter instead: Claude Code, Codex, GitHub
//! Copilot, Gemini CLI and Antigravity. With a permission its file goes into `brands/` and one line into the list.

use eframe::egui::{Align2, Color32, CornerRadius, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};

use crate::icons::icon;
use crate::look::{self, BOLD};

/// The agent, and the file of its mark: filled paths of one colour in a square of 24.
const MARKS: [(&str, &str); 3] = [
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
    match path(id) {
        Some(_) => icon(p, r.center(), &format!("@{id}"), size, color),
        None => {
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
    fn marks_belong_to_agents_and_can_be_read() {
        for (id, _) in MARKS {
            assert!(MAKERS.iter().any(|m| m.id == id), "{id}");
            let path = path(id).unwrap();
            assert!(
                kurbo::BezPath::from_svg(&path).is_ok_and(|p| p.elements().len() > 4),
                "{id}"
            );
        }
        // Their makers have to be asked first.
        for id in ["claude", "codex", "copilot", "gemini", "antigravity"] {
            assert_eq!(path(id), None, "{id}");
        }
    }
}
