//! Writes the character file. The format is described in docs/format.md.

use serde::Serialize;

use crate::clips::Kind;
use crate::mesh::Mesh;
use crate::rig::{Built, Made, Role, Skin, Step, lid_name, mask_name};
use crate::svg::Point;

pub const MAGIC: &[u8; 8] = b"BONEKIT\0";
pub const VERSION: u32 = 1;
/// A mascot has no numbers for a game. Who reads only version 1 expects them, and has to refuse it.
pub const MASCOT: u32 = 2;

/// Where numbers lie in the binary block: first byte and how many values.
type Slice = [usize; 2];

#[derive(Serialize)]
struct Header<'b> {
    name: &'b str,
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<&'static str>,
    size: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    jump_speed: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gravity: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    walk_speed: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    run_speed: Option<f64>,
    collision: Point,
    shadow: Shadow,
    atlas: Atlas,
    bones: Vec<Bone<'b>>,
    skins: Vec<SkinHeader<'b>>,
    pictures: Vec<PictureHeader<'b>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    face: Option<Face<'b>>,
    effects: Vec<Effect<'b>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dust: Option<&'b str>,
    legs: Vec<Leg<'b>>,
    chains: Vec<Chain<'b>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gaits: Option<Gaits>,
    channels: Vec<Channel<'b>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lower: Option<&'b [String]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    facing_left: Option<FacingLeft<'b>>,
    clips: Vec<Clip<'b>>,
}

#[derive(Serialize)]
struct FacingLeft<'b> {
    bones: &'b [[String; 2]],
    parts: &'b [(String, Option<String>)],
}

#[derive(Serialize)]
struct Shadow {
    half: Point,
    mesh: MeshHeader,
}

#[derive(Serialize)]
struct Atlas {
    width: usize,
    height: usize,
    pixels: Slice,
}

#[derive(Serialize)]
struct Bone<'b> {
    name: &'b str,
    parent: Option<&'b str>,
    position: Point,
}

#[derive(Serialize)]
struct MeshHeader {
    positions: Slice,
    uvs: Slice,
    solid: Slice,
    triangles: Slice,
}

#[derive(Serialize)]
struct SkinHeader<'b> {
    #[serde(flatten)]
    mesh: MeshHeader,
    weights: Vec<Weights<'b>>,
    parts: Vec<Part<'b>>,
}

#[derive(Serialize)]
struct Weights<'b> {
    bone: &'b str,
    first: usize,
    values: Slice,
}

#[derive(Serialize)]
struct Part<'b> {
    name: &'b str,
    role: Role,
    points: [usize; 2],
    triangles: [usize; 2],
}

#[derive(Serialize)]
struct PictureHeader<'b> {
    name: &'b str,
    #[serde(flatten)]
    mesh: MeshHeader,
}

#[derive(Serialize)]
struct Face<'b> {
    bone: &'b str,
    below: usize,
    eye_travel: Point,
    #[serde(skip_serializing_if = "Option::is_none")]
    mouth_open: Option<&'b str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mouth_closed: Option<&'b str>,
    eyes: Vec<Eye<'b>>,
    parts: Vec<FacePart<'b>>,
}

#[derive(Serialize)]
struct Eye<'b> {
    name: &'b str,
    at: Point,
    width: f64,
    mask: String,
    white: &'b str,
    iris: &'b str,
    iris_at: Point,
    iris_pivot: Point,
    pupil: &'b str,
    glint: &'b str,
    lid: String,
    lid_low: String,
    lid_at: Point,
    drop: f64,
    brow: &'b str,
    brow_at: Point,
    depth: Point,
    brow_depth: Point,
    turn: f64,
    tilt: f64,
}

#[derive(Serialize)]
struct FacePart<'b> {
    name: &'b str,
    at: Point,
    depth: Point,
}

#[derive(Serialize)]
struct Effect<'b> {
    name: &'b str,
    frames: &'b [String],
    clips: &'b [String],
    at: Point,
    start: f64,
    step: f64,
    turn: [f64; 2],
    grow: [f64; 2],
    #[serde(rename = "loop")]
    looped: bool,
}

#[derive(Serialize)]
struct Leg<'b> {
    name: &'b str,
    bones: &'b [String; 3],
    ball: Point,
    bend: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    walk: Option<&'b Step>,
    #[serde(skip_serializing_if = "Option::is_none")]
    run: Option<&'b Step>,
}

#[derive(Serialize)]
struct Chain<'b> {
    name: &'b str,
    bones: &'b [String],
    tip: Point,
    stiffness: f64,
    damping: f64,
    drag: f64,
    limit: f64,
}

#[derive(Serialize)]
struct Gaits {
    walk: Gait,
    run: Gait,
}

#[derive(Serialize)]
struct Gait {
    stride: f64,
    cycle: f64,
    duty: f64,
    loops: f64,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Value {
    Number(f64),
    Pair(Point),
}

#[derive(Serialize)]
struct Channel<'b> {
    name: &'b str,
    kind: Kind,
    target: &'b str,
    property: &'b str,
    rest: Value,
}

