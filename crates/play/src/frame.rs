//! Everything a pose draws, as points and triangles in the space of the drawing, from back to front.

use kurbo::{Affine, Point, Vec2};

use crate::file::{Effect, Mesh, Pair};
use crate::pose::{Character, DEGREE, Pose, Skin, smoothstep, vec};

#[derive(Clone, Copy, PartialEq, Debug)]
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

/// One mesh of a character.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shape {
    Shadow,
    /// In `Character::skins`. Its points follow their bones first.
    Skin(usize),
    /// In `Character::pictures`.
    Picture(usize),
}

/// A mesh and how it lies, for a graphics card that moves the points itself.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub shape: Shape,
    /// Its row in the table of what fades.
    thing: usize,
    pub layer: Layer,
    /// Less than 1 for the shadow of a character in the air and for what fades. That of an eye stands at what lies inside.
    pub alpha: f32,
    /// Belongs to a picture that is laid down as a whole.
    pub group: Option<Group>,
    /// Brings the points to their places in the drawing.
    pub by: Affine,
    /// Only eyelids have one.
    pub arc: Arc,
}

/// Pieces that follow each other and have the same group are painted together, each over the one before, and the
/// picture that makes is laid down so much seen. That is how a part fades without showing what lies under its shapes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Group {
    /// The `Slot::Fade` it is laid down with.
    pub of: usize,
    pub alpha: f32,
}

/// Less of a thing than this is not seen, and less missing is not either.
const UNSEEN: f64 = 0.002;

/// Before anything else the points of a mesh hang lower by `drop`, 48 units to each side of `middle`, in a parabola.
#[derive(Clone, Copy, Default, Debug)]
pub struct Arc {
    pub drop: f64,
    pub middle: f64,
}

impl Piece {
    fn body(shape: Shape, thing: usize, by: Affine) -> Piece {
        Piece {
            shape,
            thing,
            layer: Layer::Body,
            alpha: 1.0,
            group: None,
            by,
            arc: Arc::default(),
        }
    }

    fn within(self, layer: Layer) -> Piece {
        Piece { layer, ..self }
    }

    fn place(&self, p: [f32; 2]) -> [f32; 2] {
        let [x, y] = p.map(f64::from);
        let bow = (x - self.arc.middle) / 48.0;
        let q = self.by * Point::new(x, y + self.arc.drop * bow * bow);
        [q.x as f32, q.y as f32]
    }
}

