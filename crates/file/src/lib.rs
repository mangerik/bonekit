//! Reads a character file. The format is described in docs/format.md.

use serde::Deserialize;

pub type Pair = [f64; 2];
type Slice = [usize; 2];

#[derive(Deserialize)]
pub struct Head {
    pub name: String,
    /// "mascot", or nothing for a character of a game. A mascot has none of the numbers for walking and jumping.
    #[serde(default)]
    pub kind: String,
    /// Left, top, width and height, from the point under it, of what is fitted to an element of a page. Only of a
    /// character with `kind = "ui"`, which is a mascot in everything else.
    #[serde(default, rename = "box")]
    pub fitted: Option<[f64; 4]>,
    /// Of the drawing in the world.
    pub size: f64,
    /// Px per second at that size.
    #[serde(default)]
    pub walk_speed: f64,
    #[serde(default)]
    pub run_speed: f64,
    #[serde(default)]
    pub jump_speed: f64,
    #[serde(default)]
    pub gravity: f64,
    /// A whole SVG document.
    pub dust: Option<String>,
    pub collision: Pair,
    pub shadow: ShadowHead,
    pub atlas: AtlasHead,
    pub bones: Vec<BoneHead>,
    pub skins: Vec<SkinHead>,
    pub pictures: Vec<PictureHead>,
    pub face: Option<Face>,
    pub effects: Vec<Effect>,
    pub legs: Vec<Leg>,
    pub chains: Vec<Chain>,
    #[serde(default)]
    pub gaits: Gaits,
    pub channels: Vec<Channel>,
    #[serde(default)]
    pub lower: Vec<String>,
    pub clips: Vec<ClipHead>,
    /// What holds for as long as something is true, from the one that lies lowest. Only in version 3.
    #[serde(default)]
    pub states: Vec<ClipHead>,
    /// What answers a click and the like: an event and a clip, several of one event in turn. From version 4 on.
    #[serde(default)]
    pub on: Vec<[String; 2]>,
    /// Coming into view is answered each time, and not once.
    #[serde(default)]
    pub seen_again: bool,
    /// Numbers that pick the moment in a clip, from the one that lies lowest. Only in version 6.
    #[serde(default)]
    pub values: Vec<ValueHead>,
    /// What goes after a point. From version 5 on.
    pub follow: Option<Follow>,
    #[serde(default)]
    pub facing_left: FacingLeft,
    /// What can be seen in part, a table of bytes. Only in version 7.
    #[serde(default)]
    pub fades: Slice,
}

#[derive(Deserialize)]
pub struct ValueHead {
    pub name: String,
    pub clip: String,
    /// Seconds.
    pub ease: f64,
    /// Where it stays with reduced motion.
    pub still: Option<f64>,
}

#[derive(Deserialize)]
pub struct Follow {
    /// Where it looks from.
    pub from: Pair,
    pub reach: f64,
    /// Seconds after which whoever follows a pointer that does not move looks ahead again.
    pub forget: f64,
    pub moves: Vec<FollowMove>,
}

#[derive(Deserialize)]
pub struct FollowMove {
    pub channel: String,
    /// How far at the right and at the bottom.
    pub most: Pair,
    /// Seconds that it is behind.
    pub delay: f64,
}

#[derive(Deserialize)]
pub struct ShadowHead {
    pub half: Pair,
    pub mesh: MeshHead,
}

#[derive(Deserialize)]
pub struct AtlasHead {
    pub width: u32,
    pub height: u32,
    pub pixels: Slice,
}

#[derive(Deserialize)]
pub struct BoneHead {
    pub name: String,
    pub parent: Option<String>,
    pub position: Pair,
}

#[derive(Deserialize)]
pub struct MeshHead {
    positions: Slice,
    uvs: Slice,
    solid: Slice,
    triangles: Slice,
}

#[derive(Deserialize)]
pub struct SkinHead {
    #[serde(flatten)]
    pub mesh: MeshHead,
    pub weights: Vec<WeightHead>,
    pub parts: Vec<Part>,
}

#[derive(Deserialize)]
pub struct WeightHead {
    pub bone: String,
    pub first: usize,
    pub values: Slice,
}

#[derive(Deserialize)]
pub struct Part {
    pub name: String,
}

#[derive(Deserialize)]
pub struct PictureHead {
    pub name: String,
    #[serde(flatten)]
    pub mesh: MeshHead,
}

#[derive(Deserialize)]
pub struct Face {
    pub bone: String,
    pub below: usize,
    pub eye_travel: Pair,
    pub mouth_open: Option<String>,
    pub mouth_closed: Option<String>,
    pub eyes: Vec<Eye>,
    pub parts: Vec<FacePart>,
}

#[derive(Deserialize)]
pub struct Eye {
    pub name: String,
    pub at: Pair,
    pub width: f64,
    pub mask: String,
    pub white: String,
    pub iris: String,
    pub iris_at: Pair,
    pub iris_pivot: Pair,
    pub pupil: String,
    pub glint: String,
    pub lid: String,
    pub lid_low: String,
    pub lid_at: Pair,
    pub drop: f64,
    pub brow: String,
    pub brow_at: Pair,
    pub depth: Pair,
    pub brow_depth: Pair,
    pub turn: f64,
    pub tilt: f64,
}

#[derive(Deserialize)]
pub struct FacePart {
    pub name: String,
    pub at: Pair,
    pub depth: Pair,
}

#[derive(Deserialize)]
pub struct Effect {
    pub name: String,
    pub frames: Vec<String>,
    pub clips: Vec<String>,
    pub at: Pair,
    pub start: f64,
    pub step: f64,
    pub turn: Pair,
    pub grow: Pair,
    #[serde(rename = "loop")]
    pub looped: bool,
}

