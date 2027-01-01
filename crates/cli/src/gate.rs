//! `bonekit gate`: what a server asks before it shows a stranger's piece. It reads one folder, writes into one other and
//! nowhere else, and answers with one JSON object. How long it may take and how much memory it may have is for the server
//! to say.

use std::fs;
use std::io::{ErrorKind, Read as _};
use std::path::Path;
use std::sync::Arc;

use bonekit_core::BY_ITSELF;
use bonekit_core::gate::{self, Credit, Piece, Refused};
use bonekit_play::{Character, Clip, Pose};
use serde::Serialize;

use bonekit_hints::paint::{Canvas, View};

pub const HELP: &str = "\
bonekit gate <in> <out> [--credit <file.json>] [--json]

For a server that shows drawings of other people. <in> holds drawing.svg and, unless it is just a drawing, character.toml.
What is safe and can be built is written into <out>, which must be empty or not there yet: both files without comments and
notes, piece.bonekit, and still.png on clear ground. Prints one JSON object.
Ends with 0 if it passed, with 1 if it was refused, and with anything else if it could not find out.";

/// Pixels of the longer side of the still picture.
const STILL: f32 = 640.0;
/// More buttons than this fit on no page.
const MOVES: usize = 12;
/// Clips that every character of a game has, as crates/web/bonekit.js names them.
const COMMON: [&str; 5] = ["block", "stun", "hurt", "defeated", "get_up"];

#[derive(Serialize)]
pub struct Passed {
    ok: bool,
    kind: &'static str,
    slug: String,
    ground: String,
    frame: [f64; 2],
    moves: Vec<Move>,
    /// Everything else that moves, so that somebody can look at all of it.
    unlisted: Vec<Move>,
    /// Seconds.
    idle: f64,
    bytes: usize,
}

#[derive(Serialize, PartialEq)]
struct Move {
    #[serde(rename = "do")]
    what: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    seconds: Option<f64>,
}

impl Move {
    fn new(what: &'static str, clip: &Clip) -> Move {
        Move {
            what,
            name: Some(clip.name.clone()),
            seconds: Some(seconds(clip)),
        }
    }
}

fn seconds(clip: &Clip) -> f64 {
    (clip.length * 1000.0).round() / 1000.0
}

#[derive(Serialize)]
struct No<'a> {
    ok: bool,
    #[serde(flatten)]
    refused: &'a Refused,
}

/// The answer and whether it passed, or why nobody can say.
pub fn run(from: &Path, to: &Path, credit: Option<&Path>) -> Result<(String, bool), String> {
    let credit = credit.map(read_credit).transpose()?;
    empty(to)?;
    let said = match pass(from, credit.as_ref())? {
        Ok((passed, files)) => {
            fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
            for (name, bytes) in files {
                let file = to.join(name);
                fs::write(&file, bytes).map_err(|e| format!("{}: {e}", file.display()))?;
            }
            (serde_json::to_string(&passed), true)
        }
        Err(refused) => {
            let (ok, refused) = (false, &refused);
            (serde_json::to_string(&No { ok, refused }), false)
        }
    };
    Ok((said.0.map_err(|e| e.to_string())?, said.1))
}