#[derive(PartialEq)]
pub struct Batch {
    pub layer: Layer,
    /// As those of a `Piece`.
    pub alpha: f32,
    pub group: Option<Group>,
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
    /// `moved` holds the points of a skin after its bones have moved them.
    fn add(&mut self, piece: &Piece, mesh: &Mesh, moved: &[[f32; 2]]) {
        let base = self.vertices.len() as u32;
        let first = self.indices.len() as u32;
        let points = moved.iter().enumerate().map(|(i, p)| Vertex {
            at: piece.place(*p),
            uv: mesh.uvs[i],
            solid: f32::from(mesh.solid[i]),
        });
        self.vertices.extend(points);
        self.indices.extend(mesh.triangles.iter().map(|i| base + i));
        let count = mesh.triangles.len() as u32;
        let (layer, alpha, group) = (piece.layer, piece.alpha, piece.group);
        match self.batches.last_mut() {
            Some(b) if (b.layer, b.alpha, b.group) == (layer, alpha, group) => b.count += count,
            _ => self.batches.push(Batch {
                layer,
                alpha,
                group,
                first,
                count,
            }),
        }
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

impl Skin {
    /// Its points where the bones put them.
    pub fn moved(&self, moves: &[Affine]) -> Vec<[f32; 2]> {
        let mut out = vec![[0.0f32; 2]; self.mesh.points.len()];
        for (bone, first, values) in &self.weights {
            for (i, w) in values.iter().enumerate().filter(|(_, w)| **w > 0.0) {
                let [x, y] = self.mesh.points[first + i].map(f64::from);
                let p = moves[*bone] * Point::new(x, y);
                out[first + i][0] += w * p.x as f32;
                out[first + i][1] += w * p.y as f32;
            }
        }
        out
    }
}

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

impl Character {
    /// `playing` is the one-shot and its second, which pictures such as a slash belong to.
    pub fn frame(&self, pose: &Pose, playing: Option<(usize, f64)>) -> Frame {
        // The shadow keeps the size of the world, the drawing around it is scaled by `size`.
        let shadow = Affine::scale(1.0 / self.file.head.size);
        let effects = playing.map_or(vec![], |(clip, time)| self.effects(clip, time));
        let pieces = self.pieces(pose, (shadow, 1.0), &effects);
        self.draw(pose, &pieces)
    }

    /// The pictures such as a slash that belong to this second of a one-shot.
    pub fn effects(&self, clip: usize, time: f64) -> Vec<Picture> {
        let name = &self.clips[clip].name;
        let effects = self.file.head.effects.iter().enumerate();
        let own = effects.filter(|(_, e)| e.clips.contains(name));
        own.filter_map(|(i, e)| picture_at(e, i, time - e.start, false))
            .collect()
    }

    /// Moves every point on the processor. `pieces` belong to the same pose.
    pub fn draw(&self, pose: &Pose, pieces: &[Piece]) -> Frame {
        let mut out = Frame::default();
        let moves = self.moves(pose);
        for piece in pieces {
            let mesh = self.mesh(piece.shape);
            match piece.shape {
                Shape::Skin(n) => out.add(piece, mesh, &self.skins[n].moved(&moves)),
                _ => out.add(piece, mesh, &mesh.points),
            }
        }
        out
    }

    pub fn mesh(&self, shape: Shape) -> &Mesh {
        match shape {
            Shape::Shadow => &self.shadow,
            Shape::Skin(n) => &self.skins[n].mesh,
            Shape::Picture(n) => &self.pictures[n].1,
        }
    }

    /// How each bone moves the points that follow it.
    pub fn moves(&self, pose: &Pose) -> Vec<Affine> {
        let placed = self.placed(pose).into_iter().zip(&self.joints);
        placed.map(|(m, j)| m * Affine::translate(-*j)).collect()
    }

    /// Everything to draw, from back to front. `shadow` says where that lies and how much of it is seen.
    pub fn pieces(&self, pose: &Pose, shadow: (Affine, f32), effects: &[Picture]) -> Vec<Piece> {
        let mut out = vec![Piece {
            alpha: shadow.1,
            ..Piece::body(Shape::Shadow, 0, shadow.0)
        }];
        let below = self.file.head.face.as_ref().map_or(usize::MAX, |f| f.below);
        for (n, skin) in self.skins.iter().enumerate() {
            if n == below {
                self.face(&mut out, pose);
            }
            if skin.switch.is_none_or(|p| pose.shown[p]) {
                out.push(Piece::body(Shape::Skin(n), 1 + n, Affine::IDENTITY));
            }
        }
        if self.skins.len() == below {
            self.face(&mut out, pose);
        }
        if self.fades > 0 {
            self.fade(&mut out, pose);
        }
        for p in effects {
            let e = &self.file.head.effects[p.effect];
            let own = Affine::translate(p.at) * Affine::rotate(p.angle) * Affine::scale(p.scale);
            let by = own * Affine::translate(-vec(e.at));
            out.push(self.picture(&e.frames[p.frame], 0, by));
        }
        out
    }

    /// How much of each piece is seen. The outermost thing that is seen in part carries all of its pieces as one picture,
    /// and what fades inside that one does it shape by shape.
    fn fade(&self, pieces: &mut Vec<Piece>, pose: &Pose) {
        let table = self.file.bytes(self.file.head.fades).unwrap_or(&[]);
        let row = |thing: usize| &table[thing * (self.fades + 1)..];
        for p in pieces.iter_mut() {
            for (of, (seen, with)) in pose.seen.iter().zip(row(p.thing)).enumerate() {
                if *with == 0 || *seen > 1.0 - UNSEEN {
                    continue;
                }
                let alpha = *seen as f32;
                if p.group.is_none() && p.shape != Shape::Shadow {
                    p.group = Some(Group { of, alpha });
                } else if !matches!(p.layer, Layer::Mask(_)) {
                    p.alpha *= alpha;
                }
            }
        }
        let seen = |p: &Piece| p.group.map_or(p.alpha, |g| p.alpha.min(g.alpha));
        pieces.retain(|p| seen(p) >= UNSEEN as f32);
        // A single shape needs no picture of its own.
        for i in 0..pieces.len() {
            let of = |i: usize| pieces.get(i).and_then(|p| p.group);
            let shape = match pieces[i].shape {
                Shape::Picture(n) => 1 + self.skins.len() + n,
                _ => pieces[i].thing,
            };
            let alone = i > 0 && of(i - 1) != of(i) && of(i + 1) != of(i);
            if let Some(group) = of(i).filter(|_| alone && row(shape)[self.fades] > 0) {
                pieces[i].alpha *= group.alpha;
                pieces[i].group = None;
            }
        }
    }

    fn picture(&self, name: &str, thing: usize, by: Affine) -> Piece {
        let found = self.pictures.iter().position(|p| p.0 == name);
        let found = found.expect("looked up when the file was read");
        Piece::body(Shape::Picture(found), thing, by)
    }

    fn hidden(&self, pose: &Pose, part: &str) -> bool {
        self.parts
            .iter()
            .position(|p| p == part)
            .is_some_and(|i| !pose.shown[i])
    }

    fn face(&self, out: &mut Vec<Piece>, pose: &Pose) {
        let Some(face) = &self.file.head.face else {
            return;
        };
        let bone = self
            .bone(&face.bone)
            .expect("looked up when the file was read");
        let [lid, lid_bend, brow, mouth, pupil] = pose.face;
        // Places are written from the point under the character, the face hangs on its bone.
        let base = self.place(pose, bone) * Affine::translate(-self.joints[bone]);
        let look = |depth: Pair| Vec2::new(pose.look.x * depth[0], pose.look.y * depth[1]);
        let pinned = |at: Pair| Affine::translate(-vec(at));
        let first = 1 + self.skins.len() + self.pictures.len();
        for (n, e) in face.eyes.iter().enumerate() {
            let thing = first + n;
            if self.hidden(pose, &e.name) {
                continue;
            }
            let eye = base
                * Affine::translate(vec(e.at) + look(e.depth))
                * Affine::scale_non_uniform(1.0 + pose.look.x * e.turn, 1.0);
            let iris = eye
                * Affine::translate(vec(e.iris_at) - vec(e.at) + look(face.eye_travel))
                * Affine::scale_non_uniform(e.width, 1.0);
            let grown = iris * Affine::scale_non_uniform(pupil, mix(1.0, pupil, 0.5));
            let at_iris = pinned(e.iris_pivot);
            let down = e.lid_at[1] - e.at[1] + mix(-4.0, e.drop, lid);
            let low = mix(110.0, 2.0, smoothstep(0.5, 0.9, lid));
            let arc = Arc {
                drop: mix(14.0, mix(-13.0, 18.0, lid_bend), smoothstep(0.1, 0.85, lid)),
                middle: e.lid_at[0],
            };
            let hang = |name: &str, y: f64| {
                let hung = eye
                    * Affine::translate((0.0, y))
                    * Affine::scale_non_uniform(e.width, 1.0)
                    * pinned(e.lid_at);
                Piece {
                    arc,
                    ..self.picture(name, thing, hung)
                }
            };
            let inside = [
                self.picture(&e.white, thing, eye * pinned(e.at)),
                self.picture(&e.iris, thing, iris * at_iris),
                self.picture(&e.pupil, thing, grown * at_iris),
                self.picture(&e.glint, thing, iris * at_iris),
                hang(&e.lid_low, down + low),
                hang(&e.lid, down),
            ];
            out.extend(inside.map(|p| p.within(Layer::Inside(n))));
            let mask = self.picture(&e.mask, thing, eye * pinned(e.at));
            let at = vec(e.brow_at)
                + look(e.brow_depth)
                + Vec2::new(0.0, mix(0.0, 10.0, lid) - brow * 11.0);
            let turned = Affine::translate(at) * Affine::rotate(-brow * e.tilt);
            out.push(mask.within(Layer::Mask(n)));
            out.push(self.picture(&e.brow, thing, base * turned * pinned(e.brow_at)));
        }
        for (n, p) in face.parts.iter().enumerate() {
            let mut own = Affine::translate(vec(p.at) + look(p.depth));
            let mut shown = !self.hidden(pose, &p.name);
            if face.mouth_open.as_ref() == Some(&p.name) {
                shown &= mouth > 0.04;
                own *= Affine::scale_non_uniform(mix(0.8, 1.0, mouth), mouth);
            } else if face.mouth_closed.as_ref() == Some(&p.name) {
                shown &= mouth <= 0.04;
            }
            if shown {
                let thing = first + face.eyes.len() + n;
                out.push(self.picture(&p.name, thing, base * own * pinned(p.at)));
            }
        }
    }
}