#[derive(Serialize)]
struct Clip<'b> {
    name: &'b str,
    length: f64,
    #[serde(rename = "loop")]
    looped: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    action: Option<Action>,
    tracks: Vec<Track<'b>>,
}

#[derive(Serialize)]
struct Action {
    fade_in: f64,
    fade_out: f64,
    hold: bool,
    air: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    active: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    combo: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hit: Option<[f64; 4]>,
}

#[derive(Serialize)]
struct Track<'b> {
    channel: &'b str,
    curve: &'static str,
    times: Slice,
    values: Slice,
    #[serde(skip_serializing_if = "Option::is_none")]
    easing: Option<Slice>,
}

#[derive(Default)]
struct Block(Vec<u8>);

impl Block {
    fn bytes(&mut self, bytes: &[u8]) -> Slice {
        let at = [self.0.len(), bytes.len()];
        self.0.extend(bytes);
        self.0.resize(self.0.len().next_multiple_of(4), 0);
        at
    }

    fn floats(&mut self, list: impl IntoIterator<Item = f64>) -> Slice {
        let start = self.0.len();
        for x in list {
            self.0.extend((x as f32).to_le_bytes());
        }
        [start, (self.0.len() - start) / 4]
    }

    fn mesh(&mut self, mesh: &Mesh, zero: Point, atlas: [f64; 2]) -> MeshHeader {
        let positions = self.floats(
            mesh.points
                .iter()
                .flat_map(|p| [p[0] - zero[0], p[1] - zero[1]]),
        );
        let uvs = self.floats(
            mesh.uv
                .iter()
                .flat_map(|p| [p[0] / atlas[0], p[1] / atlas[1]]),
        );
        let solid: Vec<u8> = mesh.solid.iter().map(|s| u8::from(*s)).collect();
        let solid = self.bytes(&solid);
        let start = self.0.len();
        for i in mesh.triangles.iter().flatten() {
            self.0.extend(i.to_le_bytes());
        }
        MeshHeader {
            positions,
            uvs,
            solid,
            triangles: [start, mesh.triangles.len() * 3],
        }
    }

    fn skin<'b>(&mut self, skin: &'b Skin, zero: Point, atlas: [f64; 2]) -> SkinHeader<'b> {
        let mesh = self.mesh(&skin.mesh, zero, atlas);
        let weights = skin
            .weights
            .iter()
            .map(|(bone, w)| {
                // A bone usually moves one part of a shared mesh, so the zeros around it are left out.
                let first = w.iter().position(|x| *x != 0.0).unwrap_or(0);
                let end = w.iter().rposition(|x| *x != 0.0).map_or(first, |i| i + 1);
                Weights {
                    bone,
                    first,
                    values: self.floats(w[first..end].iter().map(|x| f64::from(*x))),
                }
            })
            .collect();
        let parts = skin
            .parts
            .iter()
            .map(|p| Part {
                name: &p.part,
                role: p.role,
                points: p.points,
                triangles: p.triangles,
            })
            .collect();
        SkinHeader {
            mesh,
            weights,
            parts,
        }
    }
}