type Files = Vec<(&'static str, Vec<u8>)>;

fn pass(from: &Path, credit: Option<&Credit>) -> Result<Result<(Passed, Files), Refused>, String> {
    let drawing = read(&from.join("drawing.svg"), gate::DRAWING)?
        .ok_or_else(|| format!("there is no drawing.svg in {}", from.display()))?;
    let data = read(&from.join("character.toml"), gate::DATA)?;
    Ok((|| {
        let drawing = text("drawing.svg", drawing)?;
        let data = data.map(|d| text("character.toml", d)).transpose()?;
        judge(&drawing, data.as_deref(), credit)
    })())
}

fn judge(
    drawing: &str,
    data: Option<&str>,
    credit: Option<&Credit>,
) -> Result<(Passed, Files), Refused> {
    let refused = |why: &str| Refused {
        why: why.into(),
        file: None,
        line: None,
    };
    let Piece { mut drawing, data } = gate::clean(drawing, data)?;
    if let Some(credit) = credit {
        drawing = credit.write(&drawing);
    }
    let piece = Piece { drawing, data };
    let slug = credit.map_or("piece".into(), Credit::slug);
    let bytes = piece.build(&slug)?.bytes;
    let c = Arc::new(Character::read(&bytes).map_err(|why| refused(&why))?);
    let (still, frame) = still(&c).ok_or_else(|| refused("there is nothing to see"))?;
    let (moves, unlisted) = moves(&c);
    let idle = c.clip("idle").map_or(0.0, |i| seconds(&c.clips[i]));
    let passed = Passed {
        ok: true,
        kind: match () {
            () if piece.data.is_none() => "drawing",
            () if c.file.head.fitted.is_some() => "ui",
            () if c.is_mascot() => "mascot",
            () => "game",
        },
        slug,
        ground: ground(&still),
        frame,
        moves,
        unlisted,
        idle,
        bytes: bytes.len(),
    };
    let mut files = vec![
        ("drawing.svg", piece.drawing.into_bytes()),
        ("piece.bonekit", bytes),
        ("still.png", png(&still)),
    ];
    files.extend(piece.data.map(|d| ("character.toml", d.into_bytes())));
    Ok((passed, files))
}

/// A file of its own and no link to another one, and never more of it than one byte too many.
fn read(file: &Path, most: usize) -> Result<Option<Vec<u8>>, String> {
    let bad = |e: std::io::Error| format!("{}: {e}", file.display());
    match fs::symlink_metadata(file) {
        Ok(is) if is.is_file() => {}
        Ok(_) => return Err(format!("{} is not a file", file.display())),
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(bad(e)),
    }
    let mut bytes = vec![];
    let opened = fs::File::open(file).map_err(bad)?;
    let mut opened = opened.take(most as u64 + 1);
    opened.read_to_end(&mut bytes).map_err(bad)?;
    Ok(Some(bytes))
}

fn text(file: &'static str, bytes: Vec<u8>) -> Result<String, Refused> {
    // A file that is too large may end in the middle of a letter. The gate then says that it is too large.
    let whole = String::from_utf8(bytes);
    whole.or_else(|e| match e.utf8_error().error_len() {
        None => Ok(String::from_utf8_lossy(e.as_bytes()).into_owned()),
        Some(_) => Err(Refused {
            why: "it is not a text in UTF-8".into(),
            file: Some(file),
            line: None,
        }),
    })
}

fn read_credit(file: &Path) -> Result<Credit, String> {
    let bad = |e: String| format!("{}: {e}", file.display());
    let text = fs::read_to_string(file).map_err(|e| bad(e.to_string()))?;
    let credit: Credit = serde_json::from_str(&text).map_err(|e| bad(e.to_string()))?;
    match credit.wrong() {
        Some(field) => Err(bad(format!("{field} cannot stand so"))),
        None => Ok(credit),
    }
}

fn empty(folder: &Path) -> Result<(), String> {
    let bad = |e: &str| Err(format!("{} {e}", folder.display()));
    match fs::symlink_metadata(folder) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => bad(&e.to_string()),
        Ok(is) if !is.is_dir() => bad("is not a folder"),
        Ok(_) => match fs::read_dir(folder).map(|mut all| all.next().is_none()) {
            Ok(true) => Ok(()),
            Ok(false) => bad("is not empty"),
            Err(e) => bad(&e.to_string()),
        },
    }
}

/// As it rests, in the frame that `<bonekit-view>` gives it, and how large that is in units of the drawing. What shows
/// itself only when it is touched is painted in the first movement in which it is seen.
fn still(c: &Arc<Character>) -> Option<(Canvas, [f64; 2])> {
    let idle = c.clip("idle")?;
    let clips = (0..c.clips.len()).map(|i| {
        let time = c.clips[i].length * 0.4;
        (c.pose(i, time), Some((i, time)))
    });
    let states = (0..c.states.len()).map(|i| (c.state_pose(i, c.states[i].clip.length), None));
    let rest = (c.pose(idle, 0.0), Some((idle, 0.0)));
    let mut all = std::iter::once(rest).chain(clips).chain(states);
    all.find_map(|(pose, playing)| painted(c, pose, playing))
}

fn painted(
    c: &Character,
    mut pose: Pose,
    playing: Option<(usize, f64)>,
) -> Option<(Canvas, [f64; 2])> {
    let frame = c.frame(&pose, playing);
    let [x, y, w, h] = match c.file.head.fitted {
        Some(fits) => fits.map(|n| n as f32),
        None => {
            // What only fades in later needs its room as well.
            pose.seen.fill(1.0);
            let all = c.frame(&pose, playing);
            let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
            for v in &all.vertices[c.shadow.points.len()..] {
                low = [0, 1].map(|i| low[i].min(v.at[i]));
                high = [0, 1].map(|i| high[i].max(v.at[i]));
            }
            [low[0], low[1], high[0] - low[0], high[1] - low[1]]
        }
    };
    if !(w >= 1.0 && h >= 1.0 && w.is_finite() && h.is_finite()) {
        return None;
    }
    let scale = STILL / w.max(h);
    let size = [w, h].map(|n| ((n * scale).round() as usize).max(1));
    let mut canvas = Canvas::new(size, [0; 4]);
    let view = View {
        scale: [scale; 2],
        shift: [-x * scale, -y * scale],
    };
    canvas.draw(c, &frame, view);
    let seen = canvas.pixels.iter().any(|p| p[3] > 0);
    let round = |n: f32| (f64::from(n) * 10.0).round() / 10.0;
    seen.then_some((canvas, [round(w), round(h)]))
}

