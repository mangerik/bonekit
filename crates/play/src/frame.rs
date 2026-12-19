//! Everything a pose draws, as points and triangles in the space of the drawing, from back to front.

use kurbo::{Affine, Point, Vec2};

use crate::file::{Effect, Mesh, Pair};
use crate::pose::{Character, DEGREE, Pose, smoothstep, vec};

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Vertex {
    pub at: [f32; 2],
    pub uv: [f32; 2],
    pub solid: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Layer {
    Body,
    /// Seen only through the mask of the eye with this number.
    Inside(usize),
    /// The mask itself, painted with what lies inside that eye.
    Mask(usize),
}

pub struct Batch {
    pub layer: Layer,
    /// Less than 1 only for the shadow of a character in the air.
    pub alpha: f32,
    pub first: u32,
    pub count: u32,
}

#[derive(Default)]
pub struct Frame {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub batches: Vec<Batch>,
}

impl Frame {
    fn add(&mut self, layer: Layer, mesh: &Mesh, place: impl Fn(usize, [f32; 2]) -> [f32; 2]) {
        let base = self.vertices.len() as u32;
        let first = self.indices.len() as u32;
        self.vertices
            .extend(mesh.points.iter().enumerate().map(|(i, p)| Vertex {
                at: place(i, *p),
                uv: mesh.uvs[i],
                solid: f32::from(mesh.solid[i]),
            }));
        self.indices.extend(mesh.triangles.iter().map(|i| base + i));
        let count = mesh.triangles.len() as u32;
        match self.batches.last_mut() {
            Some(b) if b.layer == layer && b.alpha == 1.0 => b.count += count,
            _ => self.batches.push(Batch {
                layer,
                alpha: 1.0,
                first,
                count,
            }),
        }
    }

    fn moved(&mut self, layer: Layer, mesh: &Mesh, by: Affine) {
        self.add(layer, mesh, |_, p| through(by, p));
    }
}

/// An effect such as a slash, at one moment.
#[derive(Clone, Copy, Debug)]
pub struct Picture {
    /// In `effects` of the file, and which of its frames.
    pub effect: usize,
    pub frame: usize,
    /// In radians.
    pub angle: f64,
    pub scale: f64,
    /// Where its turning point is, in the drawing.
    pub at: Vec2,
}

/// What an effect shows so many seconds after its start, if anything.
pub(crate) fn picture_at(e: &Effect, effect: usize, time: f64, calm: bool) -> Option<Picture> {
    let count = e.frames.len();
    let turn = time / e.step;
    let frame = match (e.looped, calm) {
        _ if time < 0.0 => return None,
        (true, true) => 0,
        (true, false) => turn as usize % count.max(1),
        (false, _) => turn as usize,
    };
    let done = match calm {
        true => 0.5,
        false => (turn / count as f64).fract(),
    };
    (frame < count).then(|| Picture {
        effect,
        frame,
        angle: mix(e.turn[0], e.turn[1], done) * DEGREE,
        scale: mix(e.grow[0], e.grow[1], done),
        at: vec(e.at),
    })
}

fn through(by: Affine, p: [f32; 2]) -> [f32; 2] {
    let q = by * Point::new(f64::from(p[0]), f64::from(p[1]));
    [q.x as f32, q.y as f32]
}

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

impl Character {
    /// `playing` is the one-shot and its second, which pictures such as a slash belong to.
    pub fn frame(&self, pose: &Pose, playing: Option<(usize, f64)>) -> Frame {
        let shown = playing.map(|(clip, time)| {
            let name = &self.clips[clip].name;
            let effects = self.file.head.effects.iter().enumerate();
            let own = effects.filter(|(_, e)| e.clips.contains(name));
            own.filter_map(|(i, e)| picture_at(e, i, time - e.start, false))
                .collect::<Vec<_>>()
        });
        // The shadow keeps the size of the world, the drawing around it is scaled by `size`.
        let shadow = Affine::scale(1.0 / self.file.head.size);
        self.draw(pose, (shadow, 1.0), &shown.unwrap_or_default())
    }

    pub(crate) fn draw(&self, pose: &Pose, shadow: (Affine, f32), effects: &[Picture]) -> Frame {
        let mut out = Frame::default();
        let placed = self.placed(pose);
        let moves: Vec<Affine> = placed
            .iter()
            .zip(&self.joints)
            .map(|(m, j)| *m * Affine::translate(-*j))
            .collect();
        out.moved(Layer::Body, &self.shadow, shadow.0);
        if shadow.1 < 1.0 {
            out.batches[0].alpha = shadow.1;
        }
        let below = self.file.head.face.as_ref().map_or(usize::MAX, |f| f.below);
        for (n, skin) in self.skins.iter().enumerate() {
            if n == below {
                self.face(&mut out, pose, &placed);
            }
            if skin.switch.is_some_and(|p| !pose.shown[p]) {
                continue;
            }
            let mut at = vec![[0.0f32; 2]; skin.mesh.points.len()];
            for (bone, first, values) in &skin.weights {
                for (i, w) in values.iter().enumerate().filter(|(_, w)| **w > 0.0) {
                    let p = through(moves[*bone], skin.mesh.points[first + i]);
                    at[first + i][0] += w * p[0];
                    at[first + i][1] += w * p[1];
                }
            }
            out.add(Layer::Body, &skin.mesh, |i, _| at[i]);
        }
        if self.skins.len() == below {
            self.face(&mut out, pose, &placed);
        }
        for p in effects {
            let e = &self.file.head.effects[p.effect];
            let own = Affine::translate(p.at) * Affine::rotate(p.angle) * Affine::scale(p.scale);
            let by = own * Affine::translate(-vec(e.at));
            out.moved(Layer::Body, self.picture(&e.frames[p.frame]), by);
        }
        out
    }

    fn picture(&self, name: &str) -> &Mesh {
        let found = self.pictures.iter().find(|p| p.0 == name);
        &found.expect("looked up when the file was read").1
    }

    fn hidden(&self, pose: &Pose, part: &str) -> bool {
        self.parts
            .iter()
            .position(|p| p == part)
            .is_some_and(|i| !pose.shown[i])
    }

    fn face(&self, out: &mut Frame, pose: &Pose, placed: &[Affine]) {
        let Some(face) = &self.file.head.face else {
            return;
        };
        let bone = self
            .bone(&face.bone)
            .expect("looked up when the file was read");
        let [lid, lid_bend, brow, mouth, pupil] = pose.face;
        // Places are written from the point under the character, the face hangs on its bone.
        let base = placed[bone] * Affine::translate(-self.joints[bone]);
        let look = |depth: Pair| Vec2::new(pose.look.x * depth[0], pose.look.y * depth[1]);
        let pinned = |at: Pair| Affine::translate(-vec(at));
        for (n, e) in face.eyes.iter().enumerate() {
            if self.hidden(pose, &e.name) {
                continue;
            }
            let eye = base
                * Affine::translate(vec(e.at) + look(e.depth))
                * Affine::scale_non_uniform(1.0 + pose.look.x * e.turn, 1.0);
            let inside = Layer::Inside(n);
            out.moved(inside, self.picture(&e.white), eye * pinned(e.at));
            let iris = eye
                * Affine::translate(vec(e.iris_at) - vec(e.at) + look(face.eye_travel))
                * Affine::scale_non_uniform(e.width, 1.0);
            out.moved(inside, self.picture(&e.iris), iris * pinned(e.iris_pivot));
            let grown = Affine::scale_non_uniform(pupil, mix(1.0, pupil, 0.5));
            out.moved(
                inside,
                self.picture(&e.pupil),
                iris * grown * pinned(e.iris_pivot),
            );
            out.moved(inside, self.picture(&e.glint), iris * pinned(e.iris_pivot));
            let down = e.lid_at[1] - e.at[1] + mix(-4.0, e.drop, lid);
            let arc = mix(14.0, mix(-13.0, 18.0, lid_bend), smoothstep(0.1, 0.85, lid));
            let low = mix(110.0, 2.0, smoothstep(0.5, 0.9, lid));
            for (name, y) in [(&e.lid_low, down + low), (&e.lid, down)] {
                out.add(inside, self.picture(name), |_, p| {
                    let x = (f64::from(p[0]) - e.lid_at[0]) * e.width;
                    let bow = x / (48.0 * e.width);
                    let y = f64::from(p[1]) - e.lid_at[1] + arc * bow * bow + y;
                    let q = eye * Point::new(x, y);
                    [q.x as f32, q.y as f32]
                });
            }
            out.moved(Layer::Mask(n), self.picture(&e.mask), eye * pinned(e.at));
            let at = vec(e.brow_at)
                + look(e.brow_depth)
                + Vec2::new(0.0, mix(0.0, 10.0, lid) - brow * 11.0);
            let turned = Affine::translate(at) * Affine::rotate(-brow * e.tilt);
            out.moved(
                Layer::Body,
                self.picture(&e.brow),
                base * turned * pinned(e.brow_at),
            );
        }
        for p in &face.parts {
            let mut own = Affine::translate(vec(p.at) + look(p.depth));
            let mut shown = !self.hidden(pose, &p.name);
            if face.mouth_open.as_ref() == Some(&p.name) {
                shown &= mouth > 0.04;
                own *= Affine::scale_non_uniform(mix(0.8, 1.0, mouth), mouth);
            } else if face.mouth_closed.as_ref() == Some(&p.name) {
                shown &= mouth <= 0.04;
            }
            if shown {
                out.moved(
                    Layer::Body,
                    self.picture(&p.name),
                    base * own * pinned(p.at),
                );
            }
        }
    }
}
