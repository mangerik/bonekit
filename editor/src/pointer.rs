//! The small pointers of the agent with their tags. egui puts letters and rectangles on whole pixels, which would shake
//! while something moves slowly, so all of this is painted as triangles that may lie anywhere.

use eframe::egui::{Color32, Galley, Mesh, Painter, Pos2, Rect, Shape, Vec2, pos2, vec2};

use crate::look::{self, MEDIUM, NEWS, TEXT, white};

/// The colour of the agent, and soft ones for its several pieces of work. Only pointers have them: what stays in the
/// window after them is blue.
const TINTS: [Color32; 6] = [
    NEWS,
    Color32::from_rgb(0xb3, 0xa5, 0xe0),
    Color32::from_rgb(0x9c, 0xc4, 0xb0),
    Color32::from_rgb(0xd6, 0xbf, 0x9c),
    Color32::from_rgb(0xd4, 0xa5, 0xb4),
    Color32::from_rgb(0x9a, 0xc1, 0xd2),
];
const ON_TAG: Color32 = Color32::from_rgb(0x0d, 0x15, 0x24);
pub const HIGH: f32 = 18.0;
const LETTER: f32 = 11.0;
/// From the edge of a tag to its words, and from the name to what it does.
const RIM: f32 = 7.0;
const BETWEEN: f32 = 5.0;
/// Between two tags. With less than `NONE` the later one is not there at all.
pub const AIR: f32 = 12.0;
const NONE: f32 = 3.0;

/// Where the tag hangs.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Side {
    left: bool,
    up: bool,
}

impl Side {
    /// The better ones first.
    pub const ALL: [Side; 4] = [
        Side {
            left: false,
            up: false,
        },
        Side {
            left: true,
            up: false,
        },
        Side {
            left: false,
            up: true,
        },
        Side {
            left: true,
            up: true,
        },
    ];
}

/// The place of a tag that hangs on a pointer, within the window. Over the stage it ends where the stage does, so that it
/// covers nothing at the right of it. Lower down it gets the room of the timeline, little by little, so that it never jumps.
pub fn tag(at: Pos2, wide: f32, side: Side, sky: Rect, window: Rect) -> Rect {
    let below = (at.y - sky.bottom()).max(0.0);
    let window = window.with_max_x(window.right().min(sky.right() + 8.0 * below));
    let x = if side.left { 2.0 - wide } else { 12.0 };
    let y = if side.up { -HIGH - 3.0 } else { 13.0 };
    let last = window.max - vec2(wide + 6.0, HIGH + 6.0);
    let corner = (at + vec2(x, y))
        .min(last)
        .max(window.min + Vec2::splat(6.0));
    Rect::from_min_size(corner, vec2(wide, HIGH))
}

/// How much lies between two of them. Less than nothing if they cover each other.
pub fn gap(a: Rect, b: Rect) -> f32 {
    let x = (a.left() - b.right()).max(b.left() - a.right());
    let y = (a.top() - b.bottom()).max(b.top() - a.bottom());
    x.max(y)
}

/// How wide a tag is.
pub fn wide(p: &Painter, name: Option<&str>, words: &str) -> f32 {
    let lay = |s: &str, weight| p.layout_no_wrap(s.into(), look::font(weight, LETTER), ON_TAG);
    let lead = name.map_or(0.0, |n| lay(n, MEDIUM).size().x + BETWEEN);
    let weight = if name.is_some() { TEXT } else { MEDIUM };
    2.0 * RIM + lead + lay(words, weight).size().x
}

/// A tag that stands still, such as at a part of a drawing that the agent has.
pub fn name_tag(p: &Painter, r: Rect, name: &str, words: &str) {
    p.rect_filled(r, 5.0, NEWS);
    let y = r.center().y;
    let mut x = r.left() + RIM;
    for (s, weight) in [(name, MEDIUM), (words, TEXT)] {
        let text = p.layout_no_wrap(s.into(), look::font(weight, LETTER), ON_TAG);
        let size = text.size();
        p.galley(pos2(x, y - size.y / 2.0), text, ON_TAG);
        x += size.x + BETWEEN;
    }
}