/// A quiet colour to stand on, in the hue of the piece: dark, or light under a piece that is dark itself.
fn ground(still: &Canvas) -> String {
    let (mut light, mut all, mut way) = (0.0, 0.0, [0.0; 2]);
    for p in &still.pixels {
        let [r, g, b, a] = p.map(|n| f64::from(n) / 255.0);
        (light, all) = (light + 0.299 * r + 0.587 * g + 0.114 * b, all + a);
        // Where the colour lies on the wheel, the farther out the stronger it is. Grey pulls nowhere.
        way[0] += r - (g + b) / 2.0;
        way[1] += (g - b) * 3f64.sqrt() / 2.0;
    }
    let long = (way[0] * way[0] + way[1] * way[1]).sqrt();
    let toward = way.map(|n| n / long.max(1e-9));
    let strength = long / f64::max(all, 1.0);
    let (middle, spread) = match light / f64::max(all, 1.0) > 0.3 {
        true => (0.15, 0.055),
        false => (0.91, 0.045),
    };
    let spread = spread * (strength / 0.08).min(1.0);
    let half = 3f64.sqrt() / 2.0;
    // Red, green and blue lie a third of the wheel apart.
    let [r, g, b] = [[1.0, 0.0], [-0.5, half], [-0.5, -half]].map(|of| {
        let n: f64 = middle + spread * (toward[0] * of[0] + toward[1] * of[1]);
        (n * 255.0).round() as u8
    });
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// What a press can do, in the order in which it is worth a try, and then everything that is not among that.
fn moves(c: &Character) -> (Vec<Move>, Vec<Move>) {
    let valued: Vec<usize> = c.values.iter().map(|v| v.clip).collect();
    let own = c.clips.iter().enumerate().filter(|(i, clip)| {
        let once = clip.action.as_ref().is_some_and(|a| a.active.is_none());
        once && !COMMON.contains(&&clip.name[..]) && !valued.contains(i)
    });
    let mut all: Vec<Move> = own.map(|(_, clip)| Move::new("play", clip)).collect();
    if !c.is_mascot() {
        // Each stands for several clips, which are named below.
        let order = |what| Move {
            what,
            name: None,
            seconds: None,
        };
        all.splice(..0, [order("attack"), order("jump")]);
    }
    let states = || c.states.iter().map(|s| Move::new("state", &s.clip));
    let values = || {
        c.values.iter().map(|v| Move {
            what: "value",
            name: Some(v.name.clone()),
            seconds: None,
        })
    };
    // These follow the mouse and the keyboard by themselves.
    let itself = |m: &Move| {
        let name = m.name.as_deref().unwrap_or_default();
        BY_ITSELF[..3].contains(&name)
    };
    all.extend(states().filter(|m| !itself(m)));
    all.extend(values());
    all.truncate(MOVES);
    let clips = c.clips.iter().enumerate();
    let clips = clips.filter(|(i, clip)| clip.name != "idle" && !valued.contains(i));
    let clips = clips.map(|(_, clip)| match clip.action {
        Some(_) => Move::new("play", clip),
        None => Move::new("loop", clip),
    });
    let rest = clips.chain(states()).chain(values());
    let rest = rest.filter(|m| !all.contains(m)).collect();
    (all, rest)
}

fn png(still: &Canvas) -> Vec<u8> {
    let whole = |p: &[u8; 4]| {
        let a = u32::from(p[3]);
        let c = |n: u8| match a {
            0 => 0,
            _ => ((u32::from(n) * 255 + a / 2) / a).min(255) as u8,
        };
        [c(p[0]), c(p[1]), c(p[2]), p[3]]
    };
    let pixels: Vec<u8> = still.pixels.iter().flat_map(whole).collect();
    let mut out = vec![];
    let mut encoder = png::Encoder::new(&mut out, still.size[0] as u32, still.size[1] as u32);
    encoder.set_color(png::ColorType::Rgba);
    let written = encoder
        .write_header()
        .and_then(|mut w| w.write_image_data(&pixels));
    written.expect("a picture in memory can always be written");
    out
}
