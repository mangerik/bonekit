//! The small pointers of the agent with their tags. egui puts letters and rectangles on whole pixels, which would shake
//! while something moves slowly, so all of this is painted as triangles that may lie anywhere.

use eframe::egui::{Color32, Galley, Mesh, Painter, Pos2, Rect, Shape, Vec2, pos2, vec2};

use crate::look::{self, MEDIUM, NEWS, TEXT, white};

/// The colour of the agent, and soft ones beside it for its several pieces of work.
const TINTS: [Color32; 6] = [
    NEWS,
    Color32::from_rgb(0xb3, 0xa5, 0xe0),
    Color32::from_rgb(0x9c, 0xc4, 0xb0),
    Color32::from_rgb(0xd6, 0xbf, 0x9c),
    Color32::from_rgb(0xd4, 0xa5, 0xb4),
    Color32::from_rgb(0x9a, 0xc1, 0xd2),
];
const ON_TAG: Color32 = Color32::from_rgb(0x0d, 0x15, 0x24);
const HIGH: f32 = 18.0;

pub struct Pointer {
    pub tip: Pos2,
    /// Where the tag hangs, a little behind the pointer.
    pub hangs: Pos2,
    /// From 0 to 1.
    pub there: f32,
    /// The tag hangs to the left.
    pub left: bool,
    /// And above it.
    pub up: bool,
    /// Only the agent itself says its name.
    pub name: Option<String>,
    pub words: String,
    pub before: String,
    /// How far the words have changed from those before.
    pub new: f32,
    pub tint: usize,
}

/// The corners of the arrow, its tip at the beginning, and a point from which all of it can be seen.
const ARROW: [Vec2; 4] = [
    vec2(0.0, 0.0),
    vec2(12.4, 5.0),
    vec2(6.9, 6.9),
    vec2(5.0, 12.4),
];
const WITHIN: Vec2 = vec2(4.6, 4.6);

/// A shape with round corners, which can be seen as a whole from `middle`.
fn round(corners: &[Pos2], by: f32) -> Vec<Pos2> {
    let n = corners.len();
    let mut out = vec![];
    for i in 0..n {
        let (a, b, c) = (corners[(i + n - 1) % n], corners[i], corners[(i + 1) % n]);
        let towards = |to: Pos2| {
            let way = to - b;
            b + way.normalized() * by.min(way.length() / 2.0)
        };
        let (from, to) = (towards(a), towards(c));
        for k in 0..=6 {
            let t = k as f32 / 6.0;
            let (p, q) = (from.lerp(b, t), b.lerp(to, t));
            out.push(p.lerp(q, t));
        }
    }
    out
}

/// Fills it, `grow` larger than it is, with an edge that fades over `soft`.
fn fill(mesh: &mut Mesh, shape: &[Pos2], middle: Pos2, grow: f32, soft: f32, color: Color32) {
    let n = shape.len();
    let first = mesh.vertices.len() as u32;
    mesh.colored_vertex(middle, color);
    for i in 0..n {
        let side = shape[(i + 1) % n] - shape[(i + n - 1) % n];
        let out = vec2(side.y, -side.x).normalized();
        mesh.colored_vertex(shape[i] + out * (grow - soft / 2.0), color);
        mesh.colored_vertex(shape[i] + out * (grow + soft / 2.0), Color32::TRANSPARENT);
    }
    for i in 0..n as u32 {
        let next = (i + 1) % n as u32;
        let (a, b) = (first + 1 + 2 * i, first + 1 + 2 * next);
        mesh.add_triangle(first, a, b);
        mesh.add_triangle(a, a + 1, b + 1);
        mesh.add_triangle(a, b + 1, b);
    }
}