/// What is seen of a pointer: where it points, its tag if that is there, and what it says.
pub type Seen = (Pos2, Option<Rect>, String);

/// All of them as one shape, and what is seen of them. No two tags cover each other: where they would, the later one is
/// held back until there is room. `all` has the agent itself last, which comes first here.
pub fn shapes(p: &Painter, all: &[Pointer], sky: Rect, window: Rect) -> (Shape, Vec<Seen>) {
    let mut taken: Vec<Rect> = vec![];
    let (mut out, mut seen) = (vec![], vec![]);
    for one in all.iter().rev() {
        let name = one.name.as_deref();
        let [new, old] = [&one.words, &one.before].map(|w| wide(p, name, w));
        let tag = tag(
            one.hangs,
            old + (new - old) * one.new,
            one.side,
            sky,
            window,
        );
        let least = taken.iter().map(|t| gap(tag, *t)).fold(AIR, f32::min);
        let part = ((least - NONE) / (AIR - NONE)).clamp(0.0, 1.0);
        if one.tagged > 0.0 {
            taken.push(tag);
        }
        out.push(one.shape(p, tag, one.tagged * part * part * (3.0 - 2.0 * part)));
        let there = part * one.there * one.tagged > 0.0;
        seen.push((one.tip, there.then_some(tag), one.words.clone()));
    }
    out.reverse();
    (Shape::Vec(out), seen)
}

pub struct Pointer {
    pub tip: Pos2,
    /// Where the tag hangs, a little behind the pointer.
    pub hangs: Pos2,
    /// How much of the tag is seen, from 0 to 1. Without a place where it covers nothing there is only the arrow.
    pub tagged: f32,
    /// From 0 to 1.
    pub there: f32,
    pub side: Side,
    /// Only the agent itself says its name.
    pub name: Option<String>,
    pub words: String,
    pub before: String,
    /// How far the words have changed from those before.
    pub new: f32,
    pub tint: usize,
    /// How large the tag is: it springs in and shrinks when it goes. 1 is its size.
    pub pop: f32,
    /// How large the arrow is, which breathes a little while it rests.
    pub size: f32,
    /// Where the tip was a moment ago, the newest first, and how much of that is seen. Only on a long way.
    pub trail: (Vec<Pos2>, f32),
}

/// A small ring where a pointer has touched a part or set a key. `age` goes from 0 to 1.
pub struct Ripple {
    pub at: Pos2,
    pub age: f32,
    pub tint: usize,
}

/// The rings, as one shape that lies under the pointers.
pub fn ripples(all: &[Ripple]) -> Shape {
    let mut mesh = Mesh::default();
    for one in all {
        let k = one.age.clamp(0.0, 1.0);
        let far = 1.0 - (1.0 - k).powi(3);
        let color = TINTS[one.tint % TINTS.len()].gamma_multiply(0.85 * (1.0 - k).powf(1.5));
        circle(
            &mut mesh,
            one.at,
            4.0 + 15.0 * far,
            1.1 * (1.0 - 0.5 * k),
            color,
        );
    }
    mesh.into()
}

/// The arrow of an ordinary mouse, `high` px, for a film.
pub fn arrow(p: &Painter, tip: Pos2, high: f32, seen: f32) {
    let size = high / ARROW[3].y;
    let corners = ARROW.map(|v| tip + v * size);
    let shape = round(&corners, 1.6 * size);
    let below: Vec<Pos2> = shape.iter().map(|q| *q + vec2(0.0, 1.2 * size)).collect();
    let middle = tip + WITHIN * size;
    let mut mesh = Mesh::default();
    let shade = Color32::from_black_alpha(80).gamma_multiply(seen);
    fill(&mut mesh, &below, middle, 1.2 * size, 4.0 * size, shade);
    let edge = Color32::WHITE.gamma_multiply(seen);
    fill(&mut mesh, &shape, middle, 1.0 * size, 1.0, edge);
    let dark = Color32::from_rgb(0x17, 0x18, 0x1b).gamma_multiply(seen);
    fill(&mut mesh, &shape, middle, 0.0, 1.0, dark);
    p.add(Shape::from(mesh));
}

