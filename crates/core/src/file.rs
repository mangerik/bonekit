//! Writes the character file. The format is described in docs/format.md.

use std::ops::Range;

use serde::Serialize;

use crate::clips::{self, Kind};
use crate::mesh::Mesh;
use crate::rig::{Built, Made, Role, Skin, Step, lid_name, mask_name};
use crate::svg::Point;

pub const MAGIC: &[u8; 8] = b"BONEKIT\0";
pub const VERSION: u32 = 1;
/// A mascot has no numbers for a game. Who reads only version 1 expects them, and has to refuse it.
pub const MASCOT: u32 = 2;

/// Who does not know states would leave a switch off that is on, and has to refuse it.
pub const STATES: u32 = 3;

/// Who does not know reactions and marks would leave a click without an answer and a sound without its moment.
pub const REACTIONS: u32 = 4;

/// Who does not know what follows a point would leave a face staring ahead that is made to look at somebody.
pub const FOLLOW: u32 = 5;

/// Who does not know values would show a progress bar as empty that is full.
pub const VALUES: u32 = 6;

/// Who does not know what fades would show a ghost that has gone.
pub const FADES: u32 = 7;

/// Where numbers lie in the binary block: first byte and how many values.
type Slice = [usize; 2];

#[derive(Serialize)]
struct Header<'b> {
    name: &'b str,
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<&'static str>,
    #[serde(rename = "box", skip_serializing_if = "Option::is_none")]
    fitted: Option<[f64; 4]>,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    fades: Option<Slice>,
    clips: Vec<Clip<'b>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    states: Vec<State<'b>>,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    on: &'b [[String; 2]],
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    seen_again: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    values: Vec<Dial<'b>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    follow: Option<Follow<'b>>,
}

#[derive(Serialize)]
struct Dial<'b> {
    name: &'b str,
    clip: &'b str,
    ease: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    still: Option<f64>,
}

#[derive(Serialize)]
struct Follow<'b> {
    from: Point,
    reach: f64,
    forget: f64,
    moves: Vec<FollowMove<'b>>,
}

#[derive(Serialize)]
struct FollowMove<'b> {
    channel: &'b str,
    most: Point,
    delay: f64,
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
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    marks: &'b [(f64, String)],
    tracks: Vec<Track<'b>>,
}

#[derive(Serialize)]
struct State<'b> {
    name: &'b str,
    fade: f64,
    length: f64,
    #[serde(rename = "loop")]
    looped: bool,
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
struct Block {
    bytes: Vec<u8>,
    /// For a file that a page loads: numbers are rounded, so that they pack better, and nothing lies in it twice.
    small: bool,
    /// Places are rounded to this in a small file.
    step: f64,
    /// Where a list of nothing but 1 lies in a small file, for all parts that follow one bone.
    ones: Slice,
}

/// Places in the atlas are rounded to this in a small file, which is a fraction of a pixel.
const UV_STEP: f64 = 1.0 / 16384.0;

fn are_ones(weights: &[f32]) -> bool {
    weights.iter().all(|w| *w == 1.0)
}

/// Where a bone pulls at all.
fn runs(weights: &[f32]) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = vec![];
    for (i, _) in weights.iter().enumerate().filter(|(_, w)| **w != 0.0) {
        match out.last_mut() {
            Some(run) if run.end == i => run.end += 1,
            _ => out.push(i..i + 1),
        }
    }
    out
}

impl Block {
    fn bytes(&mut self, bytes: &[u8]) -> Slice {
        let at = [self.bytes.len(), bytes.len()];
        self.bytes.extend(bytes);
        self.bytes.resize(self.bytes.len().next_multiple_of(4), 0);
        at
    }

    fn floats(&mut self, list: impl IntoIterator<Item = f64>) -> Slice {
        let start = self.bytes.len();
        for x in list {
            self.bytes.extend((x as f32).to_le_bytes());
        }
        [start, (self.bytes.len() - start) / 4]
    }