fn write(mesh: &mut Mesh, text: &Galley, at: Pos2, there: f32, grain: Vec2) {
    for row in &text.rows {
        let first = mesh.vertices.len() as u32;
        let from = &row.visuals.mesh;
        mesh.indices.extend(from.indices.iter().map(|i| i + first));
        mesh.vertices.extend(from.vertices.iter().map(|v| {
            let mut v = *v;
            v.pos = at + row.pos.to_vec2() + v.pos.to_vec2();
            v.uv = (v.uv.to_vec2() * grain).to_pos2();
            v.color = v.color.gamma_multiply(there);
            v
        }));
    }
}

impl Pointer {
    /// All of it as one shape, kept within `r`.
    pub fn shape(&self, p: &Painter, r: Rect) -> Shape {
        let mut mesh = Mesh::default();
        let size = p.ctx().fonts(|f| f.font_image_resolution());
        let grain = vec2(1.0 / size[0] as f32, 1.0 / size[1] as f32);
        let pixel = 1.0 / p.ctx().pixels_per_point();
        let color = TINTS[self.tint % TINTS.len()];
        let faint = |c: Color32, part: f32| c.gamma_multiply(part * self.there);
        let lay =
            |s: &str, weight, color| p.layout_no_wrap(s.into(), look::font(weight, 11.0), color);

        // The tag: as wide as its words, which changes with them.
        let name = self.name.as_ref().map(|n| lay(n, MEDIUM, ON_TAG));
        let lead = name.as_ref().map_or(0.0, |n| n.size().x + 5.0);
        let weight = if self.name.is_some() { TEXT } else { MEDIUM };
        let soft = ON_TAG.gamma_multiply(if self.name.is_some() { 0.8 } else { 1.0 });
        let [words, before] = [&self.words, &self.before].map(|w| lay(w, weight, soft));
        let new = self.new;
        let wide = before.size().x + (words.size().x - before.size().x) * new;
        let wide = 14.0 + lead + wide;
        let beside = if self.left { 2.0 - wide } else { 12.0 };
        let below = if self.up { -HIGH - 3.0 } else { 13.0 };
        let at = self.hangs + vec2(beside, below);
        let at = pos2(
            at.x.min(r.right() - wide - 6.0),
            at.y.min(r.bottom() - HIGH - 6.0),
        );
        let tag = Rect::from_min_size(at, vec2(wide, HIGH));
        let corners = [
            tag.left_top(),
            tag.right_top(),
            tag.right_bottom(),
            tag.left_bottom(),
        ];
        let pill = round(&corners, 7.0);
        let under =
            |shape: &[Pos2]| -> Vec<Pos2> { shape.iter().map(|q| *q + vec2(0.0, 1.5)).collect() };
        let dark = faint(Color32::from_black_alpha(90), 1.0);
        fill(&mut mesh, &under(&pill), tag.center(), 1.0, 6.0, dark);
        fill(
            &mut mesh,
            &pill,
            tag.center(),
            0.0,
            pixel,
            faint(color, 1.0),
        );
        let y = at.y + (HIGH - words.size().y) / 2.0;
        if let Some(name) = &name {
            write(&mut mesh, name, pos2(at.x + 7.0, y), self.there, grain);
        }
        let x = at.x + 7.0 + lead;
        // The old words are gone before the new ones are there, or both could be read at once.
        let gone = (1.0 - 2.0 * new).max(0.0);
        let come = (2.0 * new - 1.0).max(0.0);
        if gone > 0.0 {
            write(&mut mesh, &before, pos2(x, y), gone * self.there, grain);
        }
        write(&mut mesh, &words, pos2(x, y), come * self.there, grain);

        // The arrow, with a light edge so that it can be seen on every ground.
        let arrow: Vec<Pos2> = ARROW.iter().map(|v| self.tip + *v).collect();
        let arrow = round(&arrow, 1.6);
        let middle = self.tip + WITHIN;
        fill(&mut mesh, &under(&arrow), middle, 1.5, 5.0, dark);
        fill(
            &mut mesh,
            &arrow,
            middle,
            1.1,
            pixel,
            faint(white(1.0), 0.95),
        );
        fill(&mut mesh, &arrow, middle, 0.0, pixel, faint(color, 1.0));
        mesh.into()
    }
}
