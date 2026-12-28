//! Somebody is just being drawn: the picture beside "Blank canvas" on the start screen and in the welcome.

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, vec2};
use kurbo::BezPath;

use crate::icons::icon;
use crate::look::{self, ACCENT, ACCENT_LIGHT};

/// How large it was drawn.
const SIZE: [f32; 2] = [240.0, 280.0];
const BODY: Color32 = Color32::from_rgb(0x63, 0x5B, 0xFF);
const BEHIND: Color32 = Color32::from_rgb(0x4A, 0x40, 0xD8);
const EGG: &str = "M156 93C196 93 221 130 221 172C221 214 194 240 156 240C117 240 90 212 90 166C90 124 116 93 156 93Z";
/// What is not filled yet: two ears and the tail.
const LINES: [&str; 3] = [
    "M118 106C100 84 86 56 92 38C97 18 108 12 118 18C140 30 154 60 157 92",
    "M146 54C148 24 160 10 170 10C188 10 204 46 202 74C202 90 200 102 197 112",
    "M94 192C74 198 40 186 42 160C44 144 62 142 52 126C44 112 12 114 8 165C6 196 24 216 52 230C74 246 92 240 106 222",
];
const POINTS: [[f32; 2]; 6] = [
    [113.0, 16.0],
    [92.0, 45.0],
    [40.0, 119.0],
    [51.0, 143.0],
    [47.0, 181.0],
    [52.0, 230.0],
];

fn rings(path: &str, at: impl Fn([f32; 2]) -> Pos2) -> Vec<Pos2> {
    let mut out = vec![];
    let path = BezPath::from_svg(path).expect("it is part of the program");
    kurbo::flatten(path, 0.2, |e| {
        if let Some(p) = e.end_point() {
            out.push(at([p.x as f32, p.y as f32]));
        }
    });
    out
}

/// In the middle of `r`, as large as it fits.
pub fn paint(p: &Painter, r: Rect) {
    let scale = (r.width() / SIZE[0]).min(r.height() / SIZE[1]);
    let corner = r.center() - vec2(SIZE[0], SIZE[1]) * scale / 2.0;
    let at = |[x, y]: [f32; 2]| corner + vec2(x, y) * scale;
    for (x, color) in [(180.0, BEHIND), (149.0, BODY)] {
        let leg = Rect::from_min_max(at([x - 8.0, 225.0]), at([x + 8.0, 264.0]));
        p.rect_filled(leg, 3.0 * scale, color);
        let foot = Rect::from_min_max(at([x - 11.0, 254.0]), at([x + 20.0, 270.0]));
        p.rect_filled(foot, 8.0 * scale, color);
    }
    let line = Stroke::new((1.3 * scale).max(1.0), look::white(0.3));
    for path in LINES {
        p.add(Shape::line(rings(path, at), line));
    }
    p.add(Shape::convex_polygon(rings(EGG, at), BODY, Stroke::NONE));
    for x in [162.0, 197.0] {
        p.circle_filled(at([x, 148.0]), 14.0 * scale, Color32::WHITE);
        p.circle_filled(at([x + 5.0, 149.0]), 7.5 * scale, look::PAGE);
    }
    for point in &POINTS {
        p.circle(
            at(*point),
            3.6 * scale,
            look::RAISED,
            Stroke::new(1.2, look::white(0.55)),
        );
    }
    // The point that is pulled just now.
    let ends = [[8.0, 121.0], [8.0, 205.0]].map(at);
    p.line_segment(ends, Stroke::new((1.4 * scale).max(1.0), ACCENT_LIGHT));
    for end in ends {
        p.circle_filled(end, 3.2 * scale, ACCENT_LIGHT);
    }
    p.circle(
        at([8.0, 165.0]),
        5.4 * scale,
        ACCENT,
        Stroke::new(1.6 * scale, Color32::WHITE),
    );
    let nib = at([23.0, 135.0]);
    icon(
        p,
        nib + vec2(1.0, 1.0),
        "pen-tool",
        22.0 * scale,
        Color32::from_black_alpha(160),
    );
    icon(p, nib, "pen-tool", 22.0 * scale, Color32::WHITE);
}
