//! A face that says something else than the character does: a smile in a clip called angry, and eyes that stay open
//! when they are shut. Both were measured on every character that was made with Bonekit so far.

use bonekit_play::{Character, Layer, Piece, Pose, Shape};
use kurbo::{Affine, Vec2};

/// What a clip is called in which nobody smiles. Only whole words count.
const GRIM: [&str; 16] = [
    "angry", "anger", "furious", "rage", "sad", "cry", "crying", "weep", "hurt", "pain", "marah",
    "kesal", "sedih", "nangis", "menangis", "sakit",
];
const MOUTHS: [&str; 5] = ["mouth", "smile", "grin", "mulut", "senyum"];
/// How far the middle of a smile hangs below its corners, as a part of its width.
const SMILE: f32 = 0.06;
/// How much of an eye may be left open. A narrow rim below the lid is how some eyes are drawn shut.
const OPEN: f32 = 0.2;

type Triangle = [[f32; 2]; 3];

pub fn is_grim(clip: &str) -> bool {
    let clip = clip.to_lowercase();
    let mut words = clip.split(|c: char| !c.is_alphabetic());
    words.any(|word| GRIM.contains(&word))
}

/// The mouths that are seen, if every one of them smiles.
pub fn smiles(c: &Character, pose: &Pose) -> Vec<String> {
    let pieces = c.pieces(pose, (Affine::IDENTITY, 1.0), &[]);
    let seen = pieces
        .iter()
        .filter(|p| p.alpha.min(p.group.map_or(1.0, |g| g.alpha)) > 0.5);
    let mouths = seen.filter_map(|p| Some((mouth(c, p)?, curve(&triangles(c, pose, p))?)));
    let mouths: Vec<(String, f32)> = mouths.collect();
    match mouths.iter().all(|(_, curve)| *curve > SMILE) {
        true => mouths.into_iter().map(|(name, _)| name).collect(),
        false => vec![],
    }
}

/// Its name, if it is a mouth.
fn mouth(c: &Character, piece: &Piece) -> Option<String> {
    let name = match piece.shape {
        Shape::Picture(n) if piece.layer == Layer::Body => &c.pictures[n].0,
        Shape::Skin(n) => match &c.file.head.skins[n].parts[..] {
            [part] => &part.name,
            _ => return None,
        },
        _ => return None,
    };
    let face = c.file.head.face.as_ref();
    let is = face.is_some_and(|f| [&f.mouth_open, &f.mouth_closed].contains(&&Some(name.clone())));
    let low = name.to_lowercase();
    (is || MOUTHS.iter().any(|m| low.contains(m))).then(|| name.clone())
}

/// How far the upper edge of the middle hangs below the corners, as a part of the width.
fn curve(shape: &[Triangle]) -> Option<f32> {
    let points = || shape.iter().flatten();
    let low = points().map(|p| p[0]).fold(f32::INFINITY, f32::min);
    let wide = points().map(|p| p[0] - low).fold(0.0, f32::max);
    let across = |p: &&[f32; 2]| (p[0] - low) / wide;
    let corner = |is: fn(f32) -> bool| {
        let (sum, n) = points()
            .filter(|p| is(across(p)))
            .fold((0.0, 0.0), |(sum, n), p| (sum + p[1], n + 1.0));
        (n > 0.0).then_some(sum / n)
    };
    let corners = (corner(|x| x < 0.1)? + corner(|x| x > 0.9)?) / 2.0;
    let middle = points().filter(|p| (0.35..0.65).contains(&across(p)));
    let middle = middle.map(|p| p[1]).fold(f32::INFINITY, f32::min);
    middle.is_finite().then(|| (middle - corners) / wide)
}

/// The eyes that stay open when they are shut, and how much of the one that is open most, from 0 to 1.
pub fn open_when_shut(c: &Character, standing: &Pose) -> Option<(Vec<String>, f32)> {
    let face = c.file.head.face.as_ref()?;
    let tracks = c.clips.iter().flat_map(|clip| &clip.tracks);
    let mut lids = tracks.filter(|t| c.channels[t.channel].name == "lid");
    if !lids.any(|t| t.values.iter().any(|v| v[0] > 0.95)) {
        return None;
    }
    let mut pose = standing.clone();
    pose.face[0] = 1.0;
    pose.look = Vec2::ZERO;
    let pieces = c.pieces(&pose, (Affine::IDENTITY, 1.0), &[]);
    let open = face.eyes.iter().enumerate().filter_map(|(n, eye)| {
        let mask = pieces.iter().find(|p| p.layer == Layer::Mask(n))?;
        let names = [&eye.lid, &eye.lid_low];
        let is_lid = |p: &&Piece| match p.shape {
            Shape::Picture(i) => p.layer == Layer::Inside(n) && names.contains(&&c.pictures[i].0),
            _ => false,
        };
        let lids = pieces.iter().filter(is_lid);
        let lids: Vec<Triangle> = lids.flat_map(|p| triangles(c, &pose, p)).collect();
        let parts = triangles(c, &pose, mask).into_iter();
        let (mut all, mut seen) = (0.0, 0.0);
        for part in parts.flat_map(quarters).flat_map(quarters) {
            let middle = [0, 1].map(|k| part.iter().map(|p| p[k]).sum::<f32>() / 3.0);
            all += area(&part);
            if !lids.iter().any(|lid| holds(lid, middle)) {
                seen += area(&part);
            }
        }
        (seen > all * OPEN).then(|| (eye.name.clone(), seen / all))
    });
    let (names, much): (Vec<String>, Vec<f32>) = open.unzip();
    (!names.is_empty()).then(|| (names, much.into_iter().fold(0.0, f32::max)))
}

fn triangles(c: &Character, pose: &Pose, piece: &Piece) -> Vec<Triangle> {
    let frame = c.draw(pose, std::slice::from_ref(piece));
    let all = frame.indices.as_chunks::<3>().0.iter();
    let all = all.map(|t| t.map(|i| &frame.vertices[i as usize]));
    // The soft rim is no part of the shape.
    let solid = all.filter(|t| t.iter().all(|v| v.solid > 0.5));
    solid.map(|t| t.map(|v| v.at)).collect()
}

fn quarters([a, b, c]: Triangle) -> [Triangle; 4] {
    let half = |p: [f32; 2], q: [f32; 2]| [0, 1].map(|k| (p[k] + q[k]) / 2.0);
    let (x, y, z) = (half(a, b), half(b, c), half(c, a));
    [[a, x, z], [x, b, y], [z, y, c], [x, y, z]]
}

/// Twice the area, with a sign that says on which side of the line from a to b the third point lies.
fn side(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

fn area([a, b, c]: &Triangle) -> f32 {
    side(*a, *b, *c).abs() / 2.0
}

fn holds([a, b, c]: &Triangle, p: [f32; 2]) -> bool {
    let sides = [side(*a, *b, p), side(*b, *c, p), side(*c, *a, p)];
    sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0)
}