#[derive(Deserialize)]
pub struct Leg {
    pub name: String,
    pub bones: [String; 3],
    pub ball: Pair,
    pub bend: f64,
    #[serde(default)]
    pub walk: Step,
    #[serde(default)]
    pub run: Step,
}

#[derive(Deserialize, Clone, Copy, Default)]
pub struct Step {
    pub phase: f64,
    pub lift: f64,
    pub roll: f64,
    pub toe: f64,
    pub heel: f64,
}

#[derive(Deserialize)]
pub struct Chain {
    pub name: String,
    pub bones: Vec<String>,
    pub tip: Pair,
    pub stiffness: f64,
    pub damping: f64,
    pub drag: f64,
    pub limit: f64,
}

#[derive(Deserialize, Default)]
pub struct Gaits {
    pub walk: Gait,
    pub run: Gait,
}

#[derive(Deserialize, Clone, Copy)]
pub struct Gait {
    pub stride: f64,
    pub cycle: f64,
    pub duty: f64,
    /// Cycles in one round of the clip.
    pub loops: f64,
}

/// For a mascot, which takes no steps: numbers by which one can divide.
impl Default for Gait {
    fn default() -> Gait {
        Gait {
            stride: 1.0,
            cycle: 1.0,
            duty: 0.5,
            loops: 1.0,
        }
    }
}

#[derive(Deserialize)]
pub struct Channel {
    pub name: String,
    pub kind: String,
    pub target: String,
    pub property: String,
    pub rest: Value,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(untagged)]
pub enum Value {
    One(f64),
    Two(Pair),
}

#[derive(Deserialize)]
pub struct ClipHead {
    pub name: String,
    pub length: f64,
    #[serde(rename = "loop")]
    pub looped: bool,
    pub action: Option<Action>,
    /// Only of a lasting state.
    #[serde(default)]
    pub fade: f64,
    /// Seconds with a name, in their order. From version 4 on.
    #[serde(default)]
    pub marks: Vec<(f64, String)>,
    pub tracks: Vec<TrackHead>,
}

#[derive(Deserialize, Clone)]
pub struct Action {
    pub fade_in: f64,
    pub fade_out: f64,
    pub hold: bool,
    pub air: bool,
    pub active: Option<Pair>,
    pub combo: Option<Pair>,
    pub hit: Option<[f64; 4]>,
}

#[derive(Deserialize)]
pub struct TrackHead {
    pub channel: String,
    pub curve: String,
    pub times: Slice,
    pub values: Slice,
    pub easing: Option<Slice>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct FacingLeft {
    pub bones: Vec<[String; 2]>,
    pub parts: Vec<(String, Option<String>)>,
}

pub struct Mesh {
    pub points: Vec<[f32; 2]>,
    pub uvs: Vec<[f32; 2]>,
    /// 1 inside the shape, 0 on the outer side of its soft rim.
    pub solid: Vec<u8>,
    pub triangles: Vec<u32>,
}

pub struct File {
    pub head: Head,
    block: Vec<u8>,
}

const DAMAGED: &str = "is damaged";

impl File {
    pub fn read(bytes: &[u8]) -> Result<File, String> {
        let number = |at: usize| {
            let word = bytes.get(at..at + 4)?;
            Some(u32::from_le_bytes(word.try_into().ok()?))
        };
        if bytes.get(..8) != Some(b"BONEKIT\0") {
            return Err("is not a Bonekit character file".into());
        }
        let version = number(8).ok_or(DAMAGED)?;
        if !(1..=7).contains(&version) {
            return Err(format!(
                "has format version {version}, this program reads versions 1 to 7"
            ));
        }
        let start = number(12).ok_or(DAMAGED)? as usize + 16;
        let json = bytes.get(16..start).ok_or(DAMAGED)?;
        let head = serde_json::from_slice(json).map_err(|e| format!("{DAMAGED}: {e}"))?;
        let block = bytes[start..].to_vec();
        Ok(File { head, block })
    }

    /// `count` values of `size` bytes each.
    fn slice(&self, [at, count]: Slice, size: usize) -> Result<&[u8], String> {
        let end = count.checked_mul(size).and_then(|n| n.checked_add(at));
        let part = end.and_then(|end| self.block.get(at..end));
        Ok(part.ok_or(DAMAGED)?)
    }

    pub fn bytes(&self, s: Slice) -> Result<&[u8], String> {
        self.slice(s, 1)
    }

    pub fn floats(&self, s: Slice) -> Result<Vec<f32>, String> {
        Ok(words(self.slice(s, 4)?, f32::from_le_bytes))
    }

    pub fn mesh(&self, m: &MeshHead) -> Result<Mesh, String> {
        let pairs = |s| -> Result<Vec<[f32; 2]>, String> {
            Ok(self.floats(s)?.as_chunks::<2>().0.to_vec())
        };
        let mesh = Mesh {
            points: pairs(m.positions)?,
            uvs: pairs(m.uvs)?,
            solid: self.bytes(m.solid)?.to_vec(),
            triangles: words(self.slice(m.triangles, 4)?, u32::from_le_bytes),
        };
        let points = mesh.points.len();
        let whole = mesh.uvs.len() == points
            && mesh.solid.len() == points
            && mesh.triangles.iter().all(|i| (*i as usize) < points);
        if whole { Ok(mesh) } else { Err(DAMAGED.into()) }
    }
}

fn words<T>(bytes: &[u8], one: impl Fn([u8; 4]) -> T) -> Vec<T> {
    bytes.as_chunks::<4>().0.iter().map(|w| one(*w)).collect()
}