pub fn write(name: &str, b: &Built) -> Vec<u8> {
    let mut block = Block::default();
    let origin = b.character.origin;
    let from = |p: Point, zero: Point| [p[0] - zero[0], p[1] - zero[1]];
    let (width, height, pixels) = b.atlas.pixels();
    let atlas = [width as f64, height as f64];
    let joint = |name: &str| b.bones.iter().find(|x| x.name == name).map(|x| x.at);
    let gait = |(g, _): &(crate::clips::Gait, f64)| Gait {
        stride: g.stride,
        cycle: g.cycle,
        duty: g.duty,
        loops: g.loops,
    };
    let mascot = b.character.kind == Made::Mascot;
    // Only in the file of a character for a game.
    let game = (!mascot).then_some(());
    let header = Header {
        name,
        kind: mascot.then_some("mascot"),
        size: b.character.size,
        jump_speed: game.map(|()| b.character.jump_speed),
        gravity: game.map(|()| b.character.gravity),
        walk_speed: b.gaits.as_ref().map(|g| g[0].1),
        run_speed: b.gaits.as_ref().map(|g| g[1].1),
        collision: b.character.collision,
        shadow: Shadow {
            half: b.character.shadow,
            mesh: block.mesh(&b.shadow, [0.0; 2], atlas),
        },
        atlas: Atlas {
            width,
            height,
            pixels: block.bytes(&pixels),
        },
        bones: b
            .bones
            .iter()
            .map(|bone| Bone {
                name: &bone.name,
                parent: bone.parent.as_deref(),
                position: from(
                    bone.at,
                    bone.parent.as_deref().and_then(joint).unwrap_or(origin),
                ),
            })
            .collect(),
        skins: b
            .skins
            .iter()
            .map(|s| block.skin(s, origin, atlas))
            .collect(),
        pictures: b
            .pictures
            .iter()
            .map(|(name, mesh)| PictureHeader {
                name,
                mesh: block.mesh(mesh, origin, atlas),
            })
            .collect(),
        face: b.face.as_ref().map(|f| Face {
            bone: &f.bone,
            below: f.below,
            eye_travel: f.eye_travel,
            mouth_open: f.mouth_open.as_deref(),
            mouth_closed: f.mouth_closed.as_deref(),
            eyes: f
                .eyes
                .iter()
                .map(|(name, e)| Eye {
                    name,
                    at: from(e.at, origin),
                    width: e.width,
                    mask: mask_name(&e.eye),
                    white: &e.eye,
                    iris: &e.iris,
                    iris_at: from(e.iris_at, origin),
                    iris_pivot: from(e.iris_pivot, origin),
                    pupil: &e.pupil,
                    glint: &e.glint,
                    lid: lid_name(&e.lid),
                    lid_low: lid_name(&e.lid_low),
                    lid_at: from(e.lid_at, origin),
                    drop: e.drop,
                    brow: &e.brow,
                    brow_at: from(e.brow_at, origin),
                    depth: e.depth,
                    brow_depth: e.brow_depth,
                    turn: e.turn,
                    tilt: e.tilt,
                })
                .collect(),
            parts: f
                .parts
                .iter()
                .map(|(name, p)| FacePart {
                    name,
                    at: from(p.at, origin),
                    depth: p.depth,
                })
                .collect(),
        }),
        effects: b
            .effects
            .iter()
            .map(|(name, e)| Effect {
                name,
                frames: &e.frames,
                clips: &e.clips,
                at: from(e.at, origin),
                start: e.start,
                step: e.step,
                turn: e.turn,
                grow: e.grow,
                looped: e.looped,
            })
            .collect(),
        dust: b.dust.as_deref(),
        legs: b
            .legs
            .iter()
            .map(|l| Leg {
                name: &l.name,
                bones: &l.bones,
                ball: from(l.ball, origin),
                bend: l.bend,
                walk: game.map(|()| &l.walk),
                run: game.map(|()| &l.run),
            })
            .collect(),
        chains: b
            .chains
            .iter()
            .map(|c| Chain {
                name: &c.name,
                bones: &c.bones,
                tip: from(c.tip, origin),
                stiffness: c.stiffness,
                damping: c.damping,
                drag: c.drag,
                limit: c.limit,
            })
            .collect(),
        gaits: b.gaits.as_ref().map(|[walk, run]| Gaits {
            walk: gait(walk),
            run: gait(run),
        }),
        channels: b
            .channels
            .iter()
            .map(|c| Channel {
                name: &c.name,
                kind: c.kind,
                target: &c.target,
                property: c.property,
                rest: match c.size {
                    1 => Value::Number(c.rest[0]),
                    _ => Value::Pair(c.rest),
                },
            })
            .collect(),
        lower: game.map(|()| &b.lower[..]),
        facing_left: (!b.sides.bones.is_empty() || !b.sides.parts.is_empty()).then_some(
            FacingLeft {
                bones: &b.sides.bones,
                parts: &b.sides.parts,
            },
        ),
        clips: b
            .clips
            .iter()
            .map(|(clip, action)| Clip {
                name: &clip.name,
                length: clip.length,
                looped: clip.looped,
                action: action.as_ref().map(|a| Action {
                    fade_in: a.fade_in,
                    fade_out: a.fade_out,
                    hold: a.hold,
                    air: a.air,
                    active: a.strike.as_ref().map(|s| s.active),
                    combo: a.strike.as_ref().and_then(|s| s.combo),
                    hit: a.strike.as_ref().map(|s| {
                        let [x, y] = from([s.hit[0], s.hit[1]], origin);
                        [x, y, s.hit[2], s.hit[3]]
                    }),
                }),
                tracks: clip
                    .tracks
                    .iter()
                    .map(|t| {
                        let channel = &b.channels[t.channel];
                        let values = t.keys.iter().flat_map(|k| &k.value[..channel.size]);
                        Track {
                            channel: &channel.name,
                            curve: if t.smooth { "smooth" } else { "eased" },
                            times: block.floats(t.keys.iter().map(|k| k.time)),
                            values: block.floats(values.copied()),
                            easing: (!t.smooth)
                                .then(|| block.floats(t.keys.iter().map(|k| k.ease))),
                        }
                    })
                    .collect(),
            })
            .collect(),
    };
    let mut json = serde_json::to_vec(&header).expect("plain data");
    json.resize(json.len().next_multiple_of(4), b' ');
    let mut out = MAGIC.to_vec();
    out.extend(if mascot { MASCOT } else { VERSION }.to_le_bytes());
    out.extend((json.len() as u32).to_le_bytes());
    out.extend(json);
    out.extend(block.0);
    out
}