    fn tracks<'b>(&mut self, clip: &clips::Clip, channels: &'b [clips::Channel]) -> Vec<Track<'b>> {
        let track = |t: &clips::Track| {
            let channel = &channels[t.channel];
            let values = t.keys.iter().flat_map(|k| &k.value[..channel.size]);
            Track {
                channel: &channel.name,
                curve: if t.smooth { "smooth" } else { "eased" },
                times: self.floats(t.keys.iter().map(|k| k.time)),
                values: self.floats(values.copied()),
                easing: (!t.smooth).then(|| self.floats(t.keys.iter().map(|k| k.ease))),
            }
        };
        clip.tracks.iter().map(track).collect()
    }

    fn weights(&mut self, values: &[f32]) -> Slice {
        if self.small && values.len() <= self.ones[1] && are_ones(values) {
            return [self.ones[0], values.len()];
        }
        self.floats(values.iter().map(|x| f64::from(*x)))
    }

    fn mesh(&mut self, mesh: &Mesh, zero: Point, atlas: [f64; 2]) -> MeshHeader {
        let (small, step) = (self.small, self.step);
        let even = |x: f64, step: f64| if small { (x / step).round() * step } else { x };
        let positions = self.floats(
            mesh.points
                .iter()
                .flat_map(|p| [p[0] - zero[0], p[1] - zero[1]])
                .map(|x| even(x, step)),
        );
        let uvs = self.floats(
            mesh.uv
                .iter()
                .flat_map(|p| [p[0] / atlas[0], p[1] / atlas[1]])
                .map(|x| even(x, UV_STEP)),
        );
        let solid: Vec<u8> = mesh.solid.iter().map(|s| u8::from(*s)).collect();
        let solid = self.bytes(&solid);
        let start = self.bytes.len();
        for i in mesh.triangles.iter().flatten() {
            self.bytes.extend(i.to_le_bytes());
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
            .flat_map(|(bone, w)| {
                // A bone usually moves one part of a shared mesh, so the zeros around it are left out. In a small file
                // those between two of its parts as well.
                let runs = match self.small {
                    true => runs(w),
                    false => {
                        let first = w.iter().position(|x| *x != 0.0).unwrap_or(0);
                        let end = w.iter().rposition(|x| *x != 0.0).map_or(first, |i| i + 1);
                        std::iter::once(first..end).collect()
                    }
                };
                let list = runs.into_iter().map(|run| Weights {
                    bone,
                    first: run.start,
                    values: self.weights(&w[run]),
                });
                list.collect::<Vec<_>>()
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

/// What can be seen in part, as a table. Each fade channel has a column, from the outermost, and behind them is one more.
/// The rows are the shadow, the skins, the pictures, the eyes, the face parts and the fade channels themselves: 1 stands
/// where the thing fades with the channel, in the last column of what is a single shape, and in the row of a channel at
/// the one it exchanges with while the character faces left.
fn fades(b: &Built) -> Option<Vec<u8>> {
    let known = b.channels.iter().filter(|c| c.kind == Kind::Fade);
    let known: Vec<&String> = known.map(|c| &c.target).collect();
    if known.is_empty() {
        return None;
    }
    let mut table = vec![];
    let mut row = |with: &[String], own: &str, flat: bool| {
        let is = |k: &&String| u8::from(with.contains(k) || *k == own);
        table.extend(known.iter().map(is).chain([u8::from(flat)]));
    };
    row(&b.shadow_fade, "", true);
    b.skins.iter().for_each(|s| row(&s.fade, "", s.flat()));
    for (name, _) in &b.pictures {
        row(&[], "", b.flat.contains(name));
    }
    if let Some(f) = &b.face {
        f.eyes
            .iter()
            .for_each(|(name, _)| row(&f.fade, name, false));
        f.parts
            .iter()
            .for_each(|(name, _)| row(&f.fade, name, false));
    }
    for name in &known {
        let mut pairs = b.sides.fades.iter();
        let other = pairs.find_map(|[a, b]| match (a == *name, b == *name) {
            (true, _) => Some(b),
            (_, true) => Some(a),
            _ => None,
        });
        row(&[], other.map_or("", |o| o), false);
    }
    Some(table)
}

pub fn write(name: &str, b: &Built) -> Vec<u8> {
    let mut block = Block::default();
    if let Some([_, _, w, h]) = b.character.fitted {
        // Half of a power of two has few digits.
        let mut step = 1.0;
        while step > w.max(h) / 9600.0 {
            step /= 2.0;
        }
        (block.small, block.step) = (true, step);
        let lists = b.skins.iter().flat_map(|s| &s.weights);
        let alone =
            lists.flat_map(|(_, w)| runs(w).into_iter().filter(|r| are_ones(&w[r.clone()])));
        let longest = alone.map(|run| run.len()).max().unwrap_or(0);
        block.ones = block.floats(std::iter::repeat_n(1.0, longest));
    }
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
    // Whoever knows no ui character plays it as a mascot, so it is written as one. Its box says what it is.
    let mascot = b.character.kind != Made::Game;
    // Only in the file of a character for a game.
    let game = (!mascot).then_some(());
    let header = Header {
        name,
        kind: mascot.then_some("mascot"),
        fitted: (b.character.fitted).map(|[x, y, w, h]| [x - origin[0], y - origin[1], w, h]),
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
        fades: fades(b).map(|table| block.bytes(&table)),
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
                marks: &clip.marks,
                tracks: block.tracks(clip, &b.channels),
            })
            .collect(),
        states: b
            .states
            .iter()
            .map(|(state, fade)| State {
                name: &state.name,
                fade: *fade,
                length: state.length,
                looped: state.looped,
                tracks: block.tracks(state, &b.channels),
            })
            .collect(),
        on: &b.on,
        seen_again: b.seen_again,
        values: b
            .values
            .iter()
            .map(|v| Dial {
                name: &v.name,
                clip: &v.clip,
                ease: v.ease,
                still: v.still,
            })
            .collect(),
        follow: b.follow.as_ref().map(|f| Follow {
            from: from(f.from, origin),
            reach: f.reach,
            forget: f.forget,
            moves: f
                .moves
                .iter()
                .map(|m| FollowMove {
                    channel: &m.channel,
                    most: m.most,
                    delay: m.delay,
                })
                .collect(),
        }),
    };
    let mut json = serde_json::to_vec(&header).expect("plain data");
    json.resize(json.len().next_multiple_of(4), b' ');
    let mut out = MAGIC.to_vec();
    let version = match mascot {
        _ if header.fades.is_some() => FADES,
        _ if !b.values.is_empty() => VALUES,
        _ if b.follow.is_some() => FOLLOW,
        _ if !b.on.is_empty() || b.clips.iter().any(|(c, _)| !c.marks.is_empty()) => REACTIONS,
        _ if !b.states.is_empty() => STATES,
        true => MASCOT,
        false => VERSION,
    };
    out.extend(version.to_le_bytes());
    out.extend((json.len() as u32).to_le_bytes());
    out.extend(json);
    out.extend(block.bytes);
    out
}