/// A ring with soft edges, `half` of its width on each side of `radius`.
fn circle(mesh: &mut Mesh, at: Pos2, radius: f32, half: f32, color: Color32) {
    const ROUND: u32 = 40;
    let first = mesh.vertices.len() as u32;
    for i in 0..ROUND {
        let turn = std::f32::consts::TAU * i as f32 / ROUND as f32;
        let way = vec2(turn.cos(), turn.sin());
        for (by, c) in [
            (-half - 0.8, Color32::TRANSPARENT),
            (-half, color),
            (half, color),
            (half + 0.8, Color32::TRANSPARENT),
        ] {
            mesh.colored_vertex(at + way * (radius + by).max(0.0), c);
        }
    }
    for i in 0..ROUND {
        let [a, b] = [i, (i + 1) % ROUND].map(|n| first + 4 * n);
        for j in 0..3 {
            mesh.add_triangle(a + j, a + j + 1, b + j + 1);
            mesh.add_triangle(a + j, b + j + 1, b + j);
        }
    }
}

/// A short streak behind the arrow, narrower and fainter towards its end.
fn streak(mesh: &mut Mesh, line: &[Pos2], color: Color32) {
    let n = line.len();
    if n < 2 {
        return;
    }
    let first = mesh.vertices.len() as u32;
    for (i, at) in line.iter().enumerate() {
        let way = line[(i + 1).min(n - 1)] - line[i.saturating_sub(1)];
        let side = vec2(way.y, -way.x).normalized();
        let k = i as f32 / (n - 1) as f32;
        let half = 1.6 * (1.0 - k) + 0.3;
        let c = color.gamma_multiply((1.0 - k) * (1.0 - k));
        for (by, c) in [
            (-half - 0.8, Color32::TRANSPARENT),
            (-half, c),
            (half, c),
            (half + 0.8, Color32::TRANSPARENT),
        ] {
            mesh.colored_vertex(*at + side * by, c);
        }
    }
    for i in 0..n as u32 - 1 {
        let [a, b] = [i, i + 1].map(|n| first + 4 * n);
        for j in 0..3 {
            mesh.add_triangle(a + j, a + j + 1, b + j + 1);
            mesh.add_triangle(a + j, b + j + 1, b + j);
        }
    }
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
    /// `seen` says how much of the tag is there.
    fn shape(&self, p: &Painter, tag: Rect, seen: f32) -> Shape {
        let mut mesh = Mesh::default();
        let size = p.ctx().fonts(|f| f.font_image_resolution());
        let grain = vec2(1.0 / size[0] as f32, 1.0 / size[1] as f32);
        let pixel = 1.0 / p.ctx().pixels_per_point();
        let color = TINTS[self.tint % TINTS.len()];
        let arrow_there = self.there;
        let there = arrow_there * seen;
        let faint = |c: Color32, part: f32| c.gamma_multiply(part);
        let lay =
            |s: &str, weight, color| p.layout_no_wrap(s.into(), look::font(weight, LETTER), color);

        // The tag: as wide as its words, which changes with them.
        let name = self.name.as_ref().map(|n| lay(n, MEDIUM, ON_TAG));
        let lead = name.as_ref().map_or(0.0, |n| n.size().x + BETWEEN);
        let weight = if self.name.is_some() { TEXT } else { MEDIUM };
        let soft = ON_TAG.gamma_multiply(if self.name.is_some() { 0.8 } else { 1.0 });
        let [words, before] = [&self.words, &self.before].map(|w| lay(w, weight, soft));
        let new = self.new;
        let at = tag.min;
        let corners = [
            tag.left_top(),
            tag.right_top(),
            tag.right_bottom(),
            tag.left_bottom(),
        ];
        let pill = round(&corners, 7.0);
        let under =
            |shape: &[Pos2]| -> Vec<Pos2> { shape.iter().map(|q| *q + vec2(0.0, 1.5)).collect() };
        let dark = Color32::from_black_alpha(90);
        let shade = faint(dark, there);
        fill(&mut mesh, &under(&pill), tag.center(), 1.0, 6.0, shade);
        fill(
            &mut mesh,
            &pill,
            tag.center(),
            0.0,
            pixel,
            faint(color, there),
        );
        let y = at.y + (HIGH - words.size().y) / 2.0;
        if let Some(name) = &name {
            write(&mut mesh, name, pos2(at.x + RIM, y), there, grain);
        }
        let x = at.x + RIM + lead;
        // The old words are gone before the new ones are there, or both could be read at once.
        let gone = (1.0 - 2.0 * new).max(0.0);
        let come = (2.0 * new - 1.0).max(0.0);
        if gone > 0.0 {
            write(&mut mesh, &before, pos2(x, y), gone * there, grain);
        }
        write(&mut mesh, &words, pos2(x, y), come * there, grain);
        // It grows out of the corner that is nearest to the pointer.
        if self.pop != 1.0 {
            let from = tag.clamp(self.tip);
            for v in &mut mesh.vertices {
                v.pos = from + (v.pos - from) * self.pop;
            }
        }

        let (line, much) = &self.trail;
        if *much > 0.0 {
            let line: Vec<Pos2> = line.iter().map(|q| *q + WITHIN * self.size).collect();
            streak(&mut mesh, &line, faint(color, 0.4 * much * arrow_there));
        }

        // The arrow, with a light edge so that it can be seen on every ground.
        let arrow: Vec<Pos2> = ARROW.iter().map(|v| self.tip + *v * self.size).collect();
        let arrow = round(&arrow, 1.6 * self.size);
        let middle = self.tip + WITHIN * self.size;
        fill(
            &mut mesh,
            &under(&arrow),
            middle,
            1.5,
            5.0,
            faint(dark, arrow_there),
        );
        fill(
            &mut mesh,
            &arrow,
            middle,
            1.1,
            pixel,
            faint(white(1.0), 0.95 * arrow_there),
        );
        fill(
            &mut mesh,
            &arrow,
            middle,
            0.0,
            pixel,
            faint(color, arrow_there),
        );
        mesh.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_over_the_stage_stays_left_of_the_chat() {
        let sky = Rect::from_min_max(pos2(200.0, 80.0), pos2(700.0, 420.0));
        let window = Rect::from_min_max(pos2(0.0, 0.0), pos2(700.0, 700.0));
        // With numbers beside the stage, the timeline goes on below them.
        let wider = window.with_max_x(930.0);
        for side in Side::ALL {
            for x in 200..=700 {
                let at = pos2(x as f32, 300.0);
                for window in [window, wider] {
                    assert!(tag(at, 160.0, side, sky, window).right() <= sky.right());
                }
            }
            // On its way down to a late key it never jumps.
            let steps = (300..=690).map(|y| tag(pos2(690.0, y as f32), 160.0, side, sky, wider));
            let steps: Vec<Rect> = steps.collect();
            assert!(
                steps
                    .array_windows()
                    .all(|[a, b]| a.left().max(b.left()) - a.left().min(b.left()) < 9.0)
            );
        }
        let late = tag(pos2(900.0, 600.0), 100.0, Side::default(), sky, wider);
        assert!(late.right() > sky.right() && late.right() <= wider.right());
    }
}
